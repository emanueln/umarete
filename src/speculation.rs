//! Those who buy grain to sell it when it is dear.
//!
//! Merchant houses, and rich people who have a granary or a pit to keep it in, remember
//! what grain went for at their market in each month of the last few years, and how far it
//! strayed from that. From it they work out what they could get for a month of food if they
//! kept it, less what would spoil and what the wait is worth to them. While grain is a good
//! deal cheaper than that they buy, from whoever has more than they need until the harvest,
//! and as soon as it is dearer they sell. Buying makes it dearer and selling cheaper.
//!
//! No two of them see it alike. The bold hold out for more than the usual price, the
//! patient mind waiting less, and the less clever someone is the more they go by hunches, and
//! by which way the price has been going. Some buy dear and sell cheap, or keep it until the
//! mice have had it.
//!
//! **A hoard** isn't on offer until its owner wants to sell, so it doesn't count when prices
//! are set. It lies at the owner's seat. It spoils like other grain, thieves and
//! raiders come for it, and it burns with the house. A dead owner's kin have it, and the
//! people of a house that is no more share it out.
//!
//! **Hatred.** Those who starve next to a full granary hold it against whoever has the key,
//! and give them a bad name. When there are many of them they may break it open. Whoever asks
//! less than they could get, or gives bread away, is thought the better of. Nothing here says whether
//! hoards do any good: they take grain off the market in fat years and bring it back in
//! lean ones, as far as those who own them guess right.
//!
//! Rolls are on `World::speculation_rng`. `--no-speculation` turns it all off.

use crate::banking::{self, Holder};
use crate::camp;
use crate::coin;
use crate::crime;
use crate::culture;
use crate::disasters;
use crate::farm;
use crate::food;
use crate::genes::Trait;
use crate::guilds::{self, GuildKind};
use crate::maths::{self, Maths};
use crate::money;
use crate::reputation;
use crate::sim::{DeathCause, SimId};
use crate::tech::{self, Tech};
use crate::trade::{self, Cargo};
use crate::urban;
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, World, people, person};
use crate::worth;
use rand::Rng;

/// Years that prices are remembered for, how far they are thought to stray before anyone
/// knows better, and months someone has to have watched a market before they speculate.
const REMEMBERED: f32 = 5.0;
const AT_FIRST: f32 = 0.1;
const WATCHED: u32 = 12;
/// How far ahead anyone looks, in months.
const AHEAD: usize = 24;
/// How much of the usual spread above the usual price the timid and the boldest hold out for.
const HOLDS_OUT: [f32; 2] = [0.2, 1.8];
/// What a month of waiting is worth to someone with no restraint, as a share of the price.
pub(crate) const IMPATIENCE: f32 = 0.03;
/// How far someone without any wits follows a price that has risen or fallen in a quarter.
const FOLLOWS: f32 = 0.8;
/// How far a hunch strays in a month, and what is left of it after one.
const HUNCH: f32 = 0.12;
const LASTS: f32 = 0.9;
/// Gain below which the timid don't buy, as a share of the price.
const MARGIN: f32 = 0.3;

/// Coin someone keeps in hand, the share of the rest that goes into grain in a month, and coin
/// from which someone without a house is rich enough to think of it, and the monthly chance.
const IN_HAND: f32 = 3.0;
const STAKE: f32 = 0.3;
const RICH: f32 = 4.0;
const TAKES_IT_UP: f64 = 0.1;
/// Months of food that a granary holds, how much more for each of a house, and what is left of that for
/// those who can't build one.
const ROOM: f32 = 15.0;
const ROOM_EACH: f32 = 4.0;
const PIT_ONLY: f32 = 0.5;
/// Share of what they could spare that sellers part with at once, the most that changes hands at one price,
/// and how many such lots someone buys in a month.
const PARTS_WITH: f32 = 0.5;
const LOT: f32 = 3.0;
const LOTS: usize = 8;
/// How much a month of food for everyone at a market moves the price, and how far it can be moved.
const MOVES: f32 = 0.4;
const CHEAPEST: f32 = 0.4;
const DEAREST: f32 = 3.0;

/// Hunger from which people buy, and months of food that those with coin like to have in the house.
const BUYS: f32 = 0.1;
const LIKES_TO_HAVE: f32 = 1.0;
/// How far above the usual price the most grasping go.
const OVER: f32 = 3.0;
/// Share of a hoard that the most generous give away in a month to those who can't pay.
const GIVES: f32 = 0.15;
/// Steps that a house takes grain to sell, what is lost on each, how much more it must fetch there, the least
/// worth taking and the most.
pub(crate) const GOES: usize = 4;
pub(crate) const ON_THE_WAY: f32 = 0.04;
pub(crate) const WORTH_IT: f32 = 1.25;
const LEAST_LOAD: f32 = 2.0;
const MOST_LOAD: f32 = 8.0;

/// How much above the usual price grain is dear, hunger from which people hate whoever has it, food in a hoard
/// from which it is one, and how much they hate them in a month.
const DEAR: f32 = 1.2;
const STARVING: f32 = 0.3;
const HOARD: f32 = 3.0;
const HATED: f32 = 0.2;
/// What it does to someone's name if everyone at their market starves, or is sold a month of food for half the price.
const BLAMED: f32 = 0.15;
const PRAISED: f32 = 0.3;
/// Hunger from which people steal from a hoard, the monthly chance at its worst, what one carries, and how
/// much likelier than for other thefts it is to be seen.
const DRIVEN: f32 = 0.5;
const STEALS: f32 = 0.15;
const CARRIES: f32 = 2.0;
const WATCHED_OVER: f32 = 0.2;
/// Fewest who break a granary open, the monthly chance if everyone in a camp would, how far a harsh chief puts them
/// off, how much better those inside stand, what each carries off, and what is trodden into the ground.
const CROWD: usize = 5;
const RIOTS: f32 = 0.5;
const COWED: f32 = 0.6;
const BEHIND_WALLS: f32 = 1.5;
const ARMFUL: f32 = 2.0;
const TRODDEN: f32 = 0.15;
/// Chance that someone dies of it, and what is left of the crowd's hatred afterwards.
const DIES: f64 = 0.25;
const SATISFIED: f32 = 0.3;
/// Share of a hoard that is lost when the house burns down.
const BURNS: f32 = 0.7;

/// Food and coin that people talk about, those who must starve for it, and months until they talk of the same one again.
const TOLD_FOOD: f32 = 10.0;
const TOLD_COIN: f32 = 10.0;
const TOLD_STARVING: usize = 5;
const TOLD_AGAIN: u32 = 24;

/// What grain went for at a market, in coin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Past {
    /// By the month of the year, and how far it strayed from that.
    pub usual: [f32; 12],
    pub spread: [f32; 12],
    /// Months anyone has kept count of it.
    pub seen: u32,
    /// The last three months, the latest first.
    pub last: [f32; 3],
}

/// Whose a hoard is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// A merchant house, by its place in `World::guilds`.
    House(u32),
    Person(SimId),
}

/// Grain that someone bought to sell again.
#[derive(Clone, Debug, PartialEq)]
pub struct Hoard {
    pub owner: Owner,
    /// Where it lies, and among which people.
    pub cell: usize,
    pub tribe: u32,
    /// Months of food.
    pub food: f32,
    /// What was paid for it, less what the food sold so far had cost, and what came in beyond that.
    pub paid: f32,
    pub made: f32,
    /// How much more or less than reckoning says they feel it will go for.
    pub hunch: f32,
    /// Coin made while grain was dear that nobody has told of yet, and when it was last told that they held it back.
    pub windfall: f32,
    pub told: u32,
}

