//! Foraging and food distribution.
//!
//! Each month every sim forages. Where each house keeps its store, custom
//! says who shares. Elsewhere the head of each network decides how its
//! people eat (see `politics::Policy`). A chief first takes tribute from
//! the other networks, as far as their heads will pay (see
//! `politics::tribute_stage`), and may feed the tribe's hungry from it.

use crate::household::{self, Plate};
use crate::coin;
use crate::civic;
use crate::crops;
use crate::pits;
use crate::bondage;
use crate::maths::Maths;
use crate::skills;
use crate::genes::Trait;
use crate::land::Terrain;
use crate::nobility;
use crate::pantheon;
use crate::politics::{self, Policy};
use crate::sim::{DeathCause, Sim, SimId, ages, base_hunger};
use crate::rest;
use crate::{belief, camp, climate, culture, diet, digestion, farm, herds, mining, physique, social, specialists, wild, writing};
use crate::tech::{self, Artifact, Tech};
use crate::urban;
use crate::world::World;
use rand::Rng;
use rand::seq::SliceRandom;
use std::collections::HashSet;

/// How much more people eat to keep warm in the mountains without warm clothes,
/// where one climate does for all otherwise (see `climate`).
const MOUNTAIN_COLD: f32 = 1.18;
/// Fraction of kin's food need a kin-first head additionally wastes on status, scaled by ambition.
const FEASTING: f32 = 0.25;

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
/// their own children when their network pools food.
const MAX_WITHHELD: f32 = 0.5;
/// Least share of their store a chief who has given in to a faction shares out.
const CONCEDED_RELIEF: f32 = 0.5;
/// How much each step between a camp and the chief's puts off paying tribute.
const FAR_TRIBUTE: f32 = 0.1;
/// Food a unit of carrying capacity yields per month: about what the average
/// member (children included) eats, so a tribe's territory is how many people
/// its land feeds.
pub const FOOD_PER_CAPACITY: f32 = 0.85;

/// How much work each member puts into foraging, tools and all.
pub fn effort(world: &World, members: &[SimId]) -> Vec<f32> {
    let division = world.tribe.customs[culture::DIVISION];
    members
        .iter()
        .map(|&id| {
            let s = world.sim(id);
            s.effort(culture::hunting_weight(s, division)) * tech::forage_bonus(s.knows, &s.goods)
                * (skills::effect(s, skills::HUNTING) + skills::effect(s, skills::GATHERING)) / 2.0
        })
        .collect()
}

/// What each member gathers where wild food never runs out (see `wild` for
/// where it does). The land gives diminishing returns: the harvest
/// approaches the land's yield as effort grows, so more or better foragers
/// mostly take a bigger share rather than more food in total. Techniques
/// raise a forager's effort: a bigger share of the same harvest, not more
/// food in total.
fn harvest(world: &World, members: &[SimId], work: &[f32]) -> Vec<f32> {
    let division = world.tribe.customs[culture::DIVISION];
    let (group, camps) = camp::grouped(world, members);
    let time: Vec<f32> = camps.iter().map(|&c| camp::time_left(world, c)).collect();
    let effort: Vec<f32> = effort(world, members)
        .iter()
        .zip(members.iter().zip(&group))
        .zip(work)
        .map(|((e, (&id, &g)), &w)| e * w * physique::reach(world, world.sim(id), time[g]) * (1.0 - world.sim(id).moving))
        .collect();
    let total: f32 = effort.iter().sum();
    if total <= 0.0 {
        return vec![0.0; members.len()];
    }
    let season = world.kept.season(world);
    // Where men hunt and women gather, the band draws on two food niches at
    // once: the more work is divided and the more evenly men and women put in
    // effort, the more the land yields.
    let by_men: f32 = members.iter().zip(&effort).filter(|(id, _)| !world.sim(**id).is_female()).map(|(_, e)| e).sum();
    let balance = 1.0 - ((2.0 * by_men - total) / total).abs();
    let niches = 1.0 + culture::COMPLEMENTARITY * division * balance;
    let ceiling = (world.tribe.territory * FOOD_PER_CAPACITY * season * niches).max(0.01);
    let gathered = ceiling * (1.0 - (-total / ceiling).e_to());
    effort.iter().map(|e| e * gathered / total).collect()
}

/// Whether someone lives in the mountains with nothing warm to wear.
pub fn freezes(world: &World, s: &Sim) -> bool {
    world.cfg.terrain
        && world.land.terrain.get(s.camp) == Some(&Terrain::Mountain)
        && tech::lacks(world, &s.goods, Artifact::Clothing)
}

/// What a sim needs to eat this month: base hunger scaled by metabolism, and more
/// where the climate doesn't suit it. A
/// pregnant woman also eats for the unborn child.
pub fn need(world: &World, id: SimId) -> f32 {
    let sim = world.sim(id);
    let mut need = base_hunger(sim.age) * sim.metabolism() * physique::at_rest(world) * digestion::appetite(world, sim);
    need *= tech::warmth(&sim.goods);
    if world.cfg.climate {
        let toll = climate::toll(world, sim);
        need *= 1.0 + toll.ill_suited + toll.child;
    } else if freezes(world, sim) {
        need *= MOUNTAIN_COLD;
    }
    if let Some(fetus) = sim.carrying {
        let fetus = world.sim(fetus);
        need += base_hunger(fetus.age) * fetus.metabolism();
    }
    need
}

pub fn food_stage(world: &mut World) {
    // Those killed earlier this month lie among the members until the tribe buries them.
    let buried = world.cfg.dead_at_rest;
    let members: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).is_born() && (world.sim(id).alive || !buried)).collect();
    if members.is_empty() {
        return;
    }
    let needs: Vec<f32> = members.iter().map(|&id| need(world, id)).collect();
    if world.cfg.terrain {
        world.stats.terrain.mountain_cold_months += members.iter().filter(|&&id| world.sim(id).alive && freezes(world, world.sim(id))).count() as u32;
    }
    climate::tally(world, &members);
    digestion::tally(world, &members, &needs);
    let work = rest::work(world, &members);
    for (&id, &w) in members.iter().zip(&work) {
        if world.sim(id).is_adult() {
            world.stats.worked += w as f64;
            world.stats.adult_turns += 1;
        }
    }
    let mut hauls = vec![[0.0f32; diet::SOURCES]; members.len()];
    let mut production = if world.cfg.depletion {
        wild::harvest(world, &members, &work, &mut hauls)
    } else {
        let production = harvest(world, &members, &work);
        for ((&id, &amount), &w) in members.iter().zip(&production).zip(&work) {
            if world.sim(id).service < specialists::ALL_MONTH {
                world.sim_mut(id).note_foraged(amount / w, amount);
            }
        }
        for (haul, amount) in hauls.iter_mut().zip(&production) {
            *haul = diet::from_wild(wild::SHARE.map(|s| s * amount));
        }
        production
    };
    for &amount in &production {
        world.stats.foraged += amount as f64;
    }
    physique::exert(world, &members);
    // Dense SimId -> member position table, reused across months to avoid
    // rebuilding a hash map every month (that was most of the runtime).
    let mut index = std::mem::take(&mut world.index_scratch);
    index.resize(world.sims.len(), NOT_MEMBER);
    for (i, &id) in members.iter().enumerate() {
        index[id as usize] = i as u32;
    }
    let rations = farm::rations(world, &members);
    let farms: Vec<bool> = members.iter().map(|&id| !world.sim(id).fields.is_empty()).collect();
    // Who eats from whose granary and herd, for those who have either.
    let mut tables: Vec<Option<Vec<usize>>> = vec![None; members.len()];
    for (i, from, ration) in at_home(world, &members, &index, &needs, rations, &mut tables) {
        production[i] += ration;
        // Pulses feed people as other plants do.
        let pulses = if farms[from] { ration * crops::pulses(world, members[from]) } else { 0.0 };
        hauls[i][if farms[from] { diet::CROPS } else { diet::WILD_GRAIN }] += ration - pulses;
        hauls[i][diet::PLANTS] += pulses;
    }
    let from_herds = herds::produce(world, &members);
    for (i, _, more) in at_home(world, &members, &index, &needs, from_herds, &mut tables) {
        production[i] += more;
        hauls[i][diet::HERDS] += more;
    }
    let mut recovery: Vec<f32> = members.iter().map(|&id| (world.sim(id).starvation + 1.0).max(0.0)).collect();

    // Who answers for each member's borrowing: themselves, or for a child,
    // whoever raises them. Children belong to that person's network.
    let debtor: Vec<usize> = members
        .iter()
        .enumerate()
        .map(|(i, &id)| {
            if world.sim(id).is_adult() {
                return i;
            }
            guardian(world, id, &index).map_or(i, |g| index[g as usize] as usize)
        })
        .collect();
    // Who keeps each member's store, as a position among the living.
    let leader: Vec<usize> = debtor
        .iter()
        .enumerate()
        .map(|(i, &d)| {
            let id = if world.cfg.household_stores { members[i] } else { members[d] };
            match index[household::larder(world, id) as usize] {
                NOT_MEMBER => i,
                j => j as usize,
            }
        })
        .collect();
    // Bring home what each has been paid since last month.
    for (i, &l) in leader.iter().enumerate() {
        let store = world.sim(members[i]).store;
        if l != i && store > 0.0 {
            world.holdings_mut(members[i]).store = 0.0;
            world.holdings_mut(members[l]).store += store;
        }
    }
    let mut groups: Vec<Vec<usize>> = vec![Vec::new(); members.len()];
    for (i, &l) in leader.iter().enumerate() {
        groups[l].push(i);
    }
    let chief = world.tribe.chief.filter(|_| specialists::chiefdom_active(world));
    let chief = chief.map(|c| index[c as usize]).filter(|&c| c != NOT_MEMBER).map(|c| c as usize);
    let paid = collect_tribute(world, &members, &groups, &leader, chief, &mut production);
    // Specialists have their pay before anyone shares, and get only what that
    // leaves them short of.
    let wages = specialists::pay_retainers(world, &members);
    for (i, &wage) in wages.iter().enumerate().filter(|x| *x.1 > 0.0) {
        recovery[i] = (recovery[i] - (wage - needs[i]).max(0.0)).max(0.0);
    }

    // Only the old networks keep a common store between months.
    let pooled: Vec<Option<Policy>> = groups
        .iter()
        .enumerate()
        .map(|(l, group)| {
            if world.cfg.household_stores {
                return None;
            }
            let adults = group.iter().filter(|&&i| world.sim(members[i]).is_adult()).count();
            let policy = politics::policy_of(world, members[l]);
            (adults >= 2 && policy != Policy::Merit).then_some(policy)
        })
        .collect();
    world.stats.policy_months[world.tribe.policy as usize] += 1;
    let ctx = Ctx {
        members: &members,
        index: &index,
        needs: &needs,
        production: &production,
        recovery: &recovery,
        leader: &leader,
        debtor: &debtor,
        groups: &groups,
        pooled: &pooled,
    };
    let mut plates = if world.cfg.household_stores { wages.iter().map(|&wages| Plate { wages, ..Plate::default() }).collect() } else { Vec::new() };
    let mut alloc = if world.cfg.household_stores {
        at_hearths(world, &ctx, &wages, &mut plates)
    } else {
        distribute(world, &ctx, &wages)
    };
    for (plate, &has) in plates.iter_mut().zip(&alloc) {
        plate.relief = has;
    }
    relieve(world, &ctx, chief, &paid, &mut alloc);
    for (plate, &has) in plates.iter_mut().zip(&alloc) {
        plate.relief = has - plate.relief;
        plate.rites = has;
    }
    belief::hold_rite(world, &members, &needs, &leader, &mut alloc);
    for (plate, &has) in plates.iter_mut().zip(&alloc) {
        plate.rites = has - plate.rites;
    }
    // Prestige: under pooled policies, sims who put in more than they take are
    // seen feeding their network. (Under merit, gifts to clients count instead.)
    // Prestige fades unless renewed.
    for (i, &id) in members.iter().enumerate() {
        let sim = world.sim_mut(id);
        sim.prestige *= PRESTIGE_DECAY;
        if pooled[leader[i]].is_some() {
            sim.prestige += POOLED_PRESTIGE * (production[i] - alloc[i]).max(0.0);
        }
    }
    beg(world, &ctx, &mut alloc, &mut plates);
    for (i, plate) in plates.into_iter().enumerate() {
        let room = (needs[i] + world.sim(members[i]).starvation + 1.0).max(0.0);
        world.stats.household.meal(plate, alloc[i].min(room).max(0.0));
    }
    eat(world, &ctx, &alloc);
    if world.cfg.nutrition {
        diet::meals(world, &members, &needs, &hauls);
    }
    bondage::credit_work(world, &members, &work);
    rest::spend_free_time(world, &members, &work);
    skills::month(world, &members, &work);
    for &id in &members {
        index[id as usize] = NOT_MEMBER;
    }
    world.index_scratch = index;
}

