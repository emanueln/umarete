//! Risk capital: coin put on somebody else's road, or somebody else's raid.
//!
//! Someone with idle coin who belongs to no merchant house may stake it in a
//! house's next voyage. The house carries more than its own chest would buy,
//! with a bigger company of porters, and when it is home the backer has their
//! coin back with half of what it made. If the caravan was robbed or sold at a
//! loss, the backer loses with it.
//!
//! Chiefs, nobles, merchants and rich commoners may likewise pay a captain to go
//! raiding, or chiefs' hunters to clear a road of bandits, for a share of what
//! is carried off. Paid men turn out more readily, so a funded captain goes more
//! often and with more behind them.
//!
//! Nobody is made to. Who stakes what follows from their spare means, how bold
//! they are, what is said of the house or captain, and what came of the last
//! time. A grasping master or captain may keep back what is due, and is
//! remembered for it if found out.
//!
//! Draws from `World::ventures_rng`.

use crate::banking::{self, Holder, Marks};
use crate::bandits;
use crate::bondage;
use crate::genes::Trait;
use crate::guilds::{self, GuildKind};
use crate::intertribal;
use crate::nobility;
use crate::reputation;
use crate::sim::SimId;
use crate::trade;
use crate::violence::{self, Cause};
use crate::warbands;
use crate::world::{ChronicleKind, World, people, person};
use crate::writing;
use rand::Rng;
use std::collections::BTreeMap;

// ---- Voyages ----

/// Coin, at what it usually buys, that nobody stakes, and the least worth staking.
const KEPT: f32 = 2.0;
const LEAST_STAKE: f32 = 0.5;
/// Share of the rest that the meekest and the boldest would stake.
const MEEK: f32 = 0.2;
const BOLD: f32 = 0.6;
/// Chance that someone who could back a voyage does, and most who back one.
const BACKS: f64 = 0.35;
const MOST_BACKERS: usize = 4;
/// Most of a voyage's wares that may be other people's money, and the most a
/// company grows for it, next to what the house would have sent alone.
const BACKED_MOST: f32 = 0.75;
const MOST_GROWN: f32 = 2.0;
/// The backer's share of what their coin made.
const BACKER_SHARE: f32 = 0.5;
/// Chance that a grasping master keeps something back, how much of what is due,
/// and that the backer finds out.
const CHEATS: f64 = 0.2;
const KEPT_BACK: f32 = 0.5;
const FOUND_OUT: f64 = 0.45;

// ---- Raids ----

/// Share of the food and coin they have to spare that a patron puts up, at most.
const PLEDGE: f32 = 0.5;
/// Months of food they keep for each of their own, and the least worth pledging.
const RESERVE: f32 = 4.0;
const LEAST_PLEDGE: f32 = 1.0;
/// How bold a patron has to be, and how many pay for one raid.
const DARING: f32 = 40.0;
const MOST_PATRONS: usize = 3;
/// Pay a head that doubles how readily a captain goes, and men come.
const WAGE: f32 = 1.0;
/// The patrons' share of what comes home.
const PATRON_SHARE: f32 = 0.4;
/// Chance that a grasping captain keeps the patrons' share.
const BETRAYS: f64 = 0.5;
/// Most men a bounty draws to a chief's hunt.
const MOST_HANDS: usize = 4;

// ---- Trust ----

/// Months over which what a backer thinks of a house or captain fades.
const FORGETS: f32 = 240.0;
/// Least they must think of them to put anything in, and the most they can think.
const TRUSTS: f32 = 0.3;
const MOST_TRUST: f32 = 1.5;
/// Name among their people below which a house is ruined.
const RUINED: f32 = -0.2;
/// Months before a people's chronicle tells of the same kind of thing again.
const TOLD_AGAIN: u32 = 240;

/// What came of staking on others, over a run. Coin and food are in months of food.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Caravans in all, and what their wares cost, the grain among them in food.
    pub caravans: u32,
    pub carried: f32,
    pub grain_carried: f32,
    /// Voyages that someone outside the house had coin in, what they cost, what of
    /// that was backers', and how many cost more than the house would have risked alone.
    pub backed: u32,
    pub backed_carried: f32,
    pub staked: f32,
    pub stakes: u32,
    pub bigger: u32,
    /// What came back to backers, what they made and lost, and voyages that lost them nearly all.
    pub returned: f32,
    pub gains: f32,
    pub losses: f32,
    pub wipeouts: u32,
    /// Masters who kept something back, and backers who found out.
    pub cheats: u32,
    pub found_out: u32,
    /// Raids paid for, the coin and food in them, those that brought something home,
    /// what the patrons had of it, and captains who kept it all.
    pub raids: u32,
    pub raid_coin: f32,
    pub raid_food: f32,
    pub raids_paid_off: u32,
    pub patron_coin: f32,
    pub patron_food: f32,
    pub patron_captives: u32,
    pub betrayals: u32,
    /// Hunts for bandits that someone paid for, the coin in them, and roads cleared.
    pub hunts: u32,
    pub bounty: f32,
    pub hunts_won: u32,
}

/// How things stand for a row of the CSV, counted over the run so far.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Year {
    pub caravans: u32,
    pub backed: u32,
    pub staked: f32,
    pub gains: f32,
    pub losses: f32,
    pub raids: u32,
    pub patron_take: f32,
}

