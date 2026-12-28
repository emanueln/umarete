//! Mercenaries: bandits, raiders and gangs who fight for whoever pays them.
//!
//! A leader going to war who has the means, and whose own people may not be enough,
//! sends for a band of outcasts or bandits within reach, or for a gang at home. So
//! may a chief who is attacked for their land. The band is paid in advance, in coin
//! as far as there is any and in food, and lives on that instead of the road. They
//! fight like anyone else and die like anyone else, but take no captives and hold
//! no land. Those who stay for years are in `companies`.
//!
//! They are not to be relied on. A grasping leader may take the pay and stay away.
//! And those they fought don't care who sent them.
//!
//! Everything here draws from `World::vice_rng`.

use crate::bandits;
use crate::bosses;
use crate::camp::{self, NO_CAMP};
use crate::crime;
use crate::genes::Trait;
use crate::outcasts;
use crate::sim::SimId;
use crate::specialists;
use crate::tribute::Allies;
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, World, people, person};
use crate::worth;
use rand::Rng;

/// Fewest in a band that is worth paying, and how far off they may be.
const HANDS: usize = 3;
const REACH: usize = 6;
/// What a band asks, and for each of them, in months of food; and how many times
/// that someone has to have.
const PRICE: f32 = 0.5;
const EACH: f32 = 0.3;
const MEANS: f32 = 2.0;
/// Chance that whoever attacks sends for them when the odds are even, and how good
/// odds have to be for nobody to; and the chance that a chief who is attacked does.
const SENDS: f32 = 0.6;
const SURE: f32 = 4.0;
const DEFENDS: f32 = 0.4;
/// Chance that the most grasping leader takes the pay and stays away, what it
/// does to their name, and how it is taken.
const BETRAYS: f32 = 0.2;
const DISGRACE: f32 = 0.1;
const CHEATED: f32 = 0.6;
/// Between a band and those who pay it, and those it is paid to fight. A band that
/// hates someone this much won't work for them.
const WARMED: f32 = 0.05;
const SOURED: f32 = 0.1;
const HATES: f32 = -0.6;

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Times a band was hired to attack and to defend, and those times it was a gang
    /// from home.
    pub attacks: u32,
    pub defences: u32,
    pub gangs: u32,
    /// Fighters who came, those of them who died, and the battles their side won.
    pub fighters: u32,
    pub dead: u32,
    pub won: u32,
    pub pay: f32,
    pub betrayals: u32,
}

pub fn on(world: &World) -> bool {
    world.cfg.mercenaries && world.cfg.crews && world.cfg.camps
}

/// A band for hire: whoever leads it, and those who would come.
struct Company {
    tribe: usize,
    leader: SimId,
    men: Vec<SimId>,
}

pub(crate) fn fit(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    !crate::living::is(world, id) && s.alive && s.is_adult() && specialists::goes_to_war(s) && !s.is_bound(world.month) && !crate::kidnap::held(world, id)
}

/// The strongest band that tribe `t` could send for, that isn't already in it and
/// has nothing against them.
fn company(world: &World, t: usize, payer: SimId, taken: &[SimId]) -> Option<Company> {
    let (us, from) = (world.tribes[t].id, world.sim(payer).camp);
    if from == NO_CAMP {
        return None;
    }
    let near = |id: SimId| world.sim(id).camp != NO_CAMP && camp::distance(world, from, world.sim(id).camp) <= REACH;
    let mut all: Vec<Company> = Vec::new();
    for (b, band) in world.tribes.iter().enumerate().filter(|(b, band)| *b != t && band.outcast.is_some() && world.relation(us, band.id) > HATES) {
        let Some(leader) = outcasts::head(world, b).filter(|&l| near(l) && fit(world, l)) else { continue };
        let men: Vec<SimId> = band.members.iter().copied().filter(|&m| fit(world, m) && near(m)).collect();
        all.push(Company { tribe: b, leader, men });
    }
    for &boss in world.tribes[t].members.iter().filter(|&&m| m != payer && world.tribes[t].chief != Some(m) && fit(world, m) && near(m)) {
        let Some(c) = bosses::gang_of(world, boss) else { continue };
        let men: Vec<SimId> = world.crews[c].members.iter().copied().filter(|&m| fit(world, m) && near(m) && world.tribes[t].members.contains(&m)).collect();
        all.push(Company { tribe: t, leader: boss, men });
    }
    let strength = |c: &Company| c.men.iter().map(|&m| world.sim(m).combat_power(world)).sum::<f32>();
    all.retain_mut(|c| {
        c.men.retain(|m| !taken.contains(m));
        c.men.len() >= HANDS && c.men.contains(&c.leader)
    });
    all.into_iter().max_by(|a, b| strength(a).total_cmp(&strength(b)).then(b.leader.cmp(&a.leader)))
}

