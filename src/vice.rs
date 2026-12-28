//! Vices, and those who live off them: games for stakes, and company for sale.
//!
//! Where enough people live together, in a village, at a market, or in the season
//! when everybody gathers, some play for food and coin. Most lose nothing they
//! need. But a game is hard to leave alone, the more so the oftener someone has
//! played (`Sim::habit`), and those who can't leave it stake the seed for their
//! fields, then play on what they don't have (`Marker`). Whoever is owed for long
//! has the debtor beaten, or bound to work it off (see `bondage`). Some cheat, and
//! are caught at it.
//!
//! Where people have come as far as coins (`has_company`), grown people who have nothing may sell their company to those
//! who have something to spare. It feeds them. It also costs them their good name
//! where custom is harsh, passes sickness on, brings them children whose father
//! nobody can name, and now and then a beating.
//!
//! A gang boss, or anyone grasping enough with something put by, may keep a
//! **gaming house**, and have a share of every stake. Company is sold where people
//! drink: a **tavern** (see `taverns`) is a brothel as well, from when there are
//! coins. Its keeper has much of what is paid there, and it is safer to work in
//! than the lane. They may also buy slaves and make them work there, for nothing;
//! those hate the keeper for it, and run when they can. A chief of harsh customs has
//! houses shut and fines their keepers; elsewhere the chief takes a share. A keeper
//! need not take that lying down (see `recourse`).
//!
//! Nobody under eighteen has any part in that trade, on either side of it (`of_age`).
//!
//! Everything here draws from `World::vice_rng`, but for trials, fights, sickness
//! and births.

use crate::belief;
use crate::bondage;
use crate::bosses;
use crate::brewing;
use crate::camp::{self, NO_CAMP};
use crate::crime;
use crate::culture;
use crate::disease;
use crate::genes::Trait;
use crate::guilds;
use crate::kidnap;
use crate::life;
use crate::marriage;
use crate::maths;
use crate::money;
use crate::nobility;
use crate::recourse;
use crate::sim::{Sim, SimId, ages};
use crate::social;
use crate::specialists;
use crate::tabs;
use crate::taverns;
use crate::trade;
use crate::urban::{self, Tier};
use crate::violence::{self, Cause, Grudge};
use crate::world::{ChronicleKind, World, people, person};
use crate::worth;
use rand::Rng;
use rand::seq::SliceRandom;
use std::collections::BTreeMap;

/// Fewest grown people in one place for any of this, when everybody has gathered.
const CROWD: usize = 12;

// ---- Games ----

/// Monthly chance that someone of no ambition who has never played does, what
/// ambition adds, what a gaming house does, and what a habit adds.
const PLAY: f32 = 0.02;
const PLAY_AMBITION: f32 = 0.05;
const TEMPTED: f32 = 1.5;
/// The same for a tavern in the place, for games and for company.
const OVER_BEER: f32 = 1.25;
const CANT_STOP: f32 = 0.5;
/// Food and coin that people keep out of a game, unless they can't stop.
const KEEP: f32 = 3.0;
/// The same for every young child.
const KEEP_A_CHILD: f32 = 1.0;
/// Most anyone stakes in a month, the share of what they could that they do, and
/// what a habit adds.
const MOST_STAKED: f32 = 8.0;
const STAKES: f32 = 0.05;
const HIGH_STAKES: f32 = 0.6;
/// Stakes that aren't worth sitting down for.
const LEAST_STAKE: f32 = 0.03;
/// How much winning and losing make a habit of it, and the share left after a month.
const WON: f32 = 0.08;
const LOST: f32 = 0.05;
/// How much faster the restless get into it, for each point their ambition is above
/// their respect for tradition, and the most.
const RESTLESS: f32 = 0.05;
const MOST_RESTLESS: f32 = 4.0;
const HABIT_FADES: f32 = 0.96;
/// Habit from which someone plays on what they don't have, for how much at a time,
/// and most they can owe.
const HOOKED: f32 = 0.4;
const ON_CREDIT: f32 = 0.5;
const MOST_OWED: f32 = 4.0;
/// What each point of a better mind is worth, and what cheating is.
const SKILL: f32 = 0.002;
const LOADED: f32 = 0.25;
/// Chance that the most grasping cheat, that it is noticed, what a clever opponent
/// adds, and what it does to a name.
const CHEATS: f32 = 0.25;
const NOTICED: f32 = 0.1;
const SHARP: f32 = 0.25;
pub(crate) const DISGRACE: f32 = 0.1;
pub(crate) const CHEATED: f32 = 0.4;
/// Months until whoever is owed does something about it, the debt someone is bound
/// for, and the monthly chance that they are beaten for a smaller one.
const PATIENCE: u32 = 6;
const BINDS: f32 = 1.5;
const BEATS: f64 = 0.15;
/// Share of a debt that is let go for a beating.
const LET_OFF: f32 = 0.3;
/// Losses worth telling of.
const RUIN: f32 = 4.0;
/// What someone who lost everything has left, at most.
const BROKE: f32 = 0.5;

// ---- Company ----

/// Age from which anyone has any part in it. Ages count from conception.
const OF_AGE: u32 = 18 * 12 + ages::BIRTH;
const TOO_OLD: u32 = 45 * 12;
/// Monthly chance that someone with nothing to eat and nothing to lose takes it up,
/// how much of that is left for a man, and how much harsh custom puts them off.
const TAKES_UP: f32 = 0.3;
const MEN: f32 = 0.25;
/// Goods that are next to nothing, and how far having no more drives someone to it
/// who isn't hungry yet.
const DESTITUTE: f32 = 0.3;
const POOR: f32 = 0.1;
const ASHAMED: f32 = 0.6;
/// Reserves and goods with which they give it up, and the monthly chance.
const COMFORTABLE: f32 = -0.5;
const PUT_BY: f32 = 1.5;
const GIVES_UP: f64 = 0.15;
/// What is paid each time, how often the keenest pay it in a month, how much of
/// that is left for the married, and what they must have besides.
const FEE: f32 = 0.25;
const KEEN: f32 = 0.5;
const MARRIED: f32 = 0.35;
const SPARE: f32 = 1.5;
/// Most people someone sees in a month, and the share of their other work they do.
const MOST_SEEN: usize = 5;
pub const COMPANY_LABOUR: f32 = 0.7;
/// Chance that a sickness passes, that a husband or wife finds out, and that a
/// month of it leads to a child, next to a marriage.
const CATCHES: f64 = 0.3;
const FOUND_OUT: f64 = 0.04;
const JEALOUS: f32 = 0.35;
const CAREFUL: f32 = 0.35;
/// Chance that they are beaten, on their own and in a house.
const BRUTES: f32 = 0.012;
const IN_A_HOUSE: f32 = 0.2;
/// The worst it does to someone's name, where custom is harshest, and the monthly
/// chance there of being whipped for it.
const STIGMA: f32 = 0.3;
const WHIPPED: f32 = 0.04;

// ---- Houses ----

