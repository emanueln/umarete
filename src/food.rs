//! Foraging and food distribution.
//!
//! Each month every sim forages, then the tribe's food is shared out according
//! to the chief's distribution policy (see `politics::Policy`).

use crate::genes::Trait;
use crate::politics::Policy;
use crate::sim::{DeathCause, SimId, ages, base_hunger};
use crate::{culture, social};
use crate::tech::{self, Tech};
use crate::world::World;
use rand::seq::SliceRandom;
use std::collections::HashSet;

/// Fraction of kin's food need the chief additionally wastes on status, scaled by ambition.
const TRIBUTE: f32 = 0.25;

/// How much a member with perfect credit may owe their network, in months of food.
const CREDIT_LIMIT: f32 = 3.0;
/// Credit restored per unit of food repaid.
const CREDIT_GAIN: f32 = 0.05;
/// Share of a bound captive's surplus taken by their captor.
const BOUND_DUES: f32 = 0.5;
/// Share of a client's surplus passed up to their patron, scaled by loyalty.
const CLIENT_DUES: f32 = 0.2;
/// Monthly retention of prestige.
const PRESTIGE_DECAY: f32 = 0.98;
/// Prestige per unit of food contributed to a pooled store.
const POOLED_PRESTIGE: f32 = 0.5;
/// Share of production a parent with maximal parental investment holds back for
/// their own children when the chief pools food.
const MAX_WITHHELD: f32 = 0.5;
/// Food a unit of carrying capacity yields per month: about what the average
/// member (children included) eats, so a tribe's territory is how many people
/// its land feeds.
const FOOD_PER_CAPACITY: f32 = 0.85;

/// What each member gathers. The land gives diminishing returns: the harvest
/// approaches the land's yield as effort grows, so more or better foragers
/// mostly take a bigger share rather than more food in total. Techniques
/// raise a forager's effort: a bigger share of the same harvest, not more
/// food in total.
fn harvest(world: &World, members: &[SimId]) -> Vec<f32> {
    let division = world.tribe.customs[culture::DIVISION];
    let raw: Vec<f32> =
        members.iter().map(|&id| world.sim(id).effort(culture::hunting_weight(world.sim(id), division))).collect();
    let effort: Vec<f32> = members
        .iter()
        .zip(&raw)
        .map(|(&id, e)| e * tech::forage_bonus(world.sim(id).knows, &world.sim(id).goods))
        .collect();
    let total: f32 = effort.iter().sum();
    if total <= 0.0 {
        return vec![0.0; members.len()];
    }
    let season = world.land.season_of(&world.tribe.cells, world.month);
    // Where men hunt and women gather, the band draws on two food niches at
    // once: the more work is divided and the more evenly men and women put in
    // effort, the more the land yields.
    let by_men: f32 = members.iter().zip(&effort).filter(|(id, _)| !world.sim(**id).is_female()).map(|(_, e)| e).sum();
    let balance = 1.0 - ((2.0 * by_men - total) / total).abs();
    let niches = 1.0 + culture::COMPLEMENTARITY * division * balance;
    let ceiling = (world.tribe.territory * FOOD_PER_CAPACITY * season * niches).max(0.01);
    let gathered = ceiling * (1.0 - (-total / ceiling).exp());
    effort.iter().map(|e| e * gathered / total).collect()
}

/// What a sim needs to eat this month: base hunger scaled by metabolism. A
/// pregnant woman also eats for the unborn child.
pub fn need(world: &World, id: SimId) -> f32 {
    let sim = world.sim(id);
    let mut need = base_hunger(sim.age) * sim.metabolism();
    if tech::has(&sim.goods, tech::Artifact::Clothing) {
        need *= tech::CLOTHING_NEED;
    }
    if let Some(fetus) = sim.carrying {
        let fetus = world.sim(fetus);
        need += base_hunger(fetus.age) * fetus.metabolism();
    }
    need
}

