//! Bandits: outcasts, and people with nothing to lose, who live off the roads.
//!
//! A band of outcasts near a busy road finds a spot between other people's
//! lands and stays there. Whoever comes by with a load worth having is asked
//! for a share of it, or set upon. The landless poor, farmers whose harvest
//! failed and thieves nobody protects join them. It takes farms and full
//! granaries to have such roads, and such people: foragers have few of either.
//!
//! A chief whose people are robbed sends fighters to clear the road, or pays
//! for safe passage. A boss nearby may shelter a band for a share of what it
//! takes, or fight its leader for the road. A band that does well enough stops
//! being one: it settles, or takes over a village too weak to keep it out.

use crate::banking::{self, Holder};
use crate::camp::{self, NO_CAMP};
use crate::combat;
use crate::crews;
use crate::crackdown;
use crate::crime;
use crate::culture;
use crate::farm;
use crate::genes::Trait;
use crate::granary;
use crate::guards;
use crate::guilds;
use crate::herds;
use crate::intertribal;
use crate::land::{NO_OWNER, TRACK, Terrain};
use crate::marriage;
use crate::money;
use crate::outcasts;
use crate::politics;
use crate::sim::{DeathCause, SimId, ages};
use crate::specialists;
use crate::tech::Artifact;
use crate::trade;
use crate::ventures;
use crate::tribute;
use crate::violence::{self, Cause};
use crate::warbands;
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;

/// How an ambush is told of, and known for one.
pub(crate) const AMBUSH: &str = "in an ambush on the road";
/// Steps around their hideout that bandits live off, and how near a path has to
/// come for them to see who is on it.
pub const RANGE: usize = 1;
const WATCHES: usize = 1;
/// Wear that makes a road busy enough to live off, steps from it a hideout can
/// be, and how many cleared plots there must be within a few steps.
const BUSY: f32 = 0.25;
const ROADSIDE: usize = 2;
const PICKINGS: u32 = 8;
const PICKINGS_REACH: usize = 3;
/// Steps between two hideouts at least.
const APART: usize = 4;
/// Steps outcasts and the desperate go to a hideout.
const NEAR: usize = 3;
/// Monthly chance that a band of outcasts near a busy road turns to robbery, and
/// that a camp with enough desperate people in it sends some onto the road.
const TURN: f64 = 0.15;
const GATHER: f32 = 0.06;
const FEWEST: usize = 3;
const MOST_TOGETHER: usize = 5;
/// Monthly chance that someone with every reason to joins a band nearby, how
/// many households do at most, and how many adults a band has room for.
const JOIN: f32 = 0.05;
const JOINERS: usize = 2;
const ROOM: usize = 18;
/// Adults a tribe keeps at least.
const LEFT_BEHIND: usize = 10;
/// Food debt from which people think of leaving their fields, and those without any.
const RUINED: f32 = 0.6;
const POOR: f32 = 0.25;
/// Share of a tribe's adults who work fields, from which having none is a hardship.
const FARMING: f32 = 0.3;
/// Months without a victim after which a band gives the road up, and for which
/// one that was driven off lies low.
const IDLE: u32 = 18;
const LIES_LOW: u32 = 24;

/// Chance that a band sees a load worth taking come by, and what is left of it
/// for travellers between overlord and tributary.
const LOOKOUT: f64 = 0.45;
const RESPECT: f64 = 0.7;
/// Food in a load below which it isn't worth the trouble.
const WORTH: f32 = 1.0;
/// How much sooner they hear of a load of coin, and how much coin that takes.
const CHEST: f64 = 0.8;
const RICH_CHEST: f32 = 6.0;
/// Odds below which bandits let travellers be, and from which they ask before they strike.
const NERVE: f32 = 0.9;
const OVERAWE: f32 = 1.2;
/// Least share of a load they ask, and how much more the greediest do.
const TOLL: f32 = 0.2;
const GREEDY: f32 = 0.1;
/// How much harder they fight out of hiding: it makes up for the advantage of defenders.
const SURPRISE: f32 = 1.3;
/// Share of a beaten party's load they get, and the most each carries off.
const LOOT: f32 = 0.9;
const CARRY: f32 = 3.0;
/// How much fear an ambush spreads where it was and next to it, and a toll.
const AMBUSH_RISK: f32 = 0.4;
const NEARBY_RISK: f32 = 0.12;
const TOLL_RISK: f32 = 0.08;
/// How a robbed tribe and its people take it.
const SOURED: f32 = 0.15;
const TOLL_SOURED: f32 = 0.03;
const ROBBED: f32 = 0.4;
/// How much better a hideout in the hills or the woods is.
const COVER: f32 = 0.4;
/// And how much better one by a bridge, where everyone has to pass.
const BRIDGEHEAD: f32 = 0.4;
/// A toll, and a haul, worth telling of.
const NOTABLE: f32 = 4.0;
/// Months for which ambushes are remembered.
const REMEMBERED: u32 = 12;

/// Steps from its camps to which a tribe goes after bandits.
const HUNT: usize = 5;
/// Monthly chance that a chief does something about each time their people were
/// robbed this past year, up to a point, and about bandits who only live close by.
const RESPOND: f32 = 0.12;
const MOST_WRONGS: f32 = 4.0;
const NEIGHBOURLY: f32 = 0.02;
/// What is left of that where the bandits are under a boss of the tribe.
const SHIELDED: f32 = 0.2;
/// Odds from which a chief sends people, and most who go besides fighters.
const SURE: f32 = 1.2;
const POSSE: usize = 8;
/// What safe passage costs, by the number of bandits, and how long it lasts.
const PASSAGE: f32 = 1.5;
const PASSAGE_EACH: f32 = 0.2;
const SAFE_MONTHS: u32 = 24;
/// What a merchant house pays of that for its own people, and how many times the
/// price it must have.
const HOUSE_RATE: f32 = 0.4;
const HOUSE_KEEPS: f32 = 2.5;
/// How much of it a chief has to have for it to be no trouble.
const EASILY: f32 = 4.0;
/// Fear left on the road once it is cleared.
const CLEARED_RISK: f32 = 0.2;

/// Monthly chance that a greedy boss nearby offers shelter, and that an
/// ambitious one fights for the road; and the boss's share.
const SHELTER: f32 = 0.35;
const TURF: f32 = 0.03;
const CUT: f32 = 0.2;
const KILLED: f64 = 0.4;

/// Food taken in all, and adults, with which a band can think of something better.
const PROSPEROUS: f32 = 15.0;
const STRONG: usize = 10;
/// Monthly chance that it does, and how much weaker than itself a village must be.
const AMBITIOUS: f64 = 0.1;
const EASY_PREY: f32 = 0.95;

/// Where a band of outcasts that lives off the roads hides, and how it does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hideout {
    pub cell: usize,
    /// The gang whose boss shelters it (an index into `World::crews`).
    pub shelter_boss: Option<u32>,
    /// Tribes that paid for safe passage, and until when.
    pub safe_tribes: Vec<(u32, u32)>,
    /// The same for merchant houses, by their place in `World::guilds`.
    pub safe_houses: Vec<(u32, u32)>,
    /// Food taken in all, on the road and for safe passage.
    pub takings: f32,
    pub ambushes: u32,
    pub tolls: u32,
    /// When they last stopped anyone, or when they came here.
    pub last_ambush: u32,
}

/// Travellers were stopped on the road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AmbushEvent {
    pub month: u32,
    pub cell: usize,
    /// The band and the tribe that sent the load, by id.
    pub band: u32,
    pub victim: u32,
    /// Whether they paid to pass, or else fought; and whether the bandits won.
    pub toll: bool,
    pub won: bool,
    pub food: f32,
    pub deaths: u32,
}

/// What came of banditry, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub bands_formed: u32,
    /// The most bands there have been at once, and person-months of adults in them.
    pub bands_peak: u32,
    pub bandit_months: u32,
    /// Adults who joined for want of land, after a failed harvest, and thieves
    /// who had no boss.
    pub recruits_landless: u32,
    pub recruits_failed_harvest: u32,
    pub recruits_thieves: u32,
    /// Travellers who paid to pass, and what; those set upon, and of those, robbed.
    pub tolls_paid: u32,
    pub toll_food: f32,
    pub ambushes: u32,
    pub ambushes_won: u32,
    pub loot_food: f32,
    pub loot_goods: u32,
    pub ambush_deaths: u32,
    /// Hideouts cleared, and attempts that failed; and safe passage bought.
    pub cleared: u32,
    pub clear_failed: u32,
    pub safe_conducts: u32,
    pub safe_conduct_food: f32,
    /// Bands taken under a boss's wing, and fights with a boss over the road.
    pub boss_shelters: u32,
    pub boss_fights: u32,
    pub boss_cut: f32,
    /// Bands that became a people on open land, and those that took over a tribe.
    pub settled: u32,
    pub takeovers: u32,
}

/// Why someone takes to the road.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    Landless,
    FailedHarvest,
    Thief,
}

pub fn on(world: &World) -> bool {
    world.cfg.bandits && world.cfg.outcasts && trade::on(world)
}

/// Forget what happened long ago.
pub(crate) fn forget(world: &mut World) {
    let month = world.month;
    world.recent_ambushes.retain(|e| month < e.month + REMEMBERED);
}

// ---- What the rest of the world asks ----

/// Whether a band of outcasts would rather have land than go on as it is.
pub(crate) fn would_settle(world: &World, t: usize) -> bool {
    world.tribes[t].hideout.is_none() || prosperous(world, t)
}

/// Whether a band does well enough not to beg anyone for a home.
pub(crate) fn thriving(world: &World, t: usize) -> bool {
    world.tribes[t].hideout.as_ref().is_some_and(|h| h.takings > 0.0 && world.month < h.last_ambush + REMEMBERED)
}

/// Whether the watch of tribe `owner` looks the other way, for the sake of its boss.
pub(crate) fn shielded(world: &World, t: usize, owner: u32) -> bool {
    world.tribes[t].hideout.is_some() && shelter_tribe(world, t) == Some(owner)
}

/// Two bands are one now: `b` has whatever `a` had, and camps at its hideout.
pub(crate) fn merged(world: &mut World, a: usize, b: usize) {
    let Some(theirs) = world.tribes[a].hideout.take() else { return };
    match &mut world.tribes[b].hideout {
        Some(h) => {
            h.takings += theirs.takings;
            h.ambushes += theirs.ambushes;
            h.tolls += theirs.tolls;
            h.last_ambush = h.last_ambush.max(theirs.last_ambush);
            h.safe_tribes.extend(theirs.safe_tribes);
            h.safe_houses.extend(theirs.safe_houses);
            h.shelter_boss = theirs.shelter_boss.or(h.shelter_boss);
        }
        none => {
            let lair = theirs.cell;
            *none = Some(theirs);
            go_to(world, b, lair);
        }
    }
}

// ---- The band ----

/// Bandits who can fight.
fn fit(world: &World, t: usize) -> Vec<SimId> {
    outcasts::grown(world, t).into_iter().filter(|&id| able(world, id)).collect()
}

fn able(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.alive && s.is_adult() && specialists::goes_to_war(s) && !s.is_bound(world.month)
}

fn power(world: &World, side: &[SimId]) -> f32 {
    side.iter().map(|&id| world.sim(id).combat_power(world) * warbands::formation_bonus(world, id, side)).sum()
}

fn prosperous(world: &World, t: usize) -> bool {
    world.tribes[t].hideout.as_ref().is_some_and(|h| h.takings >= PROSPEROUS) && fit(world, t).len() >= STRONG
}