/// Monthly chance that someone opens one for games, the players it takes, and what a
/// keeper must have if they lead no gang.
const OPENS: f64 = 0.04;
const PLAYERS: usize = 4;
const STAKE: f32 = 3.0;
/// A house's share of a stake, its share of what is paid to someone free, and how
/// much more the least generous keep.
const RAKE: f32 = 0.1;
const CUT: f32 = 0.3;
const GRASPING: f32 = 0.3;
/// Monthly chance that a keeper with followers makes a gang of them.
const DOORMEN: f64 = 0.05;
/// Months without business after which a house shuts.
const DEAD: u32 = 12;
/// Most slaves a house has, the monthly chance that its keeper looks for one to
/// buy, and that one they own already is put to work there.
const MOST_BOUND: usize = 4;
const BUYS: f64 = 0.25;
const PUT_TO_IT: f64 = 0.25;
/// Grudge that someone made to do it bears the keeper, each month it goes on.
const HATED: f32 = 0.08;
/// Custom from which a chief has houses shut, the monthly chance at the harshest,
/// how much of it a gang's muscle leaves, and the share of what the keeper has that
/// it costs them. Elsewhere the chief's share of what a house takes.
const STRICT: f32 = 0.5;
const SHUTS: f32 = 0.06;
const MUSCLE: f32 = 0.5;
/// The same for a tavern where people only drink, and for one that sells company.
const TOLERATED: f32 = 0.2;
const FROWNED_ON: f32 = 0.4;
pub(crate) const FINE: f32 = 0.4;
const DUTY: f32 = 0.1;

/// What someone owes from a game, to whom and since when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marker {
    pub to: SimId,
    pub owed: f32,
    pub since: u32,
}

/// What a house is kept for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trade {
    Gaming,
    /// A tavern, where people drink (see `taverns`) and, once there are coins, pay for
    /// company.
    Tavern,
}

/// A house where people play, or drink and pay for company.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct House {
    pub trade: Trade,
    pub keeper: SimId,
    pub tribe: u32,
    pub cell: usize,
    pub opened: u32,
    pub closed: Option<u32>,
    /// What it has made its keeper, in months of food, and when it last had business.
    pub takings: f32,
    pub last: u32,
}

/// What came of it, over a run. Sums are in months of food.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub games: u32,
    pub staked: f32,
    /// Cheats who were caught, people who lost everything, and debts for which
    /// someone was beaten or bound.
    pub cheats: u32,
    pub ruined: u32,
    pub beaten: u32,
    pub bound: u32,
    /// People who took to selling their company, the visits paid to anyone who does
    /// and what they brought in, and to whom it went.
    pub took_up: u32,
    pub visits: u32,
    pub paid: f32,
    pub kept_by_houses: f32,
    /// Slaves a keeper bought for it or put to it, children born of it, times it
    /// passed a sickness on, times someone was hurt by a client, and whippings.
    pub bought: u32,
    pub put_to_it: u32,
    pub children: u32,
    pub infected: u32,
    pub hurt: u32,
    pub whipped: u32,
    pub found_out: u32,
    /// Houses opened and shut by a chief, by `Trade`, and what chiefs had of them.
    pub opened: [u32; 2],
    pub shut: [u32; 2],
    pub duties: f32,
}

fn gambles(world: &World) -> bool {
    world.cfg.gambling && world.cfg.crime
}

fn sells(world: &World) -> bool {
    world.cfg.prostitution && world.cfg.crime
}

/// Whether the active tribe has come far enough for company to be for sale: it goes
/// with coin, and somebody who knows what one is worth.
pub fn has_company(world: &World) -> bool {
    sells(world) && guilds::tribe_has_coinage(world, &world.tribe)
}

/// Whether someone is old enough to have any part in the trade in company.
pub fn of_age(s: &Sim) -> bool {
    s.age >= OF_AGE
}

/// The house of this kind that someone keeps.
pub fn keeps(world: &World, id: SimId, trade: Trade) -> Option<usize> {
    world.houses.iter().position(|h| h.closed.is_none() && h.keeper == id && h.trade == trade)
}

/// Whether someone keeps a house of any kind.
pub(crate) fn keeps_a_house(world: &World, id: SimId) -> bool {
    world.houses.iter().any(|h| h.closed.is_none() && h.keeper == id)
}

/// Whether someone keeps a tavern where company is for sale, in any tribe.
pub fn keeps_brothel(world: &World, id: SimId) -> bool {
    sells(world) && keeps(world, id, Trade::Tavern).is_some_and(|h| !recourse::mended(world, h)) && guilds::reckons_in_coin(world, id)
}

/// How many such houses there are.
pub fn kept(world: &World, trade: Trade) -> u32 {
    world.houses.iter().filter(|h| h.closed.is_none() && h.trade == trade).count() as u32
}

pub(crate) fn house_at(world: &World, cell: usize, trade: Trade) -> Option<usize> {
    world.houses.iter().position(|h| h.closed.is_none() && h.trade == trade && h.cell == cell && h.tribe == world.tribe.id)
}

/// A month of it in the active tribe.
pub fn month(world: &mut World) {
    if !gambles(world) && !sells(world) && !brewing::on(world) {
        return;
    }
    let mut adults: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
    adults.sort_unstable();
    settle(world, &adults);
    let places = places(world, &adults);
    if brewing::on(world) {
        brewing::month(world, &adults);
        tabs::month(world, &adults);
        for (&cell, there) in &places {
            taverns::evenings(world, &adults, cell, there);
        }
    }
    if gambles(world) {
        collect(world, &adults);
        for (&cell, there) in &places {
            play(world, &adults, cell, there);
        }
    }
    if has_company(world) {
        for (&cell, there) in &places {
            company(world, &adults, cell, there);
        }
    }
    guard(world, &adults);
    watch_over(world);
}

/// Where people live close together, and who is there and about.
fn places(world: &World, adults: &[SimId]) -> BTreeMap<usize, Vec<SimId>> {
    let mut at: BTreeMap<usize, Vec<SimId>> = BTreeMap::new();
    if world.tribe.outcast.is_some() {
        return at;
    }
    for &id in adults {
        let s = world.sim(id);
        if s.camp != NO_CAMP && !s.sits_out && !kidnap::held(world, id) {
            at.entry(s.camp).or_default().push(id);
        }
    }
    let gathered = world.cfg.camps && camp::gathered(world);
    at.retain(|&c, there| urban::tier(world, c) >= Tier::Village || trade::on(world) && trade::is_market(world, c) || gathered && there.len() >= CROWD);
    at
}

/// Habits fade, and those who can no longer live by their company stop: they have
/// married, been bound or freed, or grown old. A slave does only as long as their
/// holder keeps a tavern.
fn settle(world: &mut World, adults: &[SimId]) {
    let open = has_company(world);
    for &id in adults {
        let s = world.sim(id);
        if s.habit > 0.0 {
            world.holdings_mut(id).habit *= HABIT_FADES;
        }
        taverns::sober_up(world, id);
        let s = world.sim(id);
        if !s.sells_company {
            continue;
        }
        let made_to = s.bond.is_some_and(|b| bondage::is_slave(s) && keeps(world, b.holder, Trade::Tavern).is_some_and(|h| !recourse::mended(world, h)));
        let may = s.bond.is_none() && !s.is_bound(world.month) || made_to;
        if !open || !may || !could_sell(world, s) {
            world.holdings_mut(id).sells_company = false;
        }
    }
}

/// Of age, unmarried and not with child or ill.
fn could_sell(world: &World, s: &Sim) -> bool {
    s.alive && of_age(s) && s.age < TOO_OLD && s.partner.is_none() && s.concubine_of.is_none() && world.tribe.outcast.is_none() && world.cfg.prostitution
}

