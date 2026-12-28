//! Companies: foreign warbands in a chief's pay, and what they do when it stops.
//!
//! Hiring bandits for a battle is one thing (see `mercenaries`). A chief with a
//! full store, a chest of coin and enemies can do better: **take a company into service**. A
//! captain from some other people who has nothing much to look forward to at home, or a band that
//! lives in the wild, comes with everybody who is sworn to them, lives in the town and fights
//! for it like its own people do. They have to be paid every month, by whoever is chief.
//!
//! When there is nothing to pay them with, or a greedy chief keeps it, they wait a few months.
//! Then they do what they were hired for, to those who hired them. A strong company with an
//! ambitious captain **takes the seat**. One that isn't strong enough for that **robs the town** and takes to the
//! roads; and a weak one just goes home. If all goes well they stay for years, and most are given
//! land in the end and become people like any others.
//!
//! With `--no-companies` nobody serves for longer than a battle. Draws from `World::companies_rng`.

use crate::camp::{self, NO_CAMP};
use crate::crime;
use crate::farm;
use crate::genes::Trait;
use crate::intertribal;
use crate::mercenaries;
use crate::outcasts;
use crate::politics;
use crate::sieges;
use crate::sim::{DeathCause, SimId};
use crate::specialists;
use crate::violence::{self, Cause};
use crate::warbands;
use crate::world::{ChronicleKind, World, people, person};
use crate::worth;
use rand::Rng;

/// Fewest worth taking on, and how far off a chief hears of them.
const HANDS: usize = 4;
const HEARD_OF: usize = 8;
/// Pay of each a month, and for how many months a chief has to have it.
const WAGE: f32 = 0.35;
const MEANS: f32 = 10.0;
/// Coin a chief has to have to be believed.
const CHEST: f32 = 3.0;
/// Monthly chance that a chief who could sends for a company, and how much there is to that
/// without an enemy in sight.
const SENDS: f64 = 0.015;
const UNEASE: f32 = 0.15;
/// A people that hates the others this much doesn't go to serve them.
const HATES: f32 = -0.4;
/// Monthly chance that as greedy a chief as can be keeps the pay.
const WITHHELD: f32 = 0.08;
/// Months without pay from which they have had enough, and the monthly chance that they act on it.
const PATIENT: u32 = 3;
const ENOUGH: f64 = 0.3;
/// How ambitious a captain has to be to want the seat, and how strong a company has to be to take it,
/// and to rob the town, next to everybody else.
const WANTS_IT: f32 = 50.0;
const TAKES_IT: f32 = 0.4;
const ROBS_IT: f32 = 0.2;
/// Share of the others who are there to stop them, and chance that the old chief dies of it.
const AWAKE: f64 = 0.4;
const DIES: f64 = 0.5;
/// Months they serve at least, and the monthly chance that it ends after that.
const TERM: u32 = 60;
const SETTLES: f64 = 1.0 / 48.0;

/// A warband in service with another people.
#[derive(Clone, Debug, PartialEq)]
pub struct Company {
    /// Its place in `World::warbands`.
    pub band: u32,
    /// Where they come from, and whom they serve, by tribe id.
    pub from: u32,
    pub serves: u32,
    pub since: u32,
    /// Months in a row they weren't paid.
    pub unpaid: u32,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Companies taken on, and the men in them.
    pub hired: u32,
    pub men: u32,
    /// What they were paid, months of service, and months without pay.
    pub pay: f64,
    pub months: u32,
    pub unpaid: u32,
    /// How it ended: a captain took the seat, or tried to; they robbed the town, went away, or stayed for good.
    pub seized: u32,
    pub failed: u32,
    pub robbed: u32,
    pub left: u32,
    pub settled: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.companies && world.cfg.warbands && mercenaries::on(world)
}

/// The company that serves a people, by its place in `World::companies`.
pub fn serving(world: &World, tribe: u32) -> Option<usize> {
    world.companies.iter().position(|c| c.serves == tribe)
}

fn power(world: &World, who: &[SimId]) -> f32 {
    who.iter().map(|&id| world.sim(id).combat_power(world) * warbands::formation_bonus(world, id, who)).sum()
}

/// A month of those in service, and of those who are looking for some. All tribes must be in their places.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    for company in std::mem::take(&mut world.companies) {
        if let Some(company) = serve(world, company) {
            world.companies.push(company);
        }
    }
    for t in 0..world.tribes.len() {
        send_for(world, t);
    }
}

// ---- Taking them on ----

