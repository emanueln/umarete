//! Kidnapping: people carried off for a ransom, or to be sold.
//!
//! Gangs (see `bosses`) and bands of outcasts and bandits do it, as greedy as
//! whoever leads them or as hungry as they all are. They look for the child, the
//! husband or wife, the brother or sister of someone who keeps food or coin, at
//! home or in a tribe nearby, and ask for a share of it. The family may pay, or
//! gather their people and fight for them, or do neither. Someone nobody pays for
//! is let go in the end, or killed, or sold.
//!
//! Others are taken because nobody rich will miss them. They are sold at once,
//! always outside their own people, who would only set them free: to slavers, to
//! an innkeeper who sells company (see `vice`), or to any household that wants a slave.
//! Only grown people are ever sold or killed; children are let go.
//!
//! Everything here draws from `World::vice_rng`.

use crate::bondage;
use crate::bosses;
use crate::camp::{self, NO_CAMP};
use crate::combat;
use crate::crews;
use crate::crime::{self, Deed};
use crate::culture;
use crate::genes::Trait;
use crate::life;
use crate::maths;
use crate::outcasts;
use crate::politics;
use crate::sim::{DeathCause, SimId, ages};
use crate::slavers;
use crate::social;
use crate::specialists;
use crate::vice;
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, World, people, person};
use crate::worth;
use rand::Rng;

/// Monthly chance that a gang or band under the greediest leader takes someone.
/// The least greed and the hunger of their people add to it.
const RATE: f32 = 0.15;
const ANYONE: f32 = 0.15;
const HUNGER: f32 = 0.4;
/// Fewest people it takes, besides whoever leads them.
const HANDS: usize = 2;
/// What a family must have for it to be worth it, the share of it that is asked
/// for, and the most.
const RICH: f32 = 5.0;
const SHARE: f32 = 0.4;
const MOST: f32 = 10.0;
/// Families a gang considers, and how much of its daring is left against its own chief's.
const MARKS: usize = 6;
const CHIEFS: f32 = 0.3;
/// Children are carried off from this age.
const YOUNGEST: u32 = 5 * 12 + ages::BIRTH;
/// How much harder grown people are to carry off, and how much a watch kept over
/// the ground helps.
const STRUGGLE: f32 = 0.1;
const WATCH: f32 = 0.3;
/// Chance that one of those seen doing it is killed on the spot.
const CUT_DOWN: f64 = 0.2;
/// Share of someone's work they do while they are held.
pub const HELD_LABOUR: f32 = 0.05;
/// Months until those who hold someone give up on a ransom, and how much less they
/// ask for every month.
const PATIENCE: u32 = 5;
const COMES_DOWN: f32 = 0.9;
/// Monthly chance that a family who could pays, at least and by how much they care.
const PAYS: f32 = 0.1;
const CARES: f32 = 0.6;
/// Monthly chance that the boldest try to free someone, and odds they need for it.
const RESCUE: f32 = 0.2;
const NERVE: f32 = 0.8;
/// Chance that whoever took them dies in it, and that the one they held does.
const CAPTOR_DEATH: f64 = 0.4;
const HOSTAGE_DEATH: f64 = 0.08;
/// Monthly chance that someone gets away, grown up or not.
const SLIPS_OUT: f64 = 0.04;
const CHILD_SLIPS_OUT: f64 = 0.01;
/// Chance that the least generous kill a grown hostage nobody pays for.
const KILLED: f32 = 0.5;
/// Share of what comes in that goes round among those who helped.
const MENS_SHARE: f32 = 0.4;
/// How far those who buy people may live from those who sell them, and what they
/// pay for someone taken like this, next to the usual.
const SALE_REACH: usize = 6;
const STOLEN_GOODS: f32 = 0.7;
/// Oldest who are taken to be sold, and the chance that a gang that could ask for a
/// ransom would rather sell someone.
const TOO_OLD: u32 = 38 * 12;
const RATHER_SELL: f64 = 0.35;
/// How far custom must favour slavery for an ordinary household to buy.
const BUYS: f32 = 0.35;
/// Grudges over it, and what it does between tribes.
const OUTRAGE: f32 = 0.7;
const TRIED: f32 = 0.4;
const SOURED: f32 = 0.06;

/// Someone held for a ransom. They still count among their own people, but they do
/// next to nothing there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hostage {
    pub victim: SimId,
    /// Who leads those who hold them, and who is asked to pay.
    pub captor: SimId,
    pub payer: SimId,
    /// What they want, in months of food.
    pub asked: f32,
    pub since: u32,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Tries that somebody saw.
    pub seen: u32,
    /// People taken for a ransom, and children among them; and by bands of outcasts.
    pub taken: u32,
    pub children: u32,
    pub by_bands: u32,
    /// How it ended for them.
    pub ransomed: u32,
    pub ransom: f32,
    pub rescued: u32,
    pub fled: u32,
    pub let_go: u32,
    pub killed: u32,
    /// Hostages sold when nobody paid, and people taken only to be sold.
    pub sold: u32,
    pub snatched: u32,
    pub price: f32,
    /// Attempts to free someone that failed.
    pub beaten_off: u32,
}