const NOT_MEMBER: u32 = u32::MAX;

/// What a household has from its granary and its animals feeds all of it, as much as
/// each needs. `held` is what each member's own stock gives this month; returns who
/// gets it, from whom, and how much. `tables` are those it has been asked for before.
fn at_home(world: &World, members: &[SimId], index: &[u32], needs: &[f32], held: Vec<f32>, tables: &mut [Option<Vec<usize>>]) -> Vec<(usize, usize, f32)> {
    let mut shares = Vec::new();
    for (from, amount) in held.into_iter().enumerate().filter(|x| x.1 > 0.0) {
        if world.cfg.household_stores {
            // These rations go round the hearth with everything else.
            shares.push((from, from, amount));
            continue;
        }
        let family = tables[from].get_or_insert_with(|| {
            let table = farm::table(world, members[from]).into_iter().map(|f| index[f as usize]);
            table.filter(|&i| i != NOT_MEMBER).map(|i| i as usize).collect()
        });
        let all: f32 = family.iter().map(|&i| needs[i]).sum();
        shares.extend(family.iter().map(|&i| (i, from, amount * needs[i] / all)));
    }
    shares
}

/// Who raises a child: their mother or father if they are in the tribe, else
/// their eldest adult relative there. A child with neither may follow a patron,
/// like an adult (see `life::take_in_orphans`).
fn guardian(world: &World, child: SimId, index: &[u32]) -> Option<SimId> {
    let here = |&id: &SimId| index[id as usize] != NOT_MEMBER && world.sim(id).alive && (!world.cfg.household_stores || camp::same(world, child, id));
    let s = world.sim(child);
    s.mother.into_iter().chain(s.father).find(here).or_else(|| {
        social::kin_of(world, child)
            .into_iter()
            .filter(|k| here(k) && world.sim(*k).is_adult())
            .max_by_key(|&k| (world.sim(k).age, std::cmp::Reverse(k)))
    })
}

struct Ctx<'a> {
    members: &'a [SimId],
    index: &'a [u32],
    needs: &'a [f32],
    production: &'a [f32],
    recovery: &'a [f32],
    leader: &'a [usize],
    debtor: &'a [usize],
    /// Everyone at each store, by its keeper's position.
    groups: &'a [Vec<usize>],
    /// How each network pools its food, by its head's position; none if its
    /// members keep what they gather.
    pooled: &'a [Option<Policy>],
}

impl Ctx<'_> {
    /// Whether member `i`'s network pools its food.
    fn pools(&self, i: usize) -> bool {
        self.pooled[self.leader[i]].is_some()
    }
}

/// Each head pays the chief a share of the harvest of all who eat
/// together. Returns what each paid, by the head's position.
fn collect_tribute(
    world: &mut World,
    members: &[SimId],
    groups: &[Vec<usize>],
    leader: &[usize],
    chief: Option<usize>,
    production: &mut [f32],
) -> Vec<f32> {
    let mut paid = vec![0.0f32; members.len()];
    let Some(chief) = chief else { return paid };
    // The chief sets the rate even when a spouse keeps their store.
    let keeper = if world.cfg.household_stores { leader[chief] } else { chief };
    let rate = politics::tribute_rate(world, members[chief]) * nobility::tribute_asked(world);
    let mut in_coin = 0.0;
    for (l, group) in groups.iter().enumerate() {
        if group.is_empty() || !household::owes_tribute(world, members[chief], members[l]) {
            continue;
        }
        // The further off a camp is, the harder it is to collect from.
        let away = camp::apart(world, members[chief], members[l]).saturating_sub(1);
        // Less so where it is written down who owes what.
        let far = FAR_TRIBUTE * (1.0 - writing::REACH * writing::strength(world)) * civic::far(world);
        let share = world.sim(members[l]).pays * crate::manors::crown(world, members[l]) / (1.0 + far * away as f32);
        for &i in group {
            let asked = production[i] * rate;
            world.stats.tribute_asked += asked;
            production[i] -= asked * share;
            paid[l] += asked * share;
        }
        world.stats.tribute_paid += paid[l];
        // Coin will do as well, and they keep the food.
        let kept = coin::instead(world, members[l], members[chief], paid[l]);
        if kept > 0.0 {
            for &i in group {
                production[i] += production[i] * rate * share / (1.0 - rate * share) * kept / paid[l];
            }
            in_coin += kept;
        }
        for &i in group {
            paid[l] += writing::land_fee(world, members[i], members[l]);
        }
    }
    world.holdings_mut(members[keeper]).store += paid.iter().sum::<f32>() - in_coin;
    paid
}

/// What a house can give away after keeping a month's food for everyone.
fn spare(world: &World, c: &Ctx, h: usize) -> f32 {
    let month: f32 = c.groups[h].iter().map(|&j| c.needs[j]).sum();
    (world.sim(c.members[h]).store - month).max(0.0)
}

