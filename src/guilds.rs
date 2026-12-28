//! Coins, and those who band together over their work: guilds of craftsmen,
//! orders of scribes, and merchant houses.
//!
//! Where people come to market someone may think of paying with pieces of metal
//! of a known worth (see `tech`). Food goes off and is heavy; coins are neither,
//! so whoever has more food than they could eat puts some of it into coin, and
//! from then on land, slaves, ransoms, debts and wages can be paid with it. The
//! hungry still want food. Nobody ever eats a coin: it is worth what someone
//! will give for it, and that depends on where they are (see `trade::Prices`).
//!
//! Craftsmen of a town set up a guild. They pay it dues, it feeds those of them
//! who go hungry, they learn from each other, and if a harsh chief drives them
//! too far they stop work together, or leave together for a friendlier town.
//! The learned have an order that takes no notice of borders: what its people
//! know in one tribe they teach each other in the next, whether or not the two
//! are at war. And the rich put their coin together in a merchant house, which
//! buys where things are cheap and sells where they are dear.
//!
//! All of them have a say in who becomes chief, and the head of a rich house may
//! take the seat themselves.
//!
//! Everything here draws from `World::guild_rng`.

use crate::crime;
use crate::reputation;
use crate::cloth;
use crate::eras;
use crate::camp::NO_CAMP;
use crate::combat;
use crate::banking::{self, Holder, Marks};
use crate::coin;
use crate::culture;
use crate::farm;
use crate::food;
use crate::genes::Trait;
use crate::interest::{self, Lender};
use crate::intertribal;
use crate::marriage;
use crate::mining;
use crate::money;
use crate::ores;
use crate::nobility;
use crate::pricefix;
use crate::settled;
use crate::sim::{Sim, SimId};
use crate::skills;
use crate::slavers;
use crate::social;
use crate::specialists;
use crate::speculation;
use crate::tech::{self, Artifact, Tech};
use crate::trade;
use crate::urban::{self, Tier};
use crate::violence::{self, Cause};
use crate::warbands;
use crate::worth;
use crate::world::{ChronicleKind, Tribe, World, people, person};
use crate::writing;
use rand::Rng;
use std::collections::{BTreeMap, HashMap};

/// Food in a store below which nobody thinks of putting any into coin, months of
/// everyone's needs they keep back, share of the rest that they part with in a
/// month, and coin from which they have enough of it.
const MINT_LEAST: f32 = 6.0;
const RESERVE: f32 = 5.0;
const MINT_SHARE: f32 = 0.1;
const MOST_HOARD: f32 = 12.0;
/// Coin from which an employer gives a specialist some besides their food, and how much.
const OPEN_HANDED: f32 = 2.0;
const STIPEND: f32 = 0.05;

/// Most people in a guild or a house, and in an order, which spans tribes.
pub const MAX_GUILD: usize = 12;
const MAX_ORDER: usize = 16;
/// Monthly chance that those who could found a craft guild, an order or a house do.
const FOUND_CRAFT: f64 = 0.04;
const FOUND_ORDER: f64 = 0.03;
const FOUND_HOUSE: f64 = 0.06;
/// Monthly chance that each takes in someone else who would do, at home and,
/// for an order, in each tribe next to its people.
pub(crate) const TAKE_IN: f64 = 0.12;
const TAKE_IN_ABROAD: f64 = 0.04;
/// Skill at making things from which a craftsman counts as one.
const SKILLED: f32 = 0.35;
/// Cleverness for which an order takes in someone who can't write yet.
const PROMISING: f32 = 70.0;

/// Share of what a guild craftsman earns that goes to the guild, and how much
/// faster they work for being in it.
pub const DUES: f32 = 0.15;
const PACE: f32 = 1.15;
/// What a chief gives an order in their tribe each month, in coin or in food,
/// and what they must have for it.
const PATRONAGE: f32 = 0.1;
const PATRON_COIN: f32 = 1.0;
const PATRON_FOOD: f32 = 5.0;
/// Hunger from which a guild feeds its own, share of its larder that goes off in
/// a month, and months of food for each member that it keeps.
const NEEDY: f32 = 0.1;
const LARDER_SPOILS: f32 = 0.03;
const LARDER_KEEPS: f32 = 1.0;
/// How much sooner a master teaches someone of their own guild, and a child of one.
const GUILD_FAVOUR: f32 = 1.5;
const SPONSORED: f32 = 1.0;

/// Discontent from which a craft guild stops work, the monthly chance that it
/// does, for how long, and how long it takes until they would again.
const FED_UP: f32 = 0.5;
const STRIKE: f64 = 0.04;
const STRIKE_MONTHS: u32 = 3;
const BETWEEN_STRIKES: u32 = 48;
/// Monthly chance in the year after a strike that got them nothing that they leave.
const LEAVE_TOWN: f64 = 0.15;
/// How a strike looks on the chief.
const STRIKE_SHAME: f32 = 1.0;

/// Monthly chance that someone of an order learns something from another in it
/// who lives in a different tribe.
const LETTERS: f64 = 0.03;
/// What the people of an order teach each other.
const SHARED: [Tech; 8] = [Tech::Writing, Tech::Calendar, Tech::Physic, Tech::Masonry, Tech::BronzeWeapon, Tech::Ironworking, Tech::Copperworking, Tech::Steelworking];

/// Coin it takes to found a merchant house, others it takes, and the share of
/// their own coin that people put into one.
const CAPITAL: f32 = 2.0;
const PARTNERS: usize = 2;
pub(crate) const STAKE: f32 = 0.6;
/// Coin below which a house asks its people for more, or gives up.
const BANKRUPT: f32 = 1.0;
const GIVE_UP: f64 = 0.05;
/// Most a house lends one customer, share of what it has that it lends, how
/// friendly another tribe must be, and months after which it stops asking.
const MOST_LENT: f32 = 3.0;
pub(crate) const LENDS: f32 = 0.3;
const TRUSTED: f32 = 0.1;
const LOAN_MONTHS: u32 = 24;
/// How much a bad debt sours relations with the debtor's tribe.
const BAD_DEBT: f32 = 0.05;
/// Profits that people talk about.
const FORTUNE: f32 = 25.0;

/// Coin a house must be worth for its head to be taken for a chief, and how much
/// more support it buys them.
const PATRICIAN: f32 = 8.0;
pub const HIRED_HANDS: f32 = 1.3;
/// Most people a master speaks for when a chief is chosen.
const MOST_VOICES: usize = 6;
/// How much masters would like one of their own to lead, and mind a harsh one.
const OUR_OWN: f32 = 0.6;
const HATES_HARSH: f32 = 0.8;
/// The same for whether they resist someone who claims the seat, and how much a
/// fortune does to win people over.
const STANDS_BY: f32 = 0.3;
const WARY_OF_HARSH: f32 = 0.6;
const BOUGHT: f32 = 0.2;

/// How far a boss can scare someone whose guild stands behind them.
const EXPOSED: f32 = 0.6;
/// Monthly chance that a guild does something about a boss its people pay, what
/// it offers for them to be left alone, and for how long whoever loses a fight
/// over it is laid up.
const CONFRONT: f64 = 0.08;
const HUSH_MONEY: f32 = 0.6;
const LAID_UP: u32 = 2;
const HUMBLED: f32 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuildKind {
    Craft,
    Scribal,
    Merchant,
    /// Those who deal in slaves (see `slavers`).
    Slaver,
}

impl GuildKind {
    pub fn name(self) -> &'static str {
        match self {
            GuildKind::Craft => "craft guild",
            GuildKind::Scribal => "scribal order",
            GuildKind::Merchant => "merchant house",
            GuildKind::Slaver => "slavers' guild",
        }
    }
}

/// Coin someone owes a merchant house.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loan {
    pub debtor: SimId,
    pub owed: f32,
    pub since: u32,
}

/// Craftsmen, scribes or merchants who hold together.
#[derive(Clone, Debug)]
pub struct Guild {
    pub kind: GuildKind,
    pub master: SimId,
    /// The master among them.
    pub members: Vec<SimId>,
    /// Where the master lives: an order has people elsewhere.
    pub tribe: u32,
    pub cell: usize,
    /// Its coin, and food it was paid in dues.
    pub coffer: f32,
    pub larder: f32,
    pub founded: u32,
    pub ended: Option<u32>,
    pub peak: u16,
    /// Masters it has had.
    pub masters: u16,
    /// Journeys a house has made, or things an order's people taught each other,
    /// and what a house made by it.
    pub deals: u32,
    pub profit: f32,
    /// The month a strike ends or ended, 0 if there was none.
    pub strike_until: u32,
    pub loans: Vec<Loan>,
    /// True for a small informal slaving ring before it grows into a full guild.
    pub ring: bool,
}

/// What came of coins and guilds, over a run. Coin is counted by its usual worth
/// in months of food.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Food put into coin, coin that changed hands, that was taken by force, and
    /// that was buried with someone who had no heir.
    pub coin_minted: f32,
    pub coin_traded: f32,
    pub coin_looted: f32,
    pub coin_buried: f32,
    pub craft_formed: u32,
    pub scribal_formed: u32,
    pub merchant_formed: u32,
    pub slaver_formed: u32,
    /// Journeys of merchant houses, what they made by them, and guards they paid.
    pub arbitrage_trips: u32,
    pub arbitrage_profit: f32,
    pub guards_hired: u32,
    /// Coin that houses lent, and never saw again.
    pub lent: f32,
    pub bad_debts: f32,
    pub guild_dues: f32,
    /// Food that guilds gave to their own hungry.
    pub aid: f32,
    pub strikes: u32,
    pub migrations: u32,
    /// Crafts someone learned from a member of their order in another tribe.
    pub order_shares: u32,
    /// Bands of bandits a house paid to let its people pass.
    pub house_passages: u32,
    /// Heads of merchant houses who became chief.
    pub patrician_chiefs: u32,
    /// Times a guild paid off a boss or fought one for its people.
    pub boss_clashes: u32,
}

/// Whether there are coins and guilds: they come of markets, and so of trade.
pub fn on(world: &World) -> bool {
    world.cfg.guilds && trade::on(world)
}

// ---- Coin ----

/// Whether anyone grown in a tribe knows how to make coins and what they are worth.
pub fn tribe_has_coinage(world: &World, tribe: &Tribe) -> bool {
    let known = || tribe.members.iter().map(|&id| world.sim(id)).any(|s| s.alive && s.is_adult() && tech::knows(s.knows, Tech::Coinage));
    on(world) && if std::ptr::eq(tribe, &*world.tribe) { world.kept.ours(world, |x| &mut x.coinage, known) } else { known() }
}

/// The same for the tribe someone lives in, active or not.
pub(crate) fn reckons_in_coin(world: &World, id: SimId) -> bool {
    let home = world.sim(id).tribe;
    std::iter::once(&*world.tribe).chain(&world.tribes).find(|t| t.id == home).is_some_and(|t| tribe_has_coinage(world, t))
}

/// Whether someone takes coin: whoever's people know it, or, where that is for everyone to say, those who think that others do.
pub(crate) fn takes_coin(world: &World, id: SimId) -> bool {
    if money::on(world) { money::takes_coin(world, id) } else { reckons_in_coin(world, id) }
}

/// The coin someone could pay their neighbours with: none where nobody takes it. With other things that people take, those as well.
pub fn purse(world: &World, id: SimId) -> f32 {
    if money::on(world) { money::means(world, id) } else { minted(world, id) }
}

/// What someone has to pay with, whether or not anybody reckons in it.
pub(crate) fn purse_or_coin(world: &World, id: SimId) -> f32 {
    if money::on(world) { money::means(world, id) } else { world.sim(id).coin }
}

/// The coin alone that they could pay with, for what is put into a chest or staked.
pub(crate) fn minted(world: &World, id: SimId) -> f32 {
    if money::on(world) {
        return world.sim(id).coin;
    }
    let coin = world.sim(id).coin;
    if coin > 0.0 && on(world) && reckons_in_coin(world, id) { coin } else { 0.0 }
}

/// Someone pays another as much of a sum as they can in coin, if either of their
/// peoples uses it. Returns how much that was.
pub fn settle(world: &mut World, from: SimId, to: SimId, sum: f32) -> f32 {
    if money::on(world) {
        return money::settle(world, from, to, sum);
    }
    let banks = banking::on(world);
    if banks {
        money::handed_coin(world, 0.0);
    }
    let coin = sum.min(world.sim(from).coin);
    if coin <= 0.0 || from == to || !on(world) || !(reckons_in_coin(world, from) || reckons_in_coin(world, to)) {
        return 0.0;
    }
    if banks {
        let (value, paid) = banking::tender(world, Holder::Person(from), Holder::Person(to), to, sum);
        money::handed_coin(world, paid);
        world.stats.guilds.coin_traded += paid;
        return value;
    }
    world.holdings_mut(from).coin -= coin;
    world.holdings_mut(to).coin += coin;
    world.stats.guilds.coin_traded += coin;
    coin
}

/// The same, but the hungry are paid in coin only what the payer's `food` won't cover.
pub fn pay_coin(world: &mut World, from: SimId, to: SimId, sum: f32, food: f32) -> f32 {
    let sum = if world.sim(to).starvation > 0.0 { (sum - food).max(0.0) } else { sum };
    settle(world, from, to, sum)
}

/// How much more or less than usual a slave goes for where `holder` lives.
pub fn slave_index(world: &World, holder: SimId) -> f32 {
    if worth::on(world) {
        let camp = world.sim(holder).camp;
        let at = world.market_of.get(&camp).copied().unwrap_or(camp);
        return trade::going(world, at).slave;
    }
    if on(world) && reckons_in_coin(world, holder) { trade::going(world, world.sim(holder).camp).slave } else { 1.0 }
}

/// Those of the active tribe with more food put by than they and theirs could
/// eat put some of it into coin. It is spent on metal and on those who dig, smelt
/// and strike it, and the coin is worth what it cost.
fn mint(world: &mut World, adults: &[SimId]) {
    if mining::on(world) {
        // Where metal comes out of the ground, there are no coins without it.
        let spare = |world: &World, id: SimId| {
            let store = world.sim(id).store;
            if store < MINT_LEAST || !strikes(world, id) { 0.0 } else { (store - RESERVE * writing::need_of_all(world, id)).max(0.0) }
        };
        return mining::mint(world, adults, MOST_HOARD, spare);
    }
    for &id in adults {
        let s = world.sim(id);
        if s.store < MINT_LEAST || s.coin >= MOST_HOARD || s.starvation > 0.0 || s.is_bound(world.month) || !strikes(world, id) {
            continue;
        }
        let spare = s.store - RESERVE * writing::need_of_all(world, id);
        let food = (MINT_SHARE * spare).min(MOST_HOARD - s.coin);
        if food <= 0.0 {
            continue;
        }
        let s = world.sim_mut(id);
        s.store -= food;
        s.coin += food;
        world.stats.guilds.coin_minted += food;
    }
}

/// Whether someone would sooner have a coin than the month of food that goes into it.
fn strikes(world: &World, id: SimId) -> bool {
    if money::on(world) {
        return money::would_strike(world, id, true);
    }
    !worth::on(world) || worth::table(world, id).further() < worth::going(world, id).1
}

