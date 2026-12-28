//! Slavers: guilds that live by buying people, hunting them, and selling them.
//!
//! Where custom holds with slavery and there is coin and a market, those who own
//! people, or are grasping enough to want to, put their money together. Their
//! master buys slaves from owners who need the money or have several, from gangs
//! and bandits (see `kidnap`), and sends the guild's people and a few hired
//! fighters to seize some from tribes that are no friends of theirs. They sell
//! them further off, to households, to innkeepers (see `vice`) and
//! to whoever pays best, and share what they made.
//!
//! Peoples who hold that nobody is above another don't let them in, and neither
//! does anyone whose customs have turned against slavery: the guild is broken up.
//! Those it hunted don't forget it.
//!
//! The people a guild has to sell are its master's slaves like any other: they
//! work and eat with them until they are sold, and may run or rise.
//!
//! Everything here draws from `World::vice_rng`.

use crate::banking::{self, Holder};
use crate::bondage;
use crate::bosses;
use crate::camp::{self, NO_CAMP};
use crate::crews;
use crate::crime;
use crate::guilds::{self, GuildKind};
use crate::intertribal;
use crate::life;
use crate::maths;
use crate::money;
use crate::nobility;
use crate::sim::{DeathCause, Sim, SimId};
use crate::social;
use crate::specialists;
use crate::trade;
use crate::urban;
use crate::vice;
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, Tribe, World, people, person};
use crate::worth;
use rand::Rng;

/// Monthly chance that those who could found a guild do, coin its master must have,
/// and most who join them at the start.
pub(crate) const FOUND: f64 = 0.04;
pub(crate) const CAPITAL: f32 = 1.0;
pub(crate) const PARTNERS: usize = 5;
/// How far custom must favour slavery for a guild to be founded, and to go on.
const LAWFUL: f32 = 0.45;
const OUTLAWED: f32 = 0.35;
/// Equality from which a people has no slavers.
const EQUALS: f32 = 0.3;
/// Coin below which a guild with nobody to sell gives up, and how often it does.
const BROKE: f32 = 0.5;
const GIVE_UP: f64 = 0.05;
/// Smaller informal rings that grow out of gangs, taverns, gaming houses or villages.
pub(crate) const MAX_RING: usize = 5;
const RING_STOCK: usize = 4;
const RING_HUNTERS: usize = 2;
const RING_HIRED: usize = 2;
const RING_REACH: usize = 4;
const RING_CAUGHT: usize = 2;
const RING_HUNT: f32 = 0.10;
const RING_SELLS: f64 = 0.45;
const RING_BROKE: f32 = 1.5;

/// What kind of circle a proto-slaving ring grew out of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Anchor {
    Gang,
    Tavern,
    Gaming,
    Market,
}
/// Most people they have to sell at a time.
const STOCK: usize = 6;
/// Monthly chance that they look for someone to buy, that an owner in need and one
/// with several sells, and what they pay next to the usual.
const BUYS: f64 = 0.5;
const IN_NEED: f64 = 0.5;
const HAS_SEVERAL: f64 = 0.08;
const WHOLESALE: f32 = 0.7;
/// Monthly chance that they go hunting with nobody left to sell, most hands they
/// hire for it, what each is paid, and fewest who go.
const HUNT: f32 = 0.08;
const HIRED: usize = 3;
const WAGE: f32 = 0.2;
const HUNTERS: usize = 3;
/// How far they go, how friendly a tribe may be, and most they bring back.
const REACH: usize = 6;
const NO_FRIENDS: f32 = 0.2;
const MOST_CAUGHT: usize = 2;
const TOO_OLD: u32 = 38 * 12;
/// Chance that one of those who are seen is killed, and how a hunt is taken.
const CUT_DOWN: f64 = 0.35;
const SOURED: f32 = 0.12;
const OUTRAGE: f32 = 0.6;
/// Monthly chance that they find a buyer for someone, what they ask next to the
/// usual, more from innkeepers, and the share of it that they divide.
const SELLS: f64 = 0.35;
const MARKUP: f32 = 1.2;
const HOUSE_PRICE: f32 = 1.4;
const DIVIDEND: f32 = 0.3;

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub bought: u32,
    /// Hunts, people brought back from them, and hunters killed.
    pub hunts: u32,
    pub caught: u32,
    pub lost: u32,
    /// People sold, to an innkeeper among them, and what for.
    pub sold: u32,
    pub to_taverns: u32,
    pub sales: f32,
    pub outlawed: u32,
    pub rings_formed: u32,
    pub upgraded: u32,
}

pub fn on(world: &World) -> bool {
    world.cfg.slavers && world.cfg.bondage && guilds::on(world)
}

/// Whether a people has nothing against owning others.
pub(crate) fn tolerated(world: &World, tribe: &Tribe) -> bool {
    if nobility::equality(world, tribe) >= EQUALS {
        return false;
    }
    if crate::unfree::on(world) {
        if tribe.customs[crate::culture::HEREDITARY] < 0.15 {
            return false;
        }
        if world.cfg.belief
            && world.faiths.get((tribe.faith as usize).wrapping_sub(1)).is_some_and(|f| f.tenets[crate::culture::HEREDITARY].is_some_and(|v| v <= 0.10))
        {
            return false;
        }
    }
    true
}

/// Whether custom holds with trading in people.
pub(crate) fn lawful(world: &World, tribe: &Tribe) -> bool {
    bondage::local_slaving(world, tribe) >= crate::unfree::slaver_lawful(world, LAWFUL) && tolerated(world, tribe)
}

/// Whether someone would go into the trade: they own people, or are grasping.
pub(crate) fn would_deal(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.coin > 0.0 && (s.holds > 0 || crime::greed(s) > 0.0) && !specialists::is_priest(s)
}

/// Whether someone would join or found a full slavers' guild under `unfree`.
pub(crate) fn would_deal_full(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    !specialists::is_priest(s)
        && (s.coin > 0.0 || guilds::purse(world, id) > 0.0 || s.holds > 0)
        && (s.holds > 0 || crime::greed(s) > 0.0 || vice::keeps_a_house(world, id) || bosses::gang_of(world, id).is_some())
}

