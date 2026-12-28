//! Charity: faiths that make giving to the poor a duty of every believer.
//!
//! **A duty.** A faith may come to teach that the faithful owe the hungry a share of what they have. It comes to
//! that in time where its people are devout and above all where they read and live in towns, the sooner the more
//! of them go hungry; before letters and towns hardly any does. A faith that broke with one that taught it mostly
//! keeps it. Once taught, how much it makes of it goes with how devout its people are.
//!
//! **What it does.** Every month believers of such a faith whose household has more than it keeps give some of the
//! rest to the hungry of their camp who are not of their own household, the hungriest first, and are the more
//! looked up to for it. A patron of such a faith gives more of what a hungry client needs and lends less of it
//! (see `food`), and once a year forgives a starving debtor what they owe. Temples of such a faith give out more of
//! their stores to the hungry (see `publicworks`). So the poor have a claim on the faithful, and fewer of them
//! fall into debt in a famine.
//!
//! Draws from `World::charity_rng`. `--no-charity` turns it off; it needs belief.

use crate::belief::NO_FAITH;
use crate::culture;
use crate::household;
use crate::sim::SimId;
use crate::tech::{self, Tech};
use crate::urban::{self, Tier};
use crate::world::{ChronicleKind, World, people};
use rand::Rng;
use std::collections::{BTreeMap, BTreeSet};

/// A faith's teaching of charity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Duty {
    pub since: u32,
    /// How much it makes of it, 0 to 1.
    pub strength: f32,
}

/// Yearly chance that a faith whose people are as devout as can be, all read and live in towns comes to teach it,
/// what counts for that without letters or towns, how many times as likely when all its people go hungry, and the
/// chance that a faith keeps the teaching of the one it broke with.
const COMES_TO: f32 = 0.04;
const UNLETTERED: f32 = 0.02;
const HARD: f32 = 2.0;
const KEEPS: f64 = 0.8;
/// How much a new teaching makes of it, and how far a year that goes towards its people's devotion.
const FIRST: f32 = 0.3;
const DRIFT: f32 = 0.1;
/// Months of food a household keeps before it gives, share of the rest a believer who holds the duty as strongly as
/// can be gives in a month, the most one of the hungry is given, and standing for each month of food given.
const KEEPS_BACK: f32 = 6.0;
const GIVES: f32 = 0.05;
const MOST: f32 = 1.0;
const MERIT: f32 = 0.3;
/// How much of what a patron would lend a hungry client they give instead, holding the duty as strongly as can be.
const RATHER_GIVE: f32 = 0.5;
/// Yearly chance that a lender holding it as strongly as can be forgives a starving debtor.
const FORGIVES: f32 = 0.3;
/// How many times what they would give out a temple of a faith that holds it as strongly as can be gives, less one.
const TEMPLES: f32 = 1.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub duties: BTreeMap<u32, Duty>,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Faiths that came to teach it, and that took it from the faith they broke with.
    pub taught: u32,
    pub kept: u32,
    /// Gifts to the hungry and the food in them; food patrons gave instead of lending; debts forgiven and the food
    /// owed in them.
    pub gifts: u32,
    pub given: f64,
    pub not_lent: f64,
    pub forgiven: u32,
    pub forgiven_food: f64,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.charity && world.cfg.belief
}

/// How strongly someone holds it a duty to give: their faith's teaching times their devotion.
pub(crate) fn duty(world: &World, id: SimId) -> f32 {
    let s = world.sim(id);
    if !on(world) || s.faith == NO_FAITH {
        return 0.0;
    }
    world.charity.duties.get(&s.faith).map_or(0.0, |d| d.strength * s.norms[culture::FAITH].clamp(0.0, 1.0))
}

/// Share of what a patron can spare that they give a hungry client, rather than lend: `share` as their nature has it,
/// more where they hold it a duty.
pub(crate) fn generous(world: &World, patron: SimId, share: f32) -> f32 {
    if !on(world) {
        return share;
    }
    share + (1.0 - share).max(0.0) * RATHER_GIVE * duty(world, patron)
}

