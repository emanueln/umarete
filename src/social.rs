//! Social structure: patronage, the factions it creates, and factions splitting
//! off to found their own tribe.
//!
//! Every adult may follow a patron. A patron's clients, their clients' clients
//! and so on form the patron's following; a sim with no patron heads a faction.
//! The chief heads the ruling faction. Clients give loyalty (they rally to
//! their patron's side in a fight, and vote as their patron does); patrons give
//! protection and share surplus food.

use crate::genes::Trait;
use crate::sim::{Sim, SimId};
use crate::world::{Tribe, World};
use rand::Rng;
use rand::seq::SliceRandom;
use std::collections::HashSet;

pub const NONE: u32 = u32::MAX;

/// Monthly chance an adult reconsiders who they follow.
const RECONSIDER_RATE: f64 = 0.1;
/// Non-kin adults an adult knows well enough to consider as patron each time.
const ACQUAINTANCES: usize = 4;
/// Extra standing the chief has as a patron.
const CHIEF_STANDING: f32 = 1.5;
/// Direct clients a patron can look after before their appeal starts to fade.
const CLIENTS_PER_PATRON: f32 = 5.0;
/// Longest patron chain walked when checking for cycles.
const MAX_CHAIN: usize = 10_000;

/// Living adult parents, children, siblings and partner (in any tribe).
pub fn kin_of(world: &World, id: SimId) -> Vec<SimId> {
    let s = world.sim(id);
    let mut kin: Vec<SimId> = s.mother.into_iter().chain(s.father).chain(s.partner).chain(s.children.iter().copied()).collect();
    if let Some(m) = s.mother {
        kin.extend(world.sim(m).children.iter().copied().filter(|&c| c != id));
    }
    kin.sort_unstable();
    kin.dedup();
    kin.retain(|&k| {
        let k = world.sim(k);
        k.alive && k.is_adult()
    });
    kin
}

pub fn close_kin(a: &Sim, b: &Sim) -> bool {
    a.mother == Some(b.id)
        || a.father == Some(b.id)
        || b.mother == Some(a.id)
        || b.father == Some(a.id)
        || a.partner == Some(b.id)
        || (a.mother.is_some() && a.mother == b.mother)
}

/// How strongly a sim favours kin, as a 0..1 weight.
pub fn kin_bias(sim: &Sim) -> f32 {
    sim.t(Trait::KinPreference) / 100.0
}

/// Chance a relative joins a fight on a sim's side.
pub fn kin_join_chance(relative: &Sim) -> f32 {
    relative.t(Trait::Loyalty) / 100.0 * (0.25 + 0.75 * kin_bias(relative))
}

/// The patronage forest of the active tribe's adults, rebuilt every month.
pub struct Factions {
    pub adults: Vec<SimId>,
    /// SimId -> position in `adults` (borrowed from `World::index_scratch`).
    pos: Vec<u32>,
    /// Patron's position, or NONE.
    pub patron: Vec<u32>,
    client_start: Vec<u32>,
    client_list: Vec<u32>,
    /// Position of the faction leader at the top of each sim's chain.
    pub root: Vec<u32>,
    /// Combat power a sim can expect to field: their own plus each follower's,
    /// weighted by the chance the whole chain up to them turns out.
    pub expected: Vec<f32>,
}

