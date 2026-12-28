//! Crackdowns: people band together against a boss who has gone too far.
//!
//! Everyone a gang has robbed, squeezed or beaten holds it against the boss.
//! When there are enough of them, somebody calls them together: the chief,
//! whom a rising boss threatens as well, or another head with a score to
//! settle, who does not wait for a chief that is the boss, or lives off one.
//! They only move if they think they can win. A boss who is beaten is punished
//! as the tribe's customs have it, and the gang is broken up. A gang that
//! holds may put its boss in the chief's seat.

use crate::bosses;
use crate::camp;
use crate::combat;
use crate::crews;
use crate::crime;
use crate::culture;
use crate::genes::Trait;
use crate::guards;
use crate::politics;
use crate::sim::{DeathCause, SimId};
use crate::social;
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;

/// Monthly chance that someone with every reason to, and sure to win, calls
/// people together.
const CALL: f32 = 0.3;
/// Least odds anyone dares to move at.
const NERVE: f32 = 0.7;
/// How much of a chief's zeal is left against a boss who answers to them.
const ON_THE_TAKE: f32 = 0.3;
/// How far people come along for a grudge, for the chief's word, and to stand
/// by someone they answer to.
const FOR_A_GRUDGE: f32 = 1.5;
const FOR_THE_CHIEF: f32 = 0.25;
const FOR_A_PATRON: f32 = 0.7;
/// Weaker grudges than this start nothing.
const SORE: f32 = 0.15;
/// Odds from which a boss may give in without a fight.
const HOPELESS: f32 = 2.0;
/// Chance that a loser's ally dies, and that the one who called for it dies if it fails.
const ALLY_DEATH: f64 = 0.05;
const CALLER_DEATH: f64 = 0.15;
/// Severity from which a beaten boss is driven out, or put to death.
const EXILE: f32 = 0.35;
const DEATH: f32 = 0.75;
const LEEWAY: f32 = 0.2;
/// Share of a beaten boss's food that goes to those they wronged.
const GIVEN_BACK: f32 = 0.5;
/// How a gang takes it out on whoever moved against it.
const BITTER: f32 = 0.5;

/// What came of crackdowns, over a run.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub called: u32,
    pub by_chief: u32,
    /// Those against a boss who was the chief.
    pub against_chief: u32,
    pub won: u32,
    pub gave_in: u32,
    /// What became of the beaten bosses.
    pub killed: u32,
    pub driven_out: u32,
    pub let_off: u32,
    /// Failed crackdowns after which the boss became chief.
    pub seized: u32,
    pub fallen: u32,
}

/// People on one side, with the chance that each turns up, and what all of them
/// can be expected to bring in fighting strength.
pub(crate) struct Side {
    pub(crate) who: Vec<(SimId, f32)>,
    pub(crate) strength: f32,
}

impl Side {
    pub(crate) fn of(world: &World, leader: SimId, who: Vec<(SimId, f32)>) -> Side {
        let division = world.tribe.customs[culture::DIVISION];
        let power = |x: SimId| social::fighting_power(world, world.sim(x), division);
        let strength = power(leader) + who.iter().map(|&(x, p)| p * power(x)).sum::<f32>();
        Side { who, strength }
    }

    /// Those who do turn up.
    pub(crate) fn turn_up(&self, world: &mut World) -> Vec<SimId> {
        self.who.iter().filter(|w| world.rng.gen_bool(w.1.clamp(0.0, 1.0) as f64)).map(|w| w.0).collect()
    }
}

/// How much someone holds against someone else.
fn sore(world: &World, who: SimId, against: SimId) -> f32 {
    world.sim(who).grudges.iter().filter(|g| g.against == against).map(|g| g.weight).fold(0.0, f32::max)
}

/// Able to fight, and close enough to.
fn fit(world: &World, leader: SimId, x: SimId) -> bool {
    let s = world.sim(x);
    !crate::living::is(world, x) && s.alive && !s.sits_out && !s.is_bound(world.month) && camp::within_reach(world, leader, x)
}

/// Those who would stand by a boss against anyone who is nothing to them: the gang, their
/// other followers and close kin, with the chance that each does and the strength they have.
pub(crate) struct Backers {
    alone: f32,
    who: Vec<(SimId, f32, f32)>,
}