/// Whom somebody put their means behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Backed {
    House(u32),
    Captain(SimId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Deed {
    Windfall,
    Wipeout,
    Raid,
    Rich,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Voyage,
    Raid,
}

/// What is remembered from month to month.
#[derive(Clone, Debug, Default)]
pub struct State {
    /// What each backer thinks of a house or captain, and since when.
    trust: BTreeMap<(SimId, Backed), (f32, u32)>,
    /// What houses still owe backers: house, backer, coin.
    owing: Vec<(u32, SimId, f32)>,
    /// What was staked lately: month, tribe, kind and coin.
    recent: Vec<(u32, u32, Kind, f32)>,
    told: BTreeMap<(Deed, u32), u32>,
}

pub fn on(world: &World) -> bool {
    world.cfg.risk_capital
}

/// Whether a people's chronicle should tell of this, which it does now and then.
fn telling(world: &mut World, deed: Deed, tribe: u32) -> bool {
    let month = world.month;
    if world.ventures.told.get(&(deed, tribe)).is_some_and(|&m| month < m + TOLD_AGAIN) {
        return false;
    }
    world.ventures.told.insert((deed, tribe), month);
    true
}

fn trust(world: &World, who: SimId, of: Backed) -> f32 {
    let Some(&(t, since)) = world.ventures.trust.get(&(who, of)) else { return 1.0 };
    t + (1.0 - t) * ((world.month - since) as f32 / FORGETS).min(1.0)
}

fn think(world: &mut World, who: SimId, of: Backed, by: f32) {
    let t = (trust(world, who, of) + by).clamp(0.0, MOST_TRUST);
    let month = world.month;
    world.ventures.trust.insert((who, of), (t, month));
}

fn note_recent(world: &mut World, tribe: u32, kind: Kind, coin: f32) {
    let month = world.month;
    world.ventures.recent.retain(|r| month < r.0 + 12);
    world.ventures.recent.push((month, tribe, kind, coin));
}

fn boldness(world: &World, id: SimId) -> f32 {
    MEEK + (BOLD - MEEK) * world.sim(id).t(Trait::Ambition) / 100.0
}

fn free(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    !crate::living::is(world, id) && s.alive && s.is_adult() && !s.sits_out && !s.is_bound(world.month) && s.bond.is_none()
}

// ---- Voyages ----

/// What those outside a house would put into its next voyage.
#[derive(Clone, Debug, Default)]
pub(crate) struct Subscription {
    offers: Vec<(SimId, f32)>,
    /// What the house would risk of its own.
    own: f32,
}

impl Subscription {
    /// How much dearer a load the house can buy for it.
    pub(crate) fn extra(&self) -> f32 {
        let all: f32 = self.offers.iter().map(|x| x.1).sum();
        all.min(self.own * BACKED_MOST / (1.0 - BACKED_MOST))
    }

    /// How much bigger a company it can send.
    pub(crate) fn grown(&self) -> f32 {
        if self.offers.is_empty() { 1.0 } else { (1.0 + self.extra() / self.own.max(0.01)).min(MOST_GROWN) }
    }
}

/// What backers have in a voyage that is on its way.
#[derive(Clone, Debug, Default)]
pub(crate) struct Stakes {
    paid: Vec<(SimId, f32)>,
    /// What the wares cost, what the house would have risked alone, and the food among them.
    cost: f32,
    own: f32,
    grain: f32,
}

/// Those of a house's camp with coin to spare who would put it on its road. What
/// the house still owes backers is paid first, as far as its chest goes.
pub(crate) fn subscribe(world: &mut World, house: u32, t: usize, cell: usize, own: f32) -> Subscription {
    if !on(world) {
        return Subscription::default();
    }
    pay_owed(world, house);
    let (master, tribe) = (world.guilds[house as usize].master, world.tribes[t].id);
    if own <= 0.0 || reputation::shunned(world, tribe, master, Some(house)) || reputation::of_house(world, tribe, house) < RUINED {
        return Subscription { offers: Vec::new(), own };
    }
    let price = trade::going(world, cell).coin;
    let name = reputation::trusted(world, tribe, master);
    let mut offers: Vec<(SimId, f32)> = Vec::new();
    for &id in &world.tribes[t].members {
        let s = world.sim(id);
        if s.camp != cell || !free(world, id) || s.guild.is_some_and(|g| matches!(world.guilds[g as usize].kind, GuildKind::Merchant | GuildKind::Slaver)) {
            continue;
        }
        let spare = guilds::minted(world, id) - KEPT / price;
        let regard = (name * trust(world, id, Backed::House(house))).min(MOST_TRUST);
        let offer = spare * boldness(world, id) * regard;
        if regard >= TRUSTS && offer >= LEAST_STAKE / price {
            offers.push((id, offer.min(spare)));
        }
    }
    offers.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
    offers.retain(|_| world.ventures_rng.gen_bool(BACKS));
    offers.truncate(MOST_BACKERS);
    Subscription { offers, own }
}

/// Backers hand over their share of a voyage that costs `cost`, each in the same
/// proportion of what they offered.
pub(crate) fn pay_in(world: &mut World, house: u32, sub: &Subscription, cost: f32, grain: f32) -> Stakes {
    if !on(world) {
        return Stakes::default();
    }
    let all: f32 = sub.offers.iter().map(|x| x.1).sum();
    let wanted = all.min(BACKED_MOST * cost);
    let mut paid = Vec::new();
    for &(id, offer) in &sub.offers {
        let coin = (wanted * offer / all).min(world.sim(id).coin);
        if coin <= 0.0 {
            continue;
        }
        banking::move_marks(world, Holder::Person(id), Holder::House(house as usize), coin, None);
        world.sim_mut(id).coin -= coin;
        world.guilds[house as usize].coffer += coin;
        paid.push((id, coin));
    }
    Stakes { paid, cost, own: sub.own, grain }
}

/// Nobody set out, and everybody has their coin again.
pub(crate) fn refund(world: &mut World, house: u32, stakes: &Stakes) {
    for &(id, coin) in &stakes.paid {
        banking::move_marks(world, Holder::House(house as usize), Holder::Person(id), coin, None);
        world.sim_mut(id).coin += coin;
        world.guilds[house as usize].coffer -= coin;
    }
}

/// A caravan is home having made `profit` in all, or lost it. Backers have their
/// coin and their share, or bear their share of the loss. Returns what is left to the house.
pub(crate) fn settle(world: &mut World, house: u32, stakes: &Stakes, profit: f32) -> f32 {
    if !on(world) {
        return profit;
    }
    let t = &mut world.stats.ventures;
    t.caravans += 1;
    t.carried += stakes.cost;
    t.grain_carried += stakes.grain;
    let staked: f32 = stakes.paid.iter().map(|x| x.1).sum();
    if staked <= 0.0 {
        return profit;
    }
    let (master, tribe, cell) = {
        let g = &world.guilds[house as usize];
        (g.master, g.tribe, g.cell)
    };
    let first = world.stats.ventures.backed == 0;
    let t = &mut world.stats.ventures;
    t.backed += 1;
    t.backed_carried += stakes.cost;
    t.staked += staked;
    t.stakes += stakes.paid.len() as u32;
    t.bigger += (stakes.cost > stakes.own * 1.001) as u32;
    note_recent(world, tribe, Kind::Voyage, staked);
    if first {
        let (who, sum) = stakes.paid.iter().copied().max_by(|x, y| x.1.total_cmp(&y.1).then(y.0.cmp(&x.0))).expect("someone staked");
        let text = format!("{} of the {} put {pieces:.1} coin into the next voyage of the merchant house of {}, the first anyone had staked on another's road", person(who), people(tribe), person(master), pieces = world.coins(sum));
        world.chronicle(ChronicleKind::Leadership, 3, tribe, text);
    }
    let price = trade::going(world, cell).coin;
    let grasp = reputation::grasp(world.sim(master));
    let mut taken = 0.0;
    for &(who, stake) in &stakes.paid {
        // Their share of the gain, or of the loss.
        let part = stake / stakes.cost * profit;
        let due = if part >= 0.0 { stake + BACKER_SHARE * part } else { (stake + part).max(0.0) };
        let cheated = due > 0.0 && grasp > 0.0 && !crate::living::is(world, master) && world.ventures_rng.gen_bool(CHEATS * grasp as f64);
        let got = if cheated { due * (1.0 - KEPT_BACK) } else { due };
        taken += got;
        pay(world, house, who, got);
        let t = &mut world.stats.ventures;
        t.returned += got;
        t.gains += (got - stake).max(0.0);
        t.losses += (stake - got).max(0.0);
        t.cheats += cheated as u32;
        let change = ((got - stake) / stake).clamp(-1.0, 0.5);
        think(world, who, Backed::House(house), change);
        if cheated && world.ventures_rng.gen_bool(FOUND_OUT) {
            world.stats.ventures.found_out += 1;
            think(world, who, Backed::House(house), -MOST_TRUST);
            reputation::spoken_of(world, tribe, master, Some(house), -0.2);
            violence::resent(world, who, master, 0.3, Cause::Unpaid);
            let text = format!("{} of the {} found that the merchant house of {} had kept back half of what was due to them, and would put nothing on its road again", person(who), people(tribe), person(master));
            world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
        } else if got <= 0.25 * stake {
            world.stats.ventures.wipeouts += 1;
            reputation::spoken_of(world, tribe, master, Some(house), -0.05);
            // Nobody writes down the loss of small change.
            if stake >= 1.0 / price && telling(world, Deed::Wipeout, tribe) {
                let text = format!("The caravan of the merchant house of {} came home with next to nothing, and {} of the {} lost the {pieces:.1} coin they had put into it", person(master), person(who), people(tribe), pieces = world.coins(stake));
                world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
            }
        } else if got - stake >= (0.5 * stake).max(1.0 / price) && telling(world, Deed::Windfall, tribe) {
            let text = format!("{} of the {} had {pieces:.1} coin back from the {original:.1} they had put on the road of the merchant house of {}", person(who), people(tribe), person(master), original = world.coins(stake), pieces = world.coins(got));
            world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
        }
    }
    // What the backers had of the voyage is no profit of the house's, and what it kept back is.
    profit + staked - taken
}

/// A house pays a backer from its chest, and owes them what isn't there.
fn pay(world: &mut World, house: u32, who: SimId, sum: f32) {
    let g = &mut world.guilds[house as usize];
    let now = sum.min(g.coffer).max(0.0);
    g.coffer -= now;
    if sum - now > 1e-3 {
        world.ventures.owing.push((house, who, sum - now));
    }
    banking::move_marks(world, Holder::House(house as usize), Holder::Person(who), now, None);
    world.sim_mut(who).coin += now;
}

fn pay_owed(world: &mut World, house: u32) {
    for (h, who, sum) in std::mem::take(&mut world.ventures.owing) {
        if !world.sim(who).alive {
            continue;
        }
        if h == house {
            pay(world, house, who, sum);
        } else if world.guilds[h as usize].ended.is_none() {
            world.ventures.owing.push((h, who, sum));
        }
    }
}

// ---- Raids and hunts ----

/// Whose chest or store something comes out of.
#[derive(Clone, Copy, Debug)]
enum Patron {
    Person(SimId),
    House(u32),
}

impl Patron {
    fn who(self, world: &World) -> SimId {
        match self {
            Patron::Person(id) => id,
            Patron::House(g) => world.guilds[g as usize].master,
        }
    }
}

/// What patrons would put up: each one's coin and food.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pledge {
    from: Vec<(Patron, f32, f32)>,
}