// ---- Games ----

/// What someone would put into a game: what they have beyond their needs, or all of
/// it if they can't stop.
fn at_stake(world: &World, id: SimId) -> f32 {
    let s = world.sim(id);
    let young = s.children.iter().filter(|&&c| world.sim(c).alive && world.sim(c).is_born() && world.sim(c).age < ages::FORAGING).count();
    (crime::wealth(world, id) - (KEEP + KEEP_A_CHILD * young as f32) * (1.0 - s.habit)).max(0.0)
}

/// How much of that someone would put on a game.
fn would_stake(world: &World, id: SimId) -> f32 {
    let (own, habit) = (at_stake(world, id), world.sim(id).habit);
    let own = if own < ON_CREDIT && habit >= HOOKED { ON_CREDIT / STAKES } else { own };
    own.min(MOST_STAKED) * (STAKES + HIGH_STAKES * habit)
}

/// Those in one place who feel like it sit down in pairs.
fn play(world: &mut World, adults: &[SimId], cell: usize, there: &[SimId]) {
    let house = house_at(world, cell, Trade::Gaming);
    let tavern = if house_at(world, cell, Trade::Tavern).is_some() { OVER_BEER } else { 1.0 };
    let mut players: Vec<SimId> = Vec::new();
    for &id in there {
        let s = world.sim(id);
        if !s.alive || s.is_bound(world.month) || house.is_some_and(|h| world.houses[h].keeper == id) {
            continue;
        }
        if crate::living::is(world, id) { continue; }
        let fancy = (PLAY + PLAY_AMBITION * s.t(Trait::Ambition) / 100.0) * tavern * if house.is_some() { TEMPTED } else { 1.0 } + CANT_STOP * s.habit;
        let credit = s.habit >= HOOKED && s.marker.is_none_or(|m| m.owed < MOST_OWED);
        if (at_stake(world, id) * STAKES >= LEAST_STAKE || credit) && world.vice_rng.gen_bool(fancy.clamp(0.0, 1.0) as f64) {
            players.push(id);
        }
    }
    players.shuffle(&mut world.vice_rng);
    for pair in players.as_chunks::<2>().0 {
        if pair.iter().all(|&p| world.sim(p).alive) {
            game(world, adults, [pair[0], pair[1]], house);
        }
    }
    if house.is_none() && players.len() >= PLAYERS {
        open(world, cell, there);
    }
}

pub(crate) fn player(world: &World, id: SimId) -> Option<SimId> {
    let cell = world.sim(id).camp;
    let house = house_at(world, cell, Trade::Gaming);
    let ready = |x| {
        let s = world.sim(x);
        s.alive && of_age(s) && s.camp == cell && !s.is_bound(world.month) && !s.sits_out
            && house.is_none_or(|h| world.houses[h].keeper != x) && would_stake(world, x) >= LEAST_STAKE
    };
    if !gambles(world) || !ready(id) { return None; }
    world.tribe.members.iter().copied().find(|&x| x != id && ready(x))
}

/// Two people play a month's evenings for a stake.
pub(crate) fn game(world: &mut World, adults: &[SimId], [a, b]: [SimId; 2], house: Option<usize>) {
    let stake = would_stake(world, a).min(would_stake(world, b));
    if stake < LEAST_STAKE {
        return;
    }
    let mind = |id: SimId| world.sim(id).t(Trait::Intelligence);
    let mut odds = 0.5 + SKILL * (mind(a) - mind(b));
    for (cheat, other, edge) in [(a, b, LOADED), (b, a, -LOADED)] {
        if crate::living::is(world, cheat) { continue; }
        let grasping = crime::greed(world.sim(cheat)) / crime::GREED;
        if !world.vice_rng.gen_bool((CHEATS * grasping).clamp(0.0, 1.0) as f64) {
            continue;
        }
        let notices = NOTICED + SHARP * world.sim(other).t(Trait::Intelligence) / 100.0 + if house.is_some() { NOTICED } else { 0.0 };
        if world.vice_rng.gen_bool(notices.clamp(0.0, 1.0) as f64) {
            world.stats.vice.cheats += 1;
            let s = world.sim_mut(cheat);
            s.infamy += DISGRACE * (1.0 - s.infamy);
            violence::resent(world, other, cheat, CHEATED, Cause::Cheated);
            if !crate::living::is(world, other) && !world.sim(other).sits_out && !social::close_kin(world.sim(other), world.sim(cheat)) {
                let grudge = Grudge { against: cheat, weight: CHEATED, cause: Cause::Cheated, feud: None };
                violence::attack(world, other, cheat, grudge, adults, adults, true);
            }
            return;
        }
        odds += edge;
    }
    let (winner, loser) = if world.vice_rng.gen_bool(odds.clamp(0.02, 0.98) as f64) { (a, b) } else { (b, a) };
    let paid = money::in_coin_only(world, |w| crime::pay(w, loser, winner, stake));
    let short = stake - paid;
    if short > LEAST_STAKE {
        owe(world, loser, winner, short);
    }
    let tally = &mut world.stats.vice;
    tally.games += 1;
    tally.staked += stake;
    for (id, more) in [(winner, WON), (loser, LOST)] {
        let s = world.sim_mut(id);
        let restless = (1.0 + RESTLESS * (s.t(Trait::Ambition) - s.t(Trait::Tradition))).clamp(0.3, MOST_RESTLESS);
        s.habit += more * restless * (1.0 - s.habit);
    }
    if let Some(h) = house {
        let keeper = world.houses[h].keeper;
        let rake = money::in_coin_only(world, |w| crime::pay(w, winner, keeper, RAKE * paid));
        earned(world, h, rake);
    }
    let left = crime::wealth(world, loser);
    let broke = paid >= 1.0 && left < BROKE;
    world.stats.vice.ruined += broke as u32;
    if paid >= RUIN || broke && paid >= 0.5 * RUIN {
        let end = if broke { ", and had nothing left" } else { "" };
        let text = format!("{} lost {paid:.0} months of food to {} at a game{end}", person(loser), person(winner));
        world.chronicle(ChronicleKind::Blood, broke as u8, world.tribe.id, text);
    }
}

/// Someone owes what they couldn't pay. They owe only one person at a time: what
/// they lose on credit to anyone else is a promise nobody keeps.
fn owe(world: &mut World, loser: SimId, winner: SimId, sum: f32) {
    let month = world.month;
    match &mut world.holdings_mut(loser).marker {
        Some(m) if m.to == winner => m.owed += sum,
        Some(_) => {}
        none => *none = Some(Marker { to: winner, owed: sum, since: month }),
    }
}