/// What came of it, over a run. Food in months, and coin.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub bought: f64,
    pub spent: f64,
    pub sold: f64,
    pub earned: f64,
    /// Of what was sold, that which went to the hungry, that which was sold while grain was dear, and that which was taken to another market.
    pub to_hungry: f64,
    pub when_dear: f64,
    pub abroad: f64,
    /// Food given away, eaten by the owner's own, spoiled, stolen, carried off or trodden down by crowds, taken by raiders, burned
    /// or lost on the road, handed over to anyone else who took it, and left to others when a house ended or its owner died.
    pub given: f64,
    pub own: f64,
    pub spoiled: f64,
    pub stolen: f64,
    pub broken: f64,
    pub raided: f64,
    pub burned: f64,
    pub seized: f64,
    pub left: f64,
    /// Hoards that were sold off or came to nothing, with a gain and with a loss, and what those came to.
    pub gained: (u32, f64),
    pub lost: (u32, f64),
    /// Most anyone ever had put by.
    pub most: f32,
    /// People who held it against someone, by the month, thefts, and times a crowd tried to break a granary open, did so, and how many died of it.
    pub hated: u32,
    pub thefts: u32,
    pub riots: u32,
    pub opened: u32,
    pub dead: u32,
}

pub fn on(world: &World) -> bool {
    world.cfg.speculation && guilds::on(world)
}

// ---- What others may ask of a hoard ----

fn of(world: &World, owner: Owner) -> Option<usize> {
    world.hoards.iter().position(|h| h.owner == owner)
}

/// Months of food a merchant house has hoarded.
pub fn hoard(world: &World, guild: usize) -> f32 {
    of(world, Owner::House(guild as u32)).map_or(0.0, |k| world.hoards[k].food)
}

/// Months of food in all the hoards that lie on a parcel.
pub fn hoarded_at(world: &World, cell: usize) -> f32 {
    world.hoards.iter().filter(|h| h.cell == cell).map(|h| h.food).sum()
}

/// Someone else takes up to so much food out of hoard `k` of `World::hoards`, and it is theirs to
/// hand out. Returns how much it was.
pub fn take(world: &mut World, k: usize, food: f32) -> f32 {
    let food = food.min(world.hoards[k].food).max(0.0);
    world.hoards[k].food -= food;
    world.stats.speculation.seized += food as f64;
    food
}

/// What a house's hoard is worth to it: what it cost, or less if little is left.
pub(crate) fn worth(world: &World, house: u32) -> f32 {
    of(world, Owner::House(house)).map_or(0.0, |k| world.hoards[k].paid.min(world.hoards[k].food))
}

/// All there is in hoards, and how many there are.
pub fn now(world: &World) -> (f32, u32) {
    let full = || world.hoards.iter().filter(|h| h.food > 0.0);
    (full().map(|h| h.food).sum(), full().count() as u32)
}

// ---- What becomes of it ----

/// Whoever decides about it.
fn hand(world: &World, owner: Owner) -> SimId {
    match owner {
        Owner::House(g) => world.guilds[g as usize].master,
        Owner::Person(id) => id,
    }
}

fn purse(world: &World, owner: Owner) -> f32 {
    match owner {
        Owner::House(g) => world.guilds[g as usize].coffer,
        Owner::Person(id) => world.sim(id).coin,
    }
}

fn owner_purse(owner: Owner) -> Holder {
    match owner {
        Owner::House(g) => Holder::House(g as usize),
        Owner::Person(id) => Holder::Person(id),
    }
}

fn put_in(world: &mut World, owner: Owner, coin: f32) {
    match owner {
        Owner::House(g) => world.guilds[g as usize].coffer += coin,
        Owner::Person(id) => world.sim_mut(id).coin += coin,
    }
}

/// Whether someone is one of those it belongs to.
fn theirs(world: &World, owner: Owner, id: SimId) -> bool {
    match owner {
        Owner::House(g) => world.sim(id).guild == Some(g),
        Owner::Person(o) => o == id || farm::family(world, o).contains(&id),
    }
}

/// What people call whoever owns it.
fn called(world: &World, owner: Owner) -> String {
    match owner {
        Owner::House(_) => format!("The house of {}", person(hand(world, owner))),
        Owner::Person(id) => person(id),
    }
}

/// Share of it that spoils in a month: less for those who know how to build a granary, less with
/// salt, and less in a town.
fn spoils(world: &World, owner: Owner, tribe: u32, cell: usize) -> f32 {
    let knows = |id: SimId| tech::knows(world.sim(id).knows, Tech::Granary);
    let built = match owner {
        Owner::House(g) => world.guilds[g as usize].members.iter().any(|&m| knows(m)),
        Owner::Person(id) => knows(id),
    };
    let lost = if built { farm::GRANARY_SPOILAGE.min(world.cfg.spoilage) } else { world.cfg.spoilage };
    let salted = std::iter::once(&*world.tribe).chain(&world.tribes).any(|t| t.id == tribe && t.salted) || crate::ores::on(world) && world.sim(hand(world, owner)).purse.salted;
    lost * if salted { crate::mining::SALTED_SPOILAGE } else { 1.0 } * urban::grain_loss(world, cell)
}

/// A hoard is closed: what it cost and never brought in is lost.
fn close(world: &mut World, k: usize) {
    let h = world.hoards.remove(k);
    let made = (h.made - h.paid) as f64;
    let t = &mut world.stats.speculation;
    let side = if made >= 0.0 { &mut t.gained } else { &mut t.lost };
    *side = (side.0 + 1, side.1 + made);
}

/// A house is no more. Returns the food there was, for whoever shares out the rest.
pub(crate) fn wind_up(world: &mut World, house: usize) -> f32 {
    let Some(k) = of(world, Owner::House(house as u32)) else { return 0.0 };
    let food = std::mem::take(&mut world.hoards[k].food);
    world.stats.speculation.left += food as f64;
    close(world, k);
    food
}

/// Raiders who have beaten these people take a share of what their hoards hold, as far as they can
/// carry it (and within `room`, if given), to where their leader keeps food. Returns what they took.
pub(crate) fn plundered(world: &mut World, victims: &[SimId], keeper: SimId, party: usize, share: f32, room: Option<f32>) -> f32 {
    let limit = CARRIES * party as f32;
    let mut carry = room.map_or(limit, |r| r.min(limit)).max(0.0);
    let mut taken = 0.0;
    for k in 0..world.hoards.len() {
        if victims.contains(&hand(world, world.hoards[k].owner)) {
            let food = (share * world.hoards[k].food).min(carry);
            carry -= food;
            taken += food;
            world.hoards[k].food -= food;
            world.sim_mut(keeper).store += food;
            world.stats.speculation.raided += food as f64;
        }
    }
    taken
}

/// Someone's house on a parcel burned down.
pub(crate) fn burned(world: &mut World, id: SimId, cell: usize) {
    for k in 0..world.hoards.len() {
        if world.hoards[k].cell == cell && hand(world, world.hoards[k].owner) == id {
            let lost = BURNS * world.hoards[k].food;
            world.hoards[k].food -= lost;
            world.stats.speculation.burned += lost as f64;
        }
    }
}

