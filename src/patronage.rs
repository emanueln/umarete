//! What the well-off do with more than they can eat: private feasts, stables of
//! horses, gifts to the gods and the learned, and coin that goes with a bride or
//! into the ground with the dead.
//!
//! Nobody is told to spend. Someone with enough put by spends some of it as their
//! own nature takes them: the ambitious and the open-handed feast their
//! neighbours, the high-born and chiefs buy horses to be seen with, the generous
//! and devout give to their temples and scribes, well-off families pay over a
//! price or a portion at a wedding, and those who honour their dead send coin
//! with them.
//!
//! All of it has a price elsewhere. A feast thrown while others starve is held
//! against whoever threw it. A chief doesn't like to be outshone at home. Horses
//! eat, and a stable that grows too large for its pasture starves. What goes into
//! a grave is gone for good.
//!
//! Draws from `World::patronage_rng`.

use crate::banking::{self, Holder};
use crate::belief;
use crate::brewing;
use crate::camp;
use crate::coin;
use crate::culture;
use crate::farm;
use crate::food;
use crate::genes::Trait;
use crate::guilds::{self, GuildKind};
use crate::herds::{self, HORSES};
use crate::intertribal;
use crate::market;
use crate::nobility;
use crate::pantheon;
use crate::publicworks;
use crate::reputation;
use crate::sim::SimId;
use crate::social;
use crate::specialists;
use crate::tech::{self, Tech};
use crate::violence::{self, Cause};
use crate::worth::{self, Local};
use crate::world::{ChronicleKind, World, people, person};
use crate::writing;
use rand::Rng;
use std::collections::{BTreeMap, BTreeSet};

/// Months of food for all who eat from their store that anyone keeps back before
/// thinking of spending on show.
const RESERVE: f32 = 4.0;
/// Months before a people's chronicle tells of the same kind of thing again.
const TOLD_AGAIN: u32 = 240;

// ---- Feasts ----

/// What someone has to spare, in months of food, to give a feast, and what one
/// guest costs.
const FEAST_MEANS: f32 = 4.0;
const FARE: f32 = 0.2;
/// Spare from which anyone at all may be asked to host, whatever their place.
const VERY_RICH: f32 = 15.0;
/// Fewest and most guests.
const COMPANY: usize = 6;
const CROWD: usize = 20;
/// Monthly chance that someone who could give a feast does, at full ambition and
/// generosity, and months between one and the next.
const FEASTS: f32 = 0.06;
const BETWEEN: u32 = 12;
/// Beer a guest drinks, and how much more a feast with drink does.
const CUP: f32 = 0.05;
const MERRIER: f32 = 1.4;
/// Prestige for each guest, how much it cheers them and softens grudges.
const RENOWN: f32 = 0.08;
const CHEERS: f32 = 0.1;
const FORGIVES: f32 = 0.7;
/// Monthly chance a guest who follows nobody takes to the host.
const APPEAL: f64 = 0.08;
/// Mean hunger of a tribe from which it is a time of famine, the ambition it
/// takes to feast then anyway, and what the hungry make of it.
const LEAN: f32 = 0.25;
const PROUD: f32 = 65.0;
const RESENTS: f32 = 0.12;
const GRUDGE: f32 = 0.3;
/// Ambition from which a host's chief takes being outshone ill, and how much.
const OUTSHINES: f32 = 55.0;
const RIVALRY: f32 = 0.2;

// ---- Stables ----

/// Horses a chief of a chiefdom, any other chief and a noble would like at most,
/// and spare months of food for each horse beyond the two that anyone has.
const KINGLY: f32 = 18.0;
const CHIEFLY: f32 = 12.0;
const NOBLE: f32 = 8.0;
const PER_HORSE: f32 = 1.5;
/// Months of food a horse goes for, and the most bought at once.
const PRICE: f32 = 4.0;
const AT_ONCE: f32 = 3.0;
/// Monthly chance that someone who would like more sends for them.
const SENDS: f64 = 0.15;
/// Horses a breeder keeps back, and the chance they part with the rest.
const BREEDING_STOCK: f32 = 2.0;
const SELLS: f64 = 0.6;
/// How friendly a neighbouring tribe must be to buy from them.
const TRADES_WITH: f32 = -0.2;
/// Horses a household keeps while someone came to buy from it lately, and how
/// long that is.
const BREEDS: f32 = 8.0;
const REMEMBERED: u32 = 36;
/// Prestige a month for each horse beyond two, and the most counted.
const SPLENDOUR: f32 = 0.01;
const SPLENDID: f32 = 16.0;
/// Horses that make a stable people talk of.
const GREAT: f32 = 10.0;

// ---- Gifts ----

/// Spare someone gives from, the share they part with, and the monthly chance
/// that they do at full generosity.
const GIVE_MEANS: f32 = 3.0;
const GIFT: f32 = 0.15;
const MOST_GIFT: f32 = 4.0;
const GIVES: f32 = 0.05;
/// Prestige for each month of food given, and how much the faithful are soothed.
const HONOURED: f32 = 0.5;
const SOOTHED: f32 = 0.03;
/// A gift people talk of.
const HANDSOME: f32 = 3.5;

// ---- Weddings and burials ----

/// Share of the payer's family purse paid over at a wedding, the least worth
/// speaking of, and what people talk about.
const PORTION: f32 = 0.25;
const TRIFLE: f32 = 0.3;
const LAVISH_WEDDING: f32 = 4.0;
/// How far above her a man has to stand for her family to send a portion to win him.
const ABOVE: f32 = 0.15;
/// Spare from which the dead are buried with more than usual, the most of it that
/// goes into the ground, and what makes a tomb people talk of.
const GRAVE_MEANS: f32 = 3.0;
const MOST_BURIED: f32 = 0.5;
const MOST_FOOD_BURIED: f32 = 4.0;
const LAVISH_TOMB: f32 = 5.0;

/// What came of it, over a run. Sums are in months of food or coin.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Private feasts, their guests, those given while people starved, food and
    /// coin they took, beer drunk at them, guests who took to the host and chiefs
    /// who took it ill.
    pub feasts: u32,
    pub guests: u32,
    pub famine_feasts: u32,
    pub feast_food: f32,
    pub feast_coin: f32,
    pub feast_beer: f32,
    pub followers: u32,
    pub rivalries: u32,
    /// Horses bought, from those next door, what was paid in coin and in food,
    /// and stables grown great.
    pub horses_bought: f32,
    pub horses_abroad: f32,
    pub horse_coin: f32,
    pub horse_food: f32,
    pub great_stables: u32,
    /// Gifts, what went to monuments, to priests and to scribes and libraries, and
    /// the coin and food in them.
    pub gifts: u32,
    pub to_temples: f32,
    pub to_priests: f32,
    pub to_scribes: f32,
    pub gift_coin: f32,
    pub gift_food: f32,
    /// Weddings with a price paid for the bride, or a portion with her, and the
    /// coin that changed hands.
    pub bride_prices: u32,
    pub dowries: u32,
    pub wedding_coin: f32,
    /// Lavish burials, those people talk of, and what went into the ground for good.
    pub grave_goods: u32,
    pub lavish_tombs: u32,
    pub grave_coin: f32,
    pub grave_food: f32,
}

