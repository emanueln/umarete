//! Food that a camp could not carry stays on the ground where it was laid
//! down. Damp and vermin get at it, those who left it come back with spare
//! hands, whoever pitches camp or takes the land has what is there, and the
//! hungry who spot the storehouse help themselves.

use crate::camp;
use crate::culture;
use crate::granary::Granary;
use crate::land::NO_OWNER;
use crate::maths::pick;
use crate::politics::Policy;
use crate::sim::{DeathCause, SimId};
use crate::social;
use crate::world::{ChronicleKind, World, people};
use crate::pits;
use rand::Rng;
use std::collections::BTreeMap;

/// How much faster food spoils with nobody to look after it.
const UNTENDED: f32 = 2.5;
/// Steps from camp that anyone will go for a heap on the ground.
const REACH: usize = 2;
/// Monthly chance that hungry people next to an untended storehouse come upon it.
const SPOT: f32 = 0.3;
/// How short of reserves a camp must be, 0 to 1, to take from another's store.
const HUNGRY: f32 = 0.25;
/// Chance that someone dies in a fight over a heap, at full ferocity.
const DEADLY: f32 = 0.3;
/// How much a fight over food sours relations.
const SOURED: f32 = 0.05;
/// Less than this is only what the mice leave.
const CRUMBS: f32 = 0.05;

/// What is left on a parcel that nobody looks after.
#[derive(Clone, Debug)]
pub(crate) struct AbandonedGranary {
    /// Whose it was, or who has taken the land since.
    pub tribe: u32,
    /// Whoever had the ground it lies on when last looked at: at first those
    /// who left it, so that ground already lost, or never theirs, tells.
    pub holder: u32,
    pub food: f32,
    /// The month the oldest of it was left.
    pub month: u32,
    /// Whether it has passed to someone who did not lay it down.
    pub passed: bool,
}

/// Where food left on the ground went, over the run. All of `left` is in one
/// of the others or still lying there.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tally {
    pub left: f64,
    pub hauled: f64,
    pub inherited: f64,
    pub scavenged: f64,
    pub rotted: f64,
    pub clashes: u32,
    pub killed: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.abandoned_granaries && world.cfg.household_stores
}

/// Leave `tribe`'s food lying on `cell`. Does nothing unless the switch is on.
pub(crate) fn leave(world: &mut World, tribe: u32, cell: usize, food: f32) {
    if !on(world) || food <= 0.0 || cell >= world.land.len() {
        return;
    }
    let month = world.month;
    world.stats.salvage.left += f64::from(food);
    let heap = world.abandoned_granaries.entry(cell).or_insert(AbandonedGranary { tribe, holder: tribe, food: 0.0, month, passed: false });
    // The bigger heap says whose it is.
    if food > heap.food {
        (heap.tribe, heap.holder, heap.passed) = (tribe, tribe, false);
    }
    heap.food += food;
}

/// Some camp within reach of a heap.
struct Party {
    t: usize,
    camp: usize,
    who: Vec<SimId>,
    steps: usize,
    /// How short of reserves they are, 0 to 1.
    want: f32,
}

/// What each camp has carried off this month, by tribe and parcel.
type Spent = BTreeMap<(usize, usize), f32>;

fn adults(world: &World, party: &[SimId]) -> Vec<SimId> {
    let fit = |&id: &SimId| {
        let s = world.sim(id);
        s.alive && s.is_adult() && !s.is_bound(world.month)
    };
    party.iter().copied().filter(fit).collect()
}

/// Those of them fit to fight: a woman heavy with child or with a newborn
/// will carry, but stays out of a brawl.
fn fighters(world: &World, party: &[SimId]) -> Vec<SimId> {
    adults(world, party).into_iter().filter(|&id| !world.sim(id).sits_out).collect()
}

fn want(world: &World, party: &[SimId]) -> f32 {
    let grown = adults(world, party);
    grown.iter().map(|&id| (1.0 + world.sim(id).starvation).clamp(0.0, 1.0)).sum::<f32>() / grown.len().max(1) as f32
}

