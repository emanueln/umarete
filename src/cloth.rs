//! Cloth: who spins and weaves, what is dyed, and who wears it.
//!
//! Skins keep people warm, but it takes a loom to make anything of wool or flax. Whoever
//! knows **weaving** and sows fields grows flax between the grain, and whoever keeps
//! sheep has the wool. They dress their own first (see `tech`). When everybody has
//! something to wear they weave the rest into **bolts** in their free time.
//!
//! Cloth is the best thing there is to trade: it doesn't spoil, weighs little, and
//! everybody wants some. A bolt that is sold becomes a garment for whoever goes in skins
//! or in nothing much. Merchant houses buy it cheap where it is woven and sell it dear
//! where it isn't.
//!
//! **Dyeing** makes something else of it. Dyers with a pot for a vat turn plain cloth blue and
//! red with woad and madder, and on a coast purple with sea snails. Nobody needs that to keep
//! warm. The chief, the nobles, the priests and the rich want it because the others
//! haven't got it: in **finery** they are looked up to.
//!
//! Draws from `World::cloth_rng` for who works it out, and nothing else.

use crate::farm;
use crate::food;
use crate::guilds;
use crate::herds;
use crate::market;
use crate::marriage;
use crate::nobility;
use crate::rest::{TRAIN_FOOD, TRAIN_RESERVE};
use crate::sim::{Sim, SimId};
use crate::skills;
use crate::specialists;
use crate::tech::{self, Artifact, Tech};
use crate::world::{Config, World};
use crate::worth;

/// Garments' worth of flax from a plot each year, and the food that would have grown there.
const FLAX: f32 = 0.2;
const IN_PLACE_OF: f32 = 0.15;
/// Month of the local year in which it is pulled, with the grain.
const PULLED: u32 = 7;
/// Share of fibre and cloth lost each month to moths and rot.
pub(crate) const MOTHS: f32 = 0.02;

/// Months of work in a bolt, the share of their free time that people weave, and bolts
/// from which someone has enough on their hands.
const LOOM: f32 = 0.35;
const SHARE: f32 = 0.3;
pub(crate) const STOCK: f32 = 3.0;
/// Bolts a dyer does in a month, how many more on a coast, where there is purple, and the food
/// that goes into the dye.
const VAT: f32 = 1.0;
const PURPLE: f32 = 2.0;
const DYE: f32 = 0.2;

/// What a bolt is worth in food, plain and dyed, and what it weighs next to other goods of
/// that worth.
const PRICE: [f32; 2] = [1.3, 3.0];
pub(crate) const LIGHT: f32 = 0.25;
/// Finery that someone of standing wants, what wears off each month, and how much they are
/// looked up to for it.
const WARDROBE: f32 = 2.0;
const WORN: f32 = 1.0 / 60.0;
const SPLENDOUR: f32 = 0.05;
/// Rank and coin from which someone is rich enough to want it.
const HIGH: f32 = 0.9;
const RICH: f32 = 4.0;
/// Food someone keeps back, in months of their household's needs, before they buy any.
const KEPT_BACK: f32 = 3.0;

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Garments' worth of flax grown, bolts woven, and bolts dyed.
    pub flax: f64,
    pub woven: f64,
    pub dyed: f64,
    /// Bolts sold to another camp, plain and dyed, and dyed ones sold at home.
    pub traded: [u32; 2],
    pub at_home: u32,
}

pub(crate) fn on(world: &World) -> bool {
    able(&world.cfg)
}

pub(crate) fn able(cfg: &Config) -> bool {
    cfg.cloth && cfg.advanced_tech
}

/// What it takes to know to make something: woollens take weaving, where that is a craft
/// of its own.
pub(crate) fn craft(world: &World, a: Artifact) -> Tech {
    if a == Artifact::Woollens && on(world) { Tech::Weaving } else { a.tech() }
}