pub fn food_stage(world: &mut World) {
    let members: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).is_born()).collect();
    if members.is_empty() {
        return;
    }
    let needs: Vec<f32> = members.iter().map(|&id| need(world, id)).collect();
    let production = harvest(world, &members);
    let recovery: Vec<f32> = members.iter().map(|&id| (world.sim(id).starvation + 1.0).max(0.0)).collect();
    // Dense SimId -> member position table, reused across months to avoid
    // rebuilding a hash map every month (that was most of the runtime).
    let mut index = std::mem::take(&mut world.index_scratch);
    index.resize(world.sims.len(), NOT_MEMBER);
    for (i, &id) in members.iter().enumerate() {
        index[id as usize] = i as u32;
    }

    // Who answers for each member's borrowing: themselves, or for a child, the
    // parent (mother first) who is in the tribe. Children belong to that
    // parent's network.
    let debtor: Vec<usize> = members
        .iter()
        .enumerate()
        .map(|(i, &id)| {
            let s = world.sim(id);
            if s.is_adult() {
                return i;
            }
            [s.mother, s.father]
                .into_iter()
                .flatten()
                .find_map(|p| match index[p as usize] {
                    NOT_MEMBER => None,
                    j => Some(j as usize),
                })
                .unwrap_or(i)
        })
        .collect();
    // Each member's network head, who keeps their store (as a position).
    let leader: Vec<usize> = debtor
        .iter()
        .enumerate()
        .map(|(i, &d)| match index[social::leader_of(world, members[d]) as usize] {
            NOT_MEMBER => i,
            j => j as usize,
        })
        .collect();
    // Food follows the head of the network: whoever joined one since last month
    // brings what they had.
    for (i, &l) in leader.iter().enumerate() {
        let store = world.sim(members[i]).store;
        if l != i && store > 0.0 {
            world.sim_mut(members[i]).store = 0.0;
            world.sim_mut(members[l]).store += store;
        }
    }
    // The chief's store is the tribe's. Only a policy forced on a chiefless
    // tribe pools food without one; the biggest network's head keeps it then.
    let keeper = match world.tribe.chief.map(|c| index[c as usize]) {
        Some(c) if c != NOT_MEMBER => c as usize,
        _ => {
            let mut size = vec![0u32; members.len()];
            for &l in &leader {
                size[l] += 1;
            }
            (0..members.len()).max_by_key(|&i| (size[i], std::cmp::Reverse(i))).expect("members is not empty")
        }
    };

    let policy = world.tribe.policy;
    world.stats.policy_months[policy as usize] += 1;
    let ctx = Ctx {
        members: &members,
        index: &index,
        needs: &needs,
        production: &production,
        recovery: &recovery,
        leader: &leader,
        keeper,
        debtor: &debtor,
    };
    let alloc = match policy {
        Policy::Merit => merit(world, &ctx),
        Policy::Equal => equal(world, &ctx),
        Policy::Need => by_need(world, &ctx),
        Policy::KinFirst => kin_first(world, &ctx),
    };
    // Prestige: under pooled policies, sims who put in more than they take are
    // seen feeding the tribe. (Under merit, gifts to clients count instead.)
    // Prestige fades unless renewed.
    for (i, &id) in members.iter().enumerate() {
        let sim = world.sim_mut(id);
        sim.prestige *= PRESTIGE_DECAY;
        if policy != Policy::Merit {
            sim.prestige += POOLED_PRESTIGE * (production[i] - alloc[i]).max(0.0);
        }
    }
    eat(world, &ctx, &alloc);
    for &id in &members {
        index[id as usize] = NOT_MEMBER;
    }
    world.index_scratch = index;
}

const NOT_MEMBER: u32 = u32::MAX;

struct Ctx<'a> {
    members: &'a [SimId],
    index: &'a [u32],
    needs: &'a [f32],
    production: &'a [f32],
    recovery: &'a [f32],
    leader: &'a [usize],
    /// Position of whoever keeps the store when food is pooled.
    keeper: usize,
    debtor: &'a [usize],
}