/// An employer who has coin enough gives a specialist who has been fed some of it.
pub fn stipend(world: &mut World, employer: SimId, id: SimId) {
    let (from, pay) = if coin::first(world) { (coin::PAYS_FROM, coin::PAYS) } else { (OPEN_HANDED, STIPEND) };
    if world.sim(employer).coin >= from && world.sim(id).starvation <= 0.0 {
        settle(world, employer, id, pay);
    }
}

/// Someone's coin goes to whoever inherits from them, themselves, or else to the
/// chief of the active tribe. Where they leave a spouse or other children in the
/// tribe, the heir has half and those share the rest. With nobody at all it is
/// buried with them.
pub fn bequeath(world: &mut World, dead: SimId, heir: Option<SimId>) {
    money::inherit(world, dead, heir);
    banking::estate(world, dead, heir);
    let mut marks = banking::take(world, Holder::Person(dead), world.sim(dead).coin, Some(1.0));
    let coin = std::mem::take(&mut world.holdings_mut(dead).coin);
    if coin <= 0.0 {
        return;
    }
    if coin::estates(world) {
        return coin::inherit(world, dead, heir, coin, marks);
    }
    let first = heir.or(world.tribe.chief).filter(|&h| h != dead && world.sim(h).alive);
    let d = world.sim(dead);
    let mut kin: Vec<SimId> = Vec::new();
    for k in marriage::mates(d).chain(d.children.iter().copied()) {
        let s = world.sim(k);
        if k != dead && Some(k) != first && s.alive && s.tribe == d.tribe && !kin.contains(&k) {
            kin.push(k);
        }
    }
    let shared = if first.is_some() { 0.5 * coin } else { coin };
    let mut left = coin;
    for (i, &k) in kin.iter().enumerate() {
        // With no heir the last of them has whatever rounding left.
        let part = if first.is_none() && i + 1 == kin.len() { left } else { shared / kin.len() as f32 };
        banking::put(world, Holder::Person(k), marks.share(part / left.max(f32::MIN_POSITIVE)));
        world.holdings_mut(k).coin += part;
        left -= part;
    }
    match first {
        Some(h) => {
            banking::put(world, Holder::Person(h), marks);
            world.holdings_mut(h).coin += left;
        }
        None if kin.is_empty() => {
            banking::discard(world, marks);
            world.stats.guilds.coin_buried += coin;
        }
        None => {}
    }
}

/// Raiders take a share of the coin that their victims have, and of what is in
/// the chests of guilds whose master is one of them. The party shares it, its
/// leader twice over.
pub fn loot(world: &mut World, victims: &[SimId], leader: SimId, party: &[SimId], share: f32) {
    if !on(world) {
        return;
    }
    let mut taken = 0.0;
    let mut marks = Marks::default();
    let own = ores::on(world);
    if own {
        ores::loot(world, victims, leader, party, share);
    }
    for &id in victims {
        let coin = world.sim(id).coin * share;
        marks.add(banking::take(world, Holder::Person(id), coin, Some(share)));
        world.holdings_mut(id).coin -= coin;
        taken += coin;
        if !own {
            money::take(world, id, share, leader);
        }
        if let Some(g) = led_by(world, id) {
            let coin = world.guilds[g].coffer * share;
            marks.add(banking::take(world, Holder::House(g), coin, Some(share)));
            world.guilds[g].coffer -= coin;
            taken += coin;
        }
    }
    let others: Vec<SimId> = party.iter().copied().filter(|&id| id != leader && world.sim(id).alive).collect();
    let part = taken / (others.len() + 2) as f32;
    let mut left = taken;
    for id in others {
        banking::put(world, Holder::Person(id), marks.share(part / left.max(f32::MIN_POSITIVE)));
        world.holdings_mut(id).coin += part;
        left -= part;
    }
    banking::put(world, Holder::Person(leader), marks);
    world.holdings_mut(leader).coin += left;
    world.stats.guilds.coin_looted += taken;
}

/// All the coin there is, in purses, chests and empty seats, and how many tribes use it.
pub fn money(world: &World) -> (f32, u32) {
    if !on(world) {
        return (0.0, 0);
    }
    let purses: f32 = world.population().map(|s| s.coin).sum();
    let chests: f32 = world.guilds.iter().filter(|g| g.ended.is_none()).map(|g| g.coffer).sum();
    let seats: f32 = world.vaults.values().map(|v| v.coin).sum();
    let mut coin = purses + chests + seats;
    if banking::on(world) {
        coin += banking::cash(world) + world.public_works.all.iter().map(|w| w.coin).sum::<f32>();
    }
    (coin, world.tribes.iter().filter(|t| tribe_has_coinage(world, t)).count() as u32)
}

// ---- Who belongs to what ----

/// The guild, order or house someone belongs to.
pub fn of(world: &World, id: SimId) -> Option<usize> {
    let g = world.sim(id).guild? as usize;
    (on(world) && world.guilds[g].ended.is_none()).then_some(g)
}

/// The one someone is master of.
pub fn led_by(world: &World, id: SimId) -> Option<usize> {
    of(world, id).filter(|&g| world.guilds[g].master == id)
}

/// The formal guild, order or house someone belongs to (proto-slaving rings excluded).
pub(crate) fn formal_of(world: &World, id: SimId) -> Option<usize> {
    of(world, id).filter(|&g| !world.guilds[g].ring)
}

/// The formal guild, order or house someone is master of (proto-slaving rings excluded).
pub(crate) fn formal_led_by(world: &World, id: SimId) -> Option<usize> {
    led_by(world, id).filter(|&g| !world.guilds[g].ring)
}

pub(crate) fn in_craft_guild(world: &World, id: SimId) -> Option<usize> {
    of(world, id).filter(|&g| world.guilds[g].kind == GuildKind::Craft)
}

/// Whether someone could belong to a guild at all.
fn free_to_join(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    !crate::living::is(world, id) && s.alive && s.is_adult() && s.bond.is_none() && !s.is_bound(world.month) && !warbands::in_gang(world, id)
}

/// Like `free_to_join`, but under `unfree` gang members may join or lead slaver rings and guilds.
pub(crate) fn free_to_join_kind(world: &World, kind: GuildKind, id: SimId) -> bool {
    let s = world.sim(id);
    let gang_ok = kind == GuildKind::Slaver && crate::unfree::on(world);
    s.alive && s.is_adult() && s.bond.is_none() && !s.is_bound(world.month) && (gang_ok || !warbands::in_gang(world, id))
}

/// Whether someone could lead one of this kind. A captain has other people to
/// look after, and so has a chief: only a merchant is both.
pub(crate) fn could_lead(world: &World, kind: GuildKind, id: SimId, chiefs: &[SimId]) -> bool {
    warbands::led_by(world, id).is_none() && (kind == GuildKind::Merchant || !chiefs.contains(&id))
}

/// Guilds that there are now of a tribe.
fn active(world: &World, tribe: u32) -> impl Iterator<Item = usize> + '_ {
    world.guilds.iter().enumerate().filter(move |(_, g)| g.ended.is_none() && g.tribe == tribe).map(|(i, _)| i)
}

/// How many craft guilds, orders, merchant houses and guilds of slavers there are
/// now, and how many people belong to one.
pub fn count(world: &World) -> ([u32; 4], u32) {
    let (mut kinds, mut members) = ([0; 4], 0);
    for g in world.guilds.iter().filter(|g| g.ended.is_none()) {
        kinds[g.kind as usize] += 1;
        members += g.members.len() as u32;
    }
    (kinds, members)
}

/// Someone leaves their guild. Whether it goes on without them is settled in `upkeep`.
pub fn leave(world: &mut World, id: SimId) {
    if let Some(g) = world.holdings_mut(id).guild.take() {
        world.guilds[g as usize].members.retain(|&m| m != id);
    }
}

pub(crate) fn join(world: &mut World, g: usize, id: SimId) {
    world.holdings_mut(id).guild = Some(g as u32);
    let guild = &mut world.guilds[g];
    guild.members.push(id);
    guild.peak = guild.peak.max(guild.members.len() as u16);
}

/// A guild is no more, and everything it has is shared out among whoever is left.
pub(crate) fn disband(world: &mut World, g: usize) {
    banking::house_ended(world, g);
    let members = std::mem::take(&mut world.guilds[g].members);
    let left: Vec<SimId> = members.iter().copied().filter(|&m| world.sim(m).alive).collect();
    for m in members {
        world.holdings_mut(m).guild = None;
    }
    let month = world.month;
    let mut marks = banking::take(world, Holder::House(g), world.guilds[g].coffer, Some(1.0));
    let guild = &mut world.guilds[g];
    guild.ended = Some(month);
    let (coin, mut food) = (std::mem::take(&mut guild.coffer), std::mem::take(&mut guild.larder));
    let bad: f32 = std::mem::take(&mut guild.loans).iter().map(|l| l.owed).sum();
    let (tribe, master) = (guild.tribe, guild.master);
    world.stats.guilds.bad_debts += bad;
    food += speculation::wind_up(world, g);
    let chief = std::iter::once(&*world.tribe).chain(&world.tribes).find(|t| t.id == tribe).and_then(|t| t.chief);
    let heirs = if left.is_empty() { [Some(master), chief].into_iter().flatten().find(|&x| world.sim(x).alive).into_iter().collect() } else { left };
    let heirs = if heirs.is_empty() && coin::estates(world) { coin::next_of_kin(world, master) } else { heirs };
    if heirs.is_empty() {
        banking::discard(world, std::mem::take(&mut marks));
        world.stats.guilds.coin_buried += coin;
    }
    for (i, &h) in heirs.iter().enumerate() {
        banking::put(world, Holder::Person(h), marks.share(1.0 / (heirs.len() - i) as f32));
        world.holdings_mut(h).coin += coin / heirs.len() as f32;
        crate::household::put(world, h, food / heirs.len() as f32);
    }
}

/// The craft guilds and merchant houses of a conquered people are broken up. An
/// order goes on: its people have friends elsewhere.
pub fn conquered(world: &mut World, members: &[SimId]) {
    for &id in members {
        if of(world, id).is_none_or(|g| world.guilds[g].kind == GuildKind::Scribal) {
            continue;
        }
        if let Some(g) = led_by(world, id) {
            disband(world, g);
        }
        leave(world, id);
    }
}

/// Once a month, with every tribe in its place: guilds lose their dead, those who
/// were bound or driven out, and unless they are an order those who live in
/// another tribe than their master, and find a new master if they must. Then
/// those who have had enough of their chief leave, and orders look abroad.
pub fn upkeep(world: &mut World) {
    if !on(world) || world.guilds.iter().all(|g| g.ended.is_some()) {
        return;
    }
    let mut home: HashMap<SimId, u32> = Default::default();
    for g in world.guilds.iter().filter(|g| g.ended.is_none()) {
        home.extend(g.members.iter().map(|&m| (m, u32::MAX)));
    }
    for t in world.tribes.iter().filter(|t| t.outcast.is_none()) {
        for m in &t.members {
            if let Some(h) = home.get_mut(m) {
                *h = t.id;
            }
        }
    }
    let chiefs: Vec<SimId> = world.tribes.iter().filter_map(|t| t.chief).collect();
    for g in 0..world.guilds.len() {
        if world.guilds[g].ended.is_none() {
            settle_members(world, g, &home, &chiefs);
        }
    }
    for g in 0..world.guilds.len() {
        if world.guilds[g].ended.is_none() {
            match world.guilds[g].kind {
                GuildKind::Craft => {
                    if settled::on(world) {
                        fade(world, g);
                    }
                    if world.guilds[g].ended.is_none() {
                        leave_town(world, g);
                    }
                }
                GuildKind::Scribal => correspond(world, g),
                GuildKind::Merchant | GuildKind::Slaver => {}
            }
        }
    }
}

/// A craft guild with no settlement, no buyers or too few left who live by the
/// craft goes on a while on old habit, and then is no more.
fn fade(world: &mut World, g: usize) {
    let lasts = settled::still_a_guild(world, world.guilds[g].cell, &world.guilds[g].members);
    if lasts {
        world.thin_guilds.remove(&g);
        return;
    }
    let months = world.thin_guilds.entry(g).or_default();
    *months += 1;
    if *months >= settled::FADES {
        disband(world, g);
    }
}

fn settle_members(world: &mut World, g: usize, home: &HashMap<SimId, u32>, chiefs: &[SimId]) {
    let (kind, old) = (world.guilds[g].kind, world.guilds[g].master);
    // Nobody has two seats: whoever now sits elsewhere is off this one's list.
    let ours = |id: SimId| world.sim(id).guild == Some(g as u32);
    let place = |id: SimId| home.get(&id).copied().filter(|&h| h != u32::MAX && ours(id) && free_to_join_kind(world, kind, id));
    let left: Vec<(SimId, u32)> = world.guilds[g].members.iter().filter_map(|&m| place(m).map(|h| (m, h))).collect();
    let master = left.iter().copied().find(|x| x.0 == old && could_lead(world, kind, old, chiefs));
    // Without a master a guild is where most of its people are.
    let many = |h: u32| left.iter().filter(|x| x.1 == h).count();
    let at = master.map(|x| x.1).or_else(|| left.iter().map(|x| x.1).reduce(|x, y| if many(y) > many(x) { y } else { x }));
    let stay: Vec<SimId> = left.iter().filter(|x| kind == GuildKind::Scribal || Some(x.1) == at).map(|x| x.0).collect();
    for m in world.guilds[g].members.clone() {
        if !stay.contains(&m) && world.sim(m).guild == Some(g as u32) {
            world.holdings_mut(m).guild = None;
        }
    }
    // Those they lose take nothing with them.
    world.guilds[g].members = stay.clone();
    let next = master.map(|x| x.0).or_else(|| successor(world, kind, old, &stay, chiefs));
    let Some(next) = next.filter(|_| stay.len() >= 2) else {
        // Whoever is left has what there is.
        disband(world, g);
        return;
    };
    let guild = &mut world.guilds[g];
    guild.master = next;
    guild.tribe = home[&next];
    guild.cell = world.sims[next as usize].camp;
    if next != old {
        guild.masters += 1;
        if guild.peak >= 4 {
            let label = if guild.ring { "slaving ring" } else { kind.name() };
            let (tribe, text) = (guild.tribe, format!("{} became master of the {label} of {}", person(next), person(old)));
            world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
        }
    }
}

/// Who follows a master: the best at the craft, the cleverest who can write, or
/// for a house its richest, those close to the old head first.
fn successor(world: &World, kind: GuildKind, old: SimId, members: &[SimId], chiefs: &[SimId]) -> Option<SimId> {
    let score = |id: SimId| {
        let s = world.sim(id);
        match kind {
            GuildKind::Craft => s.skills[skills::CRAFTING] + specialists::is_smith(s) as u32 as f32,
            GuildKind::Scribal => s.t(Trait::Intelligence) / 100.0 + writing::literate(s) as u32 as f32,
            GuildKind::Merchant | GuildKind::Slaver => {
                let kin = if social::close_kin(s, world.sim(old)) { MOST_HOARD } else { 0.0 };
                if kind == GuildKind::Slaver && crate::unfree::on(world) {
                    let boss = if crate::vice::keeps_a_house(world, id) || crate::bosses::gang_of(world, id).is_some() { 2.0 } else { 0.0 };
                    s.coin + 0.1 * crime::wealth(world, id) + boss + kin
                } else {
                    s.coin + kin
                }
            }
        }
    };
    let could = members.iter().copied().filter(|&id| could_lead(world, kind, id, chiefs));
    could.reduce(|x, y| if score(y) > score(x) { y } else { x })
}

