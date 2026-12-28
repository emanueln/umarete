//! How innkeepers see to it that they are paid, and live to be.
//!
//! Someone who is owed by half a village (see `tabs`) is worth more dead than alive
//! to half a village (see `murder`). So a keeper who is owed a good deal looks for
//! somebody to stand behind them.
//!
//! One is **the boss** of a gang near by (see `bosses`), who has a share of all the
//! keeper has every month, as from anyone who pays to be left alone. For that there
//! are men at the door, and they call on whoever is late. The frightened find
//! something to pay with after all, or have whoever they follow pay, and the gang keeps
//! a part of it. The others are beaten. Where there is no gang, some grasping head
//! gathers one for the pay, or the keeper puts followers of their own at the door. The
//! grasping do so first of all, and the rest when the law has failed them.
//!
//! The other is **whoever judges them both** (see `crime::judge`): a head they have in
//! common, or the chief. The keeper brings the debtor before them. If the judge finds
//! for the keeper, and has a tenth for it, the debtor pays down to what they need to
//! live on, and from then on everybody knows of the debt. It is owed to the keeper's heirs as well,
//! so there is nothing to be gained by killing for it. A judge whose faith forbids
//! beer has little time for innkeepers, and one who is the debtor's kin still less.
//!
//! Everything here draws from `World::vice_rng`, but for fights.

use crate::belief;
use crate::bosses;
use crate::camp;
use crate::crews;
use crate::crime;
use crate::sim::SimId;
use crate::social;
use crate::tabs;
use crate::violence::{self, Cause, Grudge};
use crate::world::{ChronicleKind, World, person};
use rand::Rng;

/// What a keeper is owed in all from which they look for somebody to stand behind
/// them, the monthly chance that they do, and what they need to have themselves.
const EXPOSED: f32 = 2.5;
const LOOKS: f64 = 0.25;
const MEANS: f32 = 3.0;
/// How sore a boss and a keeper can be at each other and still deal.
const SORE: f32 = 0.3;
/// Months after which someone is called on for what they owe, and least it is done for.
pub(crate) const DUE: u32 = 6;
/// Months after which a debt isn't going to be paid because a judge said so.
const IGNORED: u32 = 12;
const LEAST: f32 = 0.5;
/// Monthly chance that the gang calls on someone who is late, its share of what they
/// find, and how the debtor feels about the keeper after a visit.
const CALLS: f64 = 0.3;
const CUT: f32 = 0.25;
const SHAKEN: f32 = 0.08;
const BEATEN: f32 = 0.25;
/// Monthly chance that a keeper takes someone who is late before a judge, that one with
/// nothing against either finds for them, what is left of that when the judge's faith
/// forbids beer, or is as sore as can be at the keeper, and the judge's share.
const PLEADS: f64 = 0.25;
const GRANTS: f32 = 0.9;
const NO_FRIEND_OF_BEER: f32 = 0.6;
const FEE: f32 = 0.1;
/// How a debtor feels about whoever took them there, and a keeper about being sent away.
const SHAMED: f32 = 0.08;
const DISMISSED: f32 = 0.1;
/// How much of the will to murder a keeper is left with a gang behind them, and how many
/// guards that is worth.
pub(crate) const DARES: f32 = 0.35;
pub(crate) const AT_THE_DOOR: usize = 2;

/// What came of it, over a run. Sums are in months of food.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Keepers who went to a boss, and who put their own people at the door, calls on
    /// debtors, what they brought in, and those that ended in a beating.
    pub hired: u32,
    pub own: u32,
    pub calls: u32,
    pub wrung: f32,
    pub beaten: u32,
    /// Debtors taken before a judge, those told to pay, and what they paid there and then.
    pub pleas: u32,
    pub granted: u32,
    pub ordered: f32,
}

