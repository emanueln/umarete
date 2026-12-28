//! What a great house has of its own, apart from the crown.
//!
//! Dues are the ruler's to give and to take back, and what is in the seat's store stays with the
//! seat. Land is another thing. A house that has more food than it can eat before it rots, or
//! coin it has no better use for, buys land of farmers nearby, who stay on it and give a share of
//! every harvest from then on (see `tenants`). That is how one keeps its name without anybody on
//! the high seat: the rents come in whoever sits there.
//!
//! **Who sells.** Everybody likes to have land of their own, and those who can wait and are not
//! hungry ask many years of rent for it. The hungry and the impatient sell for
//! less. Whoever has food that is rotting, and nothing better to lend it for, will pay more than
//! one who could lend coin out. A house buys until the rents would keep all its grown members.
//!
//! **Losing it.** A lord who goes hungry or owes much sells land too: to the family that works
//! it if they can pay, or else to another house. And a ruler thrown out by a stranger has to give
//! up part of the land, along with the grain and coin, and so does their house (see `privy`).
//!
//! Draws nothing at random. `--no-house-estates` turns it off.

use crate::banking;
use crate::camp;
use crate::farm;
use crate::guilds;
use crate::herds;
use crate::household;
use crate::interest;
use crate::money;
use crate::nobility;
use crate::sim::SimId;
use crate::tenants;
use crate::world::{ChronicleKind, World, people, person};
use crate::worth::Local;
use crate::writing;
use std::collections::BTreeMap;

/// Years after losing the seat at which a house is looked at again.
const AFTER: u32 = 20;
/// What others bring in for a house in a year, in months of food, from which it is a great one.
const GREAT: f32 = 2.0 * crate::manors::LIVING;
/// Months of food for all they feed that a buyer keeps back, and the most plots a house buys,
/// and a household sells, in a year.
const RESERVE: f32 = 12.0;
const MOST_BOUGHT: u32 = 4;
const MOST_SOLD: u32 = 2;
/// How much more than its rents a family asks for land of its own, and what hunger adds to
/// what a year of waiting costs them.
const OWN: f32 = 1.5;
const HUNGRY: f32 = 0.5;
/// The fewest and most years of rent anybody asks or pays.
const YEARS: [f32; 2] = [2.0, 30.0];
/// What a year costs someone who has nothing better to do with their food than let it rot.
const ROTS: f32 = 0.02;
/// Months of what their household eats owed from which a lord would rather sell land.
const DEEP: f32 = 6.0;
/// Plots seized at once that are worth telling of.
const TOLD: u32 = 4;

/// What a house has, all its members together.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Worth {
    pub food: f32,
    pub coin: f32,
    pub beasts: f32,
    /// Plots of its own, those of them others work, and families that owe it dues.
    pub plots: u32,
    pub let_out: u32,
    pub families: u32,
    /// What others brought in for it last year, in months of food.
    pub income: f32,
}

/// What is known of a house.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Book {
    /// Whether one of it rules now, and whether one ever did.
    pub rules: bool,
    pub ruled: bool,
    /// When it lost the seat last, and what it had then.
    pub lost: Option<(u32, Worth)>,
    pub great: bool,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Plots bought by houses, what they paid, those sold back to who works them and on to others,
    /// and those taken from the thrown out.
    pub bought: u32,
    pub paid: f64,
    pub sold_back: u32,
    pub sold_on: u32,
    pub seized: u32,
    /// What houses had when they lost the seat, and twenty years later if they lasted;
    /// and those that sat there again sooner, or were gone.
    pub fallen: Vec<(Worth, Worth)>,
    pub again: u32,
    pub gone: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.house_estates && world.cfg.hierarchy && tenants::on(world)
}

// ---- Buying and selling ----

/// Rent a plot of someone's on this parcel would bring in a year.
fn rent(world: &World, farmer: SimId, cell: usize) -> f32 {
    crate::agrarian::going_share(world, world.sim(farmer).tribe) * farm::harvest_per_plot(farm::grain_seed(world.sim(farmer))) * farm::crop_yield(&world.land, cell, 1.0)
}