// ---- A month at home ----

/// A month of coins and guilds in the active tribe.
pub fn month(world: &mut World) {
    if !on(world) || world.tribe.outcast.is_some() {
        return;
    }
    let adults: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
    let coins = tribe_has_coinage(world, &world.tribe);
    if coins {
        mint(world, &adults);
    }
    if coins || money::on(world) {
        coin::bread(world);
    }
    for g in active(world, world.tribe.id).collect::<Vec<_>>() {
        match world.guilds[g].kind {
            GuildKind::Craft => {
                recruit(world, &adults, g, is_craftsman);
                down_tools(world, g);
            }
            GuildKind::Scribal => {
                recruit(world, &adults, g, |world, id| writing::literate(world.sim(id)));
                patronage(world, g);
            }
            GuildKind::Merchant => {
                let master = world.guilds[g].master;
                recruit(world, &adults, g, |world, id| world.sim(id).coin > 0.0 && close_to(world, master, id));
                collect_debts(world, g);
                keep_afloat(world, g);
            }
            GuildKind::Slaver => recruit(world, &adults, g, |w, id| slavers::would_join(w, g, id)),
        }
        if world.guilds[g].ended.is_none() {
            aid(world, g);
            coin::share_out(world, g);
            confront_bosses(world, g);
        }
    }
    let mut camps: BTreeMap<usize, Vec<SimId>> = BTreeMap::new();
    for &id in &adults {
        let s = world.sim(id);
        if s.guild.is_none() && s.camp != NO_CAMP && free_to_join(world, id) {
            camps.entry(s.camp).or_default().push(id);
        }
    }
    for (cell, there) in camps {
        found_craft_guild(world, cell, &there);
        if coins {
            found_house(world, cell, &there);
            if !crate::unfree::on(world) {
                found_slavers(world, cell, &there);
            }
        }
    }
    if crate::unfree::on(world) {
        let mut slaver_camps: BTreeMap<usize, Vec<SimId>> = BTreeMap::new();
        for &id in &adults {
            let s = world.sim(id);
            if !crate::living::is(world, id) && s.guild.is_none() && s.camp != NO_CAMP && free_to_join_kind(world, GuildKind::Slaver, id) {
                slaver_camps.entry(s.camp).or_default().push(id);
            }
        }
        for (cell, there) in slaver_camps {
            found_slavers_unfree(world, cell, &there, coins);
        }
    }
    found_order(world, &adults);
}

/// Whether someone makes things for a living, or well enough to.
pub(crate) fn is_craftsman(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    let knows = || tech::knows(s.knows, Tech::Masonry) || cloth::on(world) && tech::knows(s.knows, Tech::Weaving) || Artifact::ALL.into_iter().any(|a| tech::knows(s.knows, a.tech()));
    !specialists::is_priest(s) && !specialists::is_scribe(s) && (specialists::is_smith(s) || world.cfg.skills && s.skills[skills::CRAFTING] >= SKILLED) && knows()
}

/// Whether someone would go into business with another: kin, and their clients.
fn close_to(world: &World, head: SimId, id: SimId) -> bool {
    id != head && (social::close_kin(world.sim(head), world.sim(id)) || social::patrons_of(world, id).any(|p| p == head))
}

/// A guild takes in one more person who would do and lives where its master does.
fn recruit(world: &mut World, adults: &[SimId], g: usize, would_do: impl Fn(&World, SimId) -> bool) {
    let guild = &world.guilds[g];
    let (kind, cell) = (guild.kind, guild.cell);
    let most = if kind == GuildKind::Scribal { MAX_ORDER } else if guild.ring { slavers::MAX_RING } else { MAX_GUILD };
    if guild.members.len() >= most || !world.guild_rng.gen_bool(TAKE_IN) {
        return;
    }
    let could = |&id: &SimId| {
        let s = world.sim(id);
        !crate::living::is(world, id) && s.guild.is_none() && (kind == GuildKind::Scribal || s.camp == cell) && free_to_join_kind(world, kind, id) && would_do(world, id)
    };
    let best = |x: SimId, y: SimId| if world.sim(y).skills[skills::CRAFTING] > world.sim(x).skills[skills::CRAFTING] { y } else { x };
    if let Some(id) = adults.iter().copied().filter(could).reduce(best) {
        join(world, g, id);
        if matches!(kind, GuildKind::Merchant | GuildKind::Slaver) {
            put_in(world, g, id);
        }
    }
}

/// Someone puts part of their coin into the house.
pub(crate) fn put_in(world: &mut World, g: usize, id: SimId) {
    let coin = STAKE * world.sim(id).coin;
    banking::move_marks(world, Holder::Person(id), Holder::House(g), coin, None);
    world.holdings_mut(id).coin -= coin;
    world.guilds[g].coffer += coin;
}

pub(crate) fn form(world: &mut World, kind: GuildKind, master: SimId, others: &[SimId]) -> usize {
    let g = world.guilds.len();
    let mut members = vec![master];
    members.extend(others.iter().take(MAX_GUILD - 1));
    for &m in &members {
        world.holdings_mut(m).guild = Some(g as u32);
    }
    world.guilds.push(Guild {
        kind,
        master,
        peak: members.len() as u16,
        members,
        tribe: world.tribe.id,
        cell: world.sim(master).camp,
        coffer: 0.0,
        larder: 0.0,
        founded: world.month,
        ended: None,
        masters: 1,
        deals: 0,
        profit: 0.0,
        strike_until: 0,
        loans: Vec::new(),
        ring: false,
    });
    let tribe = world.tribe.id;
    let first = !world.guilds[..g].iter().any(|x| x.kind == kind);
    let (who, theirs) = (person(master), people(tribe));
    let text = match kind {
        GuildKind::Craft => format!("The craftsmen of the {theirs} formed a guild under {who}"),
        GuildKind::Scribal => format!("{who} founded an order of scribes among the {theirs}"),
        GuildKind::Merchant => format!("{who} of the {theirs} founded a merchant house"),
        GuildKind::Slaver => format!("{who} of the {theirs} and their partners set up a guild to trade in slaves"),
    };
    let tail = if first { ", the first anywhere" } else { "" };
    world.chronicle(ChronicleKind::Leadership, if first { 2 } else { 1 }, tribe, text + tail);
    let tally = &mut world.stats.guilds;
    match kind {
        GuildKind::Craft => tally.craft_formed += 1,
        GuildKind::Scribal => tally.scribal_formed += 1,
        GuildKind::Merchant => tally.merchant_formed += 1,
        GuildKind::Slaver => tally.slaver_formed += 1,
    }
    g
}

/// Forms an informal proto-slaving ring anchored in a gang, tavern, gaming house or market.
pub(crate) fn form_ring(world: &mut World, master: SimId, others: &[SimId], anchor: slavers::Anchor) -> usize {
    let g = world.guilds.len();
    let mut members = vec![master];
    members.extend(others.iter().take(slavers::MAX_RING - 1));
    for &m in &members {
        world.holdings_mut(m).guild = Some(g as u32);
    }
    world.guilds.push(Guild {
        kind: GuildKind::Slaver,
        master,
        peak: members.len() as u16,
        members,
        tribe: world.tribe.id,
        cell: world.sim(master).camp,
        coffer: 0.0,
        larder: 0.0,
        founded: world.month,
        ended: None,
        masters: 1,
        deals: 0,
        profit: 0.0,
        strike_until: 0,
        loans: Vec::new(),
        ring: true,
    });
    let tribe = world.tribe.id;
    let first = !world.guilds[..g].iter().any(|x| x.kind == GuildKind::Slaver);
    let (who, theirs) = (person(master), people(tribe));
    let single = world.guilds[g].members.len() == 2;
    let text = match anchor {
        slavers::Anchor::Gang => format!("{who} of the {theirs} and their gang began dealing in slaves"),
        slavers::Anchor::Tavern if single => format!("{who}, who kept a tavern among the {theirs}, and a regular began dealing in slaves"),
        slavers::Anchor::Tavern => format!("{who}, who kept a tavern among the {theirs}, and a ring of regulars began dealing in slaves"),
        slavers::Anchor::Gaming if single => format!("{who}, who kept a gaming house among the {theirs}, and a regular began dealing in slaves"),
        slavers::Anchor::Gaming => format!("{who}, who kept a gaming house among the {theirs}, and a ring of regulars began dealing in slaves"),
        slavers::Anchor::Market if single => format!("{who} of the {theirs} and a partner began dealing in slaves"),
        slavers::Anchor::Market => format!("{who} of the {theirs} and a few partners began dealing in slaves"),
    };
    let tail = if first { ", the first anywhere" } else { "" };
    world.chronicle(ChronicleKind::Leadership, if first { 2 } else { 1 }, tribe, text + tail);
    world.stats.guilds.slaver_formed += 1;
    world.stats.slavers.rings_formed += 1;
    g
}

/// Whether there is already such a guild of the active tribe at a parcel.
pub(crate) fn has_one(world: &World, kind: GuildKind, cell: usize) -> bool {
    active(world, world.tribe.id).any(|g| world.guilds[g].kind == kind && world.guilds[g].cell == cell)
}

/// Two craftsmen or more in a village or a town may set up a guild; where guilds
/// ask for more (see `settled`), several who live by their craft, with buyers.
fn found_craft_guild(world: &mut World, cell: usize, there: &[SimId]) {
    let asks = settled::on(world);
    let craftsmen: Vec<SimId> = there.iter().copied().filter(|&id| !crate::living::is(world, id) && is_craftsman(world, id) && (!asks || settled::lives_by_craft(world, id))).collect();
    let several = if asks { settled::SEVERAL } else { 2 };
    if craftsmen.len() < several || asks && !settled::workshop(world, cell) || urban::tier(world, cell) < Tier::Village || has_one(world, GuildKind::Craft, cell) || !world.guild_rng.gen_bool(FOUND_CRAFT) {
        return;
    }
    let chiefs: Vec<SimId> = world.tribe.chief.into_iter().collect();
    if let Some(master) = successor(world, GuildKind::Craft, craftsmen[0], &craftsmen, &chiefs) {
        let others: Vec<SimId> = craftsmen.into_iter().filter(|&id| id != master).collect();
        form(world, GuildKind::Craft, master, &others);
    }
}

/// Where there are letters, those who live by learning may found an order, unless
/// there is already one in the tribe that would have them.
fn found_order(world: &mut World, adults: &[SimId]) {
    if !world.cfg.writing || !adults.iter().any(|&id| writing::literate(world.sim(id))) {
        return;
    }
    let learned = |&id: &SimId| {
        let s = world.sim(id);
        s.guild.is_none() && free_to_join(world, id) && (writing::literate(s) || specialists::is_scribe(s) || specialists::is_priest(s))
    };
    let scholars: Vec<SimId> = adults.iter().copied().filter(learned).collect();
    let taken = adults.iter().any(|&id| of(world, id).is_some_and(|g| world.guilds[g].kind == GuildKind::Scribal));
    if taken || scholars.len() < 2 || !world.guild_rng.gen_bool(FOUND_ORDER) {
        return;
    }
    let chiefs: Vec<SimId> = world.tribe.chief.into_iter().collect();
    let master = successor(world, GuildKind::Scribal, scholars[0], &scholars, &chiefs).filter(|&m| writing::literate(world.sim(m)));
    if let Some(master) = master {
        let others: Vec<SimId> = scholars.into_iter().filter(|&id| id != master).collect();
        form(world, GuildKind::Scribal, master, &others);
    }
}

/// Where custom holds with slavery, those who own people or would like to may go
/// into the trade together, at a market that has nobody in it yet.
fn found_slavers(world: &mut World, cell: usize, there: &[SimId]) {
    if !slavers::on(world) || !slavers::lawful(world, &world.tribe) || !trade::is_market(world, cell) || has_one(world, GuildKind::Slaver, cell) {
        return;
    }
    // Whoever has just joined another house is no longer free to.
    let dealers: Vec<SimId> = there.iter().copied().filter(|&id| world.sim(id).guild.is_none() && slavers::would_deal(world, id)).collect();
    if dealers.len() < 2 || !world.vice_rng.gen_bool(crate::unfree::slaver_found(world, slavers::FOUND)) {
        return;
    }
    let chiefs: Vec<SimId> = world.tribe.chief.into_iter().collect();
    let master = successor(world, GuildKind::Slaver, dealers[0], &dealers, &chiefs).filter(|&m| world.sim(m).coin >= slavers::CAPITAL);
    if let Some(master) = master {
        let others: Vec<SimId> = dealers.into_iter().filter(|&id| id != master).take(slavers::PARTNERS).collect();
        let g = form(world, GuildKind::Slaver, master, &others);
        for id in std::iter::once(master).chain(others) {
            put_in(world, g, id);
        }
    }
}

/// Under `unfree`, tries a full coined slavers' guild at a market first, and
/// otherwise lets a gang, tavern/gaming house or market circle start a proto-ring.
fn found_slavers_unfree(world: &mut World, cell: usize, there: &[SimId], coins: bool) {
    if !slavers::on(world) || !slavers::lawful(world, &world.tribe) || has_one(world, GuildKind::Slaver, cell) {
        return;
    }
    if coins && trade::is_market(world, cell) {
        let dealers: Vec<SimId> = there.iter().copied().filter(|&id| world.sim(id).guild.is_none() && slavers::would_deal_full(world, id)).collect();
        if dealers.len() >= 2 && world.vice_rng.gen_bool(crate::unfree::slaver_found(world, slavers::FOUND)) {
            let chiefs: Vec<SimId> = world.tribe.chief.into_iter().collect();
            let cap = crate::unfree::slaver_capital(world, slavers::CAPITAL);
            let master = successor(world, GuildKind::Slaver, dealers[0], &dealers, &chiefs).filter(|&m| world.sim(m).coin >= cap);
            if let Some(master) = master {
                let others: Vec<SimId> = dealers.into_iter().filter(|&id| id != master).take(slavers::PARTNERS).collect();
                let g = form(world, GuildKind::Slaver, master, &others);
                for id in std::iter::once(master).chain(others) {
                    put_in(world, g, id);
                }
                return;
            }
        }
    }
    slavers::try_found_ring(world, cell, there);
}