/// Whether someone would take part in an informal slaving ring without needing coin.
pub(crate) fn would_deal_ring(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    !specialists::is_priest(s)
        && (s.holds > 0 || crime::greed(s) > 0.0 || vice::keeps_a_house(world, id) || bosses::gang_of(world, id).is_some())
        && crime::wealth(world, id) >= 1.0
}

/// Whether someone would join an existing slavers' guild or proto-ring.
pub(crate) fn would_join(world: &World, g: usize, id: SimId) -> bool {
    if !crate::unfree::on(world) {
        return would_deal(world, id);
    }
    let guild = &world.guilds[g];
    if !guild.ring {
        return would_deal_full(world, id);
    }
    let (master, s) = (guild.master, world.sim(id));
    would_deal_ring(world, id)
        || (!specialists::is_priest(s)
            && (crews::mates(world, master, id)
                || s.patron == Some(master)
                || (vice::keeps_a_house(world, master) && (s.thirst > 0.2 || s.habit > 0.2))))
}

/// Lets a gang, tavern/gaming house, or village/market circle form a proto-slaving ring.
pub(crate) fn try_found_ring(world: &mut World, cell: usize, there: &[SimId]) {
    if world.cfg.provisioned_bondage && (!trade::on(world) || !trade::is_market(world, cell)) {
        return;
    }
    let chiefs: Vec<SimId> = world.tribe.chief.into_iter().collect();
    // Dealers need the means to keep several people while waiting for buyers.
    let can_lead = |id: SimId| {
        world.sim(id).guild.is_none() && !specialists::is_priest(world.sim(id))
            && guilds::could_lead(world, GuildKind::Slaver, id, &chiefs) && bondage::room_for(world, id, 3)
    };
    let pick_order = |world: &World, a: SimId, b: SimId| crime::wealth(world, b).total_cmp(&crime::wealth(world, a)).then(a.cmp(&b));

    let gang_choice = || -> Option<(Anchor, SimId, Vec<SimId>)> {
        let mut bosses: Vec<SimId> = there.iter().copied().filter(|&id| can_lead(id) && bosses::gang_of(world, id).is_some()).collect();
        bosses.sort_by(|&a, &b| pick_order(world, a, b));
        for boss in bosses {
            let others: Vec<SimId> = there
                .iter()
                .copied()
                .filter(|&x| {
                    x != boss
                        && world.sim(x).guild.is_none()
                        && !specialists::is_priest(world.sim(x))
                        && (crews::mates(world, boss, x) || world.sim(x).patron == Some(boss) || would_deal_ring(world, x))
                })
                .collect();
            if !others.is_empty() {
                return Some((Anchor::Gang, boss, others));
            }
        }
        None
    };

    let house_choice = || -> Option<(Anchor, SimId, Vec<SimId>)> {
        let min_wealth = crate::unfree::slaver_ring_wealth(world);
        let mut keepers: Vec<(Anchor, SimId)> = there
            .iter()
            .copied()
            .filter_map(|id| {
                let s = world.sim(id);
                if !can_lead(id) || crime::wealth(world, id) < min_wealth {
                    return None;
                }
                let ok_motive = crime::greed(s) > 0.0 || s.holds > 0 || world.tabs.iter().any(|t| t.keeper == id);
                if !ok_motive {
                    return None;
                }
                if vice::keeps(world, id, vice::Trade::Tavern).is_some() {
                    Some((Anchor::Tavern, id))
                } else if vice::keeps(world, id, vice::Trade::Gaming).is_some() {
                    Some((Anchor::Gaming, id))
                } else {
                    None
                }
            })
            .collect();
        keepers.sort_by(|&(ka, a), &(kb, b)| (ka != Anchor::Tavern).cmp(&(kb != Anchor::Tavern)).then_with(|| pick_order(world, a, b)));
        for (anchor, keeper) in keepers {
            let others: Vec<SimId> = there
                .iter()
                .copied()
                .filter(|&x| {
                    let s = world.sim(x);
                    x != keeper
                        && s.guild.is_none()
                        && !specialists::is_priest(s)
                        && (would_deal_ring(world, x) || s.thirst > 0.2 || s.habit > 0.2 || s.patron == Some(keeper))
                })
                .collect();
            if !others.is_empty() {
                return Some((anchor, keeper, others));
            }
        }
        None
    };

    let market_choice = || -> Option<(Anchor, SimId, Vec<SimId>)> {
        if !trade::is_market(world, cell) && urban::tier(world, cell) < urban::Tier::Village {
            return None;
        }
        let min_wealth = crate::unfree::slaver_ring_wealth(world);
        let dealers: Vec<SimId> = there.iter().copied().filter(|&id| world.sim(id).guild.is_none() && would_deal_ring(world, id)).collect();
        if dealers.len() < 2 {
            return None;
        }
        let mut leads: Vec<SimId> = dealers.iter().copied().filter(|&id| can_lead(id) && crime::wealth(world, id) >= min_wealth).collect();
        leads.sort_by(|&a, &b| pick_order(world, a, b));
        let master = *leads.first()?;
        let others: Vec<SimId> = dealers.into_iter().filter(|&id| id != master).collect();
        (!others.is_empty()).then_some((Anchor::Market, master, others))
    };

    let Some((anchor, master, mut others)) = gang_choice().or_else(house_choice).or_else(market_choice) else {
        return;
    };
    if !world.vice_rng.gen_bool(crate::unfree::slaver_ring_found(world)) {
        return;
    }
    others.sort_by(|&a, &b| {
        let rank = |x: SimId| crews::mates(world, master, x) || world.sim(x).patron == Some(master);
        rank(b).cmp(&rank(a)).then_with(|| pick_order(world, a, b))
    });
    others.truncate(MAX_RING - 1);
    let g = guilds::form_ring(world, master, &others, anchor);
    for id in std::iter::once(master).chain(others) {
        guilds::put_in(world, g, id);
    }
}