impl Pledge {
    pub(crate) fn is_empty(&self) -> bool {
        self.from.is_empty()
    }

    fn coin(&self) -> f32 {
        self.from.iter().map(|x| x.1).sum()
    }

    fn food(&self) -> f32 {
        self.from.iter().map(|x| x.2).sum()
    }

    /// Its worth for each of `heads`, up to a full wage.
    fn pay(&self, world: &World, t: usize, heads: usize) -> f32 {
        let price = world.tribes[t].cells.first().map_or(1.0, |&c| trade::going(world, c).coin);
        ((self.coin() * price + self.food()) / heads.max(1) as f32 / WAGE).min(1.0)
    }

    /// How much readier a captain is to go, and the men to follow.
    pub(crate) fn eagerness(&self, world: &World, t: usize, heads: usize) -> f32 {
        if self.is_empty() { 1.0 } else { 1.0 + self.pay(world, t, heads) }
    }
}

/// What someone has to spare for another's raid, in coin and food.
fn spare(world: &World, id: SimId) -> (f32, f32) {
    let s = world.sim(id);
    let food = (s.store - RESERVE * writing::need_of_all(world, id)).max(0.0);
    (spare_coin(world, id), food)
}

fn spare_coin(world: &World, id: SimId) -> f32 {
    (guilds::minted(world, id) - KEPT).max(0.0)
}