/// What a camp can still carry off this month.
fn hands(world: &mut World, p: &Party, spent: &Spent) -> f32 {
    if adults(world, &p.who).is_empty() {
        return 0.0;
    }
    world.activate(p.t);
    let free = camp::free_hands(world, &p.who);
    world.activate(p.t);
    (free - spent.get(&(p.t, p.camp)).copied().unwrap_or(0.0)).max(0.0)
}

fn strength(world: &mut World, parties: &[&Party]) -> f32 {
    parties.iter().map(|p| {
        world.activate(p.t);
        let division = world.tribe.customs[culture::DIVISION];
        let sum: f32 = fighters(world, &p.who).iter().map(|&id| social::fighting_power(world, world.sim(id), division)).sum();
        world.activate(p.t);
        sum
    }).sum()
}

/// Put food under the roof of a camp.
fn stow(world: &mut World, p: &Party, food: f32) {
    let grown = adults(world, &p.who);
    let keeper = grown.iter().copied().max_by(|&a, &b| world.sim(a).prestige.total_cmp(&world.sim(b).prestige).then(b.cmp(&a)));
    let Some(keeper) = keeper.or_else(|| p.who.iter().copied().find(|&id| world.sim(id).alive)) else { return };
    let by_need = world.tribes[p.t].sharing == Policy::Need;
    world.tribes[p.t].granaries.entry(p.camp).or_insert(Granary { keeper, food: 0.0, by_need }).food += food;
}

/// These camps carry off what they can, the hungriest first. Returns how much.
fn carry(world: &mut World, cell: usize, parties: &[&Party], spent: &mut Spent) -> f32 {
    let mut order = parties.to_vec();
    order.sort_by(|a, b| b.want.total_cmp(&a.want).then((a.steps, a.t, a.camp).cmp(&(b.steps, b.t, b.camp))));
    let mut taken = 0.0;
    for p in order {
        let load = hands(world, p, spent);
        let Some(heap) = world.abandoned_granaries.get_mut(&cell) else { break };
        let food = heap.food.min(load);
        if food > 0.0 {
            heap.food -= food;
            *spent.entry((p.t, p.camp)).or_default() += food;
            stow(world, p, food);
            taken += food;
        }
    }
    taken
}

/// What to call them in the chronicle.
fn named(world: &World, t: usize) -> String {
    let tribe = &world.tribes[t];
    match (tribe.hideout.is_some(), tribe.outcast) {
        (true, _) => "a band of robbers".into(),
        (false, Some(o)) => format!("outcasts once of the {}", people(o.from)),
        (false, None) => format!("the {}", people(tribe.id)),
    }
}

/// Those whose food it is come upon others stripping it. The stronger side
/// is likelier to drive the other off, and someone may not get up again.
/// Returns whether the owners held the ground.
fn clash(world: &mut World, owners: &[&Party], them: &Party, passed: bool) -> bool {
    let (ours, theirs) = (strength(world, owners), strength(world, &[them]));
    let held = world.salvage_rng.gen_bool((ours / (ours + theirs).max(1e-6)).clamp(0.0, 1.0) as f64);
    world.stats.salvage.clashes += 1;
    let (a, b) = (world.tribes[owners[0].t].id, world.tribes[them.t].id);
    world.shift_relation(a, b, -SOURED);
    let (first, second) = (named(world, owners[0].t), named(world, them.t));
    let outcome = if held { "drove them off" } else { "were driven off" };
    let errand = if passed { "Going out for the grain on their ground" } else { "Coming back for the grain they had left" };
    world.chronicle(ChronicleKind::Blood, 1, a, format!("{errand}, people of {first} found {second} carrying it away, and {outcome}"));
    let (winners, losers): (Vec<&Party>, Vec<&Party>) = if held { (owners.to_vec(), vec![them]) } else { (vec![them], owners.to_vec()) };
    let fierce = world.tribes[winners[0].t].customs[culture::FEROCITY];
    if world.salvage_rng.gen_bool((DEADLY * fierce).clamp(0.0, 1.0) as f64) {
        let fallen: Vec<SimId> = losers.iter().flat_map(|p| fighters(world, &p.who)).collect();
        let killers: Vec<SimId> = winners.iter().flat_map(|p| fighters(world, &p.who)).collect();
        if !fallen.is_empty() && !killers.is_empty() {
            let victim = fallen[pick(&mut world.salvage_rng, fallen.len())];
            let killer = killers[pick(&mut world.salvage_rng, killers.len())];
            let why = format!("of {}, in a fight over food left on the ground", named(world, losers[0].t));
            world.kill_by(victim, DeathCause::Raid, Some(killer), Some(why));
            world.stats.salvage.killed += 1;
        }
    }
    held
}

