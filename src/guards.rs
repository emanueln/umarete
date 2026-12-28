//! Whoever stands between a ruler and a knife, what becomes of those who get past
//! them, and rulers who go before it comes to that.
//!
//! **Watched over.** A ruler is seldom alone. Kin, fighters they keep and followers in
//! the same camp stand by them, as far as each is loyal and has nothing against them,
//! and those who aren't kin better where there is plenty to go round. Kings have more of
//! them. With enough people around, somebody tastes the food first. Someone new in the
//! seat doesn't know yet whom to trust, and a poor, hated or lonely one has nobody.
//!
//! **Hunted.** Whoever kills a ruler has a whole people after them. An heir, or
//! whoever stands closest to the dead, wants to know who it was, and sits in judgement
//! over them, unless they have far more people behind them. It costs them their life or
//! their home, half of what they have, and their family its name. Anyone who thinks of it
//! knows that, and thinks of the guards too. Those who would have the seat afterwards
//! have less to fear, if they are bold: nobody judges a chief. Rulers for their part have
//! too much to lose to settle every grudge in person.
//!
//! **Going in time.** The old and worn out hand over to someone they trust. Someone whom
//! everybody has had enough of, and who has few to stand by them, may run for it, and one
//! who is hopelessly outnumbered may give way without a fight.
//!
//! Rolls are on `World::guards_rng`. `--no-guards` turns it all off.

use crate::camp;
use crate::crime;
use crate::crowns;
use crate::culture;
use crate::genes::Trait;
use crate::life;
use crate::politics;
use crate::sim::{DeathCause, Sim, SimId};
use crate::social;
use crate::specialists;
use crate::statecraft::{self, Regime};
use crate::world::{ChronicleKind, Tribe, World, people, person};
use rand::Rng;
use std::cell::OnceCell;
use std::collections::BTreeMap;

/// What a relative, a fighter they keep, another of their retainers and a follower are worth
/// as a guard, when they can be relied on.
const KINSMAN: f32 = 0.7;
const FIGHTER: f32 = 1.0;
const RETAINER: f32 = 0.5;
const FOLLOWER: f32 = 0.25;
/// Months of food in hand at which a ruler can feed half the guards they would like, and
/// what those who aren't kin do for one with nothing.
const PLENTY: f32 = 6.0;
const UNPAID: f32 = 0.4;
/// Guards who keep off half of what guards can, and the most they can.
const HALF: f32 = 2.0;
const MOST: f32 = 0.85;
/// Months until a new ruler knows whom to trust, and what their guards are worth until then.
const SETTLED: f32 = 60.0;
const UNTRIED: f32 = 0.6;
/// How much of a poisoner's chance is gone when everything is tasted.
const TASTED: f32 = 0.7;
/// A grudge from which nobody would trust someone with a ruler's life.
const BEARS: f32 = 0.2;
/// What all guards together add to a roll when someone comes for a ruler openly and alone. A whole
/// party has to do with whoever stands by the ruler then (see `avengers`).
const STAND: f32 = 4.0;

/// How much of the outcry is an heir's doing; what a middling people's loyalty is worth.
const HEIR: f32 = 0.35;
const LOYAL: f32 = 1.5;
/// Chance that a hunt with everybody behind it finds whoever did it, and how much less so for poison.
const HUNT: f32 = 0.8;
const QUIETLY: f32 = 0.7;
/// How far having the seat afterwards takes away the fear of all that, for the boldest.
const BOLD: f32 = 0.6;
/// How many times the avengers' strength puts someone out of their reach.
const TOO_STRONG: f32 = 1.5;
/// How much harder it is punished than any other killing, and what it costs.
const GREAT_CRIME: f32 = 0.35;
const FORFEIT: f32 = 0.5;
const STAIN: f32 = 0.15;
const FALLEN: f32 = 0.7;
/// How much sooner those who are caught say who sent them, with everybody after them.
const PRESSED: f32 = 0.3;
/// What is left of a ruler's readiness to go for someone in person.
const MUCH_TO_LOSE: f32 = 0.4;
/// How many times the usual price it takes to have a well-guarded ruler killed, on top of it.
const DEAR: f32 = 3.0;

/// Age in years from which a ruler tires of it, how long until they have had enough, the
/// monthly chance of going then, and how much the ambitious cling to the seat.
const TIRES: f32 = 52.0;
const TIRED: f32 = 20.0;
const RESIGNS: f32 = 0.03;
const CLINGS: f32 = 0.8;
/// Regard below which a ruler had better go, and the monthly chance that one whom nobody
/// can stand, and nobody guards, does.
const HATED: f32 = 0.4;
const RUNS: f32 = 0.06;
/// How far outnumbered a ruler gives way, and how much worse makes it certain for the meekest.
const HOPELESS: f32 = 1.5;
const WORSE: f32 = 1.5;
/// Infamy from which a grown child is passed over: two to three years of it for a single conviction.
const DISGRACED: f32 = 0.22;
/// How much someone who was passed over holds it against everybody.
const SPURNED: f32 = 0.4;

/// How a reign ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Someone set out to have them dead, or went for them.
    Murdered,
    /// In a fight for the seat.
    Fight,
    /// In war, by a sentence or a mishap.
    Killed,
    /// Of age, sickness or hunger.
    Died,
    /// Alive: turned out, stood down, or their term was up.
    Left,
    /// Going for someone else, or beside whoever did.
    Attacking,
    /// In a fight with a gang or between gangs, or over the road.
    Gangs,
    /// In an open fight that wasn't about killing them: between houses, in a riot, standing by
    /// someone else or holding a captive.
    Clash,
}

pub const ENDS: usize = 8;

/// What came of it, over a run. How reigns ended is counted with or without guards.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub ends: [[u32; ENDS]; 6],
    pub months: [u64; 6],
    /// Attempts in secret on a ruler, and those of them that failed.
    pub tried: u32,
    pub stopped: u32,
    /// Those who killed a ruler and were tracked down, and everyone sentenced for such a thing.
    pub hunted: u32,
    pub sentenced: u32,
    pub forfeited: f32,
    pub abdicated: u32,
    pub fled: u32,
    pub gave_way: u32,
    pub passed_over: u32,
    /// Sitting chiefs who died by violence in a fight rather than by being set upon, and in what.
    pub in_fights: BTreeMap<SimId, End>,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.guards
}

/// Whether there are guards at all, and someone is a ruler, or was until just now.
pub(crate) fn rules(world: &World, id: SimId) -> bool {
    on(world) && world.tribe_around(id).chief == Some(id)
}

/// Who stands by a ruler: how much of a murderer's or poisoner's chance they take away.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Ward {
    pub kept_off: f32,
    pub tasted: f32,
}

impl Ward {
    /// What is left of the chance to kill the ruler.
    pub(crate) fn lets_by(self, poison: bool) -> f32 {
        (1.0 - self.kept_off) * if poison { 1.0 - TASTED * self.tasted } else { 1.0 }
    }
}

