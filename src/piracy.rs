//! Pirates, and peoples who take to the sea.
//!
//! A people with **a galley** can wait for others at sea as well as fall on their beaches. Its
//! chief lets the rowers go out after anybody who isn't a friend, pays no tribute and has sworn no peace:
//! the greedier the chief, and the more goes by, the sooner. A ship or a boat that is caught
//! runs or fights. If the pirates win they have most of what is in it, sell whoever
//! they can hold, and row home with the ship. People go another way for a while then,
//! or not at all, and those who have a galley of their own to send along are mostly left alone.
//!
//! Now and then a whole people **takes to the sea**: one with a galley, whose land no longer feeds it.
//! For some years its fleets come back every summer, further and in greater number
//! than any raid before, and where they win they may stay, for good.
//!
//! Others come from beyond the sea, and nobody knows whose they are (see `offmap`).
//!
//! With `--no-piracy` ships fear nothing but the weather. Draws from `World::piracy_rng`.

use crate::bandits::{self, AmbushEvent, Load};
use crate::belief;
use crate::bondage;
use crate::crime;
use crate::letters;
use crate::money;
use crate::offmap;
use crate::ships::{self, Hull};
use crate::sim::{SimId, ages};
use crate::specialists;
use crate::tribute;
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, Tribe, World, people, person};
use rand::Rng;

/// Parcels from their harbour that rowers wait, and the most that go in a galley.
const PROWL: f32 = 6.0;
const ROWERS: usize = 12;
const FEWEST: usize = 4;
/// Chance that a galley comes upon a ship that goes by, with a chief as greedy as can be and a
/// load worth having, and what a load has to be worth.
const SIGHTED: f32 = 0.35;
const WORTH: f32 = 2.0;
const TREASURE: f32 = 12.0;
/// People others like this well are left alone.
const FRIENDS: f32 = 0.25;
/// What is left of it where the others have a galley to send along, and how much better
/// they do in a fight.
const CONVOY: f32 = 0.35;
const RAMS: f32 = 1.5;
/// Chance that a ship under sail gets away, and share of the load that is taken.
const OUTRUN: f64 = 0.35;
const TAKEN: f32 = 0.8;
/// Most who are carried off, how it is taken, and what the waters are feared for after.
const HELD: usize = 3;
const SOURED: f32 = 0.12;
const ROBBED: f32 = 0.6;
const FEARED: f32 = 0.35;

/// Hunger, or people for each that the land feeds, from which a people with a galley takes to the sea,
/// the monthly chance that it does, and for how many years.
const HUNGRY: f32 = 0.2;
const CROWDED: f32 = 1.15;
const AFLOAT: f64 = 1.0 / 60.0;
const YEARS: u32 = 8;
/// How much readier it is to raid over the sea then.
const SWARM: f64 = 4.0;
/// Months after one people took to the sea before another does.
const APART: u32 = 12 * 25;

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Ships that were come upon, those that got away or fought them off, and those taken.
    pub chases: u32,
    pub escaped: u32,
    pub taken: u32,
    /// Hulls the pirates kept, what was in them as food, people carried off and dead on both sides.
    pub prizes: u32,
    pub loot: f64,
    pub captives: u32,
    pub dead: u32,
    /// Peoples that took to the sea, their raids over it, and peoples they conquered over it.
    pub waves: u32,
    pub landings: u32,
    pub conquests: u32,
}

/// Someone taken at sea, who is still on the way to wherever they are taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prisoner {
    pub id: SimId,
    /// Tribe ids, and who has them.
    pub from: u32,
    pub to: u32,
    pub holder: SimId,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.piracy && ships::on(world) && world.cfg.war_prep
}

/// What pirates left of a load.
pub(crate) struct Robbed {
    pub kept: f32,
    pub coin_kept: f32,
    pub looted: f32,
    pub by: u32,
}

fn galleys(world: &World, tribe: u32) -> impl Iterator<Item = &ships::Ship> {
    world.ships.iter().filter(move |s| s.hull == Hull::Galley && s.tribe == tribe && s.floats())
}