/// The tribe of the boss who shelters a band.
fn shelter_tribe(world: &World, t: usize) -> Option<u32> {
    let c = world.tribes[t].hideout.as_ref()?.shelter_boss? as usize;
    let crew = &world.crews[c];
    (crew.run && crew.ended.is_none() && world.sim(crew.leader).alive).then(|| world.sim(crew.leader).tribe)
}

/// Food goes round: they eat, a boss has a share, and the leader keeps the rest.
fn share_out(world: &mut World, t: usize, food: f32) {
    let month = world.month;
    let mut left = food;
    // A boss who is gone gets nothing.
    let sheltered = shelter_tribe(world, t).is_some();
    if let Some(h) = &mut world.tribes[t].hideout {
        h.takings += food;
        if let Some(c) = h.shelter_boss.filter(|_| sheltered).map(|c| c as usize) {
            let cut = CUT * food;
            left -= cut;
            world.stats.bandits.boss_cut += cut;
            world.crews[c].dues += cut;
            let keeper = trade::keeper(world, world.crews[c].leader);
            world.sim_mut(keeper).store += cut;
        }
    }
    for id in world.tribe_population(&world.tribes[t]).map(|s| s.id).collect::<Vec<_>>() {
        left = crime::eat_one(world, id, left);
    }
    if let Some(head) = outcasts::head(world, t).or_else(|| world.tribes[t].members.iter().copied().find(|&m| world.sim(m).alive)) {
        crate::household::put(world, head, left);
    }
    world.tribes[t].fed_until = month + REMEMBERED;
}

/// Coin taken goes to whoever leads the band, or their heir, but for the boss's share.
fn share_coin(world: &mut World, t: usize, leader: SimId, coin: f32, share: f32) {
    if coin <= 0.0 {
        return;
    }
    let sheltered = shelter_tribe(world, t).is_some();
    let mut left = coin;
    if let Some(h) = &mut world.tribes[t].hideout {
        h.takings += coin;
        if let Some(c) = h.shelter_boss.filter(|_| sheltered).map(|c| c as usize) {
            left -= CUT * coin;
            let boss = world.crews[c].leader;
            world.crews[c].dues += CUT * coin;
            crate::banking::road_paid(world, boss, CUT * share);
            world.sim_mut(boss).coin += CUT * coin;
        }
    }
    let head = outcasts::head(world, t).or_else(|| world.tribes[t].members.iter().copied().find(|&m| world.sim(m).alive)).unwrap_or(leader);
    let remainder = if left < coin { (1.0 - CUT) * share / (1.0 - CUT * share) } else { share };
    crate::banking::road_paid(world, head, remainder);
    crate::banking::road_robbed(world, share, false);
    world.sim_mut(head).coin += left;
    world.stats.guilds.coin_looted += coin;
}

/// A band gets something travellers were carrying: whoever has none, and has a
/// use for it, first.
pub(crate) fn take_goods(world: &mut World, band: u32, artifact: Artifact) {
    let Some(t) = world.tribe_index(band) else { return };
    let who = fit(world, t);
    let k = artifact as usize;
    let Some(id) = who.iter().copied().find(|&id| crate::tech::lacks(world, &world.sim(id).goods, artifact)).or(who.first().copied()) else { return };
    let g = &mut world.sim_mut(id).goods[k];
    *g = g.saturating_add(1);
    world.stats.bandits.loot_goods += 1;
}

// ---- On the road ----

/// What travellers have with them: food, goods worth so much, and coin. Those
/// who travel for a merchant house go by the safe passage it has paid for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Load {
    pub(crate) food: f32,
    pub(crate) goods: f32,
    pub(crate) coin: f32,
    pub(crate) house: Option<u32>,
    /// True when `goods` represents weightless fine luxuries (exempt from bulky ship hold caps).
    pub(crate) fine: bool,
}

/// What bandits left of a load.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Met {
    pub(crate) kept: f32,
    pub(crate) looted: f32,
    pub(crate) robbed_by: Option<u32>,
    pub(crate) coin_kept: f32,
}

impl Met {
    const NOBODY: Met = Met { kept: 1.0, looted: 0.0, robbed_by: None, coin_kept: 1.0 };
}

/// Travellers go along `path` with what they carry. Bandits
/// with a hideout by the way ask them for a toll, or attack them, unless they are
/// too strong or under someone's protection. Word of a chest of coin gets
/// around. What they take of the food and the coin is theirs at once.
pub(crate) fn waylay(world: &mut World, path: &[usize], (sender, receiver): (u32, u32), party: &[SimId], carried: Load) -> Met {
    let mut met = Met::NOBODY;
    if !on(world) || party.is_empty() || path.len() < 2 {
        return met;
    }
    // Every band they come by, in order.
    let mut bands: Vec<(usize, usize)> = (0..world.tribes.len())
        .filter_map(|t| {
            let lair = world.tribes[t].hideout.as_ref()?.cell;
            path.iter().position(|&c| camp::distance(world, c, lair) <= WATCHES).map(|at| (at, t))
        })
        .collect();
    bands.sort_unstable();
    let eased = if trade::bound_by_tribute(world, sender, receiver) { RESPECT } else { 1.0 };
    for (at, t) in bands {
        let Some(h) = &world.tribes[t].hideout else { continue };
        let safe = h.safe_tribes.iter().any(|&(id, until)| id == sender && world.month < until);
        let safe = safe || carried.house.is_some_and(|g| h.safe_houses.iter().any(|&(id, until)| id == g && world.month < until));
        let (load, coin) = (carried.food * met.kept, carried.coin * met.coin_kept);
        let kind = money::cart(world);
        let tempting = 1.0 + CHEST * (coin / RICH_CHEST).min(1.0) as f64;
        if safe || shelter_tribe(world, t) == Some(sender) || load + carried.goods + coin + kind < WORTH || !world.trade_rng.gen_bool(LOOKOUT * eased * tempting) {
            continue;
        }
        let travellers: Vec<SimId> = party.iter().copied().filter(|&id| world.sim(id).alive).collect();
        let band = fit(world, t);
        let odds = power(world, &band) / power(world, &travellers).max(1.0);
        let Some(leader) = outcasts::head(world, t).filter(|_| odds >= NERVE) else { continue };
        if odds >= OVERAWE && (load > 0.0 || coin > 0.0 || kind > 0.0) && gives_in(world, &travellers, odds) {
            let greed = 1.0 - world.sim(leader).t(Trait::Generosity) / 100.0;
            let share = TOLL + GREEDY * greed;
            toll(world, t, path[at], sender, leader, (load * share, coin * share), share);
            money::lift(world, share, leader, false);
            met.looted += load * share;
            met.kept *= 1.0 - share;
            met.coin_kept *= 1.0 - share;
            continue;
        }
        if let Some(taken) = ambush(world, t, path[at], sender, leader, (&band, &travellers), (load, coin)) {
            met.looted += taken;
            let head = outcasts::head(world, t).or_else(|| world.tribes[t].members.iter().copied().find(|&m| world.sim(m).alive)).unwrap_or(leader);
            money::lift(world, LOOT, head, false);
            // Robbed of it all but what they couldn't carry.
            met.kept *= if load > 0.0 { 1.0 - taken / load } else { 1.0 - LOOT };
            // Coin weighs nothing.
            met.coin_kept *= 1.0 - LOOT;
            met.robbed_by = Some(world.tribes[t].id);
        }
        break;
    }
    met
}

/// Whether travellers pay rather than fight, the readier the worse their chances
/// and the less proud the first of them.
fn gives_in(world: &mut World, party: &[SimId], odds: f32) -> bool {
    let Some(&first) = party.first() else { return false };
    let afraid = 0.3 + 0.35 * (odds - 1.0);
    let pride = 1.2 - 0.5 * world.sim(first).t(Trait::Ambition) / 100.0;
    world.trade_rng.gen_bool((afraid * pride).clamp(0.05, 0.95) as f64)
}

fn toll(world: &mut World, t: usize, cell: usize, sender: u32, leader: SimId, (food, coin): (f32, f32), share: f32) {
    let (band, month) = (world.tribes[t].id, world.month);
    let first = world.tribes[t].hideout.as_ref().is_some_and(|h| h.tolls == 0);
    if let Some(h) = &mut world.tribes[t].hideout {
        (h.tolls, h.last_ambush) = (h.tolls + 1, month);
    }
    share_out(world, t, food);
    share_coin(world, t, leader, coin, share);
    world.stats.bandits.tolls_paid += 1;
    world.stats.bandits.toll_food += food;
    world.land.alarm(cell, TOLL_RISK);
    world.shift_relation(band, sender, -TOLL_SOURED);
    world.recent_ambushes.push(AmbushEvent { month, cell, band, victim: sender, toll: true, won: true, food, deaths: 0 });
    if food + coin >= NOTABLE {
        let what = if coin > food { format!("coins worth {coin:.0}") } else { format!("{food:.0}") };
        let text = format!("Bandits under {} made travellers of the {} pay {what} months of food to pass", person(leader), people(sender));
        world.chronicle(ChronicleKind::Blood, 1, sender, text);
    } else if first {
        let text = format!("Bandits under {} began to ask travellers for a toll", person(leader));
        world.chronicle(ChronicleKind::Blood, 1, sender, text);
    }
}

/// Bandits fall on travellers with some food and coin. Returns the food they got
/// away with, if they won.
fn ambush(world: &mut World, t: usize, cell: usize, sender: u32, leader: SimId, (band, party): (&[SimId], &[SimId]), (load, coin): (f32, f32)) -> Option<f32> {
    let (id, month) = (world.tribes[t].id, world.month);
    let fierce = world.tribes[t].customs[culture::FEROCITY];
    let wary = world.tribe_index(sender).map_or(0.5, |s| world.tribes[s].customs[culture::FEROCITY]);
    let mark = world.chronicle.len();
    // They choose the ground, so it is no help to those they fall on.
    let won = intertribal::battle(world, band, party, (fierce, wary), (SURPRISE, 1.0), (0.0, 1.0, Some(cell)), (AMBUSH, None));
    let fallen: Vec<SimId> = party.iter().copied().filter(|&p| !world.sim(p).alive).collect();
    let lost = band.iter().filter(|&&b| !world.sim(b).alive).count();
    // Everyone knows whose doing it was.
    for &p in &fallen {
        world.sim_mut(leader).kills += 1;
        violence::mourn(world, p, leader, DeathCause::Raid);
    }
    let deaths = (fallen.len() + lost) as u32;
    let living = band.len() - lost;
    let food = if won { (LOOT * load).min(CARRY * living as f32) } else { 0.0 };
    if let Some(h) = &mut world.tribes[t].hideout {
        (h.ambushes, h.last_ambush) = (h.ambushes + 1, month);
    }
    let coin = if won { LOOT * coin } else { 0.0 };
    if won {
        share_out(world, t, food);
        share_coin(world, t, leader, coin, LOOT);
        for &p in party {
            violence::resent(world, p, leader, ROBBED, Cause::Robbed);
        }
        for &b in band {
            let s = world.sim_mut(b);
            s.thefts = s.thefts.saturating_add(1);
        }
    }
    let tally = &mut world.stats.bandits;
    tally.ambushes += 1;
    tally.ambushes_won += won as u32;
    tally.loot_food += food;
    tally.ambush_deaths += deaths;
    world.land.alarm(cell, AMBUSH_RISK);
    for n in world.land.neighbours(cell).into_iter().filter(|&n| world.land.is_passable(n)).collect::<Vec<_>>() {
        world.land.alarm(n, NEARBY_RISK);
    }
    world.shift_relation(id, sender, -SOURED);
    world.recent_ambushes.push(AmbushEvent { month, cell, band: id, victim: sender, toll: false, won, food, deaths });
    let bandits = format!("Bandits under {}", person(leader));
    let text = if !won {
        format!("{bandits} set upon travellers of the {}, who fought them off", people(sender))
    } else if coin >= 1.0 {
        format!("{bandits} robbed travellers of the {} of coins worth {coin:.0} months of food", people(sender))
    } else if food >= 1.5 {
        format!("{bandits} robbed travellers of the {} of {food:.0} months of food", people(sender))
    } else {
        format!("{bandits} robbed travellers of the {}", people(sender))
    };
    world.chronicle_battle(mark, ChronicleKind::Blood, if deaths > 1 { 2 } else { 1 }, sender, text, None);
    won.then_some(food)
}

