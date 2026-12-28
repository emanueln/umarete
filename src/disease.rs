//! Sickness: the everyday kind that comes of living in one's own dirt, and
//! epidemics that jump from animals to people and travel from camp to camp.
//!
//! People with fields, or more stores than they can carry, stay in one spot,
//! and waste piles up around them; others shift their huts now and then and
//! leave it behind. The more of it, the more people fall ill. Now and then a
//! new sickness passes from an animal to whoever keeps or hunts it. It needs
//! people who haven't had it, close together: it burns through a crowded camp,
//! dies out in a small one, and goes abroad with gift partners, neighbours and
//! captives. Whoever survives it can't catch it again.
//!
//! The small, the old, the frail, the hungry, the poorly fed and those who live
//! where the climate doesn't suit them die of sickness most. The sick get little done.

use crate::density;
use crate::homes;
use crate::maths::Maths;
use crate::skills;
use crate::camp;
use crate::climate;
use crate::diet;
use crate::genes::Trait;
use crate::herds;
use crate::sim::{DeathCause, Sim, SimId, ages};
use crate::tech::{self, Tech};
use crate::urban;
use crate::world::{ChronicleKind, World, people};
use rand::Rng;
use rand::seq::SliceRandom;
use std::collections::BTreeSet;

/// Monthly chance of falling ill anywhere, and what the worst filth adds.
const EVERYDAY: f32 = 0.01;
const FILTHY: f32 = 0.06;
/// Waste, in person-months, at which half of that shows, and how much is left after a month.
const FILTH_HALF: f32 = 150.0;
const FILTH_LEFT: f32 = 0.9;
/// Chance that everyday sickness kills a middling adult.
const EVERYDAY_FATAL: f32 = 0.01;
/// How much likelier than adults small children, older ones and the old are to die.
const SMALL_CHILD: f32 = 3.0;
const CHILD: f32 = 0.7;
const OLD: f32 = 2.0;
/// Extra danger with a diet that has nothing good in it, and at a month of food debt.
const POOR_DIET: f32 = 1.5;
const HUNGER: f32 = 1.0;
/// How much of the danger is left with a healer near.
const NURSED: f64 = 0.75;
/// The same in the care of a physician.
const PHYSIC_NURSED: f64 = 0.55;
/// Food a healer is paid for looking after someone of another household.
const FEE: f32 = 0.1;
/// Monthly chance that a new sickness jumps to someone, for each month of meat
/// on the hoof they keep, and for each hunter.
const FROM_HERDS: f32 = 8e-6;
const FROM_GAME: f32 = 3e-6;
/// Chance that it is one people have met before.
const KNOWN: f64 = 0.5;
/// Range of how deadly epidemics are for a middling adult, and of the chance
/// that someone ill passes it on to each person in their camp.
const DEADLY: std::ops::Range<f32> = 0.02..0.2;
const CATCHING: std::ops::Range<f32> = 0.05..0.4;
/// How much less people of other camps of the tribe catch it, gift partners
/// abroad, and people of a neighbouring tribe not on bad terms.
const OTHER_CAMP: f32 = 0.1;
const PARTNER: f32 = 0.2;
const NEIGHBOUR: f32 = 0.02;
/// The same for those who met over a journey, and ate and slept under one roof.
const TRAVELLER: f32 = 0.5;
/// Share of their work the sick manage.
pub const ILL_LABOUR: f32 = 0.5;
/// Deaths that make an epidemic worth telling, and one never forgotten.
const NOTABLE: u32 = 5;
const GREAT: u32 = 20;

/// A sickness that passes between people.
#[derive(Clone, Copy, Debug)]
pub struct Strain {
    pub deadly: f32,
    pub catching: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Game,
    Herds,
    Siege(u32),
}

/// One time a strain went around.
#[derive(Clone, Debug)]
pub struct Outbreak {
    pub strain: usize,
    pub start: u32,
    pub end: Option<u32>,
    /// The tribe it began in, and where it came from.
    pub origin: u32,
    pub source: Source,
    pub cases: u32,
    pub deaths: u32,
    pub tribes: BTreeSet<u32>,
}