/// How far someone can be relied on by whoever they serve.
fn reliable(s: &Sim) -> f32 {
    s.t(Trait::Loyalty) / 100.0 / (1.0 + s.grievance.max(0.0))
}

/// What someone of the ruler's people is worth as a guard, and whether that is as family.
fn stands_by(world: &World, x: SimId, ruler: SimId) -> Option<(bool, f32)> {
    let (s, r) = (world.sim(x), world.sim(ruler));
    let there = x != ruler && s.alive && s.is_adult() && !s.sits_out && !s.is_bound(world.month) && camp::same(world, x, ruler);
    if !there || s.grudges.iter().any(|g| g.against == ruler && g.weight >= BEARS) {
        return None;
    }
    if social::close_kin(s, r) {
        Some((true, KINSMAN * reliable(s).max(social::kin_bias(s) / (1.0 + s.grievance.max(0.0)))))
    } else if s.retainer_of == Some(ruler) {
        // It is what they live on.
        Some((false, if specialists::is_fighter(s) { FIGHTER } else { RETAINER } * (0.5 + 0.5 * reliable(s))))
    } else if crate::armies::on_guard(world, x, ruler) {
        // So is this, for soldiers kept all year round.
        Some((false, FIGHTER * (0.5 + 0.5 * reliable(s))))
    } else if s.patron == Some(ruler) {
        Some((false, FOLLOWER * reliable(s)))
    } else {
        None
    }
}

/// Who watches over a ruler, but for these.
pub(crate) fn ward(world: &World, ruler: SimId, apart: &[SimId]) -> Ward {
    let t = world.tribe_around(ruler);
    let (mut kin, mut others) = (0.0f32, 0.0f32);
    for (family, worth) in t.members.iter().filter(|x| !apart.contains(x)).filter_map(|&x| stands_by(world, x, ruler)) {
        *if family { &mut kin } else { &mut others } += worth;
    }
    let wealth = crime::means(world, ruler);
    let means = wealth / (wealth + PLENTY);
    let known = UNTRIED + (1.0 - UNTRIED) * (world.month.saturating_sub(t.chief_since) as f32 / SETTLED).min(1.0);
    let hands = (kin + others * (UNPAID + (1.0 - UNPAID) * means)) * crowns::officers(world, t) * known;
    let watched = hands / (hands + HALF);
    Ward { kept_off: MOST * watched, tasted: means * watched }
}

/// What a people thinks of its ruler, 0 to 1.
fn regard(world: &World, t: &Tribe, ruler: SimId) -> f32 {
    let (mut sum, mut n) = (0.0f32, 0.0f32);
    for s in t.members.iter().map(|&x| world.sim(x)).filter(|s| s.id != ruler && s.alive && s.is_adult() && !s.is_bound(world.month)) {
        sum += (LOYAL * reliable(s)).min(1.0);
        n += 1.0;
    }
    sum / n.max(1.0) * (1.0 - world.sim(ruler).infamy.clamp(0.0, 1.0))
}

/// How many would want to know who killed a ruler, 0 to 1: their own, and those who thought well of them.
pub(crate) fn outcry(world: &World, ruler: SimId) -> f32 {
    let t = world.tribe_around(ruler);
    let r = world.sim(ruler);
    let own = t.members.iter().map(|&x| world.sim(x)).any(|s| s.id != ruler && s.alive && s.is_adult() && social::close_kin(s, r));
    let heir = if own { HEIR } else { 0.0 };
    heir + (1.0 - HEIR) * regard(world, t, ruler)
}

/// What is left of someone's will to have a ruler dead, once they think of the guards and of
/// what comes after. `seat` is whether they would have the seat.
fn dares(world: &World, who: SimId, ruler: SimId, seat: bool, ward: Ward, outcry: f32) -> f32 {
    let s = world.sim(who);
    let bold = s.t(Trait::Ambition) / 100.0 * (1.0 - 0.5 * s.t(Trait::Loyalty) / 100.0);
    let harsh = world.tribe_around(ruler).customs[culture::HARSHNESS];
    let dread = outcry * (0.6 + 0.4 * harsh) * if seat { 1.0 - BOLD * bold } else { 1.0 };
    ward.lets_by(false) * (1.0 - dread).max(0.0)
}

/// What anyone of the active tribe who thinks of going for its ruler has to reckon with, found out
/// when somebody first does. It holds until somebody goes through with something.
#[derive(Default)]
pub(crate) struct Watch(OnceCell<(Ward, f32)>);

impl Watch {
    /// See `dares`. 1 for anyone who isn't the ruler.
    pub(crate) fn dares(&self, world: &World, who: SimId, victim: SimId, seat: bool) -> f32 {
        let (ward, outcry) = match self.faces(world, who, victim) {
            Some((ward, outcry)) => crate::civil::misjudged(world, ward, outcry),
            None => return 1.0,
        };
        dares(world, who, victim, seat, ward, outcry)
    }

    /// Who would stand in someone's way to a ruler, and how many would want to know who did it.
    fn faces(&self, world: &World, who: SimId, victim: SimId) -> Option<(Ward, f32)> {
        if !rules(world, victim) {
            return None;
        }
        let &(all, outcry) = self.0.get_or_init(|| (ward(world, victim, &[]), outcry(world, victim)));
        // Nobody has to get past themselves.
        let ward = if stands_by(world, who, victim).is_some() { ward(world, victim, &[who]) } else { all };
        Some((ward, outcry))
    }

    /// The same for someone who has nothing in mind but their grudge. 1 between any two who aren't rulers.
    pub(crate) fn dares_openly(&self, world: &World, who: SimId, target: SimId) -> f32 {
        self.faces(world, who, target).map_or(1.0, |(ward, outcry)| dares(world, who, target, false, ward, outcry)) * has_to_lose(world, who, target)
    }
}

/// Someone with a seat to lose doesn't go brawling over every slight, unless it is with another ruler.
fn has_to_lose(world: &World, who: SimId, target: SimId) -> f32 {
    if rules(world, who) && !rules(world, target) { MUCH_TO_LOSE } else { 1.0 }
}

/// The same for someone from another people. They are home again before anybody could judge them,
/// so there are only the guards to think of.
pub(crate) fn dares_abroad(world: &World, who: SimId, target: SimId) -> f32 {
    if rules(world, target) { ward(world, target, &[who]).lets_by(false) } else { has_to_lose(world, who, target) }
}

/// What the guards add to a ruler's roll when someone comes for them alone.
pub(crate) fn stands(world: &World, ruler: SimId, foe: SimId) -> f32 {
    if rules(world, ruler) { STAND * ward(world, ruler, &[foe]).kept_off } else { 0.0 }
}

