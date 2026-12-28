//! Chiefs who fix the price of grain at their markets.
//!
//! When people go hungry at a chief's markets and grain goes for nearly what it usually does
//! or more, the chief may **decree a ceiling** on what anyone may ask for it there. Coins are
//! not needed: where people pay in salt, silver, tin or whatever else is taken, the cap is so
//! many months' worth of that. Generous chiefs do it for the hungry, ambitious and harsh ones to
//! show who commands the market, and the clamour of the hungry pushes them on; merchant
//! republics hardly ever do. One chief trims only the worst of the spike, while another pins
//! grain down near or below what it usually goes for. Once set, a decree stays on the books for
//! a while, and chiefs are slow to lift it.
//!
//! **Sellers** weigh the legal price against what grain would fetch elsewhere or later. When the
//! gap is small they still put most of their spare grain on the stall; when it is wide they hold
//! it back, sell some **on the sly** above the cap if they are greedy or daring, or let merchant
//! houses carry it abroad to uncapped markets. Buyers who find the legal stalls bare either pay
//! the sly price or go without. Where the chief has a full granary of their own, selling from it
//! at the legal price keeps bread on the table.
//!
//! **Enforcement.** Selling above the cap risks being caught by the chief's fighters, clerks and
//! watchers, the more so under harsh customs. Whoever is caught loses grain to the chief's store,
//! suffers in name, and is beaten where custom is harsh.
//!
//! **Politics.** The hungry welcome a decree at first and resent it if the stalls stand empty;
//! grain holders and merchant houses resent it from the first.
//!
//! With `--no-price-fixing` chiefs never set a cap. Rolls are on `World::pricefix_rng`.

use crate::banking::{self, Holder};
use crate::camp;
use crate::coin;
use crate::crime;
use crate::culture;
use crate::food;
use crate::genes::Trait;
use crate::guilds::{self, GuildKind};
use crate::land::NO_OWNER;
use crate::maths::Maths;
use crate::money;
use crate::sim::{DeathCause, Sim, SimId};
use crate::specialists;
use crate::statecraft::Regime;
use crate::trade;
use crate::violence::{self, Cause};
use crate::worth;
use crate::world::{ChronicleKind, Tribe, World, people, person};
use rand::Rng;
use std::collections::BTreeMap;

/// Real grain price (next to usual) and mean hunger at a chief's markets from which it counts
/// as a dearth and a chief may step in. The starving have little to bid with, so grain often goes
/// for no more than usual in a famine: it is the hunger that tells.
const DEARTH_PRICE: f32 = 0.90;
const DEARTH_HUNGER: f32 = 0.15;
/// Base monthly chance that a chief facing a dearth decrees a cap.
const DECREE_RATE: f64 = 0.45;
/// How readily each way of ruling decrees a cap: merchant republics hardly ever.
const MERCHANT_REPUBLIC: f64 = 0.05;
const MERCHANT_CHIEF: f64 = 0.08;
const KINGSHIP_DRAW: f64 = 1.3;
const TEMPLE_DRAW: f64 = 1.2;
const COUNCIL_DRAW: f64 = 0.9;

/// Least and most share of the going price that a chief sets the cap at.
const DEEPEST_CUT: f32 = 0.50;
const MILDEST_CUT: f32 = 0.92;
/// Least months a decree stays on the books before a chief thinks of lifting it.
const MIN_HOLD: u16 = 6;
const STUBBORN_HOLD: f32 = 12.0;
/// Calm or empty-stall months in a row before a chief begins to lift a decree, and monthly rates.
const CALM_BEFORE_LIFT: u16 = 6;
const DRY_BEFORE_LIFT: u16 = 6;
const LIFT_CALM: f64 = 0.10;
const LIFT_DRY: f64 = 0.08;
const LIFT_MERCHANT: f64 = 0.25;

/// Steps within which sellers look to an uncapped neighbouring market, and the haulage discount.
const NEAR_MARKET: usize = 6;
const NEAR_DISCOUNT: f32 = 0.85;

/// Base chance of being caught selling above the cap, and what cohesion, officials and fighters add.
const SLY_CAUGHT: f32 = 0.03;
const SLY_COHESION: f32 = 0.08;
const SLY_CLERKS: f32 = 0.06;
const SLY_SCRIBE: f32 = 0.03;
const SLY_GOVERNOR: f32 = 0.05;
const SLY_CHIEF_HERE: f32 = 0.05;
const SLY_FIGHTER: f32 = 0.025;
const MOST_FIGHTERS: usize = 4;

/// Share of a caught seller's remaining held-back grain seized on top of the deal, and of a caravan's load.
const SEIZE_STOCK: f32 = 0.40;
const SEIZE_CARAVAN: f32 = 0.50;
/// Custom from which caught sellers are beaten, what getting caught does to their name and temper,
/// and seizures worth putting in the chronicle.
const BEATING_HARSH: f32 = 0.45;
const DISGRACE: f32 = 0.08;
const BITTER: f32 = 0.25;
const NOTABLE_SEIZURE: f32 = 2.0;

/// A standing decree fixing the price of grain at one tribe's markets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decree {
    /// The chief who decreed it.
    pub by: SimId,
    /// Legal ceiling in coin per month of food, or in as much of anything else as goes for that.
    pub cap: f32,
    /// The cap next to the usual grain price when it was decreed.
    pub cap_usual: f32,
    /// Proclaimed by a people without coinage: the ceiling stays at `cap_usual` months' worth of
    /// whatever is taken, whatever a coin comes to buy there.
    pub in_kind: bool,
    /// Month the decree was proclaimed.
    pub since: u32,
    /// Least months before the chief considers lifting it.
    pub min_months: u16,
    /// Months in a row without much hunger, and months that stalls have stood empty (less those that they didn't).
    pub calm_months: u16,
    pub dry_months: u16,
    /// This month's trade under the cap (reset at the end of each month).
    pub legal_sold: f32,
    pub chief_sold: f32,
    pub held_back: f32,
    pub sly_sold: f32,
    pub fed_buyers: u32,
    pub short_buyers: u32,
    pub seizures: u32,
}

/// What came of grain price fixing, over a run. Grain is in months of food.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Decrees proclaimed, lifted by a chief, and total tribe-months under a cap.
    pub decrees: u32,
    pub lifted: u32,
    pub months: u32,
    /// Grain sold at the legal cap (and of that, from the chief's own store), held back off the
    /// legal stall, sold on the sly above the cap, and carried abroad by merchant houses.
    pub legal_sold: f32,
    pub chief_sold: f32,
    pub held_back: f32,
    pub sly_sold: f32,
    pub carried_abroad: f32,
    /// Sly deals caught, grain seized to the chief's store, and sellers beaten.
    pub caught: u32,
    pub seized: f32,
    pub beatings: u32,
    /// Hungry buyers who got bread legally, who paid the sly price, and who went without.
    pub buyers_legal: u32,
    pub buyers_sly: u32,
    pub buyers_empty: u32,
    /// Of the decrees, those of a people who knew no coinage.
    pub uncoined_decrees: u32,
    /// Comparable dearth tribe-months at markets: [uncapped, capped].
    pub dearth_months: [u32; 2],
    pub dearth_people: [u64; 2],
    pub dearth_deaths: [u32; 2],
    pub dearth_hunger: [f64; 2],
    /// Of capped dearth months, those where the chief's own store sold bread vs those without.
    pub granary_months: u32,
    pub granary_people: u64,
    pub granary_deaths: u32,
}

/// Whether chiefs may fix the price of grain: requires guilds, and at each market coins or other things that are taken in payment.
pub fn on(world: &World) -> bool {
    world.cfg.price_fixing && guilds::on(world)
}

/// The legal ceiling, reckoned in coin, on a month of grain at `cell`, if its tribe's chief has decreed one
/// and `cell` is a market.
pub fn cap(world: &World, cell: usize) -> Option<f32> {
    if !on(world) || cell >= world.land.len() {
        return None;
    }
    let owner = world.land.owner[cell];
    if owner == NO_OWNER {
        return None;
    }
    let decree = world.price_caps.get(&owner)?;
    if !trade::is_market(world, cell) && !world.prices.contains_key(&cell) {
        return None;
    }
    Some(if decree.in_kind {
        let coin = world.prices.get(&cell).map_or(1.0, |p| p.coin);
        decree.cap_usual / coin.max(worth::least(world, 0.1))
    } else {
        decree.cap
    })
}

/// The price someone may legally ask for grain at `cell`: capped if a decree is in force there.
pub fn legal(world: &World, cell: usize, price: f32) -> f32 {
    cap(world, cell).map_or(price, |c| price.min(c))
}

/// Whether a tribe currently has a standing grain price cap.
pub(crate) fn capped_tribe(world: &World, tribe: u32) -> bool {
    on(world) && world.price_caps.contains_key(&tribe)
}

/// How many tribes currently have a grain price cap in force.
pub(crate) fn active_count(world: &World) -> u32 {
    if on(world) { world.price_caps.len() as u32 } else { 0 }
}

/// Note a starvation death in the current month for dearth comparisons.
pub(crate) fn died(world: &mut World, id: SimId, cause: DeathCause) {
    if !on(world) || !matches!(cause, DeathCause::Starvation | DeathCause::ChildhoodStarvation) {
        return;
    }
    let tribe = world.sim(id).tribe;
    *world.starved_this_month.entry(tribe).or_default() += 1;
}

// ---- Seller decisions ----