/// Bring the month's food home. Everyone at the hearth eats before any
/// of it goes to another house. Even in a lean month a child has a share.
fn at_hearths(world: &mut World, c: &Ctx, wages: &[f32], plates: &mut [Plate]) -> Vec<f32> {
    let mut alloc = wages.to_vec();
    let missing = unmet(c, &alloc);
    let mut camps = std::collections::BTreeMap::<usize, Vec<usize>>::new();
    let policy = politics::policy_of(world, c.members[0]);
    let pools = matches!(policy, Policy::Equal | Policy::Need);
    let mut dues = vec![0.0; c.members.len()];
    for (h, house) in c.groups.iter().enumerate().filter(|(_, g)| !g.is_empty()) {
        let head = c.members[h];
        if world.cfg.specialists {
            for &i in house {
                world.holdings_mut(c.members[i]).patron_taken = 0.0;
            }
        }
        let gathered: f32 = house.iter().map(|&i| c.production[i]).sum();
        let mut food = world.sim(head).store + gathered;
        fill_proportional(&mut alloc, house, &missing, &mut food);
        fill_proportional(&mut alloc, house, c.recovery, &mut food);
        world.holdings_mut(head).store = food.max(0.0);
        camps.entry(crate::granary::site(world, head)).or_default().extend_from_slice(house);
        // A household pays its debts and dues out of this month's
        // surplus. Set the payments aside till all have eaten.
        let wants: f32 = house.iter().map(|&i| missing[i] + c.recovery[i]).sum();
        let mut surplus = (gathered - wants).max(0.0).min(spare(world, c, h));
        for &i in house {
            let id = c.members[i];
            world.holdings_mut(id).gratitude *= 0.9;
            if let Some(mut loans) = world.food_loans.remove(&id) {
                loans.retain(|&lender, owed| {
                    let j = c.index[lender as usize];
                    if j == NOT_MEMBER || !world.sim(lender).alive || !camp::same(world, id, lender) {
                        world.stats.defaulted += *owed;
                        return false;
                    }
                    let to = c.leader[j as usize];
                    if to == h {
                        return false;
                    }
                    let paid = spare(world, c, h).min(*owed);
                    world.holdings_mut(head).store -= paid;
                    crate::living::spent_food(world, head, paid, 0.0, "went to repay loans");
                    dues[to] += paid;
                    surplus = (surplus - paid).max(0.0);
                    let s = world.sim_mut(id);
                    s.credit = (s.credit + CREDIT_GAIN * paid).min(1.0);
                    *owed -= paid;
                    *owed > 0.0
                });
                if !loans.is_empty() {
                    world.food_loans.insert(id, loans);
                }
            }
            if surplus > 0.0 && world.sim(id).debt > 0.0 {
                let creditor = camp::leader_of(world, id);
                let j = c.index[creditor as usize];
                if j != NOT_MEMBER && c.leader[j as usize] != h {
                    let repay = surplus.min(world.sim(id).debt);
                    let s = world.sim_mut(id);
                    s.debt -= repay;
                    s.credit = (s.credit + CREDIT_GAIN * repay).min(1.0);
                    world.holdings_mut(head).store -= repay;
                    crate::living::spent_food(world, head, repay, 0.0, "went to repay loans");
                    surplus -= repay;
                    dues[c.leader[j as usize]] += repay;
                }
            }
        }
        if !pools && let Some(p) = world.sim(head).patron.filter(|&p| world.sim(p).alive && camp::same(world, head, p)) {
            let j = c.index[p as usize];
            if j != NOT_MEMBER && c.leader[j as usize] != h {
                let part = CLIENT_DUES * world.sim(head).t(Trait::Loyalty) / 100.0;
                let paid = surplus * part;
                world.holdings_mut(head).store -= paid;
                dues[c.leader[j as usize]] += paid;
                crate::living::spent_food(world, head, paid, 0.0, "went to a patron");
                world.holdings_mut(head).patron_taken = paid;
            }
        }
    }
    for (h, paid) in dues.into_iter().enumerate().filter(|x| x.1 > 0.0) {
        world.holdings_mut(c.members[h]).store += paid;
    }
    // Those who pool put their share under one roof. Else the hungry
    // ask around before anyone puts by a gift for the next lean month.
    if !pools {
        ask_around(world, c, &mut alloc, plates, policy);
    }
    for (&cell, camp) in &camps {
        let heads: Vec<_> = camp.iter().copied().filter(|&i| c.leader[i] == i).map(|i| c.members[i]).collect();
        let by_need = policy != Policy::Equal;
        if !crate::granary::open(world, cell, &heads, pools, by_need) {
            continue;
        }
        // Leave room for this month's meals. Each hearth puts by the
        // same fraction of its offer if the bins would overflow.
        let month: f32 = camp.iter().map(|&i| c.needs[i]).sum();
        let meals: f32 = camp.iter().map(|&i| (c.needs[i] - alloc[i]).max(0.0)).sum();
        let capacity = if world.cfg.pits { 2.0 * month } else { month };
        let room = capacity + meals - world.tribe.granaries[&cell].food;
        if room <= 0.0 {
            continue;
        }
        let offers: Vec<_> = heads.iter().map(|&head| {
            let h = c.index[head as usize] as usize;
            let spare = spare(world, c, h);
            let gift = if pools { spare } else {
                let month: f32 = c.groups[h].iter().map(|&i| c.needs[i]).sum();
                (spare - month).max(0.0) * world.sim(head).t(Trait::Generosity) / 100.0
            };
            (head, gift)
        }).collect();
        let offered: f32 = offers.iter().map(|o| o.1).sum();
        if offered > 0.0 {
            let part = (room / offered).min(1.0);
            for (head, gift) in offers {
                if gift > 0.0 {
                    crate::granary::deposit(world, cell, head, gift * part);
                }
            }
        }
    }
    let missing = unmet(c, &alloc);
    for (cell, mut camp) in camps {
        let Some(g) = world.tribe.granaries.get(&cell) else { continue };
        if g.food <= 0.0 {
            continue;
        }
        let by_need = g.by_need;
        if by_need {
            neediest_first(world, c, &mut camp);
        }
        let g = world.tribe.granaries.get_mut(&cell).unwrap();
        for &i in &camp {
            plates[i].pool = alloc[i];
        }
        if by_need {
            fill_sequential(&mut alloc, &camp, &missing, &mut g.food);
        } else {
            fill_proportional(&mut alloc, &camp, &missing, &mut g.food);
        }
        for &i in &camp {
            plates[i].pool = alloc[i] - plates[i].pool;
        }
    }
    // Where sharing is the custom, nobody borrows a meal already theirs.
    if pools {
        ask_around(world, c, &mut alloc, plates, policy);
    }
    alloc
}

/// Ask the houses with something left, starting with those who have most to spare.
/// Each lender knows how much the borrower already owes.
fn ask_around(world: &mut World, c: &Ctx, alloc: &mut [f32], plates: &mut [Plate], policy: Policy) {
    let missing = unmet(c, alloc);
    let mut hungry: Vec<_> = (0..missing.len()).filter(|&i| missing[i] > 0.0).collect();
    if hungry.is_empty() {
        return;
    }
    let mut rich: Vec<_> = (0..c.groups.len()).filter(|&h| !c.groups[h].is_empty() && spare(world, c, h) > 0.0).collect();
    rich.sort_by(|&a, &b| world.sim(c.members[b]).store.total_cmp(&world.sim(c.members[a]).store));
    neediest_first(world, c, &mut hungry);
    let trust = 1.0 + writing::TRUST * writing::strength(world);
    for &h in &rich {
        let giver = c.members[h];
        let mut left = spare(world, c, h);
        for &i in &hungry {
            let asker = c.members[c.leader[i]];
            let want = c.needs[i] - alloc[i];
            if want <= 0.0 || asker == giver || !camp::same(world, asker, giver) {
                continue;
            }
            let a = world.sim(asker);
            let g = world.sim(giver);
            if !social::close_kin(a, g) && !a.gift_partners.iter().any(|p| p.partner == giver) {
                continue;
            }
            let gift = want.min(left * crate::exchange::willingness(g, a) as f32);
            if gift <= 0.0 {
                continue;
            }
            crate::exchange::remember(world, giver, asker, gift);
            world.holdings_mut(giver).store -= gift;
            crate::living::spent_food(world, giver, gift, 0.0, "went to feed others");
            alloc[i] += gift;
            if world.sim(asker).patron == Some(giver) {
                reward(world, giver, asker, gift);
                plates[i].patrons += gift;
            } else {
                plates[i].gifts += gift;
            }
            left -= gift;
            if left <= 0.0 {
                break;
            }
        }
    }
    for &i in &hungry {
        let id = c.members[c.leader[i]];
        let s = world.sim(id);
        if !s.is_adult() || s.is_bound(world.month) || alloc[i] >= c.needs[i] {
            continue;
        }
        let patron = s.patron.map(|p| household::hearth(world, p));
        rich.sort_by_cached_key(|&h| (std::cmp::Reverse(spare(world, c, h).to_bits()), c.members[h]));
        for &h in &rich {
            let lender = c.members[h];
            if lender == id || patron == Some(lender) || !camp::same(world, id, lender) {
                continue;
            }
            let amount = lend(world, lender, id, spare(world, c, h).min(c.needs[i] - alloc[i]), trust);
            if amount > 0.0 {
                alloc[i] += amount;
                plates[i].loans += amount;
            }
            if alloc[i] >= c.needs[i] || amount <= 0.0 {
                break;
            }
        }
    }
    // The promise is made to the patron, even when a spouse keeps the food.
    let mut clients = vec![Vec::new(); c.members.len()];
    for i in hungry {
        let id = c.members[c.leader[i]];
        if let Some(p) = world.sim(id).patron.filter(|&p| world.sim(p).alive && camp::same(world, id, p)) {
            let j = c.index[p as usize];
            if j != NOT_MEMBER && c.leader[j as usize] != c.leader[i] && alloc[i] < c.needs[i] {
                clients[j as usize].push(i);
            }
        }
    }
    for (j, asking) in clients.iter_mut().enumerate().filter(|(_, g)| !g.is_empty()) {
        let patron = c.members[j];
        let mut left = spare(world, c, c.leader[j]);
        if left <= 0.0 {
            continue;
        }
        if policy == Policy::KinFirst || social::kin_bias(world.sim(patron)) > 0.5 {
            asking.sort_by_key(|&i| !social::close_kin(world.sim(patron), world.sim(c.members[i])));
        }
        // More where their faith makes it a duty (see `charity`).
        let generosity = world.sim(patron).t(Trait::Generosity);
        let usual = left * generosity / 100.0;
        let mut gifts = if crate::charity::on(world) { left * crate::charity::generous(world, patron, generosity / 100.0) } else { usual };
        let mut given = 0.0;
        for &i in asking.iter() {
            let id = c.members[c.leader[i]];
            let want = c.needs[i] - alloc[i];
            let gift = want.min(gifts).min(left);
            if gift > 0.0 {
                world.holdings_mut(c.members[c.leader[j]]).store -= gift;
                crate::living::spent_food(world, c.members[c.leader[j]], gift, 0.0, "went to feed others");
                reward(world, patron, id, gift);
                gifts -= gift;
                left -= gift;
                given += gift;
            }
            let loan = lend(world, patron, id, left.min(want - gift), trust);
            left -= loan;
            plates[i].patrons += gift;
            plates[i].loans += loan;
            alloc[i] += gift + loan;
            if left <= 0.0 {
                break;
            }
        }
        crate::charity::gave(world, given - usual);
    }
}