/// A month among the storehouses nobody looks after.
pub(crate) fn abandoned_month(world: &mut World) {
    if !on(world) || world.abandoned_granaries.is_empty() {
        return;
    }
    let rate = (UNTENDED * world.cfg.spoilage * pits::granary_loss(world)).clamp(0.0, 1.0);
    // Where everyone is camped, and how short they are.
    let mut camps: Vec<Party> = camp::all_camps(world).into_iter()
        .filter(|c| c.1 != camp::NO_CAMP)
        .map(|(t, at, who)| Party { t, camp: at, want: want(world, &who), who, steps: 0 })
        .collect();
    let mut spent = Spent::new();
    for cell in world.abandoned_granaries.keys().copied().collect::<Vec<_>>() {
        // Those who have only just left it are still on the road.
        if world.abandoned_granaries[&cell].month == world.month {
            continue;
        }
        visit(world, cell, &mut camps, &mut spent);
        let Some(heap) = world.abandoned_granaries.get_mut(&cell) else { continue };
        let mut lost = heap.food * rate;
        heap.food -= lost;
        if heap.food < CRUMBS {
            lost += heap.food;
            world.abandoned_granaries.remove(&cell);
        }
        world.stats.household.rot += f64::from(lost);
        world.stats.salvage.rotted += f64::from(lost);
    }
}

/// Who gets at the heap on `cell` this month.
fn visit(world: &mut World, cell: usize, camps: &mut [Party], spent: &mut Spent) {
    let holder = world.land.owner[cell];
    {
        let heap = &world.abandoned_granaries[&cell];
        if holder != heap.holder && holder != NO_OWNER {
            let new = holder != heap.tribe && world.tribe_index(holder).is_some_and(|t| world.tribes[t].outcast.is_none());
            let heap = world.abandoned_granaries.get_mut(&cell).expect("still there");
            heap.holder = holder;
            // Whoever takes the ground takes what is on it.
            if new {
                (heap.tribe, heap.passed) = (holder, true);
            }
        }
    }
    let (tribe, passed) = (world.abandoned_granaries[&cell].tribe, world.abandoned_granaries[&cell].passed);
    for p in camps.iter_mut() {
        p.steps = camp::distance(world, p.camp, cell);
    }
    let mut near: Vec<&Party> = camps.iter().filter(|p| p.steps <= REACH).collect();
    near.sort_by_key(|p| (p.steps, p.t, p.camp));
    let landed = |world: &World, p: &Party| world.tribes[p.t].outcast.is_none();
    // Anyone with a roof on this very spot has it all, its own people first.
    let alive = |world: &World, p: &Party| p.who.iter().any(|&id| world.sim(id).alive);
    let here = near.iter().filter(|p| p.steps == 0 && landed(world, p) && alive(world, p)).min_by_key(|p| (world.tribes[p.t].id != tribe, p.t));
    if let Some(p) = here {
        let new = passed || world.tribes[p.t].id != tribe;
        let food = world.abandoned_granaries.remove(&cell).expect("still there").food;
        stow(world, p, food);
        let tally = &mut world.stats.salvage;
        *(if new { &mut tally.inherited } else { &mut tally.hauled }) += f64::from(food);
        return;
    }
    let owners: Vec<&Party> = near.iter().copied().filter(|p| world.tribes[p.t].id == tribe && !adults(world, &p.who).is_empty()).collect();
    let mut thief = None;
    for &p in &near {
        if world.tribes[p.t].id == tribe {
            continue;
        }
        // Outcasts live off what they find. Others take only when they are short.
        let keen = if landed(world, p) { if p.want > HUNGRY { p.want } else { 0.0 } } else { (0.5 + p.want).min(1.0) };
        if keen <= 0.0 || adults(world, &p.who).is_empty() || hands(world, p, spent) <= 0.0 {
            continue;
        }
        if world.salvage_rng.gen_bool((SPOT * keen / (1.0 + p.steps as f32)).clamp(0.0, 1.0) as f64) {
            thief = Some(p);
            break;
        }
    }
    let coming: Vec<&Party> = owners.iter().copied().filter(|p| hands(world, p, spent) > 0.0).collect();
    let held = match thief {
        Some(them) if !coming.is_empty() => Some(clash(world, &coming, them, passed)),
        Some(_) => Some(false),
        None => None,
    };
    match (held, thief) {
        (Some(false), Some(them)) => {
            let taken = carry(world, cell, &[them], spent);
            world.stats.salvage.scavenged += f64::from(taken);
        }
        _ => {
            let taken = carry(world, cell, &coming, spent);
            let tally = &mut world.stats.salvage;
            *(if passed { &mut tally.inherited } else { &mut tally.hauled }) += f64::from(taken);
        }
    }
}

