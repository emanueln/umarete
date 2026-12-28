//! Who lives at one hearth, what they have put by and who feeds them.

use crate::sim::{DeathCause, SimId};
use crate::world::World;
use crate::{camp, specialists};
use std::collections::BTreeMap;

/// The bound eat with their holder, children with a parent and wives with
/// their husband. Nobody eats from a hearth in another camp.
pub fn hearth(world: &World, id: SimId) -> SimId {
    world.kept.hearth(world, id, || hearth_of(world, id))
}

/// The same, worked out afresh.
fn hearth_of(world: &World, id: SimId) -> SimId {
    let mut at = id;
    // At most a parent, a holder and the holder's husband above them.
    for _ in 0..4 {
        let s = world.sim(at);
        let here = |&p: &SimId| p != at && world.sim(p).alive && world.sim(p).tribe == s.tribe && camp::same(world, at, p);
        let next = if let Some(b) = s.bond {
            Some(b.holder).filter(here)
        } else if s.is_bound(world.month) {
            s.patron.filter(here)
        } else if !s.is_adult() {
            s.mother.into_iter().chain(s.father).find(here).or_else(|| world.adopted.get(&at).copied().filter(here)).or_else(|| {
                crate::social::each_of_kin(world, at).filter(here).max_by_key(|&k| (world.sim(k).age, std::cmp::Reverse(k)))
            })
        } else if s.is_female() {
            s.partner.filter(here).filter(|&p| !world.sim(p).is_bound(world.month) && world.sim(p).bond.is_none())
        } else {
            None
        };
        let Some(next) = next else { break };
        at = next;
    }
    at
}

/// A people's way of sharing, carried along when some of them leave.
pub(crate) fn custom(world: &mut World) -> crate::politics::Policy {
    use crate::politics::Policy;
    if world.cfg.household_stores {
        Policy::ALL[crate::maths::pick(&mut world.household_rng, Policy::COUNT)]
    } else {
        Policy::Merit
    }
}

/// Where someone puts a payment or brings home a share of the spoils.
pub(crate) fn owner(world: &World, id: SimId) -> SimId {
    if world.cfg.household_stores { hearth(world, id) } else { id }
}

pub(crate) fn put(world: &mut World, id: SimId, food: f32) {
    let to = owner(world, id);
    world.holdings_mut(to).store += food;
}

/// A bride brings her food with her. If she leaves, she takes her part
/// of what the husband and all his wives still have between them.
pub(crate) fn join(world: &mut World, man: SimId, woman: SimId) {
    if world.cfg.household_stores && hearth(world, woman) == man {
        let food = std::mem::take(&mut world.holdings_mut(woman).store);
        world.holdings_mut(man).store += food;
    }
}

pub(crate) fn part(world: &mut World, man: SimId, woman: SimId) {
    if !world.cfg.household_stores || !world.sim(man).alive || !world.sim(woman).alive || hearth(world, woman) != man {
        return;
    }
    let wives = crate::marriage::mates(world.sim(man)).filter(|&w| world.sim(w).alive && hearth(world, w) == man).count();
    let share = world.sim(man).store / (1 + wives) as f32;
    world.holdings_mut(man).store -= share;
    world.holdings_mut(woman).store += share;
}

/// Someone is about to be carried off to tribe `to`. Whoever took them has only
/// the captive: the food stays at the hearth. If it was the captive's own,
/// those who ate there keep it, a wife before the others, or else the heirs.
pub(crate) fn torn_away(world: &mut World, to: usize, captive: SimId) {
    if !world.cfg.household_stores {
        return;
    }
    let home = hearth(world, captive);
    let food = std::mem::take(&mut world.holdings_mut(captive).store);
    let mut keep = vec![home];
    if home == captive {
        keep = world.tribe_around(captive).members.iter().copied().filter(|&id| {
            let s = world.sim(id);
            id != captive && s.alive && s.is_born() && !s.is_bound(world.month) && hearth(world, id) == captive
        }).collect();
        if keep.iter().any(|&id| crate::marriage::married(world.sim(captive), id)) {
            keep.retain(|&id| crate::marriage::married(world.sim(captive), id));
        }
        if keep.is_empty() {
            keep = heirs(world, captive);
        }
    }
    for p in crate::marriage::spouses(world.sim(captive)) {
        if !world.tribes[to].members.contains(&p) {
            crate::marriage::sever(world, captive, p);
        }
    }
    let Some(&first) = keep.first() else {
        world.stats.left_behind += f64::from(food);
        return;
    };
    // Those at home know where the pits are and still have the pots.
    crate::pits::pass_on(world, captive, first);
    // Nobody at home looks to the captive for a meal from here on.
    let tribe = std::mem::replace(&mut world.sim_mut(captive).tribe, u32::MAX);
    share_out(world, &keep, food);
    world.sim_mut(captive).tribe = tribe;
}