/// What a seller at `cell` expects grain to be worth: the free price here, or what a nearby
/// uncapped market pays (less the trouble of carrying it there).
fn expected_price(world: &World, cell: usize, free: f32) -> f32 {
    let mut best = free;
    for (&other, p) in &world.prices {
        if other == cell || cap(world, other).is_some() {
            continue;
        }
        if camp::distance(world, cell, other) <= NEAR_MARKET {
            let there = (p.grain / p.coin.max(worth::least(world, 0.1))) * NEAR_DISCOUNT;
            if there > best {
                best = there;
            }
        }
    }
    best
}

/// Share of spare grain a private seller offers at the legal cap, given `ratio = cap / expected`.
fn offer_share(seller: &Sim, ratio: f32) -> f32 {
    if ratio >= 1.0 {
        return 1.0;
    }
    let generous = seller.t(Trait::Generosity) / 100.0;
    let loy = seller.t(Trait::Loyalty) / 100.0;
    let greed = crime::greed(seller) / crime::GREED;
    let elasticity = (1.8 + 2.2 * greed - 0.9 * generous - 0.5 * loy).clamp(0.6, 3.8);
    ratio.clamp(0.01, 1.0).to_the(elasticity)
}

/// Share of spare store a chief sells from their own granary at the cap they decreed.
fn chief_offer_share(chief: &Sim) -> f32 {
    0.35 + 0.65 * chief.t(Trait::Generosity) / 100.0
}

/// What a seller asks on the sly above the cap: the free price plus a premium for the risk.
fn sly_price(free: f32, cap_price: f32, catch: f32) -> f32 {
    (free * (1.0 + 0.30 * catch)).max(cap_price * 1.15)
}

/// Chance that a sly grain sale at `cell` in `tribe` is caught by the chief's people.
fn catch_chance(world: &World, tribe: &Tribe, cell: usize) -> f32 {
    let harsh = tribe.customs[culture::HARSHNESS];
    let clerks = if tribe.arts.clerks { SLY_CLERKS } else { 0.0 };
    let gov = if tribe.state.governors.iter().any(|g| g.cell == cell) { SLY_GOVERNOR } else { 0.0 };
    let chief = tribe.chief.filter(|&c| world.sim(c).alive);
    let chief_here = if chief.is_some_and(|c| world.sim(c).camp == cell) { SLY_CHIEF_HERE } else { 0.0 };
    let mut fighters = 0usize;
    let mut scribes = 0usize;
    for &m in &tribe.members {
        let s = world.sim(m);
        if !s.alive || s.camp != cell {
            continue;
        }
        if chief.is_some_and(|c| s.retainer_of == Some(c)) && specialists::is_fighter(s) {
            fighters += 1;
        } else if specialists::is_scribe(s) {
            scribes += 1;
        }
    }
    let base = SLY_CAUGHT
        + SLY_COHESION * tribe.cohesion
        + clerks
        + gov
        + chief_here
        + SLY_SCRIBE * scribes.min(2) as f32
        + SLY_FIGHTER * fighters.min(MOST_FIGHTERS) as f32;
    (base * (0.6 + 0.8 * harsh)).clamp(0.015, 0.65)
}

/// The same, looking up the tribe that owns `cell` across both active and stored tribes.
fn catch_chance_cell(world: &World, cell: usize) -> f32 {
    let owner = world.land.owner[cell];
    tribe_ref(world, owner).map_or(SLY_CAUGHT, |t| catch_chance(world, t, cell))
}

fn tribe_ref(world: &World, id: u32) -> Option<&Tribe> {
    if world.tribe.id == id {
        Some(&world.tribe)
    } else {
        world.tribes.iter().find(|t| t.id == id)
    }
}

/// Whether a seller dares to sell on the sly above `cap_price` for `sly_p`.
fn dares_sly(world: &mut World, seller: SimId, harsh: f32, cap_price: f32, sly_p: f32, catch: f32) -> bool {
    let expected_edge = sly_p * (1.0 - 0.65 * catch) - cap_price;
    if crate::living::is(world, seller) || expected_edge <= 0.0 {
        return false;
    }
    let s = world.sim(seller);
    let greed = crime::greed(s) / crime::GREED;
    let daring = (s.t(Trait::Ambition) / 100.0) * (1.0 - 0.5 * s.t(Trait::Loyalty) / 100.0);
    let premium = ((sly_p - cap_price) / cap_price.max(0.05)).clamp(0.0, 2.0);
    let wary = if world.month < s.beaten_until { 0.4 } else { 1.0 } * (1.0 - 0.4 * s.infamy);
    let chance = (0.15 + 0.60 * greed + 0.35 * daring) * (0.5 + 0.5 * premium) * (1.0 - 0.40 * catch) * (1.0 - 0.25 * harsh) * wary;
    world.pricefix_rng.gen_bool(chance.clamp(0.0, 0.95) as f64)
}

/// Punish a seller caught dealing above the cap: seize grain to the chief's store, beat if harsh,
/// stain their name, and chronicle notable seizures.
fn punish_sly(world: &mut World, tribe_id: u32, chief: SimId, seller: SimId, harsh: f32, seized: f32) {
    if seized <= 0.0 || chief == seller {
        return;
    }
    let keeper = trade::keeper(world, chief);
    world.sim_mut(keeper).store += seized;
    let beaten = harsh >= BEATING_HARSH && world.sim(seller).alive;
    if beaten {
        world.sim_mut(seller).beaten_until = world.month + 1 + crime::BEATEN_MONTHS;
        world.stats.pricefix.beatings += 1;
    }
    let s = world.sim_mut(seller);
    s.infamy += DISGRACE * (1.0 - s.infamy);
    s.grievance = (s.grievance + BITTER).min(2.0);
    violence::resent(world, seller, chief, BITTER, Cause::Robbed);
    world.stats.pricefix.caught += 1;
    world.stats.pricefix.seized += seized;
    if let Some(d) = world.price_caps.get_mut(&tribe_id) {
        d.seizures += 1;
    }
    let first = world.stats.pricefix.caught == 1 && seized >= 0.8;
    if seized >= NOTABLE_SEIZURE || first {
        let end = if beaten { ", and had them beaten" } else { "" };
        let kind = if beaten { ChronicleKind::Blood } else { ChronicleKind::Leadership };
        let text = format!(
            "{} of the {} caught {} selling grain above the fixed price and seized {seized:.1} months of food for the chief's store{end}",
            person(chief),
            people(tribe_id),
            person(seller)
        );
        world.chronicle(kind, 1, tribe_id, text);
    }
}

// ---- Local bread market (active tribe) ----

/// How much of a price of `coins` a seller would take from what `payer` has: all of it where coin is all there is to pay with.
fn accepted(world: &World, payer: SimId, seller: SimId, coins: f32) -> f32 {
    if !money::on(world) {
        return coins;
    }
    let each = worth::going(world, seller).1;
    money::could_pay(world, payer, seller, coins * each) / each
}

/// Whether a seller would take anything that `payer` has towards a price of `coins`, only wondered about: nothing was offered.
fn would_accept(world: &World, payer: SimId, seller: SimId, coins: f32) -> bool {
    !money::on(world) || money::would_pay(world, payer, seller, coins * worth::going(world, seller).1) > 0.0
}