/// How well a captain's name stands with their people for leading a raid.
fn standing(world: &World, captain: SimId) -> f32 {
    let won = warbands::led_by(world, captain).map_or(0, |b| world.warbands[b].battles_won.min(6));
    let proven = 0.4 + warbands::renown(world.sim(captain)) + 0.1 * won as f32;
    (proven * reputation::trusted(world, world.sim(captain).tribe, captain)).min(MOST_TRUST)
}

/// Who of tribe `a` would pay `captain` to go raiding: the few who have most to
/// put in, the bolder and the surer of the captain the more. Nobody pays a party of
/// `heads` more than a full wage each.
pub(crate) fn pledge(world: &World, a: usize, captain: SimId, heads: usize) -> Pledge {
    if !on(world) {
        return Pledge::default();
    }
    let standing = standing(world, captain);
    let mut from: Vec<(Patron, f32, f32)> = Vec::new();
    for &id in &world.tribes[a].members {
        let s = world.sim(id);
        let daring = s.t(Trait::Ambition) >= DARING || nobility::noble(world, id) || world.tribes[a].chief == Some(id);
        // Spares a look into the larders of those who have nothing.
        if s.store + s.coin < LEAST_PLEDGE || id == captain || !daring || !free(world, id) || warbands::comrades(world, id, captain) || s.grudges.iter().any(|g| g.against == captain) {
            continue;
        }
        let regard = standing * trust(world, id, Backed::Captain(captain));
        if regard < TRUSTS {
            continue;
        }
        let share = (PLEDGE * boldness(world, id) / BOLD * regard).min(PLEDGE);
        let (coin, food) = spare(world, id);
        let (coin, food) = (share * coin, share * food);
        if coin + food >= LEAST_PLEDGE {
            from.push((Patron::Person(id), coin, food));
        }
    }
    from.sort_by(|x, y| (y.1 + y.2).total_cmp(&(x.1 + x.2)).then(x.0.who(world).cmp(&y.0.who(world))));
    from.truncate(MOST_PATRONS);
    let mut pledge = Pledge { from };
    let price = world.tribes[a].cells.first().map_or(1.0, |&c| trade::going(world, c).coin);
    let worth = pledge.coin() * price + pledge.food();
    let share = (WAGE * heads as f32 / worth.max(0.01)).min(1.0);
    for x in &mut pledge.from {
        (x.1, x.2) = (share * x.1, share * x.2);
    }
    pledge
}