/// Indices of a sim's living, born, not-yet-adult children.
fn dependents<'a>(world: &'a World, c: &'a Ctx, i: usize) -> impl Iterator<Item = usize> + 'a {
    world
        .sim(c.members[i])
        .children
        .iter()
        // Check membership in the dense table before touching the child's record:
        // most children in the list are long dead, and sim records are cache misses.
        .filter_map(|&child| match c.index[child as usize] {
            NOT_MEMBER => None,
            j => Some((child, j as usize)),
        })
        .filter(|&(child, _)| !world.sim(child).is_adult())
        .map(|(_, j)| j)
}

/// Give up to `budget` food from sim `i` to their dependent children's unmet need.
/// Returns how much was given.
fn feed_children(world: &World, c: &Ctx, i: usize, mut budget: f32, alloc: &mut [f32]) -> f32 {
    let mut given = 0.0;
    for j in dependents(world, c, i) {
        if budget <= 0.0 {
            break;
        }
        let give = (c.needs[j] - alloc[j]).max(0.0).min(budget);
        alloc[j] += give;
        budget -= give;
        given += give;
    }
    given
}

/// Each patron's position with their clients' positions.
fn client_groups(world: &World, c: &Ctx) -> Vec<(usize, Vec<usize>)> {
    let mut pairs: Vec<(usize, usize)> = (0..c.members.len())
        .filter_map(|j| {
            let p = world.sim(c.members[j]).patron?;
            match c.index[p as usize] {
                NOT_MEMBER => None,
                i => Some((i as usize, j)),
            }
        })
        .collect();
    pairs.sort_unstable();
    let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
    for (p, j) in pairs {
        match groups.last_mut() {
            Some((last, clients)) if *last == p => clients.push(j),
            _ => groups.push((p, vec![j])),
        }
    }
    groups
}

fn investment(world: &World, c: &Ctx, i: usize) -> f32 {
    world.sim(c.members[i]).t(Trait::ParentalInvestment) / 100.0
}

/// Everyone keeps what they gather. Parents pass part of their surplus (set by
/// parental investment) to their dependent children, then patrons share part
/// of what is left (set by generosity) with their clients, relatives first if
/// they favour kin. Anyone still short draws on their network's store.
fn merit(world: &mut World, c: &Ctx) -> Vec<f32> {
    let mut alloc = c.production.to_vec();
    for i in 0..c.members.len() {
        let surplus = alloc[i] - c.needs[i];
        if surplus > 0.0 {
            let given = feed_children(world, c, i, surplus * investment(world, c, i), &mut alloc);
            alloc[i] -= given;
        }
    }
    let groups = client_groups(world, c);
    // Clients with a surplus pass a share up to their patron: the patron gains
    // from their clients doing well.
    for (patron, clients) in &groups {
        for &j in clients {
            let surplus = alloc[j] - c.needs[j];
            if surplus > 0.0 {
                let client = world.sim(c.members[j]);
                let share = if client.is_bound(world.month) {
                    surplus * BOUND_DUES
                } else {
                    surplus * CLIENT_DUES * client.t(Trait::Loyalty) / 100.0
                };
                alloc[j] -= share;
                alloc[*patron] += share;
            }
        }
    }
    let mut gifts = vec![0.0f32; c.members.len()];
    for (patron, clients) in groups {
        let surplus = alloc[patron] - c.needs[patron];
        if surplus <= 0.0 {
            continue;
        }
        let p = world.sim(c.members[patron]);
        let mut budget = surplus * p.t(Trait::Generosity) / 100.0;
        let mut clients = clients;
        if social::kin_bias(p) > 0.5 {
            clients.sort_by_key(|&j| !social::close_kin(p, world.sim(c.members[j])));
        }
        for j in clients {
            let give = (c.needs[j] - alloc[j]).max(0.0).min(budget);
            alloc[j] += give;
            alloc[patron] -= give;
            gifts[patron] += give;
            budget -= give;
            if budget <= 0.0 {
                break;
            }
        }
    }
    for (i, gift) in gifts.into_iter().enumerate() {
        world.sim_mut(c.members[i]).prestige += gift;
    }
    let mut order: Vec<usize> = (0..c.members.len()).collect();
    order.shuffle(&mut world.rng);
    // Network members still short borrow from their network's mutual store, as
    // far as their credit allows. The leader, as its keeper, draws freely.
    for i in order {
        let deficit = c.needs[i] - alloc[i];
        let l = c.leader[i];
        if deficit <= 0.0 {
            continue;
        }
        let d = c.debtor[i];
        let available = world.sim(c.members[l]).store;
        let borrower = world.sim(c.members[d]);
        let limit = if l == d { f32::INFINITY } else { (CREDIT_LIMIT * borrower.credit - borrower.debt).max(0.0) };
        let take = deficit.min(available).min(limit);
        if take <= 0.0 {
            continue;
        }
        world.sim_mut(c.members[l]).store -= take;
        alloc[i] += take;
        if l != d {
            world.sim_mut(c.members[d]).debt += take;
            world.stats.lent += take;
        }
    }
    alloc
}