/// How many times as much it costs to have someone killed.
pub(crate) fn price(world: &World, victim: SimId) -> f32 {
    if rules(world, victim) { 1.0 + DEAR * crate::civil::cheaper(world) * ward(world, victim, &[]).kept_off } else { 1.0 }
}

/// Who seeks justice for a murdered ruler of the active tribe, and sits in judgement over
/// `accused`: whoever has the best claim to follow them, unless the accused is out of their reach.
pub(crate) fn avenger(world: &World, ruler: SimId, accused: SimId) -> Option<SimId> {
    if !rules(world, ruler) || world.sim(ruler).alive {
        return None;
    }
    let could = |&x: &SimId| {
        let s = world.sim(x);
        x != ruler && x != accused && !crate::living::is(world, x) && s.alive && s.is_adult() && !s.is_bound(world.month) && world.tribe.members.contains(&x)
    };
    let mut own: Vec<SimId> = social::kin_of(world, ruler).into_iter().filter(could).collect();
    own.sort_by_key(|&x| (std::cmp::Reverse(world.sim(ruler).children.contains(&x)), std::cmp::Reverse(world.sim(x).age), x));
    let who = statecraft::named_after(world, Some(ruler)).filter(could).or_else(|| own.first().copied()).or_else(|| life::network_heir(world, ruler).filter(could))?;
    // Those who followed the dead come along, unless they answer to either of the two already.
    let answered = [who, accused].map(|x| camp::leader_of(world, x));
    let division = world.tribe.customs[culture::DIVISION];
    let bereft = world.tribe.members.iter().copied().filter(|&m| {
        let s = world.sim(m);
        s.alive && s.is_adult() && !answered.contains(&camp::leader_of(world, m)) && social::patrons_of(world, m).any(|p| p == ruler)
    });
    let bereft = bereft.map(|m| social::fighting_power(world, world.sim(m), division)).sum::<f32>();
    let within = crime::following_strength(world, accused) <= TOO_STRONG * (crime::following_strength(world, who) + bereft);
    within.then_some(who)
}

/// Whether the hunt for whoever killed a ruler finds them. It doesn't get far when whoever
/// leads it had a part in it.
pub(crate) fn finds_out(world: &mut World, ruler: SimId, killer: SimId, behind: &[SimId], poison: bool) -> bool {
    let Some(lead) = avenger(world, ruler, killer) else { return false };
    if behind.contains(&lead) {
        return false;
    }
    let chance = HUNT * outcry(world, ruler) * if poison { QUIETLY } else { 1.0 };
    let found = world.guards_rng.gen_bool(chance.clamp(0.0, 1.0) as f64);
    world.stats.guards.hunted += found as u32;
    found
}

/// How much sooner someone caught for this says who sent them.
pub(crate) fn pressed(world: &World, victim: SimId) -> f32 {
    if rules(world, victim) { PRESSED } else { 0.0 }
}

/// How much harder someone is punished who killed `victim`, or tried to.
pub(crate) fn severity(world: &World, victim: SimId) -> f32 {
    if rules(world, victim) { GREAT_CRIME } else { 0.0 }
}

/// Whoever is found guilty of it loses half of what they have to the judge, and their family its name,
/// but for those who are the victim's family as well.
pub(crate) fn forfeit(world: &mut World, convict: SimId, judge: SimId, victim: SimId) {
    let sum = FORFEIT * crime::means(world, convict);
    let took = crime::pay_at_home(world, convict, judge, sum);
    let tally = &mut world.stats.guards;
    tally.sentenced += 1;
    tally.forfeited += took;
    let bereaved = |k: SimId| k == victim || social::close_kin(world.sim(k), world.sim(victim));
    let kin: Vec<SimId> = social::kin_of(world, convict).into_iter().filter(|&k| k != judge && !bereaved(k) && world.tribe.members.contains(&k)).collect();
    for k in kin {
        let s = world.sim_mut(k);
        s.infamy += STAIN * (1.0 - s.infamy);
        s.prestige *= FALLEN;
    }
}

/// A sitting chief is about to die in a fight. Should their reign end by violence, it was no murder.
pub(crate) fn fell(world: &mut World, id: SimId, how: End) {
    let chief = world.tribe.chief == Some(id) || world.tribes.iter().any(|t| t.chief == Some(id));
    if chief && world.sim(id).alive {
        world.stats.guards.in_fights.insert(id, how);
    }
}

/// A reign in the active tribe is over.
pub(crate) fn ended(world: &mut World, ruler: SimId, length: u32) {
    let end = match world.sim(ruler).death {
        None => End::Left,
        Some(DeathCause::Murder) => End::Murdered,
        Some(DeathCause::Violence) => world.stats.guards.in_fights.get(&ruler).copied().unwrap_or(End::Murdered),
        Some(DeathCause::Challenge) => End::Fight,
        Some(DeathCause::Raid | DeathCause::Massacre | DeathCause::Punishment | DeathCause::MineAccident | DeathCause::Disaster | DeathCause::Drowned) => End::Killed,
        Some(_) => End::Died,
    };
    let regime = world.tribe.state.regime as usize;
    world.stats.guards.ends[regime][end as usize] += 1;
    world.stats.guards.months[regime] += length as u64;
}

// ---- Going in time ----

/// Whether a grown child of the last ruler has too bad a name to follow them.
pub(crate) fn unfit(world: &World, id: SimId) -> bool {
    on(world) && world.sim(id).infamy >= DISGRACED
}

/// Tells of it when `won` is about to have the seat of the last king in place of elder brothers or sisters.
pub(crate) fn passed_over(world: &mut World, won: SimId) {
    let Some(last) = world.tribe.last_chief.filter(|_| on(world) && world.tribe.state.regime == Regime::Kingship) else { return };
    if !world.sim(last).children.contains(&won) {
        return;
    }
    let elder = |&c: &SimId| {
        let s = world.sim(c);
        s.alive && (s.age, std::cmp::Reverse(c)) > (world.sim(won).age, std::cmp::Reverse(won)) && !s.is_bound(world.month) && world.tribe.members.contains(&c) && unfit(world, c)
    };
    let id = world.tribe.id;
    for elder in world.sim(last).children.iter().copied().filter(elder).collect::<Vec<_>>() {
        world.stats.guards.passed_over += 1;
        world.sim_mut(elder).grievance += SPURNED;
        world.chronicle(ChronicleKind::Leadership, 2, id, format!("Nobody among the {} would have {}, who had too bad a name, so {} came before them", people(id), person(elder), person(won)));
    }
}

/// Someone whom the ruler of the active tribe would leave the seat to: a child, or whoever has a right to it.
fn trusted(world: &World, ruler: SimId) -> Option<SimId> {
    let free = |&c: &SimId| {
        let s = world.sim(c);
        c != ruler && s.alive && s.is_adult() && !s.is_bound(world.month) && !unfit(world, c) && world.tribe.members.contains(&c)
    };
    if world.tribe.state.regime != Regime::Chiefs {
        return statecraft::named_after(world, Some(ruler)).filter(free);
    }
    world.sim(ruler).children.iter().copied().filter(free).max_by_key(|&c| (world.sim(c).age, std::cmp::Reverse(c)))
}

