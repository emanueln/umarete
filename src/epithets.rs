//! Nicknames earned by deeds: the Conqueror, the Old, the Kinslayer.
//!
//! A name is only colour for the chronicle and the page: nothing anyone does
//! looks at it. Deeds are noticed as they happen (a seat taken, a kinsman
//! killed, a war won) and once a year (a long quiet reign, a great age), and
//! each is put to chance once for each person, rarely remembered for those who
//! never ruled (and asked once more should they come to). Draws are on `World::epithets_rng`; `--no-epithets` turns it
//! all off.
//!
//! A name sticks. Only a deed of a higher tier takes its place: colour (tier 1:
//! the Old, the Quiet, the Wary, the Rich, the Smith, the Grasping, the Godless,
//! the Outlaw), then renown (tier 2: the Wise, the Good, the Just, the Pious,
//! the Blessed, the Accursed, the Builder, the Lawgiver, the Founder, the
//! Victorious, the Hammer, the Raiders' Bane, the Unkillable, the Cruel, the
//! Black, the Usurper, the Tyrant, the Fox), then what a life is remembered for above all
//! (tier 3: the Conqueror, the Regicide, the Kinslayer, the Great). Older names
//! are kept, so that what was written before is read as it was then.

use crate::bandits;
use crate::belief;
use crate::sim::{DeathCause, Sim, SimId, ages};
use crate::specialists::Role;
use crate::world::{Tribe, World};
use rand::Rng;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Epithet {
    Old,
    Quiet,
    Wary,
    Rich,
    Smith,
    Grasping,
    Godless,
    Outlaw,
    Wise,
    Good,
    Just,
    Pious,
    Blessed,
    Accursed,
    Builder,
    Lawgiver,
    Founder,
    Victorious,
    Hammer,
    RaidersBane,
    Unkillable,
    Cruel,
    Black,
    Usurper,
    Tyrant,
    Conqueror,
    Regicide,
    Kinslayer,
    Great,
    /// A leader who beat bigger hosts more than once (see `generals`).
    Fox,
}

impl Epithet {
    pub fn title(self) -> &'static str {
        match self {
            Epithet::Old => "the Old",
            Epithet::Quiet => "the Quiet",
            Epithet::Wary => "the Wary",
            Epithet::Rich => "the Rich",
            Epithet::Smith => "the Smith",
            Epithet::Grasping => "the Grasping",
            Epithet::Godless => "the Godless",
            Epithet::Outlaw => "the Outlaw",
            Epithet::Wise => "the Wise",
            Epithet::Good => "the Good",
            Epithet::Just => "the Just",
            Epithet::Pious => "the Pious",
            Epithet::Blessed => "the Blessed",
            Epithet::Accursed => "the Accursed",
            Epithet::Builder => "the Builder",
            Epithet::Lawgiver => "the Lawgiver",
            Epithet::Founder => "the Founder",
            Epithet::Victorious => "the Victorious",
            Epithet::Hammer => "the Hammer",
            Epithet::RaidersBane => "the Raiders' Bane",
            Epithet::Unkillable => "the Unkillable",
            Epithet::Cruel => "the Cruel",
            Epithet::Black => "the Black",
            Epithet::Usurper => "the Usurper",
            Epithet::Tyrant => "the Tyrant",
            Epithet::Conqueror => "the Conqueror",
            Epithet::Regicide => "the Regicide",
            Epithet::Kinslayer => "the Kinslayer",
            Epithet::Great => "the Great",
            Epithet::Fox => "the Fox",
        }
    }

    pub fn tier(self) -> u8 {
        use Epithet::*;
        match self {
            Old | Quiet | Wary | Rich | Smith | Grasping | Godless | Outlaw => 1,
            Conqueror | Regicide | Kinslayer | Great => 3,
            _ => 2,
        }
    }

    /// The same for someone who never held a seat: most of what they do is soon
    /// forgotten, and a smith's work sooner than what few ever live through.
    fn common_chance(self) -> f64 {
        use Epithet::*;
        match self {
            Regicide => self.chance(),
            Kinslayer => 0.12,
            Hammer | Unkillable => 0.12,
            Fox => 0.2,
            Outlaw => 0.09,
            Smith => 0.008,
            _ => 0.15 * self.chance(),
        }
    }

    /// The chance a ruler's deed of this kind is what they are remembered by.
    fn chance(self) -> f64 {
        use Epithet::*;
        match self {
            Kinslayer | Regicide => 0.3,
            Conqueror => 0.5,
            Great => 0.2,
            Usurper => 0.06,
            Founder => 0.15,
            Builder | Lawgiver => 0.25,
            Old | Quiet | Wary | Godless | Grasping => 0.07,
            Rich | Smith | Outlaw => 0.15,
            Wise | Good | Just | Pious | Blessed => 0.05,
            Accursed | Victorious | RaidersBane | Hammer | Unkillable | Fox => 0.25,
            Cruel => 0.2,
            Black | Tyrant => 0.4,
        }
    }
}