fn hunger(world: &World, id: SimId) -> f32 {
    farm::family(world, id).into_iter().map(|f| world.sim(f).starvation).fold(0.0, f32::max).clamp(0.0, 1.0)
}

/// Years of rent someone would take for land of their own.
fn asks(world: &World, id: SimId) -> f32 {
    let s = world.sim(id);
    let rate = interest::going(world, s.camp) * (1.5 - interest::patience(s)) + HUNGRY * hunger(world, id);
    let years = OWN / rate.max(1e-3);
    // More where land is wanted (see `agrarian`).
    let years = if crate::agrarian::on(world) { years * crate::worth::asked(world, s.camp, Local::Land) } else { years };
    years.clamp(YEARS[0], YEARS[1])
}

/// Years of rent someone would pay for land, by what else they could do with what they have.
fn pays(world: &World, id: SimId, food: f32, coin: f32) -> f32 {
    let s = world.sim(id);
    let lends = coin / (food + coin).max(1e-3);
    (1.0 / (interest::going(world, s.camp) * (1.5 - interest::patience(s)) * lends).max(ROTS)).clamp(YEARS[0], YEARS[1])
}

/// What someone has to spare for land: food beyond what they feed and sow, and coin.
fn spare(world: &World, id: SimId) -> (f32, f32) {
    let s = world.sim(id);
    let store = world.sim(household::owner(world, id)).store;
    let food = store + s.grain - farm::seed_for(s) - RESERVE * writing::need_of_all(world, id);
    (food.max(0.0), guilds::purse_or_coin(world, id).max(0.0))
}

/// Pays `price`, food first and then coin. Returns whether it could.
fn pay(world: &mut World, from: SimId, to: SimId, price: f32) -> bool {
    let (food, _) = spare(world, from);
    let food = food.min(price);
    let due = price - food;
    if due > 0.0 {
        // A seller needn't take all that a buyer calls money. A trade in the
        // other direction would not necessarily give the same goods back.
        let offered = if money::on(world) {
            let each = crate::worth::going(world, to).1;
            money::would_pay(world, from, to, due * each) / each
        } else if banking::on(world) {
            banking::value(world, from, to)
        } else {
            world.sim(from).coin
        };
        if offered + 1e-3 < due || guilds::settle(world, from, to, due) + 1e-3 < due {
            return false;
        }
    }
    let owner = household::owner(world, from);
    let from_store = food.min(world.sim(owner).store.max(0.0));
    world.sim_mut(owner).store -= from_store;
    world.sim_mut(from).grain -= food - from_store;
    household::put(world, to, food);
    true
}

/// Rent from others that would keep all the grown of a house, less what it has.
fn wants(world: &World, h: usize) -> f32 {
    let house = &world.noble_houses[h];
    let grown = house.members.iter().filter(|&&m| world.sim(m).alive && world.sim(m).is_adult()).count() as f32;
    let has: f32 = house.members.iter().map(|&m| world.livings.get(&m).map_or(0.0, |l| l.last.paid + l.last.worked)).sum();
    crate::manors::LIVING * grown - has
}

