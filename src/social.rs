//! Social structure: patronage, the factions it creates, and factions splitting
//! off to found their own tribe.
//!
//! Every adult may follow a patron. A patron's clients, their clients' clients
//! and so on form the patron's following; a sim with no patron heads a faction.
//! The chief heads the ruling faction, if there is one. Clients give loyalty
//! (they rally to their patron's side in a fight, vote as their patron does,
//! and pass a share of their surplus up); patrons give protection and share
//! surplus food down. Patrons are judged by their strength, generosity,
//! prestige, and how well their current clients are doing.

use crate::bondage;
use crate::genes::Trait;
use crate::sim::{Sim, SimId};
use crate::specialists;
use crate::tongue;
use crate::warbands;
use crate::world::{Tribe, World};
use crate::writing;
use rand::Rng;
use rand::seq::SliceRandom;
use std::collections::{HashMap, HashSet};

pub const NONE: u32 = u32::MAX;

/// Monthly chance an adult reconsiders who they follow.
const RECONSIDER_RATE: f64 = 0.1;
/// Non-kin adults an adult knows well enough to consider as patron each time.
const ACQUAINTANCES: usize = 4;
/// Extra standing the chief has as a patron.
const CHIEF_STANDING: f32 = 1.5;
/// Network store at which it adds half its maximum appeal to a patron.
const STORE_HALF: f32 = 5.0;
/// Prestige at which renown reaches one half.
const PRESTIGE_HALF: f32 = 10.0;
/// Direct clients a patron can look after before their appeal starts to fade.
const CLIENTS_PER_PATRON: f32 = 5.0;
/// Longest patron chain walked when checking for cycles.
const MAX_CHAIN: usize = 10_000;

/// Living adult parents, children, siblings and partner (in any tribe).
pub fn kin_of(world: &World, id: SimId) -> Vec<SimId> {
    let mut kin: Vec<SimId> = each_of_kin(world, id).collect();
    kin.sort_unstable();
    kin.dedup();
    kin
}

/// The same in no order, and some of them more than once.
pub(crate) fn each_of_kin(world: &World, id: SimId) -> impl Iterator<Item = SimId> + '_ {
    let s = world.sim(id);
    let here = move |k: &SimId| {
        let k = world.sim(*k);
        k.alive && k.is_adult()
    };
    let siblings = s.mother.into_iter().flat_map(move |m| world.sim(m).children.iter().copied().filter(move |&c| c != id));
    // A man and the concubines he keeps.
    [s.mother, s.father, s.partner].into_iter().flatten().chain(s.wives.iter().chain(&s.children).copied()).chain(s.concubine_of.iter().chain(&s.concubines).copied()).chain(siblings).filter(here)
}

/// Where those of someone's kin are among the grown-ups of the active tribe, in the order
/// of their ids. Most of anyone's family is dead, small or elsewhere, which `f` can tell
/// without going to look.
fn kin_here(world: &World, f: &Factions, id: SimId, kin: &mut Vec<SimId>) {
    kin.clear();
    let s = world.sim(id);
    let here = |k: &SimId| f.pos_of(*k).is_some() && world.sim(*k).alive && world.sim(*k).is_adult();
    let family = [s.mother, s.father, s.partner].into_iter().flatten().chain(s.wives.iter().chain(&s.children).copied());
    kin.extend(family.chain(s.concubine_of.iter().chain(&s.concubines).copied()).filter(here));
    if let Some(m) = s.mother {
        kin.extend(world.sim(m).children.iter().copied().filter(|&c| c != id).filter(here));
    }
    kin.sort_unstable();
    kin.dedup();
}

pub fn close_kin(a: &Sim, b: &Sim) -> bool {
    a.mother == Some(b.id)
        || a.father == Some(b.id)
        || b.mother == Some(a.id)
        || b.father == Some(a.id)
        || a.partner == Some(b.id)
        || b.partner == Some(a.id)
        || a.concubine_of == Some(b.id)
        || b.concubine_of == Some(a.id)
        || (a.mother.is_some() && a.mother == b.mother)
        // Those taken in as a child are theirs as well (see `families`).
        || a.children.contains(&b.id)
        || b.children.contains(&a.id)
}

/// How strongly a sim favours kin, as a 0..1 weight.
pub fn kin_bias(sim: &Sim) -> f32 {
    sim.t(Trait::KinPreference) / 100.0
}

/// Chance a patron gives in to someone: their generosity, boosted for close kin.
pub(crate) fn generosity_chance(patron: &Sim, other: &Sim) -> f64 {
    let generosity = patron.t(Trait::Generosity) / 100.0;
    if close_kin(patron, other) {
        (1.0 - (1.0 - generosity) * (1.0 - kin_bias(patron))) as f64
    } else {
        generosity as f64
    }
}