/// Hoards follow their owners: to an heir, and to wherever they live now. What nobody takes
/// along is for whoever is still there.
fn settle(world: &mut World) {
    for k in (0..world.hoards.len()).rev() {
        let owner = world.hoards[k].owner;
        if let Owner::Person(id) = owner
            && !world.sim(id).alive
        {
            let heir = coin::next_of_kin(world, id).into_iter().filter(|&h| world.sim(h).is_adult()).max_by_key(|&h| (world.sim(h).age, std::cmp::Reverse(h)));
            match heir.filter(|&h| of(world, Owner::Person(h)).is_none()) {
                Some(h) => world.hoards[k].owner = Owner::Person(h),
                None => {
                    leave(world, k, heir);
                    close(world, k);
                    continue;
                }
            }
        }
        let id = hand(world, world.hoards[k].owner);
        let (camp, tribe) = (world.sim(id).camp, world.sim(id).tribe);
        if camp != world.hoards[k].cell || world.sim(id).is_bound(world.month) {
            leave(world, k, None);
            close(world, k);
            continue;
        }
        world.hoards[k].tribe = tribe;
        if world.hoards[k].food < 0.1 {
            leave(world, k, Some(id));
            close(world, k);
        }
    }
}

/// What is in a hoard goes to someone, or to whoever has most to look after where it lies, and is lost if nobody lives there.
fn leave(world: &mut World, k: usize, to: Option<SimId>) {
    let cell = world.hoards[k].cell;
    let food = std::mem::take(&mut world.hoards[k].food);
    let there = || world.tribes.iter().flat_map(|t| &t.members).copied().filter(|&m| world.sim(m).alive && world.sim(m).camp == cell && world.sim(m).is_adult());
    let to = to.or_else(|| there().max_by(|&a, &b| world.sim(a).store.total_cmp(&world.sim(b).store).then(b.cmp(&a))));
    match to {
        Some(id) => {
            crate::household::put(world, id, food);
            world.stats.speculation.left += food as f64;
        }
        None => world.stats.speculation.spoiled += food as f64,
    }
}

// ---- What it will go for ----

impl Past {
    fn new(price: f32) -> Self {
        Past { usual: [price; 12], spread: [AT_FIRST; 12], seen: 0, last: [price; 3] }
    }

    fn note(&mut self, month: u32, price: f32) {
        let m = (month % 12) as usize;
        // The first time around all they know of a month is what it was then.
        let learned = if self.seen < 12 { 1.0 } else { 1.0 / REMEMBERED };
        let off = (price - self.usual[m]).abs();
        self.usual[m] += learned * (price - self.usual[m]);
        self.spread[m] += (off - self.spread[m]) / REMEMBERED;
        self.last = [price, self.last[0], self.last[1]];
        self.seen += 1;
    }

    /// The usual price over the year.
    pub fn mean(&self) -> f32 {
        self.usual.iter().sum::<f32>() / 12.0
    }
}

/// What someone thinks a month of food is worth to them if they keep it: the best they expect to get for it
/// in the next two years, less what spoils and what the wait costs them.
fn expects(world: &World, id: SimId, past: &Past, spoils: f32, hunch: f32) -> f32 {
    let s = world.sim(id);
    let (bold, wits) = (s.t(Trait::Ambition).clamp(0.0, 100.0) / 100.0, s.t(Trait::Intelligence).clamp(0.0, 100.0) / 100.0);
    let holds_out = HOLDS_OUT[0] + (HOLDS_OUT[1] - HOLDS_OUT[0]) * bold;
    let keeps = (1.0 - spoils) * (1.0 - IMPATIENCE * (1.0 - s.norms[culture::RESTRAINT]).clamp(0.0, 1.0));
    let (mut best, mut left) = (0.0f32, 1.0);
    for ahead in 1..=AHEAD {
        left *= keeps;
        let m = (world.month as usize + ahead) % 12;
        best = best.max(left * (past.usual[m] + holds_out * past.spread[m]));
    }
    let rising = (past.last[0] / past.last[2].max(0.01) - 1.0).clamp(-0.4, 0.6);
    best * (1.0 + (1.0 - wits) * (FOLLOWS * rising + hunch)).max(0.2)
}

/// A trade moves the price of grain at a market.
fn moved(world: &mut World, cell: usize, food: f32, heads: usize) {
    if worth::on(world) {
        if let Some(p) = world.prices.get_mut(&cell) {
            p.grain = (p.grain * (MOVES * food / heads.max(1) as f32).e_to()).max(worth::NEVER_ZERO);
        }
        return;
    }
    if let Some(p) = world.prices.get_mut(&cell) {
        p.grain = (p.grain * (1.0 + MOVES * food / heads.max(1) as f32).max(0.5)).clamp(CHEAPEST, DEAREST);
    }
}

fn price(world: &World, cell: usize) -> f32 {
    trade::going(world, cell).grain.max(worth::least(world, 0.05))
}

// ---- A month at the markets ----

/// Those who camp at a market, by their tribe's place in `World::tribes`.
type Camps = Vec<(usize, usize, Vec<SimId>)>;

/// Once prices are set and the caravans are home: owners of hoards sell and give away, then they and others buy, and those
/// who went without hold it against them.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    for g in 0..world.hoards.len() {
        world.hoards[g].hunch = LASTS * world.hoards[g].hunch + world.speculation_rng.gen_range(-HUNCH..HUNCH);
    }
    settle(world);
    let markets: Vec<usize> = world.prices.keys().copied().collect();
    for &cell in &markets {
        let now = price(world, cell);
        world.grain_past.entry(cell).or_insert_with(|| Past::new(now)).note(world.month, now);
    }
    if !world.tribes.iter().any(|t| guilds::tribe_has_coinage(world, t)) {
        return;
    }
    let camps: Camps = camp::all_camps(world).into_iter().filter(|c| markets.contains(&c.1) && world.tribes[c.0].outcast.is_none()).collect();
    for cell in markets {
        let there: Vec<&(usize, usize, Vec<SimId>)> = camps.iter().filter(|c| c.1 == cell).collect();
        let past = world.grain_past[&cell];
        if past.seen < WATCHED || there.is_empty() {
            continue;
        }
        let everyone: Vec<SimId> = there.iter().flat_map(|c| c.2.iter().copied()).collect();
        for k in (0..world.hoards.len()).filter(|&k| world.hoards[k].cell == cell).collect::<Vec<_>>() {
            if !world.sim(hand(world, world.hoards[k].owner)).alive {
                continue;
            }
            let least = keeps_for(world, k, &past);
            sell(world, k, cell, &everyone, least, &past);
            if let Owner::House(_) = world.hoards[k].owner {
                take_abroad(world, k, &camps, least);
            }
            give(world, k, &everyone);
            blame(world, k, &everyone, &past);
            tell(world, k, &past);
        }
        for owner in buyers(world, cell, &there) {
            if crate::living::is(world, hand(world, owner)) { continue; }
            buy(world, owner, &there, everyone.len(), &past);
        }
    }
    world.stats.speculation.most = world.hoards.iter().map(|h| h.food).fold(world.stats.speculation.most, f32::max);
}

fn keeps_for(world: &World, k: usize, past: &Past) -> f32 {
    let h = &world.hoards[k];
    expects(world, hand(world, h.owner), past, spoils(world, h.owner, h.tribe, h.cell), h.hunch)
}