/// How much of a camp's time is spent tied to one spot: the share of people in
/// farming households, or how far its stores go beyond what it can carry.
fn tied(world: &World, members: &[SimId]) -> f32 {
    let farms = |s: &Sim| !s.fields.is_empty() || s.partner.is_some_and(|p| !world.sim(p).fields.is_empty());
    let adults: Vec<&Sim> = members.iter().map(|&id| world.sim(id)).filter(|s| s.is_adult()).collect();
    let farmers = adults.iter().filter(|s| farms(s)).count() as f32 / adults.len().max(1) as f32;
    farmers.max(camp::overloaded(world, members))
}

/// Chance that a sickness which kills `base` of middling adults kills this person.
pub(crate) fn danger(world: &World, s: &Sim, base: f32, healer: Option<SimId>) -> f32 {
    let age = match s.age {
        a if a < ages::BIRTH + 60 => SMALL_CHILD,
        a if a < ages::ADULT => CHILD,
        a if a < ages::SENESCENCE => 1.0,
        _ => OLD,
    };
    let frail = 1.5 - s.t(Trait::Constitution) / 100.0;
    let fare = 1.0 + POOR_DIET * (1.0 - diet::nourished(s.diet));
    let hunger = 1.0 + HUNGER * s.starvation.clamp(0.0, 1.0);
    let physic = healer.is_some_and(|h| tech::masters(world, world.sim(h), Tech::Physic));
    let care = tech::healed(world, healer, if physic { PHYSIC_NURSED } else { NURSED }) as f32;
    (base * age * frail * fare * hunger * care * climate::frailty(world, s) * homes::spares(s) * crate::servants::nursed(world, s.id)).min(0.9)
}

/// Where skill counts, a household without a healer calls the best in their
/// camp, if the store they live from can pay. One with a healer of its own
/// (`has_healer`) calls only a physician.
fn call_healer(world: &World, s: &Sim, has_healer: bool) -> Option<SimId> {
    if !world.cfg.skills || world.sim(payer(world, s)).store < FEE {
        return None;
    }
    let tribe = world.tribe_index(s.tribe)?;
    let heals = |h: &Sim| h.alive && h.is_adult() && h.camp == s.camp && h.id != s.id && tech::knows(h.knows, Tech::Herbalism);
    let wanted = |h: &Sim| heals(h) && (!has_healer || tech::masters(world, h, Tech::Physic));
    tech::best_healer(world, world.tribes[tribe].members.iter().copied().filter(|&h| wanted(world.sim(h))))
}

/// Whose store someone lives from: that of their network, or for a child their parent's.
pub(crate) fn payer(world: &World, s: &Sim) -> SimId {
    if world.cfg.household_stores {
        return crate::household::hearth(world, s.id);
    }
    let raised = [s.mother, s.father].into_iter().flatten().find(|&p| !s.is_adult() && world.sim(p).alive);
    crate::household::kept(world, raised.unwrap_or(s.id))
}

fn pay(world: &mut World, patient: SimId, healer: SimId) {
    let payer = payer(world, world.sim(patient));
    world.sim_mut(payer).store -= FEE;
    let h = world.sim_mut(healer);
    h.starvation = (h.starvation - FEE).max(-1.0);
    world.stats.healers_paid += 1;
}

/// Someone falls ill: they get little done next month, or die. Returns whether they died.
pub(crate) fn fall_ill(world: &mut World, id: SimId, base: f32, cause: DeathCause) -> bool {
    fall_ill_of(world, id, base, cause, None)
}

/// The same, of a strain if it is one.
fn fall_ill_of(world: &mut World, id: SimId, base: f32, cause: DeathCause, strain: Option<u16>) -> bool {
    let s = world.sim(id);
    let near = tech::best_healer(world, tech::healer_near(world, s).into_iter().chain(crate::living::nursing(world, id)));
    // Whoever has a healer at home may still send for a physician.
    let called = match near {
        Some(h) if !world.cfg.advanced_tech || tech::masters(world, world.sim(h), Tech::Physic) => None,
        _ => call_healer(world, s, near.is_some()),
    };
    let healer = called.or(near);
    let mut danger = danger(world, s, base, healer);
    if crate::academies::on(world) {
        danger *= crate::academies::care(world, id, healer, danger as f64, false) as f32;
    }
    if let Some(h) = healer {
        if called.is_some() {
            pay(world, id, h);
        }
        skills::nurse(world, h);
    }
    let way = crate::diet::row(world, id);
    world.stats.ways[way].ill += 1;
    if crate::ravages::on(world) {
        let extra = u32::from(crate::ravages::slow_recovery(world, id));
        world.sim_mut(id).ill_until = world.sim(id).ill_until.max(world.month + 2 + extra);
    } else {
        world.sim_mut(id).ill_until = world.month + 2;
    }
    let dies = world.disease_rng.gen_bool(danger as f64);
    if dies && crate::godhood::on(world) {
        // While somebody plays a god there is time to ask it for their life.
        crate::godhood::lies_dying(world, id, cause, strain);
        return false;
    }
    if dies {
        world.stats.ways[way].sick_deaths += 1;
        world.kill(id, cause);
    }
    dies
}

