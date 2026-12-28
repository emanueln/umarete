//! Turf wars: gangs fight over who takes a share from whom.
//!
//! Two gangs that can walk to each other, in one tribe or two, want the same
//! thing. The one that
//! thinks it can win sends its people for the other's boss. If they succeed,
//! those near them who paid the loser pay them from then on, and the losing boss is
//! killed, bows to the winner and brings their people along, or is left with
//! nothing but a grudge. If they fail, they lose face, and some who paid them
//! stop. A killing is judged like any other, if anyone dares.

use crate::bosses;
use crate::camp;
use crate::combat;
use crate::crackdown::{self, Backers, backing, guard};
use crate::crews;
use crate::crime;
use crate::genes::Trait;
use crate::guards;
use crate::sim::{DeathCause, SimId};
use crate::social;
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;
use std::collections::HashMap;

/// Monthly chance that a gang with every reason to goes for another it is sure to beat.
const WAR: f32 = 0.3;
/// Least odds a gang moves at, and those from which it feels sure.
const NERVE: f32 = 0.8;
const SURE: f32 = 2.0;
/// What a rival is worth at all, and for each person who pays them.
const RIVALRY: f32 = 0.2;
const PAYER: f32 = 0.2;
/// Chance that a losing boss is killed, that the attackers' leading man is
/// when they fail, and that anyone else on the losing side is.
const KILL: f64 = 0.4;
const MAN_KILLED: f64 = 0.2;
const ALLY_DEATH: f64 = 0.05;
/// Chance that someone who pays a gang that failed stops.
const LOST_FACE: f64 = 0.3;
/// How much a fight sours relations between two tribes.
const SOURED: f32 = 0.05;
/// How the losers take it.
const BITTER: f32 = 0.5;

/// What came of turf wars, over a run.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub fights: u32,
    /// Those against a gang of another tribe.
    pub abroad: u32,
    pub won: u32,
    pub killed: u32,
    /// Bosses who bowed to another, and people who changed gangs with them.
    pub bowed: u32,
    pub swallowed: u32,
    /// Those who pay who changed hands.
    pub taken: u32,
    pub fallen: u32,
}

fn sore(world: &World, who: SimId, against: SimId) -> f32 {
    world.sim(who).grudges.iter().filter(|g| g.against == against).map(|g| g.weight).fold(0.0, f32::max)
}

fn payers(world: &World, adults: &[SimId], c: usize) -> Vec<SimId> {
    adults.iter().copied().filter(|&x| world.sim(x).alive && world.sim(x).protector == Some(c as u32)).collect()
}

/// A gang, and the adults of the tribe its boss lives in, by its place in `World::tribes`.
#[derive(Clone, Copy)]
struct Gang<'a> {
    crew: usize,
    home: usize,
    adults: &'a [SimId],
}

/// A month's turf wars, after every tribe has had its month: each gang moves
/// at most once, against one it can walk to, in its own tribe or another.
pub fn month(world: &mut World) {
    if !world.cfg.turf {
        return;
    }
    let grown: Vec<Vec<SimId>> = (0..world.tribes.len())
        .map(|t| world.tribe_population(&world.tribes[t]).filter(|s| s.is_adult()).map(|s| s.id).collect())
        .collect();
    let all: Vec<Gang> = grown.iter().enumerate().flat_map(|(home, adults)| bosses::gangs(world, adults).into_iter().map(move |crew| Gang { crew, home, adults })).collect();
    // Who would stand by each boss, as the tribe whose turn it is sees it, until there is a fight.
    let mut backers = Known::default();
    for &a in &all {
        world.activate(a.home);
        if backers.seen_by != Some(a.home) {
            backers = Known { seen_by: Some(a.home), of: Default::default() };
        }
        if let Some((b, chance)) = rival(world, a, &all, &mut backers)
            && world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64)
        {
            fight(world, a, b);
            backers = Known::default();
        }
        world.activate(a.home);
    }
}

/// Those who would stand by the bosses that anyone has asked about, by gang.
#[derive(Default)]
struct Known {
    seen_by: Option<usize>,
    of: HashMap<usize, Backers>,
}

