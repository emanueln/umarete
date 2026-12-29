//! Satraps, and the grain that feeds a seat.
//!
//! `realms` already gives a large realm its provinces. Each has a governor who collects for the
//! ruler, keeps some of it and pays a guard; each remembers its own tongue, customs and gods, and
//! rises when harsh or foreign rule weighs on it more than lenient rule and marriages bind it. This
//! module adds what a governor does with the post.
//!
//! **Holding back.** The further the court, the less it sees of the books. A grasping governor who
//! owes the ruler little holds back more of the ruler's share than the custom allows.
//!
//! **A following of their own.** A governor with ambition spends some of what they have on the
//! great of the province and on its fighters. Some of those who eat at the governor's table come
//! to look to the governor before the ruler. Those fighters stand with the governor if the province
//! rises.
//!
//! **Marching on the seat.** When the ruler is new, a child or beaten, or the stores are empty and
//! people hungry, a governor with a following may think the seat should be theirs, and go to war
//! for it (see `civil`) instead of going their own way.
//!
//! **The grain of the provinces.** A large seat cannot feed itself from its own fields. Twice a
//! year, where its hearths are short, the ruler has the governors send what their provinces can
//! spare, over the road or the sea. Bandits, pirates and tolls take their share on the way. A
//! province that has risen, a governor who has marched on the seat, a siege at either end or sea
//! with no boats to cross it stop it. What is taken counts against the ruler in the province.
//!
//! Rolls are on `World::satraps_rng`. `--no-satraps` turns it all off.

use crate::civil::{self, Spark};
use crate::genes::Trait;
use crate::sim::SimId;
use crate::world::{ChronicleKind, World, people, person};
use crate::{household, nobility, realms, sieges, social, specialists, trade, warbands};
use rand::Rng;
use std::collections::BTreeMap;

/// How much more of the ruler's share a grasping governor with no loyalty holds back at the far
/// end of a road no word comes down.
const HOLDS_BACK: f32 = 0.6;
/// Months of food a governor keeps for their own hearth before giving any away, and the share of
/// the rest the most ambitious give in a year.
const RESERVE: f32 = 6.0;
const LAVISH: f32 = 0.3;
/// Least worth giving at all, and the gift that wins over half of those it can.
const LEAST: f32 = 0.5;
const WON: f32 = 1.5;
/// What a fighter sworn to the governor counts for in a rising, next to anybody else there.
const FIGHTS: f32 = 2.0;
/// Fewest sworn to a governor who would follow them to the seat, and the yearly chance that one
/// with every local behind them and all the ambition goes, before their nerve is asked.
const FEW: f32 = 3.0;
const MARCH: f64 = 0.3;

/// Months between sailings, and the grown people at a seat that make it a city.
const SAILINGS: u32 = 6;
const CITY: usize = 40;
/// What it takes to send for grain at all, of what a chief has to rule with (see `realms::means`).
const ORGANISED: f32 = 0.7;
/// Months of food each mouth at the seat should have in hand, what each mouth in a province keeps
/// back, and the share of the rest that can be asked for.
const LARDER: f32 = 3.0;
const KEEP: f32 = 4.0;
const ASKED: f32 = 0.5;
/// Share that spoils or is eaten on the way.
const ROAD: f32 = 0.1;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// Food governors kept of the ruler's share past the custom, and gave to the great and the fighters.
    pub held_back: f64,
    pub given: f64,
    /// People who took a governor for their patron, and governors who went to war for the seat.
    pub sworn: u32,
    pub marches: u32,
    /// Grain asked of the provinces for the seat, sent on, and come to the seat's hearths.
    pub shipments: u32,
    pub asked: f64,
    pub sent: f64,
    pub came: f64,
    /// Shipments robbed on the way, and those that could not go.
    pub robbed: u32,
    pub cut: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.satraps && world.cfg.realms
}

/// Whether someone looks to the governor before the ruler.
fn sworn(world: &World, id: SimId, governor: SimId, ruler: SimId) -> bool {
    social::patrons_of(world, id).find(|&p| p == governor || p == ruler) == Some(governor)
}

fn armed(world: &World, id: SimId) -> bool {
    specialists::is_fighter(world.sim(id)) || warbands::of(world, id).is_some()
}

/// Share of the ruler's part of the dues that stays with the governor, after `usual`. Returns what
/// was held back past that, which the caller adds.
pub(crate) fn holds_back(world: &mut World, governor: SimId, word: f32, usual: f32, paid: f32) -> f32 {
    let s = world.sim(governor);
    let grasping = s.t(Trait::Ambition) / 100.0 * (1.0 - s.t(Trait::Loyalty) / 100.0);
    let more = (1.0 - usual) * HOLDS_BACK * grasping * (1.0 - word).clamp(0.0, 1.0) * paid;
    world.stats.satraps.held_back += more as f64;
    more
}