/// Local bread sales in the active tribe when its chief has fixed the price of grain.
/// Replaces `coin::bread` for capped tribes only.
pub(crate) fn bread(world: &mut World) {
    let hungry = |s: &Sim| s.alive && s.starvation > coin::BUYS_BREAD && s.bond.is_none();
    if !world.tribe.members.iter().any(|&m| hungry(world.sim(m))) {
        return;
    }
    let tribe_id = world.tribe.id;
    let harsh = world.tribe.customs[culture::HARSHNESS];
    let chief = world.tribe.chief.filter(|&c| world.sim(c).alive);
    // The chief sells what is at their hearth, even when a spouse keeps it.
    let larder = chief.map(|c| crate::household::owner(world, c));
    // Biggest private seller and chief (if present) at each camp.
    let mut priv_sellers: BTreeMap<usize, SimId> = BTreeMap::new();
    let mut chief_camp: Option<usize> = None;
    for &m in &world.tribe.members {
        let s = world.sim(m);
        if !s.alive || s.store <= 0.0 {
            continue;
        }
        if Some(m) == larder {
            chief_camp = Some(s.camp);
        } else if priv_sellers.get(&s.camp).is_none_or(|&x| s.store > world.sim(x).store) {
            priv_sellers.insert(s.camp, m);
        }
    }
    // Group hungry members by camp in deterministic order, then shuffle each queue on pricefix_rng.
    let mut by_camp: BTreeMap<usize, Vec<SimId>> = BTreeMap::new();
    for &m in &world.tribe.members {
        if hungry(world.sim(m)) {
            by_camp.entry(world.sim(m).camp).or_default().push(m);
        }
    }
    for (cell, mut queue) in by_camp {
        let Some(cap_price) = cap(world, cell) else {
            // Uncapped camp (not a market): normal bread logic.
            let seller = match (priv_sellers.get(&cell).copied(), larder.filter(|_| chief_camp == Some(cell))) {
                (Some(a), Some(b)) => Some(if world.sim(b).store > world.sim(a).store { b } else { a }),
                (a, b) => a.or(b),
            };
            let Some(seller) = seller else { continue };
            for id in queue {
                let s = world.sim(id);
                let parents = if s.is_adult() { [None, None] } else { [s.mother, s.father] };
                for payer in std::iter::once(id).chain(parents.into_iter().flatten()) {
                    let p = world.sim(payer);
                    let wants = world.sim(id).starvation;
                    if payer == seller || !p.alive || p.tribe != tribe_id || guilds::purse_or_coin(world, payer) <= 0.0 || wants <= 0.0 {
                        continue;
                    }
                    let spare = world.sim(seller).store - coin::NOT_FOR_SALE * food::need(world, seller);
                    let Some(price) = coin::asking(world, seller, id, wants) else { continue };
                    let bought = wants.min(guilds::purse_or_coin(world, payer) / price).min(spare).max(0.0);
                    let paid = guilds::settle(world, payer, seller, bought * price) / price;
                    world.sim_mut(seller).store -= paid;
                    world.sim_mut(id).starvation -= paid;
                    world.stats.coin.bread += paid;
                }
            }
            continue;
        };
        // Shuffle the bread queue with portable `pick` so low SimIds don't always stand first.
        for i in (1..queue.len()).rev() {
            let j = crate::maths::pick(&mut world.pricefix_rng, i + 1);
            queue.swap(i, j);
        }
        let free = trade::going(world, cell).grain.max(worth::least(world, 0.1));
        let ref_price = expected_price(world, cell, free);
        let legal_price = free.min(cap_price);
        let binds = cap_price < ref_price;
        let catch = catch_chance(world, &world.tribe, cell);
        let sly_p = sly_price(free, cap_price, catch);

        let priv_seller = priv_sellers.get(&cell).copied();
        let (mut legal_pool, mut held_pool) = match priv_seller {
            Some(sel) => {
                let spare = (world.sim(sel).store - coin::NOT_FOR_SALE * food::need(world, sel)).max(0.0);
                if binds {
                    let share = offer_share(world.sim(sel), cap_price / ref_price);
                    (spare * share, spare * (1.0 - share))
                } else {
                    (spare, 0.0)
                }
            }
            None => (0.0, 0.0),
        };
        let chief_here = chief.filter(|_| chief_camp == Some(cell));
        let mut chief_pool = chief_here.map_or(0.0, |c| {
            let keeper = larder.unwrap_or(c);
            let spare = (world.sim(keeper).store - coin::NOT_FOR_SALE * food::need(world, keeper)).max(0.0);
            spare * chief_offer_share(world.sim(c))
        });

        let (mut camp_legal, mut camp_chief, mut camp_sly) = (0.0f32, 0.0f32, 0.0f32);
        let (mut fed, mut sly_buyers, mut empty) = (0u32, 0u32, 0u32);
        let mut unmet = 0.0f32;

        for id in queue {
            let s = world.sim(id);
            let parents = if s.is_adult() { [None, None] } else { [s.mother, s.father] };
            let (mut got_legal, mut got_sly) = (0.0f32, 0.0f32);
            // Those who had something to pay with.
            let mut payers = [None; 3];
            for (k, payer) in std::iter::once(id).chain(parents.into_iter().flatten()).enumerate() {
                let p = world.sim(payer);
                let mut wants = world.sim(id).starvation;
                if !p.alive || p.tribe != tribe_id || guilds::purse_or_coin(world, payer) <= 0.0 || wants <= 0.0 {
                    continue;
                }
                payers[k] = Some(payer);
                // 1. Legal bread from the private stall.
                if let Some(sel) = priv_seller.filter(|&sel| sel != payer && legal_pool > 0.0) {
                    let mut can = (world.sim(sel).store - coin::NOT_FOR_SALE * food::need(world, sel)).max(0.0).min(legal_pool);
                    // No cap makes anyone sell what is worth more to them than it may fetch: that stays off the stall.
                    if worth::on(world) && worth::parts(world, sel, wants.min(can)) > legal_price {
                        let willing = worth::table(world, sel).sells(legal_price * worth::going(world, sel).1).min(can);
                        let unwilling = wants.min(can) - willing;
                        legal_pool -= unwilling;
                        held_pool += unwilling;
                        can = willing;
                    }
                    let bought = wants.min(guilds::purse_or_coin(world, payer) / legal_price).min(can).max(0.0);
                    if bought > 0.0 {
                        let paid = guilds::settle(world, payer, sel, bought * legal_price) / legal_price;
                        world.sim_mut(sel).store -= paid;
                        world.sim_mut(id).starvation -= paid;
                        world.stats.coin.bread += paid;
                        legal_pool = (legal_pool - paid).max(0.0);
                        got_legal += paid;
                        camp_legal += paid;
                        wants = world.sim(id).starvation;
                    }
                }
                // 2. Legal bread from the chief's own granary, if the chief is here.
                if let Some(c) = chief_here.filter(|&c| c != payer && chief_pool > 0.0 && wants > 0.01) {
                    let keeper = larder.unwrap_or(c);
                    let can = (world.sim(keeper).store - coin::NOT_FOR_SALE * food::need(world, keeper)).max(0.0).min(chief_pool);
                    let bought = wants.min(guilds::purse_or_coin(world, payer) / legal_price).min(can).max(0.0);
                    if bought > 0.0 {
                        let paid = guilds::settle(world, payer, c, bought * legal_price) / legal_price;
                        world.sim_mut(keeper).store -= paid;
                        world.sim_mut(id).starvation -= paid;
                        world.stats.coin.bread += paid;
                        chief_pool = (chief_pool - paid).max(0.0);
                        got_legal += paid;
                        camp_legal += paid;
                        camp_chief += paid;
                        wants = world.sim(id).starvation;
                    }
                }
                // 3. Legal stalls are empty; private seller may deal from held-back stock on the sly.
                if binds && wants > 0.05 && guilds::purse_or_coin(world, payer) > 0.0
                    && let Some(sel) = priv_seller.filter(|&sel| sel != payer && held_pool > 0.05)
                {
                    let can = (world.sim(sel).store - coin::NOT_FOR_SALE * food::need(world, sel)).max(0.0).min(held_pool);
                    let bought = wants.min(guilds::purse_or_coin(world, payer) / sly_p).min(can).max(0.0);
                    // Nobody breaks the law for things they won't have.
                    let taken = if bought > 0.02 { accepted(world, payer, sel, bought * sly_p) / sly_p } else { 0.0 };
                    if taken > 0.02 && dares_sly(world, sel, harsh, cap_price, sly_p, catch) {
                        if world.pricefix_rng.gen_bool(catch as f64) {
                            if let Some(c) = chief {
                                let seized = (taken + SEIZE_STOCK * held_pool).min(world.sim(sel).store).max(0.0);
                                world.sim_mut(sel).store -= seized;
                                held_pool = (held_pool - seized).max(0.0);
                                punish_sly(world, tribe_id, c, sel, harsh, seized);
                            }
                        } else {
                            let paid = guilds::settle(world, payer, sel, bought * sly_p) / sly_p;
                            world.sim_mut(sel).store -= paid;
                            world.sim_mut(id).starvation -= paid;
                            world.stats.coin.bread += paid;
                            held_pool = (held_pool - paid).max(0.0);
                            got_sly += paid;
                            camp_sly += paid;
                        }
                    }
                }
            }
            if got_legal > 0.02 {
                fed += 1;
            }
            if got_sly > 0.02 {
                sly_buyers += 1;
            }
            // They met bare stalls only if whoever sells here would have taken what they had.
            let wanting = world.sim(id).starvation;
            let sellers = [priv_seller, chief_here];
            if wanting > coin::BUYS_BREAD && got_legal <= 0.02 && got_sly <= 0.02 && payers.into_iter().flatten().any(|payer| {
                sellers == [None; 2] || sellers.into_iter().flatten().any(|sel| sel != payer && would_accept(world, payer, sel, wanting * legal_price))
            }) {
                empty += 1;
                unmet += world.sim(id).starvation;
            }
        }
        let withheld = if unmet > 0.0 { held_pool.min(unmet + 0.5 * held_pool) } else { 0.0 };
        let t = &mut world.stats.pricefix;
        t.legal_sold += camp_legal;
        t.chief_sold += camp_chief;
        t.sly_sold += camp_sly;
        t.held_back += withheld;
        t.buyers_legal += fed;
        t.buyers_sly += sly_buyers;
        t.buyers_empty += empty;
        if let Some(d) = world.price_caps.get_mut(&tribe_id) {
            d.legal_sold += camp_legal;
            d.chief_sold += camp_chief;
            d.sly_sold += camp_sly;
            d.held_back += withheld;
            d.fed_buyers += fed;
            d.short_buyers += empty;
        }
    }
}

fn house_grain_payment(world: &mut World, g: usize, seller: SimId, food: f32, price: f32) -> f32 {
    let (food, coin) = if banking::on(world) {
        let (value, coin) = banking::tender(world, Holder::House(g), Holder::Person(seller), seller, food * price);
        (value / price, coin)
    } else {
        let coin = (food * price).min(world.guilds[g].coffer);
        world.guilds[g].coffer -= coin;
        world.sim_mut(seller).coin += coin;
        (food, coin)
    };
    world.sim_mut(seller).store -= food;
    world.stats.guilds.coin_traded += coin;
    food
}