/// Someone with coin to spare and people to rely on may found a merchant house
/// where there is a market.
fn found_house(world: &mut World, cell: usize, there: &[SimId]) {
    if !trade::is_market(world, cell) || has_one(world, GuildKind::Merchant, cell) {
        return;
    }
    // A craft guild may have been formed here this very month.
    let free = |world: &World, id: SimId| world.sim(id).guild.is_none();
    let rich = |&id: &SimId| free(world, id) && world.sim(id).coin >= CAPITAL && could_lead(world, GuildKind::Merchant, id, &[]);
    let partners = |world: &World, id: SimId| -> Vec<SimId> { there.iter().copied().filter(|&o| free(world, o) && close_to(world, id, o)).collect() };
    let mut founders: Vec<SimId> = there.iter().copied().filter(rich).filter(|&id| partners(world, id).len() >= PARTNERS).collect();
    founders.sort_by(|&x, &y| world.sim(y).coin.total_cmp(&world.sim(x).coin).then(x.cmp(&y)));
    let Some(&founder) = founders.first() else { return };
    if !world.guild_rng.gen_bool(FOUND_HOUSE) {
        return;
    }
    let mut others = partners(world, founder);
    others.sort_by(|&x, &y| world.sim(y).coin.total_cmp(&world.sim(x).coin).then(x.cmp(&y)));
    others.truncate(MAX_GUILD / 2);
    let g = form(world, GuildKind::Merchant, founder, &others);
    for m in world.guilds[g].members.clone() {
        put_in(world, g, m);
    }
}

// ---- Craftsmen ----

/// How much faster someone makes things for being in a craft guild.
pub fn pace(world: &World, id: SimId) -> f32 {
    if in_craft_guild(world, id).is_some() { PACE } else { 1.0 }
}

/// Whether someone's guild has stopped work.
pub fn on_strike(world: &World, id: SimId) -> bool {
    in_craft_guild(world, id).is_some_and(|g| world.month < world.guilds[g].strike_until)
}

/// A guild craftsman has done work worth so much, and pays their dues on it: in
/// coin, or in food if they have none.
pub fn dues(world: &mut World, id: SimId, worth: f32) {
    let Some(g) = in_craft_guild(world, id) else { return };
    let s = world.sim_mut(id);
    let coin = (DUES * worth).min(s.coin).max(0.0);
    let food = (DUES * worth - coin).min(s.store).max(0.0);
    s.coin -= coin;
    s.store -= food;
    banking::move_marks(world, Holder::Person(id), Holder::House(g), coin, None);
    world.guilds[g].coffer += coin;
    world.guilds[g].larder += food;
    world.stats.guilds.guild_dues += coin + food;
}

/// What someone hired to make something gets for it: food to eat now and coin.
/// Those who aren't hungry take coin if the payer has any, and the guild has its
/// share of both. The coin is already theirs; the payer still has to part with
/// the food, but not with any for the coin. With free prices they have whatever is worth more to them, out of
/// no more than `most` of the payer's food, and put by at once what they don't eat: the payer parts with more food than
/// the wage where that takes it.
pub fn wage(world: &mut World, payer: SimId, builder: SimId, wage: f32, most: f32) -> (f32, f32) {
    if !on(world) {
        return (wage, 0.0);
    }
    if worth::on(world) {
        let table = worth::house(world, builder);
        let sum = wage * worth::going(world, builder).0;
        let (food, coin, _) = worth::owes(world, payer, builder, sum, most.max(0.0));
        worth::paid(world, &table, food, coin);
        let coin = settle(world, payer, builder, coin);
        dues(world, builder, coin);
        let due = if in_craft_guild(world, builder).is_some() { DUES * food } else { 0.0 };
        if let Some(g) = in_craft_guild(world, builder) {
            world.guilds[g].larder += due;
            world.stats.guilds.guild_dues += due;
        }
        crime::receive(world, builder, food - due);
        return (0.0, wage - food);
    }
    let coin = if world.sim(builder).starvation <= 0.0 {
        settle(world, payer, builder, wage)
    } else {
        0.0
    };
    let mut food = wage - coin;
    if let Some(g) = in_craft_guild(world, builder) {
        let due = DUES * food;
        food -= due;
        world.guilds[g].larder += due;
        world.stats.guilds.guild_dues += due;
        dues(world, builder, coin);
    }
    (food, coin)
}

/// How much sooner a master teaches someone for their guild's sake: its own
/// people first, then their children.
pub fn sponsors(world: &World, master: SimId, id: SimId) -> f32 {
    let Some(g) = of(world, master) else { return 0.0 };
    let s = world.sim(id);
    if of(world, id) == Some(g) {
        GUILD_FAVOUR
    } else if s.mother.into_iter().chain(s.father).any(|p| world.sim(p).alive && of(world, p) == Some(g)) {
        SPONSORED
    } else {
        0.0
    }
}

/// How harshly a chief rules, 0 to 1: by what they believe in, and by custom.
fn harshness(chief: &Sim, tribe: &Tribe) -> f32 {
    0.5 * chief.norms[culture::HARSHNESS] + 0.5 * tribe.customs[culture::HARSHNESS]
}

/// How fed up a guild is with the chief of its tribe, about 0 to 1.
fn unrest(world: &World, g: usize, tribe: &Tribe) -> f32 {
    let guild = &world.guilds[g];
    let Some(chief) = tribe.chief.filter(|&c| world.sim(c).alive && !guild.members.contains(&c)) else { return 0.0 };
    let n = guild.members.len().max(1) as f32;
    let mean = |of: &dyn Fn(&Sim) -> f32| guild.members.iter().map(|&m| of(world.sim(m)).clamp(0.0, 1.0)).sum::<f32>() / n;
    let c = world.sim(chief);
    0.7 * harshness(c, tribe) + 0.4 * mean(&|s| s.grievance) + 0.3 * mean(&|s| s.starvation) - 0.2 * c.t(Trait::Generosity) / 100.0 + nobility::unrest(world, tribe, guild.master) - crate::alliances::shelter(world, g)
}

/// A guild that has had enough of the chief stops work. When it is over a chief
/// who isn't mean gives them something, and they are content for a while.
fn down_tools(world: &mut World, g: usize) {
    let (month, until) = (world.month, world.guilds[g].strike_until);
    let Some(chief) = world.tribe.chief else { return };
    if until > 0 && month == until {
        let mean = 1.0 - world.sim(chief).t(Trait::Generosity) / 100.0;
        if !world.guild_rng.gen_bool((mean as f64).clamp(0.0, 1.0)) {
            for m in world.guilds[g].members.clone() {
                world.holdings_mut(m).grievance *= 0.3;
            }
        }
    }
    let rested = until == 0 || month >= until + BETWEEN_STRIKES;
    let fed_up = unrest(world, g, &world.tribe);
    if !rested || fed_up < FED_UP || !world.guild_rng.gen_bool((STRIKE * (fed_up / FED_UP) as f64).min(1.0)) {
        return;
    }
    world.guilds[g].strike_until = month + STRIKE_MONTHS;
    let c = world.sim_mut(chief);
    c.prestige = (c.prestige - STRIKE_SHAME).max(0.0);
    world.stats.guilds.strikes += 1;
    let (tribe, master) = (world.tribe.id, world.guilds[g].master);
    let text = format!("The craft guild of the {} under {} stopped work against {}", people(tribe), person(master), person(chief));
    world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
}

/// A guild whose strike changed nothing may leave together, with their families,
/// for a town of friendlier people.
fn leave_town(world: &mut World, g: usize) {
    let (month, until) = (world.month, world.guilds[g].strike_until);
    if until == 0 || !(until..until + 12).contains(&month) {
        return;
    }
    let Some(a) = world.tribe_index(world.guilds[g].tribe) else { return };
    if unrest(world, g, &world.tribes[a]) < FED_UP || !world.guild_rng.gen_bool(LEAVE_TOWN) {
        return;
    }
    let from = world.tribes[a].id;
    let mut near = intertribal::neighbours_of(world, a);
    // Those who are fed up with their betters try people who have none first.
    if let Some(haven) = nobility::haven_among(world, a, &near) {
        near.sort_by_key(|&b| b != haven);
    }
    for b in near {
        let to = world.tribes[b].id;
        if world.tribes[b].outcast.is_some() || world.relation(from, to) < 0.0 {
            continue;
        }
        let towns: std::collections::BTreeSet<usize> = world.tribe_population(&world.tribes[b]).map(|s| s.camp).filter(|&c| c != NO_CAMP && urban::tier(world, c) >= Tier::Village).collect();
        let Some(&town) = towns.iter().max_by_key(|&&c| (urban::tier(world, c), std::cmp::Reverse(c))) else { continue };
        let Some(sponsor) = intertribal::find_sponsor(world, b) else { continue };
        migrate(world, g, a, b, town, sponsor);
        return;
    }
}

fn migrate(world: &mut World, g: usize, a: usize, b: usize, town: usize, sponsor: SimId) {
    let mut moved = 0;
    for m in world.guilds[g].members.clone() {
        if !world.sim(m).alive || !world.tribes[a].members.contains(&m) || world.tribes[a].chief == Some(m) {
            continue;
        }
        let household = intertribal::household(world, a, m);
        // Whoever goes along gives up any seat in another guild.
        for &id in &household {
            if world.sim(id).guild.is_some_and(|x| x as usize != g) {
                leave(world, id);
            }
        }
        farm::leave_behind(world, a, &household);
        intertribal::move_household(world, a, b, &household, sponsor);
        for &id in &household {
            world.sim_mut(id).camp = town;
        }
        moved += household.len();
    }
    if moved == 0 {
        return;
    }
    nobility::arrived(world, a, b, moved);
    let (from, to, master) = (world.tribes[a].id, world.tribes[b].id, world.guilds[g].master);
    let guild = &mut world.guilds[g];
    (guild.tribe, guild.cell, guild.strike_until) = (to, town, 0);
    world.stats.guilds.migrations += 1;
    let text = format!("The craft guild under {} left the {} for the {}, {moved} people in all", person(master), people(from), people(to));
    world.chronicle(ChronicleKind::Tribe, 2, from, text);
}

/// A guild feeds those of its own who go hungry, from its larder and then with
/// food it buys from whoever has most nearby. What it can't use it shares out.
fn aid(world: &mut World, g: usize) {
    let guild = &mut world.guilds[g];
    guild.larder *= 1.0 - LARDER_SPOILS;
    let (tribe, cell, members) = (guild.tribe, guild.cell, guild.members.clone());
    for &m in &members {
        let s = world.sim(m);
        if s.starvation <= NEEDY || s.tribe != tribe {
            continue;
        }
        let short = s.starvation;
        let given = short.min(world.guilds[g].larder);
        world.guilds[g].larder -= given;
        let bought = buy_food(world, g, cell, short - given);
        world.holdings_mut(m).starvation -= given + bought;
        world.stats.guilds.aid += given + bought;
    }
    let extra = world.guilds[g].larder - LARDER_KEEPS * members.len() as f32;
    let here: Vec<SimId> = members.into_iter().filter(|&m| world.sim(m).tribe == tribe && world.sim(m).alive).collect();
    if extra > 0.0 && !here.is_empty() {
        world.guilds[g].larder -= extra;
        for &m in &here {
            crate::household::put(world, m, extra / here.len() as f32);
        }
    }
}

/// A guild buys food at a parcel with coin from its chest. Returns how much.
fn buy_food(world: &mut World, g: usize, cell: usize, wanted: f32) -> f32 {
    let coffer = world.guilds[g].coffer;
    if wanted <= 0.0 || coffer <= 0.0 || !tribe_has_coinage(world, &world.tribe) {
        return 0.0;
    }
    let sells = |&id: &SimId| {
        let s = world.sim(id);
        s.alive && s.camp == cell && s.store > 0.0 && crate::household::larder(world, id) == id && (!money::on(world) || money::takes_coin(world, id))
    };
    let Some(seller) = world.tribe.members.iter().copied().filter(sells).reduce(|x, y| if world.sim(y).store > world.sim(x).store { y } else { x }) else {
        return 0.0;
    };
    let spare = world.sim(seller).store - 2.0 * food::need(world, seller);
    let price = trade::going(world, cell).grain.max(worth::least(world, 0.0));
    let spare = if worth::on(world) { spare.min(worth::table(world, seller).sells(worth::going(world, seller).0)) } else { spare };
    if pricefix::cap(world, cell).is_some() {
        return pricefix::guild_buy_food(world, g, seller, cell, wanted, spare, price);
    }
    let food = wanted.min(coffer / price).min(spare).max(0.0);
    if banking::on(world) {
        let (value, paid) = banking::tender(world, Holder::House(g), Holder::Person(seller), seller, food * price);
        let food = value / price;
        world.holdings_mut(seller).store -= food;
        world.stats.guilds.coin_traded += paid;
        return food;
    }
    let coin = (food * price).min(coffer);
    world.guilds[g].coffer -= coin;
    let s = world.sim_mut(seller);
    s.store -= food;
    s.coin += coin;
    world.stats.guilds.coin_traded += coin;
    food
}

// ---- Scribes ----

/// Whether someone of an order among a people knows a craft, which the order
/// then sees to it is taught to one more.
pub fn kept_by_order(world: &World, tribe: &Tribe, t: Tech) -> bool {
    on(world) && SHARED.contains(&t) && tribe.members.iter().any(|&id| {
        let s = world.sim(id);
        s.guild.is_some() && s.alive && tech::knows(s.knows, t) && of(world, id).is_some_and(|g| world.guilds[g].kind == GuildKind::Scribal)
    })
}

/// Chiefs are glad to have learned people about, and give their order something.
fn patronage(world: &mut World, g: usize) {
    let Some(chief) = world.tribe.chief.filter(|&c| !crate::living::is(world, c) && world.sim(c).alive && world.sim(c).starvation <= 0.0) else { return };
    let (s, guild) = (&mut world.sims[chief as usize], &mut world.guilds[g]);
    if s.coin >= PATRON_COIN {
        s.coin -= PATRONAGE;
        guild.coffer += PATRONAGE;
        banking::move_marks(world, Holder::Person(chief), Holder::House(g), PATRONAGE, None);
        world.stats.guilds.coin_traded += PATRONAGE;
    } else if s.store >= PATRON_FOOD {
        s.store -= PATRONAGE;
        guild.larder += PATRONAGE;
    } else {
        return;
    }
    world.stats.guilds.guild_dues += PATRONAGE;
}

/// The people of an order write to each other. Whatever their chiefs think of
/// one another, they teach what they know to those of it in other tribes; and
/// they find others to join them where any of them lives and next to it.
fn correspond(world: &mut World, g: usize) {
    let mut at: Vec<(SimId, usize)> = Vec::new();
    for &m in &world.guilds[g].members {
        if let Some(t) = world.tribes.iter().position(|t| t.members.contains(&m)) {
            at.push((m, t));
        }
    }
    enrol_abroad(world, g, &at);
    if at.iter().all(|x| x.1 == at[0].1) {
        return;
    }
    for t in SHARED {
        if t.is_advanced() && !world.cfg.advanced_tech || t == Tech::Writing && !world.cfg.writing {
            continue;
        }
        for &(learner, home) in &at {
            if !tech::can_learn(world.sim(learner).knows, t) || tech::knows(eras::beyond(world, &world.tribes[home]), t) {
                continue;
            }
            let Some(&(teacher, theirs)) = at.iter().find(|&&(m, there)| there != home && tech::knows(world.sim(m).knows, t)) else { continue };
            if !world.guild_rng.gen_bool(LETTERS) {
                continue;
            }
            let new = !world.tribes[home].members.iter().any(|&m| world.sim(m).alive && tech::knows(world.sim(m).knows, t));
            world.learn(learner, tech::with(&[t]));
            world.stats.guilds.order_shares += 1;
            world.guilds[g].deals += 1;
            if new {
                let (us, them) = (world.tribes[home].id, world.tribes[theirs].id);
                let foes = if world.relation(us, them) < 0.0 { ", though their peoples were no friends" } else { "" };
                let text = format!("{} of the {} learned {} from {} of the {}, who was of the same order{foes}", person(learner), people(us), t.name(), person(teacher), people(them));
                world.chronicle(ChronicleKind::Discovery, 2, us, text);
            }
        }
    }
}

