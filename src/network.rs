//! Networks: a head and everyone below them, at every level of a tribe.
//!
//! Every adult heads the network of their own following, even if it is only
//! themself. Networks nest: a client's is part of their patron's, an
//! independent head's is a faction of the tribe, and the tribe itself is the
//! outermost network, headed by the chief, with land, a language and relations
//! with other tribes on top. So one set of rules covers all of them: a head
//! keeps the store (see `food`), answers for their people's grievances, can be
//! challenged by those below (see `politics`) and leaves the whole estate to
//! their strongest client (see `life`).
//!
//! A client with at least `MIN_FOLLOWING` adults in their network, counting
//! themself, is a lieutenant. A restless one may defect to a better rival
//! network, break away independent, or press their patron for food or customs,
//! taking their followers with them if they move.

use crate::maths::Maths;
use crate::culture::{self, Customs};
use crate::genes::Trait;
use crate::social::{self, Factions, NONE};
use crate::sim::SimId;
use crate::specialists;
use crate::tongue;
use crate::world::World;
use rand::Rng;
use rand::seq::SliceRandom;

/// Adults a following needs, counting the lieutenant, to be a sub-network.
pub const MIN_FOLLOWING: usize = 3;
/// Monthly retention of grievance.
const GRIEVANCE_DECAY: f32 = 0.9;
/// Monthly grievance of an independent head per unit of food the chief took
/// from each of their people without giving it back.
const TRIBUTE_GRIEVANCE: f32 = 0.3;
/// Grievance above which a lieutenant counts as restless.
pub const RESTLESS_THRESHOLD: f32 = 0.5;
/// Monthly chance a lieutenant at the restlessness threshold moves, before
/// loyalty and extra restlessness adjust it.
const LEAVE_RATE: f64 = 0.05;
/// Most extra restlessness can multiply the chance to move by.
const RESTLESS_SPEEDUP: f32 = 3.0;
/// How much loyalty holds a lieutenant back: a fully loyal one moves half as readily.
const LOYALTY_HOLD: f32 = 0.5;
/// Monthly chance a maximally leveraged lieutenant's press gets a hearing;
/// factions press the chief at the same rate (`politics::ADVOCACY_RATE`).
const PRESS_RATE: f64 = 0.2;
/// Grievance added when a patron refuses a lieutenant's press.
const REFUSAL_GRIEVANCE: f32 = 0.25;
/// Ambition up to which a moving lieutenant always looks for a rival patron.
/// Above it the chance of breaking away instead rises, to certainty at 100.
const LEADING_AMBITION: f32 = 50.0;

/// One adult and everyone below them, measured from the month's `Factions`.
#[derive(Clone)]
pub struct Network {
    /// Position of the head in `Factions`.
    pub head: usize,
    /// Position of the head's patron. An independent head has none, and
    /// answers to the chief.
    pub boss: Option<usize>,
    /// Adults, counting the head.
    pub size: usize,
    /// Expected fighting strength (`f.expected[head]`).
    pub strength: f32,
    /// Mean hunger.
    pub hunger: f32,
    /// Mean preferred customs.
    pub customs: Customs,
}

impl Network {
    /// Whether this is a sub-network big enough to act on its own.
    pub fn is_lieutenancy(&self) -> bool {
        self.boss.is_some() && self.size >= MIN_FOLLOWING
    }
}

/// Everyone's network, by the head's position in `Factions`.
pub fn networks(world: &World, f: &Factions) -> Vec<Network> {
    let n = f.len();
    let standing = &world.tribe.standing;
    let mut sums: Vec<Network> = (0..n)
        .map(|i| Network {
            head: i,
            boss: (f.patron[i] != NONE).then_some(f.patron[i] as usize),
            size: 0,
            strength: f.expected[i],
            hunger: 0.0,
            customs: [0.0; culture::COUNT],
        })
        .collect();
    // Walk from each adult up the patron chain, adding them to every ancestor's
    // sums. Their own position is included, so a network counts its head.
    for i in 0..n {
        let id = f.adults[i];
        let sim = world.sim(id);
        let hunger = sim.starvation.max(0.0);
        let pref = culture::preference(sim, standing.get(&id).copied());
        let mut j = i;
        loop {
            let at = &mut sums[j];
            at.size += 1;
            at.hunger += hunger;
            for k in 0..culture::COUNT {
                at.customs[k] += pref[k];
            }
            if f.patron[j] == NONE {
                break;
            }
            j = f.patron[j] as usize;
        }
    }
    for s in &mut sums {
        let n = s.size as f32;
        s.hunger /= n;
        s.customs = s.customs.map(|v| v / n);
    }
    sums
}

/// Grievance over customs: how far a group's wishes are from the customs it
/// lives under, beyond what people tolerate.
pub fn customs_grievance(wanted: Customs, actual: Customs) -> f32 {
    culture::GAP_GRIEVANCE * (culture::gap(wanted, actual) - culture::TOLERANCE).max(0.0)
}