/// Guild food purchase at a capped market (replaces the end of `guilds::buy_food` when capped).
pub(crate) fn guild_buy_food(world: &mut World, g: usize, seller: SimId, cell: usize, wanted: f32, spare: f32, free: f32) -> f32 {
    let Some(cap_price) = cap(world, cell) else {
        let coffer = world.guilds[g].coffer;
        let bought = wanted.min(coffer / free).min(spare).max(0.0);
        return house_grain_payment(world, g, seller, bought, free);
    };
    let tribe_id = world.tribe.id;
    let chief = world.tribe.chief.filter(|&c| world.sim(c).alive);
    let harsh = world.tribe.customs[culture::HARSHNESS];
    let ref_price = expected_price(world, cell, free);
    let legal_price = free.min(cap_price);
    let binds = cap_price < ref_price;
    let is_chief = Some(seller) == chief;
    let share = if !binds {
        1.0
    } else if is_chief {
        chief_offer_share(world.sim(seller))
    } else {
        offer_share(world.sim(seller), cap_price / ref_price)
    };
    let legal_spare = (spare * share).max(0.0);
    let held_spare = (spare - legal_spare).max(0.0);
    let coffer = world.guilds[g].coffer;
    let mut bought = wanted.min(coffer / legal_price).min(legal_spare).max(0.0);
    if bought > 0.0 {
        bought = house_grain_payment(world, g, seller, bought, legal_price);
        world.stats.pricefix.legal_sold += bought;
        if is_chief {
            world.stats.pricefix.chief_sold += bought;
        }
        if let Some(d) = world.price_caps.get_mut(&tribe_id) {
            d.legal_sold += bought;
            if is_chief {
                d.chief_sold += bought;
            }
        }
    }
    let left = wanted - bought;
    if binds && !is_chief && left > 0.05 && held_spare > 0.05 && world.guilds[g].coffer > 0.0 {
        let catch = catch_chance(world, &world.tribe, cell);
        let sly_p = sly_price(free, cap_price, catch);
        let cash = if banking::on(world) { banking::accepted(world, Holder::House(g), seller) } else { world.guilds[g].coffer };
        let sly = left.min(cash / sly_p).min(held_spare).max(0.0);
        if sly > 0.02 && dares_sly(world, seller, harsh, cap_price, sly_p, catch) {
            if world.pricefix_rng.gen_bool(catch as f64) {
                if let Some(c) = chief {
                    let seized = (sly + SEIZE_STOCK * held_spare).min(world.sim(seller).store).max(0.0);
                    world.sim_mut(seller).store -= seized;
                    punish_sly(world, tribe_id, c, seller, harsh, seized);
                }
            } else {
                let sly = house_grain_payment(world, g, seller, sly, sly_p);
                world.stats.pricefix.sly_sold += sly;
                if let Some(d) = world.price_caps.get_mut(&tribe_id) {
                    d.sly_sold += sly;
                }
                bought += sly;
            }
        } else {
            let withheld = held_spare.min(left);
            world.stats.pricefix.held_back += withheld;
            if let Some(d) = world.price_caps.get_mut(&tribe_id) {
                d.held_back += withheld;
            }
        }
    }
    bought
}

// ---- Merchant caravans ----

/// Whether a merchant house's master is bold enough to smuggle grain into a capped market on the sly.
fn master_smuggles(world: &World, house: u32, cell: usize, cap_price: f32, free: f32) -> Option<(f32, f32)> {
    let catch = catch_chance_cell(world, cell);
    let sly_p = sly_price(free, cap_price, catch);
    let net = sly_p * (1.0 - catch * SEIZE_CARAVAN);
    if net <= cap_price * 1.05 {
        return None;
    }
    let master = world.sim(world.guilds[house as usize].master);
    let greed = crime::greed(master) / crime::GREED;
    let daring = (master.t(Trait::Ambition) / 100.0) * (1.0 - 0.5 * master.t(Trait::Loyalty) / 100.0);
    let harsh = tribe_ref(world, world.land.owner[cell]).map_or(0.5, |t| t.customs[culture::HARSHNESS]);
    if greed + 0.6 * daring > 0.55 + 0.35 * harsh && world.month >= master.beaten_until {
        Some((sly_p, catch))
    } else {
        None
    }
}

pub(crate) fn caravan_buy_price(world: &World, cell: usize, here: f32, there: f32) -> f32 {
    match cap(world, cell) {
        Some(c) if c < here => {
            // The distant price determines what a house can offer above the cap.
            if there > c { c + 0.30 * (here.min(there) - c) } else { c }
        }
        _ => here,
    }
}

/// Grain buy and sell prices a merchant house reckons on when planning a caravan between two cells.
/// Pure and side-effect free; returns `(here_grain, there_grain)` unchanged when no cap applies.
pub(crate) fn caravan_prices(world: &World, house: u32, from: usize, to: usize, here: f32, there: f32) -> (f32, f32) {
    if !on(world) {
        return (here, there);
    }
    let buy = caravan_buy_price(world, from, here, there);
    let sell = match cap(world, to) {
        Some(c) if c < there => {
            if let Some((sly_p, catch)) = master_smuggles(world, house, to, c, there) {
                sly_p * (1.0 - catch * SEIZE_CARAVAN)
            } else {
                c
            }
        }
        _ => there,
    };
    (buy, sell)
}

/// Settle a merchant caravan's grain leg when either end has a price cap.
/// Returns `(buy_price, sell_price, arrived_food)` after any seizures.
#[allow(clippy::too_many_arguments)]
pub(crate) fn caravan_grain(world: &mut World, house: u32, from: usize, to: usize, seller: SimId, food: f32, mut arrived: f32, here: f32, there: f32) -> (f32, f32, f32) {
    if !on(world) {
        return (here, there, arrived);
    }
    let from_cap = cap(world, from);
    let to_cap = cap(world, to);
    if from_cap.is_none() && to_cap.is_none() {
        return (here, there, arrived);
    }
    let buy = caravan_buy_price(world, from, here, there);
    if let Some(c) = from_cap.filter(|&c| c < here && from != to) {
        world.stats.pricefix.carried_abroad += food;
        // Buying above the cap at the origin risks getting caught on the way out.
        if buy > c + 1e-4 {
            let catch = catch_chance_cell(world, from);
            if world.pricefix_rng.gen_bool((0.5 * catch) as f64) {
                let owner = world.land.owner[from];
                if let Some((chief, harsh)) = tribe_ref(world, owner).and_then(|t| Some((t.chief?, t.customs[culture::HARSHNESS]))).filter(|&(c, _)| c != seller && world.sim(c).alive) {
                    let seized = arrived * SEIZE_CARAVAN;
                    arrived -= seized;
                    punish_sly(world, owner, chief, seller, harsh, seized);
                }
            }
        }
    }
    let sell = match to_cap {
        Some(c) if c < there => {
            if let Some((sly_p, catch)) = master_smuggles(world, house, to, c, there) {
                if world.pricefix_rng.gen_bool(catch as f64) {
                    let owner = world.land.owner[to];
                    let master = world.guilds[house as usize].master;
                    if let Some((chief, harsh)) = tribe_ref(world, owner).and_then(|t| Some((t.chief?, t.customs[culture::HARSHNESS]))).filter(|&(c, _)| c != master && world.sim(c).alive) {
                        let seized = arrived * SEIZE_CARAVAN;
                        arrived -= seized;
                        punish_sly(world, owner, chief, master, harsh, seized);
                    }
                } else {
                    world.stats.pricefix.sly_sold += arrived;
                    if let Some(d) = world.price_caps.get_mut(&world.land.owner[to]) {
                        d.sly_sold += arrived;
                    }
                }
                sly_p
            } else {
                world.stats.pricefix.legal_sold += arrived;
                if let Some(d) = world.price_caps.get_mut(&world.land.owner[to]) {
                    d.legal_sold += arrived;
                }
                c
            }
        }
        _ => there,
    };
    (buy, sell, arrived)
}

// ---- Monthly cycle: decrees, politics, lifting ----

/// Summary of dearth and hunger at a tribe's markets this month.
pub(crate) struct MarketState {
    /// Highest real grain price (next to usual) among the tribe's markets, and which cell had it.
    max_real: f32,
    ref_cell: usize,
    /// Mean hunger (0..1) and hungry grievance among living people at those markets.
    hunger: f32,
    hungry_grievance: f32,
    /// Living born population of the tribe.
    people: usize,
}

fn market_state(world: &World, t: usize) -> Option<MarketState> {
    let tribe = &world.tribes[t];
    let mut cells: Vec<usize> = world.markets.iter().filter(|m| m.tribe == tribe.id).map(|m| m.cell).collect();
    cells.sort_unstable();
    cells.dedup();
    let (mut max_real, mut ref_cell) = (0.0f32, None);
    for &c in &cells {
        if let Some(p) = world.prices.get(&c)
            && (p.grain > max_real || p.grain == max_real && ref_cell.is_none_or(|r| c < r))
        {
            max_real = p.grain;
            ref_cell = Some(c);
        }
    }
    let ref_cell = ref_cell?;
    let (mut people, mut m_people, mut hunger, mut h_griev, mut h_count) = (0usize, 0usize, 0.0f32, 0.0f32, 0usize);
    for &id in &tribe.members {
        let s = world.sim(id);
        if !s.alive || !s.is_born() {
            continue;
        }
        people += 1;
        if cells.contains(&s.camp) {
            m_people += 1;
            hunger += s.starvation.clamp(0.0, 1.0);
            if s.is_adult() && s.starvation > coin::BUYS_BREAD {
                h_griev += s.grievance.clamp(0.0, 1.5);
                h_count += 1;
            }
        }
    }
    Some(MarketState {
        max_real,
        ref_cell,
        hunger: hunger / m_people.max(1) as f32,
        hungry_grievance: if h_count > 0 { h_griev / h_count as f32 } else { 0.0 },
        people,
    })
}

fn regime_factor(world: &World, tribe: &Tribe, chief: SimId) -> f64 {
    let merchant_chief = guilds::led_by(world, chief).is_some_and(|g| world.guilds[g].kind == GuildKind::Merchant);
    if tribe.state.regime == Regime::Merchants {
        MERCHANT_REPUBLIC
    } else if merchant_chief {
        MERCHANT_CHIEF
    } else {
        match tribe.state.regime {
            Regime::Kingship => KINGSHIP_DRAW,
            Regime::Temple => TEMPLE_DRAW,
            Regime::Council => COUNCIL_DRAW,
            Regime::League | Regime::Chiefs => 1.0,
            Regime::Merchants => MERCHANT_REPUBLIC,
        }
    }
}