fn reward(world: &mut World, patron: SimId, client: SimId, gift: f32) {
    world.holdings_mut(patron).prestige += gift;
    let s = world.sim_mut(client);
    s.gratitude = (s.gratitude + gift).min(1.0);
}

fn lend(world: &mut World, lender: SimId, debtor: SimId, offer: f32, trust: f32) -> f32 {
    let s = world.sim(debtor);
    let limit = CREDIT_LIMIT * s.credit * (1.0 - s.infamy) * trust - s.debt;
    if offer <= 0.0 || !s.is_adult() || s.is_bound(world.month) {
        return 0.0;
    }
    let owed: f32 = world.food_loans.get(&debtor).into_iter().flat_map(|loans| loans.values()).sum();
    let amount = offer.min(limit - owed);
    if amount <= 0.0 {
        return 0.0;
    }
    let keeper = household::hearth(world, lender);
    world.holdings_mut(keeper).store -= amount;
    crate::living::spent_food(world, keeper, amount, 0.0, "was lent out");
    *world.food_loans.entry(debtor).or_default().entry(lender).or_default() += amount;
    world.stats.lent += amount;
    amount
}

/// Every network feeds its own people by its head's policy. `wages` is what
/// each has already been paid.
fn distribute(world: &mut World, c: &Ctx, wages: &[f32]) -> Vec<f32> {
    let n = c.members.len();
    let mut alloc: Vec<f32> = (0..n).map(|i| if c.pools(i) { wages[i] } else { c.production[i] + wages[i] }).collect();
    // Before food is pooled, parents hold back part of what they gathered for
    // their own dependent children, in proportion to their parental investment.
    let mut pool: Vec<f32> = vec![0.0; n];
    for i in (0..n).filter(|&i| c.pools(i)) {
        let budget = c.production[i] * investment(world, c, i) * MAX_WITHHELD;
        let given = if budget > 0.0 { feed_children(world, c, i, budget, &mut alloc) } else { 0.0 };
        pool[c.leader[i]] += c.production[i] - given;
    }
    merit(world, c, &mut alloc);
    for (l, policy) in c.pooled.iter().enumerate() {
        let Some(policy) = policy else { continue };
        let head = c.members[l];
        let mut pool = pool[l] + world.sim(head).store;
        match policy {
            Policy::Equal | Policy::Merit => equal(c, &c.groups[l], &mut alloc, &mut pool),
            Policy::Need => by_need(world, c, &c.groups[l], &mut alloc, &mut pool),
            Policy::KinFirst => kin_first(world, c, l, &mut alloc, &mut pool),
        }
        world.holdings_mut(head).store = pool;
    }
    alloc
}