/// Before food is pooled, parents hold back part of what they gathered for their
/// own dependent children, in proportion to their parental investment. Returns
/// the food each sim already received, the need still unmet, and the pool:
/// everything else plus the chief's store.
fn family_first(world: &World, c: &Ctx) -> (Vec<f32>, Vec<f32>, f32) {
    let mut alloc = vec![0.0; c.members.len()];
    let mut withheld = 0.0;
    for i in 0..c.members.len() {
        let budget = c.production[i] * investment(world, c, i) * MAX_WITHHELD;
        if budget > 0.0 {
            withheld += feed_children(world, c, i, budget, &mut alloc);
        }
    }
    let unmet: Vec<f32> = c.needs.iter().zip(&alloc).map(|(n, a)| (n - a).max(0.0)).collect();
    let pool = c.production.iter().sum::<f32>() - withheld + world.sim(c.members[c.keeper]).store;
    (alloc, unmet, pool)
}

/// Pool everything; everyone gets the same fraction of what they still need.
fn equal(world: &mut World, c: &Ctx) -> Vec<f32> {
    let (mut alloc, unmet, mut pool) = family_first(world, c);
    let all: Vec<usize> = (0..c.members.len()).collect();
    fill_proportional(&mut alloc, &all, &unmet, &mut pool);
    fill_proportional(&mut alloc, &all, c.recovery, &mut pool);
    world.sim_mut(c.members[c.keeper]).store = pool;
    alloc
}

/// Pool everything; children, pregnant women and the hungriest are fed first.
fn by_need(world: &mut World, c: &Ctx) -> Vec<f32> {
    let (mut alloc, unmet, mut pool) = family_first(world, c);
    let mut order: Vec<usize> = (0..c.members.len()).collect();
    let priority = |i: usize| {
        let s = world.sim(c.members[i]);
        let dependent = !s.is_adult() || s.carrying.is_some();
        (dependent, s.starvation)
    };
    order.sort_by(|&a, &b| {
        let (pa, pb) = (priority(a), priority(b));
        pb.0.cmp(&pa.0).then(pb.1.total_cmp(&pa.1))
    });
    fill_sequential(&mut alloc, &order, &unmet, &mut pool);
    fill_sequential(&mut alloc, &order, c.recovery, &mut pool);
    world.sim_mut(c.members[c.keeper]).store = pool;
    alloc
}