/// How things stand for a row of the CSV, counted over the run so far.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Year {
    pub feasts: u32,
    pub horses_bought: f32,
    pub stabled: f32,
    pub gifts: u32,
    pub gift_coin: f32,
    pub wedding_coin: f32,
    pub grave_coin: f32,
}

/// What is remembered from month to month.
#[derive(Clone, Debug, Default)]
pub struct State {
    /// When each host last feasted.
    hosted: BTreeMap<SimId, u32>,
    /// How many horses each buyer would like, and when each breeder last sold one.
    stables: BTreeMap<SimId, f32>,
    sellers: BTreeMap<SimId, u32>,
    /// Stable owners who have been told of, and when each people last heard of a
    /// kind of deed.
    told_stables: BTreeSet<SimId>,
    told: BTreeMap<(Deed, u32), u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Deed {
    Feast,
    Gift,
    Wedding,
    Tomb,
}

/// Whether a people's chronicle should tell of this, which it does now and then.
fn telling(world: &mut World, deed: Deed, tribe: u32) -> bool {
    let month = world.month;
    if world.patronage.told.get(&(deed, tribe)).is_some_and(|&m| month < m + TOLD_AGAIN) {
        return false;
    }
    world.patronage.told.insert((deed, tribe), month);
    true
}

pub fn on(world: &World) -> bool {
    world.cfg.patronage
}

/// What someone has beyond what they and theirs live on: food from their store,
/// and coin where their people take it. This is for between tribes' months, when
/// all of them are in their places and `world.tribe` holds nobody's followers.
pub(crate) fn spare_at_home(world: &World, id: SimId) -> (f32, f32) {
    let need = match world.tribe_index(world.sim(id).tribe) {
        Some(t) => writing::need_among(world, id, &world.tribes[t].members),
        None => writing::need_of_all(world, id),
    };
    beyond(world, id, need)
}

/// What is left with so much eaten each month.
fn beyond(world: &World, id: SimId, need: f32) -> (f32, f32) {
    let store = (world.sim(id).store - RESERVE * need).max(0.0);
    let coin = guilds::purse(world, id);
    let coin = if coin > 0.0 { coin / coin::price(world, id) } else { 0.0 };
    (store, coin)
}

fn means(world: &World, id: SimId) -> f32 {
    let (food, coin) = spare_at_home(world, id);
    food + coin
}

pub(crate) fn free(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.alive && s.is_adult() && !s.sits_out && !s.is_bound(world.month) && s.bond.is_none()
}

/// The report's line on what the well-off spent.
pub(crate) fn line(world: &World, t: &Tally) -> String {
    format!(
        "Patronage: {} private feasts for {} guests ({} in famine) on {:.0} food, {:.0} coin and {:.0} beer, {} guests taking to their host and {} chiefs outshone; {:.0} horses bought, {:.0} of them from neighbours, for {:.0} coin and {:.0} food, {} great stables; {} gifts of {:.0} coin and {:.0} food ({:.0} to monuments, {:.0} to priests, {:.0} to scribes and libraries); {} bride prices and {} dowries of {:.0} coin; {} burials with grave goods, {} of them lavish, {:.0} coin and {:.0} food",
        t.feasts, t.guests, t.famine_feasts, t.feast_food, world.coins(t.feast_coin), t.feast_beer, t.followers, t.rivalries,
        t.horses_bought, t.horses_abroad, world.coins(t.horse_coin), t.horse_food, t.great_stables,
        t.gifts, world.coins(t.gift_coin), t.gift_food, t.to_temples, t.to_priests, t.to_scribes,
        t.bride_prices, t.dowries, world.coins(t.wedding_coin),
        t.grave_goods, t.lavish_tombs, world.coins(t.grave_coin), t.grave_food
    )
}

/// The CSV's columns, and a row of them.
pub(crate) const CSV_HEAD: &str = ",private_feasts,horses_bought,stabled_horses,gifts,gift_coin,wedding_coin,grave_coin";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{:.1},{:.1},{},{:.1},{:.1},{:.1}", self.feasts, self.horses_bought, self.stabled, self.gifts, self.gift_coin, self.wedding_coin, self.grave_coin)
    }
}

/// For the live view: what a tribe's well-off have been up to, as
/// `,"show":[hosts this year, horses stabled, the last host or null]`, and nothing
/// where nobody spends.
pub(crate) fn shown(world: &World, members: &[SimId]) -> String {
    if !on(world) {
        return String::new();
    }
    let here = |id: &SimId| world.sim(*id).alive && members.contains(id);
    let feasted: Vec<(SimId, u32)> = world.patronage.hosted.iter().filter(|&(id, &m)| world.month < m + BETWEEN && here(id)).map(|(&id, &m)| (id, m)).collect();
    let last = feasted.iter().max_by_key(|&&(id, m)| (m, std::cmp::Reverse(id))).map_or_else(|| "null".into(), |&(id, _)| crate::chronicle::text(&world.sim(id).name));
    let stabled: f32 = world.patronage.stables.keys().filter(|&id| here(id)).map(|&id| world.sim(id).herd[HORSES]).sum();
    format!(",\"show\":[{},{},{last}]", feasted.len(), stabled as u32)
}

/// The coins and food a year has seen, for the CSV.
pub(crate) fn year(world: &World) -> Year {
    if !on(world) {
        return Year::default();
    }
    let t = &world.stats.patronage;
    let stabled = world.patronage.stables.keys().filter(|&&id| world.sim(id).alive).map(|&id| world.sim(id).herd[HORSES]).sum();
    Year {
        feasts: t.feasts,
        horses_bought: t.horses_bought,
        stabled,
        gifts: t.gifts,
        gift_coin: t.gift_coin,
        wedding_coin: t.wedding_coin,
        grave_coin: t.grave_coin,
    }
}

/// The horses a household wants to keep for show, or because people come to buy
/// them, whatever they are worth for milk and meat.
pub(crate) fn stable_room(world: &World, adults: &[SimId]) -> f32 {
    if !on(world) {
        return 0.0;
    }
    let room = |&id: &SimId| {
        let shows = world.patronage.stables.get(&id).copied().unwrap_or(0.0);
        let sells = world.patronage.sellers.get(&id).is_some_and(|&m| world.month < m + REMEMBERED);
        shows.max(if sells { BREEDS } else { 0.0 })
    };
    adults.iter().map(room).fold(0.0, f32::max)
}

/// Once a month, with every tribe in its place.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    for t in 0..world.tribes.len() {
        if world.tribes[t].outcast.is_some() {
            continue;
        }
        feasts(world, t);
        stables(world, t);
        gifts(world, t);
    }
}

// ---- Private feasts ----

/// Whether someone is the kind who gives feasts: high-born, master of a guild or
/// house, a smith, or simply very rich.
pub(crate) fn of_standing(world: &World, id: SimId, spare: f32) -> bool {
    nobility::noble(world, id) || guilds::formal_led_by(world, id).is_some() || specialists::is_smith(world.sim(id)) || spare >= VERY_RICH
}