fn duration(months: u32) -> String {
    if months < 12 {
        format!("{months} {}", if months == 1 { "month" } else { "months" })
    } else {
        let years = (months + 6) / 12;
        format!("{years} {}", if years == 1 { "year" } else { "years" })
    }
}

/// Once a month, after markets and prices are set: record dearth outcomes, apply political fallout
/// of active decrees, lift stale or failing ones, and let chiefs in a dearth proclaim new ones.
pub(crate) fn month(world: &mut World) {
    let starved = std::mem::take(&mut world.starved_this_month);
    if !on(world) {
        return;
    }
    // 1. Drop decrees whose tribe is gone, outcast, chiefless, or without markets.
    let mut keep: BTreeMap<u32, usize> = BTreeMap::new();
    for (t, tribe) in world.tribes.iter().enumerate() {
        if tribe.outcast.is_none() && tribe.chief.is_some_and(|c| world.sim(c).alive) && (tribe.chiefdom || !world.cfg.specialists) {
            keep.insert(tribe.id, t);
        }
    }
    world.price_caps.retain(|id, _| keep.contains_key(id));

    // 2. Walk every landed tribe with a market and coin or other means of payment: tally dearth
    //    comparisons, update active decrees, or consider proclaiming a new one.
    let n_tribes = world.tribes.len();
    for t in 0..n_tribes {
        let tribe_id = world.tribes[t].id;
        if world.tribes[t].outcast.is_some() || !(guilds::tribe_has_coinage(world, &world.tribes[t]) || money::on(world)) {
            continue;
        }
        let Some(ms) = market_state(world, t) else {
            world.price_caps.remove(&tribe_id);
            continue;
        };
        let deaths = starved.get(&tribe_id).copied().unwrap_or(0);
        let in_dearth = ms.in_dearth();
        let active = world.price_caps.contains_key(&tribe_id);
        if in_dearth {
            let k = active as usize;
            let st = &mut world.stats.pricefix;
            st.dearth_months[k] += 1;
            st.dearth_people[k] += ms.people as u64;
            st.dearth_deaths[k] += deaths;
            st.dearth_hunger[k] += ms.hunger as f64;
            if active && world.price_caps.get(&tribe_id).is_some_and(|d| d.chief_sold > 0.0) {
                st.granary_months += 1;
                st.granary_people += ms.people as u64;
                st.granary_deaths += deaths;
            }
        }
        if active {
            step_decree(world, t, &ms);
        } else if in_dearth {
            consider_decree(world, t, &ms);
        }
    }
}

/// Apply monthly political effects of an active decree, and check whether the chief lifts it.
fn step_decree(world: &mut World, t: usize, ms: &MarketState) {
    let tribe_id = world.tribes[t].id;
    let Some(chief) = world.tribes[t].chief.filter(|&c| world.sim(c).alive) else {
        world.price_caps.remove(&tribe_id);
        return;
    };
    world.stats.pricefix.months += 1;
    let free = trade::going(world, ms.ref_cell).grain.max(worth::least(world, 0.1));
    let d = *world.price_caps.get(&tribe_id).expect("checked active");
    let cur_cap = cap(world, ms.ref_cell).unwrap_or(d.cap);
    let gap = ((free - cur_cap) / free).clamp(0.0, 1.0);
    let binds = free > cur_cap * 1.02;

    // Political effects emerge from what actually happened at the stalls this month.
    let members = world.tribes[t].members.clone();
    if binds {
        for &m in &members {
            let s = world.sim(m);
            if !s.alive || !s.is_adult() || m == chief {
                continue;
            }
            let merchant = guilds::of(world, m).is_some_and(|g| world.guilds[g].kind == GuildKind::Merchant);
            if merchant {
                world.sim_mut(m).grievance = (world.sim(m).grievance + 0.08 * gap).min(2.0);
            } else if s.store > 3.0 || s.grain > 3.0 {
                world.sim_mut(m).grievance = (world.sim(m).grievance + 0.04 * gap).min(2.0);
            }
        }
    }
    let dry = d.short_buyers > 0 && (d.held_back > d.legal_sold || d.short_buyers > d.fed_buyers);
    if dry {
        // Shelves stood empty: the hungry sour on the chief.
        let sour = (0.05 + 0.01 * d.dry_months.min(6) as f32).min(0.12);
        for &m in &members {
            let s = world.sim(m);
            if s.alive && s.is_adult() && m != chief && s.starvation > coin::BUYS_BREAD {
                world.sim_mut(m).grievance = (world.sim(m).grievance + sour).min(2.0);
            }
        }
        let share = d.short_buyers as f32 / (d.short_buyers + d.fed_buyers).max(1) as f32;
        world.sim_mut(chief).prestige = (world.sim(chief).prestige - 0.15 * share).max(0.0);
    } else if d.fed_buyers > 0 && d.legal_sold > 0.0 {
        // Hungry buyers actually got bread at the capped price: goodwill toward the chief.
        for &m in &members {
            let s = world.sim(m);
            if s.alive && s.is_adult() && m != chief && s.starvation > 0.0 {
                world.sim_mut(m).grievance = (world.sim(m).grievance - 0.03).max(0.0);
            }
        }
        world.sim_mut(chief).prestige += 0.04 * d.legal_sold.min(4.0);
    }

    // Track calm and empty-stall streaks, then reset monthly counters.
    let calm = ms.hunger < 0.08;
    let calm_months = if calm { d.calm_months.saturating_add(1) } else { 0 };
    let dry_months = if dry { d.dry_months.saturating_add(1) } else { d.dry_months.saturating_sub(1) };
    let age = world.month.saturating_sub(d.since);
    let c = world.sim(chief);
    let ambition = c.t(Trait::Ambition) / 100.0;
    let harsh = world.tribes[t].customs[culture::HARSHNESS];
    let new_chief = chief != d.by;
    let merchant_rule = merchant_rule(world, t, chief);

    let (lift_chance, reason) = if merchant_rule && age >= 3 {
        (LIFT_MERCHANT, "")
    } else if age >= d.min_months as u32 && calm_months >= CALM_BEFORE_LIFT {
        // Chiefs are slower still to let go of a cap that still holds grain down.
        let loose = if free <= cur_cap * 1.05 { 1.0 } else { 0.5 };
        (LIFT_CALM * loose * if new_chief { 2.0 } else { 1.0 }, ", now that the dearth had passed")
    } else if age >= d.min_months as u32 && dry_months >= DRY_BEFORE_LIFT {
        let stubborn = (1.2 - 0.5 * ambition) * (1.2 - 0.4 * harsh);
        (LIFT_DRY * stubborn as f64 * if new_chief { 2.0 } else { 1.0 }, ", with the stalls standing bare")
    } else {
        (0.0, "")
    };

    if lift_chance > 0.0 && !crate::living::is(world, chief) && world.pricefix_rng.gen_bool(lift_chance.clamp(0.0, 0.95)) {
        lift(world, tribe_id, chief, reason);
        return;
    }

    if let Some(entry) = world.price_caps.get_mut(&tribe_id) {
        entry.calm_months = calm_months;
        entry.dry_months = dry_months;
        entry.legal_sold = 0.0;
        entry.chief_sold = 0.0;
        entry.held_back = 0.0;
        entry.sly_sold = 0.0;
        entry.fed_buyers = 0;
        entry.short_buyers = 0;
        entry.seizures = 0;
    }
}

fn merchant_rule(world: &World, t: usize, chief: SimId) -> bool {
    world.tribes[t].state.regime == Regime::Merchants || guilds::led_by(world, chief).is_some_and(|g| world.guilds[g].kind == GuildKind::Merchant)
}

pub(crate) fn term(world: &World, t: usize, chief: SimId) -> Result<(), String> {
    let d = world.price_caps.get(&world.tribes[t].id).ok_or("there is no cap on grain")?;
    let months = if merchant_rule(world, t, chief) { 3 } else { d.min_months as u32 };
    let left = (d.since + months).saturating_sub(world.month);
    if left > 0 { return Err(format!("the decree still has {} to run", duration(left))); }
    Ok(())
}

pub(crate) fn lift(world: &mut World, tribe_id: u32, chief: SimId, reason: &str) {
    let d = world.price_caps.remove(&tribe_id).unwrap();
    let age = world.month.saturating_sub(d.since);
    world.stats.pricefix.lifted += 1;
    let dur = duration(age.max(1));
    let text = format!("{} of the {} lifted the price cap on grain after {dur}{reason}", person(chief), people(tribe_id));
    world.chronicle(ChronicleKind::Leadership, 1, tribe_id, text);
}

pub(crate) fn dearth(world: &World, t: usize) -> Result<MarketState, &'static str> {
    let tribe = &world.tribes[t];
    if tribe.outcast.is_some() || world.cfg.specialists && !tribe.chiefdom { return Err("you need a chiefdom"); }
    if world.price_caps.contains_key(&tribe.id) { return Err("grain already has a price cap"); }
    if !guilds::tribe_has_coinage(world, tribe) && !money::on(world) { return Err("your markets have no means of payment"); }
    let ms = market_state(world, t).ok_or("you have no market selling grain")?;
    if !ms.in_dearth() { return Err("grain must be dear and people hungry"); }
    Ok(ms)
}

impl MarketState {
    fn in_dearth(&self) -> bool {
        self.max_real >= DEARTH_PRICE && self.hunger >= DEARTH_HUNGER
    }
}