// ---- A month of the bands ----

/// A camp of a tribe with land: its place in `World::tribes`, where, and who is there.
type Camp = (usize, usize, Vec<SimId>);

/// A month of taking to the road, and of what others do about it. All tribes are
/// in their places; some may be left without anyone.
pub fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let busy = world.land.road.iter().any(|&r| r >= BUSY);
    if !busy && world.tribes.iter().all(|t| t.hideout.is_none()) {
        return;
    }
    let camps: Vec<Camp> = camp::all_camps(world).into_iter().filter(|&(t, cell, _)| cell != NO_CAMP && world.tribes[t].outcast.is_none()).collect();
    upkeep(world, &camps);
    turn(world, &camps);
    gather(world, &camps);
    recruit(world, &camps);
    boss_responses(world);
    chief_responses(world);
    prosper(world);
    let bands: Vec<usize> = hideouts(world);
    let adults: usize = bands.iter().map(|&t| outcasts::grown(world, t).len()).sum();
    let tally = &mut world.stats.bandits;
    tally.bands_peak = tally.bands_peak.max(bands.len() as u32);
    tally.bandit_months += adults as u32;
}

/// The bands with a hideout and people in it.
fn hideouts(world: &World) -> Vec<usize> {
    (0..world.tribes.len()).filter(|&t| world.tribes[t].hideout.is_some() && !world.tribes[t].members.is_empty()).collect()
}

/// How good a parcel is to lie in wait on, if it is at all: near a busy road
/// between farms, on ground that nobody quite controls and nobody lives on.
fn hiding(world: &World, camps: &[Camp], cell: usize) -> Option<f32> {
    let land = &world.land;
    if land.is_sea(cell) {
        return None;
    }
    let within = |reach: usize| (0..land.len()).filter(move |&c| camp::distance(world, c, cell) <= reach);
    if camps.iter().any(|c| c.1 == cell) || !within(ROADSIDE).any(|c| land.road[c] >= BUSY) {
        return None;
    }
    let plots: u32 = within(PICKINGS_REACH).map(|c| land.plots[c]).sum();
    if plots < PICKINGS {
        return None;
    }
    let mut owners: Vec<u32> = land.neighbours(cell).into_iter().filter(|&n| land.is_passable(n)).chain([cell]).map(|c| land.owner[c]).collect();
    owners.sort_unstable();
    owners.dedup();
    if owners.len() < 2 && land.owner[cell] != NO_OWNER {
        return None;
    }
    if hideouts(world).into_iter().any(|t| world.tribes[t].hideout.as_ref().is_some_and(|h| camp::distance(world, h.cell, cell) < APART)) {
        return None;
    }
    // Traffic draws them; good ground is looked after, and they'd be seen.
    let traffic: f32 = within(WATCHES).map(|c| land.road[c].min(1.0)).sum();
    let open = if land.owner[cell] == NO_OWNER { 0.3 } else { 0.0 };
    // Woods and broken ground hide them.
    let cover = if matches!(land.terrain[cell], Terrain::Hills | Terrain::Forest) { COVER } else { 0.0 };
    let bridge = if within(1).any(|c| land.bridge_edge[c] != 0) { BRIDGEHEAD } else { 0.0 };
    Some(traffic + open + cover + bridge + 0.5 * (1.0 - land.fertility[cell]) - land.watch[cell])
}

/// The best hideout within some steps of a parcel.
fn find_hideout(world: &World, camps: &[Camp], near: usize, reach: usize) -> Option<usize> {
    let spots = (0..world.land.len()).filter(|&c| camp::distance(world, c, near) <= reach);
    let good = spots.filter_map(|c| hiding(world, camps, c).map(|x| (c, x)));
    good.max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).map(|x| x.0)
}

/// Band `t` lives off the road from here on.
fn hide(world: &mut World, t: usize, cell: usize) {
    let new = Hideout { cell, last_ambush: world.month, ..Hideout::default() };
    // A boss whose reach the new spot is within goes on sheltering them.
    let boss = world.tribes[t].hideout.as_ref().and_then(|h| h.shelter_boss).filter(|&c| {
        let camp = world.sim(world.crews[c as usize].leader).camp;
        camp != NO_CAMP && camp::distance(world, camp, cell) <= crews::PROWL_REACH
    });
    match &mut world.tribes[t].hideout {
        Some(h) => (h.cell, h.shelter_boss) = (cell, boss),
        none => {
            *none = Some(new);
            world.stats.bandits.bands_formed += 1;
        }
    }
    go_to(world, t, cell);
}

fn go_to(world: &mut World, t: usize, cell: usize) {
    let members = world.tribes[t].members.clone();
    granary::follow(world, t, &members, cell);
    for id in members {
        world.sim_mut(id).camp = cell;
    }
    world.tribes[t].cells = vec![cell];
}

/// Safe passage runs out, bosses fall, and a band whose road is no longer
/// worth it, or whose hideout was found, goes elsewhere.
fn upkeep(world: &mut World, camps: &[Camp]) {
    let month = world.month;
    for t in hideouts(world) {
        // Children alone rob nobody.
        if outcasts::grown(world, t).is_empty() {
            world.tribes[t].hideout = None;
            continue;
        }
        let sheltered = shelter_tribe(world, t).is_some();
        let Some(h) = &mut world.tribes[t].hideout else { continue };
        h.safe_tribes.retain(|s| month < s.1);
        h.safe_houses.retain(|s| month < s.1);
        if !sheltered {
            h.shelter_boss = None;
        }
        let (cell, idle) = (h.cell, month >= h.last_ambush + IDLE);
        let quiet = !(0..world.land.len()).any(|c| camp::distance(world, c, cell) <= ROADSIDE && world.land.road[c] >= TRACK);
        if !idle && !quiet && camps.iter().all(|c| c.1 != cell) {
            continue;
        }
        // Its own hideout doesn't crowd out the next.
        let mut old = world.tribes[t].hideout.take();
        let spot = find_hideout(world, camps, cell, NEAR + 1).filter(|&c| c != cell);
        if let Some((spot, h)) = spot.zip(old.as_mut()) {
            h.last_ambush = month;
            world.tribes[t].hideout = old;
            hide(world, t, spot);
        }
        // Without one they are outcasts like any others.
    }
}

/// Outcasts near a busy road take to robbing travellers.
fn turn(world: &mut World, camps: &[Camp]) {
    for t in 0..world.tribes.len() {
        let tribe = &world.tribes[t];
        if tribe.outcast.is_none() || tribe.hideout.is_some() || world.month < tribe.lying_low || fit(world, t).len() < 2 {
            continue;
        }
        let Some(at) = outcasts::camp_of(world, t) else { continue };
        if !world.trade_rng.gen_bool(TURN) {
            continue;
        }
        if let Some(spot) = find_hideout(world, camps, at, NEAR) {
            hide(world, t, spot);
            told_of(world, t, "Outcasts");
        }
    }
}

fn told_of(world: &mut World, t: usize, who: &str) {
    let Some(leader) = outcasts::head(world, t) else { return };
    let from = world.tribes[t].outcast.map_or(world.tribes[t].id, |o| o.from);
    let text = format!("{who} under {} took to robbing travellers on the road", person(leader));
    world.chronicle(ChronicleKind::Blood, 1, from, text);
}

/// Whether someone has little to lose by leaving tribe `t`, and how little.
fn desperate(world: &World, t: usize, farms: bool, id: SimId) -> Option<(Why, f32)> {
    let s = world.sim(id);
    let chief = world.tribes[t].chief;
    if crate::living::is(world, id) || !able(world, id) || s.age >= ages::SENESCENCE || s.role.is_some() || chief == Some(id) || s.carrying.is_some() || warbands::of(world, id).is_some() {
        return None;
    }
    if crews::of(world, id).is_some_and(|c| world.crews[c].run && world.crews[c].ended.is_none()) || s.partner.is_some_and(|p| chief == Some(p)) {
        return None;
    }
    let home = |f: &dyn Fn(SimId) -> bool| f(id) || s.partner.is_some_and(f);
    let has_fields = home(&|x| !world.sim(x).fields.is_empty());
    let has_food = home(&|x| world.sim(x).store.max(world.sim(x).grain) >= 1.0 || herds::has_any(&world.sim(x).herd));
    let (why, need) = if has_fields && !has_food && s.starvation > RUINED {
        (Why::FailedHarvest, s.starvation)
    } else if !has_fields && !has_food && farms && s.starvation > POOR {
        (Why::Landless, 0.3 + s.starvation)
    } else if s.thefts > 0 && !has_food {
        (Why::Thief, 0.3 + 0.5 * s.infamy + s.starvation.max(0.0))
    } else {
        return None;
    };
    // Nor do they take a spouse away from office, a trade or a warband they lead.
    let tied = |x: SimId| x != id && (chief == Some(x) || world.sim(x).role.is_some() || warbands::led_by(world, x).is_some());
    if marriage::spouses(s).into_iter().chain(intertribal::household(world, t, id)).any(tied) {
        return None;
    }
    let restless = (0.5 + s.t(Trait::Ambition) / 100.0) * (1.4 - 0.8 * s.t(Trait::Loyalty) / 100.0);
    Some((why, (need * restless).min(1.5)))
}

/// Whether enough of a tribe farms for the landless to feel it.
fn farms(world: &World, t: usize) -> bool {
    let adults = outcasts::grown(world, t);
    let tills = |id: SimId| !world.sim(id).fields.is_empty() || world.sim(id).partner.is_some_and(|p| !world.sim(p).fields.is_empty());
    adults.iter().filter(|&&id| tills(id)).count() as f32 >= FARMING * adults.len().max(1) as f32
}

/// Someone leaves tribe `t` for band `b` with their household, and those of the
/// bound whom they hold.
fn join(world: &mut World, t: usize, b: usize, id: SimId, why: Why, leader: SimId) {
    let household = intertribal::household(world, t, id);
    // Whoever is held by somebody else stays with them.
    let group: Vec<SimId> = household.iter().copied().filter(|&m| world.sim(m).alive && world.sim(m).bond.is_none_or(|b| household.contains(&b.holder))).collect();
    let camp = world.tribes[b].hideout.as_ref().map_or(world.sim(id).camp, |h| h.cell);
    farm::leave_behind(world, t, &group);
    intertribal::move_household(world, t, b, &group, leader);
    for &m in &group {
        world.sim_mut(m).camp = camp;
    }
    let tally = &mut world.stats.bandits;
    *match why {
        Why::Landless => &mut tally.recruits_landless,
        Why::FailedHarvest => &mut tally.recruits_failed_harvest,
        Why::Thief => &mut tally.recruits_thieves,
    } += 1;
}