fn feasts(world: &mut World, t: usize) {
    let members = world.tribes[t].members.clone();
    let chief = world.tribes[t].chief;
    let grown: Vec<SimId> = members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
    if grown.len() <= COMPANY {
        return;
    }
    let hunger = grown.iter().map(|&g| world.sim(g).starvation.clamp(0.0, 1.0)).sum::<f32>() / grown.len() as f32;
    let famine = hunger >= LEAN;
    for &host in &grown {
        let s = world.sim(host);
        if Some(host) == chief || crate::living::is(world, host) || !free(world, host) || s.starvation > 0.0 || s.store + s.coin < FEAST_MEANS {
            continue;
        }
        if world.patronage.hosted.get(&host).is_some_and(|&m| world.month < m + BETWEEN) {
            continue;
        }
        let (ambition, generosity) = (s.t(Trait::Ambition), s.t(Trait::Generosity));
        if famine && ambition < PROUD {
            continue;
        }
        let spare = means(world, host);
        if spare < FEAST_MEANS || !of_standing(world, host, spare) {
            continue;
        }
        if !world.patronage_rng.gen_bool((FEASTS * (ambition + generosity) / 200.0) as f64) {
            continue;
        }
        let near = |&g: &SimId| g != host && world.sim(g).alive && !world.sim(g).sits_out && !world.sim(g).is_bound(world.month) && camp::within_reach(world, host, g);
        let mut guests: Vec<SimId> = grown.iter().copied().filter(near).collect();
        let most = ((spare / FARE) as usize).min(CROWD);
        if guests.len().min(most) < COMPANY {
            continue;
        }
        while guests.len() > most {
            let i = crate::maths::pick(&mut world.patronage_rng, guests.len());
            guests.remove(i);
        }
        give_feast(world, t, host, chief, &guests, famine);
    }
}

/// Someone gives a feast because they chose to (see `living`), chief or not.
pub(crate) fn feast(world: &mut World, t: usize, host: SimId) -> Result<usize, String> {
    let (guests, famine) = could_feast(world, t, host)?;
    let chief = world.tribes[t].chief;
    if !give_feast(world, t, host, chief, &guests, famine) {
        return Err("there was too little food for a feast".into());
    }
    Ok(guests.len())
}

/// Who would come to it, and whether it is a time of hunger; or why there can be none.
pub(crate) fn could_feast(world: &World, t: usize, host: SimId) -> Result<(Vec<SimId>, bool), String> {
    if !on(world) || !free(world, host) {
        return Err("you are in no position to have guests".into());
    }
    if let Some(&m) = world.patronage.hosted.get(&host).filter(|&&m| world.month < m + BETWEEN) {
        return Err(format!("you gave one lately. Wait {} months more", m + BETWEEN - world.month));
    }
    let grown: Vec<SimId> = world.tribes[t].members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
    let hunger = grown.iter().map(|&g| world.sim(g).starvation.clamp(0.0, 1.0)).sum::<f32>() / grown.len().max(1) as f32;
    let near = |&g: &SimId| g != host && !world.sim(g).sits_out && !world.sim(g).is_bound(world.month) && camp::within_reach(world, host, g);
    let mut guests: Vec<SimId> = grown.iter().copied().filter(near).collect();
    let most = ((means(world, host) / FARE) as usize).min(CROWD);
    if guests.len() < COMPANY {
        return Err("too few people live around you".into());
    }
    if most < COMPANY {
        return Err(format!("it takes {:.1} months of food beyond what yours will need, and you have {:.1}", FARE * COMPANY as f32, means(world, host)));
    }
    // Those who follow nobody are asked first.
    guests.sort_by_key(|&g| (world.sim(g).patron.is_some(), g));
    guests.truncate(most);
    let fare = FARE * guests.len() as f32;
    let own = spare_at_home(world, host).0;
    if own < fare * 0.5 {
        let bought = sale(world, t, host, fare - own).map_or(0.0, |(seller, due, price)| {
            let paid = if crate::money::on(world) {
                let each = worth::going(world, seller).1;
                crate::money::would_pay(world, host, seller, due * each) / each
            } else if crate::banking::on(world) {
                crate::banking::value(world, host, seller).min(due)
            } else {
                guilds::minted(world, host).min(due)
            };
            paid / price
        });
        if own + bought < fare * 0.5 {
            return Err(format!("you cannot buy enough food here for {} guests", guests.len()));
        }
    }
    Ok((guests, hunger >= LEAN))
}

/// Pay for the fare: from the host's own store, and what that doesn't cover
/// bought with coin from whoever at their camp has most put by.
fn provide(world: &mut World, t: usize, host: SimId, fare: f32) -> (f32, f32) {
    let (own, _) = spare_at_home(world, host);
    provide_from(world, t, host, own, fare)
}

/// The same with so much of their `own` to give.
pub(crate) fn provide_from(world: &mut World, t: usize, host: SimId, own: f32, fare: f32) -> (f32, f32) {
    let from_store = own.min(fare);
    world.holdings_mut(host).store -= from_store;
    let Some((seller, due, price)) = sale(world, t, host, fare - from_store) else { return (from_store, 0.0) };
    let coin = guilds::settle(world, host, seller, due);
    let bought = coin / price;
    world.holdings_mut(seller).store -= bought;
    (from_store + bought, coin)
}

fn sale(world: &World, t: usize, host: SimId, short: f32) -> Option<(SimId, f32, f32)> {
    if short <= 0.0 || guilds::purse_or_coin(world, host) <= 0.0 { return None; }
    let (seller, has) = most_to_spare(world, t, host)?;
    let has = if worth::on(world) { has.min(worth::table(world, seller).sells(worth::going(world, seller).0)) } else { has };
    let price = coin::price(world, host);
    Some((seller, short.min(has) * price, price))
}

/// Who at the host's camp has most food to sell, and how much: nobody parts with
/// what their own household and followers live on.
fn most_to_spare(world: &World, t: usize, host: SimId) -> Option<(SimId, f32)> {
    // Nobody has more to spare than their store beyond what their own hearth eats,
    // so the likeliest are asked first, and the rest only while one might have more.
    let at_most = |m: SimId| world.sim(m).store - RESERVE * farm::family(world, m).into_iter().map(|f| food::need(world, f)).sum::<f32>();
    let mut could: Vec<(f32, SimId)> = world.tribes[t]
        .members
        .iter()
        .copied()
        .filter(|&m| m != host && world.sim(m).store > 0.0 && free(world, m) && camp::same(world, host, m))
        .map(|m| (at_most(m), m))
        .filter(|&(most, _)| most > 0.0)
        .collect();
    could.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut best: Option<(SimId, f32)> = None;
    for (most, m) in could {
        if best.is_some_and(|(_, has)| most < has) {
            break;
        }
        let spare = spare_at_home(world, m).0;
        if spare > 0.0 && best.is_none_or(|(id, has)| spare > has || spare == has && m < id) {
            best = Some((m, spare));
        }
    }
    best
}