fn share_out(world: &mut World, among: &[SimId], food: f32) {
    let mut left = food;
    for (i, &id) in among.iter().enumerate() {
        let share = left / (among.len() - i) as f32;
        put(world, id, share);
        left -= share;
    }
}

/// Whoever has what someone leaves: the spouses in camp, else the children,
/// else other kin, else the chief or anyone at all among their people.
fn heirs(world: &World, gone: SimId) -> Vec<SimId> {
    let s = world.sim(gone);
    let here = |&id: &SimId| {
        let k = world.sim(id);
        id != gone && k.alive && k.is_born() && k.tribe == s.tribe && !k.is_bound(world.month)
    };
    let mut heirs: Vec<_> = crate::marriage::mates(s).filter(here).filter(|&id| camp::same(world, gone, id)).collect();
    if heirs.is_empty() {
        heirs.extend(s.children.iter().copied().filter(here));
    }
    if heirs.is_empty() {
        heirs.extend(crate::social::kin_of(world, gone).into_iter().filter(here));
    }
    if heirs.is_empty() {
        let people = world.tribe_around(gone);
        heirs.extend(people.chief.filter(here).or_else(|| people.members.iter().copied().find(|&m| m != gone && world.sim(m).alive && world.sim(m).is_born())));
    }
    heirs
}

/// A survivor keeps the store. With several widows, or children and
/// no widow, divide it among them. Even a small child may inherit.
pub(crate) fn inherit(world: &mut World, dead: SimId) {
    let food = std::mem::take(&mut world.holdings_mut(dead).store);
    if food <= 0.0 && !world.food_loans.values().any(|l| l.contains_key(&dead)) && world.sim(dead).pits.is_empty() && world.sim(dead).pots == 0.0 {
        return;
    }
    let heirs = heirs(world, dead);
    if let Some(&heir) = heirs.first() {
        crate::pits::pass_on(world, dead, hearth(world, heir));
    }
    // One heir keeps the tally stick. A debtor who inherits it owes nothing.
    let heir = heirs.first().copied();
    let mut ledger = std::mem::take(&mut world.food_loans);
    ledger.retain(|&debtor, loans| {
        if let Some(owed) = loans.remove(&dead) && let Some(id) = heir
            && hearth(world, debtor) != hearth(world, id)
        {
            *loans.entry(id).or_default() += owed;
        }
        !loans.is_empty()
    });
    world.food_loans = ledger;
    share_out(world, &heirs, food);
}

/// The old ways of finding a keeper differ when camps part, or in the
/// weeks between two peoples' turns. Keep each to its own occasions.
pub(crate) fn larder(world: &World, id: SimId) -> SimId {
    if world.cfg.household_stores { hearth(world, id) } else { camp::leader_of(world, id) }
}

pub(crate) fn anytime(world: &World, id: SimId) -> SimId {
    if world.cfg.household_stores { hearth(world, id) } else { camp::leader_anytime(world, id) }
}

pub(crate) fn kept(world: &World, id: SimId) -> SimId {
    if world.cfg.household_stores { hearth(world, id) } else { camp::leader_kept(world, id) }
}

pub(crate) fn across_camps(world: &World, id: SimId) -> SimId {
    if world.cfg.household_stores { hearth(world, id) } else { crate::social::leader_of(world, id) }
}

/// Whether someone puts food by in a store of their own.
pub(crate) fn keeps(world: &World, id: SimId) -> bool {
    if world.cfg.household_stores { hearth(world, id) == id } else { world.sim(id).patron.is_none() }
}

/// Whether a house owes the chief tribute. Those who follow the chief and camp there
/// give as clients do, or into the common granary, and are not asked twice. Only
/// what others bring in is taxed, as where whole networks keep a store.
pub(crate) fn owes_tribute(world: &World, chief: SimId, keeper: SimId) -> bool {
    keeper != owner(world, chief) && (!world.cfg.household_stores || camp::leader_of(world, keeper) != chief)
}

/// What reached the table over the run. Count only food eaten, including
/// what went to rebuild a person's strength after a hungry month.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tally {
    pub home: f64,
    pub pool: f64,
    pub wages: f64,
    pub patrons: f64,
    pub loans: f64,
    pub gifts: f64,
    pub relief: f64,
    pub rites: f64,
    pub rot: f64,
    /// Common food that nobody could carry when a camp was given up.
    pub left: f64,
    pub months: u64,
}