/// Those who owe from a game pay what they can. Someone owed for long has them
/// bound to work it off, or beaten.
fn collect(world: &mut World, adults: &[SimId]) {
    for &id in adults {
        let Some(mut m) = world.sim(id).marker.filter(|_| world.sim(id).alive) else { continue };
        if !world.sim(m.to).alive || adults.binary_search(&m.to).is_err() {
            world.holdings_mut(id).marker = None;
            continue;
        }
        let could = (0.5 * crime::wealth(world, id)).min(m.owed);
        if could > 0.0 {
            m.owed -= money::in_coin_only(world, |w| crime::pay(w, id, m.to, could));
        }
        world.holdings_mut(id).marker = (m.owed > LEAST_STAKE).then_some(m);
        if crate::living::is(world, m.to) || m.owed <= LEAST_STAKE || world.month - m.since < PATIENCE || world.sim(m.to).sits_out || world.sim(m.to).is_bound(world.month) {
            continue;
        }
        let bindable = world.cfg.bondage && m.owed >= BINDS && bondage::could_be_bound(world, id) && bondage::could_hold(world, m.to) && !bondage::family(world, id, m.to);
        if bindable && !nobility::lets_off(world) {
            world.holdings_mut(id).marker = None;
            if bondage::bind(world, id, m.to, bondage::Kind::Debt, m.owed) {
                world.stats.vice.bound += 1;
                let text = format!("{} had gambled away more than they had, and was bound to {} to work it off", person(id), person(m.to));
                world.chronicle(ChronicleKind::Blood, 1, world.tribe.id, text);
            }
        } else if world.vice_rng.gen_bool(BEATS) && camp::within_reach(world, id, m.to) && !social::close_kin(world.sim(id), world.sim(m.to)) {
            world.stats.vice.beaten += 1;
            m.owed *= 1.0 - LET_OFF;
            world.holdings_mut(id).marker = Some(m);
            let grudge = Grudge { against: id, weight: CHEATED, cause: Cause::Cheated, feud: None };
            violence::attack(world, m.to, id, grudge, adults, adults, true);
        }
    }
}

// ---- Company ----

/// A month of it in one place: who takes it up and gives it up, whom a keeper buys,
/// and who pays.
fn company(world: &mut World, adults: &[SimId], cell: usize, there: &[SimId]) {
    let inn = house_at(world, cell, Trade::Tavern);
    // A house that has given up company leaves it to the lane.
    let house = inn.filter(|&h| !recourse::mended(world, h));
    let harsh = world.tribe.customs[culture::HARSHNESS];
    for &id in there {
        let s = world.sim(id);
        if crate::living::is(world, id) || !s.alive || s.bond.is_some() || s.is_bound(world.month) || world.tribe.chief == Some(id) {
            continue;
        }
        let has = crime::wealth(world, id);
        if s.sells_company {
            if s.starvation <= COMFORTABLE && has >= PUT_BY && world.vice_rng.gen_bool(GIVES_UP) {
                world.holdings_mut(id).sells_company = false;
            }
            continue;
        }
        if !could_sell(world, s) || has >= 1.0 || specialists::is_priest(s) || s.is_grieving(world.month) {
            continue;
        }
        let want = (s.starvation.max(0.0) + 0.3 * s.debt + if has < DESTITUTE && s.starvation > COMFORTABLE { POOR } else { 0.0 }).min(1.0);
        let chance = TAKES_UP * want * (1.0 - ASHAMED * harsh) * if s.is_female() { 1.0 } else { MEN };
        if chance > 0.0 && world.vice_rng.gen_bool(chance as f64) {
            world.holdings_mut(id).sells_company = true;
            world.stats.vice.took_up += 1;
        }
    }
    if let Some(h) = house {
        stock(world, adults, h);
    }
    // Those who live by it go on while they are ill, and pass it on.
    let about = |id: SimId| world.sim(id).camp == cell && (there.contains(&id) || world.sim(id).sick.is_some());
    let workers: Vec<SimId> =
        adults.iter().copied().filter(|&id| world.sim(id).sells_company && (!crate::living::is(world, id) || bondage::is_slave(world.sim(id))) && world.sim(id).alive && about(id) && world.month >= world.sim(id).beaten_until && !kidnap::held(world, id)).collect();
    let mut seen: Vec<Vec<SimId>> = vec![Vec::new(); workers.len()];
    let tavern = if inn.is_some() { OVER_BEER } else { 1.0 };
    for &client in there {
        let s = world.sim(client);
        if crate::living::is(world, client) || !s.alive || !of_age(s) || s.sells_company || s.is_bound(world.month) || crime::wealth(world, client) < SPARE {
            continue;
        }
        let keen = KEEN * tavern * s.t(Trait::Libido) / 100.0 * if s.partner.is_some() { MARRIED } else { 1.0 };
        if workers.is_empty() || !world.vice_rng.gen_bool(keen.clamp(0.0, 1.0) as f64) {
            continue;
        }
        let (female, s) = (world.sim(client).is_female(), world.sim(client));
        let open = |&k: &usize| {
            let w = world.sim(workers[k]);
            w.alive && w.is_female() != female && seen[k].len() < MOST_SEEN && !social::close_kin(s, w) && w.father != Some(client) && s.father != Some(w.id)
        };
        let open: Vec<usize> = (0..workers.len()).filter(open).collect();
        if open.is_empty() {
            continue;
        }
        let k = open[maths::pick(&mut world.vice_rng, open.len())];
        seen[k].push(client);
        visit(world, adults, client, workers[k], house);
    }
    for (&id, clients) in workers.iter().zip(&seen) {
        after(world, id, clients, harsh);
    }
}

/// Someone pays for company.
fn visit(world: &mut World, adults: &[SimId], client: SimId, worker: SimId, house: Option<usize>) {
    let bound = world.sim(worker).bond.is_some();
    let paid = if let Some(h) = house {
        let keeper = world.houses[h].keeper;
        let Some(paid) = money::in_coin_only(world, |w| worth::pay(w, client, keeper, FEE)) else { return };
        // Whoever is owned gets nothing for it but their keep.
        let share = if bound { 0.0 } else { 1.0 - CUT - GRASPING * (1.0 - world.sim(keeper).t(Trait::Generosity) / 100.0) };
        let theirs = if share > 0.0 && keeper != worker { money::in_coin_only(world, |w| worth::pay_off(w, keeper, worker, share * paid, None)) } else { 0.0 };
        earned(world, h, paid - theirs);
        world.stats.vice.kept_by_houses += paid - theirs;
        paid
    } else {
        let Some(paid) = money::in_coin_only(world, |w| worth::pay(w, client, worker, FEE)) else { return };
        paid
    };
    world.stats.vice.visits += 1;
    world.stats.vice.paid += paid;
    if world.cfg.disease {
        for (from, to) in [(client, worker), (worker, client)] {
            let Some(strain) = world.sim(from).sick.filter(|_| world.sim(from).alive) else { continue };
            if world.vice_rng.gen_bool(CATCHES) && disease::infect(world, to, world.tribe.id, strain as usize) {
                world.stats.vice.infected += 1;
            }
        }
    }
    for p in marriage::spouses(world.sim(client)) {
        if world.sim(p).alive && camp::same(world, p, client) && world.vice_rng.gen_bool(FOUND_OUT) {
            world.stats.vice.found_out += 1;
            // Kin forgive each other much, and husbands and wives count as such.
            violence::resent(world, p, client, JEALOUS, Cause::Betrayed);
        }
    }
    let ferocity = world.tribe.customs[culture::FEROCITY];
    let brute = BRUTES * (0.5 + ferocity) * if house.is_some() { IN_A_HOUSE } else { 1.0 };
    if world.sim(client).alive && world.sim(worker).alive && world.vice_rng.gen_bool(brute.clamp(0.0, 1.0) as f64) {
        world.stats.vice.hurt += 1;
        world.holdings_mut(worker).beaten_until = world.month + 1 + crime::BEATEN_MONTHS;
        violence::resent(world, worker, client, CHEATED, Cause::Beaten);
        crime::answer_for(world, adults, client, worker, false);
    }
}