/// The gang that stands behind someone who keeps a tavern or is owed what a dead one
/// was: their own, or one they pay.
pub(crate) fn behind(world: &World, keeper: SimId) -> Option<usize> {
    if !world.cfg.bosses {
        return None;
    }
    bosses::gang_of(world, keeper).or_else(|| bosses::paid_by(world, keeper)).filter(|&c| {
        let boss = world.sim(world.crews[c].leader);
        world.crews[c].members.len() >= bosses::ENFORCERS && boss.alive && boss.tribe == world.sim(keeper).tribe
    })
}

/// A month's calls on those who are late, for every keeper in the active tribe.
pub(crate) fn month(world: &mut World, adults: &[SimId]) {
    let mut keepers: Vec<SimId> = world.tabs.iter().map(|t| t.keeper).filter(|k| adults.binary_search(k).is_ok()).collect();
    keepers.sort_unstable();
    keepers.dedup();
    for k in keepers {
        if !world.sim(k).alive || world.sim(k).is_bound(world.month) {
            continue;
        }
        if behind(world, k).is_none() && tabs::owed_to(world, k) >= EXPOSED && world.vice_rng.gen_bool(LOOKS) {
            hire(world, adults, k);
        }
        let late = |t: &&tabs::Tab| t.keeper == k && t.owed >= LEAST && world.month >= t.since + DUE && adults.binary_search(&t.debtor).is_ok();
        let debtors: Vec<SimId> = world.tabs.iter().filter(late).map(|t| t.debtor).collect();
        for d in debtors {
            let callable = |world: &World| world.sim(k).alive && world.sim(d).alive && world.sim(d).bond.is_none() && !social::close_kin(world.sim(k), world.sim(d));
            if !callable(world) {
                continue;
            }
            match behind(world, k) {
                Some(c) => call_on(world, adults, c, k, d),
                None => plead(world, k, d),
            }
        }
    }
    world.tabs.retain(|t| t.owed > tabs::NOTHING);
}

/// A keeper goes to the strongest boss they can deal with, or to someone who would be one
/// for the pay, or arms their own followers. Someone who isn't grasping only does when
/// there is nobody to judge for them, the judge wouldn't, or nobody listened.
fn hire(world: &mut World, adults: &[SimId], keeper: SimId) {
    let failed = |t: &tabs::Tab| t.word == Some(false) || t.word == Some(true) && t.owed >= LEAST && world.month >= t.since + IGNORED;
    let refused = world.tabs.iter().any(|t| t.keeper == keeper && failed(t));
    let lawless = world.tribe.chief.is_none_or(|c| !world.sim(c).alive);
    if crate::living::is(world, keeper) || !world.cfg.bosses || !(refused || lawless || crime::greed(world.sim(keeper)) > 0.0) || crime::wealth(world, keeper) < MEANS || crews::of(world, keeper).is_some() || world.tribe.chief == Some(keeper) {
        return;
    }
    let sore = |a: SimId, b: SimId| world.sim(a).grudges.iter().any(|g| g.against == b && g.weight >= SORE);
    let deals = |boss: SimId| {
        let above = social::patrons_of(world, keeper).any(|p| p == boss);
        boss != keeper && !crate::living::is(world, boss) && !above && camp::within_reach(world, keeper, boss) && !sore(keeper, boss) && !sore(boss, keeper)
    };
    let strong = |&c: &usize| world.crews[c].members.len() >= bosses::ENFORCERS && deals(world.crews[c].leader);
    let gang = bosses::gangs(world, adults).into_iter().filter(strong).max_by_key(|&c| (world.crews[c].members.len(), std::cmp::Reverse(c)));
    let mut heads: Vec<SimId> = adults.iter().filter_map(|&x| world.sim(x).patron).filter(|&h| adults.binary_search(&h).is_ok() && world.tribe.chief != Some(h) && deals(h)).collect();
    heads.sort_unstable();
    heads.dedup();
    let of = |h: SimId| (h, bosses::could_gather(world, adults, h));
    let would = heads.into_iter().map(of).filter(|(_, men)| men.len() + 1 >= bosses::ENFORCERS).max_by_key(|(h, men)| (men.len(), std::cmp::Reverse(*h))).filter(|_| gang.is_none());
    let gang = gang.or_else(|| would.map(|(boss, men)| bosses::gather(world, boss, &men, "to guard an innkeeper and collect their debts")));
    let Some(c) = gang else {
        let men = bosses::could_lead(world, adults, keeper);
        if men.len() + 1 >= bosses::ENFORCERS {
            world.stats.dunning.own += 1;
            bosses::gather(world, keeper, &men, "to guard a tavern and collect what was owed there");
        }
        return;
    };
    world.sim_mut(keeper).protector = Some(c as u32);
    world.stats.dunning.hired += 1;
    bosses::busy(world, c);
    let text = format!("{}, who was owed by {}, took on {}'s people to guard them and see that they were paid", person(keeper), debtors(world, keeper), person(world.crews[c].leader));
    world.chronicle(ChronicleKind::Blood, 1, world.tribe.id, text);
}