pub fn on(world: &World) -> bool {
    world.cfg.kidnapping && world.cfg.crime
}

/// Whether someone is being held for a ransom.
pub fn held(world: &World, id: SimId) -> bool {
    world.hostages.iter().any(|h| h.victim == id)
}

/// A gang or a band that could carry someone off.
struct Party {
    tribe: usize,
    leader: SimId,
    men: Vec<SimId>,
}

fn fit(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.alive && s.is_adult() && !s.is_bound(world.month) && specialists::goes_to_war(s)
}

fn parties(world: &World) -> Vec<Party> {
    let mut all = Vec::new();
    for tribe in 0..world.tribes.len() {
        let near = |leader: SimId, x: SimId| x != leader && !crate::living::is(world, x) && fit(world, x) && camp::within_reach(world, leader, x);
        let placed = |leader: SimId| !crate::living::is(world, leader) && world.sim(leader).camp != NO_CAMP && !held(world, leader);
        if world.tribes[tribe].outcast.is_some() {
            let Some(leader) = outcasts::head(world, tribe).filter(|&l| placed(l)) else { continue };
            let men = outcasts::grown(world, tribe).into_iter().filter(|&x| near(leader, x)).collect();
            all.push(Party { tribe, leader, men });
            continue;
        }
        let mut leaders: Vec<SimId> = world.tribes[tribe].members.iter().copied().filter(|&id| world.sim(id).alive && bosses::gang_of(world, id).is_some()).collect();
        leaders.sort_unstable();
        for leader in leaders.into_iter().filter(|&l| placed(l)) {
            let c = bosses::gang_of(world, leader).expect("they lead one");
            let men = world.crews[c].members.iter().copied().filter(|&x| world.sim(x).tribe == world.sim(leader).tribe && near(leader, x)).collect();
            all.push(Party { tribe, leader, men });
        }
    }
    all.retain(|p| p.men.len() >= crate::unfree::kidnap_hands(world, HANDS));
    all
}

/// A month of it, with every tribe in its place.
pub fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    for h in std::mem::take(&mut world.hostages) {
        if let Some(h) = hold(world, h) {
            world.hostages.push(h);
        }
    }
    for p in parties(world) {
        // They may have lost people to somebody else's business this month.
        if !world.sim(p.leader).alive || world.hostages.iter().any(|h| h.captor == p.leader) {
            continue;
        }
        let hungry = p.men.iter().map(|&m| world.sim(m).starvation.clamp(0.0, 1.0)).sum::<f32>() / p.men.len() as f32;
        let drive = crime::greed(world.sim(p.leader)) / crime::GREED + ANYONE + HUNGER * hungry;
        if world.vice_rng.gen_bool((RATE * drive).clamp(0.0, 1.0) as f64) {
            carry_off(world, &p);
        }
    }
    for t in 0..world.tribes.len() {
        if world.tribes[t].members.iter().any(|&id| !world.sim(id).alive) {
            world.activate(t);
            life::handle_deaths(world);
            world.activate(t);
        }
    }
}

/// Someone who could be carried off, where they live, and who would pay for them.
#[derive(Clone, Copy)]
struct Mark {
    victim: SimId,
    home: usize,
    payer: Option<SimId>,
}

/// Whether a gang could get at someone, and would.
fn in_the_open(world: &World, p: &Party, id: SimId) -> bool {
    let (s, boss) = (world.sim(id), world.sim(p.leader));
    let gang = boss.crew.is_some() && (s.crew == boss.crew || s.protector == boss.crew);
    s.alive
        && s.camp != NO_CAMP
        && camp::distance(world, boss.camp, s.camp) <= crews::PROWL_REACH
        && !s.is_bound(world.month)
        && s.bond.is_none()
        && !gang
        && !social::close_kin(boss, s)
        && !held(world, id)
}

/// The people of tribes a gang would take someone from: friends are left alone,
/// the better the friends.
fn hunting_grounds(world: &mut World, p: &Party) -> Vec<usize> {
    let us = world.tribes[p.tribe].id;
    (0..world.tribes.len())
        .filter(|&t| world.tribes[t].outcast.is_none() && !world.tribes[t].members.is_empty())
        .collect::<Vec<_>>()
        .into_iter()
        .filter(|&t| t == p.tribe || !world.vice_rng.gen_bool(world.relation(us, world.tribes[t].id).clamp(0.0, 1.0) as f64))
        .collect()
}