/// What a month of it does to someone.
fn after(world: &mut World, id: SimId, clients: &[SimId], harsh: f32) {
    if !world.sim(id).alive {
        return;
    }
    if let Some(bond) = world.sim(id).bond {
        violence::resent(world, id, bond.holder, HATED, Cause::Beaten);
    } else {
        let s = world.sim_mut(id);
        s.infamy = s.infamy.max(STIGMA * harsh);
        let strict = (harsh - STRICT).max(0.0) / (1.0 - STRICT);
        if strict > 0.0 && world.tribe.chief.is_some() && world.vice_rng.gen_bool((WHIPPED * strict).clamp(0.0, 1.0) as f64) {
            world.stats.vice.whipped += 1;
            world.holdings_mut(id).beaten_until = world.month + 1 + crime::BEATEN_MONTHS;
        }
    }
    let men: Vec<SimId> = clients.iter().copied().filter(|&c| world.sim(c).alive && !world.sim(c).is_female()).collect();
    if men.is_empty() || !world.sim(id).is_female() {
        return;
    }
    let father = men[maths::pick(&mut world.vice_rng, men.len())];
    if crate::living::is(world, id) || crate::living::is(world, father) {
        return;
    }
    let chance = CAREFUL * life::chance_by(world, id, father);
    if chance > 0.0 && world.vice_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
        life::conceive(world, id, father, false);
        world.stats.vice.children += 1;
    }
}

/// An innkeeper puts slaves of their own to work in the tavern, and buys others for it.
fn stock(world: &mut World, adults: &[SimId], h: usize) {
    let keeper = world.houses[h].keeper;
    if crate::living::is(world, keeper) { return; }
    let made = |world: &World| bondage::held_by(world, keeper).filter(|&x| world.sim(x).sells_company).count();
    let fit = |world: &World, x: SimId| {
        let s = world.sim(x);
        could_sell(world, s) && bondage::is_slave(s) && s.carrying.is_none() && !bondage::has_young(world, x)
    };
    let own: Vec<SimId> = bondage::held_by(world, keeper).filter(|&x| !world.sim(x).sells_company && fit(world, x) && camp::same(world, x, keeper)).collect();
    for x in own {
        if made(world) < MOST_BOUND && world.vice_rng.gen_bool(PUT_TO_IT) {
            world.holdings_mut(x).sells_company = true;
            world.stats.vice.put_to_it += 1;
        }
    }
    if !world.cfg.bondage || made(world) >= MOST_BOUND || !world.vice_rng.gen_bool(BUYS) {
        return;
    }
    let offered = |&x: &SimId| {
        let Some(holder) = world.sim(x).bond.map(|b| b.holder) else { return false };
        let willing = bondage::in_need(world, holder) || bondage::held_by(world, holder).count() >= 2;
        holder != keeper && willing && fit(world, x) && bondage::for_sale(world, x) && !world.sim(x).sells_company && !bondage::family(world, x, keeper) && camp::within_reach(world, keeper, x) && adults.binary_search(&holder).is_ok() && bondage::could_buy(world, keeper, bondage::going_rate(world, x))
    };
    let Some(x) = adults.iter().copied().find(offered) else { return };
    let (seller, price) = (world.sim(x).bond.expect("a slave").holder, bondage::going_rate(world, x));
    if !bondage::agrees(world, keeper, seller, price) {
        return;
    }
    bondage::settle_price(world, keeper, seller, price);
    bondage::pass_to(world, x, 0, 0, keeper);
    world.holdings_mut(x).sells_company = true;
    world.stats.vice.bought += 1;
    world.stats.bondage.sold_home += 1;
    world.stats.bondage.sale_food += price;
    let text = format!("{} sold {} to {}, who kept a tavern", person(seller), person(x), person(keeper));
    world.chronicle(ChronicleKind::Blood, 1, world.tribe.id, text);
}

// ---- Houses ----

pub(crate) fn earned(world: &mut World, h: usize, sum: f32) {
    let month = world.month;
    let house = &mut world.houses[h];
    house.takings += sum;
    house.last = month;
    if let Some(c) = bosses::gang_of(world, world.houses[h].keeper) {
        world.crews[c].takings += sum;
        bosses::busy(world, c);
    }
}

/// Someone may open a house for games where there is business for one: a gang boss
/// first, or else an innkeeper, or the richest of the grasping.
fn open(world: &mut World, cell: usize, there: &[SimId]) {
    if !world.vice_rng.gen_bool(OPENS) {
        return;
    }
    let could = |&id: &SimId| {
        let s = world.sim(id);
        let boss = bosses::gang_of(world, id).is_some();
        s.alive
            && !crate::living::is(world, id)
            && of_age(s)
            && !s.is_bound(world.month)
            && !s.sells_company
            && !specialists::is_priest(s)
            && world.tribe.chief != Some(id)
            && !world.houses.iter().any(|h| h.closed.is_none() && h.keeper == id && (h.trade == Trade::Gaming || h.cell != cell))
            && (boss || crime::greed(s) > 0.0 && crime::wealth(world, id) >= STAKE)
    };
    // A back room first of all.
    let rank = |id: SimId| (bosses::gang_of(world, id).is_some(), keeps(world, id, Trade::Tavern).is_some(), crime::wealth(world, id));
    let best = there.iter().copied().filter(could).reduce(|a, b| if rank(b) > rank(a) { b } else { a });
    let Some(keeper) = best else { return };
    let first = !world.houses.iter().any(|h| h.trade == Trade::Gaming);
    let (month, tribe) = (world.month, world.tribe.id);
    world.houses.push(House { trade: Trade::Gaming, keeper, tribe, cell, opened: month, closed: None, takings: 0.0, last: month });
    world.stats.vice.opened[Trade::Gaming as usize] += 1;
    let tail = if first { ", the first anywhere" } else { "" };
    world.chronicle(ChronicleKind::Blood, first as u8, tribe, format!("{} of the {} opened a house for games{tail}", person(keeper), people(tribe)));
}

/// Whoever keeps a house for games and has followers may want some of them at the door.
fn guard(world: &mut World, adults: &[SimId]) {
    let tribe = world.tribe.id;
    let mut keepers: Vec<SimId> = world.houses.iter().filter(|h| h.closed.is_none() && h.tribe == tribe && h.trade == Trade::Gaming).map(|h| h.keeper).collect();
    keepers.sort_unstable();
    keepers.dedup();
    for k in keepers.into_iter().filter(|k| adults.binary_search(k).is_ok()) {
        let men = bosses::could_gather(world, adults, k);
        if !men.is_empty() && world.vice_rng.gen_bool(DOORMEN) {
            bosses::gather(world, k, &men, "to look after a house for games");
        }
    }
}