/// Prestige as a 0..1 renown score.
pub fn renown(sim: &Sim) -> f32 {
    sim.prestige / (sim.prestige + PRESTIGE_HALF)
}

/// How readily the active tribe's members turn out for each other: 0.5x to
/// 1.5x, from the tribe's cohesion.
pub fn solidarity(world: &World) -> f32 {
    solidarity_in(&world.tribe)
}

/// The same for any tribe.
pub(crate) fn solidarity_in(tribe: &Tribe) -> f32 {
    0.5 + tribe.cohesion
}

/// Chance a relative joins a fight on a sim's side.
pub fn kin_join_chance(world: &World, relative: &Sim) -> f32 {
    if crate::living::is(world, relative.id) { return 0.0; }
    kin_join_chance_at(relative, solidarity(world))
}

/// The same where people turn out for each other that readily.
pub(crate) fn kin_join_chance_at(relative: &Sim, solidarity: f32) -> f32 {
    (relative.t(Trait::Loyalty) / 100.0 * (0.25 + 0.75 * kin_bias(relative)) * solidarity).min(1.0)
}

/// What a sim can be expected to add in a fight: their combat power, as far
/// as custom lets them fight (see `culture::fights`).
pub fn fighting_power(world: &World, sim: &Sim, division: f32) -> f32 {
    sim.combat_power(world) * crate::culture::fights(sim, division)
}

/// Chance a client turns out for their patron.
fn turnout(world: &World, client: &Sim) -> f32 {
    if crate::living::is(world, client.id) { return 0.0; }
    (client.t(Trait::Loyalty) / 100.0 * solidarity(world)).min(1.0)
}

/// Everyone above a sim in their patron chain, nearest first. Chains can close
/// into a loop for a moment when captives change hands (`Factions::build` cuts
/// it the next month), so the walk is bounded.
pub(crate) fn patrons_of(world: &World, id: SimId) -> impl Iterator<Item = SimId> + '_ {
    std::iter::successors(world.sim(id).patron, |&p| world.sim(p).patron).take(MAX_CHAIN)
}

/// Everyone below each head among some people, for whoever has many heads to ask about:
/// good for as long as nobody changes patron.
pub(crate) struct Ranks(HashMap<SimId, Vec<(SimId, SimId)>>);

impl Ranks {
    pub(crate) fn new(world: &World, people: impl Iterator<Item = SimId>) -> Self {
        let mut under: HashMap<SimId, Vec<(SimId, SimId)>> = HashMap::new();
        for id in people {
            let mut below = id;
            for head in patrons_of(world, id) {
                let all = under.entry(head).or_default();
                // Only in a loop does anyone come by the same head twice.
                if all.last().is_some_and(|x| x.0 == id) {
                    break;
                }
                all.push((id, below));
                below = head;
            }
        }
        Ranks(under)
    }

    /// Those below a head, in the order they were given, with the head's own client they come under.
    pub(crate) fn under(&self, head: SimId) -> &[(SimId, SimId)] {
        self.0.get(&head).map_or(&[], |all| all)
    }
}

/// Who follows each person directly, in the order they were given: good for as long as nobody
/// changes patron.
pub(crate) struct Clients(Vec<(SimId, u32, SimId)>);

impl Clients {
    /// From pairs of a patron and a client.
    pub(crate) fn new(pairs: impl Iterator<Item = (SimId, SimId)>) -> Self {
        let mut all: Vec<(SimId, u32, SimId)> = pairs.enumerate().map(|(i, (patron, client))| (patron, i as u32, client)).collect();
        all.sort_unstable();
        Clients(all)
    }

    /// Those of the active tribe.
    pub(crate) fn of_tribe(world: &World) -> Self {
        Self::new(world.tribe.members.iter().filter_map(|&id| Some((world.sim(id).patron?, id))))
    }

    pub(crate) fn of(&self, patron: SimId) -> impl Iterator<Item = SimId> + '_ {
        let from = self.0.partition_point(|x| x.0 < patron);
        self.0[from..].iter().take_while(move |x| x.0 == patron).map(|x| x.2)
    }
}

/// The leader at the top of a sim's patron chain (the sim itself if independent).
pub fn leader_of(world: &World, id: SimId) -> SimId {
    let mut top = id;
    for _ in 0..MAX_CHAIN {
        match world.sim(top).patron {
            Some(p) if p != id && world.sim(p).alive => top = p,
            _ => break,
        }
    }
    top
}