/// The name someone goes by, since when, and any they went by before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpithetEntry {
    pub epithet: Epithet,
    pub since: u32,
    pub earlier: Vec<(Epithet, u32)>,
}

impl EpithetEntry {
    /// Every name in turn, oldest first.
    pub fn all(&self) -> impl Iterator<Item = (Epithet, u32)> + '_ {
        self.earlier.iter().copied().chain([(self.epithet, self.since)])
    }

    fn at(&self, month: u32) -> Option<Epithet> {
        self.all().filter(|&(_, since)| since <= month).last().map(|x| x.0)
    }
}

/// What someone has done that is only counted here, and which names chance has
/// already been asked about.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tally {
    pub victories: u16,
    pub repelled: u16,
    pub executions: u16,
    pub murders: u16,
    pub calamity: u16,
    pub conquests: u16,
    /// Battles their side fought while they were chief, won or lost.
    pub battles: u16,
    /// The last sitting chief they killed.
    slew: Option<SimId>,
    /// What has been asked about them as a ruler, and as anyone else.
    judged: u32,
    judged_common: u32,
}

/// What someone was called in a given month, their name alone before they had
/// earned any.
pub fn called(world: &World, id: SimId, at_month: u32) -> String {
    let name = &world.sim(id).name;
    match world.epithets.get(&id).and_then(|e| e.at(at_month)) {
        Some(e) if world.cfg.epithets => format!("{name} {}", e.title()),
        _ => name.clone(),
    }
}

/// Whether they ever had a seat.
fn ruled(world: &World, id: SimId) -> bool {
    world.reigns.iter().any(|r| r.1 == id)
}

/// Someone did what an epithet is given for, in the month now going on. It is
/// theirs from the next, so that nothing written of the deed or before it
/// calls them by it.
pub(crate) fn consider(world: &mut World, id: SimId, epithet: Epithet) {
    if world.cfg.epithets {
        judge(world, id, epithet, world.month + 1, ruled(world, id));
    }
}

/// Whether it is what they will be called from `since` on is asked once for
/// each standing, and a name is only given up for a greater one.
fn judge(world: &mut World, id: SimId, epithet: Epithet, since: u32, as_ruler: bool) {
    if world.epithets.get(&id).is_some_and(|e| e.epithet.tier() >= epithet.tier()) {
        return;
    }
    let chance = if as_ruler { epithet.chance() } else { epithet.common_chance() };
    let tally = world.epithet_tallies.entry(id).or_default();
    let bit = 1u32 << epithet as u32;
    let asked = if as_ruler { tally.judged } else { tally.judged | tally.judged_common };
    if asked & bit != 0 {
        return;
    }
    *(if as_ruler { &mut tally.judged } else { &mut tally.judged_common }) |= bit;
    if !world.epithets_rng.gen_bool(chance) {
        return;
    }
    match world.epithets.get_mut(&id) {
        Some(e) => {
            e.earlier.push((e.epithet, e.since));
            (e.epithet, e.since) = (epithet, since);
        }
        None => {
            world.epithets.insert(id, EpithetEntry { epithet, since, earlier: Vec::new() });
        }
    }
}