/// Who buys grain at a market this month: the houses that have their seat there, those who have some already, and
/// now and then somebody else with coin and somewhere to put it.
fn buyers(world: &mut World, cell: usize, there: &[&(usize, usize, Vec<SimId>)]) -> Vec<Owner> {
    let lives = |g: &guilds::Guild| g.ended.is_none() && g.kind == GuildKind::Merchant && g.cell == cell && world.sim(g.master).alive && there.iter().any(|c| world.tribes[c.0].id == g.tribe);
    let mut all: Vec<Owner> = (0..world.guilds.len()).filter(|&g| lives(&world.guilds[g])).map(|g| Owner::House(g as u32)).collect();
    all.extend(world.hoards.iter().filter(|h| h.cell == cell && matches!(h.owner, Owner::Person(_))).map(|h| h.owner));
    let merchant = |id: SimId| guilds::of(world, id).is_some_and(|g| world.guilds[g].kind == GuildKind::Merchant);
    let could = |&id: &SimId| {
        let s = world.sim(id);
        let has_room = tech::knows(s.knows, Tech::Granary) || !s.pits.is_empty();
        s.coin >= RICH && s.alive && s.is_adult() && !s.is_bound(world.month) && has_room && !merchant(id) && !all.contains(&Owner::Person(id))
    };
    let rich: Vec<SimId> = there.iter().filter(|c| guilds::tribe_has_coinage(world, &world.tribes[c.0])).flat_map(|c| c.2.iter().copied()).filter(could).collect();
    if !rich.is_empty() {
        let id = rich[maths::pick(&mut world.speculation_rng, rich.len())];
        if world.speculation_rng.gen_bool(TAKES_IT_UP * (world.sim(id).t(Trait::Ambition).clamp(0.0, 100.0) / 100.0) as f64) {
            all.push(Owner::Person(id));
        }
    }
    all
}

/// Someone buys grain at their market for as long as it is cheap enough.
fn buy(world: &mut World, owner: Owner, there: &[&(usize, usize, Vec<SimId>)], heads: usize, past: &Past) {
    let id = hand(world, owner);
    let Some(home) = there.iter().find(|c| c.2.contains(&id)) else { return };
    let (cell, tribe) = (home.1, world.tribes[home.0].id);
    let old = of(world, owner);
    let hunch = old.map_or(0.0, |k| world.hoards[k].hunch);
    let bold = world.sim(id).t(Trait::Ambition).clamp(0.0, 100.0) / 100.0;
    let most = expects(world, id, past, spoils(world, owner, tribe, cell), hunch) / (1.0 + MARGIN * (1.2 - bold));
    let (each, knows) = match owner {
        Owner::House(g) => (world.guilds[g as usize].members.len() as f32, world.guilds[g as usize].members.iter().any(|&m| tech::knows(world.sim(m).knows, Tech::Granary))),
        Owner::Person(id) => (0.0, tech::knows(world.sim(id).knows, Tech::Granary)),
    };
    let holds = (ROOM + ROOM_EACH * each) * if knows { 1.0 } else { PIT_ONLY };
    let mut room = holds - old.map_or(0.0, |k| world.hoards[k].food);
    let mut budget = STAKE * (purse(world, owner) - IN_HAND);
    // Everyone parts with some of what they can spare, and then with no more this month.
    let mut sold: Vec<SimId> = Vec::new();
    for _ in 0..LOTS {
        let price = price(world, cell);
        if price > most || room < 0.1 || budget < 0.1 {
            break;
        }
        let mut best: Option<(SimId, f32, bool)> = None;
        for c in there {
            let sellers: Vec<SimId> = c.2.iter().copied().filter(|&m| !sold.contains(&m) && !theirs(world, owner, m) && world.sim(m).starvation <= 0.0).collect();
            if let Some(x) = trade::could_spare(world, c.0, &sellers).filter(|x| best.is_none_or(|b| x.1 > b.1)) {
                best = Some(x);
            }
        }
        let Some((seller, spare, grain)) = best else { break };
        let spare = PARTS_WITH * spare;
        let spare = if worth::on(world) { spare.min(worth::table(world, seller).sells(worth::going(world, seller).0)) } else { spare };
        if worth::on(world) && spare < 0.05 {
            // It is worth more to them than that.
            sold.push(seller);
            continue;
        }
        let food = spare.min(LOT).min(room).min(budget / price);
        let coin = (food * price).min(purse(world, owner));
        banking::move_marks(world, owner_purse(owner), Holder::Person(seller), coin, None);
        put_in(world, owner, -coin);
        let s = world.sim_mut(seller);
        *if grain { &mut s.grain } else { &mut s.store } -= food;
        s.coin += coin;
        sold.push(seller);
        (room, budget) = (room - food, budget - coin);
        let k = of(world, owner).unwrap_or_else(|| {
            world.hoards.push(Hoard { owner, cell, tribe, food: 0.0, paid: 0.0, made: 0.0, hunch, windfall: 0.0, told: 0 });
            world.hoards.len() - 1
        });
        world.hoards[k].food += food;
        world.hoards[k].paid += coin;
        world.stats.guilds.coin_traded += coin;
        let t = &mut world.stats.speculation;
        (t.bought, t.spent) = (t.bought + food as f64, t.spent + coin as f64);
        moved(world, cell, food, heads);
    }
}

/// Some of a hoard was sold.
fn sold(world: &mut World, k: usize, food: f32, due: f32, dear: bool) {
    let h = &mut world.hoards[k];
    let cost = if h.food > 0.0 { h.paid * (food / h.food).min(1.0) } else { 0.0 };
    h.food = (h.food - food).max(0.0);
    h.paid -= cost;
    h.made += due - cost;
    h.windfall += if dear { (due - cost).max(0.0) } else { 0.0 };
    let t = &mut world.stats.speculation;
    (t.sold, t.earned) = (t.sold + food as f64, t.earned + due as f64);
    t.when_dear += if dear { food as f64 } else { 0.0 };
}

/// Someone sells from their hoard at a market while it brings in at least what they think it is worth: first to the
/// hungry who can pay, or whose parents can, on credit if it is a house that would trust them, and then to anyone with coin and little in
/// store. The more grasping they are the further they go beyond the usual price.
fn sell(world: &mut World, k: usize, cell: usize, there: &[SimId], least: f32, past: &Past) {
    let (owner, tribe) = (world.hoards[k].owner, world.hoards[k].tribe);
    let id = hand(world, owner);
    let kind = world.sim(id).t(Trait::Generosity).clamp(0.0, 100.0) / 100.0;
    let usual = past.mean();
    let fair = usual * (1.0 + OVER * (1.0 - kind));
    let mut wants: Vec<(bool, f32, SimId)> = Vec::new();
    for &b in there {
        let s = world.sim(b);
        if theirs(world, owner, b) {
            continue;
        }
        if s.starvation > BUYS && s.bond.is_none() {
            wants.push((true, s.starvation, b));
        } else if s.coin > 0.0 && s.is_adult() && !s.is_bound(world.month) && crate::household::keeps(world, s.id) {
            let short = LIKES_TO_HAVE * farm::family(world, b).into_iter().map(|f| food::need(world, f)).sum::<f32>() - s.store.max(0.0) - s.grain;
            if short > 0.1 {
                wants.push((false, short, b));
            }
        }
    }
    wants.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
    for (hungry, wanted, b) in wants {
        let going = price(world, cell);
        if going < least || world.hoards[k].food < 0.05 {
            break;
        }
        let asks = going.min(fair);
        let parents = if !hungry || world.sim(b).is_adult() { [None, None] } else { [world.sim(b).mother, world.sim(b).father] };
        let mut left = wanted;
        let mut got = 0.0;
        for payer in std::iter::once(b).chain(parents.into_iter().flatten()) {
            if !world.sim(payer).alive || left <= 0.01 {
                continue;
            }
            let credit = match owner {
                Owner::House(g) if hungry => guilds::credit(world, g, payer),
                _ => 0.0,
            };
            let has = if let Owner::House(_) = owner { guilds::minted(world, payer) } else { guilds::purse(world, payer) };
            let food = left.min(world.hoards[k].food).min((has + credit) / asks);
            if food < 0.01 {
                continue;
            }
            let due = food * asks;
            let paid = match owner {
                Owner::House(g) => {
                    let (paid, marks) = guilds::charge(world, g, payer, due);
                    crate::banking::put(world, crate::banking::Holder::House(g as usize), marks);
                    paid
                }
                Owner::Person(to) => guilds::settle(world, payer, to, due),
            };
            // Whatever they have that this seller won't take buys nothing.
            let (food, due) = if matches!(owner, Owner::Person(_)) && money::on(world) { (food * paid / due, paid) } else { (food, due) };
            if let Owner::House(g) = owner {
                world.guilds[g as usize].coffer += paid;
            }
            sold(world, k, food, due, going > DEAR * usual);
            (left, got) = (left - food, got + food);
        }
        if got <= 0.0 {
            continue;
        }
        if hungry {
            world.sim_mut(b).starvation -= got;
            world.stats.speculation.to_hungry += got as f64;
        } else {
            world.sim_mut(b).store += got;
        }
        if asks < going {
            named(world, owner, tribe, PRAISED * (1.0 - asks / going) * got / there.len() as f32);
        }
        moved(world, cell, -got, there.len());
    }
}