/// A patron gave the hungry this much more than their nature alone would have had them give: count it.
pub(crate) fn gave(world: &mut World, more: f32) {
    if on(world) && more > 0.0 {
        world.stats.charity.not_lent += more as f64;
    }
}

/// How many times what it would give out a temple of a faith gives to the hungry.
pub(crate) fn temple(world: &World, faith: u32) -> f32 {
    if !on(world) {
        return 1.0;
    }
    1.0 + TEMPLES * world.charity.duties.get(&faith).map_or(0.0, |d| d.strength)
}

/// Once a month in the active tribe: believers who hold it a duty give to the hungry of their camp.
pub(crate) fn tribe_month(world: &mut World) {
    if !on(world) || world.charity.duties.is_empty() {
        return;
    }
    let mut members: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
    members.sort_unstable();
    let mut hungry: Vec<SimId> = members.iter().copied().filter(|&id| world.sim(id).starvation > 0.0).collect();
    if hungry.is_empty() {
        return;
    }
    hungry.sort_by(|&a, &b| world.sim(b).starvation.total_cmp(&world.sim(a).starvation).then(a.cmp(&b)));
    let mut seen: BTreeSet<SimId> = BTreeSet::new();
    for &g in &members {
        let d = duty(world, g);
        if d <= 0.0 {
            continue;
        }
        let home = household::owner(world, g);
        if crate::living::is(world, g) || crate::living::is(world, home) || !seen.insert(home) {
            continue;
        }
        let mut gift = GIVES * d * (world.sim(home).store - KEEPS_BACK);
        if gift <= 0.0 {
            continue;
        }
        let camp = world.sim(g).camp;
        for &h in &hungry {
            if gift <= 0.0 {
                break;
            }
            let s = world.sim(h);
            if s.camp != camp || s.starvation <= 0.0 || household::owner(world, h) == home {
                continue;
            }
            let given = s.starvation.min(MOST).min(gift);
            gift -= given;
            world.sim_mut(home).store -= given;
            world.sim_mut(h).starvation -= given;
            world.sim_mut(g).prestige += MERIT * given;
            let t = &mut world.stats.charity;
            (t.gifts, t.given) = (t.gifts + 1, t.given + given as f64);
        }
    }
}