impl Backers {
    pub(crate) fn of(world: &World, adults: &[SimId], c: usize) -> Self {
        let boss = world.crews[c].leader;
        let division = world.tribe.customs[culture::DIVISION];
        let power = |x: SimId| social::fighting_power(world, world.sim(x), division);
        let stands = |x: SimId| {
            let s = world.sim(x);
            if x == boss || !fit(world, boss, x) {
                return None;
            }
            let gang = crews::of(world, x) == Some(c);
            let kin = social::close_kin(s, world.sim(boss));
            if !(gang || kin || social::patrons_of(world, x).any(|p| p == boss)) {
                return None;
            }
            let loyal = (s.t(Trait::Loyalty) / 100.0 + if gang { 0.2 } else { 0.0 }) / (1.0 + s.grievance);
            let family = if kin { social::kin_join_chance(world, s) } else { 0.0 };
            Some((x, loyal.max(family).min(1.0), power(x)))
        };
        Backers { alone: power(boss), who: adults.iter().filter_map(|&x| stands(x)).collect() }
    }

    /// Those of them who would stand by the boss against one foe.
    fn against<'a>(&'a self, world: &'a World, foe: SimId) -> impl Iterator<Item = &'a (SimId, f32, f32)> + 'a {
        self.who.iter().filter(move |x| x.0 != foe && !social::close_kin(world.sim(x.0), world.sim(foe)))
    }

    /// What they and the boss can be expected to bring against one foe.
    pub(crate) fn strength(&self, world: &World, foe: SimId) -> f32 {
        self.alone + self.against(world, foe).map(|x| x.1 * x.2).sum::<f32>()
    }

    pub(crate) fn side(&self, world: &World, foe: SimId) -> Side {
        Side { who: self.against(world, foe).map(|x| (x.0, x.1)).collect(), strength: self.strength(world, foe) }
    }
}

/// Those who would stand by a boss against someone.
pub(crate) fn guard(world: &World, adults: &[SimId], c: usize, foe: SimId) -> Side {
    Backers::of(world, adults, c).side(world, foe)
}

/// Those who would come if `caller` called them against a boss.
fn posse(world: &World, adults: &[SimId], c: usize, caller: SimId) -> Side {
    let boss = world.crews[c].leader;
    let chief = world.tribe.chief == Some(caller);
    let comes = |x: SimId| {
        let s = world.sim(x);
        if x == boss || x == caller || crews::of(world, x) == Some(c) || !fit(world, caller, x) || social::close_kin(s, world.sim(boss)) {
            return None;
        }
        let tie = crime::bond(world, x, boss);
        let word = if chief { FOR_THE_CHIEF * (0.5 + world.tribe.cohesion) } else { 0.0 };
        let below = social::patrons_of(world, x).any(|p| p == caller);
        let duty = if below { FOR_A_PATRON * s.t(Trait::Loyalty) / 100.0 / (1.0 + s.grievance) } else { 0.0 };
        let family = if social::close_kin(s, world.sim(caller)) { social::kin_join_chance(world, s) } else { 0.0 };
        let chance = (FOR_A_GRUDGE * sore(world, x, boss)).max(word).max(duty).max(family) * (1.0 - tie);
        (chance > 0.0).then_some((x, chance.min(1.0)))
    };
    Side::of(world, caller, adults.iter().filter_map(|&x| comes(x)).collect())
}

/// How much someone wants to see a boss gone, 0 to 1.
fn motive(world: &World, caller: SimId, boss: SimId, wronged: f32, threat: f32) -> f32 {
    let s = world.sim(caller);
    let own = sore(world, caller, boss) * (0.5 + s.t(Trait::Ambition) / 100.0);
    if world.tribe.chief != Some(caller) {
        return own.min(1.0);
    }
    // A chief answers for the peace, and has a seat to lose.
    let kept = if social::patrons_of(world, boss).any(|p| p == caller) { ON_THE_TAKE } else { 1.0 };
    let duty = wronged * (0.5 + 0.5 * s.t(Trait::Generosity) / 100.0);
    own.max(kept * (duty + 0.5 * threat)).min(1.0)
}