fn give_feast(world: &mut World, t: usize, host: SimId, chief: Option<SimId>, guests: &[SimId], famine: bool) -> bool {
    let n = guests.len() as f32;
    let (food, coin) = provide(world, t, host, FARE * n);
    if food < 0.5 * FARE * n {
        // Too little to feast them on: the host keeps what was got together.
        world.holdings_mut(host).store += food;
        return false;
    }
    // Drink, where the host's faith lets them and someone can make it.
    let mut drink = 0.0;
    if brewing::on(world) && belief::dry(world, world.sim(host)) == 0.0 {
        if tech::knows(world.sim(host).knows, Tech::Brewing) {
            brewing::brew(world, host, CUP * n);
        }
        let jars = world.sim(host).beer.min(CUP * n);
        if jars >= 0.5 * CUP * n {
            world.holdings_mut(host).beer -= jars;
            drink = jars;
        }
    }
    let joy = if drink > 0.0 { MERRIER } else { 1.0 };
    world.patronage.hosted.insert(host, world.month);
    let tribe = world.tribes[t].id;
    let mut followers = 0;
    for &g in guests {
        let hungry = world.sim(g).starvation > LEAN;
        if famine && hungry {
            world.holdings_mut(g).grievance += RESENTS;
            violence::resent(world, g, host, GRUDGE, Cause::Hoarded);
            continue;
        }
        let dry = belief::dry(world, world.sim(g));
        let s = world.sim_mut(g);
        s.grievance = (s.grievance - CHEERS * joy * (1.0 - if drink > 0.0 { dry } else { 0.0 })).max(0.0);
        s.grudges.iter_mut().filter(|x| x.against == host).for_each(|x| x.weight *= FORGIVES);
        let s = world.sim(g);
        let loose = s.patron.is_none() && Some(g) != chief && !s.is_bound(world.month);
        let follows = !famine && loose && world.sim(host).patron != Some(g);
        if follows && world.patronage_rng.gen_bool(APPEAL) && !social::would_cycle(world, g, host) && !members_follow(world, t, g) {
            social::change_patron(world, g, Some(host));
            followers += 1;
        }
    }
    let gain = RENOWN * joy * n * if famine { 0.25 } else { 1.0 };
    world.holdings_mut(host).prestige += gain;
    // A chief doesn't care to be outshone in their own camp.
    let mut rival = false;
    if let Some(c) = chief.filter(|&c| c != host && world.sim(c).alive && camp::within_reach(world, host, c))
        && world.sim(host).t(Trait::Ambition) >= OUTSHINES
        && world.sim(host).prestige > world.sim(c).prestige
    {
        violence::resent(world, c, host, RIVALRY, Cause::Eclipsed);
        rival = true;
    }
    let tally = &mut world.stats.patronage;
    tally.feasts += 1;
    tally.guests += guests.len() as u32;
    tally.famine_feasts += famine as u32;
    tally.feast_food += food;
    tally.feast_coin += coin;
    tally.feast_beer += drink;
    tally.followers += followers;
    tally.rivalries += rival as u32;
    let first = tally.feasts == 1;
    let great = guests.len() >= CROWD && drink > 0.0 && coin > 0.0;
    if (first || famine || rival || great) && (telling(world, Deed::Feast, tribe) || first) {
        let text = if famine {
            format!("{} of the {} feasted {} guests while others went hungry, and it was not forgotten", person(host), people(tribe), guests.len())
        } else if let Some(c) = chief.filter(|_| rival) {
            format!("{} of the {} gave a feast that outshone {}, the chief", person(host), people(tribe), person(c))
        } else {
            format!("{} of the {} feasted {} neighbours at their own cost", person(host), people(tribe), guests.len())
        };
        world.chronicle(ChronicleKind::Leadership, if first { 1 } else { 0 }, tribe, text);
    }
    true
}

/// Whether anyone in the tribe follows someone.
fn members_follow(world: &World, t: usize, patron: SimId) -> bool {
    world.tribes[t].members.iter().any(|&m| m != patron && world.sim(m).patron == Some(patron))
}

// ---- Stables ----

/// Whether anyone at someone's hearth knows how to ride.
fn rides(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    std::iter::once(id).chain(s.partner).chain(s.wives.iter().copied()).any(|a| tech::knows(world.sim(a).knows, Tech::Horsemanship))
}

/// Who keeps someone's horses: themselves, unless a spouse already has them.
fn horse_keeper(world: &World, id: SimId) -> SimId {
    herds::keeper(world, id).filter(|&k| world.sim(k).herd[HORSES] >= 1.0).unwrap_or(id)
}

fn stables(world: &mut World, t: usize) {
    if !world.cfg.horses {
        return;
    }
    let members = world.tribes[t].members.clone();
    let chief = world.tribes[t].chief;
    let kingly = world.tribes[t].chiefdom;
    let mut seen: Vec<SimId> = Vec::new();
    let buyers = members.iter().copied().filter(|&id| chief == Some(id) || nobility::noble(world, id)).collect::<Vec<_>>();
    for id in buyers {
        if !free(world, id) {
            continue;
        }
        let keeper = horse_keeper(world, id);
        if seen.contains(&keeper) {
            continue;
        }
        seen.push(keeper);
        let have = world.sim(keeper).herd[HORSES];
        // Being seen with them.
        let shown = (have - BREEDING_STOCK).clamp(0.0, SPLENDID);
        if shown > 0.0 {
            world.holdings_mut(id).prestige += SPLENDOUR * shown;
        }
        let rank = if chief != Some(id) { NOBLE } else if kingly { KINGLY } else { CHIEFLY };
        if !rides(world, id) || world.sim(id).starvation > 0.0 {
            continue;
        }
        let spare = means(world, id);
        // What they would keep, by their rank and what they can afford.
        let wants = rank.min((BREEDING_STOCK + spare / PER_HORSE).max(have)).floor();
        if wants >= BREEDING_STOCK + 1.0 {
            world.patronage.stables.insert(keeper, wants);
        }
        let price = PRICE * worth::asked(world, world.sim(id).camp, Local::Horse);
        if crate::living::is(world, id) || crate::living::is(world, keeper) || have + 1.0 > wants || spare < price || !world.patronage_rng.gen_bool(SENDS) {
            continue;
        }
        let n = (wants - have).min(AT_ONCE).min((spare / price).floor()).floor();
        if n >= 1.0 {
            buy_horses(world, t, id, keeper, n);
        }
    }
}

/// Whoever has most horses to part with: among one's own people first, and
/// then among friendly neighbours.
fn breeder(world: &World, t: usize, buyer: SimId) -> Option<(usize, SimId)> {
    let surplus = |i: usize, near: bool| {
        let t = &world.tribes[i];
        t.members
            .iter()
            .copied()
            .filter(|&m| {
                m != buyer && !crate::living::is(world, m) && world.sim(m).herd[HORSES] >= BREEDING_STOCK + 1.0 && free(world, m) && Some(m) != t.chief && !nobility::noble(world, m) && !farm::same_household(world, m, buyer) && (!near || camp::within_reach(world, buyer, m))
            })
            .max_by(|&a, &b| world.sim(a).herd[HORSES].total_cmp(&world.sim(b).herd[HORSES]).then(b.cmp(&a)))
    };
    if let Some(m) = surplus(t, true) {
        return Some((t, m));
    }
    let us = world.tribes[t].id;
    intertribal::neighbours_of(world, t)
        .into_iter()
        .filter(|&i| world.tribes[i].outcast.is_none() && world.relation(us, world.tribes[i].id) >= TRADES_WITH)
        .filter_map(|i| surplus(i, false).map(|m| (i, m)))
        .max_by(|a, b| world.sim(a.1).herd[HORSES].total_cmp(&world.sim(b.1).herd[HORSES]).then(b.1.cmp(&a.1)))
}

