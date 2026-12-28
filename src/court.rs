//! Thieves at court: those a chief feeds and trusts, who help themselves.
//!
//! A chief's scribe, priest, smith and fighters, and the grown family who live at
//! the same hearth, are near everything the chief has: the store, the grain and the
//! coin, tolls among it (see `tolls`). The grasping and the aggrieved take a little
//! at a time. Whoever keeps the records can hide it best.
//!
//! It adds up, and in the end it shows: sooner to a clever chief, or one with an
//! honest scribe. Then the chief has someone taken to task for all of it at once.
//! It may be the wrong one, for whoever did it has every reason to point at somebody
//! else. The guilty lose their place and answer for it like any thief, but harder;
//! some get wind of it first, and are gone with what they have.
//!
//! Everything here draws from `World::vice_rng`, but for trials.

use crate::letters;
use crate::camp;
use crate::crime::{self, Deed, Verdict};
use crate::culture;
use crate::genes::Trait;
use crate::sim::SimId;
use crate::specialists::{self, Role};
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, World, person};
use rand::Rng;

/// Monthly chance that the most grasping, with nothing to hold them back, take
/// something, and what a grievance adds.
const RATE: f32 = 0.1;
const AGGRIEVED: f32 = 0.3;
/// How much readier someone is who has done it before.
const USED_TO_IT: f32 = 1.5;
/// Share of what the chief has that they take, and the most in a month. A chief
/// with less than this has nothing to steal.
const SHARE: f32 = 0.05;
const MOST: f32 = 1.5;
const RICH: f32 = 4.0;
/// How near each is to it, next to the family.
const SCRIBES: f32 = 1.5;
const FIGHTERS: f32 = 0.7;
/// Monthly chance that it shows for each month of food gone, for a chief of usual
/// wits, how much an honest scribe adds and a thieving one leaves of it, and the most.
const SHOWS: f32 = 0.02;
const HONEST_SCRIBE: f32 = 1.5;
const COOKED: f32 = 0.5;
const MOST_LIKELY: f32 = 0.35;
/// Less than this nobody ever misses.
const MISSED: f32 = 0.5;
/// Chance that someone else is blamed, and that whoever did it is gone in time.
const FRAMED: f32 = 0.25;
const FLEES: f32 = 0.35;
/// Grudges over it, and sums worth telling of far and wide.
const BETRAYED: f32 = 0.8;
const NOTABLE: f32 = 5.0;

/// What someone has had of a chief so far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skim {
    pub chief: SimId,
    pub total: f32,
    pub since: u32,
}

/// What came of it, over a run. Sums are in months of food.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub times: u32,
    pub taken: f32,
    /// People who did it, and how often it came out.
    pub thieves: u32,
    pub found_out: u32,
    /// Those convicted who had done it, and who hadn't, those who were gone in time, and
    /// those who were let off.
    pub convicted: u32,
    pub framed: u32,
    pub fled: u32,
    pub let_off: u32,
    /// Chief granary skims counted separately from court thieves so outcomes match `found_out`.
    pub chief_times: u32,
    pub chief_taken: f32,
    pub chief_found: u32,
}

pub fn on(world: &World) -> bool {
    world.cfg.embezzlement && world.cfg.crime
}

/// Those near a chief's store: whoever lives at their table, and the grown family at
/// their hearth.
fn court(world: &World, chief: SimId) -> Vec<SimId> {
    let c = world.sim(chief);
    let family = |x: SimId| c.children.contains(&x) || c.partner == Some(x) || c.wives.contains(&x);
    let near = |&x: &SimId| {
        let s = world.sim(x);
        x != chief && s.alive && s.is_adult() && !s.sits_out && s.bond.is_none() && !s.is_bound(world.month) && (s.retainer_of == Some(chief) || family(x)) && camp::within_reach(world, x, chief)
    };
    world.tribe.members.iter().copied().filter(near).collect()
}