/// Where a mouthful came from last. What the family gathered or took from
/// its own store makes up the rest.
#[derive(Clone, Copy, Default)]
pub(crate) struct Plate {
    pub pool: f32,
    pub wages: f32,
    pub patrons: f32,
    pub loans: f32,
    pub gifts: f32,
    pub relief: f32,
    pub rites: f32,
}

impl Tally {
    pub(crate) fn meal(&mut self, plate: Plate, mut eaten: f32) {
        self.months += 1;
        for (source, amount) in [
            (&mut self.wages, plate.wages), (&mut self.pool, plate.pool), (&mut self.patrons, plate.patrons),
            (&mut self.loans, plate.loans), (&mut self.gifts, plate.gifts), (&mut self.relief, plate.relief), (&mut self.rites, plate.rites),
        ] {
            let ate = amount.min(eaten);
            *source += f64::from(ate);
            eaten -= ate;
        }
        self.home += f64::from(eaten);
    }
}

/// Stocks at year's end and running totals. Grain counts even when someone
/// other than the head keeps it for seed.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub gini: f32,
    pub food: Tally,
    pub sales: u32,
    pub starved: u32,
    pub children: u32,
}

pub(crate) fn year(world: &World) -> Year {
    if !world.cfg.household_stores {
        return Year::default();
    }
    let mut stores = BTreeMap::new();
    for s in world.population() {
        *stores.entry(hearth(world, s.id)).or_insert(0.0) += s.store + s.grain;
    }
    Year {
        gini: specialists::gini(&stores.into_values().collect::<Vec<_>>()),
        food: world.stats.household,
        sales: world.stats.bondage.self_indentured,
        starved: world.stats.deaths[DeathCause::Starvation as usize],
        children: world.stats.deaths[DeathCause::ChildhoodStarvation as usize],
    }
}

pub(crate) const CSV_HEAD: &str = ",household_gini,ate_home,ate_pool,ate_wages,ate_patron,ate_loans,ate_gifts,ate_relief,ate_feasts,store_rot,self_sales,person_months,starved_adults,starved_children,granary_left";

impl Year {
    pub(crate) fn csv(&self) -> String {
        let t = self.food;
        format!(",{:.4},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{},{},{},{},{:.2}", self.gini, t.home, t.pool, t.wages, t.patrons, t.loans, t.gifts, t.relief, t.rites, t.rot, self.sales, t.months, self.starved, self.children, t.left)
    }
}