/// The rival a gang is likeliest to go for this month, and how likely.
fn rival<'a>(world: &World, a: Gang, all: &[Gang<'a>], known: &mut Known) -> Option<(Gang<'a>, f32)> {
    // An earlier fight this month may have ended a gang, or its boss.
    let live = |c: usize| world.crews[c].ended.is_none() && world.sim(world.crews[c].leader).alive;
    if !live(a.crew) || crate::living::is(world, world.crews[a.crew].leader) {
        return None;
    }
    let ours = world.crews[a.crew].leader;
    let below = |x: SimId, y: SimId| social::patrons_of(world, x).any(|p| p == y);
    let mut best: Option<(Gang, f32)> = None;
    for &b in all.iter().filter(|b| b.crew != a.crew && live(b.crew)) {
        let theirs = world.crews[b.crew].leader;
        // Kin leave each other alone, and one who answers to the other settles things otherwise.
        if camp::apart(world, ours, theirs) > crews::PROWL_REACH || social::close_kin(world.sim(ours), world.sim(theirs)) || below(ours, theirs) || below(theirs, ours) {
            continue;
        }
        if world.sim(ours).sits_out || world.sim(theirs).sits_out {
            continue;
        }
        let mut strength = |gang: Gang, foe: SimId| known.of.entry(gang.crew).or_insert_with(|| Backers::of(world, gang.adults, gang.crew)).strength(world, foe);
        let odds = strength(a, theirs) / strength(b, ours).max(1.0);
        if odds < NERVE {
            continue;
        }
        let greed = (world.sim(ours).t(Trait::Ambition) / 100.0) * (1.5 - world.sim(ours).t(Trait::Generosity) / 100.0);
        // Only those within reach of the boss could be made to pay.
        let near = payers(world, b.adults, b.crew).into_iter().filter(|&p| a.home == b.home && camp::within_reach(world, ours, p)).count();
        let prize = RIVALRY + PAYER * near as f32;
        let chance = WAR * (greed * prize + sore(world, ours, theirs)).min(1.0) * (odds / SURE).min(1.0);
        if best.is_none_or(|x| chance > x.1) {
            best = Some((b, chance));
        }
    }
    best
}