/// Whose family has the most to give, among some a gang knows of.
fn for_ransom(world: &mut World, p: &Party, grounds: &[usize]) -> Option<Mark> {
    let mut rich: Vec<(usize, SimId)> = Vec::new();
    for &t in grounds {
        let members = &world.tribes[t].members;
        let boss = world.sim(p.leader);
        let could = |&x: &SimId| {
            let s = world.sim(x);
            let ours = (s.crew.is_some() && s.crew == boss.crew) || (s.protector.is_some() && s.protector == boss.crew);
            s.alive && s.is_adult() && s.bond.is_none() && x != p.leader && !ours && !social::close_kin(boss, s) && crime::wealth(world, x) >= RICH
        };
        rich.extend(members.iter().copied().filter(could).map(|x| (t, x)));
    }
    let mut best: Option<(Mark, f32)> = None;
    for (home, payer) in social::sample(&rich, MARKS, &mut world.vice_rng) {
        let s = world.sim(payer);
        let family = social::kin_of(world, payer).into_iter().chain(s.children.iter().copied().filter(|&c| !world.sim(c).is_adult()));
        let could = |&x: &SimId| {
            let v = world.sim(x);
            in_the_open(world, p, x) && v.tribe == s.tribe && v.age >= YOUNGEST && world.tribes[home].chief != Some(x)
        };
        let Some(victim) = family.filter(could).max_by(|&a, &b| care(world, payer, a).total_cmp(&care(world, payer, b)).then(b.cmp(&a))) else { continue };
        let daring = if world.tribes[home].chief == Some(payer) { CHIEFS } else { 1.0 };
        let worth = ask(world, payer) * care(world, payer, victim) * daring;
        if best.as_ref().is_none_or(|b| worth > b.1) {
            best = Some((Mark { victim, home, payer: Some(payer) }, worth));
        }
    }
    best.map(|b| b.0)
}

/// Someone grown whom nobody with much would miss.
fn for_sale(world: &mut World, p: &Party, grounds: &[usize]) -> Option<Mark> {
    let mut poor: Vec<Mark> = Vec::new();
    for &home in grounds {
        let could = |&x: &SimId| {
            let s = world.sim(x);
            s.is_adult() && s.age < TOO_OLD && s.carrying.is_none() && world.tribes[home].chief != Some(x) && in_the_open(world, p, x) && crime::wealth(world, x) < RICH && s.role.is_none()
        };
        poor.extend(world.tribes[home].members.iter().copied().filter(could).map(|victim| Mark { victim, home, payer: None }));
    }
    (!poor.is_empty()).then(|| poor[maths::pick(&mut world.vice_rng, poor.len())])
}

/// What is asked of someone.
fn ask(world: &World, payer: SimId) -> f32 {
    (SHARE * crime::wealth(world, payer)).min(MOST)
}

/// How much someone would give up for a relative, 0 to 1.
fn care(world: &World, payer: SimId, victim: SimId) -> f32 {
    let (p, v) = (world.sim(payer), world.sim(victim));
    if v.is_adult() { social::kin_bias(p).max(if v.partner == Some(payer) || p.partner == Some(victim) { 0.5 } else { 0.0 }) } else { 0.4 + 0.6 * p.t(Trait::ParentalInvestment) / 100.0 }
}

/// A gang goes out to take someone.
fn carry_off(world: &mut World, p: &Party) {
    let small = p.men.len() < HANDS;
    if small && !bondage_on(world) {
        return;
    }
    let grounds = hunting_grounds(world, p);
    let bandit = world.tribes[p.tribe].hideout.is_some();
    let sells = bondage_on(world) && (small || world.vice_rng.gen_bool(crate::unfree::kidnap_rather_sell(world, bandit, RATHER_SELL)));
    let mark = if sells { None } else { for_ransom(world, p, &grounds) };
    let mark = match mark {
        Some(m) => Some(m),
        None if bondage_on(world) => for_sale(world, p, &grounds),
        None => None,
    };
    let Some(Mark { victim, home, payer }) = mark else { return };
    // Nobody is taken to be sold unless there is someone to buy them.
    let buyer = if payer.is_none() { buyer(world, victim, home, p.leader) } else { None };
    if payer.is_none() && buyer.is_none() {
        return;
    }
    let (us, them) = (world.tribes[p.tribe].id, world.tribes[home].id);
    let band = world.tribes[p.tribe].outcast.is_some();
    let at = world.sim(victim).camp;
    let grown = world.sim(victim).is_adult();
    let seen = crime::SEEN_BASE + crime::SEEN_COHESION * world.tribes[home].cohesion + WATCH * world.land.watch[at] + if grown { STRUGGLE } else { 0.0 };
    if let Some(c) = bosses::gang_of(world, p.leader) {
        world.crews[c].jobs += 1;
    }
    for x in p.men.iter().copied().chain([p.leader]) {
        world.sim_mut(x).last_job = world.month;
    }
    let asker = payer.unwrap_or(victim);
    if world.vice_rng.gen_bool(seen.clamp(0.0, 1.0) as f64) {
        world.stats.kidnap.seen += 1;
        if us != them {
            world.shift_relation(us, them, -SOURED);
        }
        let man = p.men[maths::pick(&mut world.vice_rng, p.men.len())];
        violence::resent(world, asker, man, TRIED, Cause::Carried(victim));
        if world.vice_rng.gen_bool(CUT_DOWN) {
            let near = world.tribes[home].members.iter().copied().filter(|&m| m != man && fit(world, m) && world.sim(m).crew.is_none_or(|c| world.sim(man).crew != Some(c)));
            let guard = near.min_by_key(|&m| (camp::steps_to(world, m, at), m));
            world.kill_by(man, DeathCause::Raid, guard, Some(format!("when they came to carry off {}", person(victim))));
        } else if us == them {
            world.activate(home);
            crime::denounce(world, man, asker, Deed::Abduction);
            world.activate(home);
        }
        return;
    }
    let Some(payer) = payer else {
        let (b, buyer) = buyer.expect("checked above");
        world.stats.kidnap.snatched += 1;
        for k in social::kin_of(world, victim) {
            let hurt = OUTRAGE * social::kin_bias(world.sim(k));
            violence::resent(world, k, p.leader, hurt, Cause::Carried(victim));
        }
        sell(world, p, victim, home, (b, buyer));
        let from = if band { "Outcasts".to_string() } else { format!("The gang of {}", person(p.leader)) };
        let to = whom(world, buyer);
        let text = format!("{from} carried off {} of the {} and sold them to {to} of the {}", person(victim), people(them), people(world.tribes[b].id));
        world.chronicle(ChronicleKind::Blood, 1, them, text);
        return;
    };
    let asked = ask(world, payer);
    world.hostages.push(Hostage { victim, captor: p.leader, payer, asked, since: world.month });
    let tally = &mut world.stats.kidnap;
    tally.taken += 1;
    tally.children += !grown as u32;
    tally.by_bands += band as u32;
    if us != them {
        world.shift_relation(us, them, -SOURED);
    }
    violence::resent(world, payer, p.leader, OUTRAGE, Cause::Carried(victim));
    let from = if band { format!("The outcasts under {}", person(p.leader)) } else { format!("The gang of {}", person(p.leader)) };
    let kin = violence::relation(world, victim, payer).map_or(String::new(), |r| format!("{r} "));
    let chief = world.tribes[home].chief == Some(payer);
    let title = if chief { "the chief, " } else { "" };
    let text = format!("{from} carried off {} and wanted {asked:.0} months of food from {kin}{title}{}", person(victim), person(payer));
    world.chronicle(ChronicleKind::Blood, if chief { 3 } else { 1 }, them, text);
}