/// How likely someone at court is to help themselves this month.
fn tempted(world: &World, id: SimId, chief: SimId) -> f32 {
    let s = world.sim(id);
    let want = crime::greed(s) / crime::GREED + AGGRIEVED * s.grievance.min(1.0) * (1.0 - s.t(Trait::Loyalty) / 100.0);
    let access = match s.role.filter(|_| s.retainer_of == Some(chief)) {
        Some(Role::Scribe) => SCRIBES,
        Some(Role::Fighter) => FIGHTERS,
        _ => 1.0,
    };
    let fear = 0.5 * crime::seen_chance(world) * world.tribe.customs[culture::HARSHNESS];
    let again = if world.skimmed.contains_key(&id) { USED_TO_IT } else { 1.0 };
    RATE * want * access * again * (1.0 - crime::bond(world, id, chief)) * (1.0 - fear)
}

/// The keeper knows how much can go missing without anyone looking.
fn skim_granaries(world: &mut World) {
    let keepers: Vec<_> = world.tribe.granaries.values().filter(|g| g.food > 0.0).map(|g| g.keeper).collect();
    for id in keepers {
        let s = world.sim(id);
        if crate::living::is(world, id) || !s.alive || s.tribe != world.tribe.id {
            continue;
        }
        // A chief with the key puts by once, along with the seat's coin.
        if crate::privy::on(world) && world.tribe.chief == Some(id) {
            continue;
        }
        let chance = RATE * crime::greed(s) / crime::GREED * (1.0 - crime::seen_chance(world));
        if chance > 0.0 && world.household_rng.gen_bool(chance.min(1.0) as f64) {
            let taken = crate::granary::steal(world, id, 1.0);
            if taken > 0.0 {
                crate::household::put(world, id, taken);
                world.stats.court.times += 1;
                world.stats.court.taken += taken;
            }
        }
    }
}

/// A month at the court of the active tribe's chief.
pub fn month(world: &mut World) {
    if !on(world) || world.tribe.outcast.is_some() {
        return;
    }
    if world.cfg.household_stores {
        skim_granaries(world);
    }
    let Some(chief) = world.tribe.chief.filter(|&c| world.sim(c).alive) else { return };
    let court = court(world, chief);
    for &id in &court {
        let has = crime::wealth(world, chief);
        if crate::living::is(world, id) || has < RICH || !world.vice_rng.gen_bool(tempted(world, id, chief).clamp(0.0, 1.0) as f64) {
            continue;
        }
        let taken = crime::pay(world, chief, id, (SHARE * has).min(MOST));
        record(world, id, chief, taken);
    }
    let thieves: Vec<(SimId, Skim)> = world.skimmed.iter().filter(|(id, s)| s.chief == chief && world.tribe.members.contains(id)).map(|(&id, &s)| (id, s)).collect();
    for (id, skim) in thieves {
        if world.sim(id).alive && world.sim(chief).alive && world.vice_rng.gen_bool(shows(world, &court, id, chief, skim.total) as f64) {
            found_out(world, &court, id, chief, skim);
        }
    }
}

/// What has gone missing under this chief, even at the chief's own hand.
pub(crate) fn record(world: &mut World, id: SimId, chief: SimId, taken: f32) {
    let month = world.month;
    let fresh = world.skimmed.get(&id).is_none_or(|s| s.chief != chief);
    if fresh {
        world.skimmed.insert(id, Skim { chief, total: 0.0, since: month });
    }
    world.skimmed.get_mut(&id).expect("just put there").total += taken;
    if id == chief {
        world.stats.court.chief_times += 1;
        world.stats.court.chief_taken += taken;
    } else {
        world.stats.court.thieves += fresh as u32;
        world.stats.court.times += 1;
        world.stats.court.taken += taken;
    }
}

/// How likely it is to come out this month.
fn shows(world: &World, court: &[SimId], thief: SimId, chief: SimId, total: f32) -> f32 {
    if total < MISSED {
        return 0.0;
    }
    let scribe = |x: SimId| world.sim(x).role == Some(Role::Scribe);
    let books = if scribe(thief) {
        COOKED
    } else if court.iter().any(|&x| scribe(x) && !world.skimmed.contains_key(&x)) {
        HONEST_SCRIBE
    } else {
        1.0
    };
    (SHOWS * total * world.sim(chief).t(Trait::Intelligence) / 50.0 * books * letters::accounts(world) * crate::academies::finds_out(world)).clamp(0.0, MOST_LIKELY)
}