fn buy_horses(world: &mut World, t: usize, buyer: SimId, keeper: SimId, n: f32) {
    let camp = world.sim(buyer).camp;
    let rate = worth::asked(world, camp, Local::Horse);
    let dear = worth::on(world) && rate > market::gives(world, buyer, means(world, buyer));
    let wants = if dear { 0.0 } else { n };
    let Some((from, seller)) = breeder(world, t, buyer) else { return worth::seen(world, camp, Local::Horse, 0.0, wants) };
    let has = (world.sim(seller).herd[HORSES] - BREEDING_STOCK).floor();
    // Nobody sells one for less than the meat on it.
    let sells = market::would_sell(world, seller, market::beasts(HORSES), rate);
    worth::seen(world, camp, Local::Horse, if sells { has } else { 0.0 }, wants);
    if dear || !sells {
        return;
    }
    let n = n.min(has);
    if n < 1.0 || !world.patronage_rng.gen_bool(SELLS) {
        return;
    }
    // Coin first, and food for what it doesn't cover.
    let (coin, food, got) = if worth::on(world) {
        // As many as the breeder lets go for what the buyer has.
        let (table, spare) = (worth::table(world, seller), spare_at_home(world, buyer).0);
        let bid = |k: u32| worth::terms(world, &table, seller, buyer, k as f32 * PRICE * rate, spare).map(|t| (k, t));
        let Some((k, (food, coin))) = (1..=n as u32).rev().find_map(bid) else {
            return worth::turned_down(world);
        };
        guilds::settle(world, buyer, seller, coin);
        worth::paid(world, &table, food, coin);
        (coin, food, k as f32)
    } else {
        let price = coin::price(world, buyer);
        let coin = guilds::settle(world, buyer, seller, n * PRICE * price);
        let owed = (n * PRICE - coin / price).max(0.0);
        let food = if owed > 0.0 { owed.min(spare_at_home(world, buyer).0) } else { 0.0 };
        (coin, food, ((coin / price + food) / PRICE).min(n))
    };
    world.holdings_mut(buyer).store -= food;
    crate::household::put(world, seller, food);
    if got <= 0.0 {
        return;
    }
    world.holdings_mut(seller).herd[HORSES] -= got;
    world.holdings_mut(keeper).herd[HORSES] += got;
    world.patronage.sellers.insert(seller, world.month);
    let (us, them) = (world.tribes[t].id, world.tribes[from].id);
    let tally = &mut world.stats.patronage;
    tally.horses_bought += got;
    tally.horse_coin += coin;
    tally.horse_food += food;
    if us != them {
        tally.horses_abroad += got;
        world.shift_relation(us, them, 0.01);
    }
    let held = world.sim(keeper).herd[HORSES];
    if held >= GREAT && world.patronage.told_stables.insert(keeper) {
        world.stats.patronage.great_stables += 1;
        let king = world.tribes[t].chief == Some(buyer);
        let whose = if king { format!(", chief of the {},", people(us)) } else { format!(" of the {}", people(us)) };
        let bred = if us != them { format!(", many bought from the {}", people(them)) } else { String::new() };
        let text = format!("{}{whose} kept {held:.0} horses in their stables{bred}", person(buyer));
        world.chronicle(ChronicleKind::Leadership, if king { 1 } else { 0 }, us, text);
    }
}

// ---- Gifts ----

/// Where a gift can go.
enum To {
    Monument(usize),
    Priest(SimId),
    Order(usize),
    Library(SimId),
    /// Baths, an arena, a forum or a temple (see `publicworks`).
    Work(usize),
}

/// What there is in a tribe to give to, for someone of this faith.
fn worthy(world: &World, t: usize, giver: SimId, faith: u32) -> Vec<To> {
    let tribe = &world.tribes[t];
    let mut to = Vec::new();
    if world.cfg.belief && faith != belief::NO_FAITH {
        let unfinished = tribe.cells.iter().copied().find(|&c| world.land.monument[c].is_some_and(|m| m.faith == faith && m.progress < 1.0));
        to.extend(unfinished.map(To::Monument));
        let priest = tribe.members.iter().copied().find(|&m| m != giver && free(world, m) && specialists::is_priest(world.sim(m)) && world.sim(m).faith == faith);
        to.extend(priest.map(To::Priest));
    }
    if guilds::on(world) {
        let order = world.guilds.iter().position(|g| g.ended.is_none() && g.kind == GuildKind::Scribal && g.tribe == tribe.id);
        to.extend(order.map(To::Order));
    }
    if world.libraries.iter().any(|l| l.tribe == tribe.id) {
        let scribe = tribe.members.iter().copied().find(|&m| m != giver && free(world, m) && specialists::is_scribe(world.sim(m)));
        to.extend(scribe.map(To::Library));
    }
    to.extend(publicworks::in_need(world, tribe.id).map(To::Work));
    to
}

fn gifts(world: &mut World, t: usize) {
    let members = world.tribes[t].members.clone();
    let devotion = world.tribes[t].customs[culture::FAITH];
    for &id in &members {
        let s = world.sim(id);
        if crate::living::is(world, id) || !free(world, id) || s.starvation > 0.0 || s.store + s.coin < GIVE_MEANS {
            continue;
        }
        let spare = means(world, id);
        if spare < GIVE_MEANS {
            continue;
        }
        let s = world.sim(id);
        let pious = if s.faith != belief::NO_FAITH { 0.5 + devotion } else { 0.5 };
        if !world.patronage_rng.gen_bool((GIVES * pious * s.t(Trait::Generosity) / 100.0).clamp(0.0, 1.0) as f64) {
            continue;
        }
        // Those with several gods give to each in turn.
        let god = pantheon::one_of(world, id);
        let mut to = worthy(world, t, id, god);
        if to.is_empty() {
            continue;
        }
        let to = to.swap_remove(crate::maths::pick(&mut world.patronage_rng, to.len()));
        give(world, t, id, god, to, (GIFT * spare).min(MOST_GIFT));
    }
}