/// Those at a harbour who would row out, the best fighters first.
fn rowers(world: &World, t: usize, home: usize) -> Vec<SimId> {
    let fit = |s: &crate::sim::Sim| s.alive && s.is_adult() && s.camp == home && specialists::goes_to_war(s) && !s.is_bound(world.month);
    let mut all: Vec<(f32, SimId)> = world.tribe_population(&world.tribes[t]).filter(|s| fit(s)).map(|s| (s.combat_power(world), s.id)).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    all.into_iter().take(ROWERS).map(|x| x.1).collect()
}

fn power(world: &World, who: &[SimId]) -> f32 {
    who.iter().map(|&id| world.sim(id).combat_power(world)).sum()
}

/// A load goes over the sea, in `ship` or in a boat. Pirates may lie in wait for it. `sender` and `receiver`
/// go by tribe id. What the pirates take is theirs already.
pub(crate) fn pass(world: &mut World, path: &[usize], (sender, receiver): (u32, u32), party: &[SimId], ship: Option<usize>, load: Load) -> Option<Robbed> {
    if !on(world) || party.is_empty() || load.food + load.goods + load.coin + money::cart(world) < WORTH {
        return None;
    }
    let sea: Vec<usize> = path.iter().copied().filter(|&c| world.land.is_sea(c)).collect();
    if sea.is_empty() {
        return None;
    }
    let value = ((load.food + load.goods + load.coin + money::cart(world)) / TREASURE).min(1.0);
    let convoy = galleys(world, sender).next().is_some();
    // Whoever has a galley near the way they go, in order of tribe.
    let mut lurking: Vec<(usize, usize, usize)> = Vec::new();
    for t in 0..world.tribes.len() {
        let id = world.tribes[t].id;
        if id == sender || id == receiver || world.tribes[t].outcast.is_some() {
            continue;
        }
        let near = |home: usize| sea.iter().copied().map(|c| (world.land.gap(&[home], &[c]), c)).filter(|x| x.0 <= PROWL).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1);
        if let Some((home, at)) = galleys(world, id).find_map(|s| Some((s.home, near(s.home)?))) {
            lurking.push((t, home, at));
        }
    }
    for (t, home, at) in lurking {
        let id = world.tribes[t].id;
        let Some(chief) = world.tribes[t].chief.filter(|&c| world.sim(c).alive) else { continue };
        let relation = world.relation(id, sender);
        let peace = tribute::peace(world, id, sender) * letters::peace(world, id, sender);
        if relation > FRIENDS || peace < 1.0 {
            continue;
        }
        let greed = (crime::greed(world.sim(chief)) / crime::GREED).max(0.15);
        let chance = SIGHTED * (0.3 + value) * greed.min(1.0) * (1.0 - relation) * if adrift(world, &world.tribes[t]) { 3.0 } else { 1.0 } * if convoy { CONVOY } else { 1.0 };
        if !world.piracy_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            continue;
        }
        let crew = rowers(world, t, home);
        if crew.len() < FEWEST {
            continue;
        }
        return board(world, t, home, at, sender, &crew, party, ship, load, convoy);
    }
    offmap::corsairs(world, &sea, sender, party, ship, load, convoy)
}