/// The chief misses it, and wants to know who it was.
fn found_out(world: &mut World, court: &[SimId], thief: SimId, chief: SimId, skim: Skim) {
    let (tribe, sum) = (world.tribe.id, skim.total);
    let rank = if sum >= NOTABLE { 2 } else { 1 };
    let years = (world.month - skim.since) / 12;
    let long = if years >= 2 { format!(" over {years} years") } else { String::new() };
    let (t, c) = (person(thief), person(chief));
    // Nobody brings the ruler before their own court.
    if thief == chief {
        world.skimmed.remove(&thief);
        world.stats.court.chief_found += 1;
        crate::privy::mind(world, chief, sum, world.tribe.members.clone());
        world.chronicle(ChronicleKind::Leadership, rank, tribe, format!("It came out that {c} had put by {sum:.0} months of food from the common granary for their own house{long}"));
        return;
    }
    world.stats.court.found_out += 1;
    if crate::academies::counsel(world) {
        world.stats.academies.counsel += 1;
    }
    let others: Vec<SimId> = court.iter().copied().filter(|&x| x != thief && world.sim(x).alive).collect();
    if !others.is_empty() && world.vice_rng.gen_bool((FRAMED * crate::academies::fair(world)) as f64) {
        let blamed = others[crate::maths::pick(&mut world.vice_rng, others.len())];
        let text = format!("{sum:.0} months of food had gone from the store of {c}{long}. It was {t} who took it, but the blame fell on {}", person(blamed));
        world.chronicle(ChronicleKind::Blood, rank, tribe, text);
        crime::suspected(world, thief, blamed, chief, Deed::Skimmed(sum)).then(world, move |world, v| {
            if v != Verdict::Convicted { return; }
            world.stats.court.framed += 1;
            dismiss(world, blamed, chief);
            // They think they have it all back, and stop looking.
            world.skimmed.remove(&thief);
        });
        return;
    }
    world.skimmed.remove(&thief);
    let family = marriage_or_blood(world, thief, chief);
    if !family && world.vice_rng.gen_bool(FLEES as f64) {
        world.stats.court.fled += 1;
        world.chronicle(ChronicleKind::Blood, rank, tribe, format!("{t} fled the court of {c} with {sum:.0} months of food they had stolen{long}"));
        violence::resent(world, chief, thief, BETRAYED, Cause::Robbed);
        specialists::release(world, thief);
        world.exiles.push((thief, tribe));
        return;
    }
    world.chronicle(ChronicleKind::Blood, rank, tribe, format!("{c} found out that {t}, who lived at their court, had stolen {sum:.0} months of food{long}"));
    violence::resent(world, chief, thief, BETRAYED, Cause::Robbed);
    let verdict = crime::denounce(world, thief, chief, Deed::Skimmed(sum));
    verdict.then(world, move |world, v| {
        if v == Verdict::Convicted {
            world.stats.court.convicted += 1;
            dismiss(world, thief, chief);
        } else {
            world.stats.court.let_off += 1;
        }
    });
}

fn marriage_or_blood(world: &World, a: SimId, b: SimId) -> bool {
    crate::marriage::married(world.sim(a), b) || crate::social::close_kin(world.sim(a), world.sim(b))
}

/// Someone loses their place at court.
fn dismiss(world: &mut World, id: SimId, chief: SimId) {
    if world.sim(id).alive && world.sim(id).retainer_of == Some(chief) {
        specialists::release(world, id);
    }
}