/// Someone catches a strain, unless they are ill or have had it. Whoever
/// survives can pass it on next month. Returns whether they caught it.
pub(crate) fn contact(world: &mut World, id: SimId, k: usize) -> bool {
    let caught = world.strains[k].catching * PARTNER;
    let caught = if crate::ravages::on(world) { (caught * crate::ravages::vulnerability(world, id)).min(1.0) } else { caught };
    world.disease_rng.gen_bool(caught as f64) && infect(world, id, world.sim(id).tribe, k)
}

pub(crate) fn infect(world: &mut World, id: SimId, tribe: u32, strain: usize) -> bool {
    let s = world.sim(id);
    if !s.alive || !s.is_born() || s.sick.is_some() || s.immune.contains(&(strain as u16)) {
        return false;
    }
    let died = fall_ill_of(world, id, world.strains[strain].deadly, DeathCause::Epidemic, Some(strain as u16));
    if !died {
        let s = world.sim_mut(id);
        s.sick = Some(strain as u16);
        s.immune.push(strain as u16);
    }
    let lost = died || crate::godhood::dying(world, id);
    if let Some(o) = world.outbreaks.iter_mut().rev().find(|o| o.strain == strain && o.end.is_none()) {
        o.cases += 1;
        o.deaths += lost as u32;
        o.tribes.insert(tribe);
        if died && let Source::Siege(war) = o.source {
            crate::ravages::fever_death(world, id, war);
        }
    }
    true
}

/// A month of sickness everywhere. Every tribe has had its month.
pub fn disease_stage(world: &mut World) {
    if !world.cfg.disease {
        return;
    }
    let camps = camp::all_camps(world);
    everyday(world, &camps);
    spread(world, &camps);
    jump(world, &camps);
    close(world);
}

/// Of the harm that waste can do at worst, how much this much does, 0 to 1.
pub fn foulness(filth: f32) -> f32 {
    filth / (filth + FILTH_HALF)
}

/// Some of last month's waste is gone.
fn rot(world: &mut World) {
    world.land.filth.iter_mut().for_each(|f| *f *= FILTH_LEFT);
}

/// People in a camp leave another month's waste, the more of it the more they
/// are tied to the spot, and the closer together they live.
fn pile_up(world: &mut World, camp: usize, members: &[SimId]) {
    if camp != camp::NO_CAMP {
        let more = tied(world, members) * members.len() as f32 * urban::density_waste(world, members.len()) * urban::rinsed(world, camp);
        world.land.filth[camp] += more;
    }
}

/// A month of waste, where nobody falls ill of it.
pub fn waste(world: &mut World, camps: &[(usize, usize, Vec<SimId>)]) {
    rot(world);
    for (_, camp, members) in camps {
        pile_up(world, *camp, members);
    }
}

/// Waste piles up, and people fall ill of it.
fn everyday(world: &mut World, camps: &[(usize, usize, Vec<SimId>)]) {
    rot(world);
    for (_, camp, members) in camps {
        pile_up(world, *camp, members);
        let filth = if *camp == camp::NO_CAMP { 0.0 } else { urban::effective_filth(world, *camp) };
        let fatal = EVERYDAY_FATAL * urban::deadlier(world, *camp) * density::everyday(world);
        let risk = EVERYDAY + FILTHY * filth / (filth + FILTH_HALF);
        for &id in members {
            let risk = if crate::ravages::on(world) { (risk * crate::ravages::vulnerability(world, id)).min(1.0) } else { risk };
            if world.disease_rng.gen_bool(risk as f64) {
                fall_ill(world, id, fatal, DeathCause::Sickness);
            }
        }
    }
}