/// Promotes a proto-ring to a full slavers' guild once coinage, a market, size and capital are met.
fn maybe_upgrade(world: &mut World, g: usize, a: usize) {
    if !guilds::tribe_has_coinage(world, &world.tribes[a]) || !trade::is_market(world, world.guilds[g].cell) || world.guilds[g].members.len() < 3 {
        return;
    }
    let cap = crate::unfree::slaver_capital(world, CAPITAL);
    if world.guilds[g].coffer < cap {
        let potential: f32 = world.guilds[g].coffer + world.guilds[g].members.iter().map(|&m| guilds::STAKE * world.sim(m).coin).sum::<f32>();
        if potential >= cap {
            for m in world.guilds[g].members.clone() {
                guilds::put_in(world, g, m);
            }
        }
    }
    if world.guilds[g].coffer >= cap {
        world.guilds[g].ring = false;
        world.stats.slavers.upgraded += 1;
        let (tribe, master) = (world.tribes[a].id, world.guilds[g].master);
        world.chronicle(ChronicleKind::Leadership, 2, tribe, format!("The slaving ring of {} among the {} grew into a guild of slavers", person(master), people(tribe)));
    }
}

/// Whether someone is the master of a guild of slavers.
pub fn deals(world: &World, id: SimId) -> bool {
    on(world) && guilds::led_by(world, id).is_some_and(|g| world.guilds[g].kind == GuildKind::Slaver)
}