/// Before sowing in the active tribe: houses with food or coin to spare buy land of their
/// neighbours, and lords who are pressed sell some.
pub(crate) fn market(world: &mut World) {
    if !on(world) || !farm::before_sowing(world) || !world.cfg.writing {
        return;
    }
    sell_up(world);
    let members = world.tribe.members.clone();
    let mut buyers: Vec<(SimId, usize)> = members.iter().copied().filter(|&id| {
        let s = world.sim(id);
        s.alive && s.is_adult() && !s.is_bound(world.month) && farm::household(world, id).is_some()
    }).filter_map(|id| nobility::house_of(world, id).map(|h| (id, h.id as usize))).collect();
    let riches = |world: &World, id: SimId| {
        let (f, c) = spare(world, id);
        f + c
    };
    buyers.sort_by(|a, b| riches(world, b.0).total_cmp(&riches(world, a.0)).then(a.0.cmp(&b.0)));
    let mut sold: BTreeMap<SimId, u32> = BTreeMap::new();
    let mut bought: BTreeMap<usize, u32> = BTreeMap::new();
    let mut wanted = BTreeMap::new();
    for (buyer, h) in buyers {
        if pressed(world, buyer) {
            continue;
        }
        let want = wanted.entry(h).or_insert_with(|| wants(world, h));
        // A house that puts the bound to all they can tend buys for them too (see `latifundia`).
        while (*want > 0.0 || crate::latifundia::short(world, buyer) > 0) && bought.get(&h).copied().unwrap_or(0) < crate::latifundia::most(world, buyer, MOST_BOUGHT) {
            let (food, coin) = spare(world, buyer);
            if food + coin <= 0.0 {
                break;
            }
            let years = pays(world, buyer, food, coin);
            let seller = members.iter().copied().filter(|&id| {
                let s = world.sim(id);
                id != buyer && s.alive && s.is_adult() && !s.is_bound(world.month) && !nobility::noble(world, id) && world.tribe.chief != Some(id)
                    && sold.get(&id).copied().unwrap_or(0) < MOST_SOLD && tenants::free_plots(world, id) > 0
                    && !farm::same_household(world, id, buyer) && camp::within_reach(world, id, buyer) && asks(world, id) <= years
            }).find_map(|id| world.sim(id).fields.iter().position(|f| f.titled && f.sown.is_none()).map(|i| (id, i)));
            let Some((seller, field)) = seller else {
                unmet(world, buyer, *want, food + coin);
                break;
            };
            let cell = world.sim(seller).fields[field].cell;
            let price = rent(world, seller, cell) * asks(world, seller);
            let piece = farm::Field { plots: 1, ..world.sim(seller).fields[field] };
            let keeps = crate::latifundia::keeps(world, buyer, &piece) > 0;
            if price <= 0.0 || price > food + coin || *want <= 0.0 && !keeps || !pay(world, buyer, seller, price) {
                break;
            }
            farm::pass_on(world, seller, buyer, piece);
            if crate::agrarian::on(world) {
                crate::worth::seen(world, world.sim(buyer).camp, Local::Land, 1.0, 1.0);
            }
            if keeps {
                crate::latifundia::sold_off(world, seller, buyer, 1);
            } else {
                tenants::stays(world, seller, buyer, piece);
            }
            *sold.entry(seller).or_default() += 1;
            *bought.entry(h).or_default() += 1;
            if !keeps {
                *want -= rent(world, seller, cell);
            }
            let first = world.stats.demesne.bought == 0;
            let t = &mut world.stats.demesne;
            (t.bought, t.paid) = (t.bought + 1, t.paid + price as f64);
            if first && !keeps {
                let (tribe, name) = (world.tribe.id, world.noble_houses[h].name.clone());
                let text = format!("{} of the house of {name} bought land of {} among the {}, who worked it on for a share of the harvest", person(buyer), person(seller), people(tribe));
                world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
            }
        }
    }
}

/// A house would buy land and nobody nearby sells any at what it would pay: that drives up what it goes for (see
/// `agrarian`).
fn unmet(world: &mut World, buyer: SimId, want: f32, means: f32) {
    let camp = world.sim(buyer).camp;
    if !crate::agrarian::on(world) || want <= 0.0 {
        return;
    }
    let plots = (means / writing::plot(world, camp).max(1e-3)).floor().min(MOST_BOUGHT as f32);
    crate::worth::seen(world, camp, Local::Land, 0.0, plots);
}

fn pressed(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    let need = writing::need_of_all(world, id);
    let store = world.sim(household::owner(world, id)).store;
    hunger(world, id) > 0.0 && store + s.grain < need || s.debt >= (need * DEEP).max(1.0)
}