/// How much sooner than by the usual chance someone would work a technique out, for what
/// they have at hand: wool or flax to weave, and cloth to dye with something to do it in.
pub(crate) fn use_for(world: &World, id: SimId, t: Tech) -> f64 {
    let s = world.sim(id);
    match t {
        Tech::Weaving if s.wool >= 1.0 || herds::lives_with_herd(world, s) => 10.0,
        Tech::Weaving if !s.fields.is_empty() => 4.0,
        Tech::Weaving => 0.3,
        Tech::Dyeing if s.cloth[0] < 0.5 => 0.0,
        Tech::Dyeing => 4.0 * if by_the_sea(world, id) { PURPLE as f64 } else { 1.0 },
        _ => 0.0,
    }
}

fn by_the_sea(world: &World, id: SimId) -> bool {
    let camp = world.sim(id).camp;
    camp < world.land.len() && world.land.is_coastal(camp)
}

/// Someone and those they dress.
fn household(world: &World, id: SimId) -> impl Iterator<Item = SimId> + '_ {
    let s = world.sim(id);
    let children = s.children.iter().copied().filter(|&c| !world.sim(c).is_adult());
    std::iter::once(id).chain(marriage::mates(s)).chain(children).filter(|&f| world.sim(f).alive && world.sim(f).is_born())
}

/// Whether someone has the standing, or the means, to want finery, and room for more.
fn vain(world: &World, chief: Option<SimId>, s: &Sim) -> bool {
    let standing = chief == Some(s.id) || nobility::noble(world, s.id) || specialists::is_priest(s) || s.rank >= HIGH || s.coin >= RICH;
    s.alive && s.is_adult() && !s.is_bound(world.month) && s.finery < WARDROBE - 0.5 && standing
}

/// A month in the active tribe: flax comes in, moths get at what lies about, and who has dyed cloth
/// sells some to the great of the same camp.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let members = world.tribe.members.clone();
    let pulled = farm::local_month(world) == PULLED;
    for &id in &members {
        let s = world.sim(id);
        if !s.alive {
            continue;
        }
        let plots: u32 = if pulled { s.fields.iter().map(|f| f.plots).sum() } else { 0 };
        let weaves = plots > 0 && {
            let mut adults = marriage::spouses(s);
            adults.push(id);
            tech::any_masters(world, &adults, Tech::Weaving)
        };
        let herder = herds::has_any(&s.herd);
        let s = world.sim_mut(id);
        // Herders lose theirs in `herds`.
        if !herder {
            s.wool *= 1.0 - MOTHS;
        }
        s.cloth.iter_mut().for_each(|c| *c *= 1.0 - MOTHS);
        s.finery *= 1.0 - WORN;
        s.prestige += SPLENDOUR * s.finery.min(WARDROBE);
        if weaves {
            let flax = (FLAX * plots as f32).min(s.grain / IN_PLACE_OF);
            s.grain -= flax * IN_PLACE_OF;
            s.wool += flax;
            world.stats.cloth.flax += flax as f64;
        }
    }
    sell_at_home(world, &members);
}