fn bondage_on(world: &World) -> bool {
    world.cfg.bondage
}

/// What a buyer is, for the chronicle.
fn whom(world: &World, buyer: SimId) -> String {
    if slavers::deals(world, buyer) {
        if crate::guilds::led_by(world, buyer).is_some_and(|g| world.guilds[g].ring) {
            format!("{}, who ran a slaving ring", person(buyer))
        } else {
            format!("{}, a slaver", person(buyer))
        }
    } else if vice::keeps_brothel(world, buyer) {
        format!("{}, who kept a tavern", person(buyer))
    } else {
        person(buyer)
    }
}

/// Who would buy someone taken from tribe `home`, near enough to whoever has them:
/// slavers first, then innkeepers, then the richest. Never their own people.
fn buyer(world: &World, victim: SimId, home: usize, captor: SimId) -> Option<(usize, SimId)> {
    let reach = crate::unfree::kidnap_sale_reach(world, SALE_REACH);
    let buys = crate::unfree::kidnap_buys(world, BUYS);
    let (price, from) = (STOLEN_GOODS * bondage::fetches(world, victim, captor), world.sim(captor).camp);
    let mut best: Option<((u8, f32), usize, SimId)> = None;
    for (b, tribe) in world.tribes.iter().enumerate().filter(|(b, t)| *b != home && t.outcast.is_none()) {
        let custom = bondage::local_slaving(world, tribe) >= buys && slavers::tolerated(world, tribe);
        for &m in tribe.members.iter().filter(|&&m| m != captor) {
            let s = world.sim(m);
            if !s.alive || s.camp == NO_CAMP || camp::distance(world, from, s.camp) > reach || !bondage::could_buy(world, m, price) {
                continue;
            }
            let tavern_ring = crate::unfree::on(world) && custom && vice::keeps(world, m, vice::Trade::Tavern).is_some();
            let trade = if slavers::deals(world, m) {
                2
            } else if vice::of_age(world.sim(victim)) && (vice::keeps_brothel(world, m) || tavern_ring) {
                1
            } else if custom {
                0
            } else {
                continue;
            };
            let score = (trade, crime::wealth(world, m));
            if best.as_ref().is_none_or(|(x, ..)| score > *x) {
                best = Some((score, b, m));
            }
        }
    }
    best.map(|(_, b, m)| (b, m))
}

/// Someone taken from tribe `home` goes to a buyer elsewhere, who pays for them.
fn sell(world: &mut World, p: &Party, victim: SimId, home: usize, (b, buyer): (usize, SimId)) {
    let price = STOLEN_GOODS * bondage::fetches(world, victim, p.leader);
    if !bondage::capture(world, home, b, victim, buyer) {
        return;
    }
    let paid = worth::pay_off(world, buyer, p.leader, price, None);
    world.stats.kidnap.price += paid;
    takings(world, p, paid);
}

/// Whoever leads them gives those who helped their part of what came in.
fn takings(world: &mut World, p: &Party, got: f32) {
    let men: Vec<SimId> = p.men.iter().copied().filter(|&m| world.sim(m).alive).collect();
    for &m in &men {
        crime::pay(world, p.leader, m, MENS_SHARE * got / men.len() as f32);
    }
    if let Some(c) = bosses::gang_of(world, p.leader) {
        world.crews[c].takings += got;
    }
}