fn named(world: &mut World, owner: Owner, tribe: u32, by: f32) {
    let house = if let Owner::House(g) = owner { Some(g) } else { None };
    reputation::spoken_of(world, tribe, hand(world, owner), house, by);
}

/// A house takes grain to another market in reach where it is dear enough, if it finds people to carry it, and sells it there to
/// whoever is short of food and has coin.
fn take_abroad(world: &mut World, k: usize, camps: &Camps, least: f32) {
    let h = &world.hoards[k];
    let (cell, food) = (h.cell, h.food.min(MOST_LOAD));
    let Some(a) = world.tribe_index(h.tribe).filter(|_| food >= LEAST_LOAD) else { return };
    let at_home = price(world, cell).max(least);
    let mut best: Option<(usize, f32)> = None;
    for (i, c) in camps.iter().enumerate().filter(|(_, c)| c.1 != cell) {
        let steps = camp::distance(world, cell, c.1);
        let friends = c.0 == a || world.relation(world.tribes[a].id, world.tribes[c.0].id) >= 0.0;
        if steps > GOES || !friends || reputation::shunned(world, world.tribes[c.0].id, hand(world, h.owner), None) {
            continue;
        }
        let brings = price(world, c.1) * (1.0 - ON_THE_WAY * steps as f32);
        if brings >= WORTH_IT * at_home && best.is_none_or(|b| brings > b.1) {
            best = Some((i, brings));
        }
    }
    let Some((i, _)) = best else { return };
    let (b, to, there) = &camps[i];
    let asks = price(world, *to);
    let mut wants: Vec<(SimId, f32)> = Vec::new();
    for &x in there {
        let s = world.sim(x);
        let need = LIKES_TO_HAVE * food::need(world, x) + s.starvation.max(0.0) - s.store.max(0.0) - s.grain;
        let wanted = need.min(guilds::minted(world, x) / asks);
        if wanted > 0.05 && s.is_adult() {
            wants.push((x, wanted));
        }
    }
    let steps = camp::distance(world, cell, *to);
    let sound = 1.0 - ON_THE_WAY * steps as f32;
    let food = food.min(wants.iter().map(|w| w.1).sum::<f32>() / sound);
    if food < LEAST_LOAD || !trade::dares(world, a, *b, cell, *to, food) {
        return;
    }
    let porters = trade::porters(world, a, cell, food, Some(hand(world, world.hoards[k].owner)));
    if porters.is_empty() {
        return;
    }
    let passage = trade::escort_shipment(world, a, *b, cell, *to, &porters, food, Cargo::Merchandise);
    if !passage.went {
        return;
    }
    let mut left = food * passage.kept * sound;
    world.stats.speculation.burned += (food - left) as f64;
    world.stats.speculation.abroad += left as f64;
    let (mut coin, arrived) = (0.0, left);
    for (x, wanted) in wants {
        let got = wanted.min(left);
        let paid = (got * asks).min(world.sim(x).coin);
        let marked = banking::take(world, Holder::Person(x), paid, None);
        world.banking.road.add(marked);
        world.sim_mut(x).coin -= paid;
        coin += paid;
        left -= got;
        let over = crime::eat_one(world, x, got);
        let keeper = trade::keeper(world, x);
        world.sim_mut(keeper).store += over;
        world.stats.speculation.to_hungry += (got - over) as f64;
    }
    // Nobody carries home what is left over, which is only ever a rounding.
    if let Some(&x) = there.first() {
        crate::household::put(world, x, left);
    }
    world.stats.guilds.coin_traded += coin;
    let back = trade::escort_payment(world, (a, *b), (*to, cell), &porters, (0.0, coin), Cargo::Merchandise);
    let kept = coin * back.coin_kept;
    let marked = std::mem::take(&mut world.banking.road);
    banking::put(world, owner_purse(world.hoards[k].owner), marked);
    put_in(world, world.hoards[k].owner, kept);
    let dear = asks > DEAR * world.grain_past.get(to).map_or(1.0, Past::mean);
    // What was lost on the way had cost as much as the rest.
    let cost = if world.hoards[k].food > 0.0 { world.hoards[k].paid * ((food - arrived) / world.hoards[k].food).min(1.0) } else { 0.0 };
    world.hoards[k].food = (world.hoards[k].food - (food - arrived)).max(0.0);
    world.hoards[k].paid -= cost;
    world.hoards[k].made -= cost;
    if arrived > 0.0 {
        sold(world, k, arrived, kept, dear);
        moved(world, *to, -arrived, there.len());
    }
    trade::meet(world, &porters, there[0]);
}

/// The kind give some of it to those who starve and can't pay.
fn give(world: &mut World, k: usize, there: &[SimId]) {
    let (owner, tribe) = (world.hoards[k].owner, world.hoards[k].tribe);
    let kind = 2.0 * (world.sim(hand(world, owner)).t(Trait::Generosity).clamp(0.0, 100.0) / 100.0 - 0.5);
    let mut gives = GIVES * kind * world.hoards[k].food;
    if gives <= 0.0 {
        return;
    }
    let mut poor: Vec<(f32, SimId)> = there.iter().map(|&x| (world.sim(x).starvation, x)).filter(|x| x.0 > STARVING).collect();
    poor.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut given = 0.0;
    for (hunger, x) in poor {
        let food = (hunger - BUYS).min(gives);
        if food <= 0.0 {
            break;
        }
        world.sim_mut(x).starvation -= food;
        (gives, given) = (gives - food, given + food);
    }
    if given > 0.0 {
        world.hoards[k].food -= given;
        world.stats.speculation.given += given as f64;
        named(world, owner, tribe, PRAISED * given / there.len() as f32);
    }
}