/// Bolts of dyed cloth go to the chief, nobles, priests and the rich of the same camp, for food from
/// their stores.
fn sell_at_home(world: &mut World, members: &[SimId]) {
    let sellers: Vec<SimId> = members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).cloth[1] >= 1.0).collect();
    for seller in sellers {
        let camp = world.sim(seller).camp;
        // Those who dye it themselves wear it first.
        let chief = world.tribe.chief;
        let wants = |id: SimId| world.sim(id).camp == camp && vain(world, chief, world.sim(id));
        let pays = |id: SimId| {
            let s = world.sim(id);
            let needs: f32 = household(world, id).map(|f| food::need(world, f)).sum();
            s.store.max(s.grain) >= PRICE[1] + KEPT_BACK * needs
        };
        let buyer = Some(seller).filter(|&s| wants(s)).or_else(|| members.iter().copied().find(|&id| id != seller && wants(id) && pays(id)));
        let Some(buyer) = buyer else { continue };
        if buyer != seller && worth::on(world) {
            // For whichever is worth more to who made it, at what it goes for.
            let rate = market::rate(world, camp, market::cloth_of(true));
            let (table, s) = (worth::table(world, seller), world.sim(buyer));
            let spare = s.store.max(s.grain) - KEPT_BACK * household(world, buyer).map(|f| food::need(world, f)).sum::<f32>();
            if !market::would_buy(world, buyer, s.store, rate) || !market::would_sell(world, seller, market::cloth_of(true), rate) {
                continue;
            }
            let Some((food, coin)) = worth::terms(world, &table, seller, buyer, PRICE[1] * rate, spare.max(0.0)) else {
                worth::turned_down(world);
                continue;
            };
            guilds::settle(world, buyer, seller, coin);
            worth::went_for(world, market::cloth_of(true), rate);
            worth::paid(world, &table, food, coin);
            world.sim_mut(seller).cloth[1] -= 1.0;
            world.stats.cloth.at_home += 1;
            let b = world.sim_mut(buyer);
            b.finery += 1.0;
            *if b.store >= b.grain { &mut b.store } else { &mut b.grain } -= food;
            crate::household::put(world, seller, food);
            guilds::dues(world, seller, food + coin);
            continue;
        }
        world.sim_mut(seller).cloth[1] -= 1.0;
        world.stats.cloth.at_home += 1;
        let b = world.sim_mut(buyer);
        b.finery += 1.0;
        if buyer != seller {
            if b.store >= b.grain {
                b.store -= PRICE[1];
            } else {
                b.grain -= PRICE[1];
            }
            crate::household::put(world, seller, PRICE[1]);
            guilds::dues(world, seller, PRICE[1]);
        }
    }
}

/// Someone gives part of their free time to the loom, once their own are dressed, and
/// dyes what they have if they know how. Returns the time spent.
pub(crate) fn build(world: &mut World, id: SimId, free: f32) -> f32 {
    let s = world.sim(id);
    if !on(world) || free <= 0.0 || s.is_bound(world.month) || s.starvation > TRAIN_RESERVE || !tech::knows(s.knows, Tech::Weaving) {
        return 0.0;
    }
    if tech::knows(s.knows, Tech::Dyeing) && s.cloth[0] >= 0.5 && s.cloth[1] < STOCK {
        let vat = VAT * if by_the_sea(world, id) { PURPLE } else { 1.0 };
        let s = world.sim_mut(id);
        let n = s.cloth[0].min(vat);
        s.cloth = [s.cloth[0] - n, s.cloth[1] + n];
        s.starvation += DYE * n;
        world.stats.cloth.dyed += n as f64;
    }
    let s = world.sim(id);
    let bare = household(world, id).filter(|&f| !tech::has(&world.sim(f).goods, Artifact::Woollens)).count();
    let fibre = s.wool - bare as f32;
    let pace = skills::effect(s, skills::CRAFTING) * guilds::pace(world, id) / LOOM;
    let time = (SHARE * free).min(fibre.min(STOCK - s.cloth[0]) / pace).min((TRAIN_RESERVE - s.starvation) / TRAIN_FOOD);
    if time <= 0.0 {
        return 0.0;
    }
    let s = world.sim_mut(id);
    let bolts = time * pace;
    s.wool -= bolts;
    s.cloth[0] += bolts;
    s.starvation += TRAIN_FOOD * time;
    world.stats.cloth.woven += bolts as f64;
    time
}

// ---- Trade ----

pub(crate) fn price(dyed: bool) -> f32 {
    PRICE[dyed as usize]
}

/// Who among some people has a bolt to sell, plain and dyed.
pub(crate) fn sells(world: &World, members: &[SimId]) -> [Option<SimId>; 2] {
    if !on(world) {
        return [None; 2];
    }
    let has = |k: usize| members.iter().copied().find(|&id| world.sim(id).cloth[k] >= 1.0 && world.sim(id).alive && !world.sim(id).is_bound(world.month));
    [has(0), has(1)]
}