/// Houses of the active tribe shut when their keeper can't go on or nobody comes. A
/// chief of strict customs shuts the others, and any other chief has a share.
pub(crate) fn watch_over(world: &mut World) {
    let tribe = world.tribe.id;
    let harsh = world.tribe.customs[culture::HARSHNESS];
    let chief = world.tribe.chief.filter(|&c| world.sim(c).alive);
    let company = has_company(world);
    for h in 0..world.houses.len() {
        let house = world.houses[h];
        if house.closed.is_some() || house.tribe != tribe {
            continue;
        }
        let k = world.sim(house.keeper);
        let there = k.alive && k.camp == house.cell && !k.is_bound(world.month) && world.tribe.members.contains(&house.keeper);
        if !there || world.month - house.last > DEAD {
            world.houses[h].closed = Some(world.month);
            recourse::forget(world, h);
            continue;
        }
        let Some(chief) = chief.filter(|&c| c != house.keeper) else { continue };
        let strict = (harsh - STRICT).max(0.0) / (1.0 - STRICT);
        // One whose faith forbids beer doesn't put up with it.
        let forbids = if house.trade == Trade::Tavern { belief::dry(world, world.sim(chief)) } else { 0.0 };
        if world.cfg.recourse {
            recourse::upkeep(world, h, strict > 0.0 || forbids > 0.0);
        }
        if strict > 0.0 || forbids > 0.0 {
            let muscle = if bosses::gang_of(world, house.keeper).is_some() { MUSCLE } else { 1.0 };
            let share = if company && !recourse::mended(world, h) { FROWNED_ON } else { TOLERATED };
            let strict = if house.trade == Trade::Tavern { forbids.max(share * strict) } else { strict };
            if world.cfg.recourse {
                recourse::month(world, h, chief, strict, forbids, muscle);
            } else if world.vice_rng.gen_bool((SHUTS * strict * muscle).clamp(0.0, 1.0) as f64) {
                world.houses[h].closed = Some(world.month);
                world.stats.vice.shut[house.trade as usize] += 1;
                let fine = FINE * crime::wealth(world, house.keeper);
                let paid = crime::pay(world, house.keeper, chief, fine);
                let s = world.sim_mut(house.keeper);
                s.infamy += DISGRACE * (1.0 - s.infamy);
                violence::resent(world, house.keeper, chief, CHEATED, Cause::Judged);
                let what = ["the house for games", "the tavern"][house.trade as usize];
                let text = format!("{} had {what} of {} shut, and took {paid:.0} months of food from them", person(chief), person(house.keeper));
                world.chronicle(ChronicleKind::Blood, 1, tribe, text);
            }
        } else {
            // Last month's business is all the chief knows of.
            let duty = DUTY * house.takings / (world.month - house.opened + 1) as f32;
            if duty > 0.0 && house.last == world.month {
                world.stats.vice.duties += crime::pay(world, house.keeper, chief, duty);
            }
        }
    }
    if world.cfg.recourse {
        recourse::appeals(world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bosses::tests::world as tribe;
    use crate::sim::Sex;

    /// A tribe where the first is grasping and nobody has anything.
    fn world(n: u32, seed: u64) -> (World, Vec<SimId>) {
        let (mut w, m) = tribe(n, 1);
        w.cfg.disease = false;
        w.vice_rng = rand::SeedableRng::seed_from_u64(seed);
        for &id in &m {
            let s = w.sim_mut(id);
            (s.store, s.patron, s.sex, s.sits_out, s.carrying) = (0.0, None, Sex::Male, false, None);
            (s.mother, s.father, s.children, s.age) = (None, None, Vec::new(), OF_AGE + 24);
        }
        // They know what a coin is.
        w.sim_mut(m[4]).knows |= crate::tech::with(&[crate::tech::Tech::Coinage]);
        (w, m)
    }

    fn food(w: &World) -> f32 {
        w.sims.iter().map(|s| s.store + s.grain - s.starvation).sum()
    }

    #[test]
    fn whoever_is_played_does_not_bind_a_debtor_for_a_game() {
        let (mut w, m) = world(6, 1);
        w.tribe.customs[culture::HIERARCHY] = 0.9;
        w.sim_mut(m[1]).store = 30.0;
        w.sim_mut(m[2]).marker = Some(Marker { to: m[1], owed: 3.0, since: 0 });
        w.month = PATIENCE;
        crate::living::play_here(&mut w, m[1]);
        collect(&mut w, &m);
        assert!(w.sim(m[2]).bond.is_none());
    }

    #[test]
    fn whoever_is_played_neither_opens_a_back_room_nor_puts_anyone_to_work_in_one() {
        let (mut w, m) = pair(1);
        let keeper = m[0];
        w.sim_mut(keeper).store = 40.0;
        assert!(bondage::bind(&mut w, m[1], keeper, bondage::Kind::Slave, 0.0));
        w.houses.push(House { trade: Trade::Tavern, keeper, tribe: w.tribe.id, cell: 0, opened: 0, closed: None, takings: 0.0, last: 0 });
        crate::living::play_here(&mut w, keeper);
        for _ in 0..300 {
            stock(&mut w, &m, 0);
            open(&mut w, 0, &m);
        }
        assert!(!w.sim(m[1]).sells_company);
        assert_eq!(w.houses.len(), 1);
    }

    #[test]
    fn whoever_is_played_neither_buys_nor_offers_company() {
        let (mut w, m) = pair(1);
        crate::living::play_here(&mut w, m[1]);
        for _ in 0..200 { company(&mut w, &m, 0, &m); }
        assert!(!w.sim(m[1]).sells_company);
        w.sim_mut(m[1]).sells_company = true;
        for i in [1, 2] {
            crate::living::play_here(&mut w, m[i]);
            for _ in 0..200 { company(&mut w, &m, 0, &m); }
            assert_eq!(w.stats.vice.visits, 0);
        }
    }

    #[test]
    fn a_game_moves_food_and_makes_a_habit() {
        let (mut w, m) = world(6, 1);
        for &id in &m[1..3] {
            w.sim_mut(id).store = 20.0;
        }
        let had = food(&w);
        for _ in 0..10 {
            game(&mut w, &m, [m[1], m[2]], None);
        }
        assert_eq!(w.stats.vice.games, 10);
        assert!((food(&w) - had).abs() < 1e-3 && w.sim(m[1]).store != 20.0);
        assert!(w.sim(m[1]).habit > 0.3 && at_stake(&w, m[1]) > crime::wealth(&w, m[1]) - KEEP, "it is harder to stop");
        settle(&mut w, &m);
        assert!(w.sim(m[1]).habit < 0.6);
    }

    #[test]
    fn whoever_cannot_stop_plays_on_credit_and_answers_for_it_with_their_freedom() {
        let mut bound = 0;
        for seed in 0..20 {
            let (mut w, m) = world(6, seed);
            w.tribe.customs[culture::HIERARCHY] = 0.9;
            (w.sim_mut(m[1]).store, w.sim_mut(m[2]).habit) = (30.0, 0.9);
            for _ in 0..12 {
                game(&mut w, &m, [m[1], m[2]], None);
            }
            let Some(mark) = w.sim(m[2]).marker else { continue };
            assert!(mark.to == m[1] && mark.owed > 0.0);
            w.sim_mut(m[2]).marker = Some(Marker { owed: 3.0, ..mark });
            (w.sim_mut(m[2]).store, w.sim_mut(m[2]).grain) = (0.0, 0.0);
            collect(&mut w, &m);
            assert!(w.sim(m[2]).bond.is_none(), "not at once");
            w.month += PATIENCE;
            collect(&mut w, &m);
            bound += w.sim(m[2]).bond.is_some_and(|b| b.holder == m[1]) as u32;
        }
        assert!(bound > 5, "{bound}");
    }

    #[test]
    fn cheats_are_caught_and_hated() {
        let mut caught = 0;
        for seed in 0..200 {
            let (mut w, m) = world(6, seed);
            (w.sim_mut(m[0]).store, w.sim_mut(m[1]).store) = (20.0, 20.0);
            game(&mut w, &m, [m[0], m[1]], None);
            if w.stats.vice.cheats > 0 {
                caught += 1;
                assert!(w.stats.vice.games == 0 && w.sim(m[0]).infamy > 0.0, "nothing is paid");
            }
        }
        assert!((5..60).contains(&caught), "{caught}");
    }

    /// A woman of the tribe with nothing, and a man with plenty.
    fn pair(seed: u64) -> (World, Vec<SimId>) {
        let (mut w, m) = world(8, seed);
        w.sim_mut(m[1]).sex = Sex::Female;
        w.sim_mut(m[1]).starvation = 1.0;
        w.sim_mut(m[2]).store = 40.0;
        w.sim_mut(m[2]).traits.set(Trait::Libido, 100.0);
        w.tribe.customs[culture::HARSHNESS] = 0.2;
        (w, m)
    }

    #[test]
    fn want_drives_grown_people_to_it_and_plenty_out_of_it() {
        let (mut w, m) = pair(1);
        for _ in 0..200 {
            if w.sim(m[1]).sells_company {
                break;
            }
            w.sim_mut(m[1]).starvation = 1.0;
            company(&mut w, &m, 0, &m);
        }
        assert!(w.sim(m[1]).sells_company && w.stats.vice.took_up == 1);
        (0..5).for_each(|_| company(&mut w, &m, 0, &m));
        assert!(w.stats.vice.visits > 0 && w.sim(m[1]).starvation < 1.0, "it feeds her");
        (w.sim_mut(m[1]).starvation, w.sim_mut(m[1]).grain) = (-0.9, 5.0);
        (0..60).for_each(|_| company(&mut w, &m, 0, &m));
        assert!(!w.sim(m[1]).sells_company, "she has enough");
    }

    #[test]
    fn company_is_only_for_sale_where_there_are_coins() {
        let (mut w, m) = pair(1);
        assert!(has_company(&w));
        w.sim_mut(m[4]).knows = 0;
        assert!(!has_company(&w));
        w.sim_mut(m[1]).sells_company = true;
        settle(&mut w, &m);
        assert!(!w.sim(m[1]).sells_company);
        w.land.tier[0] = Tier::Village;
        for _ in 0..200 {
            w.sim_mut(m[1]).starvation = 1.0;
            month(&mut w);
        }
        assert!(w.stats.vice.took_up == 0);
    }

    #[test]
    fn a_tavern_keeper_is_the_first_to_open_a_back_room() {
        let (mut w, m) = world(14, 3);
        m.iter().for_each(|&x| w.sim_mut(x).store = 5.0);
        for x in [m[5], m[6]] {
            w.sim_mut(x).traits.set(Trait::Ambition, 95.0);
            w.sim_mut(x).traits.set(Trait::Generosity, 5.0);
        }
        w.sim_mut(m[5]).store = 9.0;
        w.sim_mut(m[0]).store = 0.0;
        w.houses.push(House { trade: Trade::Tavern, keeper: m[6], tribe: w.tribe.id, cell: 0, opened: 0, closed: None, takings: 0.0, last: 0 });
        while w.houses.len() == 1 {
            open(&mut w, 0, &m);
        }
        assert_eq!((w.houses[1].keeper, w.houses[1].trade), (m[6], Trade::Gaming));
    }

    #[test]
    fn nobody_under_eighteen_has_any_part_in_it() {
        let (mut w, m) = pair(2);
        w.sim_mut(m[1]).age = OF_AGE - 1;
        assert!(w.sim(m[1]).is_adult(), "grown by the reckoning of the time");
        for _ in 0..300 {
            w.sim_mut(m[1]).starvation = 1.0;
            company(&mut w, &m, 0, &m);
        }
        assert!(!w.sim(m[1]).sells_company);
        // Nor does anyone buy them for it, or put them to it, or serve them.
        w.houses.push(House { trade: Trade::Tavern, keeper: m[2], tribe: w.tribe.id, cell: 0, opened: 0, closed: None, takings: 0.0, last: 0 });
        assert!(bondage::bind(&mut w, m[1], m[2], bondage::Kind::Slave, 0.0));
        (0..200).for_each(|_| stock(&mut w, &m, 0));
        assert!(!w.sim(m[1]).sells_company && w.stats.vice.put_to_it == 0);
        w.sim_mut(m[1]).sells_company = true;
        settle(&mut w, &m);
        assert!(!w.sim(m[1]).sells_company, "whatever else happened");
        w.sim_mut(m[2]).age = OF_AGE - 1;
        assert!(!of_age(w.sim(m[2])));
    }

    #[test]
    fn a_keeper_buys_slaves_for_the_house_and_keeps_all_they_bring_in() {
        let mut bought = 0;
        for seed in 0..10 {
            let (mut w, m) = pair(seed);
            let (woman, keeper, owner) = (m[1], m[0], m[3]);
            w.sim_mut(woman).starvation = 0.0;
            w.sim_mut(keeper).store = 40.0;
            w.sim_mut(owner).starvation = 0.5;
            assert!(bondage::bind(&mut w, woman, owner, bondage::Kind::Slave, 0.0));
            w.houses.push(House { trade: Trade::Tavern, keeper, tribe: w.tribe.id, cell: 0, opened: 0, closed: None, takings: 0.0, last: 0 });
            (0..60).for_each(|_| stock(&mut w, &m, 0));
            assert_eq!(w.sim(woman).bond.map(|b| b.holder), Some(keeper));
            assert!(w.sim(woman).sells_company && w.sim(owner).store + w.sim(owner).grain > 0.0);
            bought += w.stats.vice.bought;
            let (hers, took) = (crime::wealth(&w, woman), w.houses[0].takings);
            (0..12).for_each(|_| company(&mut w, &m, 0, &m));
            assert!(w.houses[0].takings > took && crime::wealth(&w, woman) == hers, "she gets nothing");
            assert!(w.sim(woman).grudges.iter().any(|g| g.against == keeper), "and hates it");
            // When the house shuts, so does that.
            w.houses[0].closed = Some(w.month);
            settle(&mut w, &m);
            assert!(!w.sim(woman).sells_company);
        }
        assert_eq!(bought, 10);
    }

    #[test]
    fn a_house_that_has_given_up_company_leaves_it_to_the_lane() {
        for mended in [false, true] {
            let (mut visits, mut takings) = (0, 0.0);
            for seed in 0..10 {
                let (mut w, m) = pair(seed);
                w.cfg.recourse = true;
                let (keeper, slave, free, client) = (m[0], m[3], m[1], m[2]);
                w.sim_mut(keeper).store = 40.0;
                w.sim_mut(slave).sex = Sex::Female;
                w.sim_mut(free).sells_company = true;
                assert!(bondage::bind(&mut w, slave, keeper, bondage::Kind::Slave, 0.0));
                w.sim_mut(slave).sells_company = true;
                w.houses.push(House { trade: Trade::Tavern, keeper, tribe: w.tribe.id, cell: 0, opened: 0, closed: None, takings: 0.0, last: 0 });
                w.recourse.cases.insert(0, recourse::Case { mended, ..Default::default() });
                // Whoever is owned is made to only as long as the house sells it.
                settle(&mut w, &m);
                assert_eq!(w.sim(slave).sells_company, !mended);
                assert!(w.sim(free).sells_company);
                (0..12).for_each(|_| company(&mut w, &m, 0, &[free, client, keeper]));
                assert!(w.sim(client).alive);
                visits += w.stats.vice.visits;
                takings += w.houses[0].takings;
                if mended {
                    assert!(w.stats.vice.kept_by_houses == 0.0 && w.stats.vice.put_to_it == 0 && w.stats.vice.bought == 0);
                }
            }
            assert!(visits > 0, "it goes on in the lane");
            assert_eq!(takings > 0.0, !mended);
        }
    }

    #[test]
    fn sickness_goes_from_one_to_the_next() {
        let mut caught = 0;
        for seed in 0..40 {
            let (mut w, m) = pair(seed);
            w.cfg.disease = true;
            w.strains.push(disease::Strain { deadly: 0.0, catching: 0.1 });
            w.sim_mut(m[1]).sells_company = true;
            w.sim_mut(m[1]).sick = Some(0);
            // She is ill, and works all the same.
            let there: Vec<SimId> = m.iter().copied().filter(|&x| x != m[1]).collect();
            company(&mut w, &m, 0, &there);
            caught += w.stats.vice.infected;
            assert_eq!(w.stats.vice.infected, m.iter().filter(|&&x| x != m[1] && !w.sim(x).immune.is_empty()).count() as u32);
        }
        assert!((2..35).contains(&caught), "{caught}");
    }

    #[test]
    fn nobody_knows_the_father_of_a_child_born_of_it() {
        let (mut w, m) = pair(3);
        w.sim_mut(m[1]).starvation = -1.0;
        w.sim_mut(m[1]).traits.set(Trait::Fertility, 100.0);
        while w.sim(m[1]).carrying.is_none() {
            after(&mut w, m[1], &[m[2]], 0.2);
        }
        let child = w.sim(m[1]).carrying.unwrap();
        assert!(w.sim(child).mother == Some(m[1]) && w.sim(child).father.is_none() && w.sim(m[2]).children.is_empty());
        assert_eq!(w.stats.vice.children, 1);
    }

    #[test]
    fn a_strict_chief_shuts_houses_and_an_easy_one_takes_a_share() {
        for (harsh, shut) in [(0.95, true), (0.2, false)] {
            let (mut w, m) = world(8, 4);
            (w.tribe.chief, w.tribe.customs[culture::HARSHNESS]) = (Some(m[5]), harsh);
            w.sim_mut(m[0]).store = 20.0;
            w.houses.push(House { trade: Trade::Gaming, keeper: m[0], tribe: w.tribe.id, cell: 0, opened: 0, closed: None, takings: 0.0, last: 0 });
            for _ in 0..120 {
                w.month += 1;
                if w.houses[0].closed.is_none() {
                    earned(&mut w, 0, 1.0);
                }
                watch_over(&mut w);
            }
            assert_eq!(w.houses[0].closed.is_some(), shut);
            assert!(w.sim(m[5]).store > 0.0, "either way the chief gains by it");
            assert_eq!(w.stats.vice.duties > 0.0, !shut);
        }
    }

    #[test]
    fn switched_off_nothing_changes() {
        // From before there was any of it: foraging, farming, and another seed.
        for (seed, farming_tribes, was) in [(5, 0, 0x277ef49bu32), (5, 4, 0x6c98ff53), (12, 4, 0x041f47df)] {
            let cfg = crate::world::Config { years: 40, farming_tribes, ..crate::world::Config::default().lawful() };
            let untouched = World::new(cfg.clone(), seed).vice_rng;
            let mut w = World::new(cfg, seed);
            w.run();
            assert_eq!(w.fingerprint(), was, "seed {seed}, {farming_tribes} farming tribes");
            assert!(w.vice_rng == untouched && w.houses.is_empty() && w.hostages.is_empty() && w.toll_takings.is_empty() && w.skimmed.is_empty());
            assert!(w.stats.vice == Tally::default() && w.sims.iter().all(|s| s.habit == 0.0 && s.marker.is_none() && !s.sells_company));
        }
    }

    #[test]
    fn a_whole_world_has_its_vices_and_keeps_its_books() {
        let run = || {
            let mut w = World::new(crate::world::Config { years: 60, farming_tribes: 4, ..Default::default() }.plain(), 5);
            // They start with coins and beer, which takes most worlds longer than this.
            let known = crate::tech::with(&[crate::tech::Tech::Coinage, crate::tech::Tech::Pottery, crate::tech::Tech::Brewing]);
            w.sims.iter_mut().for_each(|s| s.knows |= known);
            w.stats.inventions[crate::tech::Tech::Brewing as usize] = 1;
            while w.month < 60 * 12 {
                w.step();
                for s in w.population().filter(|s| s.sells_company) {
                    assert!(of_age(s), "nobody younger");
                }
                assert!(w.hostages.iter().all(|h| h.victim != h.captor && h.payer != h.captor));
                assert!(w.population().all(|s| s.coin >= -1e-3 && s.grain >= -1e-3 && (0.0..=1.0).contains(&s.habit)));
            }
            w
        };
        let (w, again) = crate::twice(run);
        let s = &w.stats;
        assert!(s.vice.games > 0 && s.vice.visits > 0 && s.kidnap.taken + s.kidnap.snatched > 0 && s.murder.tried > 0, "{:?} {:?} {:?}", s.vice, s.kidnap, s.murder);
        assert!(s.court.times > 0 && s.taverns.evenings > 0, "{:?} {:?}", s.court, s.taverns);
        assert!(s.brewing.feasts > 0 && s.tabs.lent > 0.0 && s.tabs.repaid > 0.0 && s.brewing.sold > 0.0, "{:?} {:?}", s.brewing, s.tabs);
        assert!(s.dunning.granted > 0 && s.dunning.granted <= s.dunning.pleas && s.dunning.hired > 0 && s.dunning.calls > 0, "{:?}", s.dunning);
        assert!(w.tabs.iter().all(|t| t.owed > 0.0 && t.keeper != t.debtor) && w.population().all(|x| x.beer >= 0.0));
        assert_eq!(s.vice.children, w.sims.iter().filter(|x| x.mother.is_some() && x.father.is_none()).count() as u32);
        assert_eq!(again.fingerprint(), w.fingerprint());
    }

    #[test]
    fn nobody_sells_themselves_for_food_they_have_no_use_for() {
        let visits = |store: f32, coin: f32| {
            let (mut w, m) = world(6, 3);
            (w.cfg.trade, w.cfg.guilds, w.cfg.free_prices) = (true, true, true);
            (w.sim_mut(m[1]).store, w.sim_mut(m[1]).coin, w.sim_mut(m[2]).store) = (20.0, coin, store);
            let had = food(&w);
            visit(&mut w, &m, m[1], m[2], None);
            assert!((food(&w) - had).abs() < 1e-3);
            (w.stats.vice.visits, 20.0 - w.sim(m[1]).store, w.sim(m[2]).coin)
        };
        let (poor, some) = (visits(0.0, 0.0), visits(8.0, 0.0));
        assert!(poor.0 == 1 && some.0 == 1 && some.1 > 1.1 * poor.1, "{poor:?} {some:?}");
        assert_eq!((visits(400.0, 0.0), visits(400.0, 9.0)), ((0, 0.0, 0.0), (1, 0.0, FEE)));
    }
}