impl Factions {
    pub fn build(world: &mut World) -> Factions {
        let adults: Vec<SimId> = world
            .tribe
            .members
            .iter()
            .copied()
            .filter(|&id| {
                let s = world.sim(id);
                s.alive && s.is_adult()
            })
            .collect();
        let n = adults.len();
        let mut pos = std::mem::take(&mut world.index_scratch);
        pos.resize(world.sims.len(), NONE);
        for (i, &id) in adults.iter().enumerate() {
            pos[id as usize] = i as u32;
        }

        // Drop patrons who died, left, or were never valid; the chief follows no one.
        let chief = world.tribe.chief;
        let mut patron = vec![NONE; n];
        for (i, &id) in adults.iter().enumerate() {
            let Some(p) = world.sim(id).patron else { continue };
            if pos[p as usize] != NONE && Some(id) != chief && p != id {
                patron[i] = pos[p as usize];
            } else {
                world.sim_mut(id).patron = None;
            }
        }

        // Faction leaders. A chain that loops (shouldn't happen) is cut at the
        // sim being examined, who becomes independent.
        let mut root = vec![NONE; n];
        for i in 0..n {
            let (mut j, mut steps) = (i, 0);
            while patron[j] != NONE {
                j = patron[j] as usize;
                steps += 1;
                if steps > n {
                    patron[i] = NONE;
                    world.sim_mut(adults[i]).patron = None;
                    j = i;
                    break;
                }
            }
            root[i] = j as u32;
        }

        // Client lists, as compressed rows.
        let mut client_start = vec![0u32; n + 1];
        for &p in &patron {
            if p != NONE {
                client_start[p as usize + 1] += 1;
            }
        }
        for i in 0..n {
            client_start[i + 1] += client_start[i];
        }
        let mut fill = client_start.clone();
        let mut client_list = vec![0u32; client_start[n] as usize];
        for (i, &p) in patron.iter().enumerate() {
            if p != NONE {
                client_list[fill[p as usize] as usize] = i as u32;
                fill[p as usize] += 1;
            }
        }

        // Expected strength, accumulated from the leaves up (reverse BFS order).
        let mut order: Vec<usize> = (0..n).filter(|&i| patron[i] == NONE).collect();
        let mut head = 0;
        while head < order.len() {
            let i = order[head];
            head += 1;
            for &c in &client_list[client_start[i] as usize..client_start[i + 1] as usize] {
                order.push(c as usize);
            }
        }
        let mut expected: Vec<f32> = adults.iter().map(|&id| world.sim(id).combat_power()).collect();
        for &i in order.iter().rev() {
            if patron[i] != NONE {
                let share = world.sim(adults[i]).t(Trait::Loyalty) / 100.0 * expected[i];
                expected[patron[i] as usize] += share;
            }
        }

        Factions { adults, pos, patron, client_start, client_list, root, expected }
    }

    /// Hand the scratch table back, cleared.
    pub fn release(self, world: &mut World) {
        let mut pos = self.pos;
        for &id in &self.adults {
            if (id as usize) < pos.len() {
                pos[id as usize] = NONE;
            }
        }
        world.index_scratch = pos;
    }

    pub fn len(&self) -> usize {
        self.adults.len()
    }

    pub fn pos_of(&self, id: SimId) -> Option<usize> {
        match self.pos.get(id as usize) {
            Some(&p) if p != NONE => Some(p as usize),
            _ => None,
        }
    }

    pub fn clients(&self, i: usize) -> &[u32] {
        &self.client_list[self.client_start[i] as usize..self.client_start[i + 1] as usize]
    }

    /// `i` and everyone below them.
    pub fn following(&self, i: usize) -> Vec<usize> {
        let mut out = vec![i];
        let mut head = 0;
        while head < out.len() {
            let j = out[head];
            head += 1;
            out.extend(self.clients(j).iter().map(|&c| c as usize));
        }
        out
    }

    /// Whether `ancestor` is somewhere above `i` in the patron chain.
    pub fn is_below(&self, i: usize, ancestor: usize) -> bool {
        let mut j = i;
        while self.patron[j] != NONE {
            j = self.patron[j] as usize;
            if j == ancestor {
                return true;
            }
        }
        false
    }

    /// Rally a following for a fight: each client joins with a chance equal to
    /// their loyalty, and only if their own patron joined. `skip` (and those
    /// below it) won't come: they have their own fight.
    pub fn rally(&self, world: &mut World, leader: usize, skip: Option<usize>) -> Vec<SimId> {
        let mut allies = Vec::new();
        let mut stack = vec![leader];
        while let Some(i) = stack.pop() {
            for &c in self.clients(i) {
                let c = c as usize;
                if Some(c) == skip {
                    continue;
                }
                let loyalty = world.sim(self.adults[c]).t(Trait::Loyalty) as f64 / 100.0;
                if world.rng.gen_bool(loyalty.clamp(0.0, 1.0)) {
                    allies.push(self.adults[c]);
                    stack.push(c);
                }
            }
        }
        allies
    }
}