/// A governor spends on the great and the fighters of the province. Some of them come to look to
/// the governor before the ruler.
pub(crate) fn keeps_table(world: &mut World, governor: SimId, ruler: SimId, locals: &[SimId]) {
    let hearth = household::owner(world, governor);
    let s = world.sim(governor);
    let purse = (world.sim(hearth).store - RESERVE).max(0.0) * LAVISH * s.t(Trait::Ambition) / 100.0;
    if purse < LEAST {
        return;
    }
    let weight = |id: SimId| {
        let x = world.sim(id);
        let fit = id != governor && id != ruler && x.alive && x.is_adult() && !x.is_bound(world.month) && household::owner(world, id) != hearth;
        let great = nobility::noble(world, id) || x.rank >= 0.55;
        if !fit || !great && !armed(world, id) { 0.0 } else { 1.0 + armed(world, id) as u8 as f32 + x.rank.clamp(0.0, 1.0) }
    };
    let guests: Vec<(SimId, f32)> = locals.iter().map(|&id| (id, weight(id))).filter(|x| x.1 > 0.0).collect();
    let all: f32 = guests.iter().map(|x| x.1).sum();
    if all <= 0.0 {
        return;
    }
    world.sim_mut(hearth).store -= purse;
    world.stats.satraps.given += purse as f64;
    for (id, w) in guests {
        let gift = purse * w / all;
        household::put(world, id, gift);
        let x = world.sim_mut(id);
        x.gratitude = (x.gratitude + gift).min(1.0);
        if sworn(world, id, governor, ruler) || social::would_cycle(world, id, governor) {
            continue;
        }
        let won = gift / (gift + WON) * (1.0 - 0.5 * world.sim(id).t(Trait::Loyalty) / 100.0);
        if world.satraps_rng.gen_bool(won.clamp(0.0, 1.0) as f64) {
            social::change_patron(world, id, Some(governor));
            world.stats.satraps.sworn += 1;
        }
    }
}

/// What the fighters sworn to the governor add to the province's side in a rising.
pub(crate) fn behind(world: &World, governor: SimId, ruler: Option<SimId>, locals: &[SimId]) -> f32 {
    let Some(ruler) = ruler else { return 0.0 };
    (FIGHTS - 1.0) * locals.iter().filter(|&&id| id != governor && armed(world, id) && sworn(world, id, governor, ruler)).count() as f32
}

/// In a bad time for the ruler, a governor with a following may go to war for the seat. Returns
/// whether it came to that. The tribe is the active one.
pub(crate) fn marches(world: &mut World, governor: SimId, ruler: SimId, locals: &[SimId], drive: f32, bad_time: bool, province: &str) -> bool {
    if !bad_time || !civil::on(world) || locals.is_empty() {
        return false;
    }
    let following = locals.iter().filter(|&&id| id != governor && sworn(world, id, governor, ruler)).count() as f32;
    if following < FEW {
        return false;
    }
    let chance = MARCH * (drive.clamp(0.0, 1.0) * following / locals.len() as f32) as f64;
    if !world.satraps_rng.gen_bool(chance.clamp(0.0, 1.0)) {
        return false;
    }
    let was = world.tribe.state.regime;
    if !civil::takes_up_arms(world, Spark::Succession, ruler, governor, was) {
        return false;
    }
    world.stats.satraps.marches += 1;
    let id = world.tribe.id;
    let text = format!("{}, governor of {province}, marched on the seat of the {} to take it from {}", person(governor), people(id), person(ruler));
    world.chronicle(ChronicleKind::War, 3, id, text);
    true
}

/// Who eats at each hearth among some people, by hearth.
fn hearths(world: &World, people: impl Iterator<Item = SimId>) -> BTreeMap<SimId, f32> {
    let mut at = BTreeMap::new();
    for id in people {
        *at.entry(household::owner(world, id)).or_insert(0.0) += 1.0;
    }
    at
}

pub(crate) fn month(world: &mut World) {
    if !on(world) || world.month % SAILINGS != SAILINGS - 1 {
        return;
    }
    for i in 0..world.tribes.len() {
        world.tribes[i].realm.fed = 0.0;
        feed_the_seat(world, i);
    }
}