/// The chief of the tribe someone is counted in.
fn chief_of(world: &World, id: SimId) -> Option<SimId> {
    let tribe = world.sim(id).tribe;
    let all = std::iter::once(&*world.tribe).chain(world.tribes.iter());
    all.filter(|t| t.id == tribe).find_map(|t| t.chief)
}

fn siblings_or_parent(a: &Sim, b: &Sim) -> bool {
    let parent = |x: &Sim, y: &Sim| x.mother == Some(y.id) || x.father == Some(y.id);
    let shared = |x: Option<SimId>, y: Option<SimId>| x.is_some() && x == y;
    parent(a, b) || parent(b, a) || shared(a.mother, b.mother) || shared(a.father, b.father)
}

/// Someone died, by someone's hand or not.
pub(crate) fn died(world: &mut World, dead: SimId, cause: DeathCause, killer: Option<SimId>) {
    if !world.cfg.epithets {
        return;
    }
    match killer.filter(|&k| k != dead) {
        Some(killer) => slain(world, dead, cause, killer),
        None => {
            if matches!(cause, DeathCause::Epidemic | DeathCause::Disaster) && let Some(chief) = chief_of(world, dead) {
                world.epithet_tallies.entry(chief).or_default().calamity += 1;
            }
        }
    }
}

/// Whose hand it was. The chronicle may know it where the dead's kin don't, and
/// then only the name it earns comes of it.
pub(crate) fn slain(world: &mut World, dead: SimId, cause: DeathCause, killer: SimId) {
    if !world.cfg.epithets || matches!(cause, DeathCause::Raid | DeathCause::Massacre) {
        return;
    }
    let seated = std::iter::once(&*world.tribe).chain(world.tribes.iter()).any(|t| t.chief == Some(dead));
    let kin = siblings_or_parent(world.sim(killer), world.sim(dead));
    if seated {
        // Nobody who kills a chief is taken for just anyone.
        world.epithet_tallies.entry(killer).or_default().slew = Some(dead);
        judge(world, killer, Epithet::Regicide, world.month + 1, true);
    }
    if kin {
        consider(world, killer, Epithet::Kinslayer);
    }
    let tally = world.epithet_tallies.entry(killer).or_default();
    match cause {
        DeathCause::Punishment => {
            tally.executions += 1;
            let n = tally.executions;
            if n >= 8 {
                consider(world, killer, Epithet::Cruel);
            }
            if n >= 20 {
                consider(world, killer, Epithet::Tyrant);
            }
        }
        DeathCause::Murder => {
            tally.murders += 1;
            if tally.murders >= 3 {
                consider(world, killer, Epithet::Black);
            }
        }
        _ => {}
    }
}

/// The active tribe has a new chief: from someone still living, or a people's first.
/// Whoever custom seats has taken nothing.
pub(crate) fn seated(world: &mut World, id: SimId, before: Option<SimId>) {
    if !world.cfg.epithets {
        return;
    }
    // The dead of other years were not lost under this rule.
    if let Some(t) = world.epithet_tallies.get_mut(&id) {
        t.calamity = 0;
    }
    if !world.tribe.state.chosen && before.is_some_and(|p| p != id && world.sim(p).alive) {
        consider(world, id, Epithet::Usurper);
    }
    let tribe = world.tribe.id;
    let young = world.lineage.iter().any(|b| b.id == tribe && b.parent.is_some() && world.month <= b.founded + 24);
    if young && world.reigns.iter().filter(|r| r.0 == tribe).count() == 1 {
        consider(world, id, Epithet::Founder);
    }
}