/// The patrons hand over what they pledged. Coin goes to the men as their pay,
/// and food fills those who are hungry, the rest going home with them.
fn pay_out(world: &mut World, pledge: &Pledge, party: &[SimId]) -> (f32, f32) {
    let men: Vec<SimId> = party.iter().copied().filter(|&m| world.sim(m).alive).collect();
    if men.is_empty() {
        return (0.0, 0.0);
    }
    let (mut coin, mut food) = (0.0, 0.0);
    let mut marks = Marks::default();
    for &(patron, c, f) in &pledge.from {
        let c = match patron {
            Patron::Person(id) => {
                let s = world.sim_mut(id);
                let (c, f) = (c.min(s.coin).max(0.0), f.min(s.store).max(0.0));
                s.coin -= c;
                s.store -= f;
                food += f;
                marks.add(banking::take(world, Holder::Person(id), c, None));
                c
            }
            Patron::House(g) => {
                let chest = &mut world.guilds[g as usize].coffer;
                let c = c.min(*chest).max(0.0);
                *chest -= c;
                marks.add(banking::take(world, Holder::House(g as usize), c, None));
                c
            }
        };
        coin += c;
    }
    let n = men.len() as f32;
    for (i, &m) in men.iter().enumerate() {
        banking::put(world, Holder::Person(m), marks.share(1.0 / (men.len() - i) as f32));
        world.sim_mut(m).coin += coin / n;
        let eaten = (food / n).min((world.sim(m).starvation + 1.0).max(0.0));
        world.sim_mut(m).starvation -= eaten;
        let keeper = crate::household::across_camps(world, m);
        world.sim_mut(keeper).store += food / n - eaten;
    }
    world.stats.guilds.coin_traded += coin;
    (coin, food)
}

/// A captain leads a raid that patrons pay for, and settles with them afterwards.
pub(crate) fn raid(world: &mut World, a: usize, b: usize, captain: SimId, mut party: Vec<SimId>, pledge: Pledge) {
    if pledge.is_empty() {
        intertribal::warband_raid(world, a, b, captain, party);
        return;
    }
    let (tribe, them) = (world.tribes[a].id, world.tribes[b].id);
    let before: Vec<SimId> = world.tribes[a].members.clone();
    let (attacks, loot, coin_looted) = (world.stats.attacks, world.stats.loot, world.stats.guilds.coin_looted);
    if let Some(id) = intertribal::warband_raid(world, a, b, captain, party.clone()) {
        party.retain(|&m| m != id);
    }
    // They never set out, and nobody is paid.
    if world.stats.attacks == attacks {
        return;
    }
    let (food, coin) = (world.stats.loot - loot, world.stats.guilds.coin_looted - coin_looted);
    let (stake_coin, stake_food) = pay_out(world, &pledge, &party);
    let stake = stake_coin + stake_food;
    let first = world.stats.ventures.raids == 0;
    let t = &mut world.stats.ventures;
    t.raids += 1;
    t.raid_coin += stake_coin;
    t.raid_food += stake_food;
    note_recent(world, tribe, Kind::Raid, stake);
    let lead = pledge.from[0].0.who(world);
    let others = match pledge.from.len() {
        1 => String::new(),
        2 => " and another".into(),
        n => format!(" and {} others", n - 1),
    };
    if first || telling(world, Deed::Raid, tribe) {
        let tail = if first { ", the first raid anyone had paid for" } else { "" };
        let text = format!("{}{others} paid {} of the {} {stake:.0} months of food to raid the {}, for a share of whatever came back{tail}", person(lead), person(captain), people(tribe), people(them));
        world.chronicle(ChronicleKind::War, if first { 3 } else { 1 }, tribe, text);
    }
    let taken: Vec<SimId> = world.tribes[a].members.iter().copied().filter(|m| !before.contains(m) && world.sim(*m).alive).collect();
    if food + coin <= 0.0 && taken.is_empty() {
        for &(patron, ..) in &pledge.from {
            let who = patron.who(world);
            think(world, who, Backed::Captain(captain), -0.4);
        }
        reputation::spoken_of(world, tribe, captain, None, -0.05);
        return;
    }
    world.stats.ventures.raids_paid_off += 1;
    let grasp = reputation::grasp(world.sim(captain));
    if world.sim(captain).alive && grasp > 0.0 && world.ventures_rng.gen_bool(BETRAYS * grasp as f64) {
        world.stats.ventures.betrayals += 1;
        for &(patron, ..) in &pledge.from {
            let who = patron.who(world);
            think(world, who, Backed::Captain(captain), -MOST_TRUST);
            violence::resent(world, who, captain, 0.4, Cause::Unpaid);
        }
        reputation::spoken_of(world, tribe, captain, None, -0.25);
        let text = format!("{} of the {} came home loaded from the {} and kept every bit of it from {}{others}, who had paid for the raid", person(captain), people(tribe), people(them), person(lead));
        world.chronicle(ChronicleKind::War, 2, tribe, text);
        return;
    }
    // The patrons' share, out of what the captain has of it.
    let (mut got_food, mut got_coin) = (0.0, 0.0);
    let keeper = crate::household::across_camps(world, captain);
    for &(patron, c, f) in &pledge.from {
        let weight = (c + f) / (pledge.coin() + pledge.food()).max(0.01);
        let who = patron.who(world);
        let k = world.sim(captain);
        let coin = (PATRON_SHARE * coin * weight).min(k.coin).max(0.0);
        let from_store = (PATRON_SHARE * food * weight).min(world.sim(keeper).store).max(0.0);
        world.sim_mut(captain).coin -= coin;
        world.sim_mut(keeper).store -= from_store;
        match patron {
            Patron::Person(id) => {
                banking::move_marks(world, Holder::Person(captain), Holder::Person(id), coin, None);
                world.sim_mut(id).coin += coin;
                crate::household::put(world, id, from_store);
            }
            Patron::House(g) => {
                banking::move_marks(world, Holder::Person(captain), Holder::House(g as usize), coin, None);
                world.guilds[g as usize].coffer += coin;
                world.guilds[g as usize].larder += from_store;
            }
        }
        (got_coin, got_food) = (got_coin + coin, got_food + from_store);
        let back = coin + from_store;
        think(world, who, Backed::Captain(captain), ((back - c - f) / (c + f)).clamp(-0.3, 0.5));
    }
    // A captive for every few goes to whoever paid most.
    let owed = PATRON_SHARE * taken.len() as f32;
    let owed = owed as usize + world.ventures_rng.gen_bool((owed - owed.floor()) as f64) as usize;
    let mut handed = 0;
    for &id in &taken {
        let s = world.sim(id);
        if handed >= owed || id == lead || s.partner.is_some() || s.concubine_of.is_some() || s.bond.is_none() || !world.sim(lead).alive || !bondage::room_for(world, lead, 1) {
            continue;
        }
        bondage::hand_over(world, id, lead);
        handed += 1;
    }
    let t = &mut world.stats.ventures;
    t.patron_coin += got_coin;
    t.patron_food += got_food;
    t.patron_captives += handed as u32;
    reputation::spoken_of(world, tribe, captain, None, 0.05);
    if got_coin + got_food >= stake && telling(world, Deed::Rich, tribe) {
        let slaves = if handed > 0 { format!(" and {handed} of the captives") } else { String::new() };
        let text = format!("{}{others}, who had paid for {}'s raid on the {}, had {:.0} months of food{slaves} of what was carried off", person(lead), person(captain), people(them), got_coin + got_food);
        world.chronicle(ChronicleKind::War, 2, tribe, text);
    }
}