/// Gang `a`, of the active tribe, goes for the boss of gang `b`.
fn fight(world: &mut World, a: Gang, b: Gang) {
    let (ours, theirs) = (world.crews[a.crew].leader, world.crews[b.crew].leader);
    let abroad = a.home != b.home;
    let with = guard(world, a.adults, a.crew, theirs).turn_up(world);
    let against = guard(world, b.adults, b.crew, ours).turn_up(world);
    // The strongest leads them; the boss goes only if nobody else will.
    let man = with.iter().copied().max_by(|&x, &y| world.sim(x).combat_power(world).total_cmp(&world.sim(y).combat_power(world)).then(y.cmp(&x))).unwrap_or(ours);
    let rest: Vec<SimId> = with.iter().copied().filter(|&x| x != man).collect();
    world.stats.turf.fights += 1;
    if abroad {
        world.stats.turf.abroad += 1;
        world.shift_relation(world.tribe.id, world.tribes[b.home].id, -SOURED);
    }
    for &x in with.iter().chain([&ours]) {
        world.sim_mut(x).last_job = world.month;
    }
    let (own, other) = (backing(world, &rest), backing(world, &against));
    let held = combat::duel_with_backing(&world.sims[theirs as usize], other, &world.sims[man as usize], own, &mut world.rng);
    let tribe = world.tribe.id;
    let (x, y) = (person(ours), person(theirs));
    let rival = if abroad { format!("a boss of the {}", people(world.tribes[b.home].id)) } else { "a rival boss".to_string() };
    if held {
        world.chronicle(ChronicleKind::Blood, 2, tribe, format!("{x} {} after {y}, {rival}, who fought them off", match with.len() {
            0 => "went".to_string(),
            1 => "sent someone".to_string(),
            n => format!("sent {n} people"),
        }));
        fallen(world, &rest, theirs);
        if world.rng.gen_bool(MAN_KILLED) {
            world.stats.turf.fallen += 1;
            guards::fell(world, man, guards::End::Gangs);
            world.kill_by(man, DeathCause::Violence, Some(theirs), Some("in a fight between gangs".into()));
        }
        violence::resent(world, theirs, ours, BITTER, Cause::Beaten);
        for p in payers(world, a.adults, a.crew) {
            if world.rng.gen_bool(LOST_FACE) {
                world.sim_mut(p).protector = None;
            }
        }
        return;
    }
    world.stats.turf.won += 1;
    fallen(world, &against, man);
    for p in payers(world, b.adults, b.crew) {
        world.sim_mut(p).protector = (!abroad && camp::within_reach(world, ours, p)).then_some(a.crew as u32);
        world.stats.turf.taken += world.sim(p).protector.is_some() as u32;
    }
    let men: Vec<SimId> = world.crews[b.crew].members.iter().copied().filter(|&m| m != theirs && world.sim(m).alive).collect();
    if world.rng.gen_bool(KILL) {
        world.stats.turf.killed += 1;
        // The gang holds it against whoever sent them, and so will its next boss.
        for &m in &men {
            let care = BITTER * world.sim(m).t(Trait::Loyalty) / 100.0;
            violence::resent(world, m, ours, care, Cause::Killed(theirs));
        }
        guards::fell(world, theirs, guards::End::Gangs);
        world.kill_by(theirs, DeathCause::Violence, Some(man), None);
        if let Some(e) = world.chronicle.last_mut() {
            (e.text, e.rank) = (format!("{x} had {y}, {rival}, killed by {}", person(man)), 2);
        }
        if man != ours && !abroad {
            crime::answer_for(world, a.adults, man, theirs, false);
        }
        return;
    }
    let meek = 1.0 - 0.7 * world.sim(theirs).t(Trait::Ambition) / 100.0;
    if !abroad && world.tribe.chief != Some(theirs) && !social::would_cycle(world, theirs, ours) && world.rng.gen_bool(meek.clamp(0.0, 1.0) as f64) {
        world.stats.turf.bowed += 1;
        world.chronicle(ChronicleKind::Blood, 2, tribe, format!("{y} bowed to {x}, a rival boss, with {} people", men.len()));
        crackdown::disband(world, b.adults, b.crew);
        social::change_patron(world, theirs, Some(ours));
        let month = world.month;
        for m in std::iter::once(theirs).chain(men) {
            if world.crews[a.crew].members.len() < bosses::GANG {
                world.crews[a.crew].members.push(m);
                (world.sim_mut(m).crew, world.sim_mut(m).last_job) = (Some(a.crew as u32), month);
                world.stats.turf.swallowed += 1;
            }
        }
        let crew = &mut world.crews[a.crew];
        crew.peak = crew.peak.max(crew.members.len());
        return;
    }
    world.chronicle(ChronicleKind::Blood, 2, tribe, format!("{x} drove {y}, {rival}, off their turf"));
    world.sim_mut(theirs).beaten_until = world.month + 1 + crime::BEATEN_MONTHS;
    violence::resent(world, theirs, ours, BITTER, Cause::Beaten);
}