/// A battle was fought: each side's chief has been through it, and the victors'
/// has it to their name. An ambush on the road is no battle of theirs.
pub(crate) fn fought(world: &mut World, attackers: &[SimId], defenders: &[SimId], won: bool, context: &str) {
    if !world.cfg.epithets || context == bandits::AMBUSH {
        return;
    }
    let (Some(&a), Some(&b)) = (attackers.first(), defenders.first()) else { return };
    // Fights within a people are nobody's victory.
    if world.sim(a).tribe == world.sim(b).tribe {
        return;
    }
    for (side, victor, held) in [(a, won, false), (b, !won, true)] {
        let Some(chief) = chief_of(world, side).filter(|&c| world.sim(c).alive) else { continue };
        let tally = world.epithet_tallies.entry(chief).or_default();
        tally.battles += 1;
        if !victor {
            continue;
        }
        tally.victories += 1;
        tally.repelled += u16::from(held);
        let (victories, repelled) = (tally.victories, tally.repelled);
        if victories >= 5 {
            consider(world, chief, Epithet::Victorious);
        }
        if repelled >= 4 {
            consider(world, chief, Epithet::RaidersBane);
        }
    }
}

/// A chief has taken another people whole.
pub(crate) fn conquered(world: &mut World, chief: Option<SimId>) {
    if let Some(chief) = chief.filter(|&c| world.cfg.epithets && world.sim(c).alive) {
        world.epithet_tallies.entry(chief).or_default().conquests += 1;
        consider(world, chief, Epithet::Conqueror);
    }
}

/// Once a year, what long lives and long reigns have shown.
pub(crate) fn year(world: &mut World) {
    if !world.cfg.epithets {
        return;
    }
    let mut due: Vec<(SimId, Epithet)> = Vec::new();
    for t in world.tribes.iter().filter(|t| t.outcast.is_none()) {
        if let Some(chief) = t.chief.filter(|&c| world.sim(c).alive) {
            reign(world, t, chief, &mut due);
        }
    }
    let rulers: BTreeSet<SimId> = world.reigns.iter().map(|r| r.1).collect();
    let coin = world.population().map(|s| s.coin).sum::<f32>() / world.population().count().max(1) as f32;
    for s in world.population() {
        let years = (s.age - ages::BIRTH) / 12;
        // Those put to death at their word are not the Hammer's kills.
        let executions = world.epithet_tallies.get(&s.id).map_or(0, |t| t.executions);
        let deeds = [
            (years >= 78 || years >= 65 && rulers.contains(&s.id), Epithet::Old),
            (s.battles >= 8 && s.kills.saturating_sub(executions) >= 3, Epithet::Hammer),
            (s.battles >= 15, Epithet::Unkillable),
            (s.coin >= 50.0 && s.coin >= 25.0 * coin, Epithet::Rich),
            (s.role == Some(Role::Smith) && s.made >= 25, Epithet::Smith),
            (s.convictions >= 4, Epithet::Outlaw),
        ];
        due.extend(deeds.into_iter().filter(|d| d.0).map(|d| (s.id, d.1)));
    }
    // The month has turned: these are theirs from it.
    for (id, epithet) in due {
        judge(world, id, epithet, world.month, rulers.contains(&id));
    }
}