/// How much a people has to fear from those around it.
fn unease(world: &World, t: usize) -> f32 {
    let id = world.tribes[t].id;
    let shut_in = if sieges::busy(world, id) { 1.0 } else { 0.0 };
    let foes = intertribal::neighbours_of(world, t).into_iter().map(|b| -world.relation(id, world.tribes[b].id)).fold(0.0f32, f32::max);
    UNEASE + foes.max(shut_in)
}

/// Those who would come if tribe `t` sent for them: where they are, their captain and everyone who
/// comes to fight.
fn on_offer(world: &World, t: usize, at: usize) -> Option<(usize, SimId, Vec<SimId>)> {
    let us = world.tribes[t].id;
    let near = |id: SimId| world.sim(id).camp != NO_CAMP && camp::distance(world, at, world.sim(id).camp) <= HEARD_OF;
    let place = |id: SimId| world.tribes.iter().position(|x| x.members.contains(&id));
    let mut all: Vec<(usize, SimId, Vec<SimId>)> = Vec::new();
    for (b, band) in world.warbands.iter().enumerate().filter(|(_, b)| b.ended.is_none()) {
        let captain = band.captain;
        let s = world.sim(captain);
        // Someone with a table or a seat of their own has better things to do.
        if !s.alive || !near(captain) || crate::household::keeps(world, s.id) && s.store > 5.0 || s.retainer_of.is_some() || world.companies.iter().any(|c| c.band == b as u32) {
            continue;
        }
        let men: Vec<SimId> = warbands::warriors_of(world, b).filter(|&m| mercenaries::fit(world, m) && world.sim(m).retainer_of.is_none()).collect();
        let Some(home) = place(captain).filter(|&h| h != t && world.tribes[h].chief != Some(captain) && men.iter().all(|m| world.tribes[h].members.contains(m) && world.tribes[h].chief != Some(*m))) else { continue };
        if men.len() >= HANDS && men.contains(&captain) && world.relation(us, world.tribes[home].id) > HATES {
            all.push((home, captain, men));
        }
    }
    for (b, band) in world.tribes.iter().enumerate().filter(|(b, band)| *b != t && band.outcast.is_some() && world.relation(us, band.id) > HATES) {
        let men: Vec<SimId> = outcasts::grown(world, b).into_iter().filter(|&m| mercenaries::fit(world, m)).collect();
        let Some(head) = outcasts::head(world, b).filter(|&h| near(h) && men.contains(&h)) else { continue };
        if men.len() >= HANDS && band.members.iter().all(|&m| world.sim(m).bond.is_none()) {
            all.push((b, head, men));
        }
    }
    let strength = |c: &(usize, SimId, Vec<SimId>)| power(world, &c.2);
    all.into_iter().max_by(|a, b| strength(a).total_cmp(&strength(b)).then(b.1.cmp(&a.1)))
}

fn send_for(world: &mut World, t: usize) {
    let Some(chief) = world.tribes[t].chief else { return };
    if crate::living::is(world, chief) || ready(world, t, chief).is_err() { return; }
    let chance = SENDS * unease(world, t) as f64;
    if world.companies_rng.gen_bool(chance.clamp(0.0, 1.0)) {
        let _ = order(world, t, chief);
    }
}

fn ready(world: &World, t: usize, chief: SimId) -> Result<(), &'static str> {
    let tribe = &world.tribes[t];
    if tribe.outcast.is_some() || !world.sim(chief).alive || world.sim(chief).camp == NO_CAMP { return Err("you need a settled camp"); }
    if serving(world, tribe.id).is_some() { return Err("you already keep a company"); }
    if world.sim(chief).coin < CHEST { return Err("you need three coin to draw a company from home"); }
    if crime::wealth(world, chief) < MEANS * WAGE * HANDS as f32 { return Err("you need ten months of pay in hand"); }
    Ok(())
}

fn willing(world: &World, t: usize, chief: SimId) -> Result<(usize, SimId, Vec<SimId>), &'static str> {
    let band = on_offer(world, t, world.sim(chief).camp).ok_or("no company nearby will serve")?;
    if crime::wealth(world, chief) < MEANS * WAGE * band.2.len() as f32 { return Err("you need ten months of pay for the whole company"); }
    Ok(band)
}

pub(crate) fn terms(world: &World, t: usize, chief: SimId) -> Result<String, &'static str> {
    ready(world, t, chief)?;
    let (_, _, men) = willing(world, t, chief)?;
    Ok(format!("{} fighters bring their families. Pay {:.2} food each month for five years or longer. Unpaid, they may rise against you.", men.len(), WAGE * men.len() as f32))
}