/// Twice a year the seat of tribe `i` sends for grain where its hearths are short. Between tribes' months.
fn feed_the_seat(world: &mut World, i: usize) {
    let t = &world.tribes[i];
    let (Some(seat), Some(ruler)) = (t.realm.seat, t.chief.filter(|&c| world.sim(c).alive)) else { return };
    if t.realm.provinces.is_empty() || t.outcast.is_some() || realms::means(world, t) < ORGANISED {
        return;
    }
    let here: Vec<SimId> = world.tribe_population(t).filter(|s| s.alive && s.camp == seat).map(|s| s.id).collect();
    if here.iter().filter(|&&id| world.sim(id).is_adult()).count() < CITY {
        return;
    }
    let short: Vec<(SimId, f32)> = hearths(world, here.into_iter()).into_iter()
        .map(|(h, mouths)| (h, (mouths * LARDER - world.sim(h).store).max(0.0))).filter(|x| x.1 > 0.0).collect();
    let wanted: f32 = short.iter().map(|x| x.1).sum();
    let (mut need, mut came) = (wanted, 0.0);
    for k in 0..world.tribes[i].realm.provinces.len() {
        if need <= 0.0 {
            break;
        }
        let t = &world.tribes[i];
        let p = &t.realm.provinces[k];
        if world.cfg.soldier_dues && p.service.soldiers { continue; }
        let Some(governor) = p.governor.filter(|&g| {
            let s = world.sim(g);
            g != ruler && s.alive && t.members.contains(&g) && s.is_adult() && !s.is_bound(world.month) && p.cells.contains(&s.camp)
        }) else { continue };
        if p.cells.contains(&seat) {
            continue;
        }
        let from = world.sim(governor).camp;
        let locals: Vec<SimId> = world.tribe_population(t).filter(|s| s.alive && p.cells.contains(&s.camp)).map(|s| s.id).collect();
        let exempt = household::owner(world, governor);
        let spare: Vec<(SimId, f32)> = hearths(world, locals.iter().copied()).into_iter()
            .filter(|&(h, _)| h != exempt).map(|(h, mouths)| (h, (world.sim(h).store - mouths * KEEP).max(0.0))).filter(|x| x.1 > 0.0).collect();
        let all: f32 = spare.iter().map(|x| x.1).sum();
        let asked = need.min(all * ASKED);
        if asked < 1.0 {
            continue;
        }
        world.stats.satraps.asked += asked as f64;
        let marched = t.civil_war.as_ref().is_some_and(|w| w.sides[1].contains(&governor));
        if marched || sieges::shut(world, from) || sieges::shut(world, seat) {
            world.stats.satraps.cut += 1;
            continue;
        }
        let word = realms::word(t, from);
        let skim = holds_back(world, governor, word, 0.0, asked);
        let load = asked - skim;
        let (went, kept, robbed) = if trade::on(world) {
            let porters = trade::porters(world, i, from, load, None);
            let passage = trade::escort_shipment(world, i, i, from, seat, &porters, load, trade::Cargo::Tribute);
            (passage.went && !porters.is_empty(), passage.kept, passage.robbed_by.is_some())
        } else {
            (true, 1.0, false)
        };
        if !went {
            world.stats.satraps.held_back -= skim as f64;
            world.stats.satraps.cut += 1;
            continue;
        }
        for (h, x) in spare {
            world.sim_mut(h).store -= asked * x / all;
        }
        household::put(world, governor, skim);
        let delivered = load * kept * (1.0 - ROAD);
        let adults = locals.iter().filter(|&&id| world.sim(id).is_adult()).count();
        world.tribes[i].realm.provinces[k].annona += asked / adults.max(1) as f32;
        world.stats.satraps.shipments += 1;
        world.stats.satraps.sent += load as f64;
        world.stats.satraps.robbed += robbed as u32;
        need -= asked;
        came += delivered;
    }
    if came <= 0.0 {
        return;
    }
    for &(h, x) in &short {
        household::put(world, h, came * x / wanted);
    }
    world.stats.satraps.came += came as f64;
    let realm = &mut world.tribes[i].realm;
    realm.fed = came;
    if realm.fed_since.is_none() {
        realm.fed_since = Some(world.month);
        let id = world.tribes[i].id;
        let text = format!("{} could no longer feed their seat from its own fields, and had grain sent from the provinces", person(ruler));
        world.chronicle(ChronicleKind::Tribe, 2, id, text);
    }
}

pub(crate) const CSV_HEAD: &str = ",satrap_held_back,satrap_given,satrap_sworn,satrap_marches,annona_shipments,annona_asked,annona_sent,annona_came,annona_robbed,annona_cut";