/// Where enough people of one camp have nothing to lose, and there is a road to
/// live off, some of them go together.
fn gather(world: &mut World, camps: &[Camp]) {
    for (t, cell, members) in camps {
        let farms = farms(world, *t);
        let mut willing: Vec<(SimId, Why, f32)> = members.iter().filter_map(|&id| desperate(world, *t, farms, id).map(|(why, x)| (id, why, x))).collect();
        if willing.len() < FEWEST {
            continue;
        }
        let mean = willing.iter().map(|w| w.2).sum::<f32>() / willing.len() as f32;
        if !world.trade_rng.gen_bool((GATHER * mean).clamp(0.0, 1.0) as f64) || outcasts::grown(world, *t).len() < LEFT_BEHIND + MOST_TOGETHER {
            continue;
        }
        let Some(spot) = find_hideout(world, camps, *cell, NEAR) else { continue };
        willing.sort_by(|x, y| y.2.total_cmp(&x.2).then(x.0.cmp(&y.0)));
        willing.truncate(MOST_TOGETHER);
        // The boldest leads.
        let bold = |id: SimId| world.sim(id).t(Trait::Ambition);
        let Some(leader) = willing.iter().map(|w| w.0).max_by(|&x, &y| bold(x).total_cmp(&bold(y)).then(y.cmp(&x))) else { continue };
        willing.sort_by_key(|w| w.0 != leader);
        let b = outcasts::new_band(world, *t);
        world.tribes[b].cells = vec![spot];
        for (id, why, _) in willing {
            // Someone's spouse may have taken them along already.
            if world.tribes[*t].members.contains(&id) {
                join(world, *t, b, id, why, leader);
            }
        }
        hide(world, b, spot);
        world.shift_relation(world.tribes[*t].id, world.tribes[b].id, -SOURED);
        told_of(world, b, &format!("People of the {}", people(world.tribes[*t].id)));
    }
}

/// People with nothing to lose join a band nearby, the sooner the better it lives.
fn recruit(world: &mut World, camps: &[Camp]) {
    for b in hideouts(world) {
        let Some((lair, takings)) = world.tribes[b].hideout.as_ref().map(|h| (h.cell, h.takings)) else { continue };
        let id = world.tribes[b].id;
        let mut room = ROOM.saturating_sub(outcasts::grown(world, b).len()).min(JOINERS);
        let draw = JOIN * (0.6 + (takings / PROSPEROUS).min(1.0));
        for (t, cell, members) in camps {
            if room == 0 {
                break;
            }
            if camp::distance(world, *cell, lair) > NEAR || outcasts::grown(world, *t).len() <= LEFT_BEHIND {
                continue;
            }
            let farms = farms(world, *t);
            for &who in members {
                if room == 0 || !world.tribes[*t].members.contains(&who) {
                    continue;
                }
                let Some((why, need)) = desperate(world, *t, farms, who) else { continue };
                if !world.trade_rng.gen_bool((draw * need).clamp(0.0, 1.0) as f64) {
                    continue;
                }
                let Some(leader) = outcasts::head(world, b) else { break };
                join(world, *t, b, who, why, leader);
                world.shift_relation(world.tribes[*t].id, id, -TOLL_SOURED);
                room -= 1;
            }
        }
    }
}

// ---- Bosses ----

/// Bosses of gangs near a hideout: some shelter the bandits for a share, some
/// want the road for themselves.
fn boss_responses(world: &mut World) {
    if !world.cfg.bosses {
        return;
    }
    for t in hideouts(world) {
        let Some((lair, known)) = world.tribes[t].hideout.as_ref().filter(|h| h.shelter_boss.is_none()).map(|h| (h.cell, h.ambushes + h.tolls > 0)) else { continue };
        for c in 0..world.crews.len() {
            let crew = &world.crews[c];
            let boss = crew.leader;
            let s = world.sim(boss);
            if crate::living::is(world, boss) || !crew.run || crew.ended.is_some() || !s.alive || s.sits_out || s.camp == NO_CAMP || camp::distance(world, s.camp, lair) > crews::PROWL_REACH {
                continue;
            }
            let Some(home) = world.tribe_index(s.tribe).filter(|&h| h != t && world.tribes[h].members.contains(&boss)) else { continue };
            let (greed, ambition) = (1.0 - s.t(Trait::Generosity) / 100.0, s.t(Trait::Ambition) / 100.0);
            let Some(leader) = outcasts::head(world, t) else { break };
            if world.trade_rng.gen_bool((SHELTER * greed).clamp(0.0, 1.0) as f64) {
                shelter(world, t, c, format!("{} took bandits under {} under their wing, for a share of what they take", person(boss), person(leader)));
                break;
            }
            if known && able(world, leader) && world.trade_rng.gen_bool((TURF * ambition).clamp(0.0, 1.0) as f64) {
                fight_boss(world, t, home, c, leader);
                break;
            }
        }
    }
}

fn shelter(world: &mut World, t: usize, c: usize, text: String) {
    if let Some(h) = &mut world.tribes[t].hideout {
        h.shelter_boss = Some(c as u32);
    }
    world.stats.bandits.boss_shelters += 1;
    let tribe = world.sim(world.crews[c].leader).tribe;
    world.chronicle(ChronicleKind::Blood, 1, tribe, text);
}

/// The boss of gang `c` goes for the leader of band `t`, each with their people
/// behind them. A beaten band pays the boss from then on.
fn fight_boss(world: &mut World, t: usize, home: usize, c: usize, leader: SimId) {
    let boss = world.crews[c].leader;
    let gang: Vec<SimId> = world.crews[c].members.iter().copied().filter(|&m| m != boss && able(world, m)).collect();
    let band: Vec<SimId> = fit(world, t).into_iter().filter(|&m| m != leader).collect();
    world.activate(home);
    let ours = crackdown::backing(world, &gang);
    world.activate(home);
    world.activate(t);
    let theirs = crackdown::backing(world, &band);
    world.activate(t);
    world.stats.bandits.boss_fights += 1;
    let tribe = world.tribes[home].id;
    world.shift_relation(tribe, world.tribes[t].id, -TOLL_SOURED);
    let held = combat::duel_with_backing(&world.sims[leader as usize], theirs, &world.sims[boss as usize], ours, &mut world.trade_rng);
    let (winner, loser) = if held { (leader, boss) } else { (boss, leader) };
    let killed = world.trade_rng.gen_bool(KILLED);
    let mark = world.chronicle.len();
    if killed {
        guards::fell(world, loser, guards::End::Gangs);
        world.kill_by(loser, DeathCause::Violence, Some(winner), Some("in a fight over the road".into()));
    } else {
        world.sim_mut(loser).beaten_until = world.month + 1 + crime::BEATEN_MONTHS;
        violence::resent(world, loser, winner, ROBBED, Cause::Beaten);
    }
    let (x, y) = (person(boss), person(leader));
    let end = if killed { ", and died" } else { "" };
    if held {
        world.chronicle_battle(mark, ChronicleKind::Blood, 2, tribe, format!("{x} fought {y}, who leads the bandits, for the road and lost{end}"), None);
        return;
    }
    let end = if killed { format!("{x} killed {y}, who led the bandits") } else { format!("{x} beat {y}, who leads the bandits") };
    world.chronicle_battle(mark, ChronicleKind::Blood, 2, tribe, format!("{end}, in a fight for the road"), None);
    if let Some(h) = &mut world.tribes[t].hideout {
        h.shelter_boss = Some(c as u32);
    }
}

// ---- Chiefs ----

/// Who a chief could send after bandits at a parcel: those sworn to a warband,
/// if the chief or anyone else in the tribe leads one, those who live by
/// fighting, and a few others of the strongest.
fn posse(world: &World, t: usize, at: usize) -> Vec<SimId> {
    let tribe = &world.tribes[t];
    let can = |id: SimId| able(world, id) && world.sim(id).camp != NO_CAMP && camp::distance(world, world.sim(id).camp, at) <= HUNT && world.sim(id).starvation < RUINED;
    let mut party: Vec<SimId> = Vec::new();
    // The chief's own before anybody else's.
    let captains = tribe.chief.into_iter().chain(tribe.members.iter().copied());
    if let Some(band) = captains.filter(|&c| can(c)).find_map(|c| warbands::war_party(world, c)) {
        let captain = world.warbands[band].captain;
        party.push(captain);
        party.extend(warbands::warriors(world, band).into_iter().filter(|&m| m != captain && can(m) && tribe.members.contains(&m)));
    }
    party.extend(tribe.members.iter().copied().filter(|&m| specialists::is_fighter(world.sim(m)) && can(m) && !world.sims[m as usize].is_bound(world.month)).filter(|m| !party.contains(m)).collect::<Vec<_>>());
    if party.len() < POSSE {
        let division = tribe.customs[culture::DIVISION];
        let brings = |id: SimId| world.sim(id).combat_power(world) * culture::fights(world.sim(id), division);
        let mut others: Vec<SimId> = tribe.members.iter().copied().filter(|&m| can(m) && !party.contains(&m) && brings(m) > 0.0).collect();
        others.sort_by(|&x, &y| brings(y).total_cmp(&brings(x)).then(x.cmp(&y)));
        others.truncate(POSSE - party.len());
        party.extend(others);
    }
    party
}

/// The strongest others of tribe `t` near `at` who could be hired to hunt.
pub(crate) fn hands(world: &World, t: usize, at: usize, party: &[SimId], wanted: usize) -> Vec<SimId> {
    let tribe = &world.tribes[t];
    let can = |&m: &SimId| {
        let s = world.sim(m);
        !crate::living::is(world, m) && able(world, m) && !party.contains(&m) && tribe.chief != Some(m) && s.camp != NO_CAMP && camp::distance(world, s.camp, at) <= HUNT && s.starvation < RUINED
    };
    let division = tribe.customs[culture::DIVISION];
    let brings = |id: SimId| world.sim(id).combat_power(world) * culture::fights(world.sim(id), division);
    let mut others: Vec<SimId> = tribe.members.iter().copied().filter(can).filter(|&m| brings(m) > 0.0).collect();
    others.sort_by(|&x, &y| brings(y).total_cmp(&brings(x)).then(x.cmp(&y)));
    others.truncate(wanted);
    others
}

/// Chiefs whose people are robbed clear the road, or pay to be left alone.
fn chief_responses(world: &mut World) {
    for t in 0..world.tribes.len() {
        let tribe = &world.tribes[t];
        if tribe.outcast.is_some() || tribe.members.is_empty() {
            continue;
        }
        let Some(chief) = tribe.chief.filter(|&c| world.sim(c).alive && !crate::living::is(world, c)) else { continue };
        let Some(home) = intertribal::main_camp(world, t) else { continue };
        let id = tribe.id;
        for b in hideouts(world) {
            let band = world.tribes[b].id;
            let Some(h) = world.tribes[b].hideout.as_ref().filter(|h| camp::distance(world, h.cell, home) <= HUNT) else { continue };
            if h.safe_tribes.iter().any(|s| s.0 == id) {
                continue;
            }
            let wrongs = world.recent_ambushes.iter().filter(|e| e.band == band && e.victim == id).count() as f32;
            let near = h.ambushes >= 3 && (world.land.owner[h.cell] == id || world.land.neighbours(h.cell).iter().any(|&n| world.land.owner[n] == id));
            let spared = if shelter_tribe(world, b) == Some(id) { SHIELDED } else { 1.0 };
            let chance = (RESPOND * wrongs.min(MOST_WRONGS) + if near { NEIGHBOURLY } else { 0.0 }) * spared;
            let lair = h.cell;
            if chance <= 0.0 || !world.trade_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
                continue;
            }
            let mut party = posse(world, t, lair);
            // A bounty draws more to the hunt.
            let bounty = ventures::bounty(world, t, lair, chief, &mut party);
            let odds = power(world, &party) / (power(world, &fit(world, b)) * world.land.high_ground(lair) * intertribal::river_line(world, t, Some(lair))).max(1.0);
            // The rich and easygoing would rather pay, and the outmatched have to.
            let price = PASSAGE + PASSAGE_EACH * outcasts::grown(world, b).len() as f32;
            let purse = world.sim(crate::household::owner(world, chief)).store + world.sim(chief).grain + guilds::minted(world, chief);
            let easy = (purse / (EASILY * price)).min(1.0) * (1.0 - world.sim(chief).t(Trait::Ambition) / 100.0);
            let pays = purse >= price && (odds < SURE || world.trade_rng.gen_bool(easy.clamp(0.0, 1.0) as f64));
            if pays {
                buy_passage(world, t, b, chief, price);
            } else if odds >= SURE && party.len() >= FEWEST {
                let before = (world.stats.bandits.cleared, world.stats.guilds.coin_looted);
                crate::living::fall_out(world, t, &mut party);
                clear(world, t, b, chief, &party);
                ventures::hunted(world, t, chief, &bounty, &party, before);
            }
            break;
        }
    }
}