/// Who among them would have one: someone with no garment of cloth, and someone of standing.
pub(crate) fn buys(world: &World, chief: Option<SimId>, members: &[SimId]) -> [Option<SimId>; 2] {
    if !on(world) {
        return [None; 2];
    }
    let bare = |s: &Sim| s.alive && s.is_born() && s.bond.is_none() && !tech::has(&s.goods, Artifact::Woollens);
    let find = |f: &dyn Fn(&Sim) -> bool| members.iter().copied().find(|&id| f(world.sim(id)));
    [find(&bare), find(&|s| vain(world, chief, s))]
}

/// A bolt changes hands, or goes with robbers.
pub(crate) fn sold(world: &mut World, from: SimId, to: Option<SimId>, dyed: bool) {
    let k = dyed as usize;
    let s = world.sim_mut(from);
    s.cloth[k] = (s.cloth[k] - 1.0).max(0.0);
    let Some(to) = to else { return };
    if dyed {
        world.sim_mut(to).finery += 1.0;
    } else {
        world.sim_mut(to).goods[Artifact::Woollens as usize] += 1;
    }
    world.stats.cloth.traded[k] += 1;
}

/// What someone had woven, and their finery, go to their heir.
pub(crate) fn inherit(world: &mut World, dead: SimId) {
    let s = world.sim_mut(dead);
    let (cloth, finery) = (std::mem::take(&mut s.cloth), std::mem::take(&mut s.finery));
    if cloth == [0.0; 2] && finery <= 0.0 {
        return;
    }
    let staying = world.tribe.members.clone();
    let Some(heir) = farm::heir(world, dead, &staying) else { return };
    let h = world.sim_mut(heir);
    h.cloth = [h.cloth[0] + cloth[0], h.cloth[1] + cloth[1]];
    h.finery += finery;
}