pub(crate) fn order(world: &mut World, t: usize, chief: SimId) -> Result<String, String> {
    let (from, captain, men) = willing(world, t, chief)?;
    take_on(world, (from, t), captain, men, chief, world.sim(chief).camp);
    Ok(format!("You took the company of {} into your pay", person(captain)))
}

/// They come, with their wives, husbands and children.
fn take_on(world: &mut World, (a, b): (usize, usize), captain: SimId, men: Vec<SimId>, chief: SimId, at: usize) {
    let (from, to) = (world.tribes[a].id, world.tribes[b].id);
    let wild = world.tribes[a].outcast;
    let mut group = vec![captain];
    if wild.is_some() {
        group.extend(world.tribes[a].members.iter().copied().filter(|&m| m != captain && world.sim(m).alive && world.sim(m).is_born()));
    } else {
        for &m in &men {
            for x in intertribal::household(world, a, m) {
                // Whoever serves somebody else, or leads others, doesn't go just because of whom they married.
                let stays = !men.contains(&x) && (world.sim(x).role.is_some() || warbands::led_by(world, x).is_some());
                if !group.contains(&x) && !stays {
                    group.push(x);
                }
            }
        }
        farm::leave_behind(world, a, &group);
    }
    let band = warbands::led_by(world, captain);
    world.tribes[a].hideout = None;
    intertribal::move_household(world, a, b, &group, captain);
    let until = world.month + TERM;
    for &m in &group {
        let s = world.sim_mut(m);
        (s.camp, s.tribe) = (at, to);
        s.settled_until = until;
    }
    let sworn: Vec<SimId> = men.iter().copied().filter(|&m| m != captain).collect();
    let band = band.filter(|&b| world.warbands[b].ended.is_none() && world.warbands[b].captain == captain).unwrap_or_else(|| {
        for &m in &men {
            warbands::leave(world, m);
        }
        warbands::form(world, captain, &sworn)
    });
    world.stats.companies.hired += 1;
    world.stats.companies.men += men.len() as u32;
    let first = if world.stats.companies.hired == 1 { ", the first to serve abroad for pay" } else { "" };
    let of = match wild {
        Some(o) => format!("outcasts of the {}", people(o.from)),
        None => people(from),
    };
    let text = format!("{} of the {} took {} and a company of {} into their pay{first}. They were {}", person(chief), people(to), person(captain), men.len(), if wild.is_some() { of } else { format!("from the {of}") });
    world.chronicle(ChronicleKind::War, 2, to, text);
    world.companies.push(Company { band: band as u32, from, serves: to, since: world.month, unpaid: 0 });
}

// ---- Service ----

fn serve(world: &mut World, mut c: Company) -> Option<Company> {
    let t = world.tribe_index(c.serves).filter(|&t| world.tribes[t].outcast.is_none())?;
    let band = &world.warbands[c.band as usize];
    let captain = band.captain;
    let here: std::collections::BTreeSet<SimId> = world.tribes[t].members.iter().copied().collect();
    let men: Vec<SimId> = band.members.iter().copied().filter(|m| here.contains(m) && world.sim(*m).alive).collect();
    // The seat may have come to the captain some other way.
    if band.ended.is_some() || men.len() < 2 || !men.contains(&captain) || world.tribes[t].chief == Some(captain) {
        return None;
    }
    world.stats.companies.months += 1;
    let due = WAGE * men.len() as f32;
    let chief = world.tribes[t].chief.filter(|&x| world.sim(x).alive);
    let keeps = chief.is_some_and(|x| {
        let greed = crime::greed(world.sim(x)) / crime::GREED;
        !crate::living::is(world, x) && world.companies_rng.gen_bool((WITHHELD * greed).clamp(0.0, 1.0) as f64)
    });
    let payer = chief.filter(|&x| !keeps && crime::wealth(world, x) >= due);
    if let Some(chief) = payer {
        let got = men.iter().fold(0.0, |all, &m| all + worth::earns(world, chief, m, WAGE));
        world.stats.companies.pay += got as f64;
        if worth::on(world) && got < 0.5 * due {
            // Food they have no use for is no pay.
            c.unpaid += 1;
            world.stats.companies.unpaid += 1;
        } else {
            c.unpaid = 0;
        }
    } else {
        c.unpaid += 1;
        world.stats.companies.unpaid += 1;
    }
    if c.unpaid >= PATIENT && world.companies_rng.gen_bool(ENOUGH) {
        mutiny(world, t, &c, captain, &men);
        return None;
    }
    if c.unpaid == 0 && world.month >= c.since + TERM && world.companies_rng.gen_bool(SETTLES) {
        world.stats.companies.settled += 1;
        let years = (world.month - c.since) / 12;
        world.chronicle(ChronicleKind::Tribe, 1, c.serves, format!("The company of {} was given land among the {} after {years} years in their pay", person(captain), people(c.serves)));
        return None;
    }
    Some(c)
}