fn debtors(world: &World, keeper: SimId) -> String {
    match world.tabs.iter().filter(|t| t.keeper == keeper).count() {
        1 => "a neighbour".to_string(),
        n => format!("{n} neighbours"),
    }
}

/// The gang pays someone a visit.
fn call_on(world: &mut World, adults: &[SimId], c: usize, keeper: SimId, debtor: SimId) {
    let boss = world.crews[c].leader;
    let theirs = debtor == boss || crews::of(world, debtor) == Some(c) || world.sim(debtor).protector == Some(c as u32) || world.tribe.chief == Some(debtor);
    if theirs || !world.vice_rng.gen_bool(CALLS) {
        return;
    }
    let Some(man) = bosses::enforcer(world, c, debtor).filter(|&m| m != keeper) else { return };
    world.stats.dunning.calls += 1;
    bosses::busy(world, c);
    let afraid = bosses::fear_of(world, adults, boss, debtor);
    if world.vice_rng.gen_bool(afraid as f64) {
        // Those who have nothing swear that they will pay, for now.
        let paid = tabs::squeeze(world, debtor, keeper);
        world.stats.dunning.wrung += paid;
        if boss != keeper {
            let cut = crime::pay(world, keeper, boss, CUT * paid);
            world.crews[c].takings += cut;
        }
        violence::resent(world, debtor, keeper, SHAKEN, Cause::Unpaid);
    } else if man != boss && world.sim(debtor).beaten_until <= world.month {
        world.stats.dunning.beaten += 1;
        let grudge = Grudge { against: debtor, weight: BEATEN, cause: Cause::Unpaid, feud: None };
        violence::attack(world, man, debtor, grudge, adults, adults, true);
        violence::resent(world, debtor, keeper, BEATEN, Cause::Beaten);
    }
}

/// A keeper takes someone before whoever judges them both.
fn plead(world: &mut World, keeper: SimId, debtor: SimId) {
    let heard = world.tabs.iter().any(|t| (t.debtor, t.keeper) == (debtor, keeper) && t.word.is_some());
    // Someone who leads them both, but is neither.
    let judge = crime::judge(world, debtor, keeper).filter(|&j| j != keeper).or(world.tribe.chief);
    let Some(judge) = judge.filter(|&j| !heard && j != keeper && j != debtor && world.sim(j).alive) else { return };
    if !world.vice_rng.gen_bool(PLEADS) {
        return;
    }
    let j = world.sim(judge);
    let sore = j.grudges.iter().filter(|g| g.against == keeper).map(|g| g.weight).fold(0.0, f32::max).min(1.0);
    let kin = if social::close_kin(j, world.sim(debtor)) { social::kin_bias(j) } else { 0.0 };
    let grants = GRANTS * (1.0 - NO_FRIEND_OF_BEER * belief::dry(world, j).max(sore)) * (1.0 - kin);
    world.stats.dunning.pleas += 1;
    let rule = move |w: &mut World, answer: Option<bool>| {
        let granted = answer.unwrap_or_else(|| w.vice_rng.gen_bool(grants.clamp(0.0, 1.0) as f64));
        collect(w, keeper, debtor, judge, granted);
    };
    if crime::hearing::waits(world, judge) {
        let story = format!("{} asks you to make {} pay a tavern debt. You take a share of what is paid.", person(keeper), person(debtor));
        let tribe = world.tribe.id;
        let stands = move |w: &World| [keeper, debtor, judge].iter().all(|&i| w.sim(i).alive && w.sim(i).tribe == tribe)
            && w.tabs.iter().any(|t| (t.debtor, t.keeper) == (debtor, keeper) && t.word.is_none() && t.owed > tabs::NOTHING);
        crime::hearing::plea(world, judge, 1, ["Dismiss the debt claim", "Order payment"], story, stands, rule);
    } else { rule(world, None); }
}