/// Merchant houses and the rich of tribe `t` may put up a bounty for clearing
/// the road by `lair`, which draws more men to the chief's hunt. Nothing is
/// paid unless they go.
pub(crate) fn bounty(world: &World, t: usize, lair: usize, chief: SimId, party: &mut Vec<SimId>) -> Pledge {
    if !on(world) || party.is_empty() {
        return Pledge::default();
    }
    let tribe = world.tribes[t].id;
    let mut from: Vec<(Patron, f32, f32)> = Vec::new();
    for g in guilds::houses(world) {
        let house = &world.guilds[g as usize];
        let coin = (PLEDGE * (house.coffer - KEPT)).min(MOST_HANDS as f32 * WAGE);
        if house.tribe == tribe && !crate::living::is(world, house.master) && coin >= LEAST_PLEDGE {
            from.push((Patron::House(g), coin, 0.0));
        }
    }
    for &id in &world.tribes[t].members {
        let s = world.sim(id);
        if id == chief || s.t(Trait::Ambition) < DARING || !free(world, id) || party.contains(&id) || s.guild.is_some_and(|g| world.guilds[g as usize].kind == GuildKind::Merchant) {
            continue;
        }
        let coin = (PLEDGE * boldness(world, id) / BOLD * spare_coin(world, id)).min(MOST_HANDS as f32 * WAGE);
        if coin >= LEAST_PLEDGE {
            from.push((Patron::Person(id), coin, 0.0));
        }
    }
    from.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.who(world).cmp(&y.0.who(world))));
    from.truncate(MOST_PATRONS);
    let pledge = Pledge { from };
    let price = trade::going(world, lair).coin;
    let hands = ((pledge.coin() * price / WAGE) as usize).min(MOST_HANDS);
    if hands == 0 {
        return Pledge::default();
    }
    let extra = bandits::hands(world, t, lair, party, hands);
    if extra.is_empty() {
        return Pledge::default();
    }
    party.extend(extra);
    pledge
}

/// The hunt that a bounty paid for is over. If the road was cleared, those who
/// paid have their share of the coin found.
pub(crate) fn hunted(world: &mut World, t: usize, chief: SimId, pledge: &Pledge, party: &[SimId], (cleared, coin_looted): (u32, f32)) {
    if pledge.is_empty() {
        return;
    }
    let found = world.stats.guilds.coin_looted - coin_looted;
    let won = world.stats.bandits.cleared > cleared;
    let (paid, _) = pay_out(world, pledge, party);
    let tribe = world.tribes[t].id;
    let st = &mut world.stats.ventures;
    st.hunts += 1;
    st.bounty += paid;
    st.hunts_won += won as u32;
    note_recent(world, tribe, Kind::Raid, paid);
    let lead = pledge.from[0].0.who(world);
    if telling(world, Deed::Raid, tribe) {
        let end = if won { "cleared the road" } else { "were beaten off" };
        let text = format!("{} of the {} paid {pieces:.0} coin for men to hunt the bandits, who {end}", person(lead), people(tribe), pieces = world.coins(paid));
        world.chronicle(ChronicleKind::War, 1, tribe, text);
    }
    if !won {
        return;
    }
    let mut left = (PATRON_SHARE * found).min(world.sim(chief).coin).max(0.0);
    let share = left / pledge.coin().max(0.01);
    for &(patron, c, _) in &pledge.from {
        let coin = (share * c).min(left);
        left -= coin;
        world.sim_mut(chief).coin -= coin;
        match patron {
            Patron::Person(id) => {
                banking::move_marks(world, Holder::Person(chief), Holder::Person(id), coin, None);
                world.sim_mut(id).coin += coin;
            }
            Patron::House(g) => {
                banking::move_marks(world, Holder::Person(chief), Holder::House(g as usize), coin, None);
                world.guilds[g as usize].coffer += coin;
            }
        }
        world.stats.ventures.patron_coin += coin;
    }
}