/// The party someone's captor has now.
fn party_of(world: &World, captor: SimId) -> Option<Party> {
    let tribe = world.tribes.iter().position(|t| t.members.contains(&captor))?;
    let gang = bosses::gang_of(world, captor);
    let band = world.tribes[tribe].outcast.is_some();
    let ours = |x: &SimId| *x != captor && fit(world, *x) && (band || world.sim(*x).crew.map(|c| c as usize) == gang && gang.is_some()) && camp::within_reach(world, captor, *x);
    Some(Party { tribe, leader: captor, men: world.tribes[tribe].members.iter().copied().filter(ours).collect() })
}

pub(crate) fn odds(world: &World, id: SimId) -> f64 {
    if world.sim(id).is_adult() { SLIPS_OUT } else { CHILD_SLIPS_OUT }
}

fn slips_out(world: &mut World, h: Hostage, tribe: u32) -> bool {
    if !world.vice_rng.gen_bool(odds(world, h.victim)) { return false; }
    world.stats.kidnap.fled += 1;
    world.chronicle(ChronicleKind::Blood, 1, tribe, format!("{} got away from {}, who had carried them off", person(h.victim), person(h.captor)));
    true
}

pub(crate) fn flee(world: &mut World, id: SimId, t: usize) -> bool {
    let i = world.hostages.iter().position(|h| h.victim == id).unwrap();
    if !slips_out(world, world.hostages[i], world.tribes[t].id) { return false; }
    world.hostages.remove(i);
    true
}

/// A month of being held. Returns the hostage unless it is over.
fn hold(world: &mut World, mut h: Hostage) -> Option<Hostage> {
    let v = world.sim(h.victim);
    if !v.alive {
        return None;
    }
    let home = world.tribes.iter().position(|t| t.members.contains(&h.victim));
    let party = party_of(world, h.captor).filter(|p| world.sim(h.captor).alive && !world.sim(h.captor).is_bound(world.month) && !p.men.is_empty());
    let (Some(home), Some(party)) = (home, party) else {
        // Nobody is left to hold them, or they are among other people by now.
        world.stats.kidnap.let_go += 1;
        return None;
    };
    let tribe = world.tribes[home].id;
    for x in party.men.iter().copied().chain([h.captor]) {
        world.sim_mut(x).last_job = world.month;
    }
    let family = world.sim(h.payer).alive && world.sim(h.payer).tribe == world.sim(h.victim).tribe;
    if family && crime::wealth(world, h.payer) >= h.asked {
        let pays = PAYS + CARES * care(world, h.payer, h.victim);
        if world.vice_rng.gen_bool(pays.clamp(0.0, 1.0) as f64) {
            let Some(paid) = worth::pay(world, h.payer, h.captor, h.asked) else {
                // They want something better than that.
                return Some(h);
            };
            takings(world, &party, paid);
            world.stats.kidnap.ransomed += 1;
            world.stats.kidnap.ransom += paid;
            let text = format!("{} paid {} {paid:.0} months of food and had {} back", person(h.payer), person(h.captor), person(h.victim));
            world.chronicle(ChronicleKind::Blood, 1, tribe, text);
            return None;
        }
    }
    if family && fit(world, h.payer) && rescue(world, &h, home, &party) {
        return None;
    }
    if !world.sim(h.victim).alive {
        return None;
    }
    if !crate::living::is(world, h.victim) && slips_out(world, h, tribe) { return None; }
    if world.month - h.since < PATIENCE {
        h.asked *= COMES_DOWN;
        return Some(h);
    }
    give_up(world, &h, home, &party);
    None
}

/// Nobody paid. The grown are sold if anyone will have them, or killed by the
/// hard-hearted, and everyone else is let go.
fn give_up(world: &mut World, h: &Hostage, home: usize, party: &Party) {
    let (tribe, v) = (world.tribes[home].id, person(h.victim));
    let s = world.sim(h.victim);
    let could_sell = bondage_on(world) && s.is_adult() && s.bond.is_none() && s.carrying.is_none() && world.tribes[home].chief != Some(h.victim);
    if let Some((b, buyer)) = could_sell.then(|| buyer(world, h.victim, home, h.captor)).flatten() {
        world.stats.kidnap.sold += 1;
        sell(world, party, h.victim, home, (b, buyer));
        let text = format!("Nobody paid for {v}, and {} sold them to {} of the {}", person(h.captor), whom(world, buyer), people(world.tribes[b].id));
        world.chronicle(ChronicleKind::Blood, 2, tribe, text);
        return;
    }
    let hard = KILLED * (1.0 - world.sim(h.captor).t(Trait::Generosity) / 100.0);
    if world.sim(h.victim).is_adult() && world.vice_rng.gen_bool(hard.clamp(0.0, 1.0) as f64) {
        world.stats.kidnap.killed += 1;
        world.kill_by(h.victim, DeathCause::Murder, Some(h.captor), Some("when nobody paid for them".into()));
        return;
    }
    world.stats.kidnap.let_go += 1;
    world.chronicle(ChronicleKind::Blood, 0, tribe, format!("{} let {v} go when nobody paid for them", person(h.captor)));
}