/// Everyone holds the one above them to account: a client their network, an
/// independent head the chief's rule. Grievance grows while their people go
/// hungry, while the chief takes more from them than they get back, and while
/// they live under customs their people dislike, and fades otherwise. The
/// hungry also resent how much better off the one above them is. The chief answers to no one.
pub fn update_grievance(world: &mut World, f: &Factions, networks: &[Network]) {
    let chief = world.tribe.chief;
    let tribal = culture::of(&world.tribe);
    let held = specialists::held(world);
    for own in networks {
        let id = f.adults[own.head];
        if chief == Some(id) {
            world.sim_mut(id).grievance = 0.0;
            continue;
        }
        let independent = own.boss.is_none();
        let customs = if independent { tribal } else { networks[f.root[own.head] as usize].customs };
        let above = own.boss.map(|b| f.adults[b]).or(chief);
        let unfair = specialists::resentment(world, &held, id, above, own.hunger) + tongue::foreign_rule(world, id);
        let sim = world.sim_mut(id);
        let taken = if independent && chief.is_some() { TRIBUTE_GRIEVANCE * sim.taken } else { 0.0 };
        sim.grievance = sim.grievance * GRIEVANCE_DECAY + own.hunger + taken + customs_grievance(own.customs, customs) + unfair;
    }
}

/// Count networks and lieutenants in the run's statistics.
pub fn record(world: &mut World, f: &Factions, networks: &[Network]) {
    world.stats.network_months += networks.iter().filter(|n| n.boss.is_none() && n.size >= 2).count() as u32;
    for i in 0..f.len() {
        let mut levels = 1u32;
        let mut j = i;
        while f.patron[j] != NONE {
            j = f.patron[j] as usize;
            levels += 1;
        }
        world.stats.deepest_network = world.stats.deepest_network.max(levels);
    }
    for l in networks.iter().filter(|n| n.is_lieutenancy()) {
        world.stats.lieutenant_months += 1;
        world.stats.lieutenant_followers += l.size as u32;
        world.stats.restless_lieutenant_months += (world.sim(f.adults[l.head]).grievance > RESTLESS_THRESHOLD) as u32;
    }
}

/// Restless lieutenants act on their grievance: an ambitious one may break away
/// as head of their own network, otherwise they defect to a stronger, better
/// fed, more generous or more familiar rival network when one scores better
/// than their current one, or press their patron when staying. Only the
/// lieutenant's own patron changes on a move, so their followers come along;
/// anyone who moves loses their grievance.
pub fn act(world: &mut World, f: &Factions, networks: &[Network]) {
    let list: Vec<(&Network, usize)> =
        networks.iter().filter(|n| n.is_lieutenancy()).filter_map(|n| Some((n, n.boss?))).collect();
    let mut pressed_networks = Vec::new();
    let mut order: Vec<usize> = (0..list.len()).collect();
    order.shuffle(&mut world.rng);
    for idx in order {
        let (l, boss) = list[idx];
        let id = f.adults[l.head];
        let sim = world.sim(id);
        if !sim.alive
            || Some(id) == world.tribe.chief
            || sim.is_bound(world.month)
            || sim.patron != Some(f.adults[boss])
            || sim.grievance <= RESTLESS_THRESHOLD
        {
            continue;
        }
        let grievance = sim.grievance;
        let loyalty = sim.t(Trait::Loyalty);
        let chance = (LEAVE_RATE
            * ((grievance / RESTLESS_THRESHOLD).min(RESTLESS_SPEEDUP) as f64)
            * ((1.0 - LOYALTY_HOLD * loyalty / 100.0) as f64))
            .clamp(0.0, 1.0);
        if !world.rng.gen_bool(chance) {
            continue;
        }
        let ambition = world.sim(id).t(Trait::Ambition);
        let independent = ((ambition - LEADING_AMBITION) / (100.0 - LEADING_AMBITION)).clamp(0.0, 1.0);
        if world.rng.gen_bool(independent as f64) {
            social::change_patron(world, id, None);
            world.sim_mut(id).grievance = 0.0;
            world.stats.lieutenant_breakaways += 1;
            world.stats.lieutenant_followers_moved += l.size as u32;
            continue;
        }
        let current = f.root[l.head] as usize;
        let live_leader = social::leader_of(world, id);
        let kin_bias = social::kin_bias(world.sim(id));
        let score = |r: usize| -> f32 {
            let head = world.sim(f.adults[r]);
            let generosity = 0.5 + head.t(Trait::Generosity) / 100.0;
            let mut s = (1.0 + f.expected[r].max(1.0).log_e())
                * generosity
                / (1.0 + networks[r].hunger)
                / (1.0 + culture::gap(l.customs, networks[r].customs));
            if social::close_kin(head, world.sim(id)) {
                s *= 1.0 + kin_bias;
            }
            s * tongue::own_kind(world, id, head.id)
        };
        let mut best: Option<usize> = None;
        let mut best_score = score(current);
        for r in 0..f.len() {
            if f.root[r] as usize != r
                || r == current
                || f.adults[r] == live_leader
                || f.expected[r] <= l.strength
            {
                continue;
            }
            let head = world.sim(f.adults[r]);
            if !head.alive || head.patron.is_some() {
                continue;
            }
            let s = score(r);
            if s > best_score {
                best = Some(r);
                best_score = s;
            }
        }
        if let Some(r) = best {
            social::change_patron(world, id, Some(f.adults[r]));
            world.sim_mut(id).grievance = 0.0;
            world.stats.lieutenant_defections += 1;
            world.stats.lieutenant_followers_moved += l.size as u32;
        } else {
            press(world, f, networks, l, boss, &mut pressed_networks);
        }
    }
}