/// The chief's family and clients eat first and in full, the chief skims a tribute
/// that is simply consumed, and everyone else shares what is left equally.
fn kin_first(world: &mut World, c: &Ctx) -> Vec<f32> {
    let Some(chief) = world.tribe.chief else { return equal(world, c) };
    let kin = chief_kin(world, chief);
    let (kin_idx, rest_idx): (Vec<usize>, Vec<usize>) =
        (0..c.members.len()).partition(|&i| kin.contains(&c.members[i]));

    let (mut alloc, unmet, mut pool) = family_first(world, c);
    let kin_need: f32 = kin_idx.iter().map(|&i| c.needs[i]).sum();
    let tribute = TRIBUTE * kin_need * world.sim(chief).t(Trait::Ambition) / 100.0;
    pool -= tribute.min(pool);

    fill_sequential(&mut alloc, &kin_idx, &unmet, &mut pool);
    fill_sequential(&mut alloc, &kin_idx, c.recovery, &mut pool);
    fill_proportional(&mut alloc, &rest_idx, &unmet, &mut pool);
    fill_proportional(&mut alloc, &rest_idx, c.recovery, &mut pool);
    world.sim_mut(c.members[c.keeper]).store = pool;
    alloc
}

/// The chief, their partner, children, grandchildren and direct clients.
fn chief_kin(world: &World, chief: SimId) -> HashSet<SimId> {
    let mut kin = HashSet::from([chief]);
    let c = world.sim(chief);
    kin.extend(c.partner);
    kin.extend(c.wives.iter().copied());
    for &child in &c.children {
        kin.insert(child);
        kin.extend(world.sim(child).children.iter().copied());
    }
    kin.extend(world.tribe.members.iter().copied().filter(|&m| world.sim(m).patron == Some(chief)));
    kin
}

fn fill_proportional(alloc: &mut [f32], idx: &[usize], want: &[f32], pool: &mut f32) {
    let total: f32 = idx.iter().map(|&i| want[i]).sum();
    if total <= 0.0 || *pool <= 0.0 {
        return;
    }
    let fraction = (*pool / total).min(1.0);
    for &i in idx {
        alloc[i] += want[i] * fraction;
    }
    *pool -= total * fraction;
}

fn fill_sequential(alloc: &mut [f32], order: &[usize], want: &[f32], pool: &mut f32) {
    for &i in order {
        let give = want[i].min(*pool);
        alloc[i] += give;
        *pool -= give;
    }
}

/// Apply what each sim actually ate: deficits become starvation, surpluses
/// rebuild reserves (down to -1). Anything beyond that first repays debts to
/// the sim's network, then goes into the store their network's head keeps
/// (their own, if they follow no one).
fn eat(world: &mut World, c: &Ctx, alloc: &[f32]) {
    let mut starved = Vec::new();
    for (i, &id) in c.members.iter().enumerate() {
        let diff = alloc[i] - c.needs[i];
        let sim = world.sim_mut(id);
        sim.starvation -= diff;
        if sim.starvation > sim.starvation_limit() {
            starved.push((id, sim.age));
            continue;
        }
        if sim.starvation >= -1.0 {
            continue;
        }
        let mut excess = -1.0 - sim.starvation;
        sim.starvation = -1.0;
        let l = c.leader[i];
        let repay = excess.min(sim.debt);
        if repay > 0.0 {
            sim.debt -= repay;
            sim.credit = (sim.credit + CREDIT_GAIN * repay).min(1.0);
            excess -= repay;
        }
        world.sim_mut(c.members[l]).store += repay + excess;
    }
    for (id, age) in starved {
        let cause = if age >= ages::ADULT { DeathCause::Starvation } else { DeathCause::ChildhoodStarvation };
        world.kill(id, cause);
    }
    // Smoked and dried food keeps longer, in proportion to the adults of the
    // tribe who know how: people smoke food together.
    let adults: Vec<_> = c.members.iter().map(|&id| world.sim(id)).filter(|s| s.is_adult()).collect();
    let share = adults.iter().filter(|s| tech::knows(s.knows, Tech::Smoking)).count() as f32 / adults.len().max(1) as f32;
    let keeps = 1.0 - world.cfg.spoilage * (1.0 - (1.0 - tech::SMOKED_SPOILAGE) * share);
    for &id in c.members {
        world.sim_mut(id).store *= keeps;
    }
}