/// The family may gather those who would come, if they think they can win. Returns
/// whether it is over.
fn rescue(world: &mut World, h: &Hostage, home: usize, party: &Party) -> bool {
    let division = world.tribes[home].customs[culture::DIVISION];
    let power = |world: &World, x: SimId| social::fighting_power(world, world.sim(x), division);
    let leader = world.sim(h.payer);
    let comes = |&x: &SimId| {
        let s = world.sim(x);
        x != h.payer && x != h.victim && fit(world, x) && camp::within_reach(world, h.payer, x) && (s.patron == Some(h.payer) || social::close_kin(s, leader)) && !party.men.contains(&x) && x != h.captor
    };
    let ours: Vec<SimId> = world.tribes[home].members.iter().copied().filter(comes).collect();
    let sum = |world: &World, side: &[SimId]| side.iter().map(|&x| power(world, x)).sum::<f32>();
    let (own, other) = (sum(world, &ours), sum(world, &party.men));
    let odds = (own + power(world, h.payer)) / (other + power(world, h.captor)).max(1.0);
    let nerve = RESCUE * (0.4 + leader.t(Trait::Ambition) / 100.0) * odds.min(1.5) * care(world, h.payer, h.victim);
    if odds < NERVE || !world.vice_rng.gen_bool(nerve.clamp(0.0, 1.0) as f64) {
        return false;
    }
    let won = combat::duel_with_backing(
        &world.sims[h.payer as usize],
        own / politics::POWER_PER_ROLL_BONUS,
        &world.sims[h.captor as usize],
        other / politics::POWER_PER_ROLL_BONUS,
        &mut world.vice_rng,
    );
    let (tribe, until) = (world.tribes[home].id, world.month + 1 + crime::BEATEN_MONTHS);
    let (p, c, v) = (person(h.payer), person(h.captor), person(h.victim));
    let dies = world.vice_rng.gen_bool(HOSTAGE_DEATH);
    if dies {
        world.stats.kidnap.killed += 1;
        world.kill_by(h.victim, DeathCause::Murder, Some(h.captor), Some(format!("when {p} came to free them")));
    }
    if !won {
        world.stats.kidnap.beaten_off += 1;
        world.sim_mut(h.payer).beaten_until = until;
        world.chronicle(ChronicleKind::Blood, 1, tribe, format!("{p} tried to free {v} from {c}, and was beaten off"));
        return dies;
    }
    world.stats.kidnap.rescued += !dies as u32;
    if world.vice_rng.gen_bool(CAPTOR_DEATH) {
        crate::guards::fell(world, h.captor, crate::guards::End::Clash);
        world.kill_by(h.captor, DeathCause::Violence, Some(h.payer), Some(format!("to free {v}")));
    } else {
        world.sim_mut(h.captor).beaten_until = until;
        let text = if dies { format!("{p} and their people beat {c}, too late for {v}") } else { format!("{p} and their people beat {c} and brought {v} home") };
        world.chronicle(ChronicleKind::Blood, 2, tribe, text);
        violence::resent(world, h.captor, h.payer, TRIED, Cause::Beaten);
    }
    true
}