/// Everyone ill with a strain may pass it on, and is over it.
fn spread(world: &mut World, camps: &[(usize, usize, Vec<SimId>)]) {
    let sick: Vec<(usize, usize, SimId, usize)> = camps
        .iter()
        .flat_map(|(t, camp, m)| m.iter().map(move |&id| (*t, *camp, id)))
        .filter_map(|(t, camp, id)| world.sim(id).sick.map(|k| (t, camp, id, k as usize)))
        .collect();
    if sick.is_empty() {
        return;
    }
    let away = if crate::ravages::on(world) { crate::ravages::away(world) } else { BTreeSet::new() };
    let strains: BTreeSet<usize> = sick.iter().filter(|s| !away.contains(&s.2)).map(|s| s.3).collect();
    for k in strains {
        let catching = world.strains[k].catching;
        let sick: Vec<_> = sick.iter().filter(|s| s.3 == k && !away.contains(&s.2)).collect();
        for (t, camp, members) in camps {
            let here = sick.iter().filter(|s| s.0 == *t && s.1 == *camp).count() as f32;
            let near = sick.iter().filter(|s| s.0 == *t).count() as f32 - here;
            if here + near == 0.0 {
                continue;
            }
            let close = (catching * urban::contagion(world, *camp)).min(1.0);
            let caught = 1.0 - (1.0 - close).to_the(here) * (1.0 - catching * OTHER_CAMP).to_the(near);
            let tribe = world.tribes[*t].id;
            for &id in members {
                if away.contains(&id) {
                    continue;
                }
                let caught = if crate::ravages::on(world) { (caught * crate::ravages::vulnerability(world, id)).min(1.0) } else { caught };
                if world.disease_rng.gen_bool(caught as f64) {
                    infect(world, id, tribe, k);
                }
            }
        }
        for &&(t, _, id, _) in &sick {
            for p in world.sim(id).gift_partners.iter().map(|g| g.partner).collect::<Vec<_>>() {
                // A gift partner over the sea is only met while boats cross it.
                let caught = catching * PARTNER;
                let caught = if crate::ravages::on(world) { (caught * crate::ravages::vulnerability(world, p)).min(1.0) } else { caught };
                if !away.contains(&p) && world.disease_rng.gen_bool(caught as f64) && world.tribe_index(world.sim(p).tribe).is_none_or(|o| o == t || world.in_touch(t, o)) {
                    infect(world, p, world.sim(p).tribe, k);
                }
            }
            let own = world.tribes[t].id;
            for other in world.neighbouring_tribes(&world.tribes[t].cells, own) {
                if world.relation(own, other) < 0.0
                    || !crate::ravages::on(world) && !world.disease_rng.gen_bool((catching * NEIGHBOUR) as f64)
                {
                    continue;
                }
                let met = world.tribe_index(other).and_then(|o| world.tribes[o].members.choose(&mut world.disease_rng).copied());
                if let Some(met) = met {
                    if crate::ravages::on(world) {
                        let caught = (catching * NEIGHBOUR * crate::ravages::vulnerability(world, met)).min(1.0);
                        if !away.contains(&met) && world.disease_rng.gen_bool(caught as f64) {
                            infect(world, met, other, k);
                        }
                    } else {
                        infect(world, met, other, k);
                    }
                }
            }
        }
    }
    // Carriers bring it home, or to those they barter with.
    if world.cfg.trade {
        for (a, b) in world.trade_contacts.clone() {
            for (ill, other) in [(a, b), (b, a)] {
                if away.contains(&ill) || away.contains(&other) {
                    continue;
                }
                let Some(k) = sick.iter().find(|s| s.2 == ill).map(|s| s.3) else { continue };
                let catching = world.strains[k].catching * TRAVELLER;
                let catching = if crate::ravages::on(world) { catching * crate::ravages::vulnerability(world, other) } else { catching };
                if world.disease_rng.gen_bool(catching.min(1.0) as f64) && infect(world, other, world.sim(other).tribe, k) {
                    world.stats.trade.disease_carried += 1;
                }
            }
        }
    }
    for (_, _, id, _) in sick {
        if !away.contains(&id) || world.month + 1 >= world.sim(id).ill_until {
            world.sim_mut(id).sick = None;
        }
    }
}