/// A month's crackdowns in the active tribe: at most one.
pub fn month(world: &mut World, adults: &[SimId]) {
    if !world.cfg.crackdowns {
        return;
    }
    let adults: Vec<SimId> = adults.iter().copied().filter(|&id| world.sim(id).alive).collect();
    let gangs: Vec<usize> = bosses::gangs(world, &adults);
    for c in gangs {
        let boss = world.crews[c].leader;
        let angry: Vec<SimId> = adults.iter().copied().filter(|&x| sore(world, x, boss) >= SORE).collect();
        // A quarter of the tribe up in arms is as bad as it gets.
        let wronged = (4.0 * angry.iter().map(|&x| sore(world, x, boss)).sum::<f32>() / adults.len() as f32).min(1.0);
        let chief = world.tribe.chief.filter(|&x| x != boss && adults.contains(&x));
        let mut callers = angry;
        callers.extend(chief);
        callers.sort_unstable();
        callers.dedup();
        callers.retain(|&x| crews::of(world, x) != Some(c) && fit(world, boss, x) && !social::close_kin(world.sim(x), world.sim(boss)));
        if callers.is_empty() {
            continue;
        }
        let backers = Backers::of(world, &adults, c);
        for caller in callers {
            let ours = posse(world, &adults, c, caller);
            let theirs = backers.side(world, caller);
            let odds = ours.strength / theirs.strength.max(1.0);
            if odds < NERVE {
                continue;
            }
            let threat = (theirs.strength / ours.strength.max(1.0)).min(1.0);
            let chance = CALL * motive(world, caller, boss, wronged, threat) * (odds / HOPELESS).min(1.0);
            if world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
                march(world, &adults, c, caller, &ours, &theirs);
                return;
            }
        }
    }
}

/// `caller` and whoever comes along go for a boss.
fn march(world: &mut World, adults: &[SimId], c: usize, caller: SimId, ours: &Side, theirs: &Side) {
    let boss = world.crews[c].leader;
    let boss_was_chief = world.tribe.chief == Some(boss);
    let by_chief = world.tribe.chief == Some(caller);
    let tally = &mut world.stats.crackdowns;
    tally.called += 1;
    tally.by_chief += by_chief as u32;
    tally.against_chief += boss_was_chief as u32;
    // A boss with ears close to the caller has the whole gang waiting, and a caller
    // with someone inside the gang comes when the boss is alone (see `spies`).
    let tipped = crate::spies::tipped(world, boss, caller, &ours.who);
    let with = ours.turn_up(world);
    let against = if tipped { theirs.who.iter().map(|w| w.0).collect() } else { theirs.turn_up(world) };
    let against = crate::spies::caught_short(world, c, caller, against);
    let (own, other) = (backing(world, &with), backing(world, &against));
    // Hopelessly outnumbered, the less proud give in.
    let meek = 1.0 - world.sim(boss).t(Trait::Ambition) / 100.0;
    let gives_in = with.len() as f32 >= HOPELESS * (against.len() + 1) as f32 && world.rng.gen_bool(meek.clamp(0.0, 1.0) as f64);
    let held = !gives_in && combat::duel_with_backing(&world.sims[boss as usize], other, &world.sims[caller as usize], own, &mut world.rng);
    let tribe = world.tribe.id;
    let who = if by_chief { format!("{}, chief of the {},", person(caller), people(tribe)) } else { person(caller) };
    let gang = if boss_was_chief { format!("{}, their own chief,", person(boss)) } else { person(boss) };
    let n = with.len() + 1;
    let went = if n == 1 { "went alone".to_string() } else { format!("led {n}") };
    if held {
        let text = format!("{who} {went} against {gang} and the gang, and was beaten back");
        world.chronicle(ChronicleKind::Blood, 2, tribe, text);
        losses(world, &with, boss);
        hold(world, c, caller, by_chief);
        return;
    }
    world.stats.crackdowns.won += 1;
    world.stats.crackdowns.gave_in += gives_in as u32;
    let how = if gives_in { "who gave in without a fight" } else { "and broke up the gang" };
    world.chronicle(ChronicleKind::Blood, 2, tribe, format!("{who} {went} against {gang} {how}"));
    if !gives_in {
        losses(world, &against, caller);
    }
    world.sim_mut(caller).prestige += n as f32;
    give_back(world, adults, c);
    disband(world, adults, c);
    if boss_was_chief {
        politics::seat_winner(world, caller);
    }
    sentence(world, boss, caller);
    for &x in adults {
        crime::satisfied(world, x, boss);
    }
}