// ---- Outputs ----

/// The report's line on what was staked on others.
pub(crate) fn line(world: &World, t: &Tally) -> String {
    format!(
        "Ventures: {} of {} caravans had outside coin in them ({:.0} of {:.0} coin of wares carried, {:.0} months of grain in all), {} stakes of {:.0} coin, {} voyages bigger than the house would have sent alone; backers had {:.0} back, {:.0} gained and {:.0} lost, {} wiped out, {} shares kept back and {} found out; {} raids paid for with {:.0} coin and {:.0} food, {} of them brought something home, patrons had {:.0} coin, {:.0} food and {} captives, {} captains kept it all; {} bandit hunts paid for with {:.0} coin, {} cleared the road",
        t.backed, t.caravans, world.coins(t.backed_carried), world.coins(t.carried), t.grain_carried, t.stakes, world.coins(t.staked), t.bigger,
        world.coins(t.returned), world.coins(t.gains), world.coins(t.losses), t.wipeouts, t.cheats, t.found_out,
        t.raids, world.coins(t.raid_coin), t.raid_food, t.raids_paid_off, world.coins(t.patron_coin), t.patron_food, t.patron_captives, t.betrayals,
        t.hunts, world.coins(t.bounty), t.hunts_won
    )
}

/// The CSV's columns, and a row of them.
pub(crate) const CSV_HEAD: &str = ",caravans,backed_caravans,venture_coin,backer_gains,backer_losses,paid_raids,patron_take";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{},{:.1},{:.1},{:.1},{},{:.1}", self.caravans, self.backed, self.staked, self.gains, self.losses, self.raids, self.patron_take)
    }
}

pub(crate) fn year(world: &World) -> Year {
    if !on(world) {
        return Year::default();
    }
    let t = &world.stats.ventures;
    Year { caravans: t.caravans, backed: t.backed, staked: t.staked, gains: t.gains, losses: t.losses, raids: t.raids + t.hunts, patron_take: t.patron_coin + t.patron_food }
}