/// At the turn of each year: faiths may come to teach it, those that do make more or less of it, and lenders who
/// hold it forgive starving debtors.
pub(crate) fn new_year(world: &mut World) {
    if !on(world) {
        return;
    }
    let month = world.month;
    // Each faith's grown-up followers: how many, how devout, how many read, live in towns and go hungry.
    let mut by: BTreeMap<u32, ([f32; 5], BTreeMap<u32, u32>)> = BTreeMap::new();
    for s in world.population().filter(|s| s.alive && s.is_adult() && s.faith != NO_FAITH) {
        let (f, peoples) = by.entry(s.faith).or_default();
        f[0] += 1.0;
        f[1] += s.norms[culture::FAITH];
        f[2] += tech::knows(s.knows, Tech::Writing) as u8 as f32;
        f[3] += (urban::tier(world, s.camp) == Tier::Town) as u8 as f32;
        f[4] += (s.starvation > 0.0) as u8 as f32;
        *peoples.entry(s.tribe).or_default() += 1;
    }
    for (faith, ([n, devout, letters, towns, hungry], peoples)) in by {
        let devout = devout / n;
        if let Some(d) = world.charity.duties.get_mut(&faith) {
            d.strength += DRIFT * (devout - d.strength);
            continue;
        }
        let parent = crate::belief::info(world, faith).and_then(|i| i.from).filter(|p| world.charity.duties.contains_key(p));
        if parent.is_some() {
            if world.charity_rng.gen_bool(KEEPS) {
                world.charity.duties.insert(faith, Duty { since: month, strength: FIRST });
                world.stats.charity.kept += 1;
            }
            continue;
        }
        let lettered = UNLETTERED + (1.0 - UNLETTERED) * (0.5 * letters + 0.5 * towns) / n;
        let chance = COMES_TO * devout * lettered * (1.0 + HARD * hungry / n);
        if !world.charity_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            continue;
        }
        world.charity.duties.insert(faith, Duty { since: month, strength: FIRST });
        world.stats.charity.taught += 1;
        let Some((&tribe, _)) = peoples.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))) else { continue };
        let rank = if world.stats.charity.taught == 1 { 2 } else { 1 };
        let text = format!("Those of the faith of the {} came to hold that the faithful owe the hungry a share of what they have", people(tribe));
        world.chronicle(ChronicleKind::Tribe, rank, tribe, text);
    }
    // Lenders who hold it forgive the starving what they owe them.
    if world.charity.duties.is_empty() {
        return;
    }
    let debtors: Vec<SimId> = world.food_loans.keys().copied().filter(|&d| world.sim(d).alive && world.sim(d).starvation > 0.0).collect();
    for debtor in debtors {
        let lenders: Vec<(SimId, f32)> = world.food_loans[&debtor].iter().map(|(&l, &o)| (l, o)).collect();
        for (lender, owed) in lenders {
            let d = if world.sim(lender).alive { duty(world, lender) } else { 0.0 };
            if d <= 0.0 || !world.charity_rng.gen_bool((FORGIVES * d).clamp(0.0, 1.0) as f64) {
                continue;
            }
            let loans = world.food_loans.get_mut(&debtor).expect("owes");
            loans.remove(&lender);
            if loans.is_empty() {
                world.food_loans.remove(&debtor);
            }
            world.sim_mut(lender).prestige += MERIT * owed;
            let t = &mut world.stats.charity;
            (t.forgiven, t.forgiven_food) = (t.forgiven + 1, t.forgiven_food + owed as f64);
        }
    }
}

// ---- Reports ----

/// Yearly snapshot for CSV export.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub faiths: u32,
    pub given: f64,
    pub forgiven: u32,
}

pub(crate) const CSV_HEAD: &str = ",charitable_faiths,charity_given,debts_forgiven";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{:.1},{}", self.faiths, self.given, self.forgiven)
    }
}