fn give(world: &mut World, t: usize, giver: SimId, faith: u32, to: To, sum: f32) {
    let tribe = world.tribes[t].id;
    // Who is paid: a labourer for the temple, the priest or scribe, or the order.
    let payee = match to {
        To::Priest(p) | To::Library(p) => Some(p),
        To::Order(_) | To::Work(_) => None,
        To::Monument(_) => world.tribes[t]
            .members
            .iter()
            .copied()
            .filter(|&m| m != giver && free(world, m))
            .min_by(|&a, &b| world.sim(a).store.total_cmp(&world.sim(b).store).then(a.cmp(&b))),
    };
    let price = coin::price(world, giver);
    let mut put = 0.0;
    let coin = match (&to, payee) {
        (To::Work(w), _) => {
            let (coin, food) = publicworks::put_in(world, *w, giver, sum);
            put = food;
            coin
        }
        (To::Order(g), _) => {
            let coin = guilds::minted(world, giver).min(sum * price);
            banking::move_marks(world, Holder::Person(giver), Holder::House(*g), coin, None);
            world.holdings_mut(giver).coin -= coin;
            world.stats.guilds.coin_traded += coin;
            coin
        }
        (_, Some(p)) => guilds::settle(world, giver, p, sum * price),
        _ => return,
    };
    let food = if let To::Work(_) = to {
        put
    } else {
        let owed = sum - coin / price;
        let food = if owed > 0.0 { owed.min(spare_at_home(world, giver).0) } else { 0.0 };
        world.holdings_mut(giver).store -= food;
        food
    };
    let worth = coin / price + food;
    if worth <= 0.0 {
        return;
    }
    match to {
        To::Order(g) => {
            world.guilds[g].coffer += coin;
            world.guilds[g].larder += food;
            world.stats.guilds.guild_dues += food;
            world.stats.patronage.to_scribes += worth;
        }
        To::Monument(cell) => {
            let p = payee.expect("a labourer");
            crate::household::put(world, p, food);
            belief::endow(world, tribe, cell, p, worth);
            world.stats.patronage.to_temples += worth;
        }
        To::Priest(p) => {
            crate::household::put(world, p, food);
            world.stats.patronage.to_priests += worth;
        }
        To::Library(p) => {
            crate::household::put(world, p, food);
            world.stats.patronage.to_scribes += worth;
        }
        To::Work(_) => {}
    }
    world.holdings_mut(giver).prestige += HONOURED * worth;
    reputation::spoken_of(world, tribe, giver, None, (0.1 * worth).min(0.3));
    if faith != belief::NO_FAITH {
        for i in 0..world.tribes[t].members.len() {
            let m = world.tribes[t].members[i];
            let part = pantheon::share(world.sim(m), faith);
            if part > 0.0 {
                world.holdings_mut(m).grievance *= 1.0 - SOOTHED * part;
            }
        }
    }
    let tally = &mut world.stats.patronage;
    tally.gifts += 1;
    tally.gift_coin += coin;
    tally.gift_food += food;
    let first = tally.gifts == 1;
    if first || worth >= HANDSOME && telling(world, Deed::Gift, tribe) {
        let what = match to {
            To::Monument(_) => "to raise a monument",
            To::Priest(_) => "to the priest",
            To::Order(_) => "to the order of scribes",
            To::Library(_) => "to the library",
            To::Work(w) => publicworks::name_of(world, w),
        };
        let text = format!("{} of the {} gave {} {what}", person(giver), people(tribe), sums(world, coin, food));
        world.chronicle(ChronicleKind::Tribe, if first { 1 } else { 0 }, tribe, text);
    }
}

/// What was given, in words.
fn sums(world: &World, coin: f32, food: f32) -> String {
    let coin = (world.coins(coin) >= 0.5).then(|| format!("{pieces:.0} coin", pieces = world.coins(coin)));
    let food = (food >= 0.5).then(|| format!("{food:.0} months of food"));
    match (coin, food) {
        (Some(c), Some(f)) => format!("{c} and {f}"),
        (Some(c), None) => c,
        (None, Some(f)) => f,
        _ => "a little".into(),
    }
}

// ---- Weddings ----

/// Someone's family: themselves and their living parents.
fn family(world: &World, id: SimId) -> Vec<SimId> {
    let s = world.sim(id);
    let kin = s.mother.into_iter().chain(s.father).filter(|&p| world.sim(p).alive && world.sim(p).tribe == s.tribe);
    std::iter::once(id).chain(kin).collect()
}

/// A wedding in the active tribe. A family that marries a daughter above itself sends a
/// portion with her, as they do where a man has but one wife; where he may have
/// many, his family pays for her.
pub(crate) fn wed(world: &mut World, man: SimId, woman: SimId) {
    if !on(world) || !guilds::on(world) {
        return;
    }
    let above = world.sim(man).rank >= world.sim(woman).rank + ABOVE;
    let price = !above && world.tribe.customs[culture::POLYGYNY] >= 0.5;
    let (payer, taker) = if price { (man, woman) } else { (woman, man) };
    let payers = family(world, payer);
    let purse: f32 = payers.iter().map(|&p| guilds::purse(world, p)).sum();
    let head = *payers.last().expect("themselves at least");
    let open = 0.5 + world.sim(head).t(Trait::Generosity) / 100.0;
    let due = (PORTION * open * purse).min(purse);
    if due < TRIFLE {
        return;
    }
    // A bride's price goes to her parents, or to herself if she has none. A portion
    // goes with her to her husband's hearth.
    let takers = if price {
        let kin = family(world, taker);
        if kin.len() > 1 { kin[1..].to_vec() } else { kin }
    } else {
        vec![man]
    };
    let mut paid = 0.0;
    for (i, &p) in payers.iter().enumerate() {
        let part = due * guilds::purse(world, p) / purse;
        paid += guilds::settle(world, p, takers[i % takers.len()], part);
    }
    if paid <= 0.0 {
        return;
    }
    world.holdings_mut(head).prestige += 0.2 * paid;
    let tally = &mut world.stats.patronage;
    if price {
        tally.bride_prices += 1;
    } else {
        tally.dowries += 1;
    }
    tally.wedding_coin += paid;
    let tribe = world.tribe.id;
    if paid >= LAVISH_WEDDING && telling(world, Deed::Wedding, tribe) {
        let text = if price {
            format!("{}'s family of the {} paid {pieces:.0} coin for {} as a bride", person(man), people(tribe), person(woman), pieces = world.coins(paid))
        } else {
            format!("{} of the {} came to {} with a dowry of {pieces:.0} coin", person(woman), people(tribe), person(man), pieces = world.coins(paid))
        };
        world.chronicle(ChronicleKind::Tribe, 0, tribe, text);
    }
}

// ---- Burials ----