/// A chief pays band `b` to let their people pass.
fn buy_passage(world: &mut World, t: usize, b: usize, chief: SimId, price: f32) {
    let Some(leader) = outcasts::head(world, b) else { return };
    let coin = price.min(guilds::minted(world, chief));
    let food = price - coin;
    let larder = crate::household::owner(world, chief);
    let from_store = food.min(world.sim(larder).store);
    world.sim_mut(larder).store -= from_store;
    let s = world.sim_mut(chief);
    s.coin -= coin;
    s.grain -= food - from_store;
    let (id, until) = (world.tribes[t].id, world.month + SAFE_MONTHS);
    if let Some(h) = &mut world.tribes[b].hideout {
        h.safe_tribes.push((id, until));
        h.last_ambush = world.month;
    }
    share_out(world, b, food);
    pay_band(world, Holder::Person(chief), b, leader, coin);
    world.stats.bandits.safe_conducts += 1;
    world.stats.bandits.safe_conduct_food += food;
    let text = format!("{} of the {} paid the bandits under {} {price:.0} months of food to let their people pass", person(chief), people(id), person(leader));
    world.chronicle(ChronicleKind::War, 1, id, text);
}

/// Coin freely given to a band, of which a boss who shelters it has a share.
fn pay_band(world: &mut World, from: Holder, b: usize, leader: SimId, coin: f32) {
    let sheltered = shelter_tribe(world, b).is_some();
    let mut left = coin;
    if let Some(h) = &mut world.tribes[b].hideout {
        h.takings += coin;
        if let Some(c) = h.shelter_boss.filter(|_| sheltered && coin > 0.0).map(|c| c as usize) {
            let cut = CUT * coin;
            left -= cut;
            let boss = world.crews[c].leader;
            world.crews[c].dues += cut;
            world.sim_mut(boss).coin += cut;
            banking::move_marks(world, from, Holder::Person(boss), cut, None);
        }
    }
    banking::move_marks(world, from, Holder::Person(leader), left, None);
    world.sim_mut(leader).coin += left;
    world.stats.guilds.coin_traded += coin;
}

/// Whether band `b` lets those of a house of tribe `tribe` by.
fn lets_by(world: &World, b: usize, house: u32, tribe: u32) -> bool {
    let month = world.month;
    let paid = world.tribes[b].hideout.as_ref().is_some_and(|h| h.safe_tribes.iter().any(|s| s.0 == tribe && month < s.1) || h.safe_houses.iter().any(|s| s.0 == house && month < s.1));
    paid || shelter_tribe(world, b) == Some(tribe)
}

/// Whether a parcel is watched only by bands that let a house by, counting those
/// in `paying` among them. One that no band watches is no safer for it.
pub(crate) fn safe_at(world: &World, cell: usize, house: u32, tribe: u32, paying: &[usize]) -> bool {
    let mut watched = hideouts(world).into_iter().filter(|&b| world.tribes[b].hideout.as_ref().is_some_and(|h| camp::distance(world, cell, h.cell) <= WATCHES)).peekable();
    watched.peek().is_some() && watched.all(|b| paying.contains(&b) || lets_by(world, b, house, tribe))
}

/// The bands by a road that a house would pay before using it, and what each
/// asks, as long as that leaves it something to trade with.
pub(crate) fn house_tolls(world: &World, house: u32, tribe: u32, path: &[usize]) -> Vec<(usize, f32)> {
    if !on(world) {
        return Vec::new();
    }
    let mut coffer = world.guilds[house as usize].coffer;
    let mut tolls = Vec::new();
    for b in hideouts(world) {
        let Some(h) = &world.tribes[b].hideout else { continue };
        let by_the_way = path.iter().any(|&c| camp::distance(world, c, h.cell) <= WATCHES);
        if !by_the_way || lets_by(world, b, house, tribe) || outcasts::head(world, b).is_none() {
            continue;
        }
        let price = HOUSE_RATE * (PASSAGE + PASSAGE_EACH * outcasts::grown(world, b).len() as f32);
        if coffer >= HOUSE_KEEPS * price {
            coffer -= price;
            tolls.push((b, price));
        }
    }
    tolls
}

/// A merchant house pays every band by a road it means to use, and then only its
/// own people pass unharmed.
pub(crate) fn buy_house_passage(world: &mut World, house: u32, tribe: u32, path: &[usize]) {
    let month = world.month;
    for (b, price) in house_tolls(world, house, tribe, path) {
        let Some(leader) = outcasts::head(world, b) else { continue };
        world.guilds[house as usize].coffer -= price;
        pay_band(world, Holder::House(house as usize), b, leader, price);
        if let Some(h) = &mut world.tribes[b].hideout {
            h.safe_houses.push((house, month + SAFE_MONTHS));
            h.last_ambush = month;
        }
        world.stats.guilds.house_passages += 1;
        let master = world.guilds[house as usize].master;
        let text = format!("The merchant house of {} paid the bandits under {} to let its caravans pass", person(master), person(leader));
        world.chronicle(ChronicleKind::War, 1, tribe, text);
    }
}

/// Tribe `t` goes to clear the road of band `b`.
fn clear(world: &mut World, t: usize, b: usize, chief: SimId, party: &[SimId]) {
    let band = fit(world, b);
    let Some(leader) = outcasts::head(world, b) else { return };
    let Some(lair) = world.tribes[b].hideout.as_ref().map(|h| h.cell) else { return };
    let (id, them) = (world.tribes[t].id, world.tribes[b].id);
    let ferocity = (world.tribes[t].customs[culture::FEROCITY], world.tribes[b].customs[culture::FEROCITY]);
    let mark = world.chronicle.len();
    let ground = world.land.high_ground(lair) * intertribal::river_line(world, t, Some(lair));
    let war = crate::ravages::campaign(world, t, b, chief);
    let won = intertribal::battle(world, party, &band, ferocity, (1.0, 1.0), (0.0, ground, Some(lair)), ("in a fight with bandits", war.map(crate::ravages::Battle::March)));
    crate::ravages::resolved(world, war, won);
    world.shift_relation(id, them, -SOURED);
    let (x, y) = (person(chief), person(leader));
    if !won {
        world.stats.bandits.clear_failed += 1;
        let text = format!("{x} sent people of the {} after the bandits under {y}, who beat them off", people(id));
        world.chronicle_battle(mark, ChronicleKind::War, 2, id, text, None);
        return;
    }
    world.stats.bandits.cleared += 1;
    // What they had put by is brought home.
    let (mut found, mut coin) = (0.0, 0.0);
    for m in world.tribes[b].members.clone() {
        let s = world.sim_mut(m);
        found += std::mem::take(&mut s.store);
        let taken = std::mem::take(&mut s.coin);
        coin += taken;
        banking::move_marks(world, Holder::Person(m), Holder::Person(chief), taken, Some(1.0));
        money::take(world, m, 1.0, chief);
    }
    if world.cfg.household_stores && let Some(g) = world.tribes[b].granaries.get_mut(&lair) {
        found += g.take(g.food);
    }
    world.sim_mut(chief).coin += coin;
    world.stats.guilds.coin_looted += coin;
    let keeper = trade::keeper(world, chief);
    world.sim_mut(keeper).store += found;
    scatter(world, b, lair);
    let text = format!("{x} sent {} people of the {}, who cleared the road of the bandits under {y}", party.len(), people(id));
    world.chronicle_battle(mark, ChronicleKind::War, 2, id, text, None);
}

/// A band is driven from its hideout, and lies low far from any road.
fn scatter(world: &mut World, b: usize, lair: usize) {
    for c in 0..world.land.len() {
        if camp::distance(world, c, lair) <= ROADSIDE {
            world.land.risk[c] *= CLEARED_RISK;
        }
    }
    world.tribes[b].hideout = None;
    world.tribes[b].lying_low = world.month + LIES_LOW;
    let away = |c: usize| world.land.road[c] + 0.5 * world.land.watch[c] - 0.1 * camp::distance(world, c, lair) as f32;
    let spots = (0..world.land.len()).filter(|&c| (2..=NEAR + 1).contains(&camp::distance(world, c, lair)));
    if let Some(spot) = spots.min_by(|&x, &y| away(x).total_cmp(&away(y)).then(x.cmp(&y))) {
        go_to(world, b, spot);
    }
}

// ---- Better things ----

/// Bands that have done well stop living in the bush: they take over a village
/// that can't keep them out, or settle down on open land.
fn prosper(world: &mut World) {
    for t in hideouts(world) {
        if !prosperous(world, t) || !world.trade_rng.gen_bool(AMBITIOUS) {
            continue;
        }
        let Some(leader) = outcasts::head(world, t) else { continue };
        let ambition = world.sim(leader).t(Trait::Ambition) / 100.0;
        if able(world, leader)
            && let Some(b) = easy_prey(world, t)
            && world.trade_rng.gen_bool((0.3 + 0.6 * ambition).clamp(0.0, 1.0) as f64)
        {
            take_over(world, t, b, leader);
            continue;
        }
        outcasts::find_open_land(world, t);
    }
}

/// The weakest neighbour a band could take over. They keep their word to those
/// who paid for safe passage, and leave the people of their boss alone.
fn easy_prey(world: &World, t: usize) -> Option<usize> {
    let id = world.tribes[t].id;
    let ours = power(world, &fit(world, t)) * EASY_PREY;
    let h = world.tribes[t].hideout.as_ref()?;
    let mut near = intertribal::neighbours_of(world, t);
    near.extend(world.tribes[t].cells.iter().filter_map(|&c| world.tribe_index(world.land.owner[c])));
    near.sort_unstable();
    near.dedup();
    let spared = |b: usize| h.safe_tribes.iter().any(|s| s.0 == world.tribes[b].id) || shelter_tribe(world, t) == Some(world.tribes[b].id);
    near.into_iter()
        .filter(|&b| b != t && world.tribes[b].outcast.is_none() && !world.tribes[b].members.is_empty() && !spared(b))
        .map(|b| (b, intertribal::defence(world, b) + tribute::help(world, id, b)))
        .filter(|x| x.1 < ours)
        .min_by(|x, y| x.1.total_cmp(&y.1).then(x.0.cmp(&y.0)))
        .map(|x| x.0)
}