/// Pirates of the tribe at `t` close with a ship.
#[allow(clippy::too_many_arguments)]
fn board(world: &mut World, t: usize, home: usize, at: usize, sender: u32, crew: &[SimId], party: &[SimId], ship: Option<usize>, load: Load, convoy: bool) -> Option<Robbed> {
    let (id, month) = (world.tribes[t].id, world.month);
    let captain = crew[0];
    world.stats.piracy.chases += 1;
    world.shift_relation(id, sender, -SOURED);
    world.land.alarm(at, FEARED);
    let hull = ship.map(|s| world.ships[s].hull);
    // Oars beat a sail when the wind drops, and nobody outruns them paddling.
    let away = hull.is_some() && world.piracy_rng.gen_bool(OUTRUN);
    let (ours, theirs) = (power(world, crew), power(world, party) * if convoy { RAMS } else { 1.0 });
    let won = !away && world.piracy_rng.gen_bool((ours / (ours + theirs).max(1.0)) as f64);
    let mut dead = 0;
    if !away {
        let mark = world.chronicle.len();
        for (side, risk) in [(crew, if won { 0.02 } else { 0.1 }), (party, if won { 0.15 } else { 0.05 })] {
            for &p in side {
                if world.sim(p).alive && world.piracy_rng.gen_bool(risk) {
                    let killer = if side[0] == captain { party[0] } else { captain };
                    world.kill_by(p, crate::sim::DeathCause::Raid, Some(killer), Some("in a fight at sea".to_string()));
                    dead += 1;
                }
            }
        }
        for e in &mut world.chronicle[mark..] {
            e.rank = e.rank.min(1);
        }
    }
    world.stats.piracy.dead += dead;
    let (mut food, coin, mut goods) = if won { (TAKEN * load.food, TAKEN * load.coin, TAKEN * load.goods) } else { (0.0, 0.0, 0.0) };
    // A captured hull can be towed home; an unshipped boat raid only keeps what fits in a galley.
    // Fine luxuries (`load.fine`) weigh nothing, and `money::lift` takes coin/valuables separately.
    let prize = if won { ship.filter(|&s| world.ships[s].hull != Hull::Galley) } else { None };
    let mut kept = 1.0 - TAKEN;
    let bulk_goods = if load.fine { 0.0 } else { goods };
    if won && prize.is_none() && food + bulk_goods > Hull::Galley.hold() {
        let scale = Hull::Galley.hold() / (food + bulk_goods);
        food *= scale;
        if !load.fine {
            goods *= scale;
        }
        kept = 1.0 - TAKEN * scale;
    }
    if bandits::on(world) {
        world.recent_ambushes.push(AmbushEvent { month, cell: at, band: id, victim: sender, toll: false, won, food, deaths: dead });
    }
    if !won {
        world.stats.piracy.escaped += 1;
        return None;
    }
    world.stats.piracy.taken += 1;
    crate::naval::robbed(world, sender, id);
    world.stats.piracy.loot += (food + coin + goods) as f64;
    // The chief has a share of it, and the rest goes round among the rowers.
    let chief = world.tribes[t].chief.unwrap_or(captain);
    let hands: Vec<SimId> = crew.iter().copied().filter(|&c| world.sim(c).alive).collect();
    // Goods are as good as food to whoever buys them.
    let worth = food + goods;
    crate::household::put(world, chief, 0.4 * worth);
    let mut marks = if crate::banking::on(world) { world.banking.road.share(TAKEN) } else { Default::default() };
    crate::banking::road_robbed(world, TAKEN, true);
    crate::banking::put(world, crate::banking::Holder::Person(chief), marks.share(0.4));
    world.sim_mut(chief).coin += 0.4 * coin;
    money::lift(world, TAKEN, chief, false);
    for (i, &h) in hands.iter().enumerate() {
        crate::banking::put(world, crate::banking::Holder::Person(h), marks.share(1.0 / (hands.len() - i) as f32));
        let s = world.sim_mut(h);
        s.starvation = (s.starvation - 0.6 * worth / hands.len() as f32).max(-1.0);
        s.coin += 0.6 * coin / hands.len() as f32;
        s.prestige += 0.2;
    }
    if hands.is_empty() {
        crate::banking::put(world, crate::banking::Holder::Person(chief), marks);
        world.sim_mut(chief).coin += 0.6 * coin;
    }
    // Whoever is left standing is worth something too.
    let left: Vec<SimId> = party.iter().copied().filter(|&p| world.sim(p).alive).collect();
    let from = world.tribe_index(sender);
    let mut held = 0;
    for &p in &left {
        violence::resent(world, p, captain, ROBBED, Cause::Robbed);
        let theirs = from.is_some_and(|f| world.tribes[f].members.contains(&p) && world.tribes[f].chief != Some(p));
        let keeps = world.cfg.bondage && theirs && (ages::ADULT..ages::SENESCENCE).contains(&world.sim(p).age) && !world.prisoners.iter().any(|x| x.id == p);
        if keeps && held < HELD.min(hands.len() / 3) && world.piracy_rng.gen_bool(0.5) && !belief::spares_captive(world, captain, p) {
            held += 1;
            world.prisoners.push(Prisoner { id: p, from: sender, to: id, holder: if hands.contains(&captain) { captain } else { chief } });
        }
    }
    // A hull is a hull.
    if let Some(s) = prize {
        let s = &mut world.ships[s];
        (s.tribe, s.house, s.home) = (id, None, home);
        world.stats.piracy.prizes += 1;
    }
    let first = world.stats.piracy.taken == 1;
    let rank = if first || hull == Some(Hull::Merchantman) { 2 } else { 1 };
    let what = hull.map_or("a boat", |h| if h == Hull::Merchantman { "a merchantman" } else { "a sailing boat" });
    let carried = if coin > food + goods { format!("coins worth {coin:.0}") } else { format!("{:.0}", (food + goods).max(1.0)) };
    let with = match held {
        0 => String::new(),
        1 => " and one of those on board".to_string(),
        n => format!(" and {n} of those on board"),
    };
    let tail = if first { ", the first pirates anyone had heard of" } else { "" };
    let text = format!("A galley of the {} under {} took {what} of the {}, with {carried} months of food{with}{tail}", people(id), person(captain), people(sender));
    world.chronicle(ChronicleKind::War, rank, sender, text);
    Some(Robbed { kept, coin_kept: 1.0 - TAKEN, looted: food, by: id })
}