/// How much a camp as hungry as `members` would make of what lies on `cell`,
/// no more than they can use.
pub(crate) fn pull(world: &World, cell: usize, members: &[SimId], most: f32) -> f32 {
    if !on(world) {
        return 0.0;
    }
    world.abandoned_granaries.get(&cell).map_or(0.0, |heap| heap.food.min(most) * want(world, members))
}

pub(crate) fn print(worlds: &[World]) {
    for w in worlds.iter().filter(|w| on(w) && w.stats.salvage.left > 0.0) {
        let t = w.stats.salvage;
        let lying = w.abandoned_granaries.values().fold(0.0, |sum, h| sum + f64::from(h.food));
        println!("Food left on the ground in world {}: {:.0}. {:.0} was hauled home, {:.0} taken over by newcomers, {:.0} carried off by others, {:.0} rotted and {lying:.0} still lies there. {} fights over it, {} dead",
            w.seed, t.left, t.hauled, t.inherited, t.scavenged, t.rotted, t.clashes, t.killed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::politics::ElectionMethod;
    use crate::world::{Config, Tribe};
    use crate::{granary, sim::Sim};

    /// Two bands of six grown, fed people on a 4 x 4 land: one camped on
    /// parcel 0, the other on 15, and nobody owns anything but their own side.
    fn world() -> (World, Vec<SimId>, Vec<SimId>) {
        let cfg = Config { starting_population: 12, household_stores: true, abandoned_granaries: true, camps: true, ..Config::bare() };
        let mut w = World::new(cfg, 4);
        let mut other = Tribe::new(1, ElectionMethod::Tournament);
        other.members = w.tribes[0].members.split_off(6);
        w.tribes[0].cells = vec![0, 1, 2, 3];
        other.cells = vec![12, 13, 14, 15];
        w.land.owner.fill(NO_OWNER);
        for c in 0..4 {
            (w.land.owner[c], w.land.owner[12 + c]) = (0, 1);
        }
        w.tribes.push(other);
        let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        for (k, &id) in a.iter().chain(&b).enumerate() {
            let s: &mut Sim = w.sim_mut(id);
            (s.age, s.starvation, s.store, s.grain) = (300, -1.0, 0.0, 0.0);
            s.tribe = (k >= 6) as u32;
            s.camp = if k >= 6 { 15 } else { 0 };
        }
        (w, a, b)
    }

    fn camp_at(w: &mut World, members: &[SimId], cell: usize) {
        for &id in members {
            w.sim_mut(id).camp = cell;
        }
    }

    fn held(w: &World, t: usize) -> f32 {
        w.tribes[t].granaries.values().map(|g| g.food).sum()
    }

    fn lying(w: &World) -> f32 {
        w.abandoned_granaries.values().map(|h| h.food).sum()
    }

    fn drop_food(w: &mut World, cell: usize, food: f32) {
        leave(w, 0, cell, food);
        w.month += 1;
    }

    fn books_balance(w: &World) {
        let t = w.stats.salvage;
        let out = t.hauled + t.inherited + t.scavenged + t.rotted + f64::from(lying(w));
        assert!((t.left - out).abs() < 1e-2, "{t:?} with {} lying", lying(w));
    }

    #[test]
    fn what_a_moving_camp_cannot_carry_stays_on_the_ground() {
        for switch in [true, false] {
            let (mut w, a, _) = world();
            w.cfg.abandoned_granaries = switch;
            w.tribes[0].granaries.insert(0, Granary { keeper: a[0], food: 10.0, by_need: true });
            w.activate(0);
            granary::move_along(&mut w, 0, 1, 0.3);
            w.activate(0);
            assert!((held(&w, 0) - 3.0).abs() < 1e-4);
            assert!((w.stats.household.left - 7.0).abs() < 1e-4);
            assert!((lying(&w) - if switch { 7.0 } else { 0.0 }).abs() < 1e-4);
        }
    }

    #[test]
    fn untended_food_spoils_two_and_a_half_times_as_fast() {
        let (mut w, a, b) = world();
        camp_at(&mut w, &a, 3);
        camp_at(&mut w, &b, 3);
        for &id in a.iter().chain(&b) {
            w.sim_mut(id).alive = false;
        }
        drop_food(&mut w, 12, 100.0);
        abandoned_month(&mut w);
        let rate = 2.5 * w.cfg.spoilage * pits::granary_loss(&w);
        assert!((lying(&w) - 100.0 * (1.0 - rate)).abs() < 1e-3);
        assert!((w.stats.household.rot - f64::from(100.0 * rate)).abs() < 1e-3);
        books_balance(&w);
    }

    #[test]
    fn those_who_left_it_come_back_for_it() {
        let (mut w, _, _) = world();
        drop_food(&mut w, 2, 4.0);
        abandoned_month(&mut w);
        assert!((held(&w, 0) - 4.0).abs() < 1e-4 && lying(&w) == 0.0);
        assert!((w.stats.salvage.hauled - 4.0).abs() < 1e-4);
        books_balance(&w);
        // Too far off for a trip.
        drop_food(&mut w, 3, 4.0);
        abandoned_month(&mut w);
        assert!((w.stats.salvage.hauled - 4.0).abs() < 1e-4 && lying(&w) > 3.0);
    }

    #[test]
    fn newcomers_and_conquerors_have_what_is_there() {
        let (mut w, _, b) = world();
        drop_food(&mut w, 7, 50.0);
        camp_at(&mut w, &b, 7);
        abandoned_month(&mut w);
        assert_eq!((held(&w, 1), lying(&w)), (50.0, 0.0));
        assert_eq!(w.stats.salvage.inherited, 50.0);
        books_balance(&w);
        // Land that changes hands goes with what is on it.
        let (mut w, _, b) = world();
        drop_food(&mut w, 3, 400.0);
        camp_at(&mut w, &b, 11);
        w.land.owner[3] = 1;
        abandoned_month(&mut w);
        assert_eq!(w.abandoned_granaries[&3].tribe, 1);
        assert!(held(&w, 1) > 0.0 && w.stats.salvage.inherited > 0.0);
        books_balance(&w);
    }

    #[test]
    fn ground_lost_before_the_food_is_left_takes_it_too() {
        let (mut w, _, b) = world();
        camp_at(&mut w, &b, 11);
        w.land.owner[3] = 1;
        drop_food(&mut w, 3, 400.0);
        abandoned_month(&mut w);
        assert_eq!(w.abandoned_granaries[&3].tribe, 1);
        assert!(held(&w, 1) > 0.0 && w.stats.salvage.inherited > 0.0 && held(&w, 0) == 0.0);
        books_balance(&w);
    }

    #[test]
    fn a_camp_carries_only_so_much_however_many_heaps_are_near() {
        let (mut w, a, _) = world();
        w.activate(0);
        let load = camp::free_hands(&w, &a);
        w.activate(0);
        leave(&mut w, 0, 1, 1000.0);
        leave(&mut w, 0, 2, 1000.0);
        w.month += 1;
        abandoned_month(&mut w);
        assert!(load > 0.0 && (held(&w, 0) - load).abs() < 1e-3, "{} of {load}", held(&w, 0));
        books_balance(&w);
    }

    #[test]
    fn more_food_on_a_heap_leaves_it_as_old_as_it_was() {
        let (mut w, _, _) = world();
        drop_food(&mut w, 2, 4.0);
        leave(&mut w, 0, 2, 9.0);
        assert_eq!(w.abandoned_granaries[&2].month, w.month - 1);
    }

    #[test]
    fn those_sitting_out_carry_but_do_not_fight() {
        let (mut w, a, b) = world();
        camp_at(&mut w, &b, 4);
        for &id in &a {
            w.sim_mut(id).sits_out = true;
        }
        for &id in &b {
            w.sim_mut(id).starvation = 0.5;
        }
        for t in w.tribes.iter_mut() {
            t.customs[culture::FEROCITY] = 1.0;
        }
        for _ in 0..200 {
            drop_food(&mut w, 1, 500.0);
            abandoned_month(&mut w);
            w.abandoned_granaries.clear();
        }
        assert!(w.stats.salvage.hauled > 0.0 && w.stats.salvage.clashes > 0, "{:?}", w.stats.salvage);
        assert_eq!(w.stats.salvage.killed, 0);
    }

    #[test]
    fn hungry_neighbours_and_outcasts_help_themselves() {
        for outcast in [false, true] {
            let (mut w, a, b) = world();
            camp_at(&mut w, &a, 12);
            camp_at(&mut w, &b, 4);
            if outcast {
                w.tribes[1].outcast = Some(crate::outcasts::Outcast { from: 0, judge: None });
            }
            drop_food(&mut w, 5, 1000.0);
            for _ in 0..3 {
                w.month += 1;
                abandoned_month(&mut w);
            }
            // Fed neighbours leave it be.
            assert_eq!(w.stats.salvage.scavenged > 0.0, outcast, "{:?}", w.stats.salvage);
            for &id in &b {
                w.sim_mut(id).starvation = 0.5;
            }
            for _ in 0..60 {
                drop_food(&mut w, 5, 100.0);
                abandoned_month(&mut w);
            }
            assert!(w.stats.salvage.scavenged > 0.0 && held(&w, 1) > 0.0);
            books_balance(&w);
        }
    }

    #[test]
    fn owners_and_thieves_who_meet_at_the_heap_fight() {
        let (mut w, _, b) = world();
        camp_at(&mut w, &b, 4);
        for &id in &b {
            w.sim_mut(id).starvation = 0.5;
        }
        for t in w.tribes.iter_mut() {
            t.customs[culture::FEROCITY] = 1.0;
        }
        for _ in 0..200 {
            drop_food(&mut w, 1, 500.0);
            abandoned_month(&mut w);
            w.abandoned_granaries.clear();
        }
        assert!(w.stats.salvage.clashes > 0 && w.stats.salvage.killed > 0, "{:?}", w.stats.salvage);
        assert!(w.relation(0, 1) < 0.0);
        assert!(w.chronicle.iter().any(|e| e.text.contains("Coming back for the grain")));
    }

    #[test]
    fn a_hungry_camp_is_drawn_to_a_heap() {
        let (mut w, a, _) = world();
        leave(&mut w, 0, 2, 8.0);
        assert_eq!(pull(&w, 2, &a, 100.0), 0.0);
        for &id in &a {
            w.sim_mut(id).starvation = 0.0;
        }
        assert_eq!(pull(&w, 2, &a, 100.0), 8.0);
        assert_eq!(pull(&w, 2, &a, 3.0), 3.0);
        w.cfg.abandoned_granaries = false;
        assert_eq!(pull(&w, 2, &a, 100.0), 0.0);
    }

    #[test]
    fn switched_off_nothing_is_left_and_nothing_is_drawn() {
        let (mut w, _, b) = world();
        w.cfg.abandoned_granaries = false;
        let was = w.fingerprint();
        leave(&mut w, 0, 2, 8.0);
        camp_at(&mut w, &b, 4);
        abandoned_month(&mut w);
        assert!(w.abandoned_granaries.is_empty() && w.salvage_rng.get_word_pos() == 0);
        camp_at(&mut w, &b, 15);
        assert_eq!(w.fingerprint(), was);
    }
}