/// An order takes in learned people of the tribes around its own, and if there
/// are none a clever one.
fn enrol_abroad(world: &mut World, g: usize, at: &[(SimId, usize)]) {
    let mut homes: Vec<usize> = at.iter().map(|x| x.1).collect();
    homes.sort_unstable();
    homes.dedup();
    let mut near: Vec<usize> = homes.iter().flat_map(|&t| intertribal::neighbours_of(world, t)).filter(|t| !homes.contains(t)).collect();
    near.sort_unstable();
    near.dedup();
    for b in near {
        if world.tribes[b].outcast.is_some() || world.guilds[g].members.len() >= MAX_ORDER || !world.guild_rng.gen_bool(TAKE_IN_ABROAD) {
            continue;
        }
        let worth = |id: SimId| {
            let s = world.sim(id);
            let learned = writing::literate(s) || specialists::is_scribe(s) || specialists::is_priest(s);
            (learned || s.t(Trait::Intelligence) >= PROMISING).then(|| s.t(Trait::Intelligence) + if learned { 100.0 } else { 0.0 })
        };
        let could = world.tribes[b].members.iter().copied().filter(|&id| world.sim(id).guild.is_none() && free_to_join(world, id));
        let best = could.filter_map(|id| worth(id).map(|w| (w, id))).reduce(|x, y| if y.0 > x.0 { y } else { x });
        if let Some((_, id)) = best {
            join(world, g, id);
        }
    }
}

// ---- Merchants ----

/// Merchant houses there are, by their place in `World::guilds`.
pub(crate) fn houses(world: &World) -> Vec<u32> {
    if !on(world) {
        return Vec::new();
    }
    let there = |g: &Guild| g.ended.is_none() && g.kind == GuildKind::Merchant;
    world.guilds.iter().enumerate().filter(|(_, g)| there(g)).map(|(i, _)| i as u32).collect()
}

/// What a house has, grain and all, and is owed.
pub(crate) fn wealth(world: &World, house: u32) -> f32 {
    let g = &world.guilds[house as usize];
    g.coffer + g.loans.iter().map(|l| l.owed).sum::<f32>() + speculation::worth(world, house)
}

/// How much a house would let someone owe it, besides what they do already.
pub(crate) fn credit(world: &World, house: u32, id: SimId) -> f32 {
    let g = &world.guilds[house as usize];
    let theirs = world.sim(id).tribe;
    if theirs != g.tribe && world.relation(g.tribe, theirs) < TRUSTED {
        return 0.0;
    }
    if interest::on(world) && !interest::may_owe(world, g.master, id) {
        return 0.0;
    }
    let owes: f32 = g.loans.iter().filter(|l| l.debtor == id).map(|l| l.owed).sum();
    ((LENDS * g.coffer).min(MOST_LENT) * reputation::trusted(world, g.tribe, id) - owes).max(0.0)
}

/// Someone pays a house for what they got, as far as their coin goes, and owes it
/// the rest. Returns what they paid, for someone to take home.
pub(crate) fn charge(world: &mut World, house: u32, id: SimId, due: f32) -> (f32, Marks) {
    let month = world.month;
    let (value, paid, marks) = if banking::on(world) {
        banking::offered(world, Holder::Person(id), world.guilds[house as usize].master, due)
    } else {
        let s = world.sim_mut(id);
        let paid = due.min(s.coin).max(0.0);
        s.coin -= paid;
        (paid, paid, Marks::default())
    };
    world.stats.guilds.coin_traded += paid;
    let rest = due - value;
    if rest > 1e-3 {
        world.stats.guilds.lent += rest;
        let loans = &mut world.guilds[house as usize].loans;
        match loans.iter_mut().find(|l| l.debtor == id) {
            Some(l) => l.owed += rest,
            None => loans.push(Loan { debtor: id, owed: rest, since: month }),
        }
        if interest::on(world) {
            let master = world.guilds[house as usize].master;
            let rate = interest::stands_at(world, master, id, 0.0);
            interest::lent(world, Lender::House, master, id, rest, rate);
            interest::quoted(world, master, id, rate);
        }
    }
    (paid, marks)
}

/// A caravan is home. The house keeps most of what it made, and its members have
/// the rest.
pub(crate) fn reckon(world: &mut World, house: u32, profit: f32, dividend: f32) {
    let g = house as usize;
    let before = world.guilds[g].profit;
    world.guilds[g].deals += 1;
    world.guilds[g].profit += profit;
    world.stats.guilds.arbitrage_trips += 1;
    world.stats.guilds.arbitrage_profit += profit;
    let share = (dividend * profit).min(world.guilds[g].coffer);
    // Nobody pays the dead (see `Config::living_estates`).
    let members: Vec<SimId> = world.guilds[g].members.iter().copied().filter(|&m| world.sim(m).alive || !world.cfg.living_estates).collect();
    if share > 0.0 && !members.is_empty() {
        world.guilds[g].coffer -= share;
        let mut marks = banking::take(world, Holder::House(g), share, None);
        for (i, &m) in members.iter().enumerate() {
            banking::put(world, Holder::Person(m), marks.share(1.0 / (members.len() - i) as f32));
            world.holdings_mut(m).coin += share / members.len() as f32;
        }
    }
    if before < FORTUNE && world.guilds[g].profit >= FORTUNE {
        let (tribe, master) = (world.guilds[g].tribe, world.guilds[g].master);
        let text = format!("The merchant house of {} among the {} had made a fortune on the road", person(master), people(tribe));
        world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
    }
}

/// The coin that a house reckons a month of food is worth to it (see `worth`).
fn food_in_coin(world: &World, g: usize) -> f32 {
    worth::to_house(world, g as u32) / trade::going(world, world.guilds[g].cell).coin.max(worth::NEVER_ZERO)
}

/// Houses that someone dead owed have it out of what they left. Returns how much that was.
pub(crate) fn from_estate(world: &mut World, dead: SimId) -> f32 {
    let mut paid = 0.0;
    for g in 0..world.guilds.len() {
        if world.guilds[g].ended.is_some() {
            continue;
        }
        let Some(k) = world.guilds[g].loans.iter().position(|l| l.debtor == dead) else { continue };
        let owed = world.guilds[g].loans[k].owed;
        let each = if worth::on(world) { food_in_coin(world, g) } else { 1.0 };
        let s = world.sim_mut(dead);
        let coin = owed.min(s.coin).max(0.0);
        let food = ((owed - coin) / each).min(s.store).max(0.0);
        s.coin -= coin;
        s.store -= food;
        banking::move_marks(world, Holder::Person(dead), Holder::House(g), coin, None);
        let guild = &mut world.guilds[g];
        guild.coffer += coin;
        guild.larder += food;
        guild.loans[k].owed -= coin + food * each;
        if guild.loans[k].owed <= 1e-3 {
            guild.loans.remove(k);
        }
        paid += coin + food;
    }
    paid
}

/// Those who owe a house pay it back when they can, in coin or in food, and are
/// given up on if they are dead or never do.
fn collect_debts(world: &mut World, g: usize) {
    let month = world.month;
    let mut left = Vec::new();
    for mut loan in std::mem::take(&mut world.guilds[g].loans) {
        if interest::on(world) && world.sim(loan.debtor).alive {
            let on_top = loan.owed * interest::stands_at(world, world.guilds[g].master, loan.debtor, loan.owed) / 12.0;
            loan.owed += on_top;
            world.guilds[g].profit += on_top;
            interest::earned(world, Lender::House, on_top);
        }
        if world.sim(loan.debtor).alive {
            let keeps = 3.0 * food::need(world, loan.debtor);
            // A house takes food for no more than what it can do with it.
            let each = if worth::on(world) { food_in_coin(world, g) } else { 1.0 };
            let s = world.sim_mut(loan.debtor);
            let coin = loan.owed.min(s.coin).max(0.0);
            let food = ((loan.owed - coin) / each).min(s.store - keeps).max(0.0);
            s.coin -= coin;
            s.store -= food;
            banking::move_marks(world, Holder::Person(loan.debtor), Holder::House(g), coin, None);
            loan.owed -= coin + food * each;
            world.guilds[g].coffer += coin;
            world.guilds[g].larder += food;
            world.stats.guilds.coin_traded += coin;
        }
        if loan.owed <= 1e-3 {
            reputation::paid_back(world, world.guilds[g].tribe, loan.debtor);
            continue;
        }
        if world.sim(loan.debtor).alive && month < loan.since + LOAN_MONTHS {
            left.push(loan);
            continue;
        }
        world.stats.guilds.bad_debts += loan.owed;
        world.guilds[g].profit -= loan.owed;
        if interest::on(world) {
            interest::lost(world, Lender::House, loan.owed);
        }
        let (ours, theirs) = (world.guilds[g].tribe, world.sim(loan.debtor).tribe);
        if world.sim(loan.debtor).alive {
            reputation::defaulted(world, ours, loan.debtor);
        }
        if ours != theirs {
            world.shift_relation(ours, theirs, -BAD_DEBT);
        }
    }
    world.guilds[g].loans = left;
}

/// A house short of coin turns to its people, and gives up if they have none.
fn keep_afloat(world: &mut World, g: usize) {
    if world.guilds[g].coffer >= BANKRUPT {
        return;
    }
    for m in world.guilds[g].members.clone() {
        put_in(world, g, m);
    }
    if wealth(world, g as u32) < BANKRUPT && world.guild_rng.gen_bool(GIVE_UP) {
        disband(world, g);
    }
}

// ---- Power ----

/// Whether someone heads a house rich enough for people to take them for a chief.
pub fn patrician(world: &World, id: SimId) -> bool {
    led_by(world, id).is_some_and(|g| {
        let guild = &world.guilds[g];
        guild.kind == GuildKind::Merchant && guild.coffer + world.sim(id).coin >= PATRICIAN && trade::is_market(world, guild.cell)
    })
}

/// Someone has become chief of the active tribe. If they head a rich merchant
/// house, they are a merchant prince, and go on heading it.
pub fn took_seat(world: &mut World, id: SimId) {
    if !patrician(world, id) {
        return;
    }
    world.stats.guilds.patrician_chiefs += 1;
    let tribe = world.tribe.id;
    let text = format!("{}, the head of a merchant house, now rules the {} as a merchant prince", person(id), people(tribe));
    world.chronicle(ChronicleKind::Leadership, 3, tribe, text);
}

/// The masters who live in the active tribe, and how many of its adults each
/// speaks for when it is settled who leads.
pub fn voices(world: &World) -> Vec<(SimId, usize)> {
    if !on(world) {
        return Vec::new();
    }
    let here = |id: SimId| world.sim(id).alive && !world.sim(id).is_bound(world.month) && world.tribe.members.contains(&id);
    let speaks = |g: usize| {
        let guild = &world.guilds[g];
        if guild.ring {
            return None;
        }
        let behind = guild.members.iter().filter(|&&m| here(m)).count().min(MOST_VOICES);
        here(guild.master).then_some((guild.master, behind))
    };
    active(world, world.tribe.id).filter_map(speaks).collect()
}

/// How much a master would like someone to lead for the sake of their guild:
/// one of their own, and nobody who rules harshly.
pub fn blessing(world: &World, master: &Sim, hopeful: &Sim) -> f32 {
    let ours = formal_of(world, master.id).is_some_and(|g| formal_of(world, hopeful.id) == Some(g));
    let own = if ours { OUR_OWN } else { 0.0 };
    own - HATES_HARSH * (hopeful.norms[culture::HARSHNESS] - 0.5)
}

/// How much more, or less, a head in the active tribe resists a claimant to the
/// seat for being in a guild, and for the claimant's fortune.
pub fn resistance(world: &World, claimant: &Sim, head: &Sim) -> f32 {
    if !on(world) {
        return 0.0;
    }
    let bought = if patrician(world, claimant.id) { BOUGHT } else { 0.0 };
    let guild = match formal_of(world, head.id) {
        None => 0.0,
        Some(g) if formal_of(world, claimant.id) == Some(g) => -STANDS_BY,
        Some(_) => WARY_OF_HARSH * (claimant.norms[culture::HARSHNESS] - 0.5),
    };
    guild - bought
}

/// How far a boss's threats get with someone, next to anyone else.
pub fn exposed(world: &World, id: SimId) -> f32 {
    if formal_of(world, id).is_some() { EXPOSED } else { 1.0 }
}