/// A restless lieutenant who stays asks their patron for food or for their
/// group's customs. Only one lieutenant per network may press each month.
fn press(
    world: &mut World,
    f: &Factions,
    networks: &[Network],
    l: &Network,
    boss: usize,
    pressed_networks: &mut Vec<usize>,
) {
    // A patron can die earlier in the month, after the snapshot was taken.
    let boss_id = f.adults[boss];
    if !world.sim(boss_id).alive {
        return;
    }
    let r = f.root[l.head] as usize;
    if pressed_networks.contains(&r) {
        return;
    }
    let over_customs = customs_grievance(l.customs, networks[r].customs);
    if over_customs == 0.0 && l.hunger == 0.0 {
        return;
    }
    let about_customs = over_customs > l.hunger;
    let pressure = l.strength / (f.expected[boss] - l.strength).max(1.0);
    if !world.rng.gen_bool((PRESS_RATE * pressure as f64).clamp(0.0, 1.0)) {
        return;
    }
    pressed_networks.push(r);
    world.stats.presses += 1;
    if world.rng.gen_bool(social::generosity_chance(world.sim(boss_id), world.sim(f.adults[l.head]))) {
        give_in(world, f, l, boss_id, about_customs);
        world.stats.presses_gave_in += 1;
    } else if pressure >= 1.0 {
        buy_off(world, boss_id, f.adults[l.head]);
        world.stats.presses_bought_off += 1;
    } else {
        refuse(world, f.adults[l.head]);
        world.stats.presses_refused += 1;
    }
}

/// A patron gives in: food is a gift, not a loan, and customs move towards the
/// pressing group. Either way the lieutenant is satisfied for now.
fn give_in(world: &mut World, f: &Factions, l: &Network, boss_id: SimId, about_customs: bool) {
    let lieutenant_id = f.adults[l.head];
    if about_customs {
        let boss = world.sim_mut(boss_id);
        boss.norms = culture::towards(boss.norms, l.customs);
    } else {
        let mut store = world.sim(boss_id).store;
        for p in f.following(l.head) {
            if store <= 0.0 {
                break;
            }
            let id = f.adults[p];
            if !world.sim(id).alive {
                continue;
            }
            let take = store.min(world.sim(id).starvation.max(0.0));
            if take > 0.0 {
                world.sim_mut(boss_id).store -= take;
                world.sim_mut(id).starvation -= take;
                store -= take;
            }
        }
    }
    world.sim_mut(lieutenant_id).grievance = 0.0;
}

/// A dangerous lieutenant is bought off with up to a month's board from the
/// patron's own store. Half their grievance remains.
pub(crate) fn buy_off(world: &mut World, boss_id: SimId, lieutenant_id: SimId) {
    let bribe = world.sim(boss_id).store.min(1.0);
    world.sim_mut(boss_id).store -= bribe;
    let lieutenant = world.sim_mut(lieutenant_id);
    lieutenant.starvation = (lieutenant.starvation - bribe).max(-1.0);
    lieutenant.grievance *= 0.5;
}