/// Whether a people has taken to the sea.
pub(crate) fn adrift(world: &World, tribe: &Tribe) -> bool {
    tribe.afloat_until > world.month
}

/// How much readier the tribe at `a` is to raid others over the sea.
pub(crate) fn swarm(world: &World, a: usize) -> f64 {
    if adrift(world, &world.tribes[a]) { SWARM } else { 1.0 }
}

/// A month at sea: who was taken gets where they are taken to, and a people may take to it.
/// All tribes must be in their places.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    for p in std::mem::take(&mut world.prisoners) {
        let (Some(from), Some(to)) = (world.tribe_index(p.from), world.tribe_index(p.to)) else { continue };
        if !world.sim(p.id).alive || !world.tribes[from].members.contains(&p.id) || !world.tribes[to].members.contains(&p.holder) || !world.sim(p.holder).alive {
            continue;
        }
        if !bondage::capture(world, from, to, p.id, p.holder) {
            continue;
        }
        world.stats.piracy.captives += 1;
        bondage::claim_captive(world, to, p.id, p.holder, &[p.holder]);
        let camp = world.sim(p.holder).camp;
        world.sim_mut(p.id).camp = camp;
    }
    take_to_the_sea(world);
}

fn take_to_the_sea(world: &mut World) {
    if world.last_wave.is_some_and(|m| world.month < m + APART) {
        return;
    }
    for t in 0..world.tribes.len() {
        let tribe = &world.tribes[t];
        let id = tribe.id;
        if tribe.outcast.is_some() || tribe.chief.is_none() || adrift(world, tribe) || galleys(world, id).next().is_none() {
            continue;
        }
        let adults: Vec<f32> = world.tribe_population(tribe).filter(|s| s.is_adult()).map(|s| s.starvation.clamp(0.0, 1.0)).collect();
        let hunger = adults.iter().sum::<f32>() / adults.len().max(1) as f32;
        let crowding = tribe.members.len() as f32 / world.land.capacity_of(&tribe.cells).max(1.0);
        if hunger < HUNGRY && crowding < CROWDED || !world.piracy_rng.gen_bool(AFLOAT) {
            continue;
        }
        let years = YEARS + world.piracy_rng.gen_range(0..YEARS);
        world.tribes[t].afloat_until = world.month + 12 * years;
        world.last_wave = Some(world.month);
        world.stats.piracy.waves += 1;
        let why = if hunger >= HUNGRY { "with their land no longer feeding them" } else { "with too many of them for their land" };
        world.chronicle(ChronicleKind::War, 3, id, format!("The {} took to the sea, {why}: no coast was safe from their galleys", people(id)));
        return;
    }
}