fn collect(world: &mut World, keeper: SimId, debtor: SimId, judge: SimId, granted: bool) {
    if let Some(t) = world.tabs.iter_mut().find(|t| (t.debtor, t.keeper) == (debtor, keeper)) {
        t.word = Some(granted);
    }
    if !granted {
        world.sim_mut(keeper).grievance += DISMISSED;
        return;
    }
    world.stats.dunning.granted += 1;
    let paid = tabs::squeeze(world, debtor, keeper);
    world.stats.dunning.ordered += paid;
    crime::pay(world, keeper, judge, FEE * paid);
    violence::resent(world, debtor, keeper, SHAMED, Cause::Unpaid);
    if paid >= 1.0 {
        let text = format!("{} had {} pay {}, who kept a tavern, {paid:.0} months of food they owed", person(judge), person(debtor), person(keeper));
        world.chronicle(ChronicleKind::Leadership, 0, world.tribe.id, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bosses::tests::world as tribe;
    use crate::culture;
    use crate::genes::Trait;
    use crate::tabs::Tab;

    /// A tribe with a gang of five, an innkeeper owed by two others, and no chief.
    fn world(seed: u64) -> (World, Vec<SimId>, usize) {
        let (mut w, m) = tribe(12, seed);
        w.vice_rng = rand::SeedableRng::seed_from_u64(seed);
        for &id in &m {
            let s = w.sim_mut(id);
            (s.mother, s.father, s.children, s.sits_out, s.carrying) = (None, None, Vec::new(), false, None);
        }
        let c = bosses::enlist(&mut w, m[0], &m[1..5], 0.0);
        w.sim_mut(m[6]).grain = 10.0;
        w.tabs = [m[7], m[8]].map(|debtor| Tab { debtor, keeper: m[6], owed: 3.0, since: 0, word: None }).to_vec();
        w.month = DUE;
        (w, m, c)
    }

    fn owed(w: &World, debtor: SimId) -> f32 {
        w.tabs.iter().find(|t| t.debtor == debtor).map_or(0.0, |t| t.owed)
    }

    #[test]
    fn whoever_is_played_makes_no_bargain_with_a_gang_or_innkeeper() {
        for i in [0, 6] {
            let (mut w, m, _) = world(1);
            crate::living::play_here(&mut w, m[i]);
            hire(&mut w, &m, m[6]);
            assert!(behind(&w, m[6]).is_none());
        }
    }

    #[test]
    fn with_nobody_to_judge_a_keeper_pays_a_gang_to_stand_behind_them() {
        let (mut w, m, c) = world(1);
        assert_eq!(behind(&w, m[6]), None);
        (0..40).for_each(|_| if behind(&w, m[6]).is_none() { month(&mut w, &m) });
        assert!(behind(&w, m[6]) == Some(c) && w.sim(m[6]).protector == Some(c as u32) && w.stats.dunning.hired == 1);
        // Under a chief they would sooner go to the chief, until they are sent away.
        let (mut w, m, _) = world(1);
        w.tribe.chief = Some(m[11]);
        (0..40).for_each(|_| hire(&mut w, &m, m[6]));
        assert_eq!(behind(&w, m[6]), None);
        w.tabs[0].word = Some(false);
        hire(&mut w, &m, m[6]);
        assert!(behind(&w, m[6]).is_some());
        // Or nobody listens.
        let (mut w, m, _) = world(1);
        (w.tribe.chief, w.tabs[0].word, w.month) = (Some(m[11]), Some(true), IGNORED - 1);
        hire(&mut w, &m, m[6]);
        assert!(behind(&w, m[6]).is_none());
        w.month = IGNORED;
        hire(&mut w, &m, m[6]);
        assert!(behind(&w, m[6]).is_some());
        // Or straight away if they are that kind of person.
        let (mut w, m, _) = world(1);
        w.tribe.chief = Some(m[11]);
        w.sim_mut(m[6]).traits.set(Trait::Ambition, 95.0);
        w.sim_mut(m[6]).traits.set(Trait::Generosity, 5.0);
        hire(&mut w, &m, m[6]);
        assert!(behind(&w, m[6]).is_some());
    }

    #[test]
    fn a_grasping_head_gathers_a_gang_for_the_pay() {
        let (mut w, m, _) = world(1);
        w.crews[0].ended = Some(0);
        m[..5].iter().for_each(|&x| w.sim_mut(x).crew = None);
        hire(&mut w, &m, m[6]);
        assert!(behind(&w, m[6]) == Some(1) && w.crews[1].leader == m[0] && w.stats.dunning.hired == 1);
    }

    #[test]
    fn a_keeper_with_followers_can_do_without_a_boss() {
        let (mut w, m, _) = world(1);
        w.crews[0].ended = Some(0);
        m[..5].iter().for_each(|&x| (w.sim_mut(x).crew, w.sim_mut(x).patron) = (None, None));
        hire(&mut w, &m, m[6]);
        assert_eq!(behind(&w, m[6]), None, "nobody follows them");
        for x in [m[9], m[10]] {
            w.sim_mut(x).patron = Some(m[6]);
        }
        hire(&mut w, &m, m[6]);
        assert!(behind(&w, m[6]) == Some(1) && w.crews[1].leader == m[6] && w.stats.dunning.own == 1 && w.stats.dunning.hired == 0);
    }

    #[test]
    fn whoever_a_debtor_follows_is_made_to_pay_for_them() {
        let (mut w, m, c) = world(1);
        w.sim_mut(m[6]).protector = Some(c as u32);
        w.sim_mut(m[7]).patron = Some(m[9]);
        w.sim_mut(m[9]).store = 20.0;
        while owed(&w, m[7]) > 0.0 {
            w.sim_mut(m[7]).beaten_until = 0;
            call_on(&mut w, &m, c, m[6], m[7]);
        }
        assert!(w.sim(m[9]).store == 17.0 && w.sim(m[7]).debt == 3.0 && w.stats.dunning.wrung == 3.0);
    }

    #[test]
    fn the_gang_gets_food_out_of_the_frightened_and_beats_the_rest() {
        let (mut paid, mut beaten) = (0, 0);
        for seed in 0..40 {
            let (mut w, m, c) = world(seed);
            w.sim_mut(m[6]).protector = Some(c as u32);
            w.sim_mut(m[7]).store = 1.2;
            let had = |w: &World| m.iter().map(|&x| crime::wealth(w, x) - w.sim(x).starvation).sum::<f32>();
            let before = had(&w);
            while w.stats.dunning.calls == 0 {
                call_on(&mut w, &m, c, m[6], m[7]);
            }
            let t = &w.stats.dunning;
            if t.beaten == 0 {
                paid += 1;
                assert!((owed(&w, m[7]) - 3.0 + t.wrung).abs() < 1e-4 && (had(&w) - before).abs() < 1e-3);
                assert!(w.sim(m[7]).store > 0.0, "they are left something to live on");
            } else {
                beaten += 1;
                assert_eq!(owed(&w, m[7]), 3.0);
            }
            assert!(!w.sim(m[7]).alive || w.sim(m[7]).grudges.iter().any(|g| g.against == m[6]));
        }
        assert!(paid > 5 && beaten > 5, "{paid} {beaten}");
    }

    #[test]
    fn a_tavern_debt_waits_for_the_judge() {
        use crate::living::{self, Deed::*};
        let (mut w, m, _) = world(1);
        w.tribe.chief = Some(m[11]);
        living::play_here(&mut w, m[11]);
        while w.stats.dunning.pleas == 0 { plead(&mut w, m[6], m[7]); }
        assert_eq!(w.tabs[0].word, None);
        w.activate(0);
        living::offered(&w, Guilty(1));
        living::act(&mut w, crate::god::Act::Do(Guilty(1))).unwrap();
        assert_eq!(w.stats.dunning.granted, 1);
    }

    #[test]
    fn a_judge_has_the_debtor_pay_and_then_everybody_knows_of_it() {
        let (mut granted, mut refused) = (0, 0);
        for seed in 0..60 {
            let (mut w, m, _) = world(seed);
            (w.tribe.chief, w.sim_mut(m[7]).store) = (Some(m[11]), 2.0);
            let had = w.sim(m[11]).store;
            while w.stats.dunning.pleas == 0 {
                plead(&mut w, m[6], m[7]);
            }
            if w.stats.dunning.granted == 1 {
                granted += 1;
                assert!(w.tabs[0].word == Some(true) && owed(&w, m[7]) < 2.0 && w.sim(m[11]).store > had, "for a share of it");
                assert_eq!(tabs::owes(&w, m[7]), None, "nothing to kill for");
            } else {
                refused += 1;
                assert!(w.tabs[0].word == Some(false) && owed(&w, m[7]) == 3.0 && tabs::owes(&w, m[7]).is_some());
            }
            // They don't ask twice.
            (0..40).for_each(|_| plead(&mut w, m[6], m[7]));
            assert_eq!(w.stats.dunning.pleas, 1);
        }
        assert!(granted > 40 && refused > 1, "{granted} {refused}");
    }

    #[test]
    fn a_judge_who_forbids_beer_is_no_help_and_nor_is_a_brother() {
        let count = |change: fn(&mut World, &[SimId])| {
            let mut granted = 0;
            for seed in 0..100 {
                let (mut w, m, _) = world(seed);
                w.tribe.chief = Some(m[11]);
                change(&mut w, &m);
                while w.stats.dunning.pleas == 0 {
                    plead(&mut w, m[6], m[7]);
                }
                granted += w.stats.dunning.granted;
            }
            granted
        };
        let plain = count(|_, _| ());
        let brother = count(|w, m| {
            for x in [m[7], m[11]] {
                w.sim_mut(x).mother = Some(m[10]);
                w.sim_mut(x).traits.set(Trait::KinPreference, 100.0);
            }
        });
        let dry = count(|w, m| {
            w.cfg.belief = true;
            w.tribe.customs[culture::TABOO] = 1.0;
            let id = belief::found(w, w.tribe.id, w.tribe.customs, None);
            w.faiths[id as usize - 1].taboo = belief::Taboo::Drink;
            w.sim_mut(m[11]).faith = id;
        });
        assert!(plain > 75 && brother < plain / 2 && dry < plain - 15, "{plain} {brother} {dry}");
    }

    #[test]
    fn nobody_calls_before_time_or_on_kin() {
        let (mut w, m, c) = world(1);
        w.sim_mut(m[6]).protector = Some(c as u32);
        w.month = DUE - 1;
        (0..50).for_each(|_| month(&mut w, &m));
        assert_eq!(w.stats.dunning, Tally::default());
        w.month = DUE;
        for x in [m[6], m[7], m[8]] {
            w.sim_mut(x).mother = Some(m[10]);
        }
        (0..50).for_each(|_| month(&mut w, &m));
        assert_eq!(w.stats.dunning, Tally::default());
    }
}