pub(crate) fn print(worlds: &[World]) {
    for w in worlds.iter().filter(|w| w.cfg.household_stores) {
        let t = w.stats.household;
        let years = &w.stats.yearly;
        let gini = years.iter().map(|y| y.household.gini).sum::<f32>() / years.len().max(1) as f32;
        println!("Households in world {} had a mean yearly Gini of {gini:.3} in food and grain. They ate {:.0} from home, {:.0} from the pool, {:.0} in wages, {:.0} from patrons, {:.0} on loan, {:.0} as gifts, {:.0} in relief and {:.0} at rites. {:.0} rotted, {:.0} was left in granaries nobody lived by any more and {} people sold themselves.",
            w.seed, t.home, t.pool, t.wages, t.patrons, t.loans, t.gifts, t.relief, t.rites, t.rot, t.left, w.stats.bondage.self_indentured);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{Sex, ages};
    use crate::world::Config;
    use crate::{life, marriage, rest, social, trade};

    fn village() -> (World, Vec<SimId>) {
        let mut w = World::new(Config { household_stores: true, starting_population: 6, ..Config::bare() }, 5);
        w.activate(0);
        let m = w.tribe.members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            (s.age, s.sex, s.camp, s.store) = (ages::ADULT + 120, Sex::Male, 0, 0.0);
        }
        w.sim_mut(m[1]).sex = Sex::Female;
        (w, m)
    }

    #[test]
    fn a_captured_heads_family_keeps_the_pits_and_pots() {
        let (mut w, m) = village();
        w.cfg.pits = true;
        marriage::marry(&mut w, m[0], m[1]);
        let s = w.sim_mut(m[0]);
        (s.pots, s.store) = (2.0, 4.0);
        s.pits.push(crate::pits::Pit { cell: 0, size: 3.0, left: 0.0 });
        torn_away(&mut w, 0, m[0]);
        let (gone, wife) = (w.sim(m[0]), w.sim(m[1]));
        assert_eq!((gone.pits.len(), gone.pots, gone.store), (0, 0.0, 0.0));
        assert_eq!((wife.pits.len(), wife.pots, wife.store), (1, 2.0, 4.0));
    }

    #[test]
    fn joining_and_leaving_a_patron_move_no_food() {
        let (mut w, m) = village();
        let (head, wife, patron) = (m[0], m[1], m[2]);
        w.sim_mut(head).store = 20.0;
        marriage::marry(&mut w, head, wife);
        social::change_patron(&mut w, head, Some(patron));
        assert_eq!((w.sim(head).store, w.sim(patron).store), (20.0, 0.0));
        assert_eq!(trade::keeper(&w, wife), head);
        assert_eq!(rest::sharing(&w, &m)[..3], [head, head, patron]);
        social::change_patron(&mut w, head, None);
        assert_eq!((w.sim(head).store, w.sim(patron).store), (20.0, 0.0));
    }

    #[test]
    fn they_bring_their_stores_together_and_take_half_each_on_parting() {
        let (mut w, m) = village();
        let (man, wife) = (m[0], m[1]);
        w.sim_mut(man).store = 4.0;
        w.sim_mut(wife).store = 2.0;
        marriage::marry(&mut w, man, wife);
        assert_eq!((w.sim(man).store, w.sim(wife).store), (6.0, 0.0));
        marriage::unpair(&mut w, wife, man);
        assert_eq!((w.sim(man).store, w.sim(wife).store), (3.0, 3.0));
    }

    #[test]
    fn the_survivor_keeps_the_store() {
        for who in [0, 1] {
            let (mut w, m) = village();
            w.sim_mut(m[0]).store = 6.0;
            marriage::marry(&mut w, m[0], m[1]);
            w.sim_mut(m[2]).patron = Some(m[who]);
            w.kill(m[who], DeathCause::OldAge);
            life::handle_deaths(&mut w);
            assert_eq!((w.sim(m[1 - who]).store, w.sim(m[who]).store, w.sim(m[2]).store), (6.0, 0.0, 0.0));
        }
    }

    #[test]
    fn each_widow_keeps_a_share() {
        let (mut w, m) = village();
        w.sim_mut(m[2]).sex = Sex::Female;
        w.sim_mut(m[0]).store = 9.0;
        marriage::marry(&mut w, m[0], m[1]);
        marriage::marry(&mut w, m[0], m[2]);
        w.kill(m[0], DeathCause::OldAge);
        life::handle_deaths(&mut w);
        assert_eq!((w.sim(m[1]).store, w.sim(m[2]).store), (4.5, 4.5));
    }

    #[test]
    fn children_inherit_the_food_and_a_client_the_following() {
        let (mut w, m) = village();
        let (father, client, a, b) = (m[0], m[1], m[2], m[3]);
        w.sim_mut(father).store = 13.0;
        w.sim_mut(father).children = vec![a, b];
        w.sim_mut(a).father = Some(father);
        w.sim_mut(b).father = Some(father);
        w.sim_mut(client).patron = Some(father);
        w.sim_mut(m[4]).patron = Some(father);
        w.sim_mut(m[4]).bound_until = u32::MAX;
        w.kill(father, DeathCause::OldAge);
        life::handle_deaths(&mut w);
        assert_eq!(w.sim(m[4]).patron, Some(client));
        assert_eq!((w.sim(a).store, w.sim(b).store, w.sim(client).store, w.sim(father).store), (6.5, 6.5, 0.0, 0.0));
    }

    #[test]
    fn a_married_couple_and_their_grain_count_as_one_house() {
        let (mut w, m) = village();
        w.sim_mut(m[0]).store = 2.0;
        w.sim_mut(m[1]).grain = 1.0;
        marriage::marry(&mut w, m[0], m[1]);
        for &id in &m[2..] {
            w.sim_mut(id).store = 3.0;
        }
        w.activate(0);
        assert_eq!(year(&w).gini, 0.0);
        w.sim_mut(m[0]).store = 12.0;
        assert!(year(&w).gini > 0.0);
    }

    #[test]
    fn a_wife_and_child_in_another_camp_keep_their_own_food() {
        let (mut w, m) = village();
        w.cfg.camps = true;
        w.sim_mut(m[1]).camp = 1;
        w.sim_mut(m[1]).store = 3.0;
        marriage::marry(&mut w, m[0], m[1]);
        let s = w.sim_mut(m[2]);
        (s.age, s.camp, s.mother, s.father) = (ages::BIRTH + 6, 1, Some(m[1]), Some(m[0]));
        assert_eq!((hearth(&w, m[2]), w.sim(m[1]).store), (m[1], 3.0));
    }
}