/// The ruler of the active tribe may have had enough, or see that everybody else has.
pub(crate) fn month(world: &mut World) {
    if !on(world) || world.tribe.outcast.is_some() {
        return;
    }
    let Some(ruler) = world.tribe.chief.filter(|&c| world.sim(c).alive && !crate::living::is(world, c)) else { return };
    let s = world.sim(ruler);
    let weary = ((s.age as f32 / 12.0 - TIRES) / TIRED).clamp(0.0, 1.0) * if world.month < s.ill_until.max(s.beaten_until) { 1.5 } else { 1.0 };
    let clings = CLINGS * s.t(Trait::Ambition) / 100.0;
    let resigns = RESIGNS * weary * (1.0 - clings);
    if resigns > 0.0 && world.guards_rng.gen_bool(resigns.min(1.0) as f64) {
        if let Some(heir) = trusted(world, ruler) {
            abdicate(world, ruler, heir);
        }
        return;
    }
    let hated = (1.0 - regard(world, &world.tribe, ruler) / HATED).max(0.0);
    let runs = RUNS * hated * (1.0 - clings);
    if runs > 0.0 && world.guards_rng.gen_bool((runs * ward(world, ruler, &[]).lets_by(false)).clamp(0.0, 1.0) as f64) {
        run_for_it(world, ruler);
    }
}

fn years(world: &World) -> String {
    match world.month.saturating_sub(world.tribe.chief_since) / 12 {
        0 => "less than a year".to_string(),
        1 => "a year".to_string(),
        n => format!("{n} years"),
    }
}

fn abdicate(world: &mut World, ruler: SimId, heir: SimId) {
    let id = world.tribe.id;
    let title = statecraft::title(world, world.tribe.state.regime, ruler);
    let text = format!("{}, {title} of the {}, had had enough after {} and gave up the seat to {}", person(ruler), people(id), years(world), person(heir));
    world.stats.guards.abdicated += 1;
    world.chronicle(ChronicleKind::Leadership, 2, id, text);
    passed_over(world, heir);
    // Family takes over the followers and the store as well.
    if social::close_kin(world.sim(ruler), world.sim(heir)) {
        politics::replace_network_head(world, ruler, heir);
    }
    statecraft::hand_over(world, heir);
}

/// The seat goes to whoever custom names, or else whoever has most people behind them.
fn run_for_it(world: &mut World, ruler: SimId) {
    let custom = statecraft::named_after(world, Some(ruler));
    let next = custom.or_else(|| {
        let heads = world.tribe.members.iter().copied().filter(|&x| {
            let s = world.sim(x);
            x != ruler && s.alive && s.is_adult() && s.patron.is_none() && !s.is_bound(world.month)
        });
        heads.map(|x| (x, crime::following_strength(world, x))).reduce(|a, b| if b.1 > a.1 { b } else { a }).map(|x| x.0)
    });
    let Some(next) = next else { return };
    let id = world.tribe.id;
    let title = statecraft::title(world, world.tribe.state.regime, ruler);
    let text = format!("{}, {title} of the {}, whom hardly anybody could stand any more, fled for their life after {}", person(ruler), people(id), years(world));
    world.chronicle(ChronicleKind::Leadership, 2, id, text);
    if custom.is_some() {
        passed_over(world, next);
        statecraft::hand_over(world, next);
    } else {
        politics::end_reign(world);
        politics::install_chief(world, next);
    }
    into_exile(world, ruler);
}

pub(crate) fn into_exile(world: &mut World, ruler: SimId) {
    // A civil war can send a ruler into exile even without guards.
    if on(world) {
        world.stats.guards.fled += 1;
    }
    crate::civil::exiled(world, ruler);
    world.exiles.push((ruler, world.tribe.id));
}

/// Someone who has just lost the seat of the active tribe to `winner` may think it wiser to go.
pub(crate) fn after_the_fall(world: &mut World, old: SimId, winner: SimId) {
    if leaves(world, old, winner) {
        let id = world.tribe.id;
        world.chronicle(ChronicleKind::Leadership, 1, id, format!("{} went into exile sooner than live among the {} under {}", person(old), people(id), person(winner)));
    }
}

/// Whether they do, without a word about it in the chronicle.
pub(crate) fn leaves(world: &mut World, old: SimId, winner: SimId) -> bool {
    if !on(world) || !world.sim(old).alive || world.tribe.chief != Some(winner) || social::close_kin(world.sim(old), world.sim(winner)) {
        return false;
    }
    let bears = world.sim(winner).grudges.iter().filter(|g| g.against == old).map(|g| g.weight).fold(0.0, f32::max);
    let fears = (0.5 * world.tribe.customs[culture::HARSHNESS] + 0.5 * bears).clamp(0.0, 1.0);
    let goes = world.guards_rng.gen_bool(fears as f64);
    if goes {
        into_exile(world, old);
    }
    goes
}

/// Whether the ruler of the active tribe gives up the seat to a challenger with this many times
/// their strength behind them, sooner than fight.
pub(crate) fn surrender(world: &World, ruler: SimId, (own, against): (f32, f32)) -> f32 {
    if !on(world) || crate::living::is(world, ruler) {
        return 0.0;
    }
    let odds = own / against.max(1.0);
    if crate::civil::on(world) {
        // Where a seat is worth a war, the proud see it as hopeless later, and mostly not at all.
        let proud = world.sim(ruler).t(Trait::Ambition) / 100.0;
        ((odds - HOPELESS - proud) / WORSE).clamp(0.0, 1.0) * (1.0 - proud)
    } else {
        ((odds - HOPELESS) / WORSE).clamp(0.0, 1.0) * (1.0 - CLINGS * world.sim(ruler).t(Trait::Ambition) / 100.0)
    }
}

pub(crate) fn gives_way(world: &mut World, ruler: SimId, challenger: SimId, (own, against): (f32, f32)) -> bool {
    let chance = surrender(world, ruler, (own, against));
    if chance <= 0.0 || !world.guards_rng.gen_bool(chance as f64) {
        return false;
    }
    world.stats.guards.gave_way += 1;
    let id = world.tribe.id;
    let text = format!("{} came with far more people than {}, who gave up the seat of the {} without a fight", person(challenger), person(ruler), people(id));
    world.chronicle(ChronicleKind::Leadership, 2, id, text);
    true
}