/// One of the active tribe's dead is laid in the ground with what their family
/// would not keep from them. Whatever they owed is paid already. Coin buried with
/// them is gone for good.
pub(crate) fn bury(world: &mut World, id: SimId) {
    let s = world.sim(id);
    if !on(world) || !s.is_born() || !s.is_adult() || s.store + s.coin < GRAVE_MEANS {
        return;
    }
    // Without kin there is nobody to choose what goes with them.
    if coin::next_of_kin(world, id).is_empty() {
        return;
    }
    let (coin, food) = (s.coin, s.store.max(0.0));
    if coin + food < GRAVE_MEANS {
        return;
    }
    let veneration = world.tribe.customs[culture::ANCESTORS];
    let devout = if s.faith != belief::NO_FAITH { world.tribe.customs[culture::FAITH] } else { 0.0 };
    let fond = (0.5 + s.t(Trait::Tradition) / 100.0).min(1.0);
    let lavish = world.patronage_rng.gen_range(0.0..1.0f32);
    let share = MOST_BURIED * lavish * veneration * (0.6 + 0.4 * devout) * fond;
    // More where the dead want for what they had, less where they are judged or reborn (see `afterlife`).
    let times = crate::afterlife::goods(world, id);
    let share = if times == 1.0 { share } else { (share * times).min(1.0) };
    let (coin, food) = (coin * share, (food * share * 0.5).min(MOST_FOOD_BURIED));
    if coin + food <= 0.1 {
        return;
    }
    crate::afterlife::buried(world, coin, food, times);
    banking::remove(world, Holder::Person(id), coin, Some(share));
    let s = world.sim_mut(id);
    s.coin -= coin;
    s.store -= food;
    // A splendid burial reflects on those who gave it.
    if let Some(&kin) = coin::next_of_kin(world, id).first() {
        world.holdings_mut(kin).prestige += 0.3 * (coin + food);
    }
    let tally = &mut world.stats.patronage;
    tally.grave_goods += 1;
    tally.grave_coin += coin;
    tally.grave_food += food;
    if coin + food >= LAVISH_TOMB {
        tally.lavish_tombs += 1;
        let first = tally.lavish_tombs == 1;
        let tribe = world.tribe.id;
        if !first && !telling(world, Deed::Tomb, tribe) {
            return;
        }
        let goods = sums(world, coin, food);
        let text = format!("The {} buried {} with {goods}, to lie with them for ever", people(tribe), person(id));
        world.chronicle(ChronicleKind::Tribe, if first { 2 } else { 0 }, tribe, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bosses::tests::world as tribe;
    use crate::world::Config;

    /// A tribe of fourteen led by the first, with coin among its people and nothing
    /// set aside; the second is rich and ambitious.
    fn world() -> (World, Vec<SimId>) {
        let (mut w, m) = tribe(14, 1);
        w.cfg.patronage = true;
        for &id in &m {
            let s = w.sim_mut(id);
            (s.store, s.grain, s.coin, s.patron, s.sits_out, s.starvation, s.grievance, s.prestige) = (0.0, 0.0, 0.0, None, false, 0.0, 1.0, 0.0);
            s.traits.set(Trait::Ambition, 80.0);
            s.traits.set(Trait::Generosity, 80.0);
        }
        w.tribe.chief = Some(m[0]);
        (w, m)
    }

    /// Put the active tribe back in its place, run `f` on it, and take it up again.
    fn settled(w: &mut World, f: impl Fn(&mut World)) {
        w.activate(0);
        f(w);
        w.activate(0);
    }

    #[test]
    fn whoever_is_played_does_not_trade_horses_or_endow_an_order() {
        for i in [0, 1] {
            let (mut w, m) = world();
            coined(&mut w, &m);
            w.cfg.horses = true;
            (w.sim_mut(m[0]).coin, w.sim_mut(m[0]).store) = (80.0, 60.0);
            w.sim_mut(m[1]).herd[HORSES] = 12.0;
            let g = guilds::form(&mut w, guilds::GuildKind::Scribal, m[2], &[]);
            crate::living::play_here(&mut w, m[i]);
            settled(&mut w, |w| for _ in 0..600 {
                stables(w, 0);
                if i == 0 { gifts(w, 0); }
            });
            assert_eq!(w.stats.patronage.horses_bought, 0.0);
            assert_eq!(w.guilds[g].coffer, 0.0);
        }
    }

    #[test]
    fn a_rich_commoner_feasts_their_neighbours_and_is_looked_up_to() {
        let (mut w, m) = world();
        (w.sim_mut(m[1]).store, w.sim_mut(m[1]).grain) = (60.0, 40.0);
        (w.cfg.brewing, w.sim_mut(m[1]).knows) = (true, tech::with(&[Tech::Brewing]));
        for _ in 0..600 {
            settled(&mut w, |w| feasts(w, 0));
            w.month += 1;
        }
        let t = &w.stats.patronage;
        assert!(t.feast_beer > 0.0, "{t:?}");
        assert!(t.feasts >= 1 && t.guests >= COMPANY as u32 && t.famine_feasts == 0, "{t:?}");
        assert!(w.sim(m[1]).store < 60.0 && w.sim(m[1]).prestige > 0.0);
        assert!(w.sim(m[5]).grievance < 1.0);
    }

    #[test]
    fn nobody_without_the_means_feasts_and_the_chief_is_not_counted() {
        let (mut w, m) = world();
        (w.sim_mut(m[0]).store, w.sim_mut(m[1]).store) = (60.0, FEAST_MEANS - 1.0);
        for _ in 0..600 {
            settled(&mut w, |w| feasts(w, 0));
            w.month += 1;
        }
        assert_eq!(w.stats.patronage.feasts, 0);
    }

    #[test]
    fn the_proud_who_feast_in_a_famine_are_held_to_account() {
        let (mut w, m) = world();
        w.cfg.crime = true;
        m.iter().for_each(|&x| w.sim_mut(x).starvation = 0.8);
        w.sim_mut(m[1]).starvation = 0.0;
        w.sim_mut(m[1]).store = 60.0;
        for _ in 0..600 {
            settled(&mut w, |w| feasts(w, 0));
            w.month += 1;
        }
        let t = &w.stats.patronage;
        assert!(t.famine_feasts >= 1 && t.famine_feasts == t.feasts, "{t:?}");
        assert!(w.sim(m[5]).grievance > 1.0 && w.sim(m[5]).grudges.iter().any(|g| g.against == m[1]));
    }

    #[test]
    fn switched_off_nobody_spends_and_nothing_is_drawn() {
        let (mut w, m) = world();
        w.cfg.patronage = false;
        m.iter().for_each(|&x| (w.sim_mut(x).store, w.sim_mut(x).coin) = (50.0, 20.0));
        let before = w.patronage_rng.clone();
        settled(&mut w, month);
        wed(&mut w, m[0], m[1]);
        w.sim_mut(m[2]).alive = false;
        bury(&mut w, m[2]);
        assert_eq!(w.patronage_rng, before);
        assert!(w.stats.patronage == Tally::default() && stable_room(&w, &m) == 0.0);
        assert!(!Config::bare().patronage);
    }

    /// Coin that everyone takes, and people who know it.
    fn coined(w: &mut World, m: &[SimId]) {
        (w.cfg.guilds, w.cfg.trade, w.cfg.camps) = (true, true, true);
        let camp = w.tribe.cells[0];
        m.iter().for_each(|&x| (w.sim_mut(x).knows, w.sim_mut(x).camp) = (tech::with(&[Tech::Coinage, Tech::Horsemanship]), camp));
    }

    #[test]
    fn a_family_pays_for_a_bride_or_sends_a_portion_with_their_daughter() {
        for (polygyny, above) in [(0.9, false), (0.1, false), (0.9, true)] {
            let (mut w, m) = world();
            coined(&mut w, &m);
            w.tribe.customs[culture::POLYGYNY] = polygyny;
            (w.sim_mut(m[1]).coin, w.sim_mut(m[2]).coin) = (20.0, 20.0);
            w.sim_mut(m[1]).rank = if above { 0.9 } else { 0.0 };
            w.sim_mut(m[2]).rank = 0.0;
            wed(&mut w, m[1], m[2]);
            let t = &w.stats.patronage;
            let price = polygyny >= 0.5 && !above;
            assert_eq!((t.bride_prices, t.dowries), (price as u32, !price as u32), "{polygyny} {above}");
            let (man, woman) = (w.sim(m[1]).coin, w.sim(m[2]).coin);
            assert!(t.wedding_coin > 0.0 && (man + woman - 40.0).abs() < 1e-3 && (man < 20.0) == price);
        }
    }

    #[test]
    fn a_chief_buys_horses_from_a_breeder_with_coin_and_keeps_them() {
        let (mut w, m) = world();
        coined(&mut w, &m);
        w.cfg.horses = true;
        (w.sim_mut(m[0]).coin, w.sim_mut(m[0]).store) = (80.0, 60.0);
        w.sim_mut(m[1]).herd[HORSES] = 12.0;
        for _ in 0..600 {
            settled(&mut w, |w| stables(w, 0));
            w.month += 1;
        }
        let t = &w.stats.patronage;
        assert!(t.horses_bought >= 1.0 && t.horse_coin > 0.0, "{t:?}");
        assert!(w.sim(m[0]).herd[HORSES] >= 1.0 && w.sim(m[1]).herd[HORSES] >= BREEDING_STOCK - 1e-3 && w.sim(m[1]).coin > 0.0);
        assert!((w.sim(m[0]).herd[HORSES] + w.sim(m[1]).herd[HORSES] - 12.0).abs() < 1e-3);
        assert!(stable_room(&w, &[m[1]]) >= BREEDS || w.month > REMEMBERED, "a breeder with buyers keeps more");
        assert!(stable_room(&w, &[m[0]]) > 0.0);
    }

    #[test]
    fn the_generous_give_to_their_order_and_are_honoured_for_it() {
        let (mut w, m) = world();
        coined(&mut w, &m);
        w.sim_mut(m[1]).coin = 30.0;
        let tribe = w.tribe.id;
        w.guilds.push(guilds::Guild { kind: GuildKind::Scribal, master: m[2], members: vec![m[2]], tribe, cell: w.tribe.cells[0], coffer: 0.0, larder: 0.0, founded: 0, ended: None, peak: 1, masters: 1, deals: 0, profit: 0.0, strike_until: 0, loans: Vec::new(), ring: false });
        for _ in 0..600 {
            settled(&mut w, |w| gifts(w, 0));
            w.month += 1;
        }
        assert!(w.stats.patronage.gifts > 0 && w.guilds[0].coffer > 0.0);
        assert!(w.sim(m[1]).prestige > 0.0 && (w.sim(m[1]).coin + w.guilds[0].coffer - 30.0).abs() < 1e-3);
    }

    /// Have these live off what the patron has, at the patron's camp.
    fn follow(w: &mut World, patron: SimId, followers: &[SimId]) {
        let camp = w.sim(patron).camp;
        for &id in followers {
            let s = w.sim_mut(id);
            (s.patron, s.camp) = (Some(patron), camp);
        }
    }

    #[test]
    fn what_followers_eat_is_not_feasted_given_or_spent_on_horses() {
        for followed in [false, true] {
            let (mut w, m) = world();
            coined(&mut w, &m);
            w.cfg.horses = true;
            if followed {
                follow(&mut w, m[1], &m[2..]);
            }
            w.sim_mut(m[13]).herd[HORSES] = 12.0;
            let tribe = w.tribe.id;
            w.guilds.push(guilds::Guild { kind: GuildKind::Scribal, master: m[2], members: vec![m[2]], tribe, cell: w.tribe.cells[0], coffer: 0.0, larder: 0.0, founded: 0, ended: None, peak: 1, masters: 1, deals: 0, profit: 0.0, strike_until: 0, loans: Vec::new(), ring: false });
            for _ in 0..600 {
                w.sim_mut(m[1]).store = 40.0;
                w.tribe.chief = Some(m[0]);
                settled(&mut w, |w| {
                    feasts(w, 0);
                    gifts(w, 0);
                });
                w.sim_mut(m[1]).store = 40.0;
                w.tribe.chief = Some(m[1]);
                settled(&mut w, |w| stables(w, 0));
                w.month += 1;
            }
            let t = &w.stats.patronage;
            assert_eq!([t.feasts > 0, t.gifts > 0, t.horses_bought > 0.0], [!followed; 3], "{t:?}");
        }
    }

    #[test]
    fn a_feast_called_off_loses_no_food() {
        let (mut w, m) = world();
        coined(&mut w, &m);
        // A little of the host's own, and a little more to be bought.
        (w.sim_mut(m[1]).store, w.sim_mut(m[1]).coin, w.sim_mut(m[2]).store) = (5.0, 20.0, 5.0);
        let guests: Vec<SimId> = m[2..].iter().copied().cycle().take(40).collect();
        w.activate(0);
        let had = spare_at_home(&w, m[1]).0 + spare_at_home(&w, m[2]).0;
        assert!(had > 0.0 && had < 0.5 * FARE * 40.0, "{had}");
        give_feast(&mut w, 0, m[1], Some(m[0]), &guests, false);
        assert_eq!(w.stats.patronage.feasts, 0);
        assert!(w.sim(m[2]).store < 5.0 && w.sim(m[1]).coin < 20.0, "some was bought");
        assert!((w.sim(m[1]).store + w.sim(m[2]).store - 10.0).abs() < 1e-4);
    }

    #[test]
    fn a_seller_keeps_what_their_household_and_followers_live_on() {
        let (mut w, m) = world();
        coined(&mut w, &m);
        follow(&mut w, m[2], &m[4..]);
        w.sim_mut(m[1]).coin = 500.0;
        (w.sim_mut(m[2]).store, w.sim_mut(m[3]).store) = (40.0, 10.0);
        w.activate(0);
        let spare = spare_at_home(&w, m[3]).0;
        assert!(spare > 0.0 && spare_at_home(&w, m[2]).0 == 0.0);
        let (food, _) = provide_from(&mut w, 0, m[1], 0.0, 100.0);
        assert!((food - spare).abs() < 1e-4 && (w.sim(m[3]).store - (10.0 - spare)).abs() < 1e-4, "{food} {spare}");
        assert_eq!(w.sim(m[2]).store, 40.0, "the larger store is spoken for");
        // With more than theirs live on, they sell the rest of it and no more.
        w.sim_mut(m[2]).store = 100.0;
        let spare = spare_at_home(&w, m[2]).0;
        assert!(spare > 0.0 && spare < 100.0);
        let (food, _) = provide_from(&mut w, 0, m[1], 0.0, 200.0);
        assert!((w.sim(m[2]).store - (100.0 - spare)).abs() < 1e-3 && (food - spare).abs() < 1e-3);
    }

    #[test]
    fn coin_goes_with_the_dead_into_the_ground() {
        let (mut w, m) = world();
        w.tribe.customs[culture::ANCESTORS] = 1.0;
        for &id in &m[2..8] {
            w.sim_mut(id).coin = 20.0;
            let child = m[9];
            w.sim_mut(id).children = vec![child];
            bury(&mut w, id);
        }
        let t = &w.stats.patronage;
        assert!(t.grave_goods > 0 && t.grave_coin > 0.0, "{t:?}");
        let left: f32 = m[2..8].iter().map(|&x| w.sim(x).coin).sum();
        assert!((left + t.grave_coin - 120.0).abs() < 1e-3);
    }
}