/// What people bring to a duel fought by their leader.
pub(crate) fn backing(world: &World, side: &[SimId]) -> f32 {
    let division = world.tribe.customs[culture::DIVISION];
    side.iter().map(|&x| social::fighting_power(world, world.sim(x), division)).sum::<f32>() / politics::POWER_PER_ROLL_BONUS
}

fn losses(world: &mut World, losers: &[SimId], winner: SimId) {
    for &x in losers {
        if world.rng.gen_bool(ALLY_DEATH) {
            world.stats.crackdowns.fallen += 1;
            guards::fell(world, x, guards::End::Gangs);
            world.kill_by(x, DeathCause::Violence, Some(winner), Some("when people rose against a gang".into()));
        }
    }
}

/// The gang held. Whoever moved against it pays for that, and a boss with the
/// ambition takes the seat of a chief who tried.
fn hold(world: &mut World, c: usize, caller: SimId, by_chief: bool) {
    let boss = world.crews[c].leader;
    let was_chief = world.tribe.chief == Some(caller);
    violence::resent(world, boss, caller, BITTER, Cause::Beaten);
    if by_chief && world.sim(boss).t(Trait::Ambition) > 50.0 && politics::seat_winner(world, boss) {
        world.stats.crackdowns.seized += 1;
        let tribe = world.tribe.id;
        world.chronicle(ChronicleKind::Leadership, 3, tribe, format!("{} and their gang took over the {}", person(boss), people(tribe)));
    }
    if world.rng.gen_bool(CALLER_DEATH) {
        world.stats.crackdowns.fallen += 1;
        if was_chief && world.sim(caller).alive {
            world.stats.guards.in_fights.insert(caller, guards::End::Gangs);
        }
        world.kill_by(caller, DeathCause::Violence, Some(boss), Some("after moving against a gang".into()));
    } else {
        world.sim_mut(caller).beaten_until = world.month + 1 + crime::BEATEN_MONTHS;
        violence::resent(world, caller, boss, BITTER, Cause::Beaten);
    }
}

/// Half the boss's food goes to those they robbed or squeezed.
fn give_back(world: &mut World, adults: &[SimId], c: usize) {
    let boss = world.crews[c].leader;
    let wronged: Vec<SimId> = adults.iter().copied().filter(|&x| x != boss && world.sim(x).alive && (world.sim(x).protector == Some(c as u32) || sore(world, x, boss) >= SORE)).collect();
    if wronged.is_empty() {
        return;
    }
    let food = GIVEN_BACK * world.sim(boss).store;
    world.sim_mut(boss).store -= food;
    for &x in &wronged {
        let keeper = crate::household::larder(world, x);
        world.sim_mut(keeper).store += food / wronged.len() as f32;
    }
}

/// A gang is no more, and nobody pays it.
pub(crate) fn disband(world: &mut World, adults: &[SimId], c: usize) {
    for m in std::mem::take(&mut world.crews[c].members) {
        world.sim_mut(m).crew = None;
    }
    world.crews[c].ended = Some(world.month);
    for &x in adults {
        if world.sim(x).protector == Some(c as u32) {
            world.sim_mut(x).protector = None;
        }
    }
}