/// What a sitting chief's years have shown of them.
fn reign(world: &World, t: &Tribe, chief: SimId, due: &mut Vec<(SimId, Epithet)>) {
    use crate::genes::Trait;
    let s = world.sim(chief);
    let years = world.month.saturating_sub(t.chief_since) / 12;
    let tally = world.epithet_tallies.get(&chief).copied().unwrap_or_default();
    let wars = tally.battles > 0 || tally.conquests > 0;
    let trait_at = |k: Trait| s.t(k);
    let faith = s.faith;
    let shrine = || t.cells.iter().any(|&c| world.land.monument[c].is_some_and(|m| m.raised && m.faith == faith));
    let believes = world.cfg.belief && t.faith != belief::NO_FAITH;
    // Whoever had the seat before died by another's hand.
    let before = world.reigns.iter().rev().filter(|r| r.0 == t.id && r.1 != chief).map(|r| world.sim(r.1)).next();
    let before = before.filter(|p| tally.slew != Some(p.id));
    let violent = before.is_some_and(|p| matches!(p.death, Some(DeathCause::Challenge | DeathCause::Violence | DeathCause::Murder)));
    let children = s.children.iter().filter(|&&c| world.sim(c).alive && world.sim(c).is_born()).count();
    let deeds = [
        (years >= 20 && (tally.conquests > 0 || tally.victories >= 8), Epithet::Great),
        (years >= 15 && !wars && s.kills == 0 && tally.executions == 0, Epithet::Quiet),
        (years >= 10 && violent, Epithet::Wary),
        (years >= 10 && trait_at(Trait::Intelligence) >= 70.0, Epithet::Wise),
        (years >= 8 && trait_at(Trait::Generosity) >= 70.0 && tally.executions == 0, Epithet::Good),
        (years >= 8 && trait_at(Trait::KinPreference) <= 30.0 && trait_at(Trait::Generosity) >= 50.0, Epithet::Just),
        (years >= 5 && trait_at(Trait::Ambition) >= 70.0 && trait_at(Trait::Generosity) <= 30.0, Epithet::Grasping),
        (years >= 5 && believes && faith == belief::NO_FAITH, Epithet::Godless),
        (years >= 8 && believes && faith == t.faith && shrine(), Epithet::Pious),
        (years >= 5 && children >= 6, Epithet::Blessed),
        (tally.calamity >= 10 && 5 * tally.calamity as usize >= t.members.len(), Epithet::Accursed),
    ];
    due.extend(deeds.into_iter().filter(|d| d.0).map(|d| (chief, d.1)));
}

/// How many of those who ruled, and of everyone else born, have earned a name.
pub fn shares(world: &World) -> ((usize, usize), (usize, usize)) {
    let rulers: BTreeSet<SimId> = world.reigns.iter().map(|r| r.1).collect();
    let named = rulers.iter().filter(|id| world.epithets.contains_key(id)).count();
    let born = world.sims.iter().filter(|s| s.is_born() && !rulers.contains(&s.id)).count();
    ((named, rulers.len()), (world.epithets.len() - named, born))
}