fn terms(world: &World, t: usize, payer: SimId, taken: &[SimId]) -> Result<(Company, f32), &'static str> {
    if world.tribes[t].outcast.is_some() { return Err("outcasts cannot send for a band"); }
    let company = company(world, t, payer, taken).ok_or("no band within reach will serve")?;
    let price = PRICE + EACH * company.men.len() as f32;
    if crime::wealth(world, payer) < MEANS * price { return Err("you need twice the band’s fee in hand"); }
    Ok((company, price))
}

pub(crate) fn quote(world: &World, t: usize, payer: SimId) -> Result<f32, &'static str> {
    terms(world, t, payer, &[]).map(|(_, price)| price)
}

/// Count those free to come now. At the muster some may already be in the
/// levy, and nobody knows yet whether the captain will keep their word.
pub(crate) fn expected(world: &World, t: usize, payer: SimId) -> Option<Allies> {
    if !on(world) || world.living.as_ref()?.hire != Some(world.tribes[t].id) || world.tribes[t].chief != Some(payer) { return None; }
    let (company, price) = terms(world, t, payer, &[]).ok()?;
    if worth::on(world) && !worth::can_pay(world, payer, company.leader, price) { return None; }
    Some(Allies { tribe: world.tribes[company.tribe].id, fighters: company.men })
}

/// `payer`, who leads tribe `t` into a fight with `foe`, may send for a band. `odds`
/// are what they reckon with if they attack, and nothing if they defend their land.
/// `taken` are those already in it. A played ruler must ask for help attacking. Whoever looks after
/// the land for them still sends for help against a conqueror. All tribes must be in their places.
pub(crate) fn hire(world: &mut World, t: usize, payer: SimId, foe: u32, odds: Option<f32>, taken: &[SimId]) -> Option<Allies> {
    if !on(world) || !world.sim(payer).alive { return None; }
    let ordered = odds.is_some() && crate::living::is(world, payer);
    if ordered && (world.tribes[t].chief != Some(payer) || world.living.as_mut()?.hire.take() != Some(world.tribes[t].id)) {
        return None;
    }
    let (company, price) = terms(world, t, payer, taken).ok()?;
    let wants = odds.map_or(DEFENDS, |o| SENDS * ((SURE - o) / (SURE - 1.0)).clamp(0.0, 1.0));
    if !ordered && !world.vice_rng.gen_bool(wants as f64) {
        return None;
    }
    let (us, tribe) = (world.tribes[t].id, world.tribes[company.tribe].id);
    let paid = worth::pay(world, payer, company.leader, price)?;
    let tally = &mut world.stats.mercenaries;
    tally.pay += paid;
    if odds.is_some() {
        tally.attacks += 1;
    } else {
        tally.defences += 1;
    }
    let gang = bosses::gang_of(world, company.leader).filter(|_| tribe == us);
    world.stats.mercenaries.gangs += gang.is_some() as u32;
    if let Some(c) = gang {
        world.crews[c].takings += paid;
        bosses::busy(world, c);
    }
    // It is a living, for a while.
    let month = world.month;
    if let Some(h) = &mut world.tribes[company.tribe].hideout {
        h.last_ambush = month;
    }
    let who = if gang.is_some() {
        format!("the gang of {}", person(company.leader))
    } else if world.tribes[company.tribe].hideout.is_some() {
        format!("the bandits under {}", person(company.leader))
    } else {
        format!("the outcasts under {}", person(company.leader))
    };
    let greed = crime::greed(world.sim(company.leader)) / crime::GREED + 0.2 * (1.0 - world.sim(company.leader).t(Trait::Loyalty) / 100.0);
    if world.vice_rng.gen_bool((BETRAYS * greed).clamp(0.0, 1.0) as f64) {
        world.stats.mercenaries.betrayals += 1;
        let s = world.sim_mut(company.leader);
        s.infamy += DISGRACE * (1.0 - s.infamy);
        violence::resent(world, payer, company.leader, CHEATED, Cause::Unpaid);
        if tribe != us {
            world.shift_relation(us, tribe, -SOURED);
        }
        world.chronicle(ChronicleKind::War, 2, us, format!("{} of the {} paid {who} to fight for them, and they never came", person(payer), people(us)));
        return None;
    }
    if tribe != us {
        world.shift_relation(us, tribe, WARMED);
    }
    if tribe != foe {
        world.shift_relation(foe, tribe, -SOURED);
    }
    world.stats.mercenaries.fighters += company.men.len() as u32;
    world.chronicle(ChronicleKind::War, 1, us, format!("{} of the {} hired {who} to fight the {}", person(payer), people(us), people(foe)));
    Some(Allies { tribe, fighters: company.men })
}