/// Now and then someone catches something from an animal.
fn jump(world: &mut World, camps: &[(usize, usize, Vec<SimId>)]) {
    let jumps = density::jumps(world);
    for (t, _, members) in camps {
        let tribe = world.tribes[*t].id;
        for &id in members {
            let s = world.sim(id);
            let herds = FROM_HERDS * jumps * herds::meat(&s.herd);
            let game = if s.is_adult() && s.sources[diet::GAME] > 1.0 / 3.0 { FROM_GAME } else { 0.0 };
            if herds + game <= 0.0 || !world.disease_rng.gen_bool((herds + game).min(1.0) as f64) {
                continue;
            }
            let from_herds = world.disease_rng.gen_range(0.0..herds + game) < herds;
            let strain = if !world.strains.is_empty() && { let known = density::met_before(world, KNOWN); world.disease_rng.gen_bool(known) } {
                let k = crate::maths::pick(&mut world.disease_rng, world.strains.len());
                density::back_again(world, k);
                k
            } else {
                let strain = Strain { deadly: world.disease_rng.gen_range(DEADLY), catching: world.disease_rng.gen_range(CATCHING) };
                world.strains.push(strain);
                world.strains.len() - 1
            };
            begin(world, id, tribe, strain, if from_herds { Source::Herds } else { Source::Game });
        }
    }
}

pub(crate) fn begin(world: &mut World, id: SimId, tribe: u32, strain: usize, source: Source) {
    if !world.outbreaks.iter().any(|o| o.strain == strain && o.end.is_none()) {
        let start = world.month;
        world.outbreaks.push(Outbreak { strain, start, end: None, origin: tribe, source, cases: 0, deaths: 0, tribes: BTreeSet::new() });
    }
    infect(world, id, tribe, strain);
}