/// A chief facing a dearth may proclaim a price cap on grain at their markets.
fn consider_decree(world: &mut World, t: usize, ms: &MarketState) {
    let tribe = &world.tribes[t];
    let Some(chief) = tribe.chief.filter(|&c| !crate::living::is(world, c) && world.sim(c).alive && (tribe.chiefdom || !world.cfg.specialists)) else {
        return;
    };
    let c = world.sim(chief);
    let generosity = c.t(Trait::Generosity) / 100.0;
    let ambition = c.t(Trait::Ambition) / 100.0;
    let harsh = tribe.customs[culture::HARSHNESS];
    let dearth = ((ms.max_real - DEARTH_PRICE) / 0.60).clamp(0.0, 2.0);
    let clamour = (ms.hunger / 0.30).clamp(0.0, 2.0) + 0.5 * ms.hungry_grievance;
    let temper = 0.25 + 0.55 * generosity + 0.45 * ambition + 0.25 * harsh;
    let regime = regime_factor(world, tribe, chief);
    let chance = DECREE_RATE * temper as f64 * regime * (0.4 + 0.6 * dearth as f64) * (0.4 + 0.6 * clamour as f64);
    if !world.pricefix_rng.gen_bool(chance.clamp(0.0, 0.95)) {
        return;
    }
    decree(world, t, chief, ms);
}