/// A month of the trade, with every tribe in its place.
pub fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    for g in 0..world.guilds.len() {
        if world.guilds[g].ended.is_some() || world.guilds[g].kind != GuildKind::Slaver {
            continue;
        }
        let Some(a) = world.tribe_index(world.guilds[g].tribe).filter(|&a| world.tribes[a].members.contains(&world.guilds[g].master)) else { continue };
        let master = world.guilds[g].master;
        if bondage::slaving(&world.tribes[a].customs) < crate::unfree::slaver_outlawed(world, OUTLAWED) || !tolerated(world, &world.tribes[a]) {
            world.stats.slavers.outlawed += 1;
            let tribe = world.tribes[a].id;
            let text = if world.guilds[g].ring {
                format!("The {} would have no more slavers, and broke up the slaving ring of {}", people(tribe), person(master))
            } else {
                format!("The {} would have no more slavers, and drove the guild of {} out of the trade", people(tribe), person(master))
            };
            world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
            guilds::disband(world, g);
            continue;
        }
        if world.guilds[g].ring {
            maybe_upgrade(world, g, a);
        }
        let ring = world.guilds[g].ring;
        sell(world, g, a, ring);
        let stock_cap = if ring { RING_STOCK } else { crate::unfree::slaver_stock(world, STOCK) };
        if stock(world, master).len() < stock_cap {
            buy(world, g, a, ring);
            hunt(world, g, a, ring);
        }
        let broke = if ring { world.guilds[g].coffer + crime::wealth(world, master) < RING_BROKE } else { world.guilds[g].coffer < BROKE };
        if broke && stock(world, master).is_empty() && world.vice_rng.gen_bool(GIVE_UP) {
            guilds::disband(world, g);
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

/// The people a master has to sell.
fn stock(world: &World, master: SimId) -> Vec<SimId> {
    bondage::held_by(world, master).filter(|&id| bondage::for_sale(world, id) && world.sim(id).concubine_of.is_none() && !bondage::has_young(world, id)).collect()
}

/// Tribe `a`, and those next to it that aren't enemies.
fn partners(world: &World, a: usize) -> Vec<usize> {
    let us = world.tribes[a].id;
    let near = intertribal::neighbours_of(world, a).into_iter().filter(|&b| world.tribes[b].outcast.is_none() && world.relation(us, world.tribes[b].id) >= 0.0);
    std::iter::once(a).chain(near).collect()
}

/// They buy someone from an owner who has several, or needs what they pay.
fn buy(world: &mut World, g: usize, a: usize, ring: bool) {
    let master = world.guilds[g].master;
    if !world.vice_rng.gen_bool(BUYS) {
        return;
    }
    for t in partners(world, a) {
        let here: Vec<SimId> = world.bound.iter().copied().filter(|&id| world.sim(id).tribe == world.tribes[t].id).collect();
        for id in here {
            let Some(holder) = world.sim(id).bond.map(|b| b.holder) else { continue };
            let food_price = WHOLESALE * bondage::fetches(world, id, holder);
            let price_coin = food_price / if worth::on(world) { worth::going(world, holder).1 } else { 1.0 };
            let base_ok = holder != master
                && bondage::for_sale(world, id)
                && bondage::could_hold(world, holder)
                && world.tribes[t].members.contains(&holder)
                && world.tribes[t].members.contains(&id)
                && world.sim(id).concubine_of.is_none()
                && !world.sim(id).sells_company
                && !bondage::has_young(world, id)
                && !deals(world, holder);
            if !base_ok || !bondage::room_for(world, master, 1) {
                continue;
            }
            let coin_ok = price_coin <= world.guilds[g].coffer;
            let non_coin_ok = !coin_ok
                && (ring || crate::unfree::on(world))
                && bondage::could_buy(world, master, food_price)
                && world.sim(master).store + guilds::purse(world, master) >= food_price + 2.0;
            if !coin_ok && !non_coin_ok {
                continue;
            }
            let several = bondage::held_by(world, holder).count() >= 2;
            let chance = if bondage::in_need(world, holder) { IN_NEED } else if several { HAS_SEVERAL } else { 0.0 };
            // Always draw on vice_rng even when chance is 0.0 to preserve --no-unfree parity in rand 0.8.8.
            if !world.vice_rng.gen_bool(chance) {
                continue;
            }
            if !coin_ok && !bondage::agrees(world, master, holder, food_price) {
                continue;
            }
            if coin_ok {
                banking::move_marks(world, Holder::House(g), Holder::Person(holder), price_coin, None);
                world.guilds[g].coffer -= price_coin;
                world.sim_mut(holder).coin += price_coin;
                world.stats.guilds.coin_traded += price_coin;
            } else {
                bondage::settle_price(world, master, holder, food_price);
            }
            bondage::pass_to(world, id, t, a, master);
            world.stats.slavers.bought += 1;
            world.guilds[g].deals += 1;
            return;
        }
    }
}

fn fit(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.alive && s.is_adult() && !s.is_bound(world.month) && specialists::goes_to_war(s)
}

/// The guild's people and some hired hands go to seize people from those who are
/// no friends of theirs.
fn hunt(world: &mut World, g: usize, a: usize, ring: bool) {
    let (master, us) = (world.guilds[g].master, world.tribes[a].id);
    let max_stock = if ring { RING_STOCK } else { crate::unfree::slaver_stock(world, STOCK) };
    let hunt_rate = if ring { RING_HUNT } else { crate::unfree::slaver_hunt(world, HUNT) };
    let max_hired = if ring { RING_HIRED } else { crate::unfree::slaver_hired(world, HIRED) };
    let min_hunters = if ring { RING_HUNTERS } else { HUNTERS };
    let reach = if ring { RING_REACH } else { REACH };
    let most_caught = if ring { RING_CAUGHT } else { crate::unfree::slaver_caught(world, MOST_CAUGHT) };
    let want = hunt_rate * bondage::local_slaving(world, &world.tribes[a]) * (1.0 - stock(world, master).len() as f32 / max_stock as f32);
    let from = world.sim(master).camp;
    if crate::living::is(world, master) || from == NO_CAMP || !bondage::room_for(world, master, 1) || !world.vice_rng.gen_bool(want.clamp(0.0, 1.0) as f64) {
        return;
    }
    let comes = |x| !crate::living::is(world, x) && fit(world, x);
    let mut party: Vec<SimId> = world.guilds[g].members.iter().copied().filter(|&m| comes(m) && camp::within_reach(world, master, m)).collect();
    let mut slots = max_hired;
    if ring && let Some(c) = bosses::gang_of(world, master) {
        let mut mates: Vec<SimId> = world.crews[c].members.iter().copied().filter(|&x| world.sim(x).tribe == us && comes(x) && !party.contains(&x) && camp::within_reach(world, master, x)).collect();
        mates.sort_by(|&x, &y| world.sim(y).combat_power(world).total_cmp(&world.sim(x).combat_power(world)).then(x.cmp(&y)));
        let added: Vec<SimId> = mates.into_iter().take(slots).collect();
        slots -= added.len();
        party.extend(added);
    }
    let could = |&x: &SimId| comes(x) && !party.contains(&x) && world.sim(x).guild.is_none() && (specialists::is_fighter(world.sim(x)) | (crime::greed(world.sim(x)) > 0.0)) && camp::within_reach(world, master, x);
    let mut hands: Vec<SimId> = world.tribes[a].members.iter().copied().filter(could).collect();
    hands.sort_by(|&x, &y| world.sim(y).combat_power(world).total_cmp(&world.sim(x).combat_power(world)).then(x.cmp(&y)));
    for x in hands.into_iter().take(slots) {
        if world.guilds[g].coffer >= WAGE {
            banking::move_marks(world, Holder::House(g), Holder::Person(x), WAGE, None);
            world.guilds[g].coffer -= WAGE;
            world.sim_mut(x).coin += WAGE;
            party.push(x);
        } else if ring && world.sim(master).store >= WAGE + 3.0 {
            world.sim_mut(master).store -= WAGE;
            crate::household::put(world, x, WAGE);
            party.push(x);
        } else {
            break;
        }
    }
    if party.len() < min_hunters {
        return;
    }
    // Bands of outcasts are nobody's friends.
    let prey = |t: usize| {
        let tribe = &world.tribes[t];
        t != a && !tribe.members.is_empty() && (tribe.outcast.is_some() || world.relation(us, tribe.id) < NO_FRIENDS && !trade::bound_by_tribute(world, us, tribe.id))
    };
    let mut marks: Vec<(usize, SimId)> = Vec::new();
    for t in (0..world.tribes.len()).filter(|&t| prey(t)) {
        let open = |&x: &SimId| {
            let s = world.sim(x);
            s.alive && s.is_adult() && s.age < TOO_OLD && s.camp != NO_CAMP && s.bond.is_none() && s.carrying.is_none() && world.tribes[t].chief != Some(x) && camp::distance(world, from, s.camp) <= reach
        };
        marks.extend(world.tribes[t].members.iter().copied().filter(open).map(|x| (t, x)));
    }
    if marks.is_empty() {
        return;
    }
    world.stats.slavers.hunts += 1;
    let (t, first) = marks[maths::pick(&mut world.vice_rng, marks.len())];
    let (them, at) = (world.tribes[t].id, world.sim(first).camp);
    world.shift_relation(us, them, -SOURED);
    let seen = crime::SEEN_BASE + crime::SEEN_COHESION * world.tribes[t].cohesion + 0.3 * world.land.watch[at];
    if world.vice_rng.gen_bool(seen.clamp(0.0, 1.0) as f64) {
        if world.vice_rng.gen_bool(CUT_DOWN) {
            let man = party[maths::pick(&mut world.vice_rng, party.len())];
            let guard = world.tribes[t].members.iter().copied().filter(|&m| fit(world, m)).min_by_key(|&m| (camp::steps_to(world, m, at), m));
            world.stats.slavers.lost += 1;
            world.kill_by(man, DeathCause::Raid, guard, Some(format!("when they came hunting for slaves among the {}", people(them))));
        }
        return;
    }
    // Whoever was at the same camp goes with them.
    let mut there: Vec<SimId> = marks.iter().filter(|m| m.0 == t && m.1 != first && world.sim(m.1).camp == at).map(|m| m.1).collect();
    let mut caught = vec![first];
    while caught.len() < most_caught.min(party.len() / 2) && !there.is_empty() {
        caught.push(there.swap_remove(maths::pick(&mut world.vice_rng, there.len())));
    }
    if world.cfg.provisioned_bondage {
        while !caught.is_empty() && !bondage::room_for(world, master, caught.len()) {
            caught.pop();
        }
        if caught.is_empty() {
            return;
        }
    }
    let mut taken = Vec::new();
    for &id in &caught {
        let kin: Vec<SimId> = social::kin_of(world, id).into_iter().filter(|k| !caught.contains(k)).collect();
        if !bondage::capture(world, t, a, id, master) {
            continue;
        }
        taken.push(id);
        for k in kin {
            let hurt = OUTRAGE * social::kin_bias(world.sim(k));
            violence::resent(world, k, master, hurt, Cause::Carried(id));
        }
    }
    if taken.is_empty() {
        return;
    }
    world.stats.slavers.caught += taken.len() as u32;
    let who = if let [one] = taken[..] { person(one) } else { format!("{} people", taken.len()) };
    let text = if ring {
        format!("Slavers from the ring of {} of the {} carried off {who} of the {}", person(master), people(us), people(them))
    } else {
        format!("Slavers under {} of the {} carried off {who} of the {}", person(master), people(us), people(them))
    };
    world.chronicle(ChronicleKind::War, 1, them, text);
}

/// They sell those they have, to whoever pays best in reach, but never back to
/// their own people.
fn sell(world: &mut World, g: usize, a: usize, ring: bool) {
    let master = world.guilds[g].master;
    let rate = if ring { RING_SELLS } else { crate::unfree::slaver_sells(world, SELLS) };
    for id in stock(world, master) {
        if !world.vice_rng.gen_bool(rate) {
            continue;
        }
        let usual = bondage::going_rate(world, id);
        let home = world.sim(id).captured_from.map(|x| x.1);
        let mut best: Option<((bool, f32), usize, SimId)> = None;
        let mut reach = partners(world, a);
        for b in reach.clone() {
            reach.extend(partners(world, b));
        }
        reach.sort_unstable();
        reach.dedup();
        for b in reach.into_iter().filter(|&b| Some(world.tribes[b].id) != home) {
            for &m in world.tribes[b].members.iter().filter(|&&m| m != master) {
                let house = vice::of_age(world.sim(id)) && vice::keeps_brothel(world, m);
                let price = usual * if house { HOUSE_PRICE } else { MARKUP };
                let kin = |s: &Sim| bondage::family(world, id, s.id);
                if world.sim(m).alive && bondage::could_buy(world, m, price) && !deals(world, m) && !kin(world.sim(m)) && (house || tolerated(world, &world.tribes[b])) {
                    let score = (house, crime::wealth(world, m));
                    if best.as_ref().is_none_or(|(x, ..)| score > *x) {
                        best = Some((score, b, m));
                    }
                }
            }
        }
        let Some(((house, _), b, buyer)) = best else { continue };
        let price = usual * if house { HOUSE_PRICE } else { MARKUP };
        if !bondage::agrees(world, buyer, master, price) {
            continue;
        }
        let (food, coin) = bondage::settle_price(world, buyer, master, price);
        // What came in coin is the guild's, and whoever holds the food keeps it, and anything else they took.
        let coin = money::in_coins(world, coin);
        banking::move_marks(world, Holder::Person(master), Holder::House(g), coin, None);
        world.sim_mut(master).coin -= coin;
        world.guilds[g].coffer += coin;
        bondage::pass_to(world, id, a, b, buyer);
        let share = DIVIDEND * coin / world.guilds[g].members.len().max(1) as f32;
        for m in world.guilds[g].members.clone() {
            banking::move_marks(world, Holder::House(g), Holder::Person(m), share, None);
            world.guilds[g].coffer -= share;
            world.sim_mut(m).coin += share;
        }
        if ring && food > 0.0 {
            let others: Vec<SimId> = world.guilds[g].members.iter().copied().filter(|&m| m != master && world.sim(m).alive).collect();
            if !others.is_empty() {
                let pot = (DIVIDEND * food).min(world.sim(master).store.max(0.0));
                if pot > 0.0 {
                    let each = pot / others.len() as f32;
                    world.sim_mut(master).store -= pot;
                    for m in others {
                        crate::household::put(world, m, each);
                    }
                }
            }
        }
        let guild = &mut world.guilds[g];
        guild.deals += 1;
        guild.profit += price;
        let tally = &mut world.stats.slavers;
        tally.sold += 1;
        tally.to_taverns += house as u32;
        tally.sales += price;
        if house {
            let text = format!("{}, a slaver, sold {} to {}, who kept a tavern", person(master), person(id), person(buyer));
            world.chronicle(ChronicleKind::Blood, 1, world.tribes[b].id, text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::culture;
    use crate::vice::{House, Trade};

    /// Two tribes of ten who hold with slavery, four steps apart. The first of tribe 0
    /// is master of a guild of five with this much coin, and has nobody to sell.
    fn world(seed: u64, coin: f32) -> (World, Vec<SimId>, Vec<SimId>) {
        let (mut w, a, b) = guilds::tests::world(10);
        w.cfg.disease = false;
        w.vice_rng = rand::SeedableRng::seed_from_u64(seed);
        for t in &mut w.tribes {
            t.cohesion = 0.0;
            for c in [culture::HARSHNESS, culture::HEREDITARY, culture::HIERARCHY, culture::FEROCITY] {
                t.customs[c] = 0.9;
            }
        }
        for &id in a.iter().chain(&b) {
            let s = w.sim_mut(id);
            (s.mother, s.father, s.children, s.carrying, s.sits_out) = (None, None, Vec::new(), None, false);
            s.sex = crate::sim::Sex::Male;
        }
        w.activate(0);
        let g = guilds::form(&mut w, GuildKind::Slaver, a[0], &a[1..5]);
        w.activate(0);
        w.guilds[g].coffer = coin;
        assert!(g == 0 && deals(&w, a[0]) && lawful(&w, &w.tribes[0]));
        (w, a, b)
    }

    fn bound_to(w: &World, holder: SimId) -> usize {
        bondage::held_by(w, holder).count()
    }

    #[test]
    fn whoever_is_played_does_not_send_a_hunting_party() {
        let (mut w, a, _) = world(1, 5.0);
        crate::living::act(&mut w, crate::god::Act::Live(Some(a[0]))).unwrap();
        let before = w.vice_rng.get_word_pos();
        hunt(&mut w, 0, 0, false);
        assert_eq!(w.vice_rng.get_word_pos(), before);
    }

    #[test]
    fn they_hunt_people_who_are_no_friends_of_theirs() {
        let mut caught = 0;
        for seed in 0..100 {
            let (mut w, a, b) = world(seed, 5.0);
            for _ in 0..20 {
                hunt(&mut w, 0, 0, false);
            }
            let t = w.stats.slavers.clone();
            caught += t.caught;
            assert_eq!(bound_to(&w, a[0]), t.caught as usize);
            assert!(b.iter().all(|&x| w.sim(x).bond.is_none() || w.tribes[0].members.contains(&x)));
            assert!(a.iter().all(|&x| w.sim(x).bond.is_none()), "not their own");
        }
        assert!(caught > 20, "{caught}");
        // Friends are left alone.
        let (mut w, a, _) = world(1, 5.0);
        let (us, them) = (w.tribes[0].id, w.tribes[1].id);
        w.shift_relation(us, them, 1.0);
        (0..200).for_each(|_| hunt(&mut w, 0, 0, false));
        assert!(w.stats.slavers.hunts == 0 && bound_to(&w, a[0]) == 0);
    }

    #[test]
    fn they_buy_from_owners_in_need_and_sell_dearer() {
        let (mut w, a, b) = world(3, 20.0);
        let (slave, owner, rich) = (b[0], a[6], a[7]);
        bondage::capture(&mut w, 1, 0, slave, owner);
        w.sim_mut(slave).tribe = w.tribes[0].id;
        w.sim_mut(owner).starvation = 0.5;
        (0..50).for_each(|_| buy(&mut w, 0, 0, false));
        assert_eq!((w.sim(slave).bond.map(|b| b.holder), w.stats.slavers.bought), (Some(a[0]), 1));
        let cost = 20.0 - w.guilds[0].coffer;
        assert!(cost > 0.0 && (w.sim(owner).coin - cost).abs() < 1e-4);
        w.sim_mut(owner).starvation = 0.0;
        // Among their own people somebody richer would pay for them, only to set them free.
        w.sim_mut(b[1]).store = 90.0;
        w.sim_mut(rich).store = 40.0;
        (0..50).for_each(|_| sell(&mut w, 0, 0, false));
        assert_eq!(w.sim(slave).bond.map(|b| b.holder), Some(rich));
        assert!(w.stats.slavers.sold == 1 && w.stats.slavers.sales > cost);
    }

    #[test]
    fn innkeepers_pay_more() {
        let coins = crate::tech::with(&[crate::tech::Tech::Coinage]);
        let (mut w, a, b) = world(4, 5.0);
        let (slave, keeper, rich) = (b[0], a[6], a[7]);
        bondage::capture(&mut w, 1, 0, slave, a[0]);
        (w.sim_mut(keeper).store, w.sim_mut(rich).store) = (30.0, 60.0);
        w.sim_mut(a[5]).knows |= coins;
        w.sim_mut(slave).age = 25 * 12;
        w.houses.push(House { trade: Trade::Tavern, keeper, tribe: w.tribes[0].id, cell: 0, opened: 0, closed: None, takings: 0.0, last: 0 });
        (0..50).for_each(|_| sell(&mut w, 0, 0, false));
        assert!(w.sim(slave).bond.map(|b| b.holder) == Some(keeper) && w.stats.slavers.to_taverns == 1);
        // Where they don't know what a coin is, a tavern only sells beer.
        let (mut w, a, b) = world(4, 5.0);
        bondage::capture(&mut w, 1, 0, b[0], a[0]);
        (w.sim_mut(a[6]).store, w.sim_mut(b[0]).age) = (30.0, 25 * 12);
        a.iter().for_each(|&x| w.sim_mut(x).knows = 0);
        w.houses.push(House { trade: Trade::Tavern, keeper: a[6], tribe: w.tribes[0].id, cell: 0, opened: 0, closed: None, takings: 0.0, last: 0 });
        (0..50).for_each(|_| sell(&mut w, 0, 0, false));
        assert_eq!(w.stats.slavers.to_taverns, 0);
        // And nobody under age goes to one.
        let (mut w, a, b) = world(4, 5.0);
        bondage::capture(&mut w, 1, 0, b[0], a[0]);
        (w.sim_mut(a[6]).store, w.sim_mut(b[0]).age) = (30.0, 17 * 12);
        w.sim_mut(a[5]).knows |= coins;
        w.houses.push(House { trade: Trade::Tavern, keeper: a[6], tribe: w.tribes[0].id, cell: 0, opened: 0, closed: None, takings: 0.0, last: 0 });
        (0..50).for_each(|_| sell(&mut w, 0, 0, false));
        assert_eq!(w.stats.slavers.to_taverns, 0);
    }

    #[test]
    fn a_people_that_turns_against_slavery_drives_them_out() {
        let (mut w, _, _) = world(5, 20.0);
        for c in [culture::HARSHNESS, culture::HEREDITARY, culture::HIERARCHY, culture::FEROCITY] {
            w.tribes[0].customs[c] = 0.05;
        }
        month(&mut w);
        assert!(w.guilds[0].ended.is_some() && w.stats.slavers.outlawed == 1);
    }

    fn unfree_world(seed: u64) -> (World, Vec<SimId>, Vec<SimId>) {
        let (mut w, a, b) = guilds::tests::world(10);
        w.cfg.unfree = true;
        w.cfg.disease = false;
        w.vice_rng = rand::SeedableRng::seed_from_u64(seed);
        for t in &mut w.tribes {
            t.cohesion = 0.0;
            for c in [culture::HARSHNESS, culture::HEREDITARY, culture::HIERARCHY, culture::FEROCITY] {
                t.customs[c] = 0.9;
            }
        }
        for &id in a.iter().chain(&b) {
            let s = w.sim_mut(id);
            (s.mother, s.father, s.children, s.carrying, s.sits_out, s.coin, s.knows) = (None, None, Vec::new(), None, false, 0.0, 0);
            s.sex = crate::sim::Sex::Male;
        }
        w.tribes[0].chief = None;
        w.tribes[1].chief = None;
        (w, a, b)
    }

    #[test]
    fn a_tavern_ring_needs_a_market_when_provisions_matter() {
        use rand::RngCore;

        let (mut w, a, _) = unfree_world(11);
        w.cfg.provisioned_bondage = true;
        w.cfg.trade = true;
        w.cfg.urbanisation = true;
        let (keeper, regular) = (a[0], a[1]);
        let cell = w.sim(keeper).camp;
        let s = w.sim_mut(keeper);
        s.store = 40.0;
        s.traits.set(crate::genes::Trait::Ambition, 90.0);
        s.traits.set(crate::genes::Trait::Generosity, 10.0);
        w.sim_mut(regular).thirst = 0.6;
        w.houses.push(House { trade: Trade::Tavern, keeper, tribe: w.tribes[0].id, cell, opened: 0, closed: None, takings: 0.0, last: 0 });
        w.activate(0);
        w.land.tier[cell] = urban::Tier::Camp;
        w.land.road[cell] = 0.0;
        let mut rng = w.vice_rng.clone();
        let there = [keeper, regular];
        try_found_ring(&mut w, cell, &there);
        assert!(w.guilds.is_empty());
        assert_eq!(w.vice_rng.next_u64(), rng.next_u64());
        w.land.tier[cell] = urban::Tier::Village;
        try_found_ring(&mut w, cell, &there);
        assert!(w.guilds.is_empty());
        assert_eq!(w.vice_rng.next_u64(), rng.next_u64());
        w.sim_mut(keeper).grain = 6.0;
        for _ in 0..80 {
            try_found_ring(&mut w, cell, &there);
            if !w.guilds.is_empty() {
                break;
            }
        }
        assert_eq!(w.stats.slavers.rings_formed, 1);
    }

    #[test]
    fn tavern_ring_forms_without_coinage_hunts_buys_and_sells_conserving_food() {
        let (mut w, a, b) = unfree_world(11);
        let (keeper, reg, seller, buyer) = (a[0], a[1], a[2], a[3]);
        w.sim_mut(keeper).store = 40.0;
        w.sim_mut(keeper).traits.set(crate::genes::Trait::Ambition, 90.0);
        w.sim_mut(keeper).traits.set(crate::genes::Trait::Generosity, 10.0);
        w.sim_mut(reg).thirst = 0.6;
        w.sim_mut(reg).store = 2.0;
        w.houses.push(House { trade: Trade::Tavern, keeper, tribe: w.tribes[0].id, cell: 0, opened: 0, closed: None, takings: 0.0, last: 0 });
        let there = vec![keeper, reg];
        w.activate(0);
        for _ in 0..80 {
            if w.guilds.is_empty() {
                try_found_ring(&mut w, 0, &there);
            }
        }
        assert_eq!((w.guilds.len(), w.stats.slavers.rings_formed, w.stats.guilds.slaver_formed), (1, 1, 1));
        assert!(w.guilds[0].ring && w.guilds[0].master == keeper && w.guilds[0].members.contains(&reg));
        assert!(w.chronicle.iter().any(|e| e.text.contains("who kept a tavern") && e.text.contains("began dealing in slaves")));
        // Survives upkeep and stays informal politically.
        assert!(guilds::voices(&w).is_empty() && (guilds::exposed(&w, keeper) - 1.0).abs() < 1e-6);
        w.activate(0);
        guilds::upkeep(&mut w);
        assert!(w.guilds[0].ended.is_none());

        // Food-only buy and sell conserve total food and pay food dividend to the regular.
        bondage::capture(&mut w, 1, 0, b[0], seller);
        w.sim_mut(b[0]).tribe = w.tribes[0].id;
        w.sim_mut(seller).starvation = 0.5;
        w.sim_mut(buyer).store = 40.0;
        let total_food = |w: &World| w.sims.iter().map(|s| s.store + s.grain).sum::<f32>();
        let before = total_food(&w);
        for _ in 0..50 {
            if w.stats.slavers.bought == 0 {
                buy(&mut w, 0, 0, true);
            }
        }
        assert_eq!(w.stats.slavers.bought, 1);
        assert_eq!(w.sim(b[0]).bond.map(|x| x.holder), Some(keeper));
        assert!((total_food(&w) - before).abs() < 1e-3);
        w.sim_mut(seller).starvation = 0.0;
        let reg_before = w.sim(reg).store;
        for _ in 0..50 {
            if w.stats.slavers.sold == 0 {
                sell(&mut w, 0, 0, true);
            }
        }
        assert_eq!(w.stats.slavers.sold, 1);
        assert!(w.sim(reg).store > reg_before, "regular received food dividend");
        assert!((total_food(&w) - before).abs() < 1e-3);

        // Ring can also hunt with two people and no coin.
        let mut caught = 0;
        for seed in 0..60 {
            let (mut hw, ha, _) = unfree_world(seed);
            hw.sim_mut(ha[0]).store = 40.0;
            hw.sim_mut(ha[1]).store = 2.0;
            hw.activate(0);
            guilds::form_ring(&mut hw, ha[0], &[ha[1]], Anchor::Tavern);
            hw.activate(0);
            for _ in 0..20 {
                hunt(&mut hw, 0, 0, true);
            }
            caught += hw.stats.slavers.caught;
        }
        assert!(caught > 10, "{caught}");
    }

    #[test]
    fn gang_ring_forms_and_hunts_with_gang_mates() {
        let (mut w, a, _) = unfree_world(17);
        let (boss, mate) = (a[0], a[1]);
        w.sim_mut(boss).store = 10.0;
        w.sim_mut(mate).patron = Some(boss);
        bosses::enlist(&mut w, boss, &[mate], 0.0);
        assert!(crate::warbands::in_gang(&w, boss) && crate::warbands::in_gang(&w, mate));
        let there = vec![boss, mate];
        w.activate(0);
        for _ in 0..80 {
            if w.guilds.is_empty() {
                try_found_ring(&mut w, 0, &there);
            }
        }
        assert_eq!(w.guilds.len(), 1);
        assert!(w.guilds[0].ring && w.guilds[0].master == boss && w.guilds[0].members.contains(&mate));
        assert!(w.chronicle.iter().any(|e| e.text.contains("and their gang began dealing in slaves")));
        w.activate(0);
        guilds::upkeep(&mut w);
        assert!(w.guilds[0].ended.is_none() && w.guilds[0].members.len() == 2);

        // Gang mates join hunts without needing coin wages or guild membership.
        let mut caught = 0;
        for seed in 0..60 {
            let (mut hw, ha, _) = unfree_world(seed);
            hw.sim_mut(ha[0]).store = 10.0;
            hw.sim_mut(ha[1]).patron = Some(ha[0]);
            bosses::enlist(&mut hw, ha[0], &[ha[1]], 0.0);
            hw.activate(0);
            guilds::form_ring(&mut hw, ha[0], &[ha[2]], Anchor::Gang);
            hw.activate(0);
            hw.sim_mut(ha[2]).sits_out = true; // Force gang mate ha[1] to supply the second hunter.
            for _ in 0..25 {
                hunt(&mut hw, 0, 0, true);
            }
            caught += hw.stats.slavers.caught;
        }
        assert!(caught > 10, "{caught}");
    }

    #[test]
    fn proto_ring_graduates_into_slavers_guild_when_coin_and_market_arrive() {
        let (mut w, a, _) = unfree_world(23);
        let coins = crate::tech::with(&[crate::tech::Tech::Coinage]);
        for &id in &a[..3] {
            w.sim_mut(id).knows |= coins;
            w.sim_mut(id).coin = 1.0;
        }
        w.markets.push(trade::Market { cell: 0, tribe: w.tribes[0].id, people: 6, deals: 0, food: 0.0 });
        w.activate(0);
        let g = guilds::form_ring(&mut w, a[0], &a[1..3], Anchor::Tavern);
        w.activate(0);
        assert!(w.guilds[g].ring);
        month(&mut w);
        assert!(!w.guilds[g].ring && w.stats.slavers.upgraded == 1);
        assert!(w.chronicle.iter().any(|e| e.text.contains("grew into a guild of slavers")));
    }

    #[test]
    fn egalitarian_people_still_outlaw_proto_rings() {
        let (mut w, a, _) = unfree_world(29);
        for c in [culture::HARSHNESS, culture::HEREDITARY, culture::HIERARCHY, culture::FEROCITY] {
            w.tribes[0].customs[c] = 0.05;
        }
        w.activate(0);
        let g = guilds::form_ring(&mut w, a[0], &a[1..2], Anchor::Tavern);
        w.activate(0);
        month(&mut w);
        assert!(w.guilds[g].ended.is_some() && w.stats.slavers.outlawed == 1);
        assert!(w.chronicle.iter().any(|e| e.text.contains("broke up the slaving ring")));
    }

    #[test]
    fn abolitionist_custom_or_liberation_faith_refuses_slavers() {
        // High harshness + low hereditary bondage refuses slavers when unfree is on, not off.
        let (mut w, a, _) = unfree_world(31);
        w.tribes[0].customs[culture::HARSHNESS] = 0.95;
        w.tribes[0].customs[culture::HEREDITARY] = 0.05;
        w.tribes[0].customs[culture::HIERARCHY] = 0.60;
        assert!(!tolerated(&w, &w.tribes[0]));
        w.activate(0);
        let g = guilds::form_ring(&mut w, a[0], &a[1..2], Anchor::Tavern);
        w.activate(0);
        month(&mut w);
        assert!(w.guilds[g].ended.is_some() && w.stats.slavers.outlawed == 1);
        w.cfg.unfree = false;
        assert!(tolerated(&w, &w.tribes[0]));

        // A faith teaching free-born children refuses slavers even with pro-hereditary customs.
        let (mut w, a, _) = unfree_world(32);
        w.cfg.belief = true;
        w.tribes[0].customs[culture::HARSHNESS] = 0.90;
        w.tribes[0].customs[culture::HEREDITARY] = 0.50;
        w.tribes[0].customs[culture::HIERARCHY] = 0.60;
        let mut tenets = [None; culture::COUNT];
        tenets[culture::HEREDITARY] = Some(0.05);
        w.faiths.push(crate::belief::FaithInfo {
            id: 1,
            taboo: crate::belief::Taboo::BigGame,
            tribe: w.tribes[0].id,
            founded: 0,
            from: None,
            tenets,
            scripture: None,
            cult: None,
            land: None,
            jealous: false,
            merged: None,
            also: Vec::new(),
            known: [0.0; 4],
            role: None,
        });
        w.tribes[0].faith = 1;
        assert!(!tolerated(&w, &w.tribes[0]));
        w.activate(0);
        let g = guilds::form_ring(&mut w, a[0], &a[1..2], Anchor::Tavern);
        w.activate(0);
        month(&mut w);
        assert!(w.guilds[g].ended.is_some() && w.stats.slavers.outlawed == 1);
        w.cfg.unfree = false;
        assert!(tolerated(&w, &w.tribes[0]));
    }

    #[test]
    fn buy_with_unfree_off_still_draws_on_zero_chance() {
        let (mut w, a, b) = world(7, 20.0);
        w.cfg.unfree = false;
        let (slave, holder) = (b[0], a[6]);
        bondage::capture(&mut w, 1, 0, slave, holder);
        w.sim_mut(slave).tribe = w.tribes[0].id;
        w.sim_mut(holder).store = 40.0;
        w.sim_mut(holder).starvation = 0.0;
        // Skip the outer BUYS roll by choosing a seed where it passes, and compare against expected draws.
        let mut ref_rng = w.vice_rng.clone();
        assert!(ref_rng.gen_bool(BUYS));
        let _ = ref_rng.gen_bool(0.0);
        buy(&mut w, 0, 0, false);
        assert_eq!(w.vice_rng, ref_rng);
        assert_eq!(w.stats.slavers.bought, 0);
    }
}