/// What becomes of a beaten boss: the harsher the tribe and the worse their
/// name, the worse.
fn sentence(world: &mut World, boss: SimId, judge: SimId) {
    let s = world.sim(boss);
    if !s.alive {
        return;
    }
    let severity = world.tribe.customs[culture::HARSHNESS] + 0.3 * s.infamy + world.rng.gen_range(-LEEWAY..=LEEWAY);
    let bound = world.sim(boss).is_bound(world.month);
    let s = world.sim_mut(boss);
    s.convictions += 1;
    s.infamy = s.infamy.max(0.5);
    if severity >= DEATH {
        world.stats.crackdowns.killed += 1;
        world.kill_by(boss, DeathCause::Punishment, Some(judge), Some("for the thefts of their gang".into()));
    } else if severity >= EXILE && !bound {
        world.stats.crackdowns.driven_out += 1;
        world.exiles.push((boss, world.tribe.id));
    } else {
        world.stats.crackdowns.let_off += 1;
        world.sim_mut(boss).beaten_until = world.month + 1 + crime::BEATEN_MONTHS;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bosses::tests::world;

    /// A boss with four loyal followers, and some others who were robbed.
    fn gang(n: u32, seed: u64, sore: f32) -> (World, Vec<SimId>, usize) {
        let (mut w, m) = world(n, seed);
        let c = bosses::enlist(&mut w, m[0], &m[1..5], 0.0);
        for &x in &m[5..] {
            violence::resent(&mut w, x, m[0], sore, Cause::Robbed);
        }
        (w, m, c)
    }

    fn called(n: u32, sore: f32, chief: bool) -> Tally {
        let mut t = Tally::default();
        for seed in 0..80 {
            let (mut w, m, _) = gang(n, seed, sore);
            w.tribe.chief = chief.then_some(m[6]);
            month(&mut w, &m);
            t.called += w.stats.crackdowns.called;
            t.by_chief += w.stats.crackdowns.by_chief;
            t.won += w.stats.crackdowns.won;
        }
        t
    }

    #[test]
    fn whoever_is_played_does_not_turn_out_for_a_crackdown() {
        let (mut w, m, c) = gang(12, 1, 1.0);
        assert!(posse(&w, &m, c, m[5]).who.iter().any(|x| x.0 == m[6]));
        crate::living::play_here(&mut w, m[6]);
        assert!(!posse(&w, &m, c, m[5]).who.iter().any(|x| x.0 == m[6]));
        assert!(!fit(&w, m[0], m[6]));
    }

    #[test]
    fn a_chief_who_dies_moving_against_a_gang_was_not_murdered() {
        let died = (0..200).any(|seed| {
            let (mut w, m, c) = gang(20, seed, 0.5);
            w.tribe.chief = Some(m[6]);
            hold(&mut w, c, m[6], true);
            if w.sim(m[6]).alive {
                return false;
            }
            guards::ended(&mut w, m[6], 12);
            let ends = w.stats.guards.ends[w.tribe.state.regime as usize];
            assert_eq!((ends[guards::End::Gangs as usize], ends[guards::End::Murdered as usize]), (1, 0));
            true
        });
        assert!(died);
    }

    #[test]
    fn the_wronged_move_when_there_are_enough_of_them() {
        assert_eq!(called(20, 0.0, false).called, 0, "no complaints");
        assert_eq!(called(7, 0.5, false).called, 0, "too few to dare");
        let many = called(20, 0.5, false);
        assert!(many.called > 20 && many.won > many.called / 2, "{many:?}");
        assert!(called(20, 0.3, true).by_chief > 5);
    }

    #[test]
    fn a_beaten_gang_is_broken_up_and_gives_back() {
        let (mut won, mut held) = (0, 0);
        for seed in 0..60 {
            let (mut w, m, c) = gang(20, seed, 0.6);
            w.sim_mut(m[0]).store = 40.0;
            w.sim_mut(m[19]).store = 0.0;
            w.sim_mut(m[19]).protector = Some(c as u32);
            w.tribe.chief = Some(m[0]);
            let (ours, theirs) = (posse(&w, &m, c, m[5]), guard(&w, &m, c, m[5]));
            assert_eq!(theirs.who.len(), 4);
            w.sim_mut(m[6]).patron = Some(m[5]);
            march(&mut w, &m, c, m[5], &ours, &theirs);
            if w.stats.crackdowns.won == 0 {
                held += 1;
                assert!(w.crews[c].ended.is_none());
                continue;
            }
            won += 1;
            assert!(w.crews[c].ended.is_some() && m.iter().all(|&x| w.sim(x).crew.is_none()));
            assert_eq!(w.sim(m[19]).protector, None);
            assert!(w.sim(m[19]).store > 0.0);
            assert_eq!(w.tribe.chief, Some(m[5]), "the seat goes to whoever led them");
        }
        assert!(won > 20 && held > 0, "{won} won, {held} held");
    }

    #[test]
    fn a_gang_that_holds_can_take_the_seat() {
        let (mut w, m, c) = gang(8, 1, 0.5);
        w.tribe.chief = Some(m[6]);
        hold(&mut w, c, m[6], true);
        assert_eq!(w.tribe.chief, Some(m[0]));
        assert_eq!(w.stats.crackdowns.seized, 1);
        assert!(sore(&w, m[0], m[6]) > 0.0);
    }
}