/// Band `t` seizes tribe `b`, and rules it if it wins.
fn take_over(world: &mut World, t: usize, b: usize, leader: SimId) {
    let mut party = vec![leader];
    party.extend(fit(world, t).into_iter().filter(|&m| m != leader));
    let turnout = 0.3 + 0.5 * world.tribes[b].cohesion;
    let division = world.tribes[b].customs[culture::DIVISION];
    let mut defenders: Vec<SimId> = world.tribes[b].members.iter().copied().filter(|&m| able(world, m)).collect();
    defenders.retain(|&m| {
        let s = world.sim(m);
        let comes = turnout * culture::fights(s, division);
        specialists::is_fighter(s) || world.trade_rng.gen_bool(comes.clamp(0.0, 1.0) as f64)
    });
    let (id, them) = (world.tribes[t].id, world.tribes[b].id);
    let customs = world.tribes[t].customs;
    let home = intertribal::main_camp(world, b);
    let walls = (home.map_or(0.0, |c| camp::fort(world, c)), home.map_or(1.0, |c| world.land.high_ground(c)) * intertribal::river_line(world, t, home), home);
    let mark = world.chronicle.len();
    let ferocity = (customs[culture::FEROCITY], world.tribes[b].customs[culture::FEROCITY]);
    let war = crate::ravages::campaign(world, t, b, leader);
    let won = intertribal::battle(world, &party, &defenders, ferocity, (1.0, 1.0), walls, ("when bandits fell on their village", war.map(crate::ravages::Battle::March)));
    world.shift_relation(id, them, -2.0 * SOURED);
    let takes_over = won && world.sim(leader).alive;
    crate::ravages::resolved(world, war, takes_over);
    if !takes_over {
        let text = format!("Bandits under {} tried to take over the {}, and were driven off", person(leader), people(them));
        world.chronicle_battle(mark, ChronicleKind::War, 2, them, text, None);
        // It cost them most of what they had.
        if let Some(h) = &mut world.tribes[t].hideout {
            h.takings *= 0.3;
        }
        return;
    }
    if world.cfg.household_stores && let Some(cell) = home && let Some(g) = world.tribes[b].granaries.get_mut(&cell) {
        let loot = g.take(party.len() as f32);
        crate::household::put(world, leader, loot);
        world.stats.bandits.loot_food += loot;
    }
    tribute::inherit(world, them, id);
    intertribal::absorb(world, t, b, leader, &party, &customs);
    let text = format!("Bandits under {} seized the {} and made themselves their rulers", person(leader), people(them));
    world.chronicle_battle(mark, ChronicleKind::War, 3, them, text, None);
    world.stats.conquests += 1;
    world.stats.bandits.takeovers += 1;
    // They are lords now, and no longer robbers.
    world.tribes[t].hideout = None;
    outcasts::settle(world, t);
    world.activate(t);
    politics::install_chief(world, leader);
    world.activate(t);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crews::Crew;
    use crate::farm::Field;
    use crate::sim::ages;
    use crate::specialists::Role;
    use crate::trade::Cargo;
    use crate::world::Config;

    /// The camps of two tribes, on a map of 8 by 8, with a road between them and
    /// a hideout beside it.
    const HERE: usize = 0;
    const THERE: usize = 5;
    const LAIR: usize = 11;
    const ROADWAY: std::ops::Range<usize> = 0..6;

    /// Two tribes of 24 adults with a busy road and farms between them.
    fn world() -> (World, Vec<SimId>, Vec<SimId>) {
        let cfg = Config { grid: 8, founding_tribes: 2, starting_population: 24, ..Config::flat() };
        let mut w = World::new(cfg, 7);
        w.land.owner.fill(NO_OWNER);
        for (t, cell) in [(0, HERE), (1, THERE)] {
            w.tribes[t].cells = vec![cell];
            let tribe = w.tribes[t].id;
            w.land.owner[cell] = tribe;
            for id in w.tribes[t].members.clone() {
                let s = w.sim_mut(id);
                (s.age, s.partner, s.camp, s.tribe) = (ages::ADULT + 100, None, cell, tribe);
                (s.store, s.grain, s.starvation, s.role) = (5.0, 0.0, 0.0, None);
            }
            w.tribes[t].chief = None;
        }
        for c in ROADWAY {
            w.land.road[c] = 1.0;
        }
        w.land.plots[2] = 20;
        let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        (w, a, b)
    }

    fn field() -> Field {
        Field { cell: 2, plots: 1, sown: None, growth: 0.0, seed: 1.0, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() }
    }

    /// These people of the first tribe live beside the road as bandits: their
    /// place in `World::tribes`.
    fn band(w: &mut World, who: &[SimId]) -> usize {
        let b = outcasts::new_band(w, 0);
        for &id in who {
            intertribal::move_household(w, 0, b, &[id], who[0]);
            w.sim_mut(id).patron = (id != who[0]).then_some(who[0]);
            w.sim_mut(id).tribe = w.tribes[b].id;
        }
        hide(w, b, LAIR);
        b
    }

    /// People of the second tribe pass by with some food until something happens.
    fn pass(w: &mut World, party: &[SimId], food: f32) -> Met {
        let path: Vec<usize> = ROADWAY.rev().collect();
        let ids = (w.tribes[1].id, w.tribes[0].id);
        for _ in 0..60 {
            let met = waylay(w, &path, ids, party, Load { food, ..Load::default() });
            if !w.recent_ambushes.is_empty() {
                return met;
            }
        }
        Met::NOBODY
    }

    fn food(w: &World, t: usize) -> f32 {
        w.tribes[t].members.iter().map(|&m| w.sim(m).store - w.sim(m).starvation).sum()
    }

    fn strengthen(w: &mut World, who: &[SimId], strength: f32) {
        for &id in who {
            w.sim_mut(id).traits.set(Trait::Strength, strength);
        }
    }

    #[test]
    fn whoever_is_played_does_not_hire_out_to_hunt_bandits() {
        let (mut w, a, _) = world();
        let at = w.sim(a[0]).camp;
        let x = hands(&w, 0, at, &[], 1)[0];
        crate::living::act(&mut w, crate::god::Act::Live(Some(x))).unwrap();
        assert!(!hands(&w, 0, at, &[], 1).contains(&x));
    }

    #[test]
    fn whoever_is_played_does_not_buy_passage_or_send_a_posse() {
        let (mut w, _) = wronged(16, 40.0);
        let chief = w.tribes[1].chief;
        crate::living::act(&mut w, crate::god::Act::Live(chief)).unwrap();
        for id in w.tribes[1].members.clone().into_iter().skip(1) { w.sim_mut(id).sits_out = true; }
        for _ in 0..60 { chief_responses(&mut w); }
        assert_eq!((w.stats.bandits.safe_conducts, w.stats.bandits.cleared), (0, 0));
    }

    #[test]
    fn whoever_is_played_neither_joins_nor_shelters_bandits() {
        let (mut w, a, b) = world();
        let t = band(&mut w, &a[..5]);
        (w.sim_mut(b[9]).store, w.sim_mut(b[9]).starvation) = (0.0, 0.9);
        assert!(desperate(&w, 1, true, b[9]).is_some());
        crate::living::act(&mut w, crate::god::Act::Live(Some(b[9]))).unwrap();
        assert!(desperate(&w, 1, true, b[9]).is_none());
        boss(&mut w, b[9], 0.0, 0.0);
        for _ in 0..200 { boss_responses(&mut w); }
        assert!(w.tribes[t].hideout.as_ref().unwrap().shelter_boss.is_none());
    }

    #[test]
    fn bandits_live_beside_busy_roads_between_farms() {
        let (mut w, ..) = world();
        let spot = |w: &World| find_hideout(w, &camp::all_camps(w), 10, NEAR);
        let found = spot(&w).expect("somewhere to hide");
        assert!((0..w.land.len()).any(|c| camp::distance(&w, c, found) <= ROADSIDE && w.land.road[c] >= BUSY));
        assert!(![HERE, THERE].contains(&found));
        // Watched land that is all one tribe's is no place for them.
        let id = w.tribes[0].id;
        w.land.owner.fill(id);
        assert_eq!(spot(&w), None);
        w.land.owner.fill(NO_OWNER);
        // Nor are the woods, without farms or a road.
        w.land.plots[2] = 0;
        assert_eq!(spot(&w), None);
        w.land.plots[2] = 20;
        w.land.road.fill(0.0);
        assert_eq!(spot(&w), None);
    }

    #[test]
    fn outcasts_near_a_road_take_to_robbing() {
        let turned = |farms: bool| {
            let (mut w, a, _) = world();
            w.land.plots[2] = if farms { 20 } else { 0 };
            let b = outcasts::new_band(&mut w, 0);
            for &id in &a[..4] {
                intertribal::move_household(&mut w, 0, b, &[id], a[0]);
                w.sim_mut(id).camp = 18;
            }
            for _ in 0..60 {
                let camps = camp::all_camps(&w).into_iter().filter(|c| w.tribes[c.0].outcast.is_none()).collect::<Vec<_>>();
                turn(&mut w, &camps);
            }
            let lair = w.tribes[b].hideout.as_ref().map(|h| h.cell);
            assert!(lair.is_none_or(|c| w.tribes[b].cells == [c] && a[..4].iter().all(|&m| w.sim(m).camp == c)));
            (lair.is_some(), w.stats.bandits.bands_formed)
        };
        assert_eq!(turned(true), (true, 1));
        assert_eq!(turned(false), (false, 0));
    }

    #[test]
    fn the_landless_the_ruined_and_thieves_join_and_nobody_bound_does() {
        let (mut w, a, _) = world();
        // Most people here till fields.
        for &id in &a[8..] {
            w.sim_mut(id).fields = vec![field()];
        }
        for &id in &a[4..8] {
            (w.sim_mut(id).store, w.sim_mut(id).starvation) = (0.0, 0.9);
        }
        w.sim_mut(a[5]).fields = vec![field()];
        (w.sim_mut(a[6]).thefts, w.sim_mut(a[6]).starvation, w.sim_mut(a[6]).infamy) = (2, 0.0, 0.8);
        let why = |w: &World, id| desperate(w, 0, farms(w, 0), id).map(|x| x.0);
        assert_eq!(why(&w, a[4]), Some(Why::Landless));
        assert_eq!(why(&w, a[5]), Some(Why::FailedHarvest));
        assert_eq!(why(&w, a[6]), Some(Why::Thief));
        assert_eq!(why(&w, a[9]), None, "someone with a field and food");
        w.tribes[0].chief = Some(a[7]);
        assert_eq!(why(&w, a[7]), None, "a chief");
        w.tribes[0].chief = None;
        w.sim_mut(a[7]).bond = Some(crate::bondage::Bond { kind: crate::bondage::Kind::Slave, holder: a[9], owed: 0.0, since: 0 });
        assert_eq!(why(&w, a[7]), None, "a slave");
        let crew = Crew { leader: a[6], members: vec![a[6]], founded: 0, jobs: 0, takings: 0.0, peak: 1, ended: None, run: true, dues: 0.0, bosses: 1, last: None };
        w.crews.push(crew);
        w.sim_mut(a[6]).crew = Some(0);
        assert_eq!(why(&w, a[6]), None, "a boss looks after them");
        w.crews[0].ended = Some(0);
        // Where nobody farms, having no land is nothing special.
        assert_eq!(desperate(&w, 0, false, a[4]), None);

        let b = band(&mut w, &a[..3]);
        // Four steps away is too far to hear of them.
        let camps = camp::all_camps(&w).into_iter().filter(|c| w.tribes[c.0].outcast.is_none()).collect::<Vec<_>>();
        for _ in 0..500 {
            recruit(&mut w, &camps);
        }
        assert_eq!(w.tribes[b].members.len(), 3);
        w.tribes[b].hideout.as_mut().unwrap().cell = 10;
        for _ in 0..1500 {
            let camps = camp::all_camps(&w).into_iter().filter(|c| w.tribes[c.0].outcast.is_none()).collect::<Vec<_>>();
            recruit(&mut w, &camps);
        }
        for &id in &a[4..7] {
            assert!(w.tribes[b].members.contains(&id) && !w.tribes[0].members.contains(&id));
            assert_eq!(w.sim(id).camp, 10);
        }
        assert!(w.tribes[0].members.contains(&a[7]) && w.tribes[0].members.contains(&a[9]));
        let t = &w.stats.bandits;
        assert_eq!((t.recruits_landless, t.recruits_failed_harvest, t.recruits_thieves), (1, 1, 1));
    }

    #[test]
    fn a_band_moving_its_lair_carries_what_it_can_and_loses_the_rest() {
        let (mut w, a, _) = world();
        let b = band(&mut w, &a[..3]);
        w.cfg.household_stores = true;
        let keeper = a[0];
        w.tribes[b].granaries.clear();
        a[..3].iter().for_each(|&id| w.sim_mut(id).store = 0.0);
        w.tribes[b].granaries.insert(LAIR, granary::Granary { keeper, food: 500.0, by_need: true });
        let hands = camp::free_hands(&w, &w.tribes[b].members);
        let lost = (w.stats.left_behind, w.stats.household.left);
        go_to(&mut w, b, THERE);
        let g = &w.tribes[b].granaries;
        assert!(!g.contains_key(&LAIR) && (g[&THERE].food - hands).abs() < 1e-3 && g[&THERE].keeper == keeper, "{hands}");
        let (left, common) = (w.stats.left_behind - lost.0, w.stats.household.left - lost.1);
        assert!(hands > 0.0 && (f64::from(g[&THERE].food) + left - 500.0).abs() < 1e-3 && left == common, "{left}");
    }

    #[test]
    fn enough_desperate_people_go_together() {
        let gathered = |desperate: usize| {
            let (mut w, a, _) = world();
            for &id in &a[..desperate] {
                (w.sim_mut(id).store, w.sim_mut(id).starvation) = (0.0, 0.9);
            }
            for &id in &a[10..] {
                w.sim_mut(id).fields = vec![field()];
            }
            for _ in 0..100 {
                let camps = camp::all_camps(&w).into_iter().filter(|c| w.tribes[c.0].outcast.is_none()).collect::<Vec<_>>();
                gather(&mut w, &camps);
            }
            hideouts(&w).iter().map(|&t| w.tribes[t].members.len()).sum::<usize>()
        };
        assert_eq!(gathered(2), 0);
        assert!(gathered(5) >= FEWEST);
    }

    #[test]
    fn the_weak_pay_and_the_food_goes_to_the_band() {
        // Some fight; most, against such odds, don't.
        let (mut w, a, b) = world();
        let t = band(&mut w, &a[..12]);
        let had = food(&w, t);
        let met = pass(&mut w, &b[..2], 10.0);
        let e = w.recent_ambushes[0];
        assert!(e.toll && e.deaths == 0 && e.band == w.tribes[t].id && e.victim == w.tribes[1].id);
        assert!((0.7..=0.8).contains(&met.kept), "{met:?}");
        assert!((met.looted - 10.0 * (1.0 - met.kept)).abs() < 1e-3 && met.robbed_by.is_none());
        assert!((food(&w, t) - had - met.looted).abs() < 1e-3);
        assert_eq!((w.stats.bandits.tolls_paid, w.stats.bandits.toll_food), (1, met.looted));
        assert_eq!(w.tribes[t].hideout.as_ref().unwrap().takings, met.looted);
    }

    #[test]
    fn an_ambush_leaves_fear_grudges_and_loot() {
        let (mut w, a, b) = world();
        // About as strong as each other, so nobody pays.
        let t = band(&mut w, &a[..8]);
        strengthen(&mut w, &a[..8], 90.0);
        let mut won = false;
        for _ in 0..8 {
            w.recent_ambushes.clear();
            let party: Vec<SimId> = b.iter().copied().filter(|&p| w.sim(p).alive).take(7).collect();
            let met = pass(&mut w, &party, 10.0);
            let Some(&e) = w.recent_ambushes.first() else { continue };
            if !e.toll && e.won {
                won = true;
                assert_eq!(met.robbed_by, Some(w.tribes[t].id));
                assert!(met.looted > 0.0 && met.kept < 1.0 && (met.looted - 10.0 * (1.0 - met.kept)).abs() < 1e-3);
                let leader = outcasts::head(&w, t).unwrap();
                assert!(party.iter().filter(|&&p| w.sim(p).alive).all(|&p| w.sim(p).grudges.iter().any(|g| g.against == leader)));
                break;
            }
        }
        assert!(won, "{:?}", w.stats.bandits);
        assert!(ROADWAY.into_iter().any(|c| w.land.risk[c] >= AMBUSH_RISK));
        assert!(w.relation(w.tribes[t].id, w.tribes[1].id) < 0.0);
        let s = &w.stats.bandits;
        assert!(s.ambushes >= 1 && s.ambushes_won >= 1 && s.loot_food > 0.0);
    }

    #[test]
    fn strong_safe_poor_and_protected_travellers_pass() {
        let quiet = |set: &dyn Fn(&mut World, usize, &[SimId])| {
            let (mut w, a, b) = world();
            let t = band(&mut w, &a[..6]);
            set(&mut w, t, &b);
            let met = pass(&mut w, &b[..6], 10.0);
            met.kept == 1.0 && w.recent_ambushes.is_empty()
        };
        assert!(!quiet(&|_, _, _| ()));
        assert!(quiet(&|w, _, b| strengthen(w, b, 100.0)) || quiet(&|w, t, _| {
            // Only two of them are fit.
            for m in w.tribes[t].members.clone().split_off(1) {
                w.sim_mut(m).sits_out = true;
            }
        }));
        assert!(quiet(&|w, t, _| {
            let id = w.tribes[1].id;
            w.tribes[t].hideout.as_mut().unwrap().safe_tribes = vec![(id, w.month + 1)];
        }));
        // It runs out.
        assert!(!quiet(&|w, t, _| {
            let id = w.tribes[1].id;
            w.tribes[t].hideout.as_mut().unwrap().safe_tribes = vec![(id, w.month)];
        }));
        assert!(quiet(&|w, t, b| {
            w.crews.push(Crew { leader: b[9], members: vec![b[9]], founded: 0, jobs: 0, takings: 0.0, peak: 1, ended: None, run: true, dues: 0.0, bosses: 1, last: None });
            w.tribes[t].hideout.as_mut().unwrap().shelter_boss = Some(0);
        }));
        assert!(quiet(&|w, _, _| w.cfg.bandits = false));
        let (mut w, a, b) = world();
        band(&mut w, &a[..6]);
        assert_eq!(pass(&mut w, &b[..6], 0.5).kept, 1.0, "nothing worth taking");
        assert!(w.recent_ambushes.is_empty());
    }

    #[test]
    fn a_robbed_shipment_arrives_short_and_frightens_the_next() {
        let (mut w, a, b) = world();
        band(&mut w, &a[..12]);
        let mut kept: f32 = 1.0;
        for _ in 0..40 {
            let party: Vec<SimId> = b.iter().copied().filter(|&p| w.sim(p).alive).take(2).collect();
            kept = kept.min(trade::escort_shipment(&mut w, 1, 0, THERE, HERE, &party, 10.0, Cargo::Tribute).kept);
        }
        assert!(kept < 0.85, "{kept}");
        assert!(w.stats.trade.escorted > 0 && w.stats.trade.detours > 0, "{:?}", w.stats.trade);
    }

    /// A band that robbed the second tribe over and over, whose chief hears of it.
    fn wronged(bandits: usize, store: f32) -> (World, usize) {
        let (mut w, a, b) = world();
        let t = band(&mut w, &a[..bandits]);
        let (band, victim, month) = (w.tribes[t].id, w.tribes[1].id, w.month);
        for _ in 0..6 {
            w.recent_ambushes.push(AmbushEvent { month, cell: 3, band, victim, toll: false, won: true, food: 2.0, deaths: 0 });
        }
        w.land.alarm(3, 0.8);
        w.tribes[1].chief = Some(b[0]);
        w.sim_mut(b[0]).store = store;
        (w, t)
    }

    #[test]
    fn a_chief_clears_the_road() {
        let (mut w, t) = wronged(3, 0.0);
        for id in w.tribes[1].members.clone().into_iter().skip(1).take(4) {
            w.sim_mut(id).role = Some(Role::Fighter);
        }
        for _ in 0..60 {
            chief_responses(&mut w);
        }
        assert_eq!((w.stats.bandits.cleared, w.stats.bandits.safe_conducts), (1, 0));
        assert!(w.tribes[t].hideout.is_none() && w.tribes[t].lying_low == w.month + LIES_LOW);
        assert!(w.land.risk[3] < 0.2);
        assert!(w.tribes[t].cells.iter().all(|&c| camp::distance(&w, c, LAIR) >= 2));
        assert!(w.chronicle.iter().any(|e| e.text.contains("cleared the road")));
        // They don't take it up again at once.
        let camps = camp::all_camps(&w).into_iter().filter(|c| w.tribes[c.0].outcast.is_none()).collect::<Vec<_>>();
        for _ in 0..60 {
            turn(&mut w, &camps);
        }
        assert!(w.tribes[t].hideout.is_none());
    }

    #[test]
    fn a_chief_too_weak_to_fight_pays() {
        let (mut w, t) = wronged(16, 40.0);
        for id in w.tribes[1].members.clone().into_iter().skip(1) {
            w.sim_mut(id).sits_out = true;
        }
        let had = food(&w, t);
        for _ in 0..60 {
            chief_responses(&mut w);
        }
        let s = w.stats.bandits.clone();
        assert_eq!((s.safe_conducts, s.cleared), (1, 0), "once is enough");
        assert_eq!(w.tribes[t].hideout.as_ref().unwrap().safe_tribes, [(w.tribes[1].id, w.month + SAFE_MONTHS)]);
        assert!((food(&w, t) - had - s.safe_conduct_food).abs() < 1e-2);
        let chief = w.tribes[1].chief.unwrap();
        assert!((w.sim(chief).store - (40.0 - s.safe_conduct_food)).abs() < 1e-3);
        assert!(w.chronicle.iter().any(|e| e.text.contains("to let their people pass")));
    }

    fn boss(w: &mut World, leader: SimId, generosity: f32, ambition: f32) {
        w.crews.push(Crew { leader, members: vec![leader], founded: 0, jobs: 0, takings: 0.0, peak: 1, ended: None, run: true, dues: 0.0, bosses: 1, last: None });
        let t = &mut w.sim_mut(leader).traits;
        t.set(Trait::Generosity, generosity);
        t.set(Trait::Ambition, ambition);
    }

    #[test]
    fn a_greedy_boss_shelters_bandits_for_a_share() {
        let (mut w, a, b) = world();
        let t = band(&mut w, &a[..5]);
        boss(&mut w, b[9], 0.0, 0.0);
        for _ in 0..200 {
            boss_responses(&mut w);
        }
        assert_eq!((w.stats.bandits.boss_shelters, w.stats.bandits.boss_fights), (1, 0));
        assert_eq!(w.tribes[t].hideout.as_ref().unwrap().shelter_boss, Some(0));
        let (theirs, others) = (w.tribes[1].id, w.tribes[0].id);
        assert!(shielded(&w, t, theirs) && !shielded(&w, t, others));
        let store = w.sim(b[9]).store;
        share_out(&mut w, t, 10.0);
        assert!((w.crews[0].dues - 2.0).abs() < 1e-5 && (w.sim(b[9]).store - store - 2.0).abs() < 1e-5);
        // A dead boss protects nobody.
        w.kill(b[9], DeathCause::Violence);
        upkeep(&mut w, &[]);
        assert!(!shielded(&w, t, theirs));
        assert_eq!(w.tribes[t].hideout.as_ref().unwrap().shelter_boss, None);
    }

    #[test]
    fn an_ambitious_boss_fights_for_the_road() {
        let (mut w, a, b) = world();
        let t = band(&mut w, &a[..5]);
        w.tribes[t].hideout.as_mut().unwrap().tolls = 1;
        boss(&mut w, b[9], 100.0, 100.0);
        for _ in 0..200 {
            if w.stats.bandits.boss_fights == 0 {
                boss_responses(&mut w);
            }
        }
        assert_eq!((w.stats.bandits.boss_shelters, w.stats.bandits.boss_fights), (0, 1));
        let hurt = |id: SimId| !w.sim(id).alive || w.sim(id).beaten_until > w.month;
        assert_eq!([a[0], b[9]].into_iter().filter(|&id| hurt(id)).count(), 1);
        assert_eq!(w.tribes[t].hideout.as_ref().unwrap().shelter_boss.is_some(), hurt(a[0]), "the beaten answer to the boss");
        assert_eq!(w.tribe.id, u32::MAX, "every tribe is back in its place");
    }

    #[test]
    fn only_those_who_did_well_settle_down() {
        let (mut w, a, _) = world();
        let t = band(&mut w, &a[..12]);
        w.tribes[t].hideout.as_mut().unwrap().takings = PROSPEROUS - 1.0;
        for _ in 0..100 {
            prosper(&mut w);
        }
        assert!(!would_settle(&w, t) && w.tribes[t].outcast.is_some());
        w.tribes[t].hideout.as_mut().unwrap().takings = PROSPEROUS;
        assert!(would_settle(&w, t));
        // Nobody weak enough to rule instead.
        strengthen(&mut w, &a[12..], 100.0);
        outcasts::find_open_land(&mut w, t);
        let tribe = &w.tribes[t];
        assert!(tribe.outcast.is_none() && tribe.hideout.is_none());
        assert_eq!(w.land.owner[LAIR], tribe.id);
        assert_eq!((w.stats.bandits.settled, w.stats.bandits.takeovers), (1, 0));
    }

    #[test]
    fn prosperous_bandits_take_over_a_weak_village() {
        let (mut w, a, b) = world();
        let t = band(&mut w, &a[..16]);
        w.tribes[t].hideout.as_mut().unwrap().takings = PROSPEROUS;
        for &id in &b[3..] {
            w.sim_mut(id).sits_out = true;
        }
        strengthen(&mut w, &b, 5.0);
        let (id, them) = (w.tribes[t].id, w.tribes[1].id);
        w.land.owner[LAIR] = them;
        w.tribes[1].cells.push(LAIR);
        // They leave those who paid alone.
        w.tribes[t].hideout.as_mut().unwrap().safe_tribes = vec![(them, w.month + 9)];
        assert_ne!(easy_prey(&w, t), Some(1));
        w.tribes[t].hideout.as_mut().unwrap().safe_tribes.clear();
        assert_eq!(easy_prey(&w, t), Some(1));
        take_over(&mut w, t, 1, a[0]);
        assert_eq!((w.stats.bandits.takeovers, w.stats.bandits.settled), (1, 0));
        assert!(w.tribes[t].outcast.is_none() && w.tribes[t].hideout.is_none());
        assert_eq!(w.tribes[t].chief, Some(a[0]), "the bandit leader rules");
        assert_eq!(w.tribes[t].chief_since, w.month);
        assert!(w.reigns.iter().any(|r| (r.0, r.1) == (id, a[0])));
        assert_eq!(w.tribe.id, u32::MAX, "every tribe is back in its place");
        assert_eq!(w.land.owner[THERE], id);
        assert!(b.iter().filter(|&&m| w.sim(m).alive).all(|m| w.tribes[t].members.contains(m)));
        assert!(w.chronicle.iter().any(|e| e.rank == 3 && e.text.contains("made themselves their rulers")));
    }

    #[test]
    fn what_a_seized_seat_had_isnt_the_leaders_own() {
        let (mut w, a, b) = world();
        (w.cfg.privy, w.cfg.hierarchy) = (true, true);
        let t = band(&mut w, &a[..16]);
        for &id in &b[3..] {
            w.sim_mut(id).sits_out = true;
        }
        strengthen(&mut w, &b, 5.0);
        // The leader has 5 coins, and the ruler of the village 7 and the seat's 50.
        (w.sim_mut(a[0]).coin, w.sim_mut(b[0]).coin) = (5.0, 7.0);
        w.activate(1);
        politics::install_chief(&mut w, b[0]);
        w.sim_mut(b[0]).coin += 50.0;
        w.activate(1);
        take_over(&mut w, t, 1, a[0]);
        assert_eq!(w.tribes[t].chief, Some(a[0]));
        assert!(w.sim(a[0]).coin >= 55.0 && w.vaults.is_empty());
        assert_eq!(w.purses[&a[0]], 5.0, "only what they came with");
        w.activate(t);
        politics::end_reign(&mut w);
        assert!(w.sim(a[0]).coin == 5.0 && w.vaults[&w.tribe.id].coin >= 50.0);
    }

    #[test]
    fn children_alone_keep_no_hideout() {
        let (mut w, a, _) = world();
        let t = band(&mut w, &a[..3]);
        for &id in &a[..3] {
            w.sim_mut(id).age = 60;
        }
        upkeep(&mut w, &[]);
        assert!(w.tribes[t].hideout.is_none());
    }

    #[test]
    fn a_boss_who_is_gone_is_not_paid() {
        let (mut w, a, b) = world();
        let t = band(&mut w, &a[..5]);
        boss(&mut w, b[9], 0.0, 0.0);
        w.tribes[t].hideout.as_mut().unwrap().shelter_boss = Some(0);
        w.crews[0].ended = Some(w.month);
        let store = w.sim(b[9]).store;
        share_out(&mut w, t, 10.0);
        assert_eq!((w.crews[0].dues, w.sim(b[9]).store, w.stats.bandits.boss_cut), (0.0, store, 0.0));
    }

    #[test]
    fn a_sheltering_boss_has_a_share_of_coin_paid_for_safe_passage() {
        let (mut w, a, b) = world();
        let t = band(&mut w, &a[..5]);
        boss(&mut w, b[9], 0.0, 0.0);
        w.tribes[t].hideout.as_mut().unwrap().shelter_boss = Some(0);
        pay_band(&mut w, Holder::Person(a[0]), t, a[0], 10.0);
        assert_eq!((w.sim(a[0]).coin, w.sim(b[9]).coin, w.crews[0].dues), (8.0, 2.0, 2.0));
        assert_eq!((w.stats.guilds.coin_traded, w.tribes[t].hideout.as_ref().unwrap().takings), (10.0, 10.0));
    }

    #[test]
    fn a_boss_still_in_reach_goes_on_sheltering() {
        let (mut w, a, b) = world();
        let t = band(&mut w, &a[..5]);
        boss(&mut w, b[9], 0.0, 0.0);
        w.tribes[t].hideout.as_mut().unwrap().shelter_boss = Some(0);
        hide(&mut w, t, LAIR + 1);
        assert_eq!(w.tribes[t].hideout.as_ref().unwrap().shelter_boss, Some(0));
        hide(&mut w, t, 63);
        assert_eq!(w.tribes[t].hideout.as_ref().unwrap().shelter_boss, None);
    }

    #[test]
    fn nobody_takes_a_spouse_from_office_or_a_herder_from_the_herd() {
        let (mut w, a, _) = world();
        let (x, y) = (a[0], a[1]);
        for id in [x, y] {
            (w.sim_mut(id).store, w.sim_mut(id).starvation) = (0.0, 0.9);
        }
        w.sim_mut(x).partner = Some(y);
        w.sim_mut(y).partner = Some(x);
        let willing = |w: &World| desperate(w, 0, true, x).is_some();
        assert!(willing(&w));
        w.sim_mut(y).role = Some(Role::Smith);
        assert!(!willing(&w));
        w.sim_mut(y).role = None;
        w.tribes[0].chief = Some(y);
        assert!(!willing(&w));
        w.tribes[0].chief = None;
        w.sim_mut(y).herd = [3.0, 0.0, 0.0];
        assert!(!willing(&w), "herders are not destitute");
    }

    #[test]
    fn a_band_that_takes_in_another_camps_at_its_hideout() {
        let (mut w, a, _) = world();
        let x = band(&mut w, &a[..3]);
        w.tribes[x].hideout.as_mut().unwrap().shelter_boss = Some(0);
        let y = outcasts::new_band(&mut w, 0);
        for &id in &a[3..8] {
            intertribal::move_household(&mut w, 0, y, &[id], a[3]);
            w.sim_mut(id).camp = 40;
        }
        merged(&mut w, x, y);
        let h = w.tribes[y].hideout.as_ref().unwrap();
        assert_eq!((h.cell, h.shelter_boss), (LAIR, Some(0)));
        assert!(a[3..8].iter().all(|&m| w.sim(m).camp == LAIR));
    }

    #[test]
    fn a_band_whose_road_is_dead_gives_it_up() {
        let (mut w, a, _) = world();
        let t = band(&mut w, &a[..4]);
        upkeep(&mut w, &[]);
        assert!(w.tribes[t].hideout.is_some());
        w.land.road.fill(0.0);
        upkeep(&mut w, &[]);
        assert!(w.tribes[t].hideout.is_none());
        // Two bands that fall in together share a hideout.
        let (mut w, a, _) = world();
        let x = band(&mut w, &a[..4]);
        w.tribes[x].hideout.as_mut().unwrap().takings = 3.0;
        let y = outcasts::new_band(&mut w, 0);
        merged(&mut w, x, y);
        assert!(w.tribes[x].hideout.is_none());
        assert_eq!(w.tribes[y].hideout.as_ref().map(|h| (h.cell, h.takings)), Some((LAIR, 3.0)));
    }

    #[test]
    fn farmers_have_bandits_and_foragers_hardly_any() {
        let run = |years, farming_tribes, bandits| {
            let mut w = World::new(Config { years, farming_tribes, bandits, ..Config::flat() }, 1);
            w.run();
            w
        };
        let farmers = run(75, 4, true);
        let foragers = run(75, 0, true);
        let (x, y) = (&farmers.stats.bandits, &foragers.stats.bandits);
        assert!(x.bands_formed >= 3 && x.tolls_paid + x.ambushes > 3, "{x:?}");
        assert!(y.bandit_months * 20 < x.bandit_months, "{y:?}");
        // Switched off, there is trade and nobody to fear. (A toll can make a journey not worth it.)
        let mut calm = World::new(Config { years: 40, farming_tribes: 4, bandits: false, tolls: false, ..Config::flat() }, 1);
        calm.run();
        assert_eq!(calm.stats.bandits, Tally::default());
        assert!(calm.stats.trade.trips > 0 && calm.stats.trade.halted == 0 && calm.land.risk.iter().all(|&r| r == 0.0));
    }
}