/// Some adults look around for a better patron: someone stronger than they are,
/// weighted by generosity, and by kinship as much as their kin preference says.
/// Loyalty makes them stick with their current patron.
pub fn update_patrons(world: &mut World, f: &Factions) {
    let chief = world.tribe.chief;
    let standing = |world: &World, i: usize| {
        let p = world.sim(f.adults[i]);
        let chief_bonus = if Some(p.id) == chief { CHIEF_STANDING } else { 1.0 };
        // A patron's food and attention are spread over their clients.
        let attention = 1.0 / (1.0 + f.clients(i).len() as f32 / CLIENTS_PER_PATRON).sqrt();
        f.expected[i] * chief_bonus * (0.5 + p.t(Trait::Generosity) / 100.0) * attention
    };
    for i in 0..f.len() {
        let id = f.adults[i];
        if Some(id) == chief || !world.rng.gen_bool(RECONSIDER_RATE) {
            continue;
        }
        let (my_kin_bias, my_patron, my_loyalty) = {
            let me = world.sim(id);
            (kin_bias(me), me.patron, me.t(Trait::Loyalty))
        };
        let own = f.expected[i];
        let score = |world: &World, j: usize| {
            let kin = close_kin(world.sim(id), world.sim(f.adults[j]));
            standing(world, j) * if kin { 1.0 + 2.0 * my_kin_bias } else { 1.0 }
        };

        let mut options: Vec<usize> = kin_of(world, id).into_iter().filter_map(|k| f.pos_of(k)).collect();
        for _ in 0..ACQUAINTANCES {
            options.push(world.rng.gen_range(0..f.len()));
        }
        let current = my_patron.and_then(|p| f.pos_of(p));
        let stickiness = 1.0 + my_loyalty / 100.0;
        let mut best: Option<(usize, f32)> = current.map(|c| (c, score(world, c) * stickiness));
        for j in options {
            if j == i || Some(j) == current || standing(world, j) <= own || would_cycle(world, id, f.adults[j]) {
                continue;
            }
            let s = score(world, j);
            if best.is_none_or(|(_, b)| s > b) {
                best = Some((j, s));
            }
        }
        // Outgrown your patron? Go your own way.
        if let Some((j, _)) = best
            && Some(j) == current
            && standing(world, j) <= own
        {
            best = None;
        }
        world.sim_mut(id).patron = best.map(|(j, _)| f.adults[j]);
    }
}

/// Following `patron` would put `id` above themselves in the chain.
fn would_cycle(world: &World, id: SimId, patron: SimId) -> bool {
    let mut p = Some(patron);
    for _ in 0..MAX_CHAIN {
        match p {
            Some(x) if x == id => return true,
            Some(x) => p = world.sim(x).patron,
            None => return false,
        }
    }
    true
}

/// A faction leaves with their households and founds a new tribe, taking a
/// share of the territory and food store in proportion to their numbers.
pub fn split(world: &mut World, f: &Factions, leader: usize) {
    let chief = world.tribe.chief;
    let mut leaving: HashSet<SimId> = f.following(leader).into_iter().map(|i| f.adults[i]).collect();
    // Partners come along, unless the partner is the chief: then the couple parts.
    let adults_leaving: Vec<SimId> = leaving.iter().copied().collect();
    for a in adults_leaving {
        let Some(p) = world.sim(a).partner else { continue };
        if Some(p) == chief || !world.sim(p).alive {
            world.sim_mut(a).partner = None;
            world.sim_mut(p).partner = None;
        } else {
            leaving.insert(p);
        }
    }
    // Children (and the unborn) go with their mother, or with their father if she is gone.
    let members = world.tribe.members.clone();
    for &m in &members {
        let s = world.sim(m);
        if s.is_adult() || leaving.contains(&m) {
            continue;
        }
        let mother_here = s.mother.is_some_and(|mo| world.sim(mo).alive && members.contains(&mo));
        let goes = match (s.mother, s.father) {
            (Some(mo), _) if mother_here => leaving.contains(&mo),
            (_, Some(fa)) => leaving.contains(&fa),
            _ => false,
        };
        if goes {
            leaving.insert(m);
        }
    }

    let share = leaving.len() as f32 / members.len() as f32;
    let id = world.next_tribe_id;
    world.next_tribe_id += 1;
    let mut tribe = Tribe::new(id, world.tribe.territory * share, world.tribe.election);
    tribe.food_store = world.tribe.food_store * share;
    tribe.members = members.iter().copied().filter(|m| leaving.contains(m)).collect();
    world.tribe.territory -= tribe.territory;
    world.tribe.food_store -= tribe.food_store;
    world.tribe.members.retain(|m| !leaving.contains(m));

    // Patron ties across the new border lapse.
    for &m in &world.tribe.members.clone() {
        if world.sim(m).patron.is_some_and(|p| leaving.contains(&p)) {
            world.sim_mut(m).patron = None;
        }
    }
    for &m in &tribe.members {
        if world.sim(m).patron.is_some_and(|p| !leaving.contains(&p)) {
            world.sim_mut(m).patron = None;
        }
        world.sim_mut(m).grievance = 0.0;
    }
    world.stats.splits += 1;
    world.new_tribes.push(tribe);
}