fn fallen(world: &mut World, losers: &[SimId], winner: SimId) {
    for &x in losers {
        if world.rng.gen_bool(ALLY_DEATH) {
            world.stats.turf.fallen += 1;
            guards::fell(world, x, guards::End::Gangs);
            world.kill_by(x, DeathCause::Violence, Some(winner), Some("in a fight between gangs".into()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bosses::tests::world;

    /// Two gangs in one camp: a boss with four people, another with two, and
    /// someone who pays the second.
    fn rivals(seed: u64) -> (World, Vec<SimId>, usize, usize) {
        let (mut w, m) = world(10, seed);
        for &x in &m[6..8] {
            w.sim_mut(x).patron = Some(m[5]);
            w.sim_mut(x).traits.set(Trait::Loyalty, 100.0);
        }
        let a = bosses::enlist(&mut w, m[0], &m[1..5], 0.0);
        let b = bosses::enlist(&mut w, m[5], &m[6..8], 0.0);
        w.sim_mut(m[9]).protector = Some(b as u32);
        (w, m, a, b)
    }

    #[test]
    fn whoever_is_played_does_not_pick_a_fight_with_another_gang() {
        let (mut w, m, a, b) = rivals(1);
        let gang = |crew| Gang { crew, home: 0, adults: &m };
        let picks = |w: &World| rival(w, gang(a), &[gang(b)], &mut Known::default()).is_some();
        assert!(picks(&w));
        crate::living::play_here(&mut w, m[0]);
        assert!(!picks(&w));
    }

    #[test]
    fn the_winner_takes_those_who_pay_and_sometimes_the_whole_gang() {
        let (mut won, mut killed, mut bowed, mut left) = (0, 0, 0, 0);
        for seed in 0..120 {
            let (mut w, m, a, b) = rivals(seed);
            let of = |crew| Gang { crew, home: 0, adults: &m };
            fight(&mut w, of(a), of(b));
            let t = w.stats.turf.clone();
            if t.won == 0 {
                assert_eq!(w.sim(m[9]).protector, Some(b as u32));
                assert!(!w.sim(m[5]).alive || sore(&w, m[5], m[0]) > 0.0);
                continue;
            }
            won += 1;
            assert_eq!(w.sim(m[9]).protector, Some(a as u32));
            killed += t.killed;
            bowed += t.bowed;
            if t.killed > 0 {
                assert!(!w.sim(m[5]).alive);
                assert!([m[6], m[7]].iter().any(|&x| !w.sim(x).alive || sore(&w, x, m[0]) > 0.0), "they remember who sent them");
            } else if t.bowed > 0 {
                assert_eq!(w.sim(m[5]).patron, Some(m[0]));
                assert_eq!(crews::of(&w, m[5]), Some(a));
                assert!(w.crews[b].ended.is_some() && w.crews[a].members.len() >= 6);
            } else {
                left += 1;
                assert!(sore(&w, m[5], m[0]) > 0.0 && w.crews[b].ended.is_none());
            }
        }
        assert!(won > 40 && killed > 10 && bowed > 5 && left > 3, "{won} {killed} {bowed} {left}");
    }

    #[test]
    fn gangs_go_for_rivals_they_can_beat() {
        let (mut strong, mut kin) = (0, 0);
        for seed in 0..80 {
            let (mut w, _, _, _) = rivals(seed);
            w.activate(0);
            month(&mut w);
            strong += w.stats.turf.fights;
            let (mut w, m, _, _) = rivals(seed);
            w.sim_mut(m[5]).mother = Some(m[0]);
            w.sim_mut(m[0]).children.push(m[5]);
            w.activate(0);
            month(&mut w);
            kin += w.stats.turf.fights;
        }
        assert!(strong > 4, "{strong}");
        assert_eq!(kin, 0, "a parent leaves their child alone");
    }

    #[test]
    fn gangs_fight_across_borders_but_nobody_changes_tribe() {
        let (mut won, mut killed) = (0, 0);
        for seed in 0..60 {
            let (mut w, m, a, b) = rivals(seed);
            let mut other = crate::world::Tribe::new(w.next_tribe_id, w.tribe.election);
            other.members = m[5..].to_vec();
            w.tribe.members.retain(|x| !m[5..].contains(x));
            w.tribes.push(other);
            for &x in &m[5..] {
                w.sim_mut(x).camp = 2;
            }
            let (here, there) = (m[..5].to_vec(), m[5..].to_vec());
            fight(&mut w, Gang { crew: a, home: 0, adults: &here }, Gang { crew: b, home: 1, adults: &there });
            assert_eq!(w.stats.turf.abroad, 1);
            assert!(w.stats.turf.bowed == 0 && w.stats.turf.taken == 0);
            assert!(w.crews[b].ended.is_none());
            won += w.stats.turf.won;
            killed += w.stats.turf.killed;
            assert_eq!(w.sim(m[9]).protector.is_none(), w.stats.turf.won == 1, "too far to be made to pay");
        }
        assert!(won > 20 && killed > 5, "{won} {killed}");
    }
}