pub(crate) fn decree(world: &mut World, t: usize, chief: SimId, ms: &MarketState) -> String {
    let c = world.sim(chief);
    let generosity = c.t(Trait::Generosity) / 100.0;
    let ambition = c.t(Trait::Ambition) / 100.0;
    let tradition = c.t(Trait::Tradition) / 100.0;
    let harsh = world.tribes[t].customs[culture::HARSHNESS];
    let p = world.prices.get(&ms.ref_cell).copied().unwrap_or_default();
    let coin = p.coin.max(worth::least(world, 0.1));
    let free = (p.grain / coin).max(worth::least(world, 0.1));
    let zeal = (0.35 * generosity + 0.35 * ambition + 0.30 * harsh).clamp(0.0, 1.0);
    let noise = world.pricefix_rng.gen_range(-0.12f32..=0.12f32);
    let cut = (MILDEST_CUT - (MILDEST_CUT - DEEPEST_CUT) * zeal + noise).clamp(DEEPEST_CUT, MILDEST_CUT);
    // Never less than a quarter of what grain usually goes for.
    let cap_usual = (free * coin * cut).max(0.25);
    let cap_price = cap_usual / coin;
    let coined = guilds::tribe_has_coinage(world, &world.tribes[t]);
    let min_months = MIN_HOLD + (STUBBORN_HOLD * (0.5 * ambition + 0.5 * tradition)) as u16;
    let tribe_id = world.tribes[t].id;
    world.price_caps.insert(tribe_id, Decree {
        by: chief,
        cap: cap_price,
        cap_usual,
        in_kind: !coined,
        since: world.month,
        min_months,
        calm_months: 0,
        dry_months: 0,
        legal_sold: 0.0,
        chief_sold: 0.0,
        held_back: 0.0,
        sly_sold: 0.0,
        fed_buyers: 0,
        short_buyers: 0,
        seizures: 0,
    });
    let first = world.stats.pricefix.decrees == 0;
    world.stats.pricefix.decrees += 1;
    world.stats.pricefix.uncoined_decrees += u32::from(!coined);
    // Initial political wave: the hungry cheer, grain holders and merchant houses bristle.
    let gap = (1.0 - cut).clamp(0.0, 0.6);
    let mut cheered = 0u32;
    for m in world.tribes[t].members.clone() {
        let s = world.sim(m);
        if !s.alive || !s.is_adult() || m == chief {
            continue;
        }
        let merchant = guilds::of(world, m).is_some_and(|g| world.guilds[g].kind == GuildKind::Merchant);
        if merchant {
            world.sim_mut(m).grievance = (world.sim(m).grievance + 0.25 * gap).min(2.0);
        } else if s.store > 3.0 || s.grain > 3.0 {
            world.sim_mut(m).grievance = (world.sim(m).grievance + 0.14 * gap).min(2.0);
        } else if s.starvation > coin::BUYS_BREAD {
            world.sim_mut(m).grievance *= 0.75;
            cheered += 1;
        }
    }
    world.sim_mut(chief).prestige += (0.08 * cheered as f32).min(1.5);

    let tail = if first { ". Nobody had ever fixed the price of grain before" } else { "" };
    // Without coinage it is told in what they pay in, at what a month of food is usually worth.
    let (ceiling, going) = if coined {
        (format!("{pieces:.2} coin a month's food", pieces = world.coins(cap_price)), world.coins(free))
    } else {
        let what = money::paying_in(world, tribe_id).map_or("goods", money::Kind::name);
        (format!("{cap_usual:.2} months' worth of {what} for a month's food"), (free * coin) as f64)
    };
    let text = format!("{} of the {} decreed that nobody might sell grain for more than {ceiling}, when it was going for {going:.2}{tail}", person(chief), people(tribe_id));
    world.chronicle(ChronicleKind::Leadership, if first { 3 } else { 2 }, tribe_id, text);
    ceiling
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::sim::ages;
    use crate::tech::{self, Tech};
    use crate::world::Config;

    /// Two coined tribes of 10 grown-ups on separate markets 4 steps apart.
    fn world() -> (World, Vec<SimId>, Vec<SimId>) {
        let cfg = Config {
            grid: 8,
            founding_tribes: 2,
            starting_population: 10,
            price_fixing: true,
            coin_first: true,
            dear_coin: false,
            guilds: true,
            trade: true,
            camps: true,
            specialists: true,
            statecraft: true,
            ..Config::flat()
        };
        let mut w = World::new(cfg, 7);
        w.land.owner.fill(NO_OWNER);
        for (t, cell) in [(0, 0usize), (1, 4usize)] {
            w.tribes[t].cells = vec![cell];
            w.land.owner[cell] = w.tribes[t].id;
            w.land.road[cell] = 1.0;
            w.tribes[t].chiefdom = true;
            let chief = w.tribes[t].members[0];
            w.tribes[t].chief = Some(chief);
            let id = w.tribes[t].id;
            for m in w.tribes[t].members.clone() {
                let s = w.sim_mut(m);
                (s.age, s.camp, s.tribe, s.patron, s.partner, s.starvation, s.store, s.coin) =
                    (ages::ADULT + 100, cell, id, None, None, 0.0, 0.0, 2.0);
                s.knows = tech::with(&[Tech::Coinage]);
                for tr in Trait::ALL {
                    s.traits.set(tr, 50.0);
                }
            }
            w.markets.push(trade::Market { cell, tribe: id, people: 10, deals: 0, food: 0.0 });
            w.prices.insert(cell, trade::Prices::USUAL);
        }
        let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        (w, a, b)
    }

    pub(crate) fn decree() -> Decree {
        Decree {
            by: 0,
            cap: 1.0,
            cap_usual: 1.0,
            in_kind: false,
            since: 0,
            min_months: 6,
            calm_months: 0,
            dry_months: 0,
            legal_sold: 0.0,
            chief_sold: 0.0,
            held_back: 0.0,
            sly_sold: 0.0,
            fed_buyers: 0,
            short_buyers: 0,
            seizures: 0,
        }
    }

    fn set_cap(w: &mut World, tribe: u32, chief: SimId, cap_price: f32) {
        w.price_caps.insert(tribe, Decree { by: chief, cap: cap_price, cap_usual: cap_price, since: w.month, ..decree() });
    }

    #[test]
    fn a_played_chief_can_cap_grain_until_they_lift_the_cap() {
        use crate::living::{act, offered, Deed::*};
        use crate::god::Act::*;
        let (mut w, a, _) = world();
        act(&mut w, Live(Some(a[0]))).unwrap();
        assert!(act(&mut w, Do(Cap)).is_err());
        w.prices.insert(0, trade::Prices { grain: 2.0, ..Default::default() });
        for &x in &a[1..] { w.sim_mut(x).starvation = 0.5; }
        offered(&w, Cap);
        act(&mut w, Do(Cap)).unwrap();
        for &x in &a[1..] { w.sim_mut(x).starvation = 0.0; }
        for m in 1..100 { w.month = m; month(&mut w); }
        offered(&w, Lift);
        act(&mut w, Do(Lift)).unwrap();
        assert_eq!(w.stats.pricefix.lifted, 1);
        assert!(!w.price_caps.contains_key(&w.tribes[0].id));
    }

    #[test]
    fn whoever_is_played_neither_sets_nor_lifts_nor_evades_a_cap() {
        let (mut w, a, _) = world();
        let id = w.tribes[0].id;
        crate::living::act(&mut w, crate::god::Act::Live(Some(a[0]))).unwrap();
        w.prices.insert(0, trade::Prices { grain: 2.0, ..Default::default() });
        for &x in &a[1..] { w.sim_mut(x).starvation = 0.5; }
        for _ in 0..100 {
            assert!(!dares_sly(&mut w, a[0], 0.0, 0.5, 2.0, 0.0));
            month(&mut w);
        }
        assert_eq!(w.stats.pricefix.decrees, 0);
        for &x in &a[1..] { w.sim_mut(x).starvation = 0.0; }
        set_cap(&mut w, id, a[0], 0.5);
        for m in 1..600 { w.month = m; month(&mut w); }
        assert!(w.price_caps.contains_key(&id));
    }

    #[test]
    fn capped_house_purchases_pay_the_seller_only_in_accepted_coin() {
        let (mut w, a, b) = world();
        w.cfg.banking = true;
        w.activate(0);
        let g = guilds::form(&mut w, guilds::GuildKind::Merchant, a[1], &[a[2]]);
        let seller = a[0];
        let tribe = w.tribe.id;
        set_cap(&mut w, tribe, seller, 0.5);
        let marks = banking::tests::marked_purse(&mut w, b[0], seller, 4.0, 7);
        banking::put(&mut w, Holder::House(g), marks);
        w.guilds[g].coffer = 5.0;
        w.sim_mut(seller).store = 20.0;
        w.sim_mut(seller).coin = 0.0;

        assert_eq!(guild_buy_food(&mut w, g, seller, 0, 10.0, 16.0, 1.0), 2.0);
        assert_eq!(w.sim(seller).store, 18.0);
        assert_eq!(w.sim(seller).coin, 1.0);
        assert_eq!(w.guilds[g].coffer, 4.0);
        assert_eq!(banking::bad_coin(&w, Holder::House(g)).next().unwrap().1, 4.0);
    }

    #[test]
    fn helpers_return_cap_and_legal_price_only_when_active() {
        let (mut w, a, _) = world();
        let id = w.tribes[0].id;
        assert_eq!(cap(&w, 0), None);
        assert_eq!(legal(&w, 0, 1.8), 1.8);
        set_cap(&mut w, id, a[0], 1.1);
        assert_eq!(cap(&w, 0), Some(1.1));
        assert_eq!(legal(&w, 0, 1.8), 1.1);
        assert_eq!(legal(&w, 0, 0.9), 0.9);
        assert_eq!(cap(&w, 4), None, "other tribe is uncapped");
        w.cfg.price_fixing = false;
        assert_eq!(cap(&w, 0), None);
        assert_eq!(legal(&w, 0, 1.8), 1.8);
    }

    #[test]
    fn dearth_brings_decrees_and_merchant_republics_hardly_ever_issue_them() {
        let count_decrees = |regime: Regime| {
            let (mut w, a, _) = world();
            w.tribes[0].state.regime = regime;
            w.sim_mut(a[0]).traits.set(Trait::Generosity, 80.0);
            w.sim_mut(a[0]).traits.set(Trait::Ambition, 75.0);
            w.prices.insert(0, trade::Prices { grain: 2.0, ..Default::default() });
            for &id in &a[1..] {
                w.sim_mut(id).starvation = 0.5;
            }
            for m in 0..40 {
                w.month = m;
                month(&mut w);
                w.price_caps.clear();
            }
            w.stats.pricefix.decrees
        };
        let kings = count_decrees(Regime::Kingship);
        let merchants = count_decrees(Regime::Merchants);
        assert!(kings >= 10 && merchants < kings / 3, "kings={kings}, merchants={merchants}");
    }

    #[test]
    fn wide_gap_makes_sellers_hold_back_and_greedy_sellers_deal_on_the_sly() {
        let (mut w, a, _) = world();
        let id = w.tribes[0].id;
        w.prices.insert(0, trade::Prices { grain: 2.0, ..Default::default() });
        set_cap(&mut w, id, a[0], 0.9);
        // Greedy seller holds a big store, chief has none; 8 hungry buyers have coin.
        let seller = a[1];
        w.sim_mut(seller).store = 20.0;
        w.sim_mut(seller).traits.set(Trait::Ambition, 95.0);
        w.sim_mut(seller).traits.set(Trait::Generosity, 5.0);
        w.sim_mut(seller).traits.set(Trait::Loyalty, 10.0);
        w.tribes[0].customs[culture::HARSHNESS] = 0.7;
        w.tribes[0].arts.clerks = true;
        for &b in &a[2..] {
            w.sim_mut(b).starvation = 0.8;
            w.sim_mut(b).coin = 5.0;
        }
        let food_before: f32 = a.iter().map(|&x| w.sim(x).store).sum();
        let coin_before: f32 = a.iter().map(|&x| w.sim(x).coin).sum();
        w.activate(0);
        for _ in 0..8 {
            for &b in &a[2..] {
                w.sim_mut(b).starvation = 0.8;
            }
            bread(&mut w);
        }
        w.activate(0);
        let t = &w.stats.pricefix;
        assert!(t.legal_sold > 0.0, "some bread was offered legally: {t:?}");
        assert!(t.sly_sold > 0.0 || t.caught > 0, "greedy seller tried sly deals: {t:?}");
        assert!(t.held_back > 0.0 || t.seized > 0.0, "not all grain went at the cap: {t:?}");
        let coin_after: f32 = a.iter().map(|&x| w.sim(x).coin).sum();
        assert!((coin_after - coin_before).abs() < 1e-3, "coin conserved: {coin_before} vs {coin_after}");
        let food_after: f32 = a.iter().map(|&x| w.sim(x).store).sum();
        assert!(food_after <= food_before + 1e-3, "no food conjured out of thin air");
        if t.caught > 0 {
            assert!(w.sim(a[0]).store > 0.0, "seized grain went to the chief's store");
            assert!(w.sim(seller).infamy > 0.0 && w.sim(seller).beaten_until > 0);
        }
    }

    #[test]
    fn chief_with_a_full_granary_feeds_the_hungry_at_the_cap() {
        let (mut w, a, _) = world();
        let id = w.tribes[0].id;
        w.prices.insert(0, trade::Prices { grain: 2.0, ..Default::default() });
        set_cap(&mut w, id, a[0], 0.9);
        w.sim_mut(a[0]).store = 30.0;
        w.sim_mut(a[0]).traits.set(Trait::Generosity, 90.0);
        for &b in &a[1..] {
            w.sim_mut(b).starvation = 0.6;
            w.sim_mut(b).coin = 1.0;
        }
        w.activate(0);
        bread(&mut w);
        w.activate(0);
        assert!(w.stats.pricefix.chief_sold > 4.0, "{:?}", w.stats.pricefix);
        assert!(a[1..].iter().all(|&b| w.sim(b).starvation < 0.05), "hungry got fed at the cap");
    }

    #[test]
    fn merchant_houses_stop_importing_into_a_capped_market_and_carry_grain_abroad() {
        let (mut w, a, b) = world();
        let id0 = w.tribes[0].id;
        w.activate(0);
        let h = guilds::form(&mut w, GuildKind::Merchant, a[1], &[a[2]]);
        w.activate(0);
        // Honest master won't smuggle.
        w.sim_mut(a[1]).traits.set(Trait::Ambition, 20.0);
        w.sim_mut(a[1]).traits.set(Trait::Generosity, 80.0);
        // Market 0 is in famine (free 1.8) but capped at 0.8; market 4 is uncapped at 1.2.
        w.prices.insert(0, trade::Prices { grain: 1.8, ..Default::default() });
        w.prices.insert(4, trade::Prices { grain: 1.2, ..Default::default() });
        set_cap(&mut w, id0, a[0], 0.8);
        // Importing into capped market 0 (from 4 to 0): sell price is capped at 0.8 < buy 1.2 -> unprofitable.
        let (buy_in, sell_in) = caravan_prices(&w, h as u32, 4, 0, 1.2, 1.8);
        assert!(sell_in < buy_in, "imports into capped market stop: buy={buy_in}, sell={sell_in}");
        // Exporting out of capped market 0 (from 0 to 4): buy near 0.8..0.92, sell at 1.2 -> profitable!
        let (buy_out, sell_out) = caravan_prices(&w, h as u32, 0, 4, 1.8, 1.2);
        assert!(sell_out > buy_out, "houses carry grain abroad: buy={buy_out}, sell={sell_out}");
        let (_, _, arrived) = caravan_grain(&mut w, h as u32, 0, 4, b[0], 5.0, 4.5, 1.8, 1.2);
        assert!(arrived > 0.0 && w.stats.pricefix.carried_abroad == 5.0);
    }

    #[test]
    fn politics_cheer_at_first_then_sour_on_empty_shelves_and_chiefs_are_slow_to_lift() {
        let (mut w, a, _) = world();
        let id = w.tribes[0].id;
        w.prices.insert(0, trade::Prices { grain: 2.0, ..Default::default() });
        // Hungry buyers cheer initially, seller resents.
        w.sim_mut(a[1]).store = 15.0;
        for &b in &a[2..] {
            w.sim_mut(b).starvation = 0.5;
            w.sim_mut(b).grievance = 0.4;
        }
        w.sim_mut(a[0]).traits.set(Trait::Generosity, 90.0);
        w.sim_mut(a[0]).traits.set(Trait::Ambition, 80.0);
        for m in 0..30 {
            w.month = m;
            month(&mut w);
            if w.price_caps.contains_key(&id) {
                break;
            }
        }
        assert!(w.price_caps.contains_key(&id), "chief decreed a cap");
        assert!(w.sim(a[1]).grievance > 0.0, "seller resented the decree");
        assert!(w.sim(a[2]).grievance < 0.4, "hungry liked the decree at first");
        assert!(w.chronicle.iter().any(|e| e.text.contains("decreed that nobody might sell grain for more than")));
        // Empty stalls sour the hungry.
        let before = w.sim(a[2]).grievance;
        if let Some(d) = w.price_caps.get_mut(&id) {
            d.short_buyers = 6;
            d.held_back = 10.0;
        }
        w.month += 1;
        month(&mut w);
        assert!(w.sim(a[2]).grievance > before, "empty shelves soured the hungry");
        assert!(w.price_caps.contains_key(&id), "chief does not lift it right away");
        // Even once dearth passes, it stays a while before being lifted.
        w.prices.insert(0, trade::Prices { grain: 0.7, ..Default::default() });
        for &b in &a[2..] {
            w.sim_mut(b).starvation = 0.0;
        }
        let start = w.month;
        let mut lifted_at = None;
        for step in 1..120 {
            w.month = start + step;
            month(&mut w);
            if !w.price_caps.contains_key(&id) {
                lifted_at = Some(step);
                break;
            }
        }
        let lifted_at = lifted_at.expect("eventually lifted");
        assert!(lifted_at >= 6, "chiefs are slow to lift it: lifted after {lifted_at} months");
        assert!(w.chronicle.iter().any(|e| e.text.contains("lifted the price cap on grain")));
    }

    /// The same two tribes before anyone knows coinage: no coin, and a little salt in every purse,
    /// which the first tribe's people expect others to take.
    fn uncoined() -> (World, Vec<SimId>) {
        let (mut w, a, b) = world();
        (w.cfg.coin_first, w.cfg.free_prices, w.cfg.real_prices, w.cfg.emergent_money, w.cfg.mining, w.cfg.estates) = (true, true, true, true, true, true);
        (w.cfg.terrain, w.cfg.fire, w.cfg.depletion) = (true, true, true);
        for &id in a.iter().chain(&b) {
            let s = w.sim_mut(id);
            (s.coin, s.knows) = (0.0, 0);
            s.purse.ore[crate::mining::Deposit::Salt as usize] = 4.0;
            money::tests::expects(&mut w, id, money::Kind::Salt, 1.0);
        }
        w.market_of.extend([(0, 0), (4, 4)]);
        (w, a)
    }

    fn salt(w: &World, of: &[SimId]) -> f32 {
        of.iter().map(|&x| money::holds(w.sim(x), money::Kind::Salt)).sum()
    }

    /// All the food in store and all that the hungry still lack: what is eaten comes off both.
    fn food_and_hunger(w: &World, of: &[SimId]) -> (f32, f32) {
        (of.iter().map(|&x| w.sim(x).store).sum(), of.iter().map(|&x| w.sim(x).starvation).sum())
    }

    #[test]
    fn without_coinage_chiefs_cap_grain_and_it_is_paid_for_in_what_people_take() {
        let (mut w, a) = uncoined();
        let id = w.tribes[0].id;
        assert!(money::on(&w) && !guilds::tribe_has_coinage(&w, &w.tribes[0]));
        money::tests::pays_in(&mut w, id, money::Kind::Salt);
        w.prices.insert(0, trade::Prices { grain: 1.8, ..Default::default() });
        for &b in &a[2..] {
            w.sim_mut(b).starvation = 0.6;
        }
        for m in 0..60 {
            w.month = m;
            month(&mut w);
            if w.price_caps.contains_key(&id) {
                break;
            }
        }
        assert!(cap(&w, 0).is_some(), "chief decreed a cap");
        assert_eq!((w.stats.pricefix.decrees, w.stats.pricefix.uncoined_decrees), (1, 1));
        let told = &w.chronicle.iter().find(|e| e.text.contains("decreed")).expect("chronicled").text;
        assert!(told.contains("months' worth of salt for a month's food") && !told.contains("coin"), "{told}");
        assert!(w.price_caps[&id].in_kind);

        set_cap(&mut w, id, a[0], 0.9);
        w.sim_mut(a[1]).store = 40.0;
        w.sim_mut(a[1]).traits.set(Trait::Generosity, 90.0);
        let (salt_before, (stored, hunger)) = (salt(&w, &a), food_and_hunger(&w, &a));
        w.activate(0);
        bread(&mut w);
        w.activate(0);
        let t = &w.stats.pricefix;
        assert!(t.legal_sold > 0.0 && t.buyers_legal > 0, "{t:?}");
        assert!(salt(&w, &[a[1]]) > 4.0, "the seller was paid in salt");
        assert!((salt(&w, &a) - salt_before).abs() < 1e-3, "salt conserved");
        let (stored_after, hunger_after) = food_and_hunger(&w, &a);
        assert!(((stored - stored_after) - (hunger - hunger_after)).abs() < 1e-3, "what left the store was eaten");
        assert!(a.iter().all(|&x| w.sim(x).coin == 0.0));
    }

    #[test]
    fn nobody_deals_on_the_sly_for_things_they_will_not_take() {
        let run = |wanted: f32| {
            let (mut w, a) = uncoined();
            let id = w.tribes[0].id;
            w.prices.insert(0, trade::Prices { grain: 2.0, ..Default::default() });
            set_cap(&mut w, id, a[0], 0.9);
            let seller = a[1];
            w.sim_mut(seller).store = 30.0;
            w.sim_mut(seller).traits.set(Trait::Ambition, 95.0);
            w.sim_mut(seller).traits.set(Trait::Generosity, 5.0);
            w.sim_mut(seller).traits.set(Trait::Loyalty, 10.0);
            money::tests::expects(&mut w, seller, money::Kind::Salt, wanted);
            let salt_before = salt(&w, &a);
            w.activate(0);
            let (mut eaten, mut left) = (0.0, 0.0);
            for _ in 0..8 {
                for &b in &a[2..] {
                    w.sim_mut(b).starvation = 0.8;
                }
                let (stored, hunger) = food_and_hunger(&w, &a);
                bread(&mut w);
                let (stored_after, hunger_after) = food_and_hunger(&w, &a);
                eaten += hunger - hunger_after;
                left += stored - stored_after;
            }
            w.activate(0);
            assert!((salt(&w, &a) - salt_before).abs() < 1e-3, "salt conserved");
            // Seized grain only goes to the chief's store.
            assert!((left - eaten).abs() < 1e-2, "what left the stores was eaten: {left} {eaten}");
            w.stats.pricefix.clone()
        };
        let t = run(1.0);
        assert!(t.sly_sold > 0.0 || t.caught > 0, "a greedy seller tries it: {t:?}");
        let t = run(0.0);
        assert_eq!((t.sly_sold, t.legal_sold, t.buyers_sly, t.caught), (0.0, 0.0, 0, 0), "{t:?}");
        assert_eq!(t.buyers_empty, 0, "they had nothing that was taken, so no stall failed them: {t:?}");
    }

    #[test]
    fn a_cap_decreed_in_kind_stays_so_whatever_a_coin_comes_to_buy() {
        let run = |coin: f32| {
            let (mut w, a) = uncoined();
            let id = w.tribes[0].id;
            w.price_caps.insert(id, Decree { by: a[0], cap: 0.9, cap_usual: 0.9, in_kind: true, ..decree() });
            w.prices.insert(0, trade::Prices { grain: 2.0, coin, ..Default::default() });
            w.sim_mut(a[1]).store = 40.0;
            w.sim_mut(a[1]).traits.set(Trait::Generosity, 90.0);
            for &b in &a[2..] {
                w.sim_mut(b).starvation = 0.6;
            }
            let (salt_before, store) = (salt(&w, &[a[1]]), w.sim(a[1]).store);
            w.activate(0);
            bread(&mut w);
            w.activate(0);
            let sold = store - w.sim(a[1]).store;
            assert!(sold > 0.5, "{sold}");
            (cap(&w, 0).expect("capped") * coin, (salt(&w, &[a[1]]) - salt_before) / sold)
        };
        let (cap_then, salt_then) = run(1.0);
        for coin in [5.0, 0.5] {
            let (cap_now, salt_now) = run(coin);
            assert!((cap_now - cap_then).abs() < 1e-4, "{cap_now} {cap_then}");
            assert!((salt_now - salt_then).abs() < 0.02 * salt_then, "{salt_now} {salt_then}");
        }
    }

    #[test]
    fn a_cap_is_lifted_after_the_hunger_is_over_though_it_still_holds_grain_down() {
        let (mut w, a, _) = world();
        let id = w.tribes[0].id;
        w.prices.insert(0, trade::Prices { grain: 2.0, ..Default::default() });
        set_cap(&mut w, id, a[0], 0.5);
        for m in 1..600 {
            w.month = m;
            month(&mut w);
            if !w.price_caps.contains_key(&id) {
                break;
            }
        }
        assert!(!w.price_caps.contains_key(&id) && w.stats.pricefix.lifted == 1);
    }

    #[test]
    fn wondering_who_would_have_been_served_at_a_bare_stall_offers_nobody_anything() {
        let run = |wanted: f32| {
            let (mut w, a) = uncoined();
            let id = w.tribes[0].id;
            w.prices.insert(0, trade::Prices { grain: 2.0, ..Default::default() });
            set_cap(&mut w, id, a[0], 0.9);
            // A seller with nothing to spare: the stall is bare.
            w.sim_mut(a[1]).store = 0.01;
            money::tests::expects(&mut w, a[1], money::Kind::Salt, wanted);
            for &b in &a[2..] {
                w.sim_mut(b).starvation = 0.8;
            }
            w.activate(0);
            bread(&mut w);
            w.activate(0);
            assert_eq!(money::tests::refusals(&w), 0, "nothing was offered");
            w.stats.pricefix.buyers_empty
        };
        assert!(run(1.0) > 0);
        assert_eq!(run(0.0), 0);
    }

    #[test]
    fn switched_off_draws_nothing_before_coinage_either() {
        let (mut w, a) = uncoined();
        w.cfg.price_fixing = false;
        w.prices.insert(0, trade::Prices { grain: 2.0, ..Default::default() });
        for &b in &a[2..] {
            w.sim_mut(b).starvation = 0.8;
        }
        let fresh = w.pricefix_rng.clone();
        for m in 0..24 {
            w.month = m;
            month(&mut w);
        }
        assert!(w.pricefix_rng == fresh && w.price_caps.is_empty());
        assert_eq!(w.stats.pricefix, Tally::default());
    }

    #[test]
    fn switched_off_draws_nothing_and_changes_nothing() {
        let (mut w, a, _) = world();
        w.cfg.price_fixing = false;
        w.prices.insert(0, trade::Prices { grain: 2.2, ..Default::default() });
        for &b in &a[1..] {
            w.sim_mut(b).starvation = 0.6;
        }
        let fresh = w.pricefix_rng.clone();
        for m in 0..24 {
            w.month = m;
            month(&mut w);
        }
        assert!(w.pricefix_rng == fresh, "zero draws when off");
        assert!(w.price_caps.is_empty());
        assert_eq!(w.stats.pricefix, Tally::default());
    }
}