/// Lords of the active tribe who are hungry or deep in debt sell land others work for them.
fn sell_up(world: &mut World) {
    let lords: Vec<SimId> = {
        let mut l: Vec<SimId> = world.leases.iter().map(|l| l.lord).filter(|&id| world.tribe.members.contains(&id) && nobility::noble(world, id)).collect();
        l.sort_unstable();
        l.dedup();
        l
    };
    for lord in lords {
        if !pressed(world, lord) {
            continue;
        }
        for _ in 0..MOST_SOLD {
            let Some(i) = world.leases.iter().position(|l| l.lord == lord) else { break };
            let tenant = world.leases[i].tenant;
            let Some(cell) = world.sim(tenant).fields.first().map(|f| f.cell) else { break };
            let price = rent(world, tenant, cell) * asks(world, lord);
            // The family that works it first, then whoever of another house has most to spare.
            let (food, coin) = spare(world, tenant);
            if price <= food + coin && pay(world, tenant, lord, price) {
                world.leases[i].plots -= 1;
                world.stats.demesne.sold_back += 1;
            } else {
                let fit = |id: SimId| id != lord && id != tenant && nobility::noble(world, id) && farm::household(world, id).is_some() && !pressed(world, id) && world.sim(id).noble_house != world.sim(lord).noble_house;
                let rich: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| fit(id)).collect();
                let Some(buyer) = rich.into_iter().filter(|&b| {
                    let (f, c) = spare(world, b);
                    f + c >= price && pays(world, b, f, c) * rent(world, tenant, cell) >= price
                }).max_by(|&a, &b| {
                    let (fa, ca) = spare(world, a);
                    let (fb, cb) = spare(world, b);
                    (fa + ca).total_cmp(&(fb + cb)).then(b.cmp(&a))
                }) else { break };
                if !pay(world, buyer, lord, price) {
                    break;
                }
                world.leases[i].plots -= 1;
                tenants::let_to(world, buyer, tenant, 1);
                world.stats.demesne.sold_on += 1;
            }
            world.leases.retain(|l| l.plots > 0);
        }
    }
}

/// A ruler thrown out, or one of their house, gives up this share of the land others work for them to `to`.
pub(crate) fn seized(world: &mut World, from: SimId, to: SimId, share: f32) {
    if !on(world) {
        return;
    }
    let mut taken = 0;
    let mut each = Vec::new();
    for l in world.leases.iter_mut().filter(|l| l.lord == from) {
        let n = (share * l.plots as f32).round() as u32;
        if n > 0 && l.tenant != to {
            l.plots -= n;
            each.push((l.tenant, n));
            taken += n;
        }
    }
    world.leases.retain(|l| l.plots > 0);
    for (tenant, n) in each {
        tenants::let_to(world, to, tenant, n);
    }
    world.stats.demesne.seized += taken;
    if taken >= TOLD {
        let tribe = world.tribe.id;
        let text = format!("{} took {taken} plots of the land that others worked for {} among the {}", person(to), person(from), people(tribe));
        world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
    }
}

// ---- What houses have ----

/// What house `h` has now.
pub(crate) fn worth(world: &World, h: usize) -> Worth {
    let house = &world.noble_houses[h];
    let mut w = Worth::default();
    for &m in &house.members {
        let s = world.sim(m);
        if !s.alive {
            continue;
        }
        w.food += s.store.max(0.0) + s.grain.max(0.0);
        w.coin += s.coin.max(0.0);
        w.beasts += herds::meat(&s.herd);
        w.plots += s.fields.iter().map(|f| f.plots).sum::<u32>();
        w.let_out += tenants::rented(world, m);
        w.families += world.fiefs.iter().filter(|f| f.lord == m).count() as u32;
        w.income += world.livings.get(&m).map_or(0.0, |l| l.last.paid + l.last.worked);
    }
    w
}

/// Once a month: who holds the seat, and what those who lost it have.
pub(crate) fn upkeep(world: &mut World) {
    if !on(world) {
        return;
    }
    let mut books = std::mem::take(&mut world.house_books);
    for h in 0..world.noble_houses.len() {
        let house = &world.noble_houses[h];
        let book = books.entry(h as u32).or_default();
        if house.ended.is_some() {
            if book.lost.take().is_some() {
                world.stats.demesne.gone += 1;
            }
            continue;
        }
        let rules = world.tribes.iter().any(|t| t.chief.is_some_and(|c| world.sim(c).alive && house.members.contains(&c)));
        if !rules && book.rules {
            book.lost = Some((world.month, worth(world, h)));
        }
        if rules && book.lost.take().is_some() {
            world.stats.demesne.again += 1;
        } else if let Some((_, then)) = book.lost.filter(|l| world.month >= l.0 + 12 * AFTER) {
            book.lost = None;
            world.stats.demesne.fallen.push((then, worth(world, h)));
        }
        (book.rules, book.ruled) = (rules, book.ruled || rules);
        if (world.month as usize + h).is_multiple_of(12) && worth(world, h).income >= GREAT {
            book.great = true;
        }
    }
    world.house_books = books;
}