/// Share of the people of some tribes dressed in cloth, and how many go in finery.
pub fn of<'a>(world: &World, tribes: impl Iterator<Item = &'a crate::world::Tribe>) -> (f32, u32) {
    let (mut all, mut dressed, mut fine) = (0u32, 0u32, 0u32);
    if on(world) {
        for s in tribes.flat_map(|t| world.tribe_population(t)) {
            all += 1;
            dressed += tech::has(&s.goods, Artifact::Woollens) as u32;
            fine += (s.finery >= 0.5) as u32;
        }
    }
    (dressed as f32 / all.max(1) as f32, fine)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crops::Crop;
    use crate::farm::Field;

    const HERE: usize = 9;

    /// A few people of one camp, warmly dressed, with nothing else and no ties.
    fn world() -> (World, Vec<SimId>) {
        let cfg = Config { starting_population: 6, farming: true, husbandry: true, advanced_tech: true, camps: true, cloth: true, ..Config::bare() };
        let mut w = World::new(cfg, 5);
        w.activate(0);
        w.tribe.chief = None;
        let m = w.tribe.members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            (s.partner, s.patron, s.age, s.starvation, s.camp, s.rank) = (None, None, 300, -1.0, HERE, 0.0);
            (s.children, s.fields, s.knows, s.grain, s.store) = (Vec::new(), Vec::new(), 0, 0.0, 0.0);
            s.goods[Artifact::Woollens as usize] = 1;
        }
        (w, m)
    }

    fn teach(w: &mut World, id: SimId, t: Tech) {
        w.sim_mut(id).knows |= tech::with(&[t]);
    }

    #[test]
    fn it_takes_a_weaver_to_make_woollens() {
        let (mut w, _) = world();
        assert_eq!((craft(&w, Artifact::Woollens), craft(&w, Artifact::Bow)), (Tech::Weaving, Tech::Bow));
        w.cfg.cloth = false;
        assert_eq!(craft(&w, Artifact::Woollens), Tech::Husbandry, "as it was before looms");
    }

    #[test]
    fn those_who_weave_grow_flax_and_dress_their_own_before_they_weave_to_sell() {
        let (mut w, m) = world();
        w.month = (0..12).find(|&k| (k as i32 + w.land.mean_phase(&w.tribe.cells).round() as i32).rem_euclid(12) as u32 == PULLED).expect("a month of twelve");
        for &id in &m[..2] {
            let s = w.sim_mut(id);
            s.grain = 10.0;
            s.fields = vec![Field { cell: HERE, kind: Crop::Grain, plots: 10, sown: None, growth: 0.0, seed: 0.8, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None }];
        }
        teach(&mut w, m[0], Tech::Weaving);
        month(&mut w);
        let flax = 10.0 * FLAX;
        assert_eq!([w.sim(m[0]).wool, w.sim(m[1]).wool], [flax, 0.0]);
        assert!((w.sim(m[0]).grain - (10.0 - flax * IN_PLACE_OF)).abs() < 1e-5);
        w.month += 1;
        month(&mut w);
        assert!(w.sim(m[0]).wool < flax, "moths");
        // The wool is for garments as long as anyone of theirs goes without.
        w.sim_mut(m[0]).wool = 0.9;
        w.sim_mut(m[0]).goods[Artifact::Woollens as usize] = 0;
        assert_eq!(build(&mut w, m[0], 1.0), 0.0);
        w.sim_mut(m[0]).goods[Artifact::Woollens as usize] = 1;
        assert!(build(&mut w, m[0], 1.0) > 0.0 && build(&mut w, m[1], 1.0) == 0.0);
        let s = w.sim(m[0]);
        assert!(s.cloth[0] > 0.0 && (s.cloth[0] + s.wool - 0.9).abs() < 1e-5);
    }

    #[test]
    fn dyed_cloth_goes_to_whoever_leads_and_makes_them_look_it() {
        let (mut w, m) = world();
        teach(&mut w, m[0], Tech::Weaving);
        teach(&mut w, m[0], Tech::Dyeing);
        w.sim_mut(m[0]).cloth = [2.0, 0.0];
        for _ in 0..3 {
            w.sim_mut(m[0]).starvation = -1.0;
            build(&mut w, m[0], 1.0);
        }
        assert_eq!(w.sim(m[0]).cloth, [0.0, 2.0]);
        month(&mut w);
        assert_eq!(w.stats.cloth.at_home, 0, "nobody here is anybody");
        w.sim_mut(m[0]).cloth[1] = 2.0;
        w.tribe.chief = Some(m[3]);
        w.sim_mut(m[3]).store = 20.0;
        month(&mut w);
        let (chief, dyer) = (w.sim(m[3]), w.sim(m[0]));
        assert_eq!((chief.finery, chief.store, dyer.store), (1.0, 20.0 - PRICE[1], PRICE[1]));
        let before = w.sim(m[3]).prestige;
        month(&mut w);
        assert!(w.sim(m[3]).prestige > before && w.sim(m[4]).prestige == 0.0);
        // Whoever comes after them wears it.
        w.sim_mut(m[3]).children = vec![m[4]];
        w.sim_mut(m[4]).mother = Some(m[3]);
        w.sim_mut(m[3]).alive = false;
        inherit(&mut w, m[3]);
        assert!(w.sim(m[4]).finery > 0.9 && w.sim(m[3]).finery == 0.0);
        assert_eq!(of(&w, std::iter::once(&*w.tribe)).1, 1);
    }

    #[test]
    fn a_whole_world_learns_to_weave_and_sells_cloth() {
        let cfg = Config { founding_tribes: 4, farming_tribes: 4, cloth: true, better_farming: true, ..Config::default().plain() };
        let mut w = World::new(cfg, 3);
        while w.month < 12 * 150 && !w.is_extinct() && w.stats.cloth.traded[0] == 0 {
            w.step();
        }
        let t = &w.stats.cloth;
        assert!(t.flax > 0.0 && t.woven > 0.0 && t.traded[0] > 0, "{t:?}");
        assert!(w.population().all(|s| s.wool >= 0.0 && s.finery >= 0.0 && s.cloth.iter().all(|&c| c >= 0.0)));
    }
}