pub(crate) fn year(world: &World) -> Year {
    let t = &world.stats.charity;
    Year { faiths: world.charity.duties.len() as u32, given: t.given, forgiven: t.forgiven }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.charity;
    format!(
        "Charity: {} faiths came to teach that the faithful owe the hungry, and {} kept it from the faith they broke with; {} gifts to the hungry of {:.0} food, {:.0} food given by patrons that they would have lent, and {} debts of {:.0} food forgiven the starving",
        t.taught, t.kept, t.gifts, t.given, t.not_lent, t.forgiven, t.forgiven_food
    )
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for (&f, d) in &world.charity.duties {
        [f, d.since, d.strength.to_bits()].into_iter().for_each(&mut mix);
    }
    let draws = world.charity_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::ages;
    use crate::world::Config;

    fn people_of(n: u32, on: bool, seed: u64) -> (World, Vec<SimId>, u32) {
        let cfg = Config { grid: 8, founding_tribes: 1, starting_population: n, charity: on, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        w.charity_rng = rand::SeedableRng::seed_from_u64(seed);
        let mut m = w.tribes[0].members.clone();
        m.sort_unstable();
        w.activate(0);
        let (id, customs) = (w.tribe.id, w.tribe.customs);
        let god = crate::belief::found(&mut w, id, customs, None);
        for &p in &m {
            let s = w.sim_mut(p);
            (s.age, s.partner, s.camp, s.starvation, s.patron, s.store, s.faith) = (ages::ADULT + 100, None, 0, 0.0, None, 5.0, god);
            s.norms[culture::FAITH] = 1.0;
        }
        w.tribe.faith = god;
        (w, m, god)
    }

    #[test]
    fn whoever_is_played_chooses_their_own_gifts() {
        let (mut w, m, god) = people_of(6, true, 1);
        w.charity.duties.insert(god, Duty { since: 0, strength: 1.0 });
        w.sim_mut(m[1]).store = 26.0;
        w.sim_mut(m[2]).starvation = 0.6;
        crate::living::play_here(&mut w, m[1]);
        tribe_month(&mut w);
        assert_eq!(w.sim(m[1]).store, 26.0);
    }

    #[test]
    fn a_faith_comes_to_teach_it_sooner_where_people_read_and_go_hungry() {
        let years = |letters: bool, hungry: bool| {
            let mut sum = 0;
            for seed in 0..10 {
                let (mut w, m, god) = people_of(10, true, seed);
                for &p in &m {
                    let s = w.sim_mut(p);
                    if letters {
                        s.knows |= 1 << Tech::Writing as u32;
                    }
                    s.starvation = if hungry { 0.5 } else { 0.0 };
                }
                w.activate(0);
                let mut y = 0;
                while !w.charity.duties.contains_key(&god) && y < 400 {
                    new_year(&mut w);
                    y += 1;
                }
                sum += y;
            }
            sum
        };
        let (dark, lettered, hard) = (years(false, false), years(true, false), years(true, true));
        assert!(dark > lettered && lettered > hard, "{dark} {lettered} {hard}");
    }

    #[test]
    fn believers_give_to_the_hungry_patrons_give_rather_than_lend_and_temples_give_more() {
        let (mut w, m, god) = people_of(6, true, 1);
        assert_eq!((generous(&w, m[1], 0.4), temple(&w, god)), (0.4, 1.0), "nobody teaches it yet");
        w.charity.duties.insert(god, Duty { since: 0, strength: 1.0 });
        w.sim_mut(m[1]).store = 26.0;
        w.sim_mut(m[2]).starvation = 0.6;
        w.sim_mut(m[3]).starvation = 0.3;
        tribe_month(&mut w);
        // A twentieth of what is beyond six months is one month of food, of which the two hungry need 0.9.
        assert!((w.sim(m[1]).store - 25.1).abs() < 1e-4, "{}", w.sim(m[1]).store);
        assert!(w.sim(m[2]).starvation.abs() < 1e-5 && w.sim(m[3]).starvation.abs() < 1e-5);
        assert!(w.sim(m[1]).prestige > 0.0 && w.stats.charity.gifts == 2);
        assert!((generous(&w, m[1], 0.4) - (0.4 + 0.6 * RATHER_GIVE)).abs() < 1e-5);
        assert_eq!(temple(&w, god), 1.0 + TEMPLES);
    }

    #[test]
    fn lenders_who_hold_it_forgive_the_starving() {
        let (mut w, m, god) = people_of(4, true, 2);
        w.charity.duties.insert(god, Duty { since: 0, strength: 1.0 });
        w.food_loans.insert(m[2], [(m[1], 2.0)].into());
        w.sim_mut(m[2]).starvation = 0.5;
        w.activate(0);
        for _ in 0..20 {
            new_year(&mut w);
        }
        assert!(w.food_loans.is_empty() && w.stats.charity.forgiven == 1 && w.stats.charity.forgiven_food == 2.0);
    }

    #[test]
    fn switched_off_nobody_gives_and_nothing_is_drawn() {
        let (mut w, m, god) = people_of(6, false, 3);
        w.charity.duties.insert(god, Duty { since: 0, strength: 1.0 });
        w.sim_mut(m[1]).store = 26.0;
        w.sim_mut(m[2]).starvation = 0.6;
        tribe_month(&mut w);
        assert_eq!((w.sim(m[1]).store, generous(&w, m[1], 0.4), temple(&w, god)), (26.0, 0.4, 1.0));
        w.activate(0);
        new_year(&mut w);
        assert_eq!(w.charity_rng.get_word_pos(), 0);
        assert_eq!(w.stats.charity, Tally::default());
    }

    #[test]
    fn csv_columns_match_header() {
        assert_eq!(Year::default().csv().matches(',').count(), CSV_HEAD.matches(',').count());
    }
}