/// Those who still starve while grain is dear and there is some behind that door hate whoever owns it.
fn blame(world: &mut World, k: usize, there: &[SimId], past: &Past) {
    let h = &world.hoards[k];
    let (owner, cell, tribe, food) = (h.owner, h.cell, h.tribe, h.food);
    if food < HOARD || price(world, cell) < DEAR * past.mean() {
        return;
    }
    let id = hand(world, owner);
    let starving: Vec<SimId> = there.iter().copied().filter(|&x| world.sim(x).starvation > STARVING && !theirs(world, owner, x)).collect();
    if starving.is_empty() {
        return;
    }
    // The more of them it would have fed.
    let enough = (food / starving.len() as f32).min(1.0);
    for &x in &starving {
        let sore = HATED * world.sim(x).starvation.min(1.5) * enough;
        violence::resent(world, x, id, sore, Cause::Hoarded);
    }
    world.stats.speculation.hated += starving.len() as u32;
    named(world, owner, tribe, -BLAMED * enough * starving.len() as f32 / there.len() as f32);
    let h = &world.hoards[k];
    if food >= TOLD_FOOD && starving.len() >= TOLD_STARVING && (h.told == 0 || world.month >= h.told + TOLD_AGAIN) {
        world.hoards[k].told = world.month;
        let text = format!("{} held back {food:.0} months of grain while {} of the {} starved", called(world, owner), starving.len(), people(tribe));
        world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
    }
}

/// Once grain is no longer dear, people reckon up what someone made by it.
fn tell(world: &mut World, k: usize, past: &Past) {
    let h = &world.hoards[k];
    let (owner, cell, tribe, made) = (h.owner, h.cell, h.tribe, h.windfall);
    if made <= 0.0 || price(world, cell) > DEAR * past.mean() {
        return;
    }
    world.hoards[k].windfall = 0.0;
    if made >= TOLD_COIN {
        let when = if disasters::dryness(world, cell) > 0.1 { "in the drought" } else { "while it was dear" };
        let text = format!("{} made {pieces:.0} coin selling grain to the {} {when}", called(world, owner), people(tribe), pieces = world.coins(made));
        world.chronicle(ChronicleKind::Leadership, if made >= 3.0 * TOLD_COIN { 2 } else { 1 }, tribe, text);
    }
}

// ---- A month at home ----

/// Hoards that lie among the active tribe: some of each spoils, the owner's own eat from it if they must, and the
/// hungry come for it.
pub(crate) fn tribe_month(world: &mut World) {
    if !on(world) || world.hoards.is_empty() {
        return;
    }
    for k in 0..world.hoards.len() {
        let h = &world.hoards[k];
        let (owner, cell) = (h.owner, h.cell);
        let id = hand(world, owner);
        if h.tribe != world.tribe.id || !world.sim(id).alive || h.food <= 0.0 {
            continue;
        }
        let gone = spoils(world, owner, h.tribe, cell) * h.food;
        world.hoards[k].food -= gone;
        world.stats.speculation.spoiled += gone as f64;
        let there: Vec<SimId> = world.tribe.members.iter().copied().filter(|&m| world.sim(m).alive && world.sim(m).is_born() && world.sim(m).camp == cell).collect();
        for &m in &there {
            if world.sim(m).starvation > BUYS && theirs(world, owner, m) {
                let food = world.sim(m).starvation.min(world.hoards[k].food);
                world.sim_mut(m).starvation -= food;
                world.hoards[k].food -= food;
                world.stats.speculation.own += food as f64;
            }
        }
        if world.cfg.crime && world.hoards[k].food >= HOARD && !break_open(world, k, &there) {
            steal(world, k, &there);
        }
    }
}

/// How much someone hates another, 0 to 1.
fn hates(world: &World, who: SimId, other: SimId) -> f32 {
    world.sim(who).grudges.iter().find(|g| g.against == other).map_or(0.0, |g| g.weight)
}

/// Someone brings home food: they eat, then their children, and the rest goes to the store they live off.
fn bring_home(world: &mut World, id: SimId, food: f32) {
    let mut left = crime::eat_one(world, id, food);
    for f in farm::family(world, id) {
        left = crime::eat_one(world, f, left);
    }
    let keeper = crate::household::larder(world, id);
    world.sim_mut(keeper).store += left;
}

/// The desperate help themselves, each on their own.
fn steal(world: &mut World, k: usize, there: &[SimId]) {
    let owner = world.hoards[k].owner;
    let id = hand(world, owner);
    for &x in there {
        let s = world.sim(x);
        let driven = s.starvation - DRIVEN;
        if driven <= 0.0 || crate::living::is(world, x) || !s.is_adult() || !s.alive || s.is_bound(world.month) || theirs(world, owner, x) || world.hoards[k].food < HOARD {
            continue;
        }
        let chance = STEALS * driven.min(1.0) * (1.0 + hates(world, x, id));
        if !world.speculation_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            continue;
        }
        let food = CARRIES.min(world.hoards[k].food);
        world.hoards[k].food -= food;
        bring_home(world, x, food);
        world.sim_mut(x).thefts += 1;
        world.stats.speculation.thefts += 1;
        world.stats.speculation.stolen += food as f64;
        let seen = (crime::seen_chance(world) + WATCHED_OVER).clamp(0.0, 1.0) as f64;
        if world.speculation_rng.gen_bool(seen) && world.sim(id).alive {
            crime::denounce(world, x, id, crime::Deed::Food(food));
        }
    }
}