/// How reigns ended over a run, and what guards had to do with it.
pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.guards;
    let share = |ends: &[u32; ENDS], e: End| 100.0 * ends[e as usize] as f32 / ends.iter().sum::<u32>().max(1) as f32;
    let mut all = [0; ENDS];
    let mut by = Vec::new();
    for r in Regime::ALL {
        let ends = &t.ends[r as usize];
        let n: u32 = ends.iter().sum();
        for (sum, x) in all.iter_mut().zip(ends) {
            *sum += x;
        }
        if n > 0 {
            by.push(format!("{} {n} ({:.0}%, {:.1} years)", r.name(), share(ends, End::Murdered), t.months[r as usize] as f32 / 12.0 / n as f32));
        }
    }
    format!(
        "Rulers: {} reigns ended, {:.0}% by murder, {:.0}% killed going for someone, {:.0}% in gang fights, {:.0}% in other open clashes, {:.0}% in a fight for the seat, {:.0}% killed otherwise, {:.0}% by a natural death and {:.0}% alive. By rule (murdered, mean reign): {}. {} of {} attempts on rulers were stopped; {} who killed one were tracked down, {} people were sentenced and forfeited {:.0} food's worth. {} abdicated, {} went into exile, {} gave way without a fight and {} heirs were passed over",
        all.iter().sum::<u32>(),
        share(&all, End::Murdered),
        share(&all, End::Attacking),
        share(&all, End::Gangs),
        share(&all, End::Clash),
        share(&all, End::Fight),
        share(&all, End::Killed),
        share(&all, End::Died),
        share(&all, End::Left),
        by.join(", "),
        t.stopped,
        t.tried,
        t.hunted,
        t.sentenced,
        t.forfeited,
        t.abdicated,
        t.fled,
        t.gave_way,
        t.passed_over
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nobility::NobleHouse;
    use crate::specialists::Role;
    use crate::violence::{self, Cause};
    use crate::world::Config;
    use rand::SeedableRng;

    /// Forty grown strangers of middling character in one camp, and their chief of ten years.
    fn world(seed: u64) -> (World, Vec<SimId>) {
        let cfg = Config { founding_tribes: 1, starting_population: 40, crime: true, murder: true, crowns: true, statecraft: true, guards: true, ..Config::bare() };
        let mut w = World::new(cfg, 4);
        for s in &mut w.sims {
            (s.partner, s.patron, s.age, s.mother, s.father) = (None, None, 400, None, None);
            (s.wives, s.children) = (Vec::new(), Vec::new());
            for t in Trait::ALL {
                s.traits.set(t, 50.0);
            }
        }
        w.month = 120;
        w.activate(0);
        let m = w.tribe.members.clone();
        (w.tribe.chief, w.tribe.last_chief, w.tribe.chief_since) = (Some(m[0]), Some(m[0]), 0);
        w.guards_rng = SeedableRng::seed_from_u64(seed);
        w.vice_rng = SeedableRng::seed_from_u64(seed);
        (w, m)
    }

    /// The chief keeps these many fighters and has a grown child and food to spare.
    fn guarded(w: &mut World, m: &[SimId], fighters: usize) {
        for &x in &m[1..=fighters] {
            let s = w.sim_mut(x);
            (s.role, s.retainer_of, s.patron) = (Some(Role::Fighter), Some(m[0]), Some(m[0]));
        }
        w.sim_mut(m[0]).store = 40.0;
        w.sim_mut(m[0]).children = vec![m[20]];
        w.sim_mut(m[20]).father = Some(m[0]);
    }

    #[test]
    fn whoever_is_played_does_not_hunt_down_a_rulers_killer() {
        let (mut w, m) = world(1);
        guarded(&mut w, &m, 4);
        crate::living::play_here(&mut w, m[20]);
        w.kill_by(m[0], DeathCause::Murder, None, None);
        assert_ne!(avenger(&w, m[0], m[10]), Some(m[20]));
    }

    #[test]
    fn whoever_is_played_does_not_yield_the_seat() {
        let (mut w, m) = world(1);
        guarded(&mut w, &m, 4);
        w.sim_mut(m[0]).age = 90 * 12;
        crate::living::play_here(&mut w, m[0]);
        for _ in 0..600 { month(&mut w); }
        assert_eq!(w.tribe.chief, Some(m[0]));
        assert_eq!(surrender(&w, m[0], (900.0, 1.0)), 0.0);
    }

    #[test]
    fn those_with_means_and_friends_are_watched_over() {
        let (mut w, m) = world(1);
        assert_eq!(ward(&w, m[0], &[]), Ward::default(), "nobody to stand by them");
        guarded(&mut w, &m, 4);
        let rich = ward(&w, m[0], &[]);
        assert!(rich.kept_off > 0.45 && rich.tasted > 0.5, "{rich:?}");
        assert!(rich.lets_by(true) < rich.lets_by(false), "somebody tastes the food");
        assert!(ward(&w, m[0], &[m[1], m[2]]).kept_off < rich.kept_off, "not those who are in on it");

        w.tribe.state.regime = Regime::Kingship;
        assert!(ward(&w, m[0], &[]).kept_off > rich.kept_off, "a king has more of them");
        w.tribe.state.regime = Regime::Chiefs;
        w.tribe.chief_since = w.month;
        assert!(ward(&w, m[0], &[]).kept_off < rich.kept_off, "and someone new fewer");
        w.tribe.chief_since = 0;
        w.sim_mut(m[0]).store = 0.0;
        let poor = ward(&w, m[0], &[]);
        assert!(poor.kept_off < rich.kept_off && poor.tasted == 0.0);
        for &x in &m[1..=4] {
            w.sim_mut(x).grievance = 2.0;
            violence::resent(&mut w, x, m[0], 0.9, Cause::Beaten);
        }
        assert!(ward(&w, m[0], &[]).kept_off < 0.6 * poor.kept_off, "nor can those be trusted who hate them");
    }

    #[test]
    fn a_ruler_can_keep_guards_and_forfeit_food_from_a_spouses_store() {
        let (mut w, m) = world(1);
        (w.cfg.household_stores, w.cfg.recourse) = (true, false);
        guarded(&mut w, &m, 4);
        let (ruler, husband) = (m[0], m[10]);
        w.sim_mut(ruler).sex = crate::sim::Sex::Female;
        w.sim_mut(husband).sex = crate::sim::Sex::Male;
        let rich = ward(&w, ruler, &[husband]);
        crate::marriage::marry(&mut w, husband, ruler);
        assert_eq!(w.sim(ruler).store, 0.0);
        assert_eq!(ward(&w, ruler, &[husband]), rich);
        assert!(rich.tasted > 0.0);
        (w.sim_mut(husband).grain, w.sim_mut(husband).coin) = (8.0, 12.0);
        forfeit(&mut w, ruler, m[11], m[12]);
        assert_eq!((w.stats.guards.forfeited, w.sim(husband).store), (20.0, 20.0));
        assert_eq!((w.sim(husband).grain, w.sim(husband).coin), (8.0, 12.0));
    }

    #[test]
    fn a_bound_convict_forfeits_only_their_own_goods() {
        let (mut w, m) = world(1);
        (w.cfg.household_stores, w.cfg.recourse) = (true, false);
        let (holder, slave, judge, victim) = (m[10], m[11], m[12], m[13]);
        w.sim_mut(holder).store = 40.0;
        w.sim_mut(slave).store = 4.0;
        w.sim_mut(slave).bond = Some(crate::bondage::Bond { holder, kind: crate::bondage::Kind::Slave, since: w.month, owed: 0.0 });
        forfeit(&mut w, slave, judge, victim);
        assert_eq!((w.stats.guards.forfeited, w.sim(slave).store, w.sim(holder).store), (2.0, 2.0, 40.0));
    }

    #[test]
    fn a_ruler_is_a_great_deal_more_dangerous_to_kill_than_anybody() {
        let (mut w, m) = world(1);
        guarded(&mut w, &m, 4);
        let (bold, meek) = (m[10], m[11]);
        w.sim_mut(bold).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(bold).traits.set(Trait::Loyalty, 0.0);
        let left = |w: &World, who, seat| dares(w, who, m[0], seat, ward(w, m[0], &[]), outcry(w, m[0]));
        assert!(left(&w, meek, false) < 0.3);
        assert!(left(&w, bold, true) > 1.4 * left(&w, bold, false), "those who would have the seat fear less");
        assert!(left(&w, bold, true) > left(&w, meek, true));
        assert_eq!((Watch::default().dares_openly(&w, meek, m[12]), price(&w, m[12])), (1.0, 1.0), "nobody else is any different");
        assert!(price(&w, m[0]) > 2.0);
        assert!(Watch::default().dares_openly(&w, m[0], meek) < 1.0, "nor does a ruler go brawling");
        // Someone hated, without anybody, is in danger as ever.
        let guarded = left(&w, meek, false);
        w.sim_mut(m[0]).children.clear();
        w.sim_mut(m[20]).father = None;
        for &x in &m[1..] {
            w.sim_mut(x).grievance = 3.0;
        }
        assert!(left(&w, meek, false) > 2.0 * guarded);
    }

    #[test]
    fn an_heir_hunts_down_whoever_killed_a_ruler() {
        let (mut found, mut hushed, mut paid) = (0, 0, 0);
        for seed in 0..60 {
            let (mut w, m) = world(seed);
            guarded(&mut w, &m, 4);
            w.sim_mut(m[10]).grain = 8.0;
            assert_eq!(avenger(&w, m[0], m[10]), None, "the ruler lives");
            w.kill_by(m[0], DeathCause::Murder, None, None);
            assert_eq!(avenger(&w, m[0], m[10]), Some(m[20]));
            assert_ne!(avenger(&w, m[0], m[20]), Some(m[20]), "nobody judges themselves");
            hushed += finds_out(&mut w, m[0], m[10], &[m[20]], false) as u32;
            found += finds_out(&mut w, m[0], m[10], &[], false) as u32;
            let verdict = crime::denounce(&mut w, m[10], m[0], crime::Deed::Killing);
            if verdict == crime::Verdict::Convicted {
                paid += 1;
                assert!(w.sim(m[10]).grain < 4.1 && w.stats.guards.sentenced == 1, "it costs them");
                assert!(!w.sim(m[10]).alive || w.exiles.iter().any(|e| e.0 == m[10]) || w.sim(m[10]).beaten_until > w.month);
            }
        }
        assert!(found > 25 && hushed == 0 && paid > 40, "{found} {hushed} {paid}");
    }

    #[test]
    fn whoever_has_far_more_people_is_out_of_reach() {
        let (mut w, m) = world(1);
        guarded(&mut w, &m, 0);
        for &x in &m[21..] {
            w.sim_mut(x).patron = Some(m[10]);
        }
        w.kill_by(m[0], DeathCause::Murder, None, None);
        assert_eq!(avenger(&w, m[0], m[10]), None);
        assert_eq!(avenger(&w, m[0], m[11]), Some(m[20]));
    }

    #[test]
    fn the_old_hand_over_to_a_grown_child_and_the_young_do_not() {
        let after = |years: u32, child: bool| {
            let (mut w, m) = world(1);
            guarded(&mut w, &m, 4);
            w.sim_mut(m[0]).age = years * 12;
            if !child {
                w.sim_mut(m[0]).children.clear();
            }
            for _ in 0..600 {
                if w.stats.guards.abdicated == 0 {
                    month(&mut w);
                }
            }
            (w, m)
        };
        let (w, m) = after(70, true);
        assert_eq!((w.tribe.chief, w.stats.guards.abdicated), (Some(m[20]), 1));
        assert!(w.sim(m[0]).alive && w.sim(m[20]).store == 40.0 && w.sim(m[1]).patron == Some(m[20]));
        assert_eq!(w.stats.guards.ends[0][End::Left as usize], 1);
        let (w, m) = after(70, false);
        assert_eq!(w.tribe.chief, Some(m[0]), "there is nobody to leave it to");
        let (w, m) = after(35, true);
        assert_eq!(w.tribe.chief, Some(m[0]));
    }

    #[test]
    fn only_a_ruler_somebody_set_out_to_kill_was_murdered() {
        let ended_as = |w: &World| {
            let ends = w.stats.guards.ends[Regime::Chiefs as usize];
            assert_eq!(ends.iter().sum::<u32>(), 1);
            [End::Murdered, End::Attacking, End::Clash].into_iter().find(|&e| ends[e as usize] == 1)
        };
        // The chief goes for someone, or someone for the chief, until the chief is dead.
        let brawl = |attacking: bool| {
            (0..400).find_map(|seed| {
                let (mut w, m) = world(seed);
                w.rng = SeedableRng::seed_from_u64(seed);
                let (a, b) = if attacking { (m[0], m[1]) } else { (m[1], m[0]) };
                w.sim_mut(a).traits.set(Trait::Strength, if attacking { 0.0 } else { 100.0 });
                violence::resent(&mut w, a, b, 1.0, Cause::Killed(m[2]));
                let grudge = w.sim(a).grudges[0];
                violence::attack(&mut w, a, b, grudge, &m, &m, true);
                (!w.sim(m[0]).alive).then(|| {
                    ended(&mut w, m[0], 12);
                    ended_as(&w)
                })
            })
        };
        assert_eq!(brawl(true), Some(Some(End::Attacking)), "they had it coming to them");
        assert_eq!(brawl(false), Some(Some(End::Murdered)));
        let (mut w, m) = world(1);
        w.kill_by(m[0], DeathCause::Murder, None, None);
        ended(&mut w, m[0], 12);
        assert_eq!(ended_as(&w), Some(End::Murdered), "in secret");
        assert!(line(&w).contains("100% by murder, 0% killed going for someone"), "{}", line(&w));
    }

    #[test]
    fn a_hated_ruler_runs_and_an_outnumbered_one_gives_way() {
        let (mut w, m) = world(1);
        for &x in &m[1..] {
            w.sim_mut(x).grievance = 4.0;
        }
        for &x in &m[2..9] {
            w.sim_mut(x).patron = Some(m[1]);
        }
        for _ in 0..600 {
            if w.stats.guards.fled == 0 {
                month(&mut w);
            }
        }
        assert_eq!((w.tribe.chief, w.stats.guards.fled), (Some(m[1]), 1));
        assert_eq!(w.exiles, [(m[0], w.tribe.id)]);

        let yields = |odds: f32| {
            let given = |seed| {
                let (mut w, m) = world(seed);
                gives_way(&mut w, m[0], m[1], (odds * 100.0, 100.0))
            };
            (0..60).filter(|&s| given(s)).count()
        };
        assert_eq!(yields(1.0), 0, "nobody gives way to someone no stronger");
        assert!(yields(3.0) > 20, "{}", yields(3.0));
    }

    #[test]
    fn a_child_with_a_bad_name_is_passed_over() {
        let (mut w, m) = world(1);
        w.tribe.state.regime = Regime::Kingship;
        w.sim_mut(m[0]).children = vec![m[20], m[21]];
        (w.sim_mut(m[20]).age, w.sim_mut(m[20]).infamy) = (420, 0.8);
        assert_eq!(statecraft::named(&w), Some(m[21]));
        passed_over(&mut w, m[21]);
        assert!(w.stats.guards.passed_over == 1 && w.sim(m[20]).grievance > 0.0);
        w.sim_mut(m[21]).infamy = 0.8;
        assert_eq!(statecraft::named(&w), Some(m[20]), "when both have, the elder follows after all");
        w.cfg.guards = false;
        w.sim_mut(m[21]).infamy = 0.0;
        assert_eq!(statecraft::named(&w), Some(m[20]));
    }

    /// Three heads of twelve or so each, whom any way of ruling could put into the seat: the ruler, `m[15]` and `m[30]`.
    fn ruled(regime: Regime) -> (World, Vec<SimId>) {
        let (mut w, m) = world(1);
        (w.cfg.belief, w.cfg.camps) = (true, true);
        w.tribe.state.regime = regime;
        w.tribe.faith = 1;
        w.tribe.gods.clear();
        let id = w.tribe.id;
        for (k, &x) in m.iter().enumerate() {
            let head = [m[0], m[15], m[30]][k * 3 / m.len()];
            let s = w.sim_mut(x);
            (s.faith, s.camp, s.patron) = (1, k * 3 / m.len(), (x != head).then_some(head));
        }
        for (n, head) in [m[0], m[15], m[30]].into_iter().enumerate() {
            w.sim_mut(head).role = Some(Role::Priest);
            w.sim_mut(head).norms[culture::FAITH] = 1.0 - 0.1 * n as f32;
            w.noble_houses.push(NobleHouse { id: n as u32, name: "Ash".into(), founder: head, head, tribe: id, founded: 0, ended: None, members: vec![head, m[35 + n]], horses: 0, chariots: 0, chiefs: 0, peak: 2, lands: Vec::new(), slight: 0.0 });
        }
        (w, m)
    }

    #[test]
    fn a_way_of_ruling_outlives_a_ruler_who_goes() {
        for regime in [Regime::Temple, Regime::Council, Regime::League] {
            for hated in [false, true] {
                let (mut w, m) = ruled(regime);
                if hated {
                    m[1..].iter().for_each(|&x| w.sim_mut(x).grievance = 4.0);
                } else {
                    w.sim_mut(m[0]).age = 70 * 12;
                }
                for _ in 0..600 {
                    if w.tribe.chief == Some(m[0]) {
                        month(&mut w);
                    }
                }
                let next = w.tribe.chief.expect("there is always one");
                assert!(next != m[0] && [m[15], m[30]].contains(&next), "{regime:?} {hated}: {next}");
                assert_eq!((w.stats.guards.fled, w.stats.guards.abdicated), (hated as u32, !hated as u32), "{regime:?}");
                assert_eq!((w.tribe.state.regime, w.stats.statecraft.overthrown), (regime, 0), "they are ruled as before");
            }
        }
        // The high priestess would still be the most devout, were she not to go.
        let (w, m) = ruled(Regime::Temple);
        assert_eq!((statecraft::named(&w), statecraft::named_after(&w, Some(m[0]))), (Some(m[0]), Some(m[15])));
    }

    #[test]
    fn a_single_conviction_months_ago_costs_an_heir_the_seat() {
        let convicted = |months: u32, hated: bool| {
            let (mut w, m) = world(1);
            w.tribe.state.regime = Regime::Kingship;
            w.tribe.customs[culture::HARSHNESS] = 0.0;
            w.sim_mut(m[0]).children = vec![m[20], m[21], m[22]];
            (w.sim_mut(m[20]).age, w.sim_mut(m[21]).age) = (440, 420);
            crime::sentence(&mut w, m[20], m[30], crime::Deed::Food(1.0), m[0]);
            assert!((w.sim(m[20]).infamy - 0.4).abs() < 1e-5 && w.sim(m[20]).alive);
            // As it fades (see `crime`).
            (0..months).for_each(|_| w.sim_mut(m[20]).infamy *= 0.98);
            if hated {
                m[1..].iter().for_each(|&x| w.sim_mut(x).grievance = 4.0);
            } else {
                w.sim_mut(m[0]).age = 70 * 12;
            }
            let bore = w.sim(m[20]).grievance;
            for _ in 0..600 {
                if w.tribe.chief == Some(m[0]) {
                    month(&mut w);
                }
            }
            let spurned = w.sim(m[20]).grievance > bore;
            assert_eq!(w.chronicle.iter().filter(|e| e.text.contains("too bad a name")).count(), spurned as usize);
            (w.tribe.chief == Some(m[21]), w.stats.guards.passed_over, spurned)
        };
        for hated in [false, true] {
            assert_eq!(convicted(6, hated), (true, 1, true), "{hated}");
            assert_eq!(convicted(48, hated), (false, 0, false), "it is forgotten in time");
        }
    }

    #[test]
    fn a_prince_who_kills_the_king_does_not_shame_the_bereaved() {
        let (mut w, m) = world(1);
        w.tribe.state.regime = Regime::Kingship;
        let (king, prince, sister, queen, grandchild) = (m[0], m[20], m[21], m[22], m[23]);
        (w.sim_mut(king).children, w.sim_mut(king).partner) = (vec![prince, sister], Some(queen));
        (w.sim_mut(queen).children, w.sim_mut(queen).partner) = (vec![prince, sister], Some(king));
        for c in [prince, sister] {
            (w.sim_mut(c).father, w.sim_mut(c).mother) = (Some(king), Some(queen));
        }
        (w.sim_mut(prince).children, w.sim_mut(grandchild).father) = (vec![grandchild], Some(prince));
        m.iter().for_each(|&x| w.sim_mut(x).prestige = 10.0);
        w.kill_by(king, DeathCause::Murder, None, None);
        crime::sentence(&mut w, prince, king, crime::Deed::Killing, m[30]);
        assert_eq!(w.stats.guards.sentenced, 1);
        for x in [sister, queen] {
            assert_eq!((w.sim(x).infamy, w.sim(x).prestige), (0.0, 10.0), "they lost him as well");
        }
        assert!(w.sim(grandchild).infamy > 0.0 && w.sim(grandchild).prestige < 10.0, "the prince's own house pays for it");
    }

    #[test]
    fn someone_from_abroad_has_only_the_guards_to_fear() {
        let (mut killed, mut tries) = (0, 0);
        for seed in 0..40 {
            let cfg = Config { founding_tribes: 2, starting_population: 40, crime: true, guards: true, ..Config::bare() };
            let mut w = World::new(cfg, 4);
            for s in &mut w.sims {
                (s.partner, s.patron, s.age, s.mother, s.father) = (None, None, 400, None, None);
                (s.wives, s.children) = (Vec::new(), Vec::new());
                Trait::ALL.into_iter().for_each(|t| s.traits.set(t, 50.0));
            }
            w.month = 120;
            w.rng = SeedableRng::seed_from_u64(seed);
            let (ours, theirs) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
            let (foe, ruler, heir) = (ours[0], theirs[0], theirs[1]);
            (w.tribes[1].chief, w.tribes[1].last_chief) = (Some(ruler), Some(ruler));
            (w.sim_mut(ruler).children, w.sim_mut(heir).father) = (vec![heir], Some(ruler));
            w.sim_mut(foe).traits.set(Trait::Strength, 100.0);
            let kept = ward(&w, ruler, &[]);
            assert!(kept.kept_off > 0.0 && dares_abroad(&w, foe, ruler) == kept.lets_by(false));
            assert!(dares(&w, foe, ruler, false, kept, outcry(&w, ruler)) < dares_abroad(&w, foe, ruler), "at home they would be judged");
            assert_eq!(dares_abroad(&w, foe, theirs[2]), 1.0);
            for _ in 0..400 {
                if w.stats.attacks_abroad == 0 {
                    violence::resent(&mut w, foe, ruler, 1.0, Cause::Beaten);
                    violence::blood_stage(&mut w);
                }
            }
            tries += w.stats.attacks_abroad;
            killed += (w.sim(ruler).death == Some(DeathCause::Violence)) as u32;
            assert_eq!((w.stats.guards.hunted, w.stats.guards.sentenced, w.stats.accusations), (0, 0, 0), "nobody there can judge them");
        }
        assert!(tries > 30 && killed > 0, "{tries} {killed}");
    }

    #[test]
    fn a_ruler_who_fled_is_gone_from_their_people() {
        for outcasts in [false, true] {
            let (mut w, m) = world(1);
            (w.cfg.camps, w.cfg.outcasts) = (outcasts, outcasts);
            run_for_it(&mut w, m[0]);
            let next = w.tribe.chief;
            assert!(next.is_some() && next != Some(m[0]) && w.exiles == [(m[0], w.tribe.id)]);
            // As it is once every tribe has had its month.
            w.activate(0);
            crate::intertribal::exile(&mut w);
            assert!(w.exiles.is_empty() && w.tribes[0].chief == next);
            if outcasts {
                assert!(w.sim(m[0]).alive && !w.tribes[0].members.contains(&m[0]));
                assert!(w.tribes[1].outcast.is_some() && w.tribes[1].members.contains(&m[0]), "they live on in the wild");
            } else {
                assert!(!w.sim(m[0]).alive && w.stats.exiles_lost == 1, "nobody took them in");
            }
        }
    }

    #[test]
    fn whoever_would_do_it_does_not_stand_in_their_own_way() {
        let (mut w, m) = world(1);
        guarded(&mut w, &m, 4);
        let watch = Watch::default();
        let (all, cry) = (ward(&w, m[0], &[]), outcry(&w, m[0]));
        assert_eq!(watch.dares(&w, m[10], m[0], false), dares(&w, m[10], m[0], false, all, cry));
        assert_eq!(watch.dares(&w, m[1], m[0], false), dares(&w, m[1], m[0], false, ward(&w, m[0], &[m[1]]), cry));
        assert!(watch.dares(&w, m[1], m[0], false) > watch.dares(&w, m[10], m[0], false));
    }

    #[test]
    fn without_guards_nothing_is_drawn_and_nobody_is_any_safer() {
        let (mut w, m) = world(1);
        guarded(&mut w, &m, 4);
        w.cfg.guards = false;
        w.sim_mut(m[0]).age = 75 * 12;
        let was = w.guards_rng.clone();
        for _ in 0..200 {
            month(&mut w);
        }
        assert!(!gives_way(&mut w, m[0], m[1], (900.0, 1.0)));
        assert_eq!((Watch::default().dares_openly(&w, m[10], m[0]), price(&w, m[0]), stands(&w, m[0], m[10]), severity(&w, m[0])), (1.0, 1.0, 0.0, 0.0));
        w.kill_by(m[0], DeathCause::Murder, None, None);
        assert!(!finds_out(&mut w, m[0], m[10], &[], false) && avenger(&w, m[0], m[10]).is_none());
        assert_eq!(w.guards_rng, was);

        // A whole world of it.
        let cfg = Config { grid: 6, years: 40, farming_tribes: 1, founding_tribes: 2, guards: false, ..Config::default() };
        let mut w = World::new(cfg, 3);
        let was = w.guards_rng.clone();
        w.run_while(|_| true);
        assert_eq!(w.guards_rng, was);
        assert_eq!((w.stats.guards.tried, w.stats.guards.abdicated, w.stats.guards.gave_way, w.stats.guards.fled), (0, 0, 0, 0));
    }

    #[test]
    fn switched_off_nothing_changes() {
        // What these worlds came to before rulers had guards (at cb2e540).
        for (seed, was) in [(3, 0x362e_3bdd_u32), (8, 0xc116_ce6c)] {
            let mut w = World::new(Config { grid: 6, across_km: 32.0, capacity: 75.0, years: 80, founding_tribes: 2, farming_tribes: 2, starting_population: 60, crime: true, murder: true, challenges: true, breakups: true, camps: true, specialists: true, hierarchy: true, belief: true, crowns: true, statecraft: true, outcasts: true, guards: false, ..Config::bare() }, seed);
            let untouched = w.guards_rng.clone();
            w.run_while(|_| true);
            assert_eq!(w.fingerprint(), was, "seed {seed}: {:08x}", w.fingerprint());
            assert!(w.guards_rng == untouched && w.stats.reigns.len() > 3, "{}", w.stats.reigns.len());
        }
    }
}