/// They have waited long enough.
fn mutiny(world: &mut World, t: usize, c: &Company, captain: SimId, men: &[SimId]) {
    let id = c.serves;
    let ours = power(world, men);
    let theirs = (intertribal::band(world, t, intertribal::defence(world, t)) - ours).max(1.0);
    let chief = world.tribes[t].chief.filter(|&x| world.sim(x).alive && x != captain);
    if let Some(chief) = chief {
        violence::resent(world, captain, chief, 0.8, Cause::Unpaid);
    }
    let wants = world.sim(captain).t(Trait::Ambition) >= WANTS_IT;
    match chief {
        Some(chief) if wants && ours >= TAKES_IT * theirs => seize(world, t, c, captain, men, chief),
        _ if ours >= ROBS_IT * theirs => {
            let camp = world.sim(captain).camp;
            let victims: Vec<SimId> = world.tribe_population(&world.tribes[t]).filter(|s| s.alive && s.camp == camp && !men.contains(&s.id)).map(|s| s.id).collect();
            let before = world.stats.loot;
            intertribal::carry_off(world, &victims, captain, men, 0.5, 3.0, None);
            let loot = world.stats.loot - before;
            world.stats.companies.robbed += 1;
            go(world, t, men, captain);
            let text = format!("The company of {}, unpaid for {} months, robbed the town of the {} of {loot:.0} months of food and took to the roads", person(captain), c.unpaid, people(id));
            world.chronicle(ChronicleKind::War, 2, id, text);
        }
        _ => {
            world.stats.companies.left += 1;
            go(world, t, men, captain);
            world.chronicle(ChronicleKind::War, 1, id, format!("The company of {}, unpaid for {} months, left the {}", person(captain), c.unpaid, people(id)));
        }
    }
}

/// They leave the people they served, and live in the wild till someone else has a use for them.
fn go(world: &mut World, t: usize, men: &[SimId], captain: SimId) {
    let mut group = vec![captain];
    for &m in men.iter().filter(|&&m| world.sim(m).alive) {
        for x in intertribal::household(world, t, m) {
            if !group.contains(&x) && (men.contains(&x) || world.sim(x).role.is_none()) {
                group.push(x);
            }
        }
    }
    group.retain(|&x| world.sim(x).alive);
    farm::leave_behind(world, t, &group);
    let b = outcasts::new_band(world, t);
    intertribal::move_household(world, t, b, &group, captain);
    let to = world.tribes[b].id;
    for &m in &group {
        world.sim_mut(m).tribe = to;
    }
    let id = world.tribes[t].id;
    world.shift_relation(id, to, -0.5);
}

/// The captain goes for the seat, with everybody in the town who is awake against them.
fn seize(world: &mut World, t: usize, c: &Company, captain: SimId, men: &[SimId], chief: SimId) {
    let id = c.serves;
    let camp = world.sim(captain).camp;
    let mut against: Vec<SimId> = Vec::new();
    for m in world.tribes[t].members.clone() {
        let s = world.sim(m);
        let could = s.alive && s.is_adult() && s.camp == camp && !men.contains(&m) && specialists::goes_to_war(s) && !s.is_bound(world.month);
        if could && (m == chief || specialists::is_fighter(s) || world.companies_rng.gen_bool(AWAKE)) {
            against.push(m);
        }
    }
    let mark = world.chronicle.len();
    let fierce = world.tribes[t].customs[crate::culture::FEROCITY];
    let won = intertribal::battle(world, men, &against, (fierce, fierce), (1.0, 1.0), (0.0, 1.0, Some(camp)), ("in a mutiny", None)) && world.sim(captain).alive;
    if won && world.sim(chief).alive && world.companies_rng.gen_bool(DIES) {
        world.kill_by(chief, DeathCause::Challenge, Some(captain), Some("in a mutiny".to_string()));
    }
    let rose = format!("The company of {}, unpaid for {} months, rose against {} of the {}", person(captain), c.unpaid, person(chief), people(id));
    world.activate(t);
    let seated = won && politics::seat_winner(world, captain);
    world.activate(t);
    if seated {
        world.stats.companies.seized += 1;
        world.chronicle_battle(mark, ChronicleKind::Leadership, 3, id, format!("{rose} and took the town. Its captain rules it now"), None);
        return;
    }
    world.stats.companies.failed += 1;
    let left: Vec<SimId> = men.iter().copied().filter(|&m| world.sim(m).alive).collect();
    let end = if left.is_empty() { "and was cut down to the last of them" } else { "and was driven out" };
    world.chronicle_battle(mark, ChronicleKind::Leadership, 3, id, format!("{rose} {end}"), None);
    if let Some(&first) = left.iter().find(|&&m| m == captain).or(left.first()) {
        go(world, t, &left, first);
    }
}