/// Where many starve or hate the owner they may come together and break a granary open. Returns whether they tried.
fn break_open(world: &mut World, k: usize, there: &[SimId]) -> bool {
    let (owner, tribe) = (world.hoards[k].owner, world.tribe.id);
    let id = hand(world, owner);
    let grown = |x: SimId| world.sim(x).alive && world.sim(x).is_adult() && !world.sim(x).is_bound(world.month);
    let crowd: Vec<SimId> = there.iter().copied().filter(|&x| grown(x) && !theirs(world, owner, x) && world.sim(x).starvation > STARVING && hates(world, x, id) > 0.0).collect();
    if crowd.len() < CROWD {
        return false;
    }
    let adults = there.iter().filter(|&&x| grown(x)).count().max(1);
    let inside: Vec<SimId> = there.iter().copied().filter(|&x| grown(x) && theirs(world, owner, x)).collect();
    let harsh = world.tribe.chief.filter(|c| world.sim(*c).alive && !crowd.contains(c)).map_or(0.0, |c| world.sim(c).norms[culture::HARSHNESS]);
    let chance = RIOTS * crowd.len() as f32 / adults as f32 * (1.0 - COWED * harsh.clamp(0.0, 1.0));
    if !world.speculation_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
        return false;
    }
    let power = |world: &World, all: &[SimId]| all.iter().map(|&x| world.sim(x).combat_power(world)).sum::<f32>();
    let (ours, held) = (power(world, &crowd), BEHIND_WALLS * power(world, &inside));
    let won = world.speculation_rng.gen_bool((ours / (ours + held).max(0.01)).clamp(0.0, 1.0) as f64);
    world.stats.speculation.riots += 1;
    // Whoever hates them most goes first.
    let first = crowd.iter().copied().fold(crowd[0], |a, b| if hates(world, b, id) > hates(world, a, id) { b } else { a });
    let whose = match owner {
        Owner::House(_) => format!("the house of {}", person(id)),
        Owner::Person(_) => person(id),
    };
    let mark = world.chronicle.len();
    let mut dead = None;
    if !inside.is_empty() && world.speculation_rng.gen_bool(DIES) {
        let (fallen, by) = if won { (inside[maths::pick(&mut world.speculation_rng, inside.len())], first) } else { (crowd[maths::pick(&mut world.speculation_rng, crowd.len())], inside[0]) };
        if fallen != by {
            crate::guards::fell(world, fallen, crate::guards::End::Clash);
            world.kill_by(fallen, DeathCause::Violence, Some(by), Some("over grain".into()));
            world.stats.speculation.dead += 1;
            dead = Some(fallen);
        }
    }
    let toll = dead.map_or(String::new(), |d| format!(". {} was killed", person(d)));
    let text = if won {
        let there = world.hoards[k].food;
        let taken = there.min(ARMFUL * crowd.len() as f32);
        let trodden = TRODDEN * taken;
        world.hoards[k].food -= taken;
        world.stats.speculation.opened += 1;
        world.stats.speculation.broken += taken as f64;
        let each = (taken - trodden) / crowd.len() as f32;
        for &x in &crowd {
            bring_home(world, x, each);
            for g in world.sim_mut(x).grudges.iter_mut().filter(|g| g.against == id && g.cause == Cause::Hoarded) {
                g.weight *= SATISFIED;
            }
        }
        violence::resent(world, id, first, 0.4, Cause::Robbed);
        format!("A crowd of {} hungry {} broke open the granary of {whose} and carried off {taken:.0} months of grain{toll}", crowd.len(), people(tribe))
    } else {
        world.sim_mut(first).beaten_until = world.month + crime::BEATEN_MONTHS;
        violence::resent(world, first, id, 0.4, Cause::Beaten);
        format!("A crowd of {} hungry {} went for the granary of {whose} and was beaten back{toll}", crowd.len(), people(tribe))
    };
    world.chronicle_battle(mark, ChronicleKind::Blood, 2, tribe, text, None);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guilds::Guild;
    use crate::world::Config;

    fn coined_world(speculation: bool, seed: u64) -> World {
        let mut w = World::new(Config { capacity: 300.0, grid: 6, founding_tribes: 2, guilds: true, trade: true, camps: true, crime: true, reputation: true, speculation, ..Config::bare() }, seed);
        for t in 0..w.tribes.len() {
            let cell = w.tribes[t].cells[0];
            for &m in &w.tribes[t].members.clone() {
                let s = w.sim_mut(m);
                s.camp = cell;
                s.knows = tech::with(&[Tech::Granary, Tech::Coinage]);
                s.starvation = 0.0;
            }
        }
        w
    }

    fn make_house(w: &mut World, t: usize, coffer: f32) -> (usize, SimId, usize) {
        let cell = w.tribes[t].cells[0];
        let tribe = w.tribes[t].id;
        let members: Vec<SimId> = w.tribes[t].members.iter().copied().filter(|&m| w.sim(m).is_adult()).take(3).collect();
        let g = w.guilds.len();
        for &m in &members {
            w.sim_mut(m).guild = Some(g as u32);
        }
        let master = members[0];
        w.guilds.push(Guild {
            kind: GuildKind::Merchant,
            master,
            members,
            tribe,
            cell,
            coffer,
            larder: 0.0,
            founded: 0,
            ended: None,
            peak: 3,
            masters: 1,
            deals: 0,
            profit: 0.0,
            strike_until: 0,
            loans: Vec::new(),
            ring: false,
        });
        (g, master, cell)
    }

    fn seed_past(w: &mut World, cell: usize, usual: f32, spread: f32) {
        w.grain_past.insert(cell, Past { usual: [usual; 12], spread: [spread; 12], seen: WATCHED, last: [usual; 3] });
    }

    #[test]
    fn whoever_is_played_does_not_buy_grain_to_hoard() {
        let mut w = coined_world(true, 7);
        let (g, master, cell) = make_house(&mut w, 0, 30.0);
        w.sim_mut(master).traits.set(Trait::Ambition, 60.0);
        w.sim_mut(master).traits.set(Trait::Intelligence, 90.0);
        w.sim_mut(master).traits.set(Trait::Generosity, 20.0);
        let seller = w.tribes[0].members.iter().copied().find(|&m| w.sim(m).is_adult() && w.sim(m).guild.is_none()).unwrap();
        w.sim_mut(seller).grain = 20.0;
        seed_past(&mut w, cell, 1.0, 0.25);
        w.prices.insert(cell, trade::Prices { grain: 0.55, goods: 1.0, slave: 1.0, coin: 1.0 });
        crate::living::act(&mut w, crate::god::Act::Live(Some(master))).unwrap();
        month(&mut w);
        assert_eq!(hoard(&w, g), 0.0);
    }

    #[test]
    fn switched_off_nothing_happens() {
        let mut w = coined_world(false, 4);
        assert!(!on(&w));
        let (g, _, cell) = make_house(&mut w, 0, 20.0);
        w.prices.insert(cell, trade::Prices { grain: 0.5, goods: 1.0, slave: 1.0, coin: 1.0 });
        month(&mut w);
        assert!(w.hoards.is_empty() && w.grain_past.is_empty() && hoard(&w, g) == 0.0);
        assert_eq!(w.stats.speculation, Tally::default());
    }

    #[test]
    fn buys_cheap_and_sells_dear_moving_the_price() {
        let mut w = coined_world(true, 7);
        let (g, master, cell) = make_house(&mut w, 0, 30.0);
        w.sim_mut(master).traits.set(Trait::Ambition, 60.0);
        w.sim_mut(master).traits.set(Trait::Intelligence, 90.0);
        w.sim_mut(master).traits.set(Trait::Generosity, 20.0);
        let seller = w.tribes[0].members.iter().copied().find(|&m| w.sim(m).is_adult() && w.sim(m).guild.is_none()).unwrap();
        w.sim_mut(seller).grain = 20.0;
        seed_past(&mut w, cell, 1.0, 0.25);
        w.prices.insert(cell, trade::Prices { grain: 0.55, goods: 1.0, slave: 1.0, coin: 1.0 });
        month(&mut w);
        let bought = hoard(&w, g);
        assert!(bought > 1.0 && hoarded_at(&w, cell) == bought, "house should buy when grain is cheap: {bought}");
        assert!(w.prices[&cell].grain > 0.55, "buying should push the price up");
        assert!(w.stats.speculation.bought > 0.0 && w.stats.speculation.spent > 0.0);

        // Now grain is dear and someone is hungry with coin.
        let buyer = w.tribes[0].members.iter().copied().find(|&m| m != seller && w.sim(m).is_adult() && w.sim(m).guild.is_none()).unwrap();
        w.sim_mut(buyer).starvation = 2.0;
        w.sim_mut(buyer).coin = 10.0;
        w.prices.get_mut(&cell).unwrap().grain = 1.8;
        let coffer_before = w.guilds[g].coffer;
        month(&mut w);
        assert!(hoard(&w, g) < bought, "house should sell when grain is dear");
        assert!(w.sim(buyer).starvation < 2.0, "hungry buyer should be fed");
        assert!(w.guilds[g].coffer > coffer_before, "house should earn coin");
        assert!(w.prices[&cell].grain < 1.8, "selling should bring the price down");
        assert!(w.stats.speculation.sold > 0.0 && w.stats.speculation.to_hungry > 0.0 && w.stats.speculation.when_dear > 0.0);
    }

    #[test]
    fn bold_hold_out_for_more_and_kind_give_bread_and_earn_praise() {
        let mut w = coined_world(true, 11);
        let (g, master, cell) = make_house(&mut w, 0, 20.0);
        let past = Past { usual: [1.0; 12], spread: [0.3; 12], seen: WATCHED, last: [1.3, 1.1, 1.0] };
        w.sim_mut(master).traits.set(Trait::Ambition, 10.0);
        let timid = expects(&w, master, &past, 0.01, 0.0);
        w.sim_mut(master).traits.set(Trait::Ambition, 95.0);
        let bold = expects(&w, master, &past, 0.01, 0.0);
        assert!(bold > timid, "bold {bold} should hold out for more than timid {timid}");

        // A kind owner gives bread to the starving and caps the price they ask.
        w.sim_mut(master).traits.set(Trait::Generosity, 95.0);
        w.sim_mut(master).traits.set(Trait::Ambition, 10.0);
        w.hoards.push(Hoard { owner: Owner::House(g as u32), cell, tribe: w.tribes[0].id, food: 12.0, paid: 8.0, made: 0.0, hunch: 0.0, windfall: 0.0, told: 0 });
        let poor = w.tribes[0].members.iter().copied().find(|&m| w.sim(m).is_adult() && w.sim(m).guild.is_none()).unwrap();
        w.sim_mut(poor).starvation = 1.0;
        w.sim_mut(poor).coin = 0.0;
        let there = w.tribes[0].members.clone();
        give(&mut w, 0, &there);
        assert!(w.stats.speculation.given > 0.0 && w.sim(poor).starvation < 1.0);
    }

    #[test]
    fn starving_neighbours_hate_and_break_open_a_hoard() {
        let mut w = coined_world(true, 19);
        let (g, master, cell) = make_house(&mut w, 0, 20.0);
        let tribe = w.tribes[0].id;
        w.hoards.push(Hoard { owner: Owner::House(g as u32), cell, tribe, food: 20.0, paid: 14.0, made: 0.0, hunch: 0.0, windfall: 0.0, told: 0 });
        w.prices.insert(cell, trade::Prices { grain: 1.8, goods: 1.0, slave: 1.0, coin: 1.0 });
        let past = Past { usual: [1.0; 12], spread: [0.2; 12], seen: WATCHED, last: [1.8, 1.5, 1.2] };
        let outsiders: Vec<SimId> = w.tribes[0].members.iter().copied().filter(|&m| w.sim(m).is_adult() && w.sim(m).guild.is_none()).collect();
        for &m in &outsiders {
            w.sim_mut(m).starvation = 1.2;
        }
        let there = w.tribes[0].members.clone();
        blame(&mut w, 0, &there, &past);
        assert!(w.stats.speculation.hated >= outsiders.len() as u32);
        assert!(outsiders.iter().all(|&m| w.sim(m).grudges.iter().any(|gr| gr.against == master && gr.cause == Cause::Hoarded)));
        assert!(w.chronicle.iter().any(|e| e.text.contains("held back")));

        // Run tribe_month until a riot or theft happens.
        w.activate(0);
        for _ in 0..40 {
            if w.stats.speculation.riots > 0 && w.stats.speculation.thefts > 0 {
                break;
            }
            for &m in &outsiders {
                if w.sim(m).alive {
                    w.sim_mut(m).starvation = 1.2;
                }
            }
            w.hoards[0].food = 20.0;
            tribe_month(&mut w);
        }
        w.activate(0);
        assert!(w.stats.speculation.riots > 0, "angry starving crowd should try to break open the granary");
        assert!(w.stats.speculation.thefts > 0, "desperate neighbours should steal from the hoard");
    }

    #[test]
    fn helpers_take_burn_plunder_inherit_and_wind_up_hoards() {
        let mut w = coined_world(true, 23);
        let (g, master, cell) = make_house(&mut w, 0, 10.0);
        let tribe = w.tribes[0].id;
        w.hoards.push(Hoard { owner: Owner::House(g as u32), cell, tribe, food: 10.0, paid: 8.0, made: 0.0, hunch: 0.0, windfall: 0.0, told: 0 });
        assert_eq!(take(&mut w, 0, 3.0), 3.0);
        assert!((hoard(&w, g) - 7.0).abs() < 1e-5 && (w.stats.speculation.seized - 3.0).abs() < 1e-5);

        burned(&mut w, master, cell);
        assert!(w.stats.speculation.burned > 0.0 && hoard(&w, g) < 7.0);

        let raider = w.tribes[1].members[0];
        let before = w.sim(raider).store;
        plundered(&mut w, &[master], raider, 2, 0.5, None);
        assert!(w.sim(raider).store > before && w.stats.speculation.raided > 0.0);

        w.hoards[0].food = 10.0;
        let room_before = w.hoards[0].food;
        let store_before = w.sim(raider).store;
        let took = plundered(&mut w, &[master], raider, 4, 1.0, Some(1.5));
        assert!((took - 1.5).abs() < 1e-4 && (w.hoards[0].food - (room_before - 1.5)).abs() < 1e-4);
        assert!((w.sim(raider).store - (store_before + 1.5)).abs() < 1e-4);

        let left = wind_up(&mut w, g);
        assert!(left > 0.0 && hoard(&w, g) == 0.0 && w.stats.speculation.lost.0 == 1);

        // Personal hoard passes to adult next of kin on death.
        let owner = w.tribes[0].members.iter().copied().find(|&m| w.sim(m).is_adult()).unwrap();
        let spouse = w.tribes[0].members.iter().copied().find(|&m| m != owner && w.sim(m).is_adult()).unwrap();
        w.sim_mut(owner).partner = Some(spouse);
        w.sim_mut(spouse).partner = Some(owner);
        w.hoards.push(Hoard { owner: Owner::Person(owner), cell, tribe, food: 6.0, paid: 4.0, made: 0.0, hunch: 0.0, windfall: 0.0, told: 0 });
        w.sim_mut(owner).alive = false;
        settle(&mut w);
        assert_eq!(w.hoards.len(), 1);
        assert_eq!(w.hoards[0].owner, Owner::Person(spouse));
    }

    #[test]
    fn house_takes_grain_to_a_dearer_market_abroad() {
        let mut w = coined_world(true, 31);
        let (g, master, cell_a) = make_house(&mut w, 0, 20.0);
        let cell_b = w.land.neighbours(cell_a)[0];
        w.tribes[1].cells = vec![cell_b];
        for &m in &w.tribes[1].members.clone() {
            w.sim_mut(m).camp = cell_b;
            w.sim_mut(m).coin = 10.0;
            w.sim_mut(m).store = 0.0;
            w.sim_mut(m).grain = 0.0;
            w.sim_mut(m).starvation = 1.0;
        }
        w.sim_mut(master).traits.set(Trait::Ambition, 20.0);
        w.hoards.push(Hoard { owner: Owner::House(g as u32), cell: cell_a, tribe: w.tribes[0].id, food: 12.0, paid: 6.0, made: 0.0, hunch: 0.0, windfall: 0.0, told: 0 });
        seed_past(&mut w, cell_a, 0.8, 0.1);
        seed_past(&mut w, cell_b, 1.0, 0.2);
        w.prices.insert(cell_a, trade::Prices { grain: 0.8, goods: 1.0, slave: 1.0, coin: 1.0 });
        w.prices.insert(cell_b, trade::Prices { grain: 2.2, goods: 1.0, slave: 1.0, coin: 1.0 });
        month(&mut w);
        assert!(w.stats.speculation.abroad > 0.0, "house should ship grain to the dearer neighbouring market");
        assert!(hoard(&w, g) < 12.0);
    }
}