/// Faction leaders allied with `leader` by marriage.
pub fn allies_of(world: &World, leader: SimId) -> Vec<SimId> {
    world
        .tribe
        .alliances
        .iter()
        .filter_map(|&(a, b)| if a == leader { Some(b) } else if b == leader { Some(a) } else { None })
        .collect()
}

/// A marriage across two factions allies their leaders.
pub fn marriage_alliance(world: &mut World, a: SimId, b: SimId) {
    let (la, lb) = (leader_of(world, a), leader_of(world, b));
    if la == lb {
        return;
    }
    let pair = (la.min(lb), la.max(lb));
    if !world.tribe.alliances.contains(&pair) {
        world.tribe.alliances.push(pair);
        world.stats.alliances_formed += 1;
    }
}

/// Move someone's marriage alliances to their successor: every pair involving
/// `from` involves `to` instead, kept ordered and unique, self-pairs dropped.
pub(crate) fn transfer_alliances(world: &mut World, from: SimId, to: SimId) {
    let old = std::mem::take(&mut world.tribe.alliances);
    let mut alliances: Vec<(SimId, SimId)> = Vec::with_capacity(old.len());
    for (a, b) in old {
        let (a, b) = if a == from {
            (to, b)
        } else if b == from {
            (a, to)
        } else {
            (a, b)
        };
        if a == b {
            continue;
        }
        let pair = (a.min(b), a.max(b));
        if !alliances.contains(&pair) {
            alliances.push(pair);
        }
    }
    world.tribe.alliances = alliances;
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
    /// Those who live by fighting, each with whoever feeds them for it (see
    /// `specialists`). They always turn out for them, and for no other patron.
    fighters: Vec<(u32, u32)>,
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
                // A captive whose captor is gone (and left no heir) goes free.
                let month = world.month;
                let s = world.sim_mut(id);
                s.patron = None;
                // What becomes of someone with a holder is settled when the holder is
                // buried, or at the end of the month (see `bondage`).
                if s.bond.is_none() {
                    s.bound_until = s.bound_until.min(month);
                }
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
        let division = world.tribe.customs[crate::culture::DIVISION];
        // Those who fight in a warband count for more together.
        let own = |s: &Sim| fighting_power(world, s, division) * warbands::expected_bonus(world, s);
        let mut expected: Vec<f32> = adults.iter().map(|&id| own(world.sim(id))).collect();
        let mut fighters = Vec::new();
        for (i, &id) in adults.iter().enumerate() {
            let s = world.sim(id);
            let Some(employer) = s.retainer_of.filter(|_| specialists::is_fighter(s)) else { continue };
            if employer != id && pos[employer as usize] != NONE {
                fighters.push((i as u32, pos[employer as usize]));
            }
        }
        for &(i, employer) in &fighters {
            if !world.sim(adults[i as usize]).sits_out {
                let s = world.sim(adults[i as usize]);
                expected[employer as usize] += s.combat_power(world) * warbands::expected_bonus(world, s);
            }
        }
        for &i in order.iter().rev() {
            if patron[i] != NONE {
                let sent = if fighters.iter().any(|x| x.0 as usize == i) {
                    (expected[i] - own(world.sim(adults[i]))).max(0.0)
                } else {
                    expected[i]
                };
                let share = turnout(world, world.sim(adults[i])) * sent;
                expected[patron[i] as usize] += share;
            }
        }

        // Alliances last only while both sides are still independent faction leaders here.
        let leads = |x: SimId| pos[x as usize] != NONE && patron[pos[x as usize] as usize] == NONE;
        if !world.tribe.alliances.iter().all(|&(a, b)| leads(a) && leads(b)) {
            world.tribe.alliances.retain(|&(a, b)| leads(a) && leads(b));
        }

        Factions { adults, pos, patron, client_start, client_list, root, expected, fighters }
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

    /// Whether `i` is a fighter fed by `employer`.
    pub fn fights_for(&self, i: usize, employer: usize) -> bool {
        self.fighters.contains(&(i as u32, employer as u32))
    }

    /// How much of what `i` can expect to field is people who live by fighting:
    /// those they feed, those their followers would bring, and they themselves.
    pub fn standing(&self, world: &World, i: usize) -> f32 {
        let division = world.tribe.customs[crate::culture::DIVISION];
        let power = |&(fighter, employer): &(u32, u32)| {
            let s = world.sim(self.adults[fighter as usize]);
            let together = warbands::expected_bonus(world, s);
            if fighter as usize == i {
                return fighting_power(world, s, division) * together;
            }
            // They come if everyone between their employer and `i` does.
            if s.sits_out { 0.0 } else { self.comes(world, employer as usize, i) * s.combat_power(world) * together }
        };
        self.fighters.iter().map(power).sum()
    }

    /// Chance that `j` and everyone between them and `i` answer a call from `i`.
    pub(crate) fn comes(&self, world: &World, mut j: usize, i: usize) -> f32 {
        let mut comes = 1.0;
        while j != i {
            if self.patron[j] == NONE {
                return 0.0;
            }
            comes *= turnout(world, world.sim(self.adults[j]));
            j = self.patron[j] as usize;
        }
        comes
    }

    /// How much `i` can expect to field against another tribe: priests back
    /// them in quarrels at home, but go to no war.
    pub fn at_war(&self, world: &World, i: usize) -> f32 {
        let division = world.tribe.customs[crate::culture::DIVISION];
        let priests = (0..self.len()).filter(|&j| j != i && specialists::is_priest(world.sim(self.adults[j])));
        self.expected[i] - priests.map(|j| self.comes(world, j, i) * fighting_power(world, world.sim(self.adults[j]), division)).sum::<f32>()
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
    /// their loyalty, and only if their own patron joined. Those in `skip` (and
    /// those below them) won't come: they have their own side. The fighters that
    /// any of them feed always do, whoever they follow.
    pub fn rally(&self, world: &mut World, leader: usize, skip: &[usize]) -> Vec<SimId> {
        self.rally_with(world, leader, skip, None)
    }

    pub(crate) fn rally_with(&self, world: &mut World, leader: usize, skip: &[usize], trial: Option<&mut rand_chacha::ChaCha8Rng>) -> Vec<SimId> {
        let mut trial = trial;
        let mut allies = Vec::new();
        let mut stack = vec![leader];
        while let Some(i) = stack.pop() {
            for &(fighter, employer) in &self.fighters {
                let id = self.adults[fighter as usize];
                if employer as usize == i && !skip.contains(&(fighter as usize)) && fighter as usize != leader && !world.sim(id).sits_out {
                    allies.push(id);
                }
            }
            for &c in self.clients(i) {
                let c = c as usize;
                // Nobody arms those they hold.
                if skip.contains(&c) || world.sim(self.adults[c]).bond.is_some() {
                    continue;
                }
                let chance = turnout(world, world.sim(self.adults[c])) as f64;
                if trial.as_deref_mut().unwrap_or(&mut world.rng).gen_bool(chance.clamp(0.0, 1.0)) {
                    // Someone sitting out still sends her people.
                    if !world.sim(self.adults[c]).sits_out && self.fighters.iter().all(|x| x.0 as usize != c) {
                        allies.push(self.adults[c]);
                    }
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
        let clients = f.clients(i);
        let attention = 1.0 / (1.0 + clients.len() as f32 / CLIENTS_PER_PATRON).sqrt();
        // Prospective clients look at how the patron's current clients are doing.
        let hunger = if clients.is_empty() {
            0.0
        } else {
            clients.iter().map(|&c| world.sim(f.adults[c as usize]).starvation.max(0.0)).sum::<f32>() / clients.len() as f32
        };
        let welfare = 1.0 / (1.0 + hunger);
        // A patron can promise their own food, even if their spouse
        // keeps it. Holding the key to the camp's store counts for nothing.
        let store = world.sim(crate::household::owner(world, p.id)).store;
        let reserves = 1.0 + store / (store + STORE_HALF);
        f.expected[i] * chief_bonus * (0.5 + p.t(Trait::Generosity) / 100.0) * attention * (1.0 + renown(p)) * welfare * reserves * specialists::appeal(p)
    };
    let mut kin = Vec::new();
    for i in 0..f.len() {
        let id = f.adults[i];
        let snapshot = if f.patron[i] == NONE { None } else { Some(f.adults[f.patron[i] as usize]) };
        // Anyone whose patron already changed since the snapshot (a lieutenant
        // who acted, a new chief, a successor's clients) was decided this month.
        if Some(id) == chief
            || crate::living::is(world, id)
            || world.sim(id).is_bound(world.month)
            || world.sim(id).patron != snapshot
            || !world.rng.gen_bool(RECONSIDER_RATE)
        {
            continue;
        }
        let (my_kin_bias, my_patron, my_loyalty) = {
            let me = world.sim(id);
            (kin_bias(me), me.patron, me.t(Trait::Loyalty))
        };
        let own = f.expected[i];
        let score = |world: &World, j: usize| {
            let kin = close_kin(world.sim(id), world.sim(f.adults[j]));
            standing(world, j) * if kin { 1.0 + 2.0 * my_kin_bias } else { 1.0 } * tongue::own_kind(world, id, f.adults[j])
        };

        kin_here(world, f, id, &mut kin);
        let mut options: Vec<usize> = kin.iter().filter_map(|&k| f.pos_of(k)).collect();
        for _ in 0..ACQUAINTANCES {
            options.push(crate::maths::pick(&mut world.rng, f.len()));
        }
        let current = my_patron.and_then(|p| f.pos_of(p));
        let mut stickiness = 1.0 + my_loyalty / 100.0;
        if world.cfg.household_stores {
            stickiness += world.sim(id).gratitude;
        }
        let mut best: Option<(usize, f32)> = current.map(|c| (c, score(world, c) * stickiness));
        for j in options {
            if j == i || Some(j) == current || standing(world, j) <= own || would_cycle(world, id, f.adults[j]) {
                continue;
            }
            let s = score(world, j);
            if best.is_none_or(|(_, b)| s > b) && !crate::crime::shuns(world, f.adults[j], id) {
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
        let new_patron = best.map(|(j, _)| f.adults[j]);
        if new_patron != my_patron {
            change_patron(world, id, new_patron);
        }
    }
}

/// Switch patrons. Leaving a network with debts unpaid is a default: the
/// network takes the loss and the debtor's credit is ruined. A faction leader
/// who takes a patron brings their network's store into the new one.
pub fn change_patron(world: &mut World, id: SimId, patron: Option<SimId>) {
    let old_leader = leader_of(world, id);
    let was_leader = old_leader == id;
    let creditor = writing::creditor(world, id);
    world.sim_mut(id).patron = patron;
    world.sim_mut(id).gratitude = 0.0;
    let new_leader = leader_of(world, id);
    if !was_leader && new_leader != old_leader && world.sim(id).debt > 0.0 {
        let owed = world.sim(id).debt;
        writing::recover(world, id, creditor.or(Some(old_leader)));
        let written = world.cfg.writing;
        let sim = world.sim_mut(id);
        let lost = std::mem::take(&mut sim.debt);
        // Whoever pays some of it is trusted that much more than one who pays none.
        if !written {
            sim.credit = 0.0;
        } else if lost > writing::DUST {
            sim.credit *= 1.0 - lost / owed;
        }
        world.stats.defaulted += lost;
    }
    if !world.cfg.household_stores && was_leader && new_leader != id {
        let store = std::mem::take(&mut world.sim_mut(id).store);
        world.sim_mut(new_leader).store += store;
    }
}

/// Following `patron` would put `id` above themselves in the chain.
pub(crate) fn would_cycle(world: &World, id: SimId, patron: SimId) -> bool {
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

/// A group leaves with their households and founds a new tribe, taking a
/// share of the food store in proportion to their numbers. `leaders` are
/// positions in `f` (a faction leader, or a challenger and the rebels who
/// follow them). It settles land at the end of the month (see `World::settle`).
pub fn split(world: &mut World, f: &Factions, leaders: &[usize]) {
    let Some(&leader) = leaders.first() else { return };
    let (leaving, divorces) = departing(world, f, leaders);
    found(world, f, leader, leaving, divorces);
}

/// The following is the one that set out, even if its head fell on the way.
pub(crate) fn split_survivors(world: &mut World, f: &Factions, leaders: &[usize]) -> Option<u32> {
    let grown: Vec<SimId> = leaders.iter().flat_map(|&l| going_along(world, f, l)).map(|i| f.adults[i]).filter(|&x| world.sim(x).alive).collect();
    let (leaving, divorces) = households(world, grown.into_iter());
    if leaving.is_empty() { return None; }
    let id = world.next_tribe_id;
    found(world, f, leaders[0], leaving, divorces);
    Some(id)
}

fn found(world: &mut World, f: &Factions, leader: usize, leaving: HashSet<SimId>, divorces: Vec<(SimId, SimId)>) {
    for (a, p) in divorces {
        crate::marriage::unpair(world, a, p);
    }
    let members = world.tribe.members.clone();

    let share = leaving.len() as f32 / members.len() as f32;
    let id = world.next_tribe_id;
    world.next_tribe_id += 1;
    let mut tribe = Tribe::new(id, world.tribe.election);
    tribe.sharing = world.tribe.sharing;
    (tribe.memory, tribe.shaken_until) = (world.tribe.memory, world.tribe.shaken_until);
    (tribe.era, tribe.reached, tribe.reached_at) = (world.tribe.era, world.tribe.reached, world.tribe.reached_at);
    let going: Vec<SimId> = members.iter().copied().filter(|m| leaving.contains(m)).collect();
    let spoken = world.tribe.language.clone();
    // Those who part in the wild go by the old speech until they have land.
    tribe.language = if world.tribe.outcast.is_some() { tongue::daughter(world, &spoken, &[]) } else { tongue::daughter(world, &spoken, &going) };
    // The band lives by the customs its network wanted. A challenger who is not
    // a network root has no network preference entry, so use the mean
    // preference of the adults leaving.
    let wanted = if f.root[leader] as usize == leader {
        crate::network::networks(world, f)[leader].customs
    } else {
        let standing = &world.tribe.standing;
        let mut sum = [0.0f32; crate::culture::COUNT];
        let mut n = 0u32;
        for &m in &members {
            let s = world.sim(m);
            if s.alive && s.is_adult() && leaving.contains(&m) {
                let mut p = crate::culture::preference(s, standing.get(&m).copied());
                crate::unfree::hereditary(world, s, &mut p);
                for k in 0..crate::culture::COUNT {
                    sum[k] += p[k];
                }
                n += 1;
            }
        }
        if n > 0 { sum.map(|v| v / n as f32) } else { [0.0; crate::culture::COUNT] }
    };
    crate::culture::set(&mut tribe, wanted);
    tribe.name = world.name_tribe(&tribe.language);
    // They have known the same plenty, but have yet to follow a chief of their own.
    tribe.surplus = world.tribe.surplus;
    tribe.lessons = crate::lessons::taken_along(world);
    let parcels = ((world.tribe.cells.len() as f32 * share).round() as usize).max(1);
    tribe.founding = Some((world.tribe.id, parcels));
    tribe.members = going;
    part(world, tribe, &leaving);
}

/// A camp rising against a distant ruler takes its households home even
/// when the patrons they once followed live elsewhere.
pub(crate) fn part(world: &mut World, mut tribe: Tribe, leaving: &HashSet<SimId>) {
    world.tribe.members.retain(|m| !leaving.contains(m));
    // A granary goes with its camp if everyone there leaves, or with the ground.
    if world.cfg.household_stores && !world.tribe.granaries.is_empty() {
        let theirs = crate::granary::whole_camps(world, &tribe.members, &world.tribe.members);
        let land = tribe.cells.clone();
        crate::granary::transfer(&mut world.tribe, &mut tribe, |c| theirs.contains(&c) || land.contains(&c));
    }
    world.forget_lore();
    if tribe.cells.is_empty() {
        crate::belief::part_ways(world, &mut tribe);
    } else {
        tribe.faith = crate::belief::tribe_faith(world, &tribe);
    }
    tribe.gods = crate::pantheon::gods_among(world, &tribe.members);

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
    let (mean_ancestry, mean_kin_preference) = world.tribe_means(&tribe.members);
    tribe.mean_ancestry = mean_ancestry;
    tribe.mean_kin_preference = mean_kin_preference;
    world.stats.splits += 1;
    world.new_tribes.push(tribe);
}

/// Who leaves with `leaders`: their followings, spouses and children. Also the
/// marriages that end over it, to the chief or to someone dead.
fn departing(world: &World, f: &Factions, leaders: &[usize]) -> (HashSet<SimId>, Vec<(SimId, SimId)>) {
    households(world, leaders.iter().flat_map(|&l| going_along(world, f, l)).map(|i| f.adults[i]))
}

/// Steps between camps at which someone packs up and goes along with the one they follow.
const NEXT_DOOR: usize = 1;

/// `leader` and everyone below them who would leave a people behind them: those whose own patron goes, and lives near
/// them. The others have their homes and fields elsewhere, and stay.
pub(crate) fn going_along(world: &World, f: &Factions, leader: usize) -> Vec<usize> {
    if !world.cfg.stay_home {
        return f.following(leader);
    }
    let mut out = vec![leader];
    let mut head = 0;
    while head < out.len() {
        let j = out[head];
        head += 1;
        out.extend(f.clients(j).iter().map(|&c| c as usize).filter(|&c| crate::camp::apart(world, f.adults[j], f.adults[c]) <= NEXT_DOOR));
    }
    out
}

pub(crate) fn households(world: &World, adults: impl Iterator<Item = SimId>) -> (HashSet<SimId>, Vec<(SimId, SimId)>) {
    let mut leaving: HashSet<SimId> = HashSet::new();
    let mut divorces = Vec::new();
    // Spouses come along (and their spouses: a whole polygynous household),
    // unless the spouse is the chief: then the marriage ends.
    // (In a fixed order: HashSet order differs between runs of one seed.)
    let mut queue: Vec<SimId> = Vec::new();
    for id in adults {
        if leaving.insert(id) {
            queue.push(id);
        }
    }
    while let Some(a) = queue.pop() {
        for p in crate::marriage::spouses(world.sim(a)) {
            // Slaves go where whoever holds them does, not where their spouse goes.
            if world.sim(a).bond.is_some() && world.sim(p).bond.is_some() {
                continue;
            }
            if Some(p) == world.tribe.chief || !world.sim(p).alive {
                divorces.push((a, p));
            } else if leaving.insert(p) {
                queue.push(p);
            }
        }
        // Whoever they hold has no say in it.
        for h in bondage::held_by(world, a) {
            if world.tribe.members.contains(&h) && leaving.insert(h) {
                queue.push(h);
            }
        }
    }
    // Children (and the unborn) go with their mother, or with their father if she is gone.
    let members = &world.tribe.members;
    for &m in members {
        let s = world.sim(m);
        if s.is_adult() || s.bond.is_some() || leaving.contains(&m) {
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
    // Which may part them.
    for &m in members {
        for p in crate::marriage::spouses(world.sim(m)) {
            if leaving.contains(&m) && !leaving.contains(&p) && world.sim(m).bond.is_some() && world.sim(p).bond.is_some() {
                divorces.push((m, p));
            }
        }
    }
    (leaving, divorces)
}

/// Everyone in the tribe who would leave with `leaders`, in the order of its members.
pub(crate) fn leaving(world: &World, f: &Factions, leaders: &[usize]) -> Vec<SimId> {
    let (leaving, _) = departing(world, f, leaders);
    world.tribe.members.iter().copied().filter(|m| leaving.contains(m)).collect()
}

/// Living adults who would leave with `leaders`, and those who would stay.
pub fn split_adult_counts(world: &World, f: &Factions, leaders: &[usize]) -> (usize, usize) {
    let (leaving, _) = departing(world, f, leaders);
    let members = &world.tribe.members;
    let living_adult = |id: SimId| {
        let s = world.sim(id);
        s.alive && s.is_adult()
    };
    let leave = members.iter().filter(|&&m| living_adult(m) && leaving.contains(&m)).count();
    let stay = members.iter().filter(|&&m| living_adult(m) && !leaving.contains(&m)).count();
    (leave, stay)
}

/// Adults who can all know one another: a tribe of about 150, children included.
const KNOWN_ADULTS: f32 = 60.0;

/// Close relatives a sim needs in the tribe to count as fully embedded in kin.
const KIN_SATURATION: f32 = 4.0;

/// Asabiyyah, measured rather than set: how bound together the tribe actually
/// is, from four observable things.
/// - kin density: close relatives each adult has in the tribe;
/// - integration: the share of adults in the largest bloc, where a bloc is a
///   set of factions linked by patronage and marriage alliances;
/// - the adults' average loyalty;
/// - discord: grievance among faction leaders, weighted by faction size.
///
/// A people with a monument of their faith can be larger before they are
/// strangers to each other, and rites and priests bind them a little more.
pub fn cohesion(world: &World, f: &Factions) -> f32 {
    let n = f.len();
    if n == 0 {
        return 0.0;
    }
    let mut kin = Vec::new();
    let mut kin_of = |id: SimId| {
        kin_here(world, f, id, &mut kin);
        kin.len()
    };
    let kin_density = f
        .adults
        .iter()
        .map(|&id| (kin_of(id) as f32 / KIN_SATURATION).min(1.0))
        .sum::<f32>()
        / n as f32;

    // Blocs: union factions joined by marriage alliances.
    let mut bloc: Vec<usize> = (0..n).collect();
    fn find(bloc: &mut [usize], i: usize) -> usize {
        let mut r = i;
        while bloc[r] != r {
            r = bloc[r];
        }
        bloc[i] = r;
        r
    }
    for &(a, b) in &world.tribe.alliances {
        if let (Some(pa), Some(pb)) = (f.pos_of(a), f.pos_of(b)) {
            let (ra, rb) = (find(&mut bloc, pa), find(&mut bloc, pb));
            bloc[ra] = rb;
        }
    }
    let mut size = vec![0usize; n];
    for &root in f.root.iter().take(n) {
        let r = find(&mut bloc, root as usize);
        size[r] += 1;
    }
    let integration = *size.iter().max().unwrap_or(&0) as f32 / n as f32;

    let loyalty = f.adults.iter().map(|&id| world.sim(id).t(Trait::Loyalty) / 100.0).sum::<f32>() / n as f32;
    let discord = (0..n)
        .map(|i| world.sim(f.adults[f.root[i] as usize]).grievance.min(2.0) / 2.0)
        .sum::<f32>()
        / n as f32;

    // Nobody can know everyone in a big tribe, and strangers owe each other little.
    let circle = KNOWN_ADULTS * crate::belief::gathers(world);
    let known = if world.cfg.breakups { (circle / n as f32).min(1.0).sqrt() } else { 1.0 };
    (((0.35 * kin_density + 0.35 * integration + 0.3 * loyalty - 0.3 * discord) * known + crate::belief::bonds(world, &f.adults)) * crate::nobility::together(world, &world.tribe)).clamp(0.0, 1.0)
}

/// Pick `k` distinct items at random (or all of them).
pub fn sample<T: Copy>(items: &[T], k: usize, rng: &mut impl Rng) -> Vec<T> {
    items.choose_multiple(rng, k).copied().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::ages;
    use crate::world::Config;

    fn world(population: u32) -> World {
        let cfg = Config { grid: 8, starting_population: population, challenges: true, ..Config::bare() };
        let mut w = World::new(cfg, 3);
        w.activate(0);
        w.tribe.customs[crate::culture::DIVISION] = 0.0;
        w
    }

    #[test]
    fn whoever_is_played_is_not_counted_on_by_kin_or_patron() {
        let mut w = world(4);
        let m = w.tribe.members.clone();
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[1]).traits.set(Trait::Loyalty, 100.0);
        crate::living::play_here(&mut w, m[1]);
        let f = Factions::build(&mut w);
        let i = f.pos_of(m[0]).unwrap();
        assert_eq!(kin_join_chance(&w, w.sim(m[1])), 0.0);
        assert_eq!(f.comes(&w, f.pos_of(m[1]).unwrap(), i), 0.0);
        for _ in 0..20 { assert!(!f.rally(&mut w, i, &[]).contains(&m[1])); }
        f.release(&mut w);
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
        assert!(f.expected[p0] > w.sim(m[0]).combat_power(&w));
        assert!(f.expected[p0] > f.expected[p1]);
        f.release(&mut w);
        assert!(would_cycle(&w, m[0], m[2]), "m0 following m2 would make a loop");
        assert!(!would_cycle(&w, m[3], m[2]));
    }

    #[test]
    fn marriage_allies_two_factions() {
        let mut w = world(4);
        let m = w.tribe.members.clone();
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[3]).patron = Some(m[2]);
        marriage_alliance(&mut w, m[1], m[3]);
        marriage_alliance(&mut w, m[0], m[1]); // same faction: no alliance
        assert_eq!(w.tribe.alliances, vec![(m[0].min(m[2]), m[0].max(m[2]))]);
        assert_eq!(allies_of(&w, m[0]), vec![m[2]]);
    }

    #[test]
    fn leaving_a_network_in_debt_is_a_default() {
        let mut w = world(4);
        let m = w.tribe.members.clone();
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[1]).debt = 2.0;
        change_patron(&mut w, m[1], Some(m[2]));
        assert_eq!(w.sim(m[1]).debt, 0.0);
        assert_eq!(w.sim(m[1]).credit, 0.0);
        assert_eq!(w.stats.defaulted, 2.0);
        // A leader who takes a patron brings their store along.
        w.sim_mut(m[3]).store = 5.0;
        change_patron(&mut w, m[3], Some(m[2]));
        assert_eq!(w.sim(m[2]).store, 5.0);
    }

    #[test]
    fn those_who_live_far_from_whom_they_follow_stay_at_home() {
        for home in [false, true] {
            let mut w = world(8);
            (w.cfg.stay_home, w.cfg.camps) = (home, true);
            let m = w.tribe.members.clone();
            let far = w.land.len() - 1;
            // One next door, one far off, and one far off who follows that one and lives beside the first.
            for (k, patron, camp) in [(0, None, 0), (1, Some(0), 1), (2, Some(0), far), (3, Some(2), 0)] {
                w.sim_mut(m[k]).patron = patron.map(|p: usize| m[p]);
                w.sim_mut(m[k]).camp = camp;
            }
            let f = Factions::build(&mut w);
            let i = |k: usize| f.pos_of(m[k]).unwrap();
            let mut going = going_along(&w, &f, i(0));
            going.sort_unstable();
            let mut want = if home { vec![i(0), i(1)] } else { vec![i(0), i(1), i(2), i(3)] };
            want.sort_unstable();
            assert_eq!(going, want);
            f.release(&mut w);
        }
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
        let parcels = w.tribe.cells.len();

        let f = Factions::build(&mut w);
        let leader = f.pos_of(m[5]).unwrap();
        split(&mut w, &f, &[leader]);
        f.release(&mut w);

        let new = &w.new_tribes[0];
        for id in [m[5], m[6], m[7], m[8], m[1], child] {
            assert!(new.members.contains(&id), "{id} should have left");
            assert!(!w.tribe.members.contains(&id));
        }
        assert_eq!(new.members.len() + w.tribe.members.len(), 11);
        let wanted = ((parcels as f32 * 6.0 / 11.0).round() as usize).max(1);
        assert_eq!(new.founding, Some((w.tribe.id, wanted)));
    }
}