/// Pick `k` distinct items at random (or all of them).
pub fn sample<T: Copy>(items: &[T], k: usize, rng: &mut impl Rng) -> Vec<T> {
    items.choose_multiple(rng, k).copied().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::politics::ElectionMethod;
    use crate::sim::ages;
    use crate::world::Config;

    fn world(population: u32) -> World {
        let cfg = Config {
            capacity: 100.0,
            starting_population: population,
            years: 0,
            election: ElectionMethod::Tournament,
            forced_policy: None,
            challenges: true,
            mutation_rate: 0.01,
            spoilage: 0.05,
        };
        let mut w = World::new(cfg, 3);
        w.activate(0);
        w
    }

    #[test]
    fn following_and_expected_strength_flow_up_the_chain() {
        let mut w = world(4);
        let m = w.tribe.members.clone();
        // m1 follows m0, m2 follows m1; m3 is independent.
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[1]);
        let f = Factions::build(&mut w);
        let (p0, p1, p2, p3) = (f.pos_of(m[0]).unwrap(), f.pos_of(m[1]).unwrap(), f.pos_of(m[2]).unwrap(), f.pos_of(m[3]).unwrap());
        assert_eq!(f.root[p2] as usize, p0);
        assert_eq!(f.root[p3] as usize, p3);
        assert!(f.is_below(p2, p0));
        assert_eq!(f.following(p0).len(), 3);
        assert!(f.expected[p0] > w.sim(m[0]).combat_power());
        assert!(f.expected[p0] > f.expected[p1]);
        f.release(&mut w);
        assert!(would_cycle(&w, m[0], m[2]), "m0 following m2 would make a loop");
        assert!(!would_cycle(&w, m[3], m[2]));
    }

    #[test]
    fn split_takes_households_and_a_share_of_land() {
        let mut w = world(10);
        let m = w.tribe.members.clone();
        w.tribe.chief = Some(m[0]);
        // m5 leads m6..m8; m6 has a partner m1 (outside the faction) and a child.
        for &c in &m[6..9] {
            w.sim_mut(c).patron = Some(m[5]);
        }
        w.sim_mut(m[6]).partner = Some(m[1]);
        w.sim_mut(m[1]).partner = Some(m[6]);
        let g = w.sim(m[6]).genome.clone();
        let child = w.add_sim(g, Some(m[1]), Some(m[6]), ages::ADULT - 50);
        w.tribe.members.push(child);
        let land = w.tribe.territory;

        let f = Factions::build(&mut w);
        let leader = f.pos_of(m[5]).unwrap();
        split(&mut w, &f, leader);
        f.release(&mut w);

        let new = &w.new_tribes[0];
        for id in [m[5], m[6], m[7], m[8], m[1], child] {
            assert!(new.members.contains(&id), "{id} should have left");
            assert!(!w.tribe.members.contains(&id));
        }
        assert_eq!(new.members.len() + w.tribe.members.len(), 11);
        assert!((new.territory + w.tribe.territory - land).abs() < 1e-3);
        assert!((new.territory / land - 6.0 / 11.0).abs() < 1e-3);
    }
}