fn median(mut v: Vec<f32>) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f32::total_cmp);
    v[v.len() / 2]
}

/// Food and coin, land others work and dues, and a year's income from others, as they were and twenty years on.
pub(crate) fn after(world: &World) -> [(f32, f32); 3] {
    let fallen = &world.stats.demesne.fallen;
    let m = |f: fn(&Worth) -> f32| (median(fallen.iter().map(|x| f(&x.0)).collect()), median(fallen.iter().map(|x| f(&x.1)).collect()));
    [m(|w| w.food + w.coin), m(|w| (w.let_out + w.families) as f32), m(|w| w.income)]
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.demesne;
    let great = world.house_books.values().filter(|b| b.great).count();
    let never = world.house_books.values().filter(|b| b.great && !b.ruled).count();
    let [wealth, land, income] = after(world);
    format!(
        "House estates: houses bought {} plots for {:.0} food and coin, sold {} back to who worked them and {} to other houses, and had {} taken when they were thrown out. \
         {great} houses were great, {never} of them never held the seat; of those that lost it {} held it again within 20 years, {} were gone and {} were still there, \
         with a median {:.0} food and coin (from {:.0}), {:.0} plots and families working for them (from {:.0}) and {:.0} a year from others (from {:.0})",
        t.bought, t.paid, t.sold_back, t.sold_on, t.seized, t.again, t.gone, t.fallen.len(), wealth.1, wealth.0, land.1, land.0, income.1, income.0
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::politics;
    use crate::world::Config;

    /// A farming people before sowing, all of whose land is held by title, with a lord who has
    /// food to spare and a farmer who has a plot to sell.
    fn world() -> (World, SimId, SimId) {
        let cfg = Config { house_estates: true, tenants: true, hierarchy: true, writing: true, farming: true, farming_tribes: 1, founding_tribes: 1, ..Config::bare() };
        let mut w = World::new(cfg, 3);
        w.activate(0);
        while !farm::before_sowing(&w) {
            w.month += 1;
        }
        let m: Vec<SimId> = w.tribe.members.iter().copied().filter(|&i| w.sim(i).is_adult() && !w.sim(i).is_female() && !w.sim(i).fields.is_empty()).collect();
        for &id in &w.tribe.members.clone() {
            let s = w.sim_mut(id);
            (s.store, s.grain, s.coin, s.debt, s.starvation) = (0.0, 5.0, 0.0, 0.0, 0.0);
            for f in &mut s.fields {
                (f.titled, f.sown) = (true, None);
            }
        }
        let (lord, farmer) = (m[0], m[1]);
        nobility::found(&mut w, lord);
        w.sim_mut(lord).store = 5000.0;
        (w, lord, farmer)
    }

    fn rents(w: &World, lord: SimId) -> u32 {
        tenants::rented(w, lord)
    }

    #[test]
    fn a_house_with_food_to_spare_buys_land_that_is_worked_on_for_it() {
        let (mut w, lord, _) = world();
        let had = w.sim(lord).store;
        market(&mut w);
        let bought = rents(&w, lord);
        assert!(bought > 0 && bought <= MOST_BOUGHT, "{bought}");
        assert_eq!(w.stats.demesne.bought, bought);
        assert!((had - w.sim(lord).store - w.stats.demesne.paid as f32).abs() < 0.5, "it paid for it");
        assert!(w.leases.iter().all(|l| l.lord == lord && !nobility::noble(&w, l.tenant)));
        // Whoever sold works it still.
        for l in &w.leases {
            assert!(!w.sim(l.tenant).fields.is_empty());
        }
    }

    #[test]
    fn the_hungry_and_impatient_ask_less_and_rot_makes_buyers_pay_more() {
        let (mut w, lord, farmer) = world();
        let patient = asks(&w, farmer);
        w.sim_mut(farmer).starvation = 0.5;
        assert!(asks(&w, farmer) < patient);
        assert!(pays(&w, lord, 100.0, 0.0) > pays(&w, lord, 0.0, 100.0));
        assert_eq!(pays(&w, lord, 100.0, 0.0), YEARS[1]);
    }

    #[test]
    fn a_house_buys_no_more_than_keeps_its_own() {
        let (mut w, lord, _) = world();
        let grown = w.noble_houses[0].members.iter().filter(|&&m| w.sim(m).is_adult()).count() as f32;
        w.livings.insert(lord, crate::manors::Living { last: crate::manors::Year { paid: crate::manors::LIVING * grown, ..Default::default() }, ..Default::default() });
        market(&mut w);
        assert_eq!(rents(&w, lord), 0);
    }

    #[test]
    fn two_buyers_of_one_house_count_the_same_rents() {
        let (mut w, lord, kin) = world();
        nobility::join(&mut w, 0, kin);
        w.sim_mut(kin).store = 5000.0;
        let paid = wants(&w, 0) - 0.01;
        w.livings.insert(lord, crate::manors::Living { last: crate::manors::Year { paid, ..Default::default() }, ..Default::default() });
        market(&mut w);
        assert_eq!(w.stats.demesne.bought, 1);
    }

    #[test]
    fn a_failed_offer_leaves_food_and_coin_where_they_were() {
        let (mut w, lord, farmer) = world();
        w.cfg.guilds = false;
        w.sim_mut(lord).coin = 20.0;
        let price = spare(&w, lord).0 + 10.0;
        assert!(!pay(&mut w, lord, farmer, price));
        assert_eq!((w.sim(lord).store, w.sim(lord).coin), (5000.0, 20.0));
        assert_eq!((w.sim(farmer).store, w.sim(farmer).coin), (0.0, 0.0));
    }

    #[test]
    fn a_lord_in_debt_sells_land_back_to_whoever_works_it() {
        let (mut w, lord, _) = world();
        market(&mut w);
        let before = rents(&w, lord);
        let tenant = w.leases[0].tenant;
        w.sim_mut(household::owner(&w, tenant)).store = 5000.0;
        let need = writing::need_of_all(&w, lord);
        w.sim_mut(lord).debt = DEEP * need + 1.0;
        market(&mut w);
        assert!(w.stats.demesne.sold_back > 0);
        assert_eq!(rents(&w, lord), before - w.stats.demesne.sold_back);
    }

    #[test]
    fn a_ruler_thrown_out_gives_up_land_and_one_who_hands_on_does_not() {
        let lost = |chosen: bool| {
            let (mut w, lord, _) = world();
            w.cfg.privy = true;
            market(&mut w);
            let before = rents(&w, lord);
            let next = w.tribe.members.iter().copied().find(|&x| x != lord && w.sim(x).is_adult() && !w.leases.iter().any(|l| l.tenant == x) && !crate::social::close_kin(w.sim(x), w.sim(lord))).unwrap();
            politics::install_chief(&mut w, lord);
            politics::end_reign(&mut w);
            w.tribe.state.chosen = chosen;
            politics::install_chief(&mut w, next);
            (before, rents(&w, next), rents(&w, lord))
        };
        let (had, taken, left) = lost(false);
        assert!(had > 0 && taken > 0 && taken + left == had, "{had} {taken} {left}");
        assert_eq!(lost(true), (had, 0, had), "handed on");
    }

    #[test]
    fn what_a_house_has_is_looked_at_again_twenty_years_after_it_lost_the_seat() {
        let (mut w, lord, farmer) = world();
        market(&mut w);
        let land = rents(&w, lord);
        w.activate(0);
        w.tribes[0].chief = Some(lord);
        upkeep(&mut w);
        assert!(w.house_books[&0].rules && w.house_books[&0].ruled);
        w.tribes[0].chief = Some(farmer);
        w.month += 1;
        upkeep(&mut w);
        assert_eq!(w.house_books[&0].lost.map(|l| l.1.let_out), Some(land));
        w.month += 12 * AFTER;
        upkeep(&mut w);
        assert_eq!(w.stats.demesne.fallen.len(), 1);
        assert_eq!(w.stats.demesne.fallen[0].1.let_out, land);
        assert!(line(&w).contains("0 of them never held the seat"));
    }
}