/// Refusing a press makes the lieutenant angrier.
fn refuse(world: &mut World, lieutenant_id: SimId) {
    world.sim_mut(lieutenant_id).grievance += REFUSAL_GRIEVANCE;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::culture;
    use crate::genes::Trait;
    use crate::politics::ElectionMethod;
    use crate::sim::Sex;
    use crate::social;
    use crate::world::Config;

    fn world(population: u32) -> World {
        let cfg = Config {
            capacity: 100.0,
            grid: 8,
            founding_tribes: 1,
            starting_population: population,
            years: 0,
            election: ElectionMethod::Tournament,
            forced_policy: None,
            challenges: true,
            crime: false,
            mutation_rate: 0.01,
            spoilage: 0.05,
            farming: true,
            farming_tribes: 0,
            depletion: false,
            camps: false,
            restraint: false,
            war_prep: false,
            fire: true,
            husbandry: false,
            nutrition: false,
            disease: false,
            lactase: false,
            skills: false,
            soil: false,
            ancestors: false,
            breakups: false,
            joining: false,
            outcasts: false,
            crews: false,
            bosses: false,
            crackdowns: false,
            turf: false,
            tributaries: false,
            specialists: false,
            belief: false,
            writing: false,
            urbanisation: false,
            advanced_tech: false,
            warbands: false,
            bondage: false,
            castes: false,
            tongues: false,
            trade: false,
            bandits: false,
        };
        let mut w = World::new(cfg, 3);
        w.activate(0);
        w.tribe.customs[culture::DIVISION] = 0.0;
        w
    }

    fn lieutenants(networks: &[Network]) -> Vec<Network> {
        networks.iter().filter(|n| n.is_lieutenancy()).cloned().collect()
    }

    /// A month's grievance for everyone, and the lieutenants.
    fn measure(w: &mut World, f: &Factions) -> Vec<Network> {
        let networks = networks(w, f);
        update_grievance(w, f, &networks);
        lieutenants(&networks)
    }

    /// root m0 -> A m1 -> B m2, C m3; root m0 -> D m4.
    fn chain(w: &mut World) -> Vec<SimId> {
        let m = w.tribe.members.clone();
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[1]);
        w.sim_mut(m[3]).patron = Some(m[1]);
        w.sim_mut(m[4]).patron = Some(m[0]);
        m
    }

    /// Give everyone the same views and situation, so only hunger differs.
    fn same_views(w: &mut World) {
        w.tribe.standing.clear();
        let members = w.tribe.members.clone();
        for id in members {
            let s = w.sim_mut(id);
            s.sex = Sex::Male;
            s.partner = None;
            s.norms = [0.5; culture::COUNT];
        }
    }

    #[test]
    fn only_a_sub_network_leader_is_a_lieutenant() {
        let mut w = world(5);
        let m = chain(&mut w);
        same_views(&mut w);
        w.sim_mut(m[1]).starvation = 0.5;
        w.sim_mut(m[2]).starvation = 0.0;
        w.sim_mut(m[3]).starvation = 1.0;
        let f = Factions::build(&mut w);
        let ls = lieutenants(&networks(&w, &f));
        assert_eq!(ls.len(), 1, "only A leads a following of 3");
        let l = &ls[0];
        assert_eq!(l.head, f.pos_of(m[1]).unwrap());
        assert_eq!(l.boss, f.pos_of(m[0]));
        assert_eq!(l.size, 3);
        assert_eq!(l.strength, f.expected[l.head]);
        assert!((l.hunger - 0.5).abs() < 1e-6, "hunger {}", l.hunger);
        f.release(&mut w);
    }

    #[test]
    fn hungry_sub_network_in_a_fed_network_gains_grievance() {
        let mut w = world(5);
        let m = chain(&mut w);
        same_views(&mut w);
        w.tribe.customs = [0.5; culture::COUNT];
        for &id in &[m[1], m[2], m[3]] {
            w.sim_mut(id).starvation = 0.25;
        }
        let f = Factions::build(&mut w);
        let ls = measure(&mut w, &f);
        assert_eq!(ls.len(), 1);
        assert!((w.sim(m[1]).grievance - 0.25).abs() < 1e-6, "grievance {}", w.sim(m[1]).grievance);
        assert_eq!(w.sim(m[4]).grievance, 0.0, "a fed client with the network's views is content");
        assert!(w.sim(m[0]).grievance < w.sim(m[1]).grievance, "the head's people are better fed on average");
        f.release(&mut w);
    }

    #[test]
    fn grievance_builds_up_month_by_month() {
        let mut w = world(5);
        let m = chain(&mut w);
        same_views(&mut w);
        for &id in &[m[1], m[2], m[3]] {
            w.sim_mut(id).starvation = 0.25;
        }
        let f = Factions::build(&mut w);
        measure(&mut w, &f);
        measure(&mut w, &f);
        let expected = 0.25 * GRIEVANCE_DECAY + 0.25;
        assert!((w.sim(m[1]).grievance - expected).abs() < 1e-6, "grievance {}", w.sim(m[1]).grievance);
        f.release(&mut w);
    }

    #[test]
    fn a_hungry_tribe_blames_whoever_is_above_and_the_chief_blames_nobody() {
        let mut w = world(5);
        let m = chain(&mut w);
        same_views(&mut w);
        let members = w.tribe.members.clone();
        for id in members {
            w.sim_mut(id).starvation = 0.25;
        }
        w.tribe.chief = Some(m[0]);
        w.sim_mut(m[0]).grievance = 2.0;
        w.tribe.customs = [0.5; culture::COUNT];
        let f = Factions::build(&mut w);
        measure(&mut w, &f);
        assert_eq!(w.sim(m[0]).grievance, 0.0);
        for &id in &m[1..5] {
            assert!((w.sim(id).grievance - 0.25).abs() < 1e-6);
        }
        f.release(&mut w);
    }

    #[test]
    fn grievance_fades_once_people_are_fed() {
        let mut w = world(5);
        let m = chain(&mut w);
        same_views(&mut w);
        for &id in &[m[1], m[2], m[3]] {
            w.sim_mut(id).starvation = 0.25;
        }
        let f = Factions::build(&mut w);
        measure(&mut w, &f);
        f.release(&mut w);
        assert!(w.sim(m[1]).grievance > 0.0);

        let before = w.sim(m[1]).grievance;
        for &id in &[m[1], m[2], m[3]] {
            w.sim_mut(id).starvation = 0.0;
        }
        // C stops following A, so A is no lieutenant any more, but remembers.
        w.sim_mut(m[3]).patron = Some(m[0]);
        let f = Factions::build(&mut w);
        let ls = measure(&mut w, &f);
        assert!(ls.is_empty());
        assert!((w.sim(m[1]).grievance - before * GRIEVANCE_DECAY).abs() < 1e-6);
        f.release(&mut w);
    }

    fn fed(w: &mut World) {
        for id in w.tribe.members.clone() {
            w.sim_mut(id).starvation = 0.0;
        }
    }

    fn combat(w: &mut World, ids: &[SimId], value: f32) {
        for &id in ids {
            for t in [Trait::Strength, Trait::Dexterity, Trait::Constitution] {
                w.sim_mut(id).traits.set(t, value);
            }
        }
    }

    #[test]
    fn calm_lieutenant_never_moves() {
        let mut w = world(5);
        let m = chain(&mut w);
        same_views(&mut w);
        fed(&mut w);
        let f = Factions::build(&mut w);
        let nets = networks(&w, &f);
        let ls = measure(&mut w, &f);
        assert_eq!(ls.len(), 1);
        assert!(w.sim(m[1]).grievance <= RESTLESS_THRESHOLD);
        for _ in 0..500 {
            act(&mut w, &f, &nets);
        }
        assert_eq!(w.sim(m[1]).patron, Some(m[0]));
        assert_eq!(w.stats.lieutenant_defections, 0);
        assert_eq!(w.stats.lieutenant_breakaways, 0);
        assert_eq!(w.stats.lieutenant_followers_moved, 0);
        f.release(&mut w);
    }

    #[test]
    fn restless_ambitious_lieutenant_breaks_away_with_followers() {
        let mut w = world(5);
        let m = chain(&mut w);
        same_views(&mut w);
        fed(&mut w);
        for &id in &[m[1], m[2], m[3]] {
            w.sim_mut(id).starvation = 0.7;
        }
        w.sim_mut(m[1]).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(m[1]).traits.set(Trait::Loyalty, 0.0);
        let f = Factions::build(&mut w);
        let nets = networks(&w, &f);
        let ls = measure(&mut w, &f);
        assert_eq!(ls.len(), 1);
        assert!(w.sim(m[1]).grievance > RESTLESS_THRESHOLD);
        let mut moved = false;
        for _ in 0..1000 {
            act(&mut w, &f, &nets);
            if w.sim(m[1]).patron.is_none() {
                moved = true;
                break;
            }
        }
        assert!(moved, "a restless ambitious lieutenant eventually breaks away");
        assert_eq!(w.sim(m[1]).patron, None);
        for &id in &[m[2], m[3]] {
            assert_eq!(w.sim(id).patron, Some(m[1]), "followers stay with their lieutenant");
            assert_eq!(social::leader_of(&w, id), m[1]);
        }
        assert_eq!(w.sim(m[1]).grievance, 0.0);
        assert_eq!(w.stats.lieutenant_breakaways, 1);
        assert_eq!(w.stats.lieutenant_defections, 0);
        assert_eq!(w.stats.lieutenant_followers_moved, 3);
        f.release(&mut w);
    }

    #[test]
    fn restless_humble_lieutenant_defects_to_better_fed_rival() {
        let mut w = world(10);
        let m = w.tribe.members.clone();
        // Current network: root m0, lieutenant m1 with m2, m3, plus m4.
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[1]);
        w.sim_mut(m[3]).patron = Some(m[1]);
        w.sim_mut(m[4]).patron = Some(m[0]);
        // Rival network: root m5 with m6..m9.
        for &id in &m[6..10] {
            w.sim_mut(id).patron = Some(m[5]);
        }
        same_views(&mut w);
        fed(&mut w);
        for &id in &[m[1], m[2], m[3]] {
            w.sim_mut(id).starvation = 0.7;
        }
        w.sim_mut(m[1]).traits.set(Trait::Ambition, 0.0);
        w.sim_mut(m[1]).traits.set(Trait::Loyalty, 0.0);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 0.0);
        w.sim_mut(m[5]).traits.set(Trait::Generosity, 100.0);
        combat(&mut w, &m[0..5], 10.0);
        combat(&mut w, &m[5..10], 100.0);
        let f = Factions::build(&mut w);
        let nets = networks(&w, &f);
        let ls = measure(&mut w, &f);
        assert_eq!(ls.len(), 1);
        assert!(f.expected[f.pos_of(m[5]).unwrap()] > ls[0].strength);
        let mut moved = false;
        for _ in 0..1000 {
            act(&mut w, &f, &nets);
            if w.sim(m[1]).patron == Some(m[5]) {
                moved = true;
                break;
            }
        }
        assert!(moved, "a restless lieutenant defects to the better rival");
        assert_eq!(w.sim(m[1]).patron, Some(m[5]));
        for &id in &[m[2], m[3]] {
            assert_eq!(w.sim(id).patron, Some(m[1]), "followers come along");
            assert_eq!(social::leader_of(&w, id), m[5]);
        }
        assert_eq!(w.sim(m[4]).patron, Some(m[0]));
        assert_eq!(w.sim(m[1]).grievance, 0.0);
        assert_eq!(w.stats.lieutenant_defections, 1);
        assert_eq!(w.stats.lieutenant_breakaways, 0);
        assert_eq!(w.stats.lieutenant_followers_moved, 3);
        f.release(&mut w);
    }

    #[test]
    fn restless_lieutenant_stays_without_a_better_network_and_presses() {
        let mut w = world(6);
        let m = chain(&mut w);
        same_views(&mut w);
        fed(&mut w);
        for &id in &[m[1], m[2], m[3]] {
            w.sim_mut(id).starvation = 0.7;
        }
        w.sim_mut(m[1]).traits.set(Trait::Ambition, 0.0);
        w.sim_mut(m[1]).traits.set(Trait::Loyalty, 0.0);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 0.0);
        w.sim_mut(m[0]).traits.set(Trait::KinPreference, 0.0);
        // m5 is independent but far too weak to tempt the lieutenant.
        combat(&mut w, &m[0..4], 49.0);
        combat(&mut w, &m[1..4], 10.0);
        combat(&mut w, &[m[5]], 0.0);
        let f = Factions::build(&mut w);
        let nets = networks(&w, &f);
        let ls = measure(&mut w, &f);
        assert_eq!(ls.len(), 1);
        let unrest = w.sim(m[1]).grievance;
        assert!(unrest > RESTLESS_THRESHOLD);
        for _ in 0..500 {
            act(&mut w, &f, &nets);
        }
        assert_eq!(w.sim(m[1]).patron, Some(m[0]));
        assert!(w.sim(m[1]).grievance > unrest, "staying with a stingy patron keeps the unrest growing: {} -> {}, {} presses", unrest, w.sim(m[1]).grievance, w.stats.presses);
        assert_eq!(w.stats.lieutenant_defections, 0);
        assert_eq!(w.stats.lieutenant_breakaways, 0);
        assert!(w.stats.presses > 0);
        assert_eq!(w.stats.presses_refused, w.stats.presses);
        f.release(&mut w);
    }

    #[test]
    fn generous_patron_gives_in_about_food_without_recording_debt() {
        let mut w = world(5);
        let m = chain(&mut w);
        same_views(&mut w);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 100.0);
        w.sim_mut(m[0]).traits.set(Trait::KinPreference, 0.0);
        w.sim_mut(m[0]).store = 2.5;
        for (id, starvation) in [m[1], m[2], m[3]].into_iter().zip([0.5, 0.75, 1.0]) {
            w.sim_mut(id).starvation = starvation;
            w.sim_mut(id).debt = 0.4;
        }
        combat(&mut w, &m[0..1], 0.0);
        combat(&mut w, &m[1..4], 100.0);
        let f = Factions::build(&mut w);
        let nets = networks(&w, &f);
        let ls = measure(&mut w, &f);
        assert_eq!(ls.len(), 1);
        assert!(ls[0].hunger > 0.0);
        press(&mut w, &f, &nets, &ls[0], ls[0].boss.unwrap(), &mut Vec::new());

        assert_eq!(w.sim(m[0]).store, 0.25, "the patron keeps what the store cannot cover");
        for id in &m[1..4] {
            assert_eq!(w.sim(*id).starvation, 0.0, "starvation relieved for {id}");
            assert_eq!(w.sim(*id).debt, 0.4, "the food is a gift, not a loan");
        }
        assert_eq!(w.sim(m[1]).grievance, 0.0);
        assert_eq!(w.stats.presses, 1);
        assert_eq!(w.stats.presses_gave_in, 1);
        f.release(&mut w);
    }

    #[test]
    fn generous_patron_gives_in_about_customs_by_moving_their_views() {
        let mut w = world(7);
        let m = chain(&mut w);
        same_views(&mut w);
        for &id in &m[1..4] {
            w.sim_mut(id).norms = [0.1; culture::COUNT];
        }
        // Keep m5 and m6 in separate networks, so the group's views are far
        // enough from the six-adult network's average to grieve about customs.
        w.sim_mut(m[5]).patron = None;
        w.sim_mut(m[6]).patron = None;
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 100.0);
        w.sim_mut(m[0]).traits.set(Trait::KinPreference, 0.0);
        fed(&mut w);
        combat(&mut w, &m[1..4], 100.0);
        let f = Factions::build(&mut w);
        let nets = networks(&w, &f);
        let ls = measure(&mut w, &f);
        assert_eq!(ls.len(), 1);
        assert_eq!(ls[0].hunger, 0.0);
        let before = culture::gap(w.sim(m[0]).norms, ls[0].customs);
        assert!(before > 0.0);
        press(&mut w, &f, &nets, &ls[0], ls[0].boss.unwrap(), &mut Vec::new());

        let after = culture::gap(w.sim(m[0]).norms, ls[0].customs);
        assert!(after < before, "the patron's gap shrank from {before} to {after}");
        assert_eq!(w.sim(m[1]).grievance, 0.0);
        assert_eq!(w.stats.presses_gave_in, 1);
        f.release(&mut w);
    }

    #[test]
    fn stingy_patron_refuses_a_weak_group_and_leaves_food_untouched() {
        let mut w = world(5);
        let m = chain(&mut w);
        same_views(&mut w);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 0.0);
        w.sim_mut(m[0]).traits.set(Trait::KinPreference, 0.0);
        w.sim_mut(m[0]).store = 3.0;
        for &id in &m[1..4] {
            w.sim_mut(id).starvation = 0.5;
        }
        combat(&mut w, &m[1..4], 10.0);
        combat(&mut w, &[m[0]], 49.0);
        let f = Factions::build(&mut w);
        let nets = networks(&w, &f);
        let ls = measure(&mut w, &f);
        let pressure = ls[0].strength / (f.expected[ls[0].boss.unwrap()] - ls[0].strength).max(1.0);
        assert!(pressure < 1.0);
        let unrest = w.sim(m[1]).grievance;
        for _ in 0..1000 {
            press(&mut w, &f, &nets, &ls[0], ls[0].boss.unwrap(), &mut Vec::new());
            if w.stats.presses > 0 {
                break;
            }
        }

        assert_eq!(w.stats.presses, 1);
        assert_eq!(w.stats.presses_refused, 1);
        assert_eq!(w.sim(m[1]).grievance, unrest + REFUSAL_GRIEVANCE);
        assert_eq!(w.sim(m[0]).store, 3.0);
        for &id in &m[1..4] {
            assert_eq!(w.sim(id).starvation, 0.5);
        }
        f.release(&mut w);
    }

    #[test]
    fn stingy_patron_buys_off_a_dangerous_lieutenant_with_a_months_board() {
        let mut w = world(5);
        let m = chain(&mut w);
        same_views(&mut w);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 0.0);
        w.sim_mut(m[0]).traits.set(Trait::KinPreference, 0.0);
        w.sim_mut(m[0]).store = 3.0;
        w.sim_mut(m[2]).starvation = 0.25;
        w.sim_mut(m[3]).starvation = 0.5;
        combat(&mut w, &m[0..1], 0.0);
        combat(&mut w, &m[1..4], 100.0);
        let f = Factions::build(&mut w);
        let nets = networks(&w, &f);
        let ls = measure(&mut w, &f);
        let pressure = ls[0].strength / (f.expected[ls[0].boss.unwrap()] - ls[0].strength).max(1.0);
        assert!(pressure >= 1.0);
        w.sim_mut(m[1]).grievance = 1.0;
        press(&mut w, &f, &nets, &ls[0], ls[0].boss.unwrap(), &mut Vec::new());

        assert_eq!(w.sim(m[0]).store, 2.0);
        assert_eq!(w.sim(m[1]).starvation, -1.0, "board is capped at one month ahead");
        assert_eq!(w.sim(m[1]).grievance, 0.5);
        assert_eq!(w.stats.presses, 1);
        assert_eq!(w.stats.presses_bought_off, 1);
        f.release(&mut w);
    }

    #[test]
    fn only_one_lieutenant_per_network_presses_in_a_month() {
        let mut w = world(17);
        let m = w.tribe.members.clone();
        w.sim_mut(m[1]).patron = Some(m[0]);
        for &id in &m[2..7] {
            w.sim_mut(id).patron = Some(m[1]);
        }
        w.sim_mut(m[7]).patron = Some(m[0]);
        for &id in &m[8..11] {
            w.sim_mut(id).patron = Some(m[7]);
        }
        same_views(&mut w);
        for &id in &m[1..11] {
            w.sim_mut(id).starvation = 2.0;
        }
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 100.0);
        w.sim_mut(m[0]).traits.set(Trait::KinPreference, 0.0);
        w.sim_mut(m[0]).store = 100.0;
        combat(&mut w, &m[0..1], 1.0);
        combat(&mut w, &m[10..17], 1.0);
        combat(&mut w, &m[1..11], 1000.0);
        let f = Factions::build(&mut w);
        let nets = networks(&w, &f);
        let ls = measure(&mut w, &f);
        assert_eq!(ls.len(), 2);
        let mut pressed_networks = Vec::new();
        for l in &ls {
            press(&mut w, &f, &nets, l, l.boss.unwrap(), &mut pressed_networks);
        }

        assert_eq!(pressed_networks, vec![f.pos_of(m[0]).unwrap()]);
        assert_eq!(w.stats.presses, 1);
        assert_eq!(w.stats.presses_gave_in, 1);
        f.release(&mut w);
    }

    #[test]
    fn a_dead_patron_does_not_count_as_a_press() {
        let mut w = world(5);
        let m = chain(&mut w);
        same_views(&mut w);
        for &id in &m[1..4] {
            w.sim_mut(id).starvation = 0.5;
        }
        combat(&mut w, &m[1..4], 100.0);
        let f = Factions::build(&mut w);
        let nets = networks(&w, &f);
        let ls = measure(&mut w, &f);
        w.sim_mut(m[0]).alive = false;
        let mut pressed_networks = Vec::new();
        press(&mut w, &f, &nets, &ls[0], ls[0].boss.unwrap(), &mut pressed_networks);

        assert!(pressed_networks.is_empty());
        assert_eq!(w.stats.presses, 0);
        f.release(&mut w);
    }

    #[test]
    fn chief_and_bound_captive_never_move() {
        for make_bound in [false, true] {
            let mut w = world(5);
            let m = chain(&mut w);
            same_views(&mut w);
            fed(&mut w);
            for &id in &[m[1], m[2], m[3]] {
                w.sim_mut(id).starvation = 0.7;
            }
            w.sim_mut(m[1]).traits.set(Trait::Ambition, 100.0);
            w.sim_mut(m[1]).traits.set(Trait::Loyalty, 0.0);
            if make_bound {
                w.sim_mut(m[1]).bound_until = w.month + 12;
            }
            let f = Factions::build(&mut w);
            let nets = networks(&w, &f);
            let ls = measure(&mut w, &f);
            assert_eq!(ls.len(), 1);
            assert!(w.sim(m[1]).grievance > RESTLESS_THRESHOLD);
            if !make_bound {
                // A lieutenant who became chief after the snapshot still must not move.
                w.tribe.chief = Some(m[1]);
            }
            for _ in 0..500 {
                act(&mut w, &f, &nets);
            }
            assert_eq!(w.sim(m[1]).patron, Some(m[0]));
            assert_eq!(w.stats.lieutenant_defections, 0);
            assert_eq!(w.stats.lieutenant_breakaways, 0);
            f.release(&mut w);
        }
    }

    #[test]
    fn unrest_carries_over_months_until_a_lieutenant_breaks_away() {
        let mut w = world(5);
        let m = chain(&mut w);
        same_views(&mut w);
        fed(&mut w);
        for &id in &[m[1], m[2], m[3]] {
            w.sim_mut(id).starvation = 0.1;
        }
        w.sim_mut(m[1]).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(m[1]).traits.set(Trait::Loyalty, 0.0);
        let mut moved_month = None;
        for month in 1..=200 {
            let f = Factions::build(&mut w);
            let nets = networks(&w, &f);
            measure(&mut w, &f);
            if month == 1 {
                assert!((w.sim(m[1]).grievance - 0.1).abs() < 1e-5, "grievance {}", w.sim(m[1]).grievance);
            }
            if month == 2 {
                assert!((w.sim(m[1]).grievance - 0.19).abs() < 1e-5, "grievance {}", w.sim(m[1]).grievance);
            }
            act(&mut w, &f, &nets);
            f.release(&mut w);
            if w.sim(m[1]).patron.is_none() {
                moved_month = Some(month);
                break;
            }
        }
        assert!(moved_month.is_some_and(|month| month > 2), "unrest builds up across months before acting");
        assert_eq!(w.sim(m[2]).patron, Some(m[1]));
        assert_eq!(social::leader_of(&w, m[2]), m[1]);
        assert_eq!(w.sim(m[1]).grievance, 0.0);
        assert_eq!(w.stats.lieutenant_breakaways, 1);
        assert_eq!(w.stats.lieutenant_followers_moved, 3);
    }
}