/// The greatest names, as `"Ash the Great (year 210)"`: rulers before others,
/// higher tiers before lower, earlier before later.
pub fn best_known(world: &World, n: usize) -> Vec<String> {
    let mut all: Vec<(SimId, &EpithetEntry)> = world.epithets.iter().map(|(&id, e)| (id, e)).collect();
    all.sort_by_key(|&(id, e)| (!ruled(world, id), std::cmp::Reverse(e.epithet.tier()), e.since, id));
    all.into_iter().take(n).map(|(id, e)| format!("{} {} (year {})", world.sim(id).name, e.epithet.title(), e.since / 12)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;
    use rand_chacha::ChaCha8Rng;
    use rand::SeedableRng;

    fn world(epithets: bool) -> World {
        let mut w = World::new(Config { epithets, ..Config::bare() }, 3);
        w.activate(0);
        w
    }

    /// Ask until chance says yes, forgetting it was asked.
    fn earn(w: &mut World, id: SimId, e: Epithet) {
        while w.epithets.get(&id).is_none_or(|x| x.epithet != e) {
            if let Some(t) = w.epithet_tallies.get_mut(&id) {
                (t.judged, t.judged_common) = (0, 0);
            }
            consider(w, id, e);
        }
    }

    #[test]
    fn a_name_is_only_given_up_for_a_greater_one_and_the_past_keeps_the_old() {
        let mut w = world(true);
        let id = w.tribe.members[0];
        let name = w.sim(id).name.clone();
        w.month = 10;
        earn(&mut w, id, Epithet::Old);
        w.month = 30;
        consider(&mut w, id, Epithet::Quiet);
        assert_eq!(w.epithets[&id].epithet, Epithet::Old, "no greater");
        earn(&mut w, id, Epithet::Great);
        for e in [Epithet::Conqueror, Epithet::Usurper] {
            consider(&mut w, id, e);
        }
        assert_eq!(w.epithets[&id].epithet, Epithet::Great);
        assert_eq!(called(&w, id, 10), name, "not in the month of the deed");
        assert_eq!(called(&w, id, 11), format!("{name} the Old"));
        assert_eq!(called(&w, id, 30), format!("{name} the Old"));
        assert_eq!(called(&w, id, 31), format!("{name} the Great"));
    }

    #[test]
    fn killing_a_brother_or_a_chief_is_remembered() {
        let mut w = world(true);
        let m = w.tribe.members.clone();
        w.sim_mut(m[1]).mother = Some(m[5]);
        w.sim_mut(m[2]).mother = Some(m[5]);
        w.tribe.chief = Some(m[0]);
        w.reigns.push((w.tribe.id, m[3], 0, None));
        for _ in 0..200 {
            w.epithet_tallies.clear();
            died(&mut w, m[1], DeathCause::Violence, Some(m[2]));
            died(&mut w, m[0], DeathCause::Challenge, Some(m[3]));
        }
        assert_eq!(w.epithets[&m[2]].epithet, Epithet::Kinslayer);
        assert_eq!(w.epithets[&m[3]].epithet, Epithet::Regicide);
    }

    #[test]
    fn winning_often_and_holding_the_walls_earn_a_chief_a_name() {
        let mut w = World::new(Config { epithets: true, founding_tribes: 2, ..Config::bare() }, 3);
        let (us, them) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        w.tribes[0].chief = Some(us[0]);
        w.reigns.push((w.tribes[0].id, us[0], 0, None));
        for _ in 0..4 {
            fought(&mut w, &them, &us, false, "in battle");
        }
        fought(&mut w, &them, &us, false, bandits::AMBUSH);
        let t = w.epithet_tallies[&us[0]];
        assert_eq!((t.victories, t.repelled), (4, 4));
        assert_ne!(t.judged & 1 << Epithet::RaidersBane as u32, 0);
        fought(&mut w, &them, &us, false, "in battle");
        assert_ne!(w.epithet_tallies[&us[0]].judged & 1 << Epithet::Victorious as u32, 0);
    }

    #[test]
    fn a_commoner_asked_in_vain_is_asked_again_as_a_ruler() {
        let mut w = world(true);
        let id = w.tribe.members[0];
        judge(&mut w, id, Epithet::Smith, 0, false);
        w.epithets.clear();
        judge(&mut w, id, Epithet::Smith, 0, false);
        assert!(w.epithets.is_empty());
        let t = w.epithet_tallies[&id];
        let bit = 1 << Epithet::Smith as u32;
        assert_eq!((t.judged, t.judged_common), (0, bit));
        judge(&mut w, id, Epithet::Smith, 0, true);
        assert_eq!(w.epithet_tallies[&id].judged, bit);
    }

    #[test]
    fn only_a_seat_taken_against_custom_is_usurped_and_a_secret_killing_still_counts() {
        let mut w = world(true);
        let m = w.tribe.members.clone();
        w.reigns.push((w.tribe.id, m[0], 0, None));
        w.tribe.state.chosen = true;
        seated(&mut w, m[0], Some(m[1]));
        assert!(w.epithet_tallies.is_empty());
        w.tribe.state.chosen = false;
        seated(&mut w, m[0], Some(m[1]));
        assert_ne!(w.epithet_tallies[&m[0]].judged & 1 << Epithet::Usurper as u32, 0);
        for _ in 0..3 {
            slain(&mut w, m[2], DeathCause::Murder, m[3]);
        }
        assert_ne!(w.epithet_tallies[&m[3]].judged_common & 1 << Epithet::Black as u32, 0);
        assert!(w.sim(m[3]).grudges.is_empty() && w.sim(m[3]).kills == 0, "nothing else comes of it");
    }

    #[test]
    fn a_chief_who_lost_every_battle_is_not_the_quiet_and_the_slayer_is_not_the_wary() {
        let mut w = World::new(Config { epithets: true, founding_tribes: 2, ..Config::bare() }, 3);
        let (us, them) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        let id = w.tribes[0].id;
        (w.tribes[0].chief, w.tribes[0].chief_since, w.month) = (Some(us[0]), 0, 200 * 12);
        w.reigns.extend([(id, us[1], 0, Some(0)), (id, us[0], 0, None)]);
        w.sim_mut(us[1]).death = Some(DeathCause::Challenge);
        let asked = |w: &World, e: Epithet| {
            let mut due = Vec::new();
            reign(w, &w.tribes[0], us[0], &mut due);
            due.contains(&(us[0], e))
        };
        assert!(asked(&w, Epithet::Quiet) && asked(&w, Epithet::Wary));
        fought(&mut w, &us, &them, false, "in battle");
        w.epithet_tallies.entry(us[0]).or_default().slew = Some(us[1]);
        assert!(!asked(&w, Epithet::Quiet) && !asked(&w, Epithet::Wary));
    }

    #[test]
    fn the_page_is_told_the_names_and_from_when_only_when_they_are_on() {
        for on in [true, false] {
            let mut w = world(on);
            let id = w.tribe.members[0];
            let name = w.sim(id).name.clone();
            w.chronicle(crate::world::ChronicleKind::War, 2, w.tribe.id, format!("{} set out", crate::world::person(id)));
            w.month = 12;
            w.chronicle(crate::world::ChronicleKind::War, 2, w.tribe.id, format!("{} came home", crate::world::person(id)));
            w.epithets.insert(id, EpithetEntry { epithet: Epithet::Great, since: 12, earlier: Vec::new() });
            let (data, view) = (crate::chronicle::data(&w), crate::live::view(&w, 0, 0));
            assert_eq!(data.contains(&format!("\"epithets\":{{\"{id}\":[[\"the Great\",12]]}}")), on);
            assert_eq!(data.contains("\"epithets\""), on);
            assert!(view.contains(&format!("\"{name} set out\"")), "not yet called that");
            assert_eq!(view.contains(&format!("\"{name} the Great came home\"")), on);
        }
    }

    #[test]
    fn switched_off_nothing_is_drawn_or_named() {
        let mut w = world(false);
        let m = w.tribe.members.clone();
        conquered(&mut w, Some(m[0]));
        seated(&mut w, m[0], Some(m[1]));
        died(&mut w, m[1], DeathCause::Violence, Some(m[0]));
        year(&mut w);
        assert!(w.epithets.is_empty() && w.epithet_tallies.is_empty());
        assert_eq!(w.epithets_rng, ChaCha8Rng::seed_from_u64(3 ^ crate::world::EPITHETS_STREAM));
    }

    #[test]
    fn switching_it_on_changes_nothing_but_names_and_a_seed_gives_the_same_ones() {
        let run = |epithets| {
            let cfg = Config { epithets, grid: 6, across_km: 32.0, capacity: 75.0, founding_tribes: 2, farming_tribes: 2, years: 120, tech_pace: 4.0, ..Config::default() };
            let mut w = World::new(cfg, 5);
            w.run();
            w
        };
        let (on, again, off) = (run(true), run(true), run(false));
        assert!(!on.epithets.is_empty(), "somebody earns a name in 120 years");
        assert_eq!(on.epithets, again.epithets);
        assert_eq!(on.chronicle.len(), off.chronicle.len());
        assert!(on.chronicle.iter().zip(&off.chronicle).all(|(a, b)| a.text == b.text));
        let csv = |w: &World| {
            let mut out = Vec::new();
            crate::report::write_csv(std::slice::from_ref(w), &mut out).expect("writing to memory");
            out
        };
        assert_eq!(csv(&on), csv(&off));
        assert_eq!(on.rng, off.rng);
        assert!(off.epithets.is_empty());
    }
}