/// Those whose chief is gone, or who are gone themselves, have nothing left to hide.
pub fn upkeep(world: &mut World) {
    if world.skimmed.is_empty() {
        return;
    }
    let mut skimmed = std::mem::take(&mut world.skimmed);
    skimmed.retain(|&id, s| world.sim(id).alive && world.sim(s.chief).alive && world.sim(id).tribe == world.sim(s.chief).tribe && world.tribes.iter().any(|t| t.chief == Some(s.chief)));
    world.skimmed = skimmed;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bosses::tests::world as tribe;

    /// A tribe whose chief has a full store, a grasping scribe and an honest fighter.
    fn world(seed: u64) -> (World, SimId, SimId, SimId) {
        let (mut w, m) = tribe(12, seed);
        w.vice_rng = rand::SeedableRng::seed_from_u64(seed);
        let (chief, thief, other) = (m[6], m[7], m[8]);
        w.tribe.chief = Some(chief);
        w.sim_mut(chief).store = 40.0;
        for (id, role) in [(thief, Role::Scribe), (other, Role::Fighter)] {
            specialists::take_on(&mut w, chief, id, role);
        }
        w.sim_mut(thief).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(thief).traits.set(Trait::Generosity, 0.0);
        w.sim_mut(thief).traits.set(Trait::Loyalty, 0.0);
        (w, chief, thief, other)
    }

    #[test]
    fn whoever_is_played_does_not_steal_from_the_seat_or_the_common_heap() {
        let (mut w, chief, thief, _) = world(5);
        w.cfg.household_stores = true;
        let cell = crate::granary::site(&w, thief);
        w.tribe.granaries.insert(cell, crate::granary::Granary { keeper: thief, food: 3.0, by_need: true });
        crate::living::play_here(&mut w, thief);
        for _ in 0..500 { month(&mut w); }
        assert_eq!(w.tribe.granaries[&cell].food, 3.0);
        assert_eq!(w.sim(chief).store, 40.0);
    }

    #[test]
    fn the_grasping_keeper_can_skim_the_common_heap() {
        let (mut w, _, thief, _) = world(5);
        w.cfg.household_stores = true;
        let cell = crate::granary::site(&w, thief);
        w.tribe.granaries.insert(cell, crate::granary::Granary { keeper: thief, food: 3.0, by_need: true });
        let head = crate::household::hearth(&w, thief);
        let own = w.sim(head).store;
        for _ in 0..500 {
            skim_granaries(&mut w);
        }
        assert_eq!((w.sim(head).store, w.tribe.granaries[&cell].food), (own + 3.0, 0.0));
    }

    #[test]
    fn a_grasping_scribe_helps_themselves_and_an_honest_fighter_does_not() {
        let (mut w, chief, thief, other) = world(1);
        assert_eq!(court(&w, chief), [thief, other]);
        while w.stats.court.times == 0 {
            month(&mut w);
        }
        let had = 40.0 - w.sim(chief).store;
        assert!((crime::wealth(&w, thief) + w.sim(thief).starvation.min(0.0).abs() - had).abs() < 0.6 && had > 0.0);
        let skim = w.skimmed[&thief];
        assert!(skim.chief == chief && (skim.total - had).abs() < 1e-3 && !w.skimmed.contains_key(&other));
        // There has to be something to steal.
        let (mut w, chief, ..) = world(1);
        w.sim_mut(chief).store = 2.0;
        (0..50).for_each(|_| month(&mut w));
        assert_eq!(w.stats.court.times, 0);
    }

    #[test]
    fn it_comes_out_and_costs_them_their_place() {
        let (mut convicted, mut fled, mut framed) = (0, 0, 0);
        for seed in 0..60 {
            let (mut w, chief, thief, other) = world(seed);
            for _ in 0..240 {
                month(&mut w);
                w.month += 1;
                if w.stats.court.found_out > 0 {
                    break;
                }
            }
            let t = w.stats.court.clone();
            assert_eq!(t.found_out, 1, "in the end");
            if t.convicted == 1 {
                convicted += 1;
                assert!(!w.sim(thief).alive || w.sim(thief).retainer_of.is_none() && w.sim(thief).infamy > 0.0);
            }
            if t.fled == 1 {
                fled += 1;
                assert!(w.exiles == [(thief, w.tribe.id)] && w.sim(chief).grudges.iter().any(|g| g.against == thief));
            }
            if t.framed == 1 {
                framed += 1;
                assert!(!w.sim(other).alive || w.sim(other).retainer_of.is_none());
            }
            assert!(t.framed == 1 || t.convicted == 0 || !w.skimmed.contains_key(&thief));
        }
        assert!(convicted > 10 && fled > 8 && framed > 2, "{convicted} {fled} {framed}");
    }

    #[test]
    fn a_new_chief_has_nothing_to_forgive() {
        let (mut w, chief, thief, _) = world(2);
        w.skimmed.insert(thief, Skim { chief, total: 3.0, since: 0 });
        w.activate(0);
        upkeep(&mut w);
        assert_eq!(w.skimmed.len(), 1);
        w.sims[chief as usize].alive = false;
        upkeep(&mut w);
        assert!(w.skimmed.is_empty());
    }
}