/// For the live view: what has been staked in a tribe this past year, as
/// `,"risk":[voyages backed, raids and hunts paid for, coin staked]`, and nothing
/// where nobody stakes anything.
pub(crate) fn shown(world: &World, tribe: u32) -> String {
    if !on(world) {
        return String::new();
    }
    let here = || world.ventures.recent.iter().filter(|r| r.1 == tribe && world.month < r.0 + 12);
    let of = |kind: Kind| here().filter(|r| r.2 == kind).count();
    let coin = world.coins(here().map(|r| r.3).sum::<f32>());
    format!(",\"risk\":[{},{},{coin:.0}]", of(Kind::Voyage), of(Kind::Raid))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// A house of the first three of a tribe, who all live at one camp with the rest.
    fn house() -> (World, u32, Vec<SimId>) {
        let cfg = Config { grid: 6, founding_tribes: 1, starting_population: 12, risk_capital: true, ..Config::flat() };
        let mut w = World::new(cfg, 7);
        let m = w.tribes[0].members.clone();
        let camp = w.tribes[0].cells[0];
        for &id in &m {
            let s = w.sim_mut(id);
            (s.age, s.camp, s.starvation, s.coin, s.store) = (300, camp, 0.0, 0.0, 0.0);
            s.traits.set(Trait::Ambition, 60.0);
            s.traits.set(Trait::Generosity, 90.0);
        }
        w.activate(0);
        let g = guilds::form(&mut w, GuildKind::Merchant, m[0], &m[1..3]) as u32;
        // Back in its place.
        w.activate(0);
        for &id in &m[..3] {
            w.sim_mut(id).guild = Some(g);
        }
        w.guilds[g as usize].coffer = 20.0;
        (w, g, m)
    }

    fn coin(w: &World) -> f32 {
        w.sims.iter().map(|s| s.coin).sum::<f32>() + w.guilds.iter().map(|g| g.coffer).sum::<f32>()
    }

    /// Coin that a backer is made to stake on a voyage costing `cost`.
    fn staked(w: &mut World, g: u32, backer: SimId, cost: f32) -> Stakes {
        w.sim_mut(backer).coin = 10.0;
        let sub = Subscription { offers: vec![(backer, 5.0)], own: 7.0 };
        pay_in(w, g, &sub, cost, 0.0)
    }

    #[test]
    fn whoever_is_played_neither_backs_a_raid_nor_cheats_a_backer() {
        let (mut w, g, m) = house();
        w.sim_mut(m[5]).store = 500.0;
        assert!(!pledge(&w, 0, m[4], 5).from.is_empty());
        crate::living::act(&mut w, crate::god::Act::Live(Some(m[5]))).unwrap();
        assert!(pledge(&w, 0, m[4], 5).from.is_empty());
        crate::living::act(&mut w, crate::god::Act::Live(Some(m[0]))).unwrap();
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 0.0);
        let stakes = staked(&mut w, g, m[5], 10.0);
        let before = w.ventures_rng.get_word_pos();
        settle(&mut w, g, &stakes, 0.0);
        assert_eq!(w.ventures_rng.get_word_pos(), before);
    }

    #[test]
    fn backers_share_what_a_voyage_makes_and_bear_what_it_loses() {
        for (profit, back) in [(6.0, 11.5), (0.0, 10.0), (-6.0, 7.0), (-20.0, 5.0)] {
            let (mut w, g, m) = house();
            let stakes = staked(&mut w, g, m[5], 10.0);
            assert_eq!(stakes.paid, [(m[5], 5.0)]);
            let before = coin(&w);
            let chest = w.guilds[g as usize].coffer;
            // What the road made or cost is already in the house's chest.
            w.guilds[g as usize].coffer += profit;
            let kept = settle(&mut w, g, &stakes, profit);
            assert!((w.sim(m[5]).coin - back).abs() < 1e-4, "{profit}: {}", w.sim(m[5]).coin);
            assert!((coin(&w) - before - profit).abs() < 1e-4, "no coin is made or lost");
            assert!((w.guilds[g as usize].coffer - chest - kept + 5.0).abs() < 1e-4, "the rest is the house's");
            let t = &w.stats.ventures;
            assert_eq!((t.backed, t.stakes, t.wipeouts), (1, 1, (profit <= -20.0) as u32));
        }
    }

    #[test]
    fn a_house_that_loses_their_coin_is_backed_no_more() {
        let (mut w, g, m) = house();
        for _ in 0..2 {
            let stakes = staked(&mut w, g, m[5], 5.0);
            w.guilds[g as usize].coffer -= 5.0;
            settle(&mut w, g, &stakes, -5.0);
        }
        assert!(trust(&w, m[5], Backed::House(g)) < TRUSTS);
        w.month += 12 * 20;
        assert_eq!(trust(&w, m[5], Backed::House(g)), 1.0, "it is forgotten in the end");
    }

    #[test]
    fn a_voyage_that_never_sets_out_costs_nothing() {
        let (mut w, g, m) = house();
        let before = coin(&w);
        let stakes = staked(&mut w, g, m[5], 10.0);
        refund(&mut w, g, &stakes);
        assert_eq!((w.sim(m[5]).coin, coin(&w)), (10.0, before + 10.0));
    }

    #[test]
    fn nobody_pays_a_party_more_than_its_wage() {
        let (mut w, _, m) = house();
        for &id in &m[5..9] {
            w.sim_mut(id).store = 500.0;
        }
        let pledge = pledge(&w, 0, m[4], 5);
        assert_eq!(pledge.from.len(), MOST_PATRONS);
        assert!((pledge.food() + pledge.coin() - 5.0 * WAGE).abs() < 1e-3, "{pledge:?}");
        assert_eq!(pledge.eagerness(&w, 0, 5), 2.0);
        assert_eq!(Pledge::default().eagerness(&w, 0, 5), 1.0);
    }

    #[test]
    fn whoever_feeds_many_has_less_to_spare_for_a_raid() {
        let (mut w, _, m) = house();
        let alone = writing::need_of_all(&w, m[5]);
        // Plenty for one, and not for four.
        w.sim_mut(m[5]).store = 2.0 * RESERVE * alone;
        assert!(close(spare(&w, m[5]).1, RESERVE * alone));
        for &id in &m[6..9] {
            w.sim_mut(id).patron = Some(m[5]);
        }
        assert_eq!(spare(&w, m[5]).1, 0.0, "it is what their followers live on");
        w.sim_mut(m[5]).store = 500.0;
        let all: f32 = m[5..9].iter().map(|&id| crate::food::need(&w, id)).sum();
        assert!(close(spare(&w, m[5]).1, 500.0 - RESERVE * all));
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-2
    }

    #[test]
    fn switched_off_nobody_stakes_anything() {
        let (mut w, g, m) = house();
        w.cfg.risk_capital = false;
        w.sim_mut(m[5]).coin = 10.0;
        w.sim_mut(m[5]).store = 500.0;
        let camp = w.tribes[0].cells[0];
        let sub = subscribe(&mut w, g, 0, camp, 10.0);
        assert_eq!((sub.extra(), sub.grown()), (0.0, 1.0));
        assert!(pledge(&w, 0, m[4], 5).is_empty());
        assert_eq!((settle(&mut w, g, &Stakes::default(), 3.0), &w.stats.ventures), (3.0, &Tally::default()));
    }

    #[test]
    fn a_whole_world_stakes_coin_and_loses_none() {
        let run = || {
            let cfg = Config { years: 40, farming_tribes: 4, mining: false, horses: false, hierarchy: false, risk_capital: true, ..Config::default().lawful() };
            let mut w = World::new(cfg, 10);
            while w.month < 40 * 12 {
                w.step();
                assert!(w.sims.iter().all(|s| s.coin >= 0.0), "nobody owes coin");
                assert!(w.guilds.iter().all(|g| g.coffer >= -1e-3));
            }
            w
        };
        let w = run();
        let (t, g) = (&w.stats.ventures, &w.stats.guilds);
        assert!(t.backed > 0 && t.staked > 0.0 && t.returned > 0.0, "{t:?}");
        let there = coin(&w);
        assert!((there - (g.coin_minted - g.coin_buried)).abs() < 0.05, "{there} left of {} less {}", g.coin_minted, g.coin_buried);
        assert_eq!(run().fingerprint(), w.fingerprint());
    }
}