/// People are held somewhere right now, for whoever looks at a tribe.
pub fn missing(world: &World, tribe: u32) -> usize {
    world.hostages.iter().filter(|h| world.sim(h.victim).tribe == tribe).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Sex;
    use crate::world::Config;

    /// Two tribes of unrelated grown people, two steps apart. In the first is a gang
    /// of five; in the second someone rich, and their child.
    fn world(seed: u64) -> (World, Vec<SimId>, Vec<SimId>) {
        let cfg = Config { grid: 8, founding_tribes: 2, starting_population: 16, disease: false, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        w.vice_rng = rand::SeedableRng::seed_from_u64(seed);
        let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        for (side, cell) in [(&a, 0), (&b, 1)] {
            for &id in side {
                let s = w.sim_mut(id);
                (s.age, s.partner, s.camp, s.starvation, s.patron, s.store, s.mother, s.father) = (ages::ADULT + 100, None, cell, 0.0, None, 0.0, None, None);
                (s.children, s.wives, s.carrying, s.sits_out, s.sex) = (Vec::new(), Vec::new(), None, false, Sex::Male);
                for t in Trait::ALL {
                    s.traits.set(t, 50.0);
                }
            }
        }
        for t in &mut w.tribes {
            (t.chief, t.cohesion) = (None, 0.0);
        }
        for i in 0..2 {
            let id = w.tribes[i].id;
            [&a, &b][i].iter().for_each(|&m| w.sims[m as usize].tribe = id);
        }
        w.sim_mut(a[0]).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(a[0]).traits.set(Trait::Generosity, 0.0);
        for &x in &a[1..5] {
            w.sim_mut(x).patron = Some(a[0]);
        }
        bosses::enlist(&mut w, a[0], &a[1..5], 0.0);
        w.sim_mut(b[0]).store = 20.0;
        w.sim_mut(b[1]).mother = Some(b[0]);
        w.sim_mut(b[0]).children = vec![b[1]];
        w.sim_mut(b[1]).age = 8 * 12;
        (w, a, b)
    }

    fn party(w: &World) -> Party {
        let mut all = parties(w);
        assert_eq!(all.len(), 1);
        all.remove(0)
    }

    /// The child is taken, whatever it takes.
    fn taken(seed: u64) -> (World, Vec<SimId>, Vec<SimId>) {
        let (mut w, a, b) = world(seed);
        let grounds = vec![1];
        let p = party(&w);
        let mark = for_ransom(&mut w, &p, &grounds).expect("a mark");
        assert_eq!((mark.victim, mark.payer), (b[1], Some(b[0])));
        w.hostages.push(Hostage { victim: b[1], captor: a[0], payer: b[0], asked: 8.0, since: 0 });
        (w, a, b)
    }

    #[test]
    fn even_a_child_held_for_ransom_can_try_to_slip_away() {
        use crate::{god::Act::*, living::{act, offered, Deed::Escape}};
        let (mut w, _, b) = taken(1);
        act(&mut w, Live(Some(b[1]))).unwrap();
        assert_eq!(offered(&w, Escape), Some(CHILD_SLIPS_OUT));
        act(&mut w, Do(Escape)).unwrap();
        assert_eq!(w.stats.kidnap.fled, (!held(&w, b[1])) as u32);
        assert!(act(&mut w, Do(Escape)).is_err());
    }

    #[test]
    fn whoever_is_played_stays_out_of_kidnapping_parties() {
        let (mut w, a, _) = world(1);
        assert!(party(&w).men.contains(&a[1]));
        crate::living::act(&mut w, crate::god::Act::Live(Some(a[1]))).unwrap();
        assert!(parties(&w).iter().all(|p| !p.men.contains(&a[1])));
        crate::living::act(&mut w, crate::god::Act::Live(Some(a[0]))).unwrap();
        assert!(parties(&w).is_empty());
    }

    #[test]
    fn a_family_that_cares_pays_and_has_its_child_back() {
        let mut paid = 0;
        for seed in 0..40 {
            let (mut w, a, b) = taken(seed);
            assert!(held(&w, b[1]) && !held(&w, b[0]));
            w.sim_mut(b[0]).traits.set(Trait::ParentalInvestment, 100.0);
            let food = |w: &World| w.sims.iter().map(|s| s.store + s.grain - s.starvation).sum::<f32>();
            let had = food(&w);
            while let Some(h) = w.hostages.pop() {
                if let Some(h) = hold(&mut w, h) {
                    w.hostages.push(h);
                }
                w.month += 1;
            }
            assert!((food(&w) - had).abs() < 1e-3, "a ransom changes hands, and is not lost");
            if w.stats.kidnap.ransomed == 1 {
                paid += 1;
                assert!(w.stats.kidnap.ransom > 4.0 && w.sim(b[0]).store < 16.0 && w.sim(a[0]).store + w.sim(a[0]).grain > 0.0);
            }
            assert!(w.sim(b[1]).alive && w.sim(b[1]).bond.is_none(), "children are neither killed nor sold");
        }
        assert!(paid > 25, "{paid}");
    }

    #[test]
    fn nobody_waits_for_a_ransom_for_ever() {
        for seed in 0..30 {
            let (mut w, _, b) = taken(seed);
            w.sim_mut(b[0]).store = 0.0;
            let mut months = 0;
            while let Some(h) = w.hostages.pop() {
                if let Some(h) = hold(&mut w, h) {
                    w.hostages.push(h);
                }
                w.month += 1;
                months += 1;
            }
            let t = &w.stats.kidnap;
            assert!(months <= PATIENCE + 1 && t.let_go + t.fled + t.rescued + t.killed == 1, "{t:?}");
        }
    }

    #[test]
    fn people_are_sold_away_from_their_own_and_only_when_grown() {
        let mut sold = 0;
        for seed in 0..80 {
            let (mut w, a, b) = world(seed);
            w.sim_mut(b[0]).store = 0.0;
            // Someone rich in the gang's own tribe, where custom has nothing against it.
            w.sim_mut(a[9]).store = 40.0;
            for t in &mut w.tribes {
                t.customs[culture::HARSHNESS] = 0.8;
                t.customs[culture::HEREDITARY] = 0.8;
                t.customs[culture::HIERARCHY] = 0.8;
            }
            w.sim_mut(b[0]).age = ages::ADULT + 100;
            assert!(buyer(&w, b[2], 1, a[0]).is_some_and(|x| x == (0, a[9])));
            assert!(buyer(&w, a[7], 0, a[0]).is_none(), "nobody among their own people buys them");
            let p = party(&w);
            carry_off(&mut w, &p);
            for &x in &b {
                if let Some(bond) = w.sim(x).bond {
                    sold += 1;
                    assert!(bond.holder == a[9] && w.tribes[0].members.contains(&x) && w.sim(x).is_adult());
                    assert!(w.sim(a[9]).store < 40.0 && w.stats.kidnap.snatched == 1);
                }
            }
            assert!(w.sim(b[1]).bond.is_none(), "not a child");
        }
        assert!(sold > 30, "{sold}");
    }

    #[test]
    fn a_strong_family_fights_for_its_own() {
        let mut free = 0;
        for seed in 0..60 {
            let (mut w, a, b) = taken(seed);
            // The gang has shrunk to one, and the family has everyone behind it.
            for &x in &a[2..5] {
                w.sim_mut(x).sits_out = true;
            }
            w.sim_mut(b[0]).traits.set(Trait::Ambition, 100.0);
            w.sim_mut(b[0]).traits.set(Trait::ParentalInvestment, 100.0);
            for &x in &b[2..] {
                w.sim_mut(x).patron = Some(b[0]);
            }
            let (h, p) = (w.hostages[0], party_of(&w, a[0]).unwrap());
            let over = (0..30).any(|_| rescue(&mut w, &h, 1, &p));
            assert!(over);
            free += w.stats.kidnap.rescued;
        }
        assert!(free > 40, "{free}");
    }

    #[test]
    fn small_bandit_gang_snatches_to_sell_to_slaver_ring_under_unfree() {
        let mut snatched = 0;
        for seed in 0..60 {
            let (mut w, a, b) = world(seed);
            // Replace gang with a 2-fighter bandit band (leader + 1 man).
            w.crews.clear();
            for &id in &a {
                w.sim_mut(id).crew = None;
            }
            w.tribes[0].outcast = Some(crate::outcasts::Outcast { from: w.tribes[1].id, judge: None });
            w.tribes[0].hideout = Some(crate::bandits::Hideout { cell: 0, ..Default::default() });
            for &id in &a[2..] {
                w.sim_mut(id).sits_out = true;
            }
            w.sim_mut(b[0]).store = 0.0;
            w.sim_mut(b[2]).age = ages::ADULT + 100;
            w.sim_mut(b[2]).store = 0.0;
            w.sim_mut(b[3]).store = 40.0;
            for t in &mut w.tribes {
                t.cohesion = 0.0;
                for c in [culture::HARSHNESS, culture::HEREDITARY, culture::HIERARCHY, culture::FEROCITY] {
                    t.customs[c] = 0.8;
                }
            }
            // Off: excluded by parties().
            w.cfg.unfree = false;
            assert!(parties(&w).is_empty());
            // On: admitted and sells straight to a third-tribe proto-slaving ring, never taking ransom hostages.
            w.cfg.unfree = true;
            w.activate(1);
            crate::guilds::form_ring(&mut w, b[3], &b[4..5], slavers::Anchor::Tavern);
            w.activate(1);
            let mut ring_tribe = w.tribes[1].clone();
            ring_tribe.id = 99;
            let ring_members = vec![b[3], b[4]];
            w.tribes[1].members.retain(|id| !ring_members.contains(id));
            ring_tribe.members = ring_members.clone();
            ring_tribe.chief = None;
            for &id in &ring_members {
                w.sim_mut(id).tribe = 99;
            }
            w.guilds[0].tribe = 99;
            w.tribes.push(ring_tribe);
            let p_all = parties(&w);
            assert_eq!(p_all.len(), 1);
            assert_eq!(p_all[0].men.len(), 1);
            let p = p_all.into_iter().next().unwrap();
            assert_eq!(buyer(&w, b[2], 1, a[0]), Some((2, b[3])));
            assert!(whom(&w, b[3]).contains("who ran a slaving ring"));
            carry_off(&mut w, &p);
            assert!(w.hostages.is_empty(), "small bands never hold ransom hostages");
            if w.stats.kidnap.snatched == 1 {
                snatched += 1;
                assert!(b.iter().any(|&x| w.sim(x).bond.map(|bd| bd.holder) == Some(b[3])));
                assert!(w.sim(b[1]).bond.is_none(), "not a child");
                assert!(w.chronicle.iter().any(|e| e.text.contains("who ran a slaving ring")));
            }
        }
        assert!(snatched > 15, "{snatched}");
    }

    #[test]
    fn tavern_ring_buyer_respects_age_and_slaving_custom() {
        let (mut w, a, b) = world(1);
        w.cfg.unfree = true;
        w.tribes[0].outcast = Some(crate::outcasts::Outcast { from: w.tribes[1].id, judge: None });
        w.sim_mut(b[2]).age = ages::ADULT + 10; // Adult, but under vice::OF_AGE.
        w.sim_mut(b[3]).store = 40.0;
        let mut ring_tribe = w.tribes[1].clone();
        ring_tribe.id = 99;
        let ring_members = vec![b[3], b[4]];
        w.tribes[1].members.retain(|id| !ring_members.contains(id));
        ring_tribe.members = ring_members.clone();
        ring_tribe.chief = None;
        for &id in &ring_members {
            w.sim_mut(id).tribe = 99;
        }
        w.tribes.push(ring_tribe);
        w.houses.push(vice::House { trade: vice::Trade::Tavern, keeper: b[3], tribe: 99, cell: 1, opened: 0, closed: None, takings: 0.0, last: 0 });
        for c in [culture::HARSHNESS, culture::HEREDITARY, culture::HIERARCHY, culture::FEROCITY] {
            w.tribes[2].customs[c] = 0.8;
        }
        // Underage adult cannot go to the tavern at all.
        assert_eq!(buyer(&w, b[2], 1, a[0]), Some((2, b[3])));
        // Low slaving custom bars the tavern ring too.
        w.sim_mut(b[2]).age = ages::ADULT + 100;
        w.tribes[2].customs[culture::HARSHNESS] = 0.1;
        w.tribes[2].customs[culture::HEREDITARY] = 0.1;
        assert_eq!(buyer(&w, b[2], 1, a[0]), None);
    }
}