/// After a battle: how it went for those who were paid to be there.
pub(crate) fn served(world: &mut World, hired: &Option<Allies>, won: bool) {
    let Some(band) = hired else { return };
    let dead = band.fighters.iter().filter(|&&m| !world.sim(m).alive).count() as u32;
    world.stats.mercenaries.dead += dead;
    world.stats.mercenaries.won += won as u32;
}

/// Whether someone is a bandit by trade and so could be sent for, for whoever looks at
/// a band.
pub fn for_hire(world: &World, t: usize) -> bool {
    on(world) && world.tribes[t].outcast.is_some() && bandits::on(world) && world.tribes[t].members.iter().filter(|&&m| fit(world, m)).count() >= HANDS
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bandits::Hideout;

    /// Two tribes (see `guilds`), the first under a chief with a full store, and four
    /// bandits hiding halfway, who used to belong to the second.
    fn world(seed: u64) -> (World, SimId, Vec<SimId>) {
        let (mut w, a, b) = crate::guilds::tests::world(12);
        w.vice_rng = rand::SeedableRng::seed_from_u64(seed);
        w.tribes[0].chief = Some(a[0]);
        w.sim_mut(a[0]).store = 30.0;
        let men = b[..4].to_vec();
        crate::outcasts::cast_out(&mut w, 1, men[0]);
        let t = w.tribes.iter().position(|t| t.outcast.is_some()).expect("a band");
        for &m in &men[1..] {
            let from = w.tribes.iter().position(|t| t.members.contains(&m)).unwrap();
            if from != t {
                crate::intertribal::move_sim(&mut w, from, t, m);
            }
        }
        for &m in &men {
            w.sim_mut(m).camp = 2;
        }
        w.tribes[t].hideout = Some(Hideout { cell: 2, ..Default::default() });
        (w, a[0], men)
    }

    #[test]
    fn calling_off_the_band_changes_the_reckoning_and_costs_nothing() {
        use crate::{god::Act::*, living::{act, offered, Deed::*}, intertribal};
        let (mut w, chief, men) = world(1);
        let foe = w.tribes[1].id;
        w.land.owner[1] = foe;
        w.tribes[1].cells.push(1);
        act(&mut w, Live(Some(chief))).unwrap();
        assert!(act(&mut w, Do(CancelHire)).is_err());
        let before = w.sim(chief).store;
        let estimate = |w: &World| intertribal::estimate(w, 0, 1, chief, crate::world::Aim::Raid, 10.0).unwrap();
        let alone = estimate(&w);
        act(&mut w, Do(Hire)).unwrap();
        let dice = w.vice_rng.clone();
        offered(&w, CancelHire);
        offered(&w, Raid(foe));
        let band = expected(&w, 0, chief).unwrap();
        assert_eq!(band.fighters, men);
        let together = estimate(&w);
        assert_eq!(together.0, alone.0 + crate::tribute::power(&w, &[band]));
        assert!(together.2 > alone.2 && w.vice_rng == dice);
        act(&mut w, Do(CancelHire)).unwrap();
        assert_eq!(estimate(&w), alone);
        assert!(hire(&mut w, 0, chief, foe, Some(0.1), &[]).is_none());
        assert_eq!((w.sim(chief).store, w.stats.mercenaries.pay), (before, 0.0));
    }

    #[test]
    fn a_band_is_paid_for_one_attack_only() {
        use crate::living::{act, offered, Deed::Hire};
        use crate::god::Act::*;
        let (mut w, chief, _) = world(1);
        let foe = w.tribes[1].id;
        act(&mut w, Live(Some(chief))).unwrap();
        offered(&w, Hire);
        act(&mut w, Do(Hire)).unwrap();
        assert!(act(&mut w, Do(Hire)).is_err());
        for _ in 0..2 { hire(&mut w, 0, chief, foe, Some(SURE), &[]); }
        assert_eq!(w.stats.mercenaries.attacks, 1);
        assert!(w.stats.mercenaries.pay > 0.0);
    }

    #[test]
    fn whoever_is_played_neither_hires_to_attack_nor_goes_for_hire() {
        let (mut w, chief, _) = world(1);
        let foe = w.tribes[1].id;
        let leader = company(&w, 0, chief, &[]).unwrap().leader;
        crate::living::act(&mut w, crate::god::Act::Live(Some(chief))).unwrap();
        for _ in 0..50 { assert!(hire(&mut w, 0, chief, foe, Some(1.0), &[]).is_none()); }
        assert!((0..50).any(|_| hire(&mut w, 0, chief, foe, None, &[]).is_some()), "their land is still defended");
        crate::living::act(&mut w, crate::god::Act::Live(Some(leader))).unwrap();
        assert!(company(&w, 0, chief, &[]).is_none());
    }

    #[test]
    fn a_leader_who_needs_them_and_can_pay_has_bandits_fight_for_them() {
        let mut came = 0;
        for seed in 0..60 {
            let (mut w, chief, men) = world(seed);
            let foe = w.tribes[1].id;
            let Some(band) = hire(&mut w, 0, chief, foe, Some(1.0), &[]) else { continue };
            came += 1;
            let mut who = band.fighters.clone();
            who.sort_unstable();
            assert_eq!(who, men);
            let price = PRICE + EACH * 4.0;
            assert!((30.0 - w.sim(chief).store - price).abs() < 1e-3 && (w.stats.mercenaries.pay - price).abs() < 1e-3);
            assert!(w.relation(foe, band.tribe) < 0.0);
        }
        assert!((20..55).contains(&came), "{came}");
        // Not when they are sure to win, nor when they can't pay, nor twice.
        let (mut w, chief, men) = world(1);
        let foe = w.tribes[1].id;
        assert!((0..50).all(|_| hire(&mut w, 0, chief, foe, Some(SURE), &[]).is_none()));
        assert!((0..50).all(|_| hire(&mut w, 0, chief, foe, Some(1.0), &men).is_none()));
        w.sim_mut(chief).store = 2.0;
        assert!((0..50).all(|_| hire(&mut w, 0, chief, foe, Some(1.0), &[]).is_none()));
    }

    #[test]
    fn some_take_the_pay_and_stay_away() {
        let mut never_came = 0;
        for seed in 0..120 {
            let (mut w, chief, men) = world(seed);
            let foe = w.tribes[1].id;
            for &m in &men {
                w.sim_mut(m).traits.set(Trait::Ambition, 100.0);
                w.sim_mut(m).traits.set(Trait::Generosity, 0.0);
            }
            let band = hire(&mut w, 0, chief, foe, Some(1.0), &[]);
            if w.stats.mercenaries.betrayals == 1 {
                never_came += 1;
                assert!(band.is_none() && w.sim(chief).store < 30.0 && w.sim(chief).grudges.iter().any(|g| men.contains(&g.against)));
            }
        }
        assert!((3..40).contains(&never_came), "{never_came}");
    }

    #[test]
    fn a_gang_at_home_can_be_hired_too() {
        let (mut w, chief, _) = world(3);
        w.tribes.retain(|t| t.outcast.is_none());
        let home = w.tribes[0].members.clone();
        w.activate(0);
        let c = bosses::gather(&mut w, home[3], &home[4..7], "for a test");
        w.activate(0);
        let foe = w.tribes[1].id;
        let band = (0..100).find_map(|_| hire(&mut w, 0, chief, foe, None, &[])).expect("a gang");
        assert!(band.tribe == w.tribes[0].id && band.fighters.len() == 4 && w.stats.mercenaries.gangs > 0 && w.crews[c].takings > 0.0);
    }
}