impl Tally {
    pub(crate) fn csv(&self) -> String {
        format!(",{:.2},{:.2},{},{},{},{:.2},{:.2},{:.2},{},{}", self.held_back, self.given, self.sworn, self.marches, self.shipments, self.asked, self.sent, self.came, self.robbed, self.cut)
    }
}

pub(crate) fn report(worlds: &[World]) {
    for w in worlds.iter().filter(|w| on(w)) {
        let t = &w.stats.satraps;
        println!("Satraps (seed {}): governors held back {:.0} food past their due and gave {:.0} to the great and the fighters; {} took a governor for their patron, {} governors went to war for the seat",
            w.seed, t.held_back, t.given, t.sworn, t.marches);
        println!("Grain for the seat: {} shipments, {:.0} asked, {:.0} sent and {:.0} came; {} robbed on the way, {} stopped", t.shipments, t.asked, t.sent, t.came, t.robbed, t.cut);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::world::Config;

    /// Tribe 0 rules tribe 1 as a province from a seat at parcel 0. Everyone in tribe 1 is at parcel 8.
    pub(crate) fn realm() -> World {
        let cfg = Config { realms: true, satraps: true, camps: true, founding_tribes: 2, starting_population: 40, across_km: 32.0, ..Config::bare() };
        let mut w = World::new(cfg, 23);
        for i in 0..2 {
            let home = i * 8;
            w.tribes[i].cells = (home..home + 8).collect();
            w.land.owner[home..home + 8].fill(i as u32);
            w.tribes[i].chief = Some(w.tribes[i].members[0]);
            for id in w.tribes[i].members.clone() {
                w.sim_mut(id).camp = home;
                w.sim_mut(id).age = 30 * 12;
            }
        }
        realms::seats(&mut w);
        realms::province(&mut w, 0, 1, true);
        let ruler = w.tribes[0].chief.unwrap();
        crate::intertribal::take_in(&mut w, 1, 0, ruler, true);
        w
    }

    fn governor(w: &World) -> SimId {
        w.tribes[0].realm.provinces[0].governor.unwrap()
    }

    #[test]
    fn the_far_and_the_grasping_hold_back_more() {
        let mut w = realm();
        let g = governor(&w);
        let held = |w: &mut World, ambition: f32, word: f32| {
            w.sim_mut(g).traits.set(Trait::Ambition, ambition);
            w.sim_mut(g).traits.set(Trait::Loyalty, 20.0);
            holds_back(w, g, word, 0.25, 10.0)
        };
        assert_eq!(held(&mut w, 0.0, 0.0), 0.0);
        assert!(held(&mut w, 90.0, 0.2) > held(&mut w, 90.0, 0.8));
        assert_eq!(held(&mut w, 90.0, 1.0), 0.0);
        w.cfg.satraps = false;
        assert!(!on(&w));
    }

    #[test]
    fn a_generous_table_wins_the_fighters_over() {
        let mut w = realm();
        let (g, ruler) = (governor(&w), w.tribes[0].chief.unwrap());
        let locals: Vec<SimId> = w.tribes[0].members.iter().copied().filter(|&id| w.sim(id).camp == 8).collect();
        for &id in &locals[1..] {
            let s = w.sim_mut(id);
            (s.role, s.patron) = (Some(specialists::Role::Fighter), Some(ruler));
        }
        w.sim_mut(g).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(g).patron = Some(ruler);
        assert_eq!(behind(&w, g, Some(ruler), &locals), 0.0);
        w.activate(0);
        for _ in 0..10 {
            let hearth = household::owner(&w, g);
            w.sim_mut(hearth).store = 200.0;
            keeps_table(&mut w, g, ruler, &locals);
        }
        assert!(w.stats.satraps.given > 0.0 && w.stats.satraps.sworn > 0);
        let fighters = locals.iter().filter(|&&id| id != g && sworn(&w, id, g, ruler)).count();
        assert_eq!(behind(&w, g, Some(ruler), &locals), fighters as f32);
        assert!(locals.iter().any(|&id| w.sim(id).patron == Some(g)));
        assert_eq!(behind(&w, g, None, &locals), 0.0);
    }

    #[test]
    fn only_a_governor_with_a_following_marches_and_only_in_a_bad_time() {
        let mut w = realm();
        w.cfg.civil_war = true;
        let (g, ruler) = (governor(&w), w.tribes[0].chief.unwrap());
        let locals: Vec<SimId> = w.tribes[0].members.iter().copied().filter(|&id| w.sim(id).camp == 8).collect();
        w.activate(0);
        let rng = w.satraps_rng.clone();
        assert!(!marches(&mut w, g, ruler, &locals, 1.0, true, "the hills"), "nobody follows them");
        for &id in &locals[1..6] {
            w.sim_mut(id).patron = Some(g);
        }
        assert!(!marches(&mut w, g, ruler, &locals, 1.0, false, "the hills"), "the ruler is secure");
        assert_eq!(w.satraps_rng, rng);
        let mut tried = 0;
        for _ in 0..50 {
            let before = w.satraps_rng.get_word_pos();
            marches(&mut w, g, ruler, &locals, 1.0, true, "the hills");
            tried += (w.satraps_rng.get_word_pos() > before) as u32;
        }
        assert!(tried > 0, "a following and a bad time put it to the roll");
    }

    #[test]
    fn a_hungry_seat_is_fed_from_the_province_unless_it_is_cut_off() {
        let run = |siege: bool| {
            let mut w = realm();
            w.cfg.tech_eras = false;
            let seat = w.tribes[0].realm.seat.unwrap();
            for id in w.tribes[0].members.clone() {
                let at = w.sim(id).camp;
                w.sim_mut(id).store = if at == seat { 0.0 } else { 30.0 };
            }
            if siege {
                let by = w.tribes[1].id;
                let leader = w.tribes[0].members[1];
                w.sieges.push(sieges::Siege { by, on: 0, cell: seat, leader, party: Vec::new(), strong: 0, since: 0, aim: sieges::Aim::Land });
            }
            w.month = SAILINGS - 1;
            let before: f32 = w.tribes[0].members.iter().filter(|&&id| w.sim(id).camp == seat).map(|&id| w.sim(id).store).sum();
            month(&mut w);
            let after: f32 = w.tribes[0].members.iter().filter(|&&id| w.sim(id).camp == seat).map(|&id| w.sim(id).store).sum();
            (after - before, w.stats.satraps, w.tribes[0].realm.provinces[0].annona)
        };
        let (fed, tally, taken) = run(false);
        assert!(fed > 0.0 && tally.shipments == 1 && taken > 0.0, "{fed} {tally:?}");
        assert!(tally.came <= tally.sent && tally.sent <= tally.asked);
        let (fed, tally, taken) = run(true);
        assert_eq!((fed, tally.shipments, tally.cut, taken), (0.0, 0, 1, 0.0));
    }

    #[test]
    fn the_governors_hearth_is_spared_even_when_a_spouse_keeps_the_store() {
        let mut w = realm();
        w.cfg.tech_eras = false;
        w.cfg.household_stores = true;
        let g = governor(&w);
        let spouse = w.tribes[0].members.iter().copied().find(|&id| id != g && w.sim(id).camp == 8).unwrap();
        w.sim_mut(g).sex = crate::sim::Sex::Female;
        w.sim_mut(g).partner = Some(spouse);
        w.sim_mut(spouse).sex = crate::sim::Sex::Male;
        w.sim_mut(spouse).partner = Some(g);
        assert_eq!(household::owner(&w, g), spouse);
        for id in w.tribes[0].members.clone() {
            w.sim_mut(id).store = if id == spouse { 100.0 } else { 0.0 };
        }
        w.month = SAILINGS - 1;
        month(&mut w);
        assert_eq!(w.stats.satraps.asked, 0.0);
        assert_eq!(w.sim(spouse).store, 100.0);
    }

    #[test]
    fn a_small_seat_or_a_bare_province_sends_for_nothing() {
        let mut w = realm();
        w.cfg.tech_eras = false;
        let seat = w.tribes[0].realm.seat.unwrap();
        for id in w.tribes[0].members.clone() {
            w.sim_mut(id).store = 0.0;
        }
        w.month = SAILINGS - 1;
        w.tribes[0].realm.fed = 10.0;
        let rng = w.satraps_rng.clone();
        month(&mut w);
        assert_eq!(w.tribes[0].realm.fed, 0.0);
        assert_eq!((w.stats.satraps, &w.satraps_rng), (Tally::default(), &rng));
        // Too few at the seat.
        let away: Vec<SimId> = w.tribes[0].members.iter().copied().filter(|&id| w.sim(id).camp == seat).skip(10).collect();
        for id in away {
            w.sim_mut(id).camp = 3;
        }
        for id in w.tribes[0].members.clone() {
            w.sim_mut(id).store = 30.0;
        }
        let seated: Vec<SimId> = w.tribes[0].members.iter().copied().filter(|&id| w.sim(id).camp == seat).collect();
        for id in seated {
            w.sim_mut(id).store = 0.0;
        }
        month(&mut w);
        assert_eq!(w.stats.satraps, Tally::default());
    }
}