/// Epidemics that nobody carries any more are over, and the worst are told of.
fn close(world: &mut World) {
    let open: Vec<usize> = (0..world.outbreaks.len()).filter(|&i| world.outbreaks[i].end.is_none()).collect();
    if open.is_empty() {
        return;
    }
    let carried: BTreeSet<u16> = world.population().filter_map(|s| s.sick).collect();
    for i in open {
        if carried.contains(&(world.outbreaks[i].strain as u16)) {
            continue;
        }
        world.outbreaks[i].end = Some(world.month);
        let o = world.outbreaks[i].clone();
        if o.deaths < NOTABLE {
            continue;
        }
        let origin = match o.source {
            Source::Herds => format!("the {} caught from their herds", people(o.origin)),
            Source::Game => format!("that began among the {}", people(o.origin)),
            Source::Siege(_) => format!("that began at a siege among the {}", people(o.origin)),
        };
        let reach = if o.tribes.len() > 1 { format!(", across {} peoples", o.tribes.len()) } else { String::new() };
        let months = world.month.saturating_sub(o.start);
        let span = match months {
            0..12 => String::new(),
            12..24 => " over a year".to_string(),
            _ => format!(" over {} years", months / 12),
        };
        let text = format!("A sickness {origin} killed {} of the {} who fell ill{span}{reach}", o.deaths, o.cases);
        world.chronicle(ChronicleKind::Sickness, if o.deaths >= GREAT { 3 } else { 2 }, o.origin, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// A tribe of 40 adults in one camp, or in ten.
    fn world(camps: usize) -> (World, Vec<SimId>) {
        let cfg = Config {
            capacity: 400.0,
            starting_population: 40,
            depletion: true,
            camps: true,
            fire: false,
            husbandry: true,
            nutrition: true,
            disease: true,
            ..Config::bare()
        };
        let mut w = World::new(cfg, 5);
        let m = w.tribes[0].members.clone();
        for (i, &id) in m.iter().enumerate() {
            for t in Trait::ALL {
                w.sim_mut(id).traits.set(t, 50.0);
            }
            w.sim_mut(id).camp = i % camps;
        }
        w.strains.push(Strain { deadly: 0.0, catching: 0.2 });
        (w, m)
    }

    #[test]
    fn the_chronicle_tells_how_many_years_a_sickness_lasted() {
        for (months, span) in [(11, ""), (12, " over a year"), (23, " over a year"), (24, " over 2 years"), (539, " over 44 years")] {
            let (mut w, m) = world(1);
            w.month = 6;
            begin(&mut w, m[0], 0, 0, Source::Game);
            w.sim_mut(m[0]).sick = None;
            let outbreak = &mut w.outbreaks[0];
            (outbreak.deaths, outbreak.cases) = (NOTABLE, 40);
            outbreak.tribes.insert(1);
            w.month += months;
            close(&mut w);
            assert_eq!(w.chronicle.last().unwrap().text,
                format!("A sickness that began among the {{t0}} killed {NOTABLE} of the 40 who fell ill{span}, across 2 peoples"));
        }
    }

    /// People a harmless strain reaches when one of them catches it.
    fn reach(camps: usize) -> f32 {
        let mut cases = 0;
        for _ in 0..20 {
            let (mut w, m) = world(camps);
            w.month = 1;
            let first = m[w.outbreaks.len()];
            begin(&mut w, first, 0, 0, Source::Herds);
            while w.outbreaks[0].end.is_none() {
                disease_stage(&mut w);
                w.month += 1;
            }
            cases += w.outbreaks[0].cases;
        }
        cases as f32 / 20.0
    }

    #[test]
    fn epidemics_need_people_close_together_and_burn_out() {
        let (together, apart) = (reach(1), reach(10));
        assert!(together > 30.0 && apart < 0.7 * together, "{together} {apart}");
    }

    #[test]
    fn whoever_feeds_the_sick_pays_their_healer() {
        let paid = |belonging: bool| {
            // Every tribe has had its month by the time anyone falls ill.
            let (mut w, m) = world(1);
            w.cfg.belonging = belonging;
            w.sim_mut(m[0]).patron = Some(m[1]);
            (w.sim_mut(m[0]).store, w.sim_mut(m[1]).store) = (0.0, 10.0);
            pay(&mut w, m[0], m[2]);
            [w.sim(m[0]).store, w.sim(m[1]).store]
        };
        assert_eq!((paid(true), paid(false)), ([0.0, 10.0 - FEE], [-FEE, 10.0]));
    }

    #[test]
    fn nobody_catches_the_same_sickness_twice() {
        let (mut w, m) = world(1);
        begin(&mut w, m[0], 0, 0, Source::Game);
        assert_eq!((w.sim(m[0]).sick, w.outbreaks[0].cases), (Some(0), 1));
        w.sim_mut(m[0]).sick = None;
        infect(&mut w, m[0], 0, 0);
        assert_eq!((w.sim(m[0]).sick, w.outbreaks[0].cases), (None, 1));
    }

    #[test]
    fn people_tied_to_one_spot_live_in_their_own_dirt() {
        let filth = |grain: f32| {
            let (mut w, m) = world(1);
            for _ in 0..60 {
                m.iter().for_each(|&id| w.sim_mut(id).grain = grain);
                disease_stage(&mut w);
                w.month += 1;
            }
            (w.land.filth[0], w.stats.ways.iter().map(|x| x.ill).sum::<u32>())
        };
        let (light, laden) = (filth(1.0), filth(20.0));
        assert_eq!(light.0, 0.0, "they shift their huts");
        assert!(laden.0 > 100.0 && laden.1 > 2 * light.1, "{light:?} {laden:?}");
    }

    #[test]
    fn the_small_the_hungry_and_the_poorly_fed_are_in_most_danger() {
        let (mut w, m) = world(1);
        let base = danger(&w, w.sim(m[0]), 0.1, None);
        let mut with = |change: &dyn Fn(&mut Sim)| {
            let before = w.sim(m[0]).clone();
            change(w.sim_mut(m[0]));
            let d = danger(&w, w.sim(m[0]), 0.1, None);
            *w.sim_mut(m[0]) = before;
            d
        };
        assert!((with(&|s| s.age = ages::BIRTH + 5) - 3.0 * base).abs() < 1e-5);
        assert!(with(&|s| s.diet = 0.15) > 1.8 * base);
        assert!(with(&|s| s.starvation = 1.0) > 1.9 * base);
        assert!(with(&|s| s.traits.set(Trait::Constitution, 100.0)) < 0.6 * base);
    }

    #[test]
    fn herds_bring_sickness_and_the_sick_work_less() {
        let (mut w, m) = world(1);
        w.sim_mut(m[0]).herd = [1e6, 0.0, 0.0];
        disease_stage(&mut w);
        assert!(w.outbreaks[0].source == Source::Herds && w.outbreaks[0].origin == w.tribes[0].id);
        w.month += 1;
        w.sim_mut(m[1]).ill_until = 2;
        w.sim_mut(m[2]).ill_until = 0;
        w.activate(0);
        crate::life::set_labour(&mut w);
        assert_eq!((w.sim(m[1]).labour, w.sim(m[2]).labour), (ILL_LABOUR, 1.0));
        assert!(w.sim(m[1]).sits_out);
    }
}