/// A chief who shares feeds the hungry of other networks from their own store,
/// as far as they are generous: a kin-first chief only their kin, and one who
/// leaves people to themselves nobody. Heads remember what was taken from
/// their people beyond what came back.
fn relieve(world: &mut World, c: &Ctx, chief: Option<usize>, paid: &[f32], alloc: &mut [f32]) {
    let mut received = vec![0.0f32; c.members.len()];
    if let Some(chief) = chief.filter(|_| world.tribe.policy != Policy::Merit) {
        let id = c.members[chief];
        let keeper = if world.cfg.household_stores { c.leader[chief] } else { chief };
        let policy = world.tribe.policy;
        let kin = if policy == Policy::KinFirst { network_kin(world, id) } else { HashSet::new() };
        let mut hungry: Vec<usize> = (0..c.members.len())
            .filter(|&i| c.leader[i] != keeper && alloc[i] < c.needs[i] && camp::same(world, id, c.members[i]))
            .filter(|&i| policy != Policy::KinFirst || kin.contains(&c.members[i]))
            .collect();
        let mut share = world.sim(id).t(Trait::Generosity) / 100.0;
        if world.month < world.tribe.concession_until {
            share = share.max(CONCEDED_RELIEF);
        }
        let available = if world.cfg.household_stores { spare(world, c, keeper) } else { world.sim(id).store };
        let mut budget = available * share;
        let before = budget;
        let missing = unmet(c, alloc);
        let fed: Vec<f32> = hungry.iter().map(|&i| alloc[i]).collect();
        let order = hungry.clone();
        if policy == Policy::Need {
            neediest_first(world, c, &mut hungry);
            fill_sequential(alloc, &hungry, &missing, &mut budget);
        } else {
            fill_proportional(alloc, &hungry, &missing, &mut budget);
        }
        for (&i, was) in order.iter().zip(fed) {
            received[c.leader[i]] += alloc[i] - was;
        }
        let given = before - budget;
        world.holdings_mut(c.members[keeper]).store -= given;
        world.holdings_mut(id).prestige += given;
        world.stats.relief += given;
    }
    for (l, group) in c.groups.iter().enumerate() {
        if !group.is_empty() {
            let net = (paid[l] - received[l]).max(0.0);
            // Whoever brings in plenty has plenty left. To those who bring in just what they eat it comes to the same.
            let felt = if world.cfg.fair_tribute && net > 0.0 {
                let kept: f32 = group.iter().map(|&i| c.production[i]).sum();
                let eat: f32 = group.iter().map(|&i| c.needs[i]).sum();
                net / (net + kept.max(0.0)) * eat
            } else {
                net
            };
            world.holdings_mut(c.members[l]).taken = felt / group.len() as f32;
        }
    }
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

/// Each patron's position with their clients' positions, in networks that
/// don't pool their food.
fn client_groups(world: &World, c: &Ctx) -> Vec<(usize, Vec<usize>)> {
    let mut pairs: Vec<(usize, usize)> = (0..c.members.len())
        .filter_map(|j| {
            let p = world.sim(c.members[j]).patron?;
            match c.index[p as usize] {
                NOT_MEMBER => None,
                _ if c.pools(j) => None,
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

/// Whoever raises a child about to go hungry first feeds them from their own
/// food and reserves, as far as they invest in children. If that isn't enough
/// they ask their patron, then the patron's patron, up to the head of the
/// network. A patron with food to spare agrees as far as they are generous,
/// more readily for close kin: they give from the store if they keep it, then from their own
/// food and reserves, never going hungry over it. A refusal is resented by as
/// much as the child goes without.
fn beg(world: &mut World, c: &Ctx, alloc: &mut [f32], plates: &mut [Plate]) {
    // What a child would still be short of after eating up their reserves.
    let short = |world: &World, alloc: &[f32], i: usize| {
        let missing = c.needs[i] - alloc[i];
        missing.min(world.sim(c.members[i]).starvation + missing).max(0.0)
    };
    // What someone can give away without going hungry themselves.
    let spare_meal = |world: &World, alloc: &[f32], i: usize| {
        (alloc[i] - c.needs[i] - world.sim(c.members[i]).starvation).max(0.0)
    };
    let mut hungry: Vec<usize> =
        (0..c.members.len()).filter(|&i| !world.sim(c.members[i]).is_adult() && short(world, alloc, i) > 0.0).collect();
    hungry.shuffle(&mut world.rng);
    for i in hungry {
        let asker = c.members[c.debtor[i]];
        let d = c.debtor[i];
        if d != i {
            let give = (spare_meal(world, alloc, d) * investment(world, c, d)).min(short(world, alloc, i));
            alloc[d] -= give;
            alloc[i] += give;
            world.stats.fed_by_parents += give;
        }
        let patrons: Vec<SimId> = social::patrons_of(world, asker).collect();
        let (mut asked, mut got) = (false, 0.0f32);
        for patron in patrons {
            let missing = short(world, alloc, i);
            // Fed, or the end of the chain in this tribe.
            if missing <= 0.0 || !world.sim(patron).alive || c.index[patron as usize] == NOT_MEMBER || !camp::same(world, asker, patron) {
                break;
            }
            let p = c.index[patron as usize] as usize;
            let own = spare_meal(world, alloc, p);
            let h = c.leader[p];
            let store = if world.cfg.household_stores { spare(world, c, h) } else if h == p { world.sim(patron).store } else { 0.0 };
            if own + store <= 0.0 {
                continue;
            }
            asked = true;
            if !world.rng.gen_bool(pantheon::helps(world, world.sim(patron), world.sim(asker))) {
                world.holdings_mut(asker).grievance += missing;
                world.stats.appeals_refused += 1;
                continue;
            }
            let from_store = missing.min(store);
            let from_own = (missing - from_store).min(own);
            let keeper = if world.cfg.household_stores { c.members[h] } else { patron };
            world.holdings_mut(keeper).store -= from_store;
            alloc[p] -= from_own;
            alloc[i] += from_store + from_own;
            if let Some(plate) = plates.get_mut(i) {
                plate.patrons += from_store + from_own;
            }
            got += from_store + from_own;
            world.holdings_mut(patron).prestige += from_store + from_own;
        }
        world.stats.appeals += asked as u32;
        world.stats.appeals_fed += (got > 0.0) as u32;
        world.stats.appeal_food += got;
    }
}

/// In networks that don't pool, everyone keeps what they gather. Parents pass part of their surplus (set by
/// parental investment) to their dependent children, then patrons share part
/// of what is left (set by generosity) with their clients, relatives first if
/// they favour kin. Anyone still short draws on their network's store.
fn merit(world: &mut World, c: &Ctx, alloc: &mut [f32]) {
    let keeping: Vec<usize> = (0..c.members.len()).filter(|&i| !c.pools(i)).collect();
    for &i in &keeping {
        let surplus = alloc[i] - c.needs[i];
        if surplus > 0.0 {
            let given = feed_children(world, c, i, surplus * investment(world, c, i), alloc);
            alloc[i] -= given;
        }
    }
    let groups = client_groups(world, c);
    // What each client's patron takes beyond what they give back.
    let mut dues = vec![0.0f32; c.members.len()];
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
                dues[j] += share;
                bondage::work_off(world, c.members[j], share);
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
            dues[j] -= give;
            budget -= give;
            if budget <= 0.0 {
                break;
            }
        }
    }
    for (i, gift) in gifts.into_iter().enumerate() {
        world.holdings_mut(c.members[i]).prestige += gift;
    }
    if world.cfg.specialists {
        for (&id, dues) in c.members.iter().zip(dues) {
            world.holdings_mut(id).patron_taken = dues.max(0.0);
        }
    }
    let mut order = keeping;
    order.shuffle(&mut world.rng);
    // Network members still short borrow from their network's mutual store, as
    // far as their credit allows. The leader, as its keeper, draws freely.
    // People lend more when it is written down.
    let trust = 1.0 + writing::TRUST * writing::strength(world);
    for i in order {
        let deficit = c.needs[i] - alloc[i];
        let l = c.leader[i];
        if deficit <= 0.0 {
            continue;
        }
        let d = c.debtor[i];
        let available = world.sim(c.members[l]).store;
        let borrower = world.sim(c.members[d]);
        // Whoever holds someone has to feed them, and lends them nothing.
        let kept = borrower.bond.is_some();
        let limit = if l == d || kept { f32::INFINITY } else { (CREDIT_LIMIT * borrower.credit * (1.0 - borrower.infamy) * trust - borrower.debt).max(0.0) };
        let take = deficit.min(available).min(limit);
        if take <= 0.0 {
            continue;
        }
        world.holdings_mut(c.members[l]).store -= take;
        alloc[i] += take;
        if l != d && !kept {
            world.holdings_mut(c.members[d]).debt += take;
            world.stats.lent += take;
        }
    }
}

/// Everyone gets the same fraction of what they still need.
fn equal(c: &Ctx, group: &[usize], alloc: &mut [f32], pool: &mut f32) {
    let unmet = unmet(c, alloc);
    fill_proportional(alloc, group, &unmet, pool);
    fill_proportional(alloc, group, c.recovery, pool);
}

/// Children, pregnant women and the hungriest are fed first.
fn by_need(world: &World, c: &Ctx, group: &[usize], alloc: &mut [f32], pool: &mut f32) {
    let unmet = unmet(c, alloc);
    let mut order = group.to_vec();
    neediest_first(world, c, &mut order);
    fill_sequential(alloc, &order, &unmet, pool);
    fill_sequential(alloc, &order, c.recovery, pool);
}

/// The head's family and direct clients eat first and in full, the head skims
/// a share that is simply feasted away, and the rest share what is left equally.
fn kin_first(world: &World, c: &Ctx, head: usize, alloc: &mut [f32], pool: &mut f32) {
    let id = c.members[head];
    let kin = network_kin(world, id);
    let (kin_idx, rest_idx): (Vec<usize>, Vec<usize>) =
        c.groups[head].iter().partition(|&&i| kin.contains(&c.members[i]));
    let unmet = unmet(c, alloc);
    let kin_need: f32 = kin_idx.iter().map(|&i| c.needs[i]).sum();
    let feast = FEASTING * kin_need * world.sim(id).t(Trait::Ambition) / 100.0;
    *pool -= feast.min(*pool);

    fill_sequential(alloc, &kin_idx, &unmet, pool);
    fill_sequential(alloc, &kin_idx, c.recovery, pool);
    fill_proportional(alloc, &rest_idx, &unmet, pool);
    fill_proportional(alloc, &rest_idx, c.recovery, pool);
}

fn unmet(c: &Ctx, alloc: &[f32]) -> Vec<f32> {
    c.needs.iter().zip(alloc).map(|(n, a)| (n - a).max(0.0)).collect()
}

fn neediest_first(world: &World, c: &Ctx, order: &mut [usize]) {
    let priority = |i: usize| {
        let s = world.sim(c.members[i]);
        let dependent = !s.is_adult() || s.carrying.is_some();
        (dependent, s.starvation)
    };
    order.sort_by(|&a, &b| {
        let (pa, pb) = (priority(a), priority(b));
        pb.0.cmp(&pa.0).then(pb.1.total_cmp(&pa.1))
    });
}

/// A head, their partners, children, grandchildren and direct clients.
fn network_kin(world: &World, head: SimId) -> HashSet<SimId> {
    let mut kin = HashSet::from([head]);
    let c = world.sim(head);
    kin.extend(c.partner);
    kin.extend(c.wives.iter().copied());
    for &child in &c.children {
        kin.insert(child);
        kin.extend(world.sim(child).children.iter().copied());
    }
    kin.extend(world.tribe.members.iter().copied().filter(|&m| world.sim(m).patron == Some(head)));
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
/// rebuild reserves (down to -1). Anything beyond that first repays debts
/// to the network. The rest goes home.
fn eat(world: &mut World, c: &Ctx, alloc: &[f32]) {
    let mut starved = Vec::new();
    for (i, &id) in c.members.iter().enumerate() {
        let diff = alloc[i] - c.needs[i];
        let sim = world.sim_mut(id);
        sim.ate = alloc[i];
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
        if world.cfg.household_stores && repay > 0.0 {
            let creditor = camp::leader_of(world, id);
            household::put(world, creditor, repay);
            world.holdings_mut(c.members[l]).store += excess;
        } else {
            world.holdings_mut(c.members[l]).store += repay + excess;
        }
    }
    for (id, age) in starved {
        let cause = if age >= ages::ADULT { DeathCause::Starvation } else { DeathCause::ChildhoodStarvation };
        world.kill(id, cause);
    }
    // Smoked and dried food keeps longer, in proportion to the adults of the
    // tribe who know how: people smoke food together.
    let adults: Vec<_> = c.members.iter().map(|&id| world.sim(id)).filter(|s| s.is_adult()).collect();
    let lost = spoilage(world, &adults, world.tribe.salted);
    if world.cfg.household_stores {
        crate::granary::rot(world, lost);
    }
    for &id in c.members {
        let lost = lost * urban::store_loss(world, world.sim(id).camp);
        pits::kept(world, id, lost * world.sim(id).store.max(0.0));
        let keeps = 1.0 - lost * pits::spoils(world, id);
        let before = world.sim(id).store;
        world.holdings_mut(id).store *= keeps;
        crate::living::spent_food(world, id, before - world.sim(id).store, 0.0, "spoiled");
        if world.cfg.household_stores {
            world.stats.household.rot += f64::from(before - world.sim(id).store);
        }
    }
}

/// Share of the food in store that a people with these `adults` loses in a month.
pub(crate) fn spoilage(world: &World, adults: &[&Sim], salted: bool) -> f32 {
    let share = adults.iter().filter(|s| tech::knows(s.knows, Tech::Smoking)).count() as f32 / adults.len().max(1) as f32;
    let mut lost = world.cfg.spoilage * (1.0 - (1.0 - tech::SMOKED_SPOILAGE) * share);
    if world.cfg.advanced_tech && !world.cfg.pits {
        // So it does in sealed pots, by how many can make them.
        let potters = adults.iter().filter(|s| tech::knows(s.knows, Tech::Pottery)).count() as f32 / adults.len().max(1) as f32;
        lost *= 1.0 - tech::POTTERY_SAVES * potters;
    }
    if salted {
        lost *= mining::SALTED_SPOILAGE;
    }
    lost
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// Six fed adults, no spoilage, everyone their own head and keeping their food.
    fn world() -> (World, Vec<SimId>) {
        let cfg = Config { capacity: 300.0, starting_population: 6, election: politics::ElectionMethod::Tournament, spoilage: 0.0, ..Config::bare() };
        let mut w = World::new(cfg, 5);
        w.activate(0);
        let m = w.tribe.members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            s.starvation = -1.0;
            for (t, v) in [(Trait::Generosity, 40.0), (Trait::KinPreference, 0.0), (Trait::Ambition, 0.0)] {
                s.traits.set(t, v);
            }
        }
        (w, m)
    }

    fn all_food(w: &World) -> f32 {
        w.tribe.members.iter().map(|&id| w.sim(id).store - w.sim(id).starvation).sum()
    }

    #[test]
    fn a_head_feeds_their_own_people_and_not_the_chiefs() {
        let (mut w, m) = world();
        // m0 is chief and has plenty but shares nothing; m1 pools for hungry m2.
        w.tribe.chief = Some(m[0]);
        w.tribe.policy = Policy::Merit;
        w.sim_mut(m[0]).store = 100.0;
        w.sim_mut(m[1]).traits.set(Trait::Generosity, 80.0);
        w.sim_mut(m[1]).store = 50.0;
        w.sim_mut(m[2]).patron = Some(m[1]);
        w.sim_mut(m[2]).starvation = 1.5;
        w.sim_mut(m[3]).starvation = 1.5;
        w.sim_mut(m[2]).traits.set(Trait::Intelligence, 0.0);
        w.sim_mut(m[3]).traits.set(Trait::Intelligence, 0.0);
        for &id in &m {
            w.sim_mut(id).pays = 0.0;
        }
        food_stage(&mut w);
        assert!((w.sim(m[2]).starvation + 1.0).abs() < 1e-4, "the client recovers from their head's store");
        assert!(w.sim(m[3]).starvation > 0.0, "nobody feeds the outsider");
        assert!(w.sim(m[0]).store >= 100.0, "the chief's store is untouched");
        assert!(w.sim(m[1]).store < 50.0);
    }

    #[test]
    fn the_dead_go_without_until_they_are_buried() {
        for buried in [false, true] {
            let (mut w, m) = world();
            w.cfg.dead_at_rest = buried;
            for &id in &m {
                w.sim_mut(id).store = 2.0;
            }
            w.kill(m[1], crate::sim::DeathCause::Violence);
            let before = w.tribe_population(&w.tribe).count();
            food_stage(&mut w);
            assert_eq!(w.sim(m[1]).ate == 0.0, buried, "the dead ate {}", w.sim(m[1]).ate);
            assert_eq!(before == m.len() - 1, buried, "the dead were counted");
        }
    }

    #[test]
    fn a_household_joining_a_network_brings_its_food() {
        let (mut w, m) = world();
        w.sim_mut(m[1]).store = 5.0;
        w.sim_mut(m[2]).patron = Some(m[1]);
        w.sim_mut(m[2]).store = 3.0;
        food_stage(&mut w);
        assert!(w.sim(m[1]).store >= 8.0);
        assert_eq!(w.sim(m[2]).store, 0.0);
    }

    #[test]
    fn heads_pay_the_share_they_decided_and_remember_it() {
        let (mut w, m) = world();
        w.tribe.chief = Some(m[0]);
        w.tribe.policy = Policy::Merit;
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 100.0);
        for &id in &m {
            w.sim_mut(id).pays = 0.0;
        }
        w.sim_mut(m[1]).pays = 1.0;
        w.sim_mut(m[2]).pays = 0.5;
        food_stage(&mut w);
        assert!(w.sim(m[1]).taken > 0.0 && w.sim(m[2]).taken > 0.0);
        assert_eq!(w.sim(m[3]).taken, 0.0, "a refusal costs nothing");
        let total = w.sim(m[1]).taken + w.sim(m[2]).taken;
        assert!((w.stats.tribute_paid - total).abs() < 1e-5);
        assert!(w.stats.tribute_asked > w.stats.tribute_paid);
        assert!(w.sim(m[0]).store >= total, "the chief keeps it");
    }

    #[test]
    fn plenty_makes_the_same_share_no_heavier() {
        let felt = |fair: bool, land: f32| {
            let (mut w, m) = world();
            w.cfg.fair_tribute = fair;
            w.tribe.chief = Some(m[0]);
            w.tribe.policy = Policy::Merit;
            w.sim_mut(m[0]).traits.set(Trait::Ambition, 100.0);
            for &id in &m {
                w.sim_mut(id).pays = 1.0;
            }
            w.tribe.territory *= land;
            food_stage(&mut w);
            assert!(w.stats.tribute_paid > 0.0);
            w.sim(m[1]).taken
        };
        assert!(felt(false, 1.0) > 1.2 * felt(false, 0.2), "more land, more to take");
        assert!((felt(true, 1.0) / felt(true, 0.2) - 1.0).abs() < 0.05);
    }

    #[test]
    fn a_generous_chief_gives_tribute_back_to_the_hungry() {
        let (mut w, m) = world();
        w.tribe.chief = Some(m[0]);
        w.tribe.policy = Policy::Need;
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 100.0);
        w.sim_mut(m[0]).store = 100.0;
        w.sim_mut(m[3]).traits.set(Trait::Intelligence, 0.0);
        w.sim_mut(m[3]).starvation = 0.5;
        w.tribe.territory = 1.0;
        food_stage(&mut w);
        assert!(w.stats.relief > 0.0);
        assert!(w.sim(m[3]).starvation <= 0.5 + 1e-4, "fed what they needed");
        assert_eq!(w.sim(m[3]).taken, 0.0, "got back more than they paid");
    }

    #[test]
    fn an_orphan_is_raised_by_their_eldest_relative() {
        let (mut w, m) = world();
        let (mother, dead) = (m[4], m[5]);
        let genome = w.sim(m[0]).genome.clone();
        let child = w.add_sim(genome, Some(dead), None, 24);
        w.tribe.members.push(child);
        w.sim_mut(dead).children = vec![child, m[1], m[2]];
        for &sibling in &[m[1], m[2]] {
            w.sim_mut(sibling).mother = Some(dead);
        }
        w.sim_mut(m[2]).age = w.sim(m[1]).age + 12;
        w.sim_mut(dead).alive = false;
        w.tribe.members.retain(|&id| id != dead);
        let index = |w: &World| {
            let mut index = vec![NOT_MEMBER; w.sims.len()];
            for (i, &id) in w.tribe.members.iter().enumerate() {
                index[id as usize] = i as u32;
            }
            index
        };
        assert_eq!(guardian(&w, child, &index(&w)), Some(m[2]));
        w.sim_mut(child).father = Some(mother);
        assert_eq!(guardian(&w, child, &index(&w)), Some(mother), "a living parent comes first");
    }

    #[test]
    fn a_parent_asks_up_the_chain_and_a_patron_never_goes_hungry_over_it() {
        // m2 raises a hungry child under m1, who is under m0.
        let setup = |middle: f32, top: f32| {
            let (mut w, m) = world();
            let genome = w.sim(m[0]).genome.clone();
            let child = w.add_sim(genome, Some(m[2]), None, 24);
            w.tribe.members.push(child);
            w.sim_mut(m[2]).children = vec![child];
            w.sim_mut(m[2]).traits.set(Trait::ParentalInvestment, 0.0);
            w.sim_mut(m[2]).patron = Some(m[1]);
            w.sim_mut(m[1]).patron = Some(m[0]);
            for (id, generosity) in [(m[1], middle), (m[0], top)] {
                w.sim_mut(id).traits.set(Trait::Generosity, generosity);
                w.sim_mut(id).traits.set(Trait::KinPreference, 0.0);
            }
            w.sim_mut(child).starvation = 1.0;
            // More than a month's need in reserve, so there is some to spare.
            w.sim_mut(m[1]).starvation = -2.0;
            // Barren land, and the network keeps what it gathers.
            w.tribe.territory = 0.0;
            w.cfg.forced_policy = Some(Policy::Merit);
            (w, m, child)
        };
        let (mut w, m, child) = setup(100.0, 0.0);
        food_stage(&mut w);
        assert_eq!((w.stats.appeals, w.stats.appeals_fed, w.stats.appeals_refused), (1, 1, 0));
        assert!((w.sim(child).starvation - 1.0).abs() < 0.02, "fed for the month");
        assert!(w.sim(m[1]).starvation <= 1e-4, "the patron gave only what they could spare");
        assert_eq!(w.sim(m[2]).grievance, 0.0);

        let (mut w, m, child) = setup(0.0, 100.0);
        w.sim_mut(m[0]).store = 50.0;
        // Nobody lends to the mother any more, so she has to ask.
        w.sim_mut(m[2]).credit = 0.0;
        food_stage(&mut w);
        assert_eq!((w.stats.appeals_fed, w.stats.appeals_refused), (1, 1), "refused by one, fed by the next");
        assert!((w.sim(child).starvation - 1.0).abs() < 0.02);
        assert!(w.sim(m[2]).grievance > 0.0, "a refusal is resented");

        let (mut w, m, child) = setup(0.0, 0.0);
        w.sim_mut(m[2]).traits.set(Trait::ParentalInvestment, 100.0);
        w.sim_mut(m[2]).starvation = -2.0;
        food_stage(&mut w);
        assert_eq!(w.stats.appeals, 0, "a devoted parent with reserves feeds the child themself");
        assert!((w.sim(child).starvation - 1.0).abs() < 0.02);

        let (mut w, _, child) = setup(0.0, 0.0);
        food_stage(&mut w);
        assert_eq!(w.stats.appeals_fed, 0);
        assert!(w.sim(child).starvation > 1.0);
    }

    #[test]
    fn a_granary_feeds_the_whole_household() {
        let (mut w, m) = world();
        let (husband, wife, stranger) = (m[0], m[1], m[2]);
        w.sim_mut(husband).partner = Some(wife);
        w.sim_mut(wife).partner = Some(husband);
        let genome = w.sim(wife).genome.clone();
        let child = w.add_sim(genome, Some(wife), Some(husband), ages::FORAGING);
        w.sim_mut(wife).children.push(child);
        w.sim_mut(husband).children.push(child);
        let members = vec![husband, wife, stranger, child];
        let mut index = vec![NOT_MEMBER; w.sims.len()];
        members.iter().enumerate().for_each(|(i, &id)| index[id as usize] = i as u32);
        let needs = [1.0, 1.0, 1.0, 0.5];
        let got = at_home(&w, &members, &index, &needs, vec![5.0, 0.0, 0.0, 0.0], &mut vec![None; members.len()]);
        let of = |i: usize| got.iter().filter(|g| g.0 == i).map(|g| g.2).sum::<f32>();
        assert_eq!([of(0), of(1), of(2), of(3)], [2.0, 2.0, 0.0, 1.0]);
    }

    #[test]
    fn sharing_food_neither_makes_nor_loses_any() {
        for policy in [Policy::Merit, Policy::Equal, Policy::Need, Policy::KinFirst] {
            let (mut w, m) = world();
            w.tribe.chief = Some(m[0]);
            w.tribe.policy = policy;
            w.sim_mut(m[0]).store = 20.0;
            w.sim_mut(m[1]).patron = Some(m[0]);
            w.sim_mut(m[3]).patron = Some(m[2]);
            w.sim_mut(m[2]).traits.set(Trait::Generosity, 55.0);
            w.sim_mut(m[4]).starvation = 0.8;
            let living: Vec<SimId> = m.iter().copied().filter(|&id| w.sim(id).is_born()).collect();
            let eaten: f32 = living.iter().map(|&id| need(&w, id)).sum();
            let gathered: f32 = harvest(&w, &living, &vec![1.0; living.len()]).iter().sum();
            let before = all_food(&w);
            food_stage(&mut w);
            let after = all_food(&w);
            assert!((after - (before + gathered - eaten)).abs() < 1e-3, "{policy:?}: {before} + {gathered} - {eaten} != {after}");
        }
    }

    fn houses() -> (World, Vec<SimId>) {
        let (mut w, m) = world();
        w.cfg.household_stores = true;
        w.tribe.sharing = Policy::Merit;
        w.tribe.territory = 0.0;
        for &id in &m {
            let s = w.sim_mut(id);
            (s.store, s.starvation, s.patron, s.partner, s.age) = (0.0, 0.0, None, None, ages::ADULT + 120);
        }
        (w, m)
    }

    #[test]
    fn those_who_follow_the_chief_give_dues_and_no_tribute() {
        for stores in [false, true] {
            let (mut w, m) = houses();
            w.cfg.household_stores = stores;
            let (chief, client, other) = (m[0], m[1], m[2]);
            w.tribe.territory = 1.0;
            w.tribe.chief = Some(chief);
            w.tribe.policy = Policy::Merit;
            w.sim_mut(chief).traits.set(Trait::Ambition, 100.0);
            w.sim_mut(client).patron = Some(chief);
            for &id in &m {
                w.sim_mut(id).pays = 1.0;
            }
            food_stage(&mut w);
            assert_eq!(w.sim(client).taken, 0.0, "with household stores {stores}");
            assert!(w.sim(other).taken > 0.0, "with household stores {stores}");
            // A follower who camps elsewhere is out of reach of the chief's table.
            w.cfg.camps = true;
            for &id in &m {
                w.sim_mut(id).camp = 0;
            }
            let asked = |w: &World| household::owes_tribute(w, chief, household::larder(w, client));
            assert!(!asked(&w), "with household stores {stores}");
            w.sim_mut(client).camp = 1;
            assert!(asked(&w), "with household stores {stores}");
        }
    }

    #[test]
    fn a_neighbour_lends_before_the_patron_and_keeps_a_month_back() {
        let (mut w, m) = houses();
        let (neighbour, client, patron) = (m[0], m[1], m[2]);
        w.sim_mut(client).patron = Some(patron);
        w.sim_mut(client).credit = 1.0;
        w.sim_mut(neighbour).store = 1.25;
        w.sim_mut(patron).store = 6.0;
        w.sim_mut(patron).traits.set(Trait::Generosity, 100.0);
        let positions: Vec<_> = (0..m.len()).collect();
        let groups: Vec<_> = positions.iter().map(|&i| vec![i]).collect();
        let mut index = vec![NOT_MEMBER; w.sims.len()];
        for (i, &id) in m.iter().enumerate() {
            index[id as usize] = i as u32;
        }
        let c = Ctx {
            members: &m, index: &index, needs: &[1.0; 6], production: &[0.0; 6], recovery: &[0.0; 6],
            leader: &positions, debtor: &positions, groups: &groups, pooled: &[None; 6],
        };
        let mut alloc = [1.0; 6];
        alloc[1] = 0.0;
        let mut plates = [Plate::default(); 6];
        ask_around(&mut w, &c, &mut alloc, &mut plates, Policy::Merit);
        let loan = w.food_loans[&client][&neighbour];
        assert!((loan - 0.25).abs() < 1e-5);
        assert_eq!((w.sim(neighbour).store, w.sim(patron).store, alloc[1]), (1.0, 5.25, 1.0));
        assert!(w.sim(client).gratitude > 0.0 && w.sim(patron).prestige > 0.0);
        assert_eq!(plates[1].loans, loan);
    }

    #[test]
    fn the_patron_is_owed_even_when_her_husband_keeps_the_store() {
        let (mut w, m) = houses();
        let (husband, patron, client) = (m[0], m[1], m[2]);
        w.sim_mut(husband).sex = crate::sim::Sex::Male;
        w.sim_mut(patron).sex = crate::sim::Sex::Female;
        crate::marriage::marry(&mut w, husband, patron);
        w.sim_mut(client).patron = Some(patron);
        w.sim_mut(husband).store = 30.0;
        w.sim_mut(patron).traits.set(Trait::Generosity, 0.0);
        food_stage(&mut w);
        assert!(w.food_loans[&client].contains_key(&patron));
        assert_eq!((w.sim(patron).store, w.sim(client).gratitude), (0.0, 0.0));
        assert!(w.sim(husband).store > 0.0);
    }

    #[test]
    fn the_claim_goes_to_the_lenders_child_even_if_the_borrower_changes_patron() {
        let (mut w, m) = houses();
        let (lender, client, heir, other) = (m[0], m[1], m[2], m[3]);
        w.sim_mut(client).patron = Some(lender);
        w.sim_mut(lender).children.push(heir);
        w.sim_mut(heir).father = Some(lender);
        w.sim_mut(lender).store = 1.0;
        assert_eq!(lend(&mut w, lender, client, 1.0, 1.0), 1.0);
        w.sim_mut(heir).store = 0.25;
        assert_eq!(lend(&mut w, heir, client, 0.25, 1.0), 0.25);
        social::change_patron(&mut w, client, Some(other));
        w.sim_mut(lender).alive = false;
        household::inherit(&mut w, lender);
        assert_eq!(w.food_loans[&client][&heir], 1.25);
        w.sim_mut(client).store = 1.25;
        crate::coin::pay_off(&mut w, client);
        assert_eq!((w.sim(heir).store, w.sim(other).store, w.sim(client).store), (1.25, 0.0, 0.0));
        assert!(w.food_loans.is_empty());
    }

    #[test]
    fn two_neighbours_lend_up_to_one_limit_and_both_are_repaid() {
        let (mut w, m) = houses();
        let (a, b, d) = (m[0], m[1], m[2]);
        for &id in &m {
            w.sim_mut(id).store = 5.0;
            w.sim_mut(id).moving = 1.0;
        }
        w.sim_mut(d).credit = 1.0;
        w.sim_mut(d).debt = 1.0;
        assert_eq!(lend(&mut w, a, d, 0.25, 1.0), 0.25);
        assert_eq!(lend(&mut w, b, d, 3.0, 1.0), 1.75);
        assert_eq!(lend(&mut w, a, d, 1.0, 1.0), 0.0);
        assert_eq!(w.stats.lent, 2.0);
        w.sim_mut(d).store = 10.0;
        food_stage(&mut w);
        assert!(!w.food_loans.contains_key(&d));
        for id in [a, b] {
            assert!((w.sim(id).store - (4.0 - need(&w, id))).abs() < 1e-4);
        }
    }

    #[test]
    fn the_estate_pays_both_lenders() {
        let (mut w, m) = houses();
        let (a, b, d) = (m[0], m[1], m[2]);
        w.sim_mut(a).store = 0.5;
        w.sim_mut(b).store = 1.0;
        assert_eq!(lend(&mut w, a, d, 0.5, 1.0), 0.5);
        assert_eq!(lend(&mut w, b, d, 1.0, 1.0), 1.0);
        w.sim_mut(d).store = 1.5;
        crate::coin::pay_off(&mut w, d);
        assert_eq!((w.sim(a).store, w.sim(b).store, w.sim(d).store), (0.5, 1.0, 0.0));
        assert!(w.food_loans.is_empty());
    }

    #[test]
    fn a_debt_lapses_when_the_two_hearths_become_one() {
        let (mut w, m) = houses();
        let (a, b) = (m[0], m[1]);
        w.sim_mut(a).sex = crate::sim::Sex::Male;
        w.sim_mut(b).sex = crate::sim::Sex::Female;
        w.sim_mut(a).store = 1.0;
        assert_eq!(lend(&mut w, a, b, 1.0, 1.0), 1.0);
        crate::marriage::marry(&mut w, a, b);
        food_stage(&mut w);
        assert!(!w.food_loans.contains_key(&b));
    }

    #[test]
    fn nobody_borrows_what_the_camp_has_already_put_by_for_them() {
        for policy in [Policy::Equal, Policy::Need] {
            let (mut w, m) = houses();
            w.cfg.forced_policy = Some(policy);
            for &id in &m {
                w.sim_mut(id).credit = 1.0;
                w.sim_mut(id).patron = Some(m[0]);
            }
            w.sim_mut(m[0]).patron = None;
            w.sim_mut(m[1]).store = 40.0;
            food_stage(&mut w);
            assert!(w.stats.household.pool > 0.0 && w.food_loans.is_empty());
            assert_eq!(w.sim(m[0]).store, 0.0);
            let kept = w.tribe.granaries[&crate::granary::site(&w, m[0])].food;
            assert!(kept > 0.0);
            let meals = w.stats.household;
            let eaten = meals.home + meals.pool + meals.wages + meals.patrons + meals.loans + meals.gifts + meals.relief + meals.rites;
            let bins: f64 = w.tribe.granaries.values().map(|g| f64::from(g.food)).sum();
            let stores: f64 = m.iter().map(|&id| f64::from(w.sim(id).store)).sum();
            let balance = 40.0 + w.stats.foraged - bins - stores - eaten - meals.rot - f64::from(w.stats.belief.offerings);
            assert!(balance.abs() < 1e-3, "unaccounted food {balance}");
        }
    }

    #[test]
    fn a_full_granary_leaves_the_surplus_at_home() {
        let (mut w, m) = houses();
        w.cfg.forced_policy = Some(Policy::Equal);
        let month: f32 = m.iter().map(|&id| need(&w, id)).sum();
        for &id in &m {
            w.sim_mut(id).store = 20.0;
        }
        food_stage(&mut w);
        let g = &w.tribe.granaries[&crate::granary::site(&w, m[0])];
        assert!((g.food - month).abs() < 1e-4);
        assert!(m.iter().all(|&id| w.sim(id).store > 10.0));
    }

    #[test]
    fn leaving_camp_frees_the_borrowers_credit() {
        let (mut w, m) = houses();
        let (a, b, d) = (m[0], m[1], m[2]);
        w.cfg.camps = true;
        for &id in &m {
            w.sim_mut(id).camp = 0;
            w.sim_mut(id).store = 5.0;
        }
        w.sim_mut(d).credit = 1.0;
        assert_eq!(lend(&mut w, a, d, 3.0, 1.0), 3.0);
        w.sim_mut(a).camp = 1;
        food_stage(&mut w);
        assert_eq!(lend(&mut w, b, d, 1.0, 1.0), 1.0);
        assert_eq!(w.food_loans[&d].len(), 1);
    }

    #[test]
    fn an_estate_cannot_pay_a_lender_in_another_camp() {
        let (mut w, m) = houses();
        let (lender, debtor) = (m[0], m[1]);
        w.cfg.camps = true;
        w.sim_mut(lender).store = 1.0;
        assert_eq!(lend(&mut w, lender, debtor, 1.0, 1.0), 1.0);
        w.sim_mut(debtor).camp = 0;
        w.sim_mut(lender).camp = 1;
        w.sim_mut(debtor).store = 2.0;
        crate::coin::pay_off(&mut w, debtor);
        assert_eq!((w.sim(lender).store, w.sim(debtor).store, w.stats.defaulted), (0.0, 2.0, 1.0));
        assert!(w.food_loans.is_empty());
    }

    #[test]
    fn a_sister_remembers_a_gift_and_needs_no_loan() {
        let (mut w, m) = houses();
        let (giver, asker) = (m[0], m[1]);
        w.sim_mut(asker).mother = Some(m[2]);
        w.sim_mut(giver).mother = Some(m[2]);
        w.sim_mut(giver).store = 15.0;
        food_stage(&mut w);
        let given = w.sim(giver).gift_partners.iter().find(|g| g.partner == asker).unwrap().balance;
        assert!(given > 0.0 && !w.food_loans.contains_key(&asker));
        assert_eq!(given, -w.sim(asker).gift_partners.iter().find(|g| g.partner == giver).unwrap().balance);
    }

    #[test]
    fn a_full_house_can_stand_beside_a_hungry_one_in_the_same_network() {
        let (mut w, m) = houses();
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 100.0);
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[1]).store = 10.0;
        for &id in &m {
            w.sim_mut(id).credit = 0.0;
        }
        food_stage(&mut w);
        assert!(w.sim(m[0]).starvation > 0.0 && w.sim(m[1]).store > 5.0);
        assert_eq!(w.stats.household.pool, 0.0);
        w.tribe.sharing = Policy::Need;
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 0.0);
        food_stage(&mut w);
        assert!(w.stats.household.pool > 0.0 && w.sim(m[1]).store >= need(&w, m[1]) - 1e-5);
    }

    #[test]
    fn the_chief_decides_what_to_give_even_when_her_husband_keeps_the_store() {
        let (mut w, m) = houses();
        let (man, chief) = (m[0], m[1]);
        w.sim_mut(man).sex = crate::sim::Sex::Male;
        w.sim_mut(chief).sex = crate::sim::Sex::Female;
        crate::marriage::marry(&mut w, man, chief);
        w.tribe.chief = Some(chief);
        w.tribe.policy = Policy::Need;
        // With no credit left the hungry still need the chief's relief.
        for &id in &m {
            w.sim_mut(id).credit = 0.0;
        }
        w.sim_mut(man).store = 20.0;
        w.sim_mut(man).traits.set(Trait::Generosity, 0.0);
        w.sim_mut(chief).traits.set(Trait::Generosity, 100.0);
        food_stage(&mut w);
        assert!(w.stats.relief > 0.0 && w.sim(chief).prestige > 0.0);
        assert!(w.sim(man).store < 20.0 - w.stats.relief && w.sim(chief).store == 0.0);
    }

    #[test]
    fn the_bound_and_the_children_eat_with_their_holder_and_parent() {
        let (mut w, m) = houses();
        let (head, child, held, patron) = (m[0], m[1], m[2], m[3]);
        w.sim_mut(head).store = 12.0;
        w.sim_mut(head).patron = Some(patron);
        w.sim_mut(head).children.push(child);
        (w.sim_mut(child).father, w.sim_mut(child).age) = (Some(head), ages::BIRTH + 36);
        assert!(bondage::bind(&mut w, held, head, bondage::Kind::Slave, 0.0));
        assert_eq!(household::hearth(&w, held), head);
        w.sim_mut(patron).credit = 0.0;
        food_stage(&mut w);
        for id in [child, held] {
            assert!(w.sim(id).starvation <= 0.0);
            assert_eq!((w.sim(id).store, w.sim(id).debt), (0.0, 0.0));
        }
        assert!(w.sim(patron).starvation > 0.0 && w.sim(head).store > 0.0);
    }

    #[test]
    fn a_patron_who_puts_kin_first_does_not_pool() {
        let (mut w, m) = houses();
        let (head, first, kin) = (m[0], m[1], m[2]);
        w.tribe.sharing = Policy::KinFirst;
        w.sim_mut(first).patron = Some(head);
        w.sim_mut(kin).patron = Some(head);
        w.sim_mut(kin).father = Some(head);
        w.sim_mut(head).traits.set(Trait::Generosity, 100.0);
        w.sim_mut(head).store = 2.0 * need(&w, head) + 1.0 + need(&w, kin) / 2.0;
        food_stage(&mut w);
        assert!(w.sim(kin).ate > 0.1 && w.sim(first).ate < 0.01);
        assert!(w.stats.household.patrons > 0.0 && w.stats.household.pool == 0.0);
        assert!(w.sim(head).store >= need(&w, head) - 1e-5);
    }

    #[test]
    fn what_the_houses_bring_in_is_eaten_put_by_or_lost_to_rot() {
        let (mut w, m) = houses();
        w.cfg.spoilage = 0.03;
        w.sim_mut(m[0]).store = 30.0;
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[0]);
        w.sim_mut(m[2]).debt = 2.0;
        w.sim_mut(m[3]).sex = crate::sim::Sex::Male;
        w.sim_mut(m[4]).sex = crate::sim::Sex::Female;
        crate::marriage::marry(&mut w, m[3], m[4]);
        (w.sim_mut(m[5]).mother, w.sim_mut(m[5]).age) = (Some(m[4]), ages::BIRTH + 60);
        w.sim_mut(m[4]).children.push(m[5]);
        for month in 0..120 {
            w.tribe.sharing = Policy::ALL[(month / 3) % Policy::COUNT];
            w.tribe.territory = if month % 3 == 1 { 0.1 } else { 300.0 };
            let before: f64 = m.iter().map(|&id| f64::from(w.sim(id).store)).sum::<f64>() + w.tribe.granaries.values().map(|g| f64::from(g.food)).sum::<f64>();
            let gathered = w.stats.foraged;
            let t = w.stats.household;
            food_stage(&mut w);
            let after: f64 = m.iter().map(|&id| f64::from(w.sim(id).store)).sum::<f64>() + w.tribe.granaries.values().map(|g| f64::from(g.food)).sum::<f64>();
            let u = w.stats.household;
            let eaten = |t: household::Tally| t.home + t.wages + t.pool + t.patrons + t.loans + t.gifts + t.relief + t.rites;
            let balance = before + (w.stats.foraged - gathered) - (eaten(u) - eaten(t)) - (u.rot - t.rot) - after;
            assert!(balance.abs() < 0.0002, "month {month} left {balance} unaccounted for");
            assert!(m.iter().all(|&id| w.sim(id).alive && w.sim(id).store >= 0.0));
            w.month += 1;
        }
    }
}