/// How many are in service now, for reports.
pub fn of_all(world: &World) -> u32 {
    world.companies.len() as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// Two tribes (see `guilds`), the first under a chief with coin and enemies, and six of the second
    /// sworn to a captain of their own.
    fn world(seed: u64) -> (World, SimId, Vec<SimId>) {
        let (mut w, a, b) = crate::guilds::tests::world(20);
        w.cfg = Config { warbands: true, war_prep: true, mercenaries: true, crews: true, companies: true, ..w.cfg };
        w.companies_rng = rand::SeedableRng::seed_from_u64(seed);
        w.rng = rand::SeedableRng::seed_from_u64(seed);
        w.month = 200;
        w.tribes[0].chief = Some(a[0]);
        w.tribes[0].chiefdom = true;
        (w.sim_mut(a[0]).store, w.sim_mut(a[0]).coin) = (60.0, 30.0);
        let men = b[..6].to_vec();
        warbands::form(&mut w, men[0], &men[1..]);
        (w, a[0], men)
    }

    #[test]
    fn a_played_ruler_can_bring_a_company_home() {
        use crate::living::{act, offered, Deed::Company};
        use crate::god::Act::*;
        let (mut w, chief, men) = world(1);
        act(&mut w, Live(Some(chief))).unwrap();
        offered(&w, Company);
        act(&mut w, Do(Company)).unwrap();
        assert!(men.iter().all(|m| w.tribes[0].members.contains(m)));
        assert!(act(&mut w, Do(Company)).is_err());
    }

    fn hired(seed: u64) -> (World, SimId, Vec<SimId>) {
        let (mut w, chief, men) = world(seed);
        while w.companies.is_empty() {
            send_for(&mut w, 0);
        }
        (w, chief, men)
    }

    #[test]
    fn whoever_is_played_pays_a_company_already_hired() {
        let (mut w, chief, _) = hired(1);
        w.sim_mut(chief).traits.set(Trait::Generosity, 0.0);
        w.sim_mut(chief).traits.set(Trait::Ambition, 100.0);
        crate::living::act(&mut w, crate::god::Act::Live(Some(chief))).unwrap();
        let before = w.companies_rng.get_word_pos();
        let c = w.companies.remove(0);
        assert_eq!(serve(&mut w, c).unwrap().unpaid, 0);
        assert_eq!(w.companies_rng.get_word_pos(), before);
    }

    #[test]
    fn whoever_is_played_neither_hires_a_company_nor_takes_it_abroad() {
        let (mut w, chief, men) = world(1);
        crate::living::act(&mut w, crate::god::Act::Live(Some(chief))).unwrap();
        for _ in 0..500 { send_for(&mut w, 0); }
        assert!(w.companies.is_empty());
        crate::living::act(&mut w, crate::god::Act::Live(Some(men[0]))).unwrap();
        assert!(on_offer(&w, 0, w.sim(chief).camp).is_none());
    }

    #[test]
    fn a_chief_with_coin_takes_a_company_into_service() {
        let (w, _, men) = hired(1);
        assert_eq!((w.stats.companies.hired, w.stats.companies.men), (1, 6));
        assert!(men.iter().all(|&m| w.tribes[0].members.contains(&m) && w.sim(m).camp == w.sim(w.tribes[0].members[0]).camp && w.sim(m).tribe == w.tribes[0].id));
        assert_eq!((warbands::led_by(&w, men[0]), serving(&w, w.tribes[0].id)), (Some(0), Some(0)));
        assert!(w.chronicle.last().unwrap().text.contains("a company of 6 into their pay, the first to serve abroad for pay"));
        // Not one who can't pay for long, nor one who hates them, nor without the switch.
        type Change = fn(&mut World, SimId);
        let without: [Change; 3] = [
            |w, c| (w.sim_mut(c).store, w.sim_mut(c).coin) = (5.0, 1.0),
            |w, _| w.shift_relation(w.tribes[0].id, w.tribes[1].id, -0.9),
            |w, _| w.cfg.companies = false,
        ];
        for change in without {
            let (mut w, chief, _) = world(1);
            change(&mut w, chief);
            for _ in 0..2000 {
                if on(&w) {
                    send_for(&mut w, 0);
                } else {
                    month(&mut w);
                }
            }
            assert!(w.companies.is_empty());
        }
    }

    #[test]
    fn they_are_paid_every_month_and_most_stay_for_good() {
        let (mut w, chief, men) = hired(2);
        w.sim_mut(chief).traits.set(Trait::Generosity, 100.0);
        let had = crime::wealth(&w, chief);
        let c = w.companies.pop().unwrap();
        let c = serve(&mut w, c).unwrap();
        let due = WAGE * men.len() as f32;
        assert!((had - crime::wealth(&w, chief) - due).abs() < 1e-3 && (w.stats.companies.pay as f32 - due).abs() < 1e-3 && c.unpaid == 0);
        let mut left = Some(c);
        while let Some(c) = left {
            w.sim_mut(chief).store = 60.0;
            w.month += 1;
            left = serve(&mut w, c);
        }
        assert_eq!(w.stats.companies.settled, 1);
        assert!(w.month >= 200 + TERM && w.chronicle.last().unwrap().text.contains("was given land"));
    }

    #[test]
    fn a_company_that_is_not_paid_turns_on_the_town() {
        let (mut seized, mut failed, mut robbed) = (0, 0, 0);
        for seed in 0..60 {
            let (mut w, chief, men) = hired(seed);
            (w.sim_mut(chief).store, w.sim_mut(chief).coin) = (0.0, 0.0);
            let bold = seed % 2 == 0;
            w.sim_mut(men[0]).traits.set(Trait::Ambition, if bold { 90.0 } else { 20.0 });
            for id in w.tribes[0].members.clone() {
                let theirs = men.contains(&id);
                let s = w.sim_mut(id);
                for t in [Trait::Strength, Trait::Dexterity, Trait::Constitution] {
                    s.traits.set(t, if theirs { 95.0 } else { 20.0 });
                }
                s.grain = if theirs { 0.0 } else { 3.0 };
            }
            w.sim_mut(chief).grain = 0.0;
            let mut months = 0;
            let mut company = w.companies.pop();
            while let Some(c) = company {
                w.month += 1;
                months += 1;
                company = serve(&mut w, c);
            }
            assert!(months >= PATIENT);
            let t = &w.stats.companies;
            assert_eq!(t.seized + t.failed + t.robbed + t.left, 1, "{t:?}");
            assert!(bold || t.seized + t.failed == 0);
            if t.seized == 1 {
                assert_eq!(w.tribes[0].chief, Some(men[0]));
                assert!(w.chronicle.iter().any(|e| e.text.contains("took the town. Its captain rules it now")));
            }
            if t.robbed == 1 {
                assert!(w.stats.loot > 0.0 && men.iter().all(|m| !w.tribes[0].members.contains(m)));
                assert!(w.tribes.last().unwrap().outcast.is_some());
            }
            (seized, failed, robbed) = (seized + t.seized, failed + t.failed, robbed + t.robbed);
        }
        assert!(seized > 5 && robbed > 5, "{seized} {failed} {robbed}");
    }

    #[test]
    fn men_with_full_stores_are_not_paid_with_food() {
        let unpaid = |store: f32, coin: f32| {
            let (mut w, chief, men) = hired(2);
            (w.cfg.trade, w.cfg.free_prices) = (true, true);
            w.sim_mut(chief).traits.set(Trait::Generosity, 100.0);
            (w.sim_mut(chief).store, w.sim_mut(chief).coin) = (60.0, coin);
            w.sim_mut(chief).knows |= crate::tech::with(&[crate::tech::Tech::Coinage]);
            for &m in &men {
                (w.sim_mut(m).store, w.sim_mut(m).patron) = (store, None);
            }
            let c = w.companies.pop().unwrap();
            serve(&mut w, c).unwrap().unpaid
        };
        assert_eq!([unpaid(0.0, 0.0), unpaid(600.0, 0.0), unpaid(600.0, 30.0)], [0, 1, 0]);
    }
}