/// A guild whose people pay a boss to be left alone pays the boss off for good if
/// it can. If not, the best fighter it has settles it.
fn confront_bosses(world: &mut World, g: usize) {
    if world.guilds[g].ring {
        return;
    }
    let tribe = world.tribe.id;
    for m in world.guilds[g].members.clone() {
        let Some(c) = world.sim(m).protector.filter(|_| world.sim(m).tribe == tribe) else { continue };
        let crew = &world.crews[c as usize];
        let boss = crew.leader;
        if crew.ended.is_some() || world.guilds[g].members.contains(&boss) || !world.sim(boss).alive || world.sim(boss).tribe != tribe || !world.guild_rng.gen_bool(CONFRONT) {
            continue;
        }
        world.stats.guilds.boss_clashes += 1;
        let coins = tribe_has_coinage(world, &world.tribe);
        if coins && world.guilds[g].coffer >= 2.0 * HUSH_MONEY {
            banking::move_marks(world, Holder::House(g), Holder::Person(boss), HUSH_MONEY, None);
            world.guilds[g].coffer -= HUSH_MONEY;
            world.holdings_mut(boss).coin += HUSH_MONEY;
            world.stats.guilds.coin_traded += HUSH_MONEY;
            world.holdings_mut(m).protector = None;
            continue;
        }
        let fit = |&id: &SimId| world.sim(id).alive && world.sim(id).tribe == tribe && !world.sim(id).sits_out && world.month >= world.sim(id).beaten_until;
        let power = |id: SimId| world.sim(id).combat_power(world);
        let champion = world.guilds[g].members.iter().copied().filter(fit).reduce(|x, y| if power(y) > power(x) { y } else { x });
        let Some(champion) = champion.filter(|&x| x != boss) else { continue };
        let won = combat::duel(&world.sims[champion as usize], &world.sims[boss as usize], &mut world.guild_rng);
        let (winner, loser) = if won { (champion, boss) } else { (boss, champion) };
        world.holdings_mut(loser).beaten_until = world.month + LAID_UP;
        violence::resent(world, loser, winner, HUMBLED, Cause::Beaten);
        if won {
            world.holdings_mut(m).protector = None;
        }
        let how = if won { "and beat" } else { "and lost to" };
        let text = format!("{} stood up for the {} {how} {}, who had been taking a share from {}", person(champion), world.guilds[g].kind.name(), person(boss), person(m));
        world.chronicle(ChronicleKind::Blood, 1, tribe, text);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::bandits::{self, Hideout, Load};
    use crate::bosses;
    use crate::crews::Crew;
    use crate::land::NO_OWNER;
    use crate::life;
    use crate::outcasts;
    use crate::politics;
    use crate::sim::{DeathCause, ages};
    use crate::specialists::Role;
    use crate::trade::Prices;
    use crate::world::Config;

    /// Where the two tribes live, on a map of 8 by 8: four steps apart.
    const HERE: usize = 0;
    const THERE: usize = 4;

    /// Two tribes of so many adults, each in a village, who are all alike, are
    /// neither hungry nor have anything, know nothing, and follow nobody.
    pub(crate) fn world(n: u32) -> (World, Vec<SimId>, Vec<SimId>) {
        let cfg = Config { grid: 8, founding_tribes: 2, starting_population: n, belief: false, warbands: false, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        w.land.owner.fill(NO_OWNER);
        for (t, cell) in [(0, HERE), (1, THERE)] {
            w.tribes[t].cells = vec![cell];
            w.land.owner[cell] = w.tribes[t].id;
            w.land.tier[cell] = Tier::Village;
            for id in w.tribes[t].members.clone() {
                let tribe = w.tribes[t].id;
                let s = w.sim_mut(id);
                (s.age, s.partner, s.patron, s.camp, s.tribe) = (ages::ADULT + 100, None, None, cell, tribe);
                (s.store, s.grain, s.starvation, s.knows, s.role) = (0.0, 0.0, 0.0, 0, None);
                (s.goods, s.gift_partners, s.skills) = Default::default();
                for t in Trait::ALL {
                    s.traits.set(t, 50.0);
                }
            }
            w.tribes[t].chief = None;
        }
        let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        (w, a, b)
    }

    #[test]
    fn a_house_pays_its_dead_nothing() {
        for on in [false, true] {
            let (mut w, m, _) = world(8);
            w.cfg.living_estates = on;
            let house = guild(&mut w, 0, GuildKind::Merchant, &m[..2]);
            w.guilds[house].coffer = 20.0;
            let before = [w.sim(m[0]).coin, w.sim(m[1]).coin];
            w.sim_mut(m[1]).alive = false;
            reckon(&mut w, house as u32, 10.0, 0.5);
            let got = [w.sim(m[0]).coin - before[0], w.sim(m[1]).coin - before[1]];
            assert_eq!(got, if on { [5.0, 0.0] } else { [2.5, 2.5] });
            assert_eq!(w.guilds[house].coffer, 15.0);
        }
    }

    fn teach(w: &mut World, id: SimId, techs: &[Tech]) {
        w.sim_mut(id).knows |= tech::with(techs);
    }

    /// A guild of these people, the first of them its master, who live together.
    fn guild(w: &mut World, t: usize, kind: GuildKind, who: &[SimId]) -> usize {
        w.activate(t);
        let g = form(w, kind, who[0], &who[1..]);
        w.activate(t);
        g
    }

    fn coin(w: &World) -> f32 {
        w.sims.iter().map(|s| s.coin).sum::<f32>() + w.guilds.iter().map(|g| g.coffer).sum::<f32>()
    }

    fn food(w: &World) -> f32 {
        w.sims.iter().map(|s| s.store + s.grain - s.starvation).sum::<f32>() + w.guilds.iter().map(|g| g.larder).sum::<f32>()
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3 * a.abs().max(1.0)
    }

    fn told(w: &World, what: &str) -> bool {
        w.chronicle.iter().any(|e| e.text.contains(what))
    }

    // ---- Whole worlds ----

    #[test]
    fn whoever_is_played_neither_founds_nor_joins_nor_endows_an_order() {
        let (mut w, a, _) = world(12);
        teach(&mut w, a[0], &[Tech::Writing]);
        w.sim_mut(a[1]).role = Some(Role::Priest);
        w.activate(0);
        crate::living::play_here(&mut w, a[0]);
        for _ in 0..200 { found_order(&mut w, &a); }
        assert!(w.guilds.is_empty());
        let g = form(&mut w, GuildKind::Scribal, a[1], &a[2..4]);
        for _ in 0..200 { recruit(&mut w, &a, g, |_, id| id == a[0]); }
        assert!(w.sim(a[0]).guild.is_none());
        w.tribe.chief = Some(a[0]);
        w.sim_mut(a[0]).coin = 2.0;
        patronage(&mut w, g);
        assert_eq!(w.sim(a[0]).coin, 2.0);
    }

    #[test]
    fn switched_off_nothing_changes() {
        // From before there were any coins or guilds.
        for (seed, was) in [(2, 1373552577), (5, 84107223)] {
            let cfg = Config { years: 40, farming_tribes: 4, guilds: false, mining: false, horses: false, hierarchy: false, ..Config::default().lawful() };
            let untouched = World::new(cfg.clone(), seed).guild_rng;
            let mut w = World::new(cfg, seed);
            w.run();
            assert_eq!(w.fingerprint(), was, "seed {seed}");
            assert!(w.guild_rng == untouched, "nobody drew from it");
            assert!(w.guilds.is_empty() && w.prices.is_empty() && w.stats.guilds == Tally::default());
            assert!(w.sims.iter().all(|s| s.coin == 0.0 && s.guild.is_none() && !tech::knows(s.knows, Tech::Coinage)));
            assert_eq!(w.stats.inventions[Tech::Coinage as usize], 0);
        }
    }

    #[test]
    fn without_trade_there_are_none_either() {
        let mut w = World::new(Config { years: 5, trade: false, bandits: false, farming_tribes: 4, ..Config::default() }, 3);
        assert!(w.cfg.guilds && !on(&w));
        let untouched = w.guild_rng.clone();
        w.run();
        assert!(w.guild_rng == untouched && w.guilds.is_empty());
    }

    #[test]
    fn a_whole_world_strikes_coins_and_loses_none() {
        let run = || {
            let mut w = World::new(Config { years: 40, farming_tribes: 4, mining: false, horses: false, hierarchy: false, ..Config::default().lawful() }, 10);
            while w.month < 40 * 12 {
                w.step();
                for (g, guild) in w.guilds.iter().enumerate() {
                    if guild.ended.is_some() {
                        assert!(guild.members.is_empty() && guild.coffer == 0.0 && guild.larder == 0.0);
                    }
                    assert!(guild.coffer >= -1e-3 && guild.members.iter().all(|&m| w.sim(m).guild == Some(g as u32)));
                }
                assert!(w.sims.iter().all(|s| s.coin >= 0.0), "nobody owes coin");
            }
            w
        };
        let w = run();
        let t = &w.stats.guilds;
        assert!(w.stats.inventions[Tech::Coinage as usize] > 0 && t.coin_minted > 50.0, "{t:?}");
        assert!(t.craft_formed > 0 && t.merchant_formed > 0 && t.arbitrage_trips > 0 && t.arbitrage_profit > 0.0, "{t:?}");
        let there = coin(&w);
        assert!((there - (t.coin_minted - t.coin_buried)).abs() < 0.05, "{there} left of {} less {}", t.coin_minted, t.coin_buried);
        assert_eq!(run().fingerprint(), w.fingerprint());
    }

    // ---- Coins ----

    #[test]
    fn coins_are_thought_of_where_there_are_markets_letters_and_smiths() {
        let (mut w, a, _) = world(6);
        w.activate(0);
        let likely = |w: &World| tech::use_for_coins(w, &w.tribe.members);
        let plain = likely(&w);
        assert!(plain > 0.0);
        teach(&mut w, a[1], &[Tech::Writing]);
        assert_eq!(likely(&w), 2.5 * plain);
        teach(&mut w, a[2], &[Tech::BronzeWeapon]);
        assert_eq!(likely(&w), 2.5 * 1.5 * plain);
        teach(&mut w, a[2], &[Tech::Ironworking]);
        assert_eq!(likely(&w), 2.5 * 1.5 * plain, "metal is metal");
        w.land.tier[HERE] = Tier::Camp;
        assert_eq!(likely(&w), 0.0, "nobody comes there");
        w.land.road[HERE] = 1.0;
        assert_eq!(likely(&w), 2.5 * 1.5 * plain, "a market by the road will do");
        w.cfg.guilds = false;
        assert_eq!(likely(&w), 0.0);
    }

    #[test]
    fn those_with_plenty_put_food_into_coin_and_none_is_lost() {
        let (mut w, a, _) = world(8);
        w.sim_mut(a[0]).store = 60.0;
        w.sim_mut(a[1]).store = 3.0;
        w.activate(0);
        let before = food(&w);
        month(&mut w);
        assert_eq!(w.stats.guilds.coin_minted, 0.0, "nobody knows how");
        teach(&mut w, a[5], &[Tech::Coinage]);
        month(&mut w);
        let struck = w.sim(a[0]).coin;
        assert!(struck > 0.0 && w.sim(a[1]).coin == 0.0);
        assert_eq!(w.stats.guilds.coin_minted, struck);
        assert!(close(food(&w) + coin(&w), before));
        for _ in 0..200 {
            month(&mut w);
        }
        assert!(w.sim(a[0]).coin <= MOST_HOARD && w.sim(a[0]).store > RESERVE);
        assert!(close(food(&w) + coin(&w), before));
    }

    #[test]
    fn coin_neither_goes_off_nor_feeds_anyone() {
        let (mut w, a, _) = world(8);
        w.cfg.spoilage = 0.5;
        w.activate(0);
        (w.sim_mut(a[0]).coin, w.sim_mut(a[0]).store) = (7.0, 9.0);
        for _ in 0..12 {
            crate::food::food_stage(&mut w);
        }
        assert_eq!(w.sim(a[0]).coin, 7.0);
        assert!(w.sim(a[0]).store < 9.0);
    }

    #[test]
    fn coin_is_paid_only_among_people_who_know_it() {
        let (mut w, a, b) = world(4);
        w.sim_mut(a[0]).coin = 5.0;
        assert_eq!((purse(&w, a[0]), settle(&mut w, a[0], b[0], 2.0)), (0.0, 0.0));
        teach(&mut w, b[2], &[Tech::Coinage]);
        assert_eq!(settle(&mut w, a[0], b[0], 2.0), 2.0, "one of the two will do");
        assert_eq!(settle(&mut w, a[0], b[0], 9.0), 3.0, "as far as it goes");
        // The hungry want food.
        w.sim_mut(a[0]).starvation = 0.5;
        assert_eq!(pay_coin(&mut w, b[0], a[0], 3.0, 2.0), 1.0);
        w.sim_mut(a[0]).starvation = 0.0;
        assert_eq!(pay_coin(&mut w, b[0], a[0], 3.0, 2.0), 3.0);
        assert_eq!(coin(&w), 5.0);
    }

    #[test]
    fn an_heir_gets_the_coin_themselves() {
        let left = |child: bool, chief: bool| {
            let (mut w, a, _) = world(8);
            w.activate(0);
            // Their food is in the store of whoever leads them.
            if child {
                w.sim_mut(a[0]).children.push(a[1]);
                w.sim_mut(a[1]).patron = Some(a[2]);
            }
            w.tribe.chief = chief.then_some(a[3]);
            w.sim_mut(a[0]).coin = 4.0;
            w.kill(a[0], DeathCause::OldAge);
            life::handle_deaths(&mut w);
            assert_eq!(coin(&w) + w.stats.guilds.coin_buried, 4.0);
            (w.sim(a[1]).coin, w.sim(a[3]).coin, w.stats.guilds.coin_buried)
        };
        assert_eq!(left(true, true), (4.0, 0.0, 0.0));
        assert_eq!(left(false, true), (0.0, 4.0, 0.0));
        assert_eq!(left(false, false), (0.0, 0.0, 4.0));
    }

    #[test]
    fn a_spouse_and_other_children_share_half_of_the_coin() {
        let (mut w, a, _) = world(8);
        w.activate(0);
        // An heir, another child, a spouse, and a child who lives elsewhere.
        for c in [a[1], a[2], a[4]] {
            w.sim_mut(a[0]).children.push(c);
        }
        w.sim_mut(a[0]).partner = Some(a[3]);
        w.sim_mut(a[4]).tribe = w.tribes[1].id;
        w.sim_mut(a[0]).coin = 7.0;
        bequeath(&mut w, a[0], Some(a[1]));
        let has: Vec<f32> = a[..5].iter().map(|&id| w.sim(id).coin).collect();
        assert_eq!(has, [0.0, 3.5, 1.75, 1.75, 0.0]);
        assert_eq!(coin(&w), 7.0);
        // With no heir and no chief it is still not buried.
        w.sim_mut(a[0]).coin = 3.0;
        w.tribe.chief = None;
        bequeath(&mut w, a[0], None);
        assert!(close(coin(&w), 10.0) && w.stats.guilds.coin_buried == 0.0);
    }

    #[test]
    fn a_raiding_party_shares_the_coin_and_its_leader_has_twice() {
        let (mut w, a, b) = world(8);
        w.sim_mut(b[0]).coin = 8.0;
        loot(&mut w, &b[..1], a[0], &a[..3], 1.0);
        assert_eq!([a[0], a[1], a[2]].map(|id| w.sim(id).coin), [4.0, 2.0, 2.0]);
        assert_eq!((coin(&w), w.stats.guilds.coin_looted), (8.0, 8.0));
    }

    #[test]
    fn raiders_carry_all_the_coin_they_find_but_only_so_much_food() {
        let (mut w, a, b) = world(8);
        (w.sim_mut(b[0]).store, w.sim_mut(b[0]).coin) = (200.0, 80.0);
        guild(&mut w, 1, GuildKind::Merchant, &b[..3]);
        w.guilds[0].coffer = 40.0;
        intertribal::plunder(&mut w, 0, 1, None, a[0], &a[..1]);
        let got = w.sim(a[0]).coin;
        assert_eq!(got, 60.0, "half of what there was in purses and in the chest");
        assert_eq!(w.stats.guilds.coin_looted, got);
        assert!(w.stats.loot < 10.0, "one can't carry much");
        assert_eq!(coin(&w), 120.0);
    }

    #[test]
    fn whoever_is_enslaved_loses_their_coin_to_the_holder() {
        let (mut w, a, _) = world(8);
        w.activate(0);
        w.sim_mut(a[0]).coin = 6.0;
        guild(&mut w, 1, GuildKind::Craft, &a[..3]);
        assert!(crate::bondage::bind(&mut w, a[0], a[4], crate::bondage::Kind::Slave, 0.0));
        assert_eq!((w.sim(a[0]).coin, w.sim(a[4]).coin), (0.0, 6.0));
        assert!(w.sim(a[0]).guild.is_none() && !w.guilds[0].members.contains(&a[0]));
    }

    // ---- Markets ----

    /// Both peoples know coins and each other, and the second is starving, with
    /// coin but no food, while the first has more than it can eat.
    fn famine() -> (World, Vec<SimId>, Vec<SimId>) {
        let (mut w, a, b) = world(12);
        for id in [a[0], b[0]] {
            teach(&mut w, id, &[Tech::Coinage]);
        }
        let (x, y) = (w.tribes[0].id, w.tribes[1].id);
        w.shift_relation(x, y, 0.5);
        w.sim_mut(a[0]).store = 200.0;
        for &id in &b {
            w.sim_mut(id).starvation = 0.8;
        }
        w.sim_mut(b[1]).coin = 30.0;
        (w, a, b)
    }

    fn market_month(w: &mut World) {
        trade::dawn(w);
        trade::month(w);
        w.month += 1;
    }

    #[test]
    fn food_gets_dear_where_people_starve_but_not_overnight() {
        let (mut w, _, b) = famine();
        market_month(&mut w);
        let first = trade::going(&w, THERE).grain;
        assert!(first > 1.1 && first < 1.6, "{first}");
        for _ in 0..24 {
            for &id in &b {
                w.sim_mut(id).starvation = 1.0;
            }
            market_month(&mut w);
        }
        let (there, here) = (trade::going(&w, THERE), trade::going(&w, HERE));
        assert!(there.grain > 2.3 && there.grain <= 2.5 && there.slave < 0.75, "{there:?}");
        assert!(here.grain < 0.7 && here.grain >= 0.6, "{here:?}");
        // The famine is over, and prices come down again.
        for &id in &b {
            w.sim_mut(id).starvation = 0.0;
        }
        for _ in 0..24 {
            market_month(&mut w);
        }
        assert!(trade::going(&w, THERE).grain < 1.05);
        // Nobody asks what they are where there is no market.
        assert_eq!(trade::going(&w, 9), Prices::USUAL);
    }

    #[test]
    fn a_merchant_house_lives_off_the_difference() {
        let (mut w, a, b) = famine();
        let g = guild(&mut w, 0, GuildKind::Merchant, &a[3..6]);
        w.guilds[g].coffer = 12.0;
        let before = coin(&w);
        let hunger = |w: &World| b.iter().map(|&id| w.sim(id).starvation).sum::<f32>();
        let was = hunger(&w);
        for _ in 0..12 {
            market_month(&mut w);
        }
        let t = &w.stats.guilds;
        assert!(t.arbitrage_trips > 0 && t.arbitrage_profit > 1.0, "{t:?}");
        assert_eq!((w.guilds[g].deals, w.guilds[g].profit), (t.arbitrage_trips, t.arbitrage_profit));
        assert!(wealth(&w, g as u32) > 12.0, "the house is richer");
        assert!(a[3..6].iter().any(|&m| w.sim(m).coin > 0.0), "and so are its people");
        assert!(w.sim(a[0]).coin > 0.0 && w.sim(b[1]).coin < 30.0 && hunger(&w) < was);
        assert!(close(coin(&w), before));
        // With nothing to gain nobody goes.
        let (mut w, a, _) = world(12);
        teach(&mut w, a[0], &[Tech::Coinage]);
        let g = guild(&mut w, 0, GuildKind::Merchant, &a[3..6]);
        w.guilds[g].coffer = 12.0;
        for _ in 0..12 {
            market_month(&mut w);
        }
        assert_eq!(w.stats.guilds.arbitrage_trips, 0);
    }

    /// Two peoples with as much to eat as each other, of whom only the first has coins.
    #[test]
    fn a_merchant_house_brings_coin_to_those_who_have_little() {
        let run = |dear: bool| {
            let (mut w, a, b) = world(12);
            w.cfg.dear_coin = dear;
            teach(&mut w, a[0], &[Tech::Coinage]);
            teach(&mut w, b[0], &[Tech::Coinage]);
            w.shift_relation(w.tribes[0].id, w.tribes[1].id, 0.5);
            (w.sim_mut(a[0]).store, w.sim_mut(b[0]).store) = (60.0, 60.0);
            (w.sim_mut(a[1]).coin, w.sim_mut(b[1]).coin) = (40.0, 0.6);
            let g = guild(&mut w, 0, GuildKind::Merchant, &a[3..6]);
            w.guilds[g].coffer = 12.0;
            let before = coin(&w);
            for _ in 0..24 {
                market_month(&mut w);
            }
            assert!(close(coin(&w), before));
            let has: f32 = b.iter().map(|&id| w.sim(id).coin).sum();
            (w.guilds[g].deals, w.guilds[g].profit, has)
        };
        let (deals, profit, has) = run(true);
        assert!(deals > 0 && profit > 0.0 && has > 2.0, "{deals} {profit} {has}");
        let (deals, _, has) = run(false);
        assert!(deals == 0 && has < 1.0, "nothing is cheaper there: {deals} {has}");
    }

    #[test]
    fn a_merchant_house_brings_tin_to_those_who_make_bronze() {
        let run = |bronze: bool| {
            let (mut w, a, b) = world(12);
            // Plain ground, but in a world where metal takes ore.
            w.cfg.terrain = true;
            teach(&mut w, a[0], &[Tech::Coinage]);
            teach(&mut w, b[0], &[Tech::Coinage]);
            if bronze {
                teach(&mut w, b[0], &[Tech::BronzeWeapon]);
            }
            w.shift_relation(w.tribes[0].id, w.tribes[1].id, 0.5);
            let tin = mining::Deposit::Tin as usize;
            let g = guild(&mut w, 0, GuildKind::Merchant, &a[3..6]);
            w.guilds[g].coffer = 12.0;
            // Neighbours mostly sell each other tin without any house, until they
            // stay at home for a month.
            for _ in 0..600 {
                (w.tribes[0].resources[tin], w.tribes[1].resources[tin]) = (5.0, 0.0);
                w.sim_mut(b[1]).coin = 30.0;
                let before = coin(&w);
                market_month(&mut w);
                assert!(close(coin(&w), before));
                if w.stats.guilds.arbitrage_trips > 0 {
                    break;
                }
            }
            (w.stats.guilds.arbitrage_trips, w.tribes[1].resources[tin], w.stats.guilds.arbitrage_profit)
        };
        let (trips, tin, profit) = run(true);
        assert!(trips > 0 && tin > 0.0 && profit > 0.0, "{trips} {tin} {profit}");
        assert_eq!(run(false), (0, 0.0, 0.0), "who would buy it?");
    }

    #[test]
    fn a_customer_who_is_short_of_coin_pays_later() {
        let (mut w, a, b) = world(8);
        let g = guild(&mut w, 0, GuildKind::Merchant, &a[..3]);
        (w.guilds[g].coffer, w.sim_mut(b[0]).coin) = (10.0, 1.0);
        assert_eq!(credit(&w, g as u32, b[0]), 0.0, "strangers get none");
        w.shift_relation(w.tribes[0].id, w.tribes[1].id, 0.5);
        assert_eq!(credit(&w, g as u32, b[0]), 3.0);
        assert_eq!(charge(&mut w, g as u32, b[0], 3.0).0, 1.0);
        assert_eq!((credit(&w, g as u32, b[0]), wealth(&w, g as u32)), (1.0, 12.0));
        w.sim_mut(b[0]).coin = 5.0;
        collect_debts(&mut w, g);
        assert_eq!((w.sim(b[0]).coin, w.guilds[g].coffer, w.guilds[g].loans.len()), (3.0, 12.0, 0));
        // One who never pays is given up on.
        charge(&mut w, g as u32, b[1], 2.0);
        w.month += LOAN_MONTHS;
        collect_debts(&mut w, g);
        assert_eq!((w.guilds[g].loans.len(), w.stats.guilds.bad_debts), (0, 2.0));
        assert!(w.relation(w.tribes[0].id, w.tribes[1].id) < 0.5);
    }

    // ---- Bandits ----

    /// Some of the second tribe live by the road as bandits. Returns their place.
    fn band(w: &mut World, who: &[SimId]) -> usize {
        let b = outcasts::new_band(w, 1);
        for &id in who {
            intertribal::move_household(w, 1, b, &[id], who[0]);
            w.sim_mut(id).patron = (id != who[0]).then_some(who[0]);
            w.sim_mut(id).tribe = w.tribes[b].id;
            w.sim_mut(id).camp = 2;
        }
        w.tribes[b].hideout = Some(Hideout { cell: 2, ..Hideout::default() });
        b
    }

    #[test]
    fn bandits_get_all_the_coin_they_find_on_a_caravan() {
        let (mut w, a, b) = world(16);
        band(&mut w, &b[..8]);
        let path = [0, 1, 2, 3, 4];
        let load = Load { food: 50.0, coin: 50.0, ..Load::default() };
        let ids = (w.tribes[0].id, w.tribes[1].id);
        let met = std::iter::repeat_with(|| bandits::waylay(&mut w, &path, ids, &a[..1], load)).take(200).find(|m| m.robbed_by.is_some()).expect("sooner or later they fight");
        assert!((met.coin_kept - 0.1).abs() < 1e-3, "{met:?}");
        assert!(met.looted < 25.0, "eight people can't carry so much food");
        assert!(w.stats.guilds.coin_looted >= 45.0 - 1e-3);
        assert_eq!(w.sim(b[0]).coin, w.stats.guilds.coin_looted, "their leader has it");
    }

    #[test]
    fn a_house_that_paid_goes_by_unharmed_and_others_do_not() {
        let (mut w, a, b) = world(16);
        let t = band(&mut w, &b[..8]);
        let g = guild(&mut w, 0, GuildKind::Merchant, &a[..3]);
        let (path, mine) = ([0, 1, 2, 3, 4], w.tribes[0].id);
        bandits::buy_house_passage(&mut w, g as u32, mine, &path);
        assert_eq!(w.stats.guilds.house_passages, 0, "with nothing to pay with");
        w.guilds[g].coffer = 20.0;
        bandits::buy_house_passage(&mut w, g as u32, mine, &path);
        bandits::buy_house_passage(&mut w, g as u32, mine, &path);
        assert_eq!(w.stats.guilds.house_passages, 1, "once is enough");
        assert!(close(w.sim(b[0]).coin + w.guilds[g].coffer, 20.0) && w.sim(b[0]).coin > 0.0);
        assert_eq!(w.tribes[t].hideout.as_ref().unwrap().safe_houses.len(), 1);
        let ids = (mine, w.tribes[1].id);
        let mut stopped = |house: Option<u32>| {
            let load = Load { coin: 20.0, house, ..Load::default() };
            (0..60).any(|_| bandits::waylay(&mut w, &path, ids, &a[4..5], load).coin_kept < 1.0)
        };
        assert!(!stopped(Some(g as u32)));
        assert!(stopped(None));
    }

    // ---- Craftsmen ----

    #[test]
    fn craftsmen_of_a_village_form_a_guild_and_one_alone_does_not() {
        let formed = |craftsmen: usize, tier: Tier| {
            let (mut w, a, _) = world(12);
            w.land.tier[HERE] = tier;
            for &id in &a[..craftsmen] {
                w.sim_mut(id).skills[skills::CRAFTING] = 0.6;
                teach(&mut w, id, &[Tech::Bow]);
            }
            w.sim_mut(a[1]).skills[skills::CRAFTING] = 0.9;
            w.activate(0);
            for _ in 0..200 {
                month(&mut w);
            }
            w.guilds.iter().map(|g| (g.kind, g.master == a[1], g.members.len())).collect::<Vec<_>>()
        };
        assert_eq!(formed(3, Tier::Village), [(GuildKind::Craft, true, 3)]);
        assert!(formed(1, Tier::Village).is_empty() && formed(3, Tier::Camp).is_empty());
    }

    #[test]
    fn where_guilds_ask_for_more_it_takes_several_who_live_by_the_craft() {
        let formed = |craftsmen: usize, farm: f32, tier: Tier| {
            let (mut w, a, _) = world(12);
            w.cfg.settled_trades = true;
            (w.land.tier[HERE], w.land.road[HERE]) = (tier, 1.0);
            for &id in &a[..craftsmen] {
                (w.sim_mut(id).skills[skills::CRAFTING], w.sim_mut(id).skills[skills::FARMING]) = (0.6, farm);
                teach(&mut w, id, &[Tech::Bow]);
            }
            w.activate(0);
            for _ in 0..200 {
                month(&mut w);
            }
            (w, a)
        };
        assert_eq!(formed(3, 0.1, Tier::Village).0.guilds.len(), 1);
        assert!(formed(2, 0.1, Tier::Village).0.guilds.is_empty());
        assert!(formed(3, 0.9, Tier::Village).0.guilds.is_empty(), "farmers who also make things");
        // The village empties, and in time the guild is no more.
        let mut w = formed(3, 0.1, Tier::Village).0;
        w.activate(0);
        w.land.tier[HERE] = Tier::Camp;
        for _ in 1..settled::FADES {
            upkeep(&mut w);
        }
        assert!(w.guilds[0].ended.is_none());
        upkeep(&mut w);
        assert!(w.guilds[0].ended.is_some());
    }

    #[test]
    fn a_guild_works_faster_takes_its_dues_and_feeds_its_own() {
        let (mut w, a, _) = world(12);
        let g = guild(&mut w, 0, GuildKind::Craft, &a[..3]);
        w.activate(0);
        assert_eq!((pace(&w, a[0]), pace(&w, a[5])), (1.15, 1.0));
        // Nobody knows coins yet: they are paid in food, less their dues.
        w.sim_mut(a[9]).coin = 10.0;
        let (eaten, paid) = wage(&mut w, a[9], a[0], 2.0, 0.0);
        assert!(close(eaten, 1.7) && paid == 0.0 && close(w.guilds[g].larder, 0.3));
        teach(&mut w, a[8], &[Tech::Coinage]);
        let (eaten, paid) = wage(&mut w, a[9], a[0], 2.0, 0.0);
        assert!(eaten == 0.0 && paid == 2.0 && close(w.sim(a[0]).coin, 1.7) && close(w.guilds[g].coffer, 0.3));
        assert!(close(w.stats.guilds.guild_dues, 0.6));
        // Someone who isn't in it pays none.
        assert_eq!(wage(&mut w, a[9], a[7], 2.0, 0.0), (0.0, 2.0));
        assert_eq!(w.sim(a[7]).coin, 2.0);
        // The larder is for the hungry, and the chest when that is empty.
        (w.sim_mut(a[1]).starvation, w.sim_mut(a[6]).starvation) = (0.5, 0.5);
        w.sim_mut(a[9]).store = 10.0;
        aid(&mut w, g);
        assert!(w.sim(a[1]).starvation < 0.01 && w.sim(a[6]).starvation == 0.5);
        assert!(w.guilds[g].coffer < 0.3 && w.stats.guilds.aid > 0.4);
    }

    #[test]
    fn a_master_would_sooner_teach_those_of_the_guild_and_their_children() {
        let (mut w, a, _) = world(12);
        guild(&mut w, 0, GuildKind::Craft, &a[..3]);
        w.sim_mut(a[7]).mother = Some(a[1]);
        assert!(sponsors(&w, a[0], a[1]) > sponsors(&w, a[0], a[7]));
        assert!(sponsors(&w, a[0], a[7]) > 0.0);
        assert_eq!((sponsors(&w, a[0], a[8]), sponsors(&w, a[8], a[0])), (0.0, 0.0));
    }

    /// A craft guild under a chief who is harsh, or is not.
    fn under(harsh: f32) -> (World, Vec<SimId>, Vec<SimId>) {
        let (mut w, a, b) = world(16);
        guild(&mut w, 0, GuildKind::Craft, &a[..4]);
        w.tribes[0].chief = Some(a[10]);
        w.tribes[0].customs[culture::HARSHNESS] = harsh;
        w.sim_mut(a[10]).norms[culture::HARSHNESS] = harsh;
        w.sim_mut(a[10]).traits.set(Trait::Generosity, 0.0);
        for &m in &a[..4] {
            w.sim_mut(m).grievance = harsh;
        }
        (w, a, b)
    }

    #[test]
    fn a_harsh_chief_drives_a_guild_to_strike_and_then_away() {
        let (mut w, a, b) = under(1.0);
        while w.guilds[0].strike_until == 0 && w.month < 400 {
            w.activate(0);
            down_tools(&mut w, 0);
            w.activate(0);
            w.month += 1;
        }
        assert_eq!(w.stats.guilds.strikes, 1);
        assert!(on_strike(&w, a[0]) && !on_strike(&w, a[5]) && told(&w, "stopped work against"));
        // Generous people next door take them in.
        w.tribes[1].cells = vec![1, THERE];
        w.land.owner[1] = w.tribes[1].id;
        for &id in &b {
            (w.sim_mut(id).traits).set(Trait::Generosity, 100.0);
            (w.sim_mut(id).traits).set(Trait::KinPreference, 0.0);
        }
        for _ in 0..STRIKE_MONTHS + 11 {
            w.month += 1;
            upkeep(&mut w);
        }
        assert!(!on_strike(&w, a[0]));
        assert_eq!(w.stats.guilds.migrations, 1);
        assert!(a[..4].iter().all(|m| w.tribes[1].members.contains(m) && w.sim(*m).camp == THERE && w.sim(*m).guild == Some(0)));
        assert_eq!((w.guilds[0].tribe, w.guilds[0].cell), (w.tribes[1].id, THERE));
        assert!(told(&w, "left the"));
    }

    #[test]
    fn a_mild_chief_has_no_trouble_with_guilds() {
        let (mut w, _, _) = under(0.2);
        w.activate(0);
        for _ in 0..400 {
            down_tools(&mut w, 0);
            w.month += 1;
        }
        assert_eq!(w.stats.guilds.strikes, 0);
    }

    // ---- Membership ----

    #[test]
    fn a_guild_outlives_its_master_but_not_its_people() {
        let (mut w, a, _) = world(12);
        let g = guild(&mut w, 0, GuildKind::Craft, &a[..4]);
        (w.guilds[g].coffer, w.guilds[g].larder) = (6.0, 3.0);
        w.sim_mut(a[2]).skills[skills::CRAFTING] = 0.9;
        w.sims[a[0] as usize].alive = false;
        upkeep(&mut w);
        assert_eq!((w.guilds[g].master, w.guilds[g].masters, w.guilds[g].members.len()), (a[2], 2, 3));
        // A chief has other things to see to.
        w.tribes[0].chief = Some(a[2]);
        upkeep(&mut w);
        assert!(w.guilds[g].master != a[2] && w.guilds[g].members.contains(&a[2]));
        w.sims[a[1] as usize].alive = false;
        w.sims[a[3] as usize].alive = false;
        upkeep(&mut w);
        assert!(w.guilds[g].ended.is_some() && w.sim(a[2]).guild.is_none());
        assert_eq!((w.sim(a[2]).coin, w.sim(a[2]).store, w.guilds[g].coffer), (6.0, 3.0, 0.0), "the last of them has it all");
    }

    #[test]
    fn conquest_breaks_up_guilds_but_not_an_order() {
        let (mut w, a, _) = world(12);
        let craft = guild(&mut w, 0, GuildKind::Craft, &a[..3]);
        let order = guild(&mut w, 0, GuildKind::Scribal, &a[3..6]);
        w.guilds[craft].coffer = 3.0;
        conquered(&mut w, &a);
        assert!(w.guilds[craft].ended.is_some() && w.guilds[order].ended.is_none());
        assert_eq!((w.sim(a[0]).coin, w.guilds[order].members.len()), (1.0, 3));
    }

    #[test]
    fn nobody_joins_a_house_and_a_craft_guild_at_once() {
        let (mut w, a, _) = world(12);
        for &id in &a[..3] {
            w.sim_mut(id).skills[skills::CRAFTING] = 0.6;
            teach(&mut w, id, &[Tech::Bow, Tech::Coinage]);
        }
        // Two rich people, one a craftsman, and followers of whom one is another.
        (w.sim_mut(a[0]).coin, w.sim_mut(a[4]).coin) = (9.0, 5.0);
        for (head, c) in [(0, 6), (0, 7), (4, 1), (4, 5), (4, 8)] {
            w.sim_mut(a[c]).patron = Some(a[head]);
        }
        w.activate(0);
        // As in one month at one camp: the list was drawn up before either was founded.
        for _ in 0..500 {
            found_craft_guild(&mut w, HERE, &a[..9]);
        }
        for _ in 0..500 {
            found_house(&mut w, HERE, &a[..9]);
        }
        assert_eq!((w.guilds.len(), w.guilds[0].members.len(), w.guilds[1].master), (2, 3, a[4]));
        assert!(w.guilds[1].members.iter().all(|m| !w.guilds[0].members.contains(m)));
        for (g, guild) in w.guilds.iter().enumerate() {
            assert!(guild.members.iter().all(|&m| w.sim(m).guild == Some(g as u32)));
        }
        // Were someone on two lists, only the one they hold to keeps them.
        w.guilds[1].members.push(a[1]);
        w.activate(0);
        upkeep(&mut w);
        assert!(!w.guilds[1].members.contains(&a[1]) && w.guilds[0].members.contains(&a[1]));
        assert_eq!(w.sim(a[1]).guild, Some(0));
    }

    #[test]
    fn a_migrating_guild_takes_no_seat_of_another_with_it() {
        let (mut w, a, b) = world(12);
        let craft = guild(&mut w, 0, GuildKind::Craft, &a[..3]);
        let house = guild(&mut w, 0, GuildKind::Merchant, &a[3..6]);
        w.sim_mut(a[0]).partner = Some(a[3]);
        w.sim_mut(a[3]).partner = Some(a[0]);
        migrate(&mut w, craft, 0, 1, THERE, b[0]);
        assert!(w.tribes[1].members.contains(&a[3]));
        assert!(w.sim(a[3]).guild.is_none() && !w.guilds[house].members.contains(&a[3]));
        assert_eq!(w.guilds[craft].members.len(), 3);
    }

    // ---- Scribes ----

    #[test]
    fn an_order_teaches_across_borders_even_between_enemies() {
        let learned = |same_order: bool| {
            let (mut w, a, b) = world(8);
            let (x, y) = (w.tribes[0].id, w.tribes[1].id);
            w.shift_relation(x, y, -1.0);
            teach(&mut w, a[0], &[Tech::Writing, Tech::Physic]);
            teach(&mut w, b[0], &[Tech::Herbalism, Tech::Granary]);
            let g = guild(&mut w, 0, GuildKind::Scribal, &a[..2]);
            if same_order {
                join(&mut w, g, b[0]);
            }
            for _ in 0..300 {
                upkeep(&mut w);
                w.month += 1;
            }
            assert_eq!(w.guilds[g].tribe, x, "it is where its master is");
            assert_eq!(w.sim(b[0]).guild.is_some(), same_order, "and has people elsewhere");
            (tech::knows(w.sim(b[0]).knows, Tech::Physic), w.stats.guilds.order_shares > 0, told(&w, "though their peoples were no friends"))
        };
        assert_eq!(learned(true), (true, true, true));
        assert_eq!(learned(false), (false, false, false));
    }

    #[test]
    fn the_learned_found_an_order_and_see_to_it_that_crafts_last() {
        let (mut w, a, _) = world(12);
        w.activate(0);
        teach(&mut w, a[0], &[Tech::Writing]);
        w.sim_mut(a[1]).role = Some(Role::Priest);
        for _ in 0..200 {
            month(&mut w);
        }
        assert_eq!((w.stats.guilds.scribal_formed, w.guilds[0].master), (1, a[0]));
        assert!(kept_by_order(&w, &w.tribe, Tech::Writing) && !kept_by_order(&w, &w.tribe, Tech::Physic));
        // The chief gives them something.
        (w.tribe.chief, w.sim_mut(a[5]).coin) = (Some(a[5]), 2.0);
        patronage(&mut w, 0);
        assert!(close(w.guilds[0].coffer, PATRONAGE) && close(w.sim(a[5]).coin, 2.0 - PATRONAGE));
    }

    // ---- Merchants and power ----

    #[test]
    fn the_rich_found_a_house_once_there_are_coins() {
        let formed = |coins: bool| {
            let (mut w, a, _) = world(12);
            w.activate(0);
            if coins {
                teach(&mut w, a[9], &[Tech::Coinage]);
            }
            w.sim_mut(a[0]).coin = 5.0;
            for &c in &a[1..4] {
                w.sim_mut(c).patron = Some(a[0]);
            }
            for _ in 0..100 {
                month(&mut w);
            }
            assert!(close(coin(&w), 5.0));
            w.guilds.first().map(|g| (g.kind, g.master == a[0], g.members.len(), g.coffer))
        };
        assert_eq!(formed(true), Some((GuildKind::Merchant, true, 4, 3.0)));
        assert_eq!(formed(false), None);
    }

    #[test]
    fn masters_back_their_own_and_nobody_harsh() {
        let (mut w, a, _) = world(12);
        guild(&mut w, 0, GuildKind::Craft, &a[..4]);
        w.activate(0);
        assert_eq!(voices(&w), [(a[0], 4)]);
        for &id in &a {
            w.sim_mut(id).norms[culture::HARSHNESS] = 0.5;
        }
        w.sim_mut(a[7]).norms[culture::HARSHNESS] = 1.0;
        let (m, ours, other, tyrant) = (w.sim(a[0]), w.sim(a[1]), w.sim(a[6]), w.sim(a[7]));
        assert!(blessing(&w, m, ours) > blessing(&w, m, other) && blessing(&w, m, other) > blessing(&w, m, tyrant));
        assert!(resistance(&w, ours, m) < 0.0 && resistance(&w, tyrant, m) > 0.0);
        assert_eq!(resistance(&w, tyrant, w.sim(a[8])), 0.0, "others don't mind");
    }

    #[test]
    fn the_word_of_a_guild_decides_who_follows_a_chief() {
        // The heir has four people behind them and a rival two. A guild whose
        // people follow nobody has the last word.
        let won = |with_guild: bool| {
            let (mut w, a, _) = world(16);
            w.activate(0);
            for (head, clients) in [(a[0], &a[2..5]), (a[1], &a[5..6])] {
                for &c in clients {
                    w.sim_mut(c).patron = Some(head);
                }
            }
            w.sim_mut(a[1]).traits.set(Trait::Ambition, 100.0);
            (w.sim_mut(a[0]).norms[culture::HARSHNESS], w.sim_mut(a[1]).norms[culture::HARSHNESS]) = (1.0, 0.0);
            if with_guild {
                form(&mut w, GuildKind::Craft, a[8], &a[9..14]);
            }
            let f = social::Factions::build(&mut w);
            crate::heirs::succeed(&mut w, &f, a[0]) == a[1]
        };
        assert!(won(true) && !won(false));
    }

    #[test]
    fn the_head_of_a_rich_house_takes_an_empty_seat_and_keeps_the_house() {
        let ruler = |wealth: f32| {
            let (mut w, a, _) = world(16);
            // There is enough to rule over, and someone else has more people.
            for (i, &id) in a.iter().enumerate() {
                w.sim_mut(id).store = 30.0;
                w.sim_mut(id).patron = if i < 7 { (i > 0).then_some(a[0]) } else { (i > 7).then_some(a[7]) };
            }
            let g = guild(&mut w, 0, GuildKind::Merchant, &a[..3]);
            w.guilds[g].coffer = wealth;
            w.activate(0);
            for _ in 0..24 {
                politics::politics_stage(&mut w);
                w.month += 1;
                if w.tribe.chief.is_some() {
                    break;
                }
            }
            let chief = w.tribe.chief;
            w.activate(0);
            upkeep(&mut w);
            (chief.map(|c| c == a[0]), w.stats.guilds.patrician_chiefs, told(&w, "merchant prince"), w.guilds[g].master == a[0] && w.guilds[g].ended.is_none())
        };
        assert_eq!(ruler(50.0), (Some(true), 1, true, true));
        assert_eq!(ruler(1.0), (Some(false), 0, false, true));
    }

    #[test]
    fn a_guild_stands_between_its_people_and_a_boss() {
        let (mut w, a, _) = world(16);
        let g = guild(&mut w, 0, GuildKind::Craft, &a[..4]);
        assert!(exposed(&w, a[0]) < exposed(&w, a[9]) && exposed(&w, a[9]) == 1.0);
        let boss = a[12];
        w.sim_mut(boss).crew = Some(0);
        w.crews.push(Crew { leader: boss, members: vec![boss], founded: 0, jobs: 0, takings: 0.0, peak: 1, ended: None, run: true, dues: 0.0, bosses: 1, last: None });
        assert_eq!(bosses::gangs(&w, &a).len(), 1);
        w.activate(0);
        teach(&mut w, a[9], &[Tech::Coinage]);
        let settled = |w: &mut World| {
            w.sim_mut(a[1]).protector = Some(0);
            for _ in 0..400 {
                confront_bosses(w, g);
                w.month += 1;
                if w.sim(a[1]).protector.is_none() {
                    return true;
                }
            }
            false
        };
        w.guilds[g].coffer = 5.0;
        assert!(settled(&mut w));
        assert!(close(w.sim(boss).coin, HUSH_MONEY) && w.stats.guilds.boss_clashes == 1);
        // With an empty chest it comes to blows.
        w.guilds[g].coffer = 0.0;
        assert!(settled(&mut w));
        assert!(told(&w, "stood up for the craft guild") && w.sim(boss).coin < 1.0);
    }

    #[test]
    fn a_guild_does_not_confront_its_own_member_as_a_boss() {
        let (mut w, a, _) = world(10);
        let g = guild(&mut w, 0, GuildKind::Slaver, &a[..4]);
        let boss = a[0];
        w.crews.push(crate::crews::Crew { leader: boss, members: vec![boss], founded: 0, jobs: 0, takings: 0.0, peak: 1, ended: None, run: true, dues: 0.0, bosses: 1, last: None });
        w.sim_mut(a[1]).protector = Some(0);
        w.guilds[g].coffer = 5.0;
        let rng = w.guild_rng.clone();
        for _ in 0..200 {
            confront_bosses(&mut w, g);
        }
        assert_eq!(w.stats.guilds.boss_clashes, 0);
        assert_eq!(w.sim(a[1]).protector, Some(0));
        assert_eq!(w.guild_rng, rng);
        assert!(formal_of(&w, a[0]).is_some() && formal_led_by(&w, a[0]).is_some());
        w.guilds[g].ring = true;
        assert!(formal_of(&w, a[0]).is_none() && formal_led_by(&w, a[0]).is_none());
    }
}