/// How things stand, for reports: peoples that are out raiding on the sea.
pub fn of_all(world: &World) -> u32 {
    world.tribes.iter().filter(|t| adrift(world, t)).count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::genes::Trait;
    use crate::ships::tests::{HERE, THERE, moor};
    use crate::sim::DeathCause;
    use crate::world::Config;

    /// Two tribes with a strait between them (see `ships`), and a galley of the second, whose chief
    /// is as greedy as can be.
    fn world(seed: u64) -> (World, Vec<SimId>, Vec<SimId>) {
        let mut w = ships::tests::world();
        w.cfg = Config { piracy: true, bondage: true, ..w.cfg };
        w.piracy_rng = rand::SeedableRng::seed_from_u64(seed);
        let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        w.tribes[1].chief = Some(b[0]);
        w.sim_mut(b[0]).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(b[0]).traits.set(Trait::Generosity, 0.0);
        moor(&mut w, 1, THERE, Hull::Galley);
        moor(&mut w, 0, HERE, Hull::Merchantman);
        (w, a, b)
    }

    fn sail(w: &mut World, party: &[SimId]) -> Option<Robbed> {
        // To somebody else further on.
        let path = [HERE, HERE + 1, HERE + 2, HERE + 3, THERE];
        let ids = (w.tribes[0].id, u32::MAX);
        pass(w, &path, ids, party, Some(1), Load { food: 20.0, goods: 5.0, coin: 5.0, house: None, fine: false })
    }

    #[test]
    fn a_galley_takes_ships_and_who_is_in_them() {
        let (mut taken, mut chased, mut captives) = (0, 0, 0);
        for seed in 0..400 {
            let (mut w, a, b) = world(seed);
            let food = |w: &World| b.iter().map(|&id| w.sim(id).store - w.sim(id).starvation).sum::<f32>();
            for &id in &b {
                w.sim_mut(id).starvation = 1.0;
            }
            let before = food(&w);
            let robbed = sail(&mut w, &a[..4]);
            chased += w.stats.piracy.chases;
            let Some(r) = robbed else { continue };
            taken += 1;
            assert_eq!((w.stats.piracy.taken, r.by), (1, w.tribes[1].id));
            assert!((r.kept - 0.2).abs() < 1e-6 && (r.looted - 16.0).abs() < 1e-4 && food(&w) > before);
            assert_eq!((w.ships[1].tribe, w.ships[1].home), (w.tribes[1].id, THERE), "a hull is a hull");
            assert!(w.relation(w.tribes[0].id, w.tribes[1].id) < 0.0 && w.land.risk.iter().any(|&r| r > 0.0));
            assert!(w.chronicle.last().unwrap().text.contains("took a merchantman"));
            let held: Vec<SimId> = w.prisoners.iter().map(|p| p.id).collect();
            month(&mut w);
            assert!(w.prisoners.is_empty() && held.iter().all(|h| w.tribes[1].members.contains(h) && w.sim(*h).bond.is_some()));
            captives += held.len();
        }
        assert!(taken > 10 && chased > taken && captives > 5, "{chased} {taken} {captives}");
    }

    #[test]
    fn friends_those_with_a_galley_along_and_poor_boats_have_less_to_fear() {
        let chased = |change: &dyn Fn(&mut World)| {
            let mut n = 0;
            for seed in 0..300 {
                let (mut w, a, _) = world(seed);
                change(&mut w);
                sail(&mut w, &a[..4]);
                n += w.stats.piracy.chases;
            }
            n
        };
        let usual = chased(&|_| ());
        let convoy = chased(&|w| moor(w, 0, HERE, Hull::Galley));
        assert!(usual > 20 && convoy * 3 < usual * 2, "{usual} {convoy}");
        assert_eq!(chased(&|w| w.shift_relation(w.tribes[0].id, w.tribes[1].id, 0.5)), 0);
        assert_eq!(chased(&|w| w.cfg.piracy = false), 0);
        assert_eq!(chased(&|w| w.ships[0].hull = Hull::Merchantman), 0, "nobody rows out in one of those");
        assert!(chased(&|w| w.tribes[1].afloat_until = 1000) > usual);
    }

    #[test]
    fn a_hungry_people_with_galleys_takes_to_the_sea_for_some_years() {
        let (mut w, _, b) = world(5);
        for _ in 0..600 {
            take_to_the_sea(&mut w);
        }
        assert!(w.last_wave.is_none(), "they have enough");
        for &id in &b {
            w.sim_mut(id).starvation = 0.9;
        }
        while w.last_wave.is_none() {
            take_to_the_sea(&mut w);
        }
        assert!(adrift(&w, &w.tribes[1]) && !adrift(&w, &w.tribes[0]) && (swarm(&w, 0), swarm(&w, 1)) == (1.0, SWARM));
        assert!(w.chronicle.last().unwrap().text.contains("took to the sea, with their land no longer feeding them"));
        w.month += 12 * 2 * YEARS;
        assert_eq!(of_all(&w), 0, "not for ever");
        assert!(w.sims.iter().all(|s| s.death != Some(DeathCause::Drowned)));
    }

    #[test]
    fn boat_raid_caps_food_and_goods_at_galley_hold() {
        let mut got = None;
        for seed in 0..400 {
            let (mut w, a, _) = world(seed);
            let path = [HERE, HERE + 1, HERE + 2, HERE + 3, THERE];
            let ids = (w.tribes[0].id, u32::MAX);
            // Boat raid: ship is None, load well over Hull::Galley.hold() (22.0).
            if let Some(r) = pass(&mut w, &path, ids, &a[..4], None, Load { food: 40.0, goods: 15.0, coin: 10.0, house: None, fine: false }) {
                got = Some((w, r));
                break;
            }
        }
        let (w, r) = got.expect("pirates should eventually take a boat");
        // Uncapped TAKEN * (40 + 15) = 44.0 > 22.0, so scale = 0.5 and kept = 1 - 0.8 * 0.5 = 0.6.
        assert!((r.looted - 16.0).abs() < 1e-4, "food scaled proportionally: {}", r.looted);
        assert!((r.kept - 0.6).abs() < 1e-4, "excess stays with victim: {}", r.kept);
        assert!((r.coin_kept - (1.0 - TAKEN)).abs() < 1e-6, "coin is weightless");
        assert!((w.stats.piracy.loot - (22.0 + TAKEN * 10.0) as f64).abs() < 1e-3, "loot matches hold + coin");
    }

    #[test]
    fn fine_luxury_boat_raid_is_exempt_from_galley_hold() {
        let mut got = None;
        for seed in 0..400 {
            let (mut w, a, _) = world(seed);
            let path = [HERE, HERE + 1, HERE + 2, HERE + 3, THERE];
            let ids = (w.tribes[0].id, u32::MAX);
            if let Some(r) = pass(&mut w, &path, ids, &a[..4], None, Load { food: 0.0, goods: 100.0, coin: 0.0, house: None, fine: true }) {
                got = Some((w, r));
                break;
            }
        }
        let (w, r) = got.expect("pirates should eventually take a boat");
        assert!((r.kept - (1.0 - TAKEN)).abs() < 1e-6, "fine luxuries are not scaled by bulky hold: {}", r.kept);
        assert!((w.stats.piracy.loot - (TAKEN * 100.0) as f64).abs() < 1e-3, "full share of fine value taken");
    }
}
