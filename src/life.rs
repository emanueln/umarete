//! Deaths, reproduction, mating and aging.

use crate::coin;
use crate::patronage;
use crate::density;
use crate::cloth;
use crate::better_farming;
use crate::homes;
use crate::pantheon;
use crate::pits;
use crate::affairs;
use crate::genes::{self, Genome, Trait};
use crate::{belief, bondage, climate, crime, culture, guilds, marriage, nobility, physique, politics, social, tech, tongue, writing};
use crate::sim::{DeathCause, Sim, SimId, ages};
use crate::world::World;
use rand::Rng;
use rand::seq::SliceRandom;
use std::collections::{HashMap, HashSet};

/// Remove the dead from the tribe and deal with the consequences.
pub fn handle_deaths(world: &mut World) {
    let mut dead: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| !world.sim(id).alive).collect();
    if dead.is_empty() {
        return;
    }
    // Those who go with a ruler into death are laid to rest with them.
    if crate::sacrifice::funeral(world, &dead) {
        dead = world.tribe.members.iter().copied().filter(|&id| !world.sim(id).alive).collect();
    }
    // Those who lost someone to a sickness may look for whom to blame.
    crate::witchcraft::mourned(world, &dead);
    // Settle the lowest first: when a head and their client die together, the
    // client's heir has already stepped up and can inherit from the head.
    dead.sort_by_key(|&id| std::cmp::Reverse(social::patrons_of(world, id).count()));
    for &id in &dead {
        crate::ancestors::bury(world, id);
        crate::roles::mourned(world, id);
        bondage::died(world, id);
        let chief = world.tribe.chief == Some(id);
        let seat_heir = world.tribe.seat_heir == Some(id);
        if chief {
            politics::chief_died(world);
        }
        // Every head's strongest client inherits their network, a chief's included.
        // Whatever is written down that they owed is paid before anyone inherits.
        let creditor = writing::creditor(world, id);
        writing::recover(world, id, creditor);
        coin::pay_off(world, id);
        patronage::bury(world, id);
        crate::afterlife::bury(world, id);
        let debt = world.sim(id).debt;
        if world.cfg.household_stores {
            crate::household::inherit(world, id);
        }
        let heir = network_heir(world, id);
        if let Some(heir) = heir {
            inherit_estate(world, id, heir);
        }
        if chief || seat_heir {
            world.tribe.seat_heir = heir;
            if heir.is_none() {
                world.stats.lapses += 1;
            }
        }
        world.stats.defaulted += debt;
        crate::farm::inherit(world, id);
        crate::herds::inherit(world, id);
        homes::inherit(world, id);
        better_farming::inherit(world, id);
        cloth::inherit(world, id);
        crate::luxury::inherit(world, id);
        // An unborn child dies with its mother.
        if let Some(fetus) = world.sim(id).carrying {
            world.kill(fetus, DeathCause::MotherDied);
        }
        if heir.is_none() {
            pass_on_captives(world, id);
        }
        if heir.is_none() || world.cfg.household_stores {
            pass_on_goods(world, id);
        }
    }
    world.tribe.members.retain(|&id| world.sims[id as usize].alive);
    // The dead bear no grudges, call on nobody and catch nothing. Their family
    // ties are kept: the living go by them.
    for &id in &dead {
        let s = world.sim_mut(id);
        (s.grudges, s.gift_partners, s.immune) = Default::default();
    }
    take_in_orphans(world);

    let month = world.month;
    let members = world.tribe.members.clone();
    for id in members {
        let dead: Vec<SimId> = marriage::spouses(world.sim(id)).into_iter().filter(|&p| !world.sim(p).alive).collect();
        for &p in &dead {
            marriage::unpair(world, id, p);
        }
        // Grief keeps the widowed from remarrying for a while; a man with other
        // wives still has a household.
        if !dead.is_empty() && world.sim(id).partner.is_none() {
            world.sim_mut(id).grieving_until = month + ages::GRIEF_MONTHS;
        }
    }
}

/// A child left without parents or adult relatives in the tribe is taken in by
/// the nearest living patron of a dead parent, or else by the chief, and
/// belongs to that network from then on.
fn take_in_orphans(world: &mut World) {
    let in_tribe: HashSet<SimId> = world.tribe.members.iter().copied().collect();
    let present = |world: &World, id: SimId| world.sim(id).alive && in_tribe.contains(&id);
    let mut taken = Vec::new();
    for &id in &world.tribe.members {
        let s = world.sim(id);
        if !s.is_born() || s.is_adult() || s.patron.is_some_and(|p| present(world, p)) {
            continue;
        }
        let parents = || s.mother.into_iter().chain(s.father);
        if parents().any(|p| present(world, p)) || social::kin_of(world, id).into_iter().any(|k| present(world, k)) {
            continue;
        }
        let patron = parents().flat_map(|p| social::patrons_of(world, p)).find(|&p| present(world, p));
        if let Some(home) = patron.or(world.tribe.chief) {
            taken.push((id, home));
        }
    }
    for (child, home) in taken {
        world.sim_mut(child).patron = Some(home);
        world.stats.orphans_taken_in += 1;
    }
}

/// The strongest live, adult, unbound client of a dead network head, counting
/// each client's own fighting power and that of everyone below them.
pub(crate) fn network_heir(world: &World, dead: SimId) -> Option<SimId> {
    // The dead head's direct client each member is under, if any.
    let under = |m: SimId| {
        let mut below = m;
        for patron in social::patrons_of(world, m) {
            if patron == dead {
                return Some((m, below));
            }
            below = patron;
        }
        None
    };
    heir_among(world, world.tribe.members.iter().copied().filter(|&m| world.sim(m).alive).filter_map(under))
}

/// The same from everyone below the head, in member order, each with the head's direct client
/// they are under.
pub(crate) fn heir_among(world: &World, under: impl Iterator<Item = (SimId, SimId)>) -> Option<SimId> {
    let month = world.month;
    let division = world.tribe.customs[culture::DIVISION];
    let mut strength: HashMap<SimId, f32> = HashMap::new();
    let mut candidates = Vec::new();
    // Members are ordered, so tied strengths go to the client encountered first.
    for (m, below) in under {
        let sim = world.sim(m);
        *strength.entry(below).or_default() += social::fighting_power(world, sim, division);
        if below == m && sim.is_adult() && !sim.is_bound(month) {
            candidates.push(m);
        }
    }
    let mut best = None;
    for candidate in candidates {
        let power = strength[&candidate];
        if best.is_none_or(|(_, strongest)| power > strongest) {
            best = Some((candidate, power));
        }
    }
    best.map(|(candidate, _)| candidate)
}

/// The heir steps into the following and its alliances. Only where the
/// network keeps a common store do the goods and food go with it.
fn inherit_estate(world: &mut World, dead: SimId, heir: SimId) {
    // The heir steps into the dead head's place, even partway down a chain.
    let old_patron = world.sim(dead).patron;
    if world.cfg.household_stores {
        crate::banking::estate(world, dead, Some(heir));
        world.sim_mut(heir).patron = old_patron;
    } else {
        let store = std::mem::take(&mut world.sim_mut(dead).store);
        let goods = std::mem::take(&mut world.sim_mut(dead).goods);
        guilds::bequeath(world, dead, Some(heir));
        let heir_sim = world.sim_mut(heir);
        heir_sim.patron = old_patron;
        heir_sim.store += store;
        for (held, inherited) in heir_sim.goods.iter_mut().zip(goods) {
            *held += inherited;
        }
        world.stats.goods_inherited += goods.iter().map(|&units| u32::from(units)).sum::<u32>();
    }
    let clients: Vec<SimId> = world
        .tribe
        .members
        .iter()
        .copied()
        .filter(|&m| m != heir && world.sim(m).alive && world.sim(m).patron == Some(dead))
        .collect();
    for client in clients {
        world.sim_mut(client).patron = Some(heir);
    }
    social::transfer_alliances(world, dead, heir);
    if !world.cfg.household_stores {
        pits::pass_on(world, dead, heir);
    }
    world.stats.inheritances += 1;
}

/// A dead captor's captives pass to their heir: their eldest adult child in
/// the tribe, else their partner, else their own patron. With no heir, or if
/// the heir would be the captive's own child, the captives go free.
fn pass_on_captives(world: &mut World, dead: SimId) {
    let month = world.month;
    let captives: Vec<SimId> = world
        .tribe
        .members
        .iter()
        .copied()
        .filter(|&id| {
            let s = world.sim(id);
            s.alive && s.patron == Some(dead) && s.is_bound(month)
        })
        .collect();
    if captives.is_empty() {
        return;
    }
    let in_tribe = |world: &World, id: SimId| {
        let s = world.sim(id);
        s.alive && s.is_adult() && world.tribe.members.contains(&id)
    };
    let d = world.sim(dead);
    let mut heirs: Vec<SimId> = d.children.iter().copied().filter(|&c| in_tribe(world, c)).collect();
    heirs.sort_by_key(|&c| std::cmp::Reverse(world.sim(c).age));
    heirs.extend(d.partner.filter(|&p| in_tribe(world, p)));
    heirs.extend(d.patron.filter(|&p| in_tribe(world, p)));
    for captive in captives {
        let heir = heirs.iter().copied().find(|&h| {
            let s = world.sim(h);
            h != captive && s.mother != Some(captive) && s.father != Some(captive) && !world.sim(h).is_bound(month)
        });
        let s = world.sim_mut(captive);
        match heir {
            Some(h) => {
                s.patron = Some(h);
                world.stats.captives_inherited += 1;
            }
            None => {
                s.patron = None;
                s.bound_until = month;
                world.stats.captives_freed += 1;
            }
        }
    }
}

/// What someone who led nobody leaves, food and goods, follows their captives'
/// heir order: eldest adult child in the tribe, else partner, else patron.
/// Everything goes to that one person, food to whoever keeps their store.
fn pass_on_goods(world: &mut World, dead: SimId) {
    let store = std::mem::take(&mut world.sim_mut(dead).store);
    let goods = std::mem::take(&mut world.sim_mut(dead).goods);
    let no_possessions = store <= 0.0 && goods.iter().all(|&units| units == 0) && world.sim(dead).coin <= 0.0 && world.sim(dead).purse.ore == crate::mining::NO_ORE;
    if no_possessions && !crate::banking::on(world) {
        return;
    }
    let in_tribe = |world: &World, id: SimId| {
        let s = world.sim(id);
        s.alive && s.is_adult() && world.tribe.members.contains(&id)
    };
    let d = world.sim(dead);
    let mut heirs: Vec<SimId> = d.children.iter().copied().filter(|&c| in_tribe(world, c)).collect();
    heirs.sort_by_key(|&c| std::cmp::Reverse(world.sim(c).age));
    heirs.extend(d.partner.filter(|&p| in_tribe(world, p)));
    heirs.extend(d.patron.filter(|&p| in_tribe(world, p)));
    if no_possessions {
        crate::banking::estate(world, dead, heirs.first().copied());
        return;
    }
    guilds::bequeath(world, dead, heirs.first().copied());
    let Some(&heir) = heirs.first() else {
        // With nobody left to take them, the goods are buried with the dead and
        // the food goes to the chief, if there is one.
        if let Some(chief) = world.tribe.chief {
            world.sim_mut(chief).store += store;
        }
        return;
    };
    let keeper = crate::household::across_camps(world, heir);
    world.sim_mut(keeper).store += store;
    for (held, inherited) in world.sim_mut(heir).goods.iter_mut().zip(goods) {
        // Keep the same byte-sized inventory arithmetic in every build.
        *held = held.wrapping_add(inherited);
    }
    world.stats.goods_inherited += goods.iter().map(|&units| u32::from(units)).sum::<u32>();
}

pub fn reproduction_stage(world: &mut World) {
    let women: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| is_fertile(world, id)).collect();
    for mother in women {
        let chance = conception_chance(world, mother);
        if !conceives(world, chance) {
            continue;
        }
        let father = bondage::mate(world, world.sim(mother)).expect("fertile women have partners");
        let sire = affairs::sire(world, mother, father);
        conceive_by(world, mother, Some(father), sire);
    }
}

/// A woman of the active tribe is with child. Unless the father is `known`, nobody
/// can say who he was, the child least of all.
pub(crate) fn conceive(world: &mut World, mother: SimId, father: SimId, known: bool) {
    conceive_by(world, mother, known.then_some(father), father);
}

/// The same for a child by `sire` whom `father` takes for his, if anybody does.
fn conceive_by(world: &mut World, mother: SimId, father: Option<SimId>, sire: SimId) {
    let genome = Genome::inherit(
        &world.sims[mother as usize].genome,
        &world.sims[sire as usize].genome,
        world.cfg.mutation_rate,
        &mut world.rng,
    );
    let baby = world.add_sim(genome, Some(mother), father, 0);
    genes::inherit(world, baby, mother, sire);
    world.sim_mut(baby).sire = Some(sire);
    if let Some(father) = father {
        if father != sire {
            affairs::begotten(world, baby, mother, sire);
        }
        world.sim_mut(baby).rank = crate::specialists::birth_rank(world, mother, father) * bondage::birth_share(world, mother, father);
        world.sim_mut(father).children.push(baby);
    }
    world.tribe.members.push(baby);
    world.sim_mut(mother).carrying = Some(baby);
    world.sim_mut(mother).children.push(baby);
}

/// Monthly chance that a woman who has no husband conceives by this man.
pub(crate) fn chance_by(world: &World, mother: SimId, father: SimId) -> f32 {
    let m = world.sim(mother);
    let could = m.is_female() && m.is_adult() && m.age < ages::MENOPAUSE && m.carrying.is_none() && m.starvation <= 0.0;
    if could { chance_with(world, mother, father) } else { 0.0 }
}

fn is_fertile(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.is_female()
        && s.is_adult()
        && s.age < ages::MENOPAUSE
        && s.carrying.is_none()
        && s.starvation <= 0.0
        && bondage::mate(world, s).is_some_and(|p| world.sim(p).alive && !crate::ascetics::holy(world, p))
        && !crate::ascetics::holy(world, id)
        && !crate::living::puts_off(world, id)
        && wants_baby(world, s)
}

/// Longest wait between children after a birth, for a mother with maximal parental investment.
const MAX_BIRTH_SPACING: f32 = 36.0;
/// Months more that the most restrained custom puts between births.
const RESTRAINED_SPACING: f32 = 24.0;

/// Don't try for a baby if one of your children is starving. Mothers with high
/// parental investment also wait longer before having another child.
fn wants_baby(world: &World, mother: &Sim) -> bool {
    // Restraint guards the wild food, which matters less to those who live off fields.
    let grain = mother.sources[crate::diet::CROPS];
    let custom = world.tribe.customs[crate::culture::RESTRAINT] * RESTRAINED_SPACING * (1.0 - grain);
    let spacing = mother.t(Trait::ParentalInvestment) / 100.0 * MAX_BIRTH_SPACING * (1.0 - crate::lifetimes::porridge(world, PORRIDGE) * grain) * density::spacing(world, grain) + custom;
    // A child's age runs from when it was conceived; the wait runs from when it was born.
    let born = crate::lifetimes::on(world);
    mother.children.iter().all(|&c| {
        let child = world.sim(c);
        let months = if born { child.age.saturating_sub(ages::BIRTH) } else { child.age };
        !child.alive || child.is_adult() || (child.starvation <= 0.0 && months as f32 >= spacing)
    })
}

/// Months before birth in which pregnancy slows a woman's foraging, down to
/// `BIRTH_LABOUR` of the usual in the last one.
const LATE_PREGNANCY: u32 = 3;
const BIRTH_LABOUR: f32 = 0.5;
/// Share of the usual foraging a mother manages just after a birth, with the
/// baby on her back. It recovers over the nursing months.
const NURSING_LABOUR: f32 = 0.8;
/// Months after a birth in which a mother stays out of fights.
const NEWBORN_MONTHS: u32 = 6;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Rest { Expecting, Nursing, Ill, Hostage, Levy, Corvee, Prayer }

/// Work out how far pregnancy, nursing and beatings slow each adult of the
/// tribe this month, and whether a woman keeps out of fights.
pub fn set_labour(world: &mut World) {
    let after_rites = crate::ancestors::after_all_rites(world);
    for id in world.tribe.members.clone() {
        let s = world.sim(id);
        if !s.is_adult() {
            continue;
        }
        let (mut labour, mut rest) = (after_rites, None);
        if let Some(fetus) = s.carrying {
            let late = (world.sim(fetus).age + 1 + LATE_PREGNANCY).saturating_sub(ages::BIRTH);
            labour *= 1.0 - (1.0 - BIRTH_LABOUR) * late as f32 / LATE_PREGNANCY as f32;
            if late > 0 { rest = Some(Rest::Expecting); }
        }
        let baby = s.children.iter().map(|&c| world.sim(c)).filter(|c| c.alive && c.is_born()).map(|c| c.age - ages::BIRTH).min();
        // Fathers don't nurse.
        if let Some(months) = baby.filter(|&m| s.is_female() && m < NURSING_MONTHS) {
            labour *= NURSING_LABOUR + (1.0 - NURSING_LABOUR) * months as f32 / NURSING_MONTHS as f32;
            if months < NEWBORN_MONTHS { rest = Some(Rest::Nursing); }
        }
        if world.month < s.beaten_until {
            labour *= crime::BEATEN_LABOUR;
        }
        if world.month < s.ill_until {
            labour *= crate::disease::ILL_LABOUR;
            rest = Some(Rest::Ill);
        }
        if s.sells_company {
            labour *= crate::vice::COMPANY_LABOUR;
        }
        if s.thirst > 0.0 {
            labour *= crate::taverns::labour(s.thirst);
        }
        if crate::kidnap::held(world, id) {
            labour *= crate::kidnap::HELD_LABOUR;
            rest = Some(Rest::Hostage);
        }
        if crate::levies::out(world, id) {
            labour *= crate::levies::left(world, id);
            rest = Some(Rest::Levy);
        }
        if crate::corvee::out(world, id) {
            labour *= crate::corvee::LEFT;
            rest = Some(Rest::Corvee);
        }
        // An ascetic lives by prayer (see `ascetics`).
        if crate::ascetics::holy(world, id) {
            labour *= crate::ascetics::LEFT;
            rest = Some(Rest::Prayer);
        }
        labour *= 1.0 - crate::servants::time(world, id);
        if crate::living::is(world, id) {
            labour *= crate::living::left(world);
        }
        let s = world.sim_mut(id);
        s.labour = labour;
        s.sits_out = rest.is_some();
        s.resting = rest;
    }
}

/// How long a mother nurses each baby, in months from birth.
const NURSING_MONTHS: u32 = 24;
/// How much sooner babies are weaned, and the next is wanted, where all food is
/// grain: porridge feeds them, and nobody carries them from camp to camp.
const PORRIDGE: f32 = 0.5;
/// Chance of conceiving while nursing, relative to otherwise.
const NURSING_FERTILITY: f32 = 0.2;

/// Monthly chance of conceiving: falls with the mother's age, and scales with
/// her fertility (0.5x to 1.5x), the couple's libido (0.8x to 1.2x) and how
/// full her reserves are. Nursing a baby all but stops it; losing the baby
/// brings it back.
/// Whether a month with this chance of conceiving brings a child.
fn conceives(world: &mut World, chance: f32) -> bool {
    if world.cfg.even_odds {
        world.rng.gen_bool(f64::from(chance.clamp(0.0, 1.0)))
    } else {
        // A whole-number die that falls a point short.
        (world.rng.gen_range(1..=100) as f32) < chance * 100.0
    }
}

fn conception_chance(world: &World, mother: SimId) -> f32 {
    let father = bondage::mate(world, world.sim(mother)).expect("fertile women have partners");
    let chance = chance_with(world, mother, father);
    if crate::godhood::on(world) { crate::godhood::conception(world, mother, father, chance) } else { chance }
}

fn chance_with(world: &World, mother: SimId, father: SimId) -> f32 {
    let (m, father) = (world.sim(mother), world.sim(father));
    let fertility = 0.5 + m.t(Trait::Fertility) / 100.0;
    let libido = 0.8 + 0.4 * (m.t(Trait::Libido) + father.t(Trait::Libido)) / 200.0;
    let reserves = (-m.starvation).clamp(0.0, 1.0);
    let nursed = NURSING_MONTHS as f32 * (1.0 - crate::lifetimes::porridge(world, PORRIDGE) * m.sources[crate::diet::CROPS]);
    let nursing = m.children.iter().any(|&c| {
        let child = world.sim(c);
        child.alive && child.is_born() && ((child.age - ages::BIRTH) as f32) < nursed
    });
    let nursing = if nursing { NURSING_FERTILITY } else { 1.0 };
    (age_fertility(m.age) * fertility * libido * reserves * nursing * physique::conceives(m) * climate::conceives(world, m) * crate::lifetimes::readiness(world, m.age)).min(1.0)
}

fn age_fertility(age: u32) -> f32 {
    let chance = if age <= 273 {
        0.25
    } else if age <= 369 {
        0.25 - 0.0005 * (age - 273) as f32
    } else {
        0.20 - 0.001 * (age - 369) as f32
    };
    chance.max(0.0)
}

/// Single men, in random order, each approach at most one woman they find desirable.
/// Single men court single women they find attractive enough. Where custom
/// allows, married men of standing may court another wife; she weighs his
/// standing as well as her taste.
/// Monthly chance a man meets women of other camps outside the gathering.
const MEET_ABROAD: f64 = 0.1;

pub fn mating_stage(world: &mut World) {
    let month = world.month;
    let polygyny = world.tribe.customs[crate::culture::POLYGYNY];
    let standing = std::mem::take(&mut world.tribe.standing);
    let mut women: Vec<SimId> = Vec::new();
    let mut men: Vec<SimId> = Vec::new();
    for &id in &world.tribe.members {
        let s = world.sim(id);
        // Those who are held don't marry as they please.
        let held = world.cfg.bondage && (s.is_bound(month) || s.concubine_of.is_some());
        if !s.is_adult() || s.is_grieving(month) || held || crate::ascetics::holy(world, id) {
            continue;
        }
        // Whoever is played courts nobody unasked, and is asked herself (see `living`).
        if crate::living::is(world, id) && !s.is_female() {
            continue;
        }
        if s.is_female() {
            if s.partner.is_none() {
                women.push(id);
            }
        } else if s.partner.is_none()
            || (marriage::may_take_wife_extra(s, polygyny, standing.get(&id).copied().unwrap_or(0.0), crate::adventurers::royal_wives(world, id))
                && world.rng.gen_bool(marriage::seeks_wife(s)))
        {
            men.push(id);
        }
    }
    men.shuffle(&mut world.rng);
    women.shuffle(&mut world.rng);

    let together = crate::camp::gathered(world);
    for man in men {
        // Outside the gathering a man seldom meets women of other camps.
        let abroad = together || world.rng.gen_bool(MEET_ABROAD);
        let near = |world: &World, w: SimId| (abroad || crate::camp::same(world, man, w)) && wants_to_approach(world.sim(man), world.sim(w))
            && !(crate::godhood::on(world) && crate::godhood::turned_away(world, man, w));
        // People of another faith or tongue are passed over now and then.
        // Nobles look among their own first, whatever anyone looks like.
        let peer = nobility::match_for(world, man, &women);
        let some = |world: &mut World, w: SimId| near(world, w) && belief::would_wed(world, man, w) && tongue::would_wed(world, man, w) && nobility::would_wed(world, man, w);
        let Some(pos) = peer.or_else(|| (0..women.len()).find(|&i| some(world, women[i]))) else {
            continue;
        };
        let woman = women[pos];
        let cowife = world.sim(man).partner.is_some();
        let mut welcome = peer.is_some() || accepts(world.sim(woman), world.sim(man));
        if !welcome && crate::godhood::on(world) {
            welcome = crate::godhood::court(world, man, woman);
        }
        let agrees = welcome
            && !crime::shuns(world, woman, man)
            && !crime::shuns(world, man, woman)
            && (!cowife || world.rng.gen_bool(marriage::accepts_cowife(standing.get(&man).copied().unwrap_or(0.0))));
        if crate::living::is(world, woman) {
            crate::living::asked(world, man);
            continue;
        }
        if agrees {
            women.swap_remove(pos);
            wed(world, man, woman, cowife);
        }
    }
    world.tribe.standing = standing;
}

/// Two people of the active tribe marry, with all that comes of it.
pub(crate) fn wed(world: &mut World, man: SimId, woman: SimId, cowife: bool) {
    marriage::marry(world, man, woman);
    pantheon::wed(world, man, woman);
    nobility::wed(world, man, woman);
    patronage::wed(world, man, woman);
    if cowife {
        world.stats.co_wives += 1;
        let n = marriage::wife_count(world.sim(man)) as u32;
        world.stats.most_wives = world.stats.most_wives.max(n);
    }
    social::marriage_alliance(world, man, woman);
}

/// A man approaches women at least as attractive as he is, lowered by libido.
pub fn wants_to_approach(man: &Sim, woman: &Sim) -> bool {
    man.t(Trait::Attractiveness) - (man.t(Trait::Libido) / 2.0).floor() < woman.t(Trait::Attractiveness)
}

pub fn accepts(woman: &Sim, man: &Sim) -> bool {
    woman.t(Trait::Attractiveness) - (woman.t(Trait::Libido) / 2.0).floor() < man.t(Trait::Attractiveness)
}

pub fn aging_stage(world: &mut World) {
    let members = world.tribe.members.clone();
    let buried = world.cfg.dead_at_rest;
    for id in members {
        if buried && !world.sim(id).alive {
            continue;
        }
        // A child whose mother died of old age earlier in this pass dies with her.
        let child = world.sim(id);
        if buried && !child.is_born() && child.mother.is_some_and(|m| !world.sim(m).alive) {
            world.kill(id, DeathCause::MotherDied);
            continue;
        }
        world.forget_lore();
        let sim = world.sim_mut(id);
        sim.age += 1;
        let (age, mother) = (sim.age, sim.mother);
        if age == ages::BIRTH {
            world.stats.births += 1;
            bondage::born(world, id);
            nobility::born(world, id);
            if let Some(m) = mother {
                let way = crate::diet::row(world, m);
                world.stats.ways[way].births += 1;
                world.sim_mut(m).carrying = None;
                let mother = world.sim(m);
                let healer = tech::healer_near(world, mother);
                let mut risk = mother.childbirth_risk() * tech::healed(world, healer, tech::HERBAL_CHILDBIRTH);
                if crate::academies::on(world) {
                    risk *= crate::academies::care(world, m, healer, risk, true);
                }
                if let Some(h) = healer {
                    crate::skills::nurse(world, h);
                }
                let dies = world.rng.gen_bool(risk);
                if !crate::godhood::delivers(world, m, dies) && dies {
                    world.kill(m, DeathCause::Childbirth);
                }
            }
            if crate::families::born(world, id) {
                continue;
            }
        }
        // Nobody who is owned sets up a house of their own.
        if age == ages::ADULT && world.sim(id).bond.is_none() {
            crate::farm::set_up_house(world, id);
            crate::herds::set_up_house(world, id);
        }
        if crate::lifetimes::cradle(world, id) {
            world.kill(id, DeathCause::Sickness);
            continue;
        }
        let sim = world.sim(id);
        let risk = sim.old_age_risk() * crate::lifetimes::ageing(world, sim) * if sim.age >= ages::SENESCENCE { tech::healed(world, tech::healer_near(world, sim), tech::HERBAL_AGEING) } else { 1.0 } * homes::eases_age(sim) * crate::servants::eased(world, id);
        // Care eases old age, but nobody lives past the last age.
        let risk = if world.cfg.age_cap && sim.age >= ages::MAX { 1.0 } else { risk };
        if risk > 0.0 && world.rng.gen_bool(risk) {
            world.kill(id, DeathCause::OldAge);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::politics::ElectionMethod;
    use crate::tech::Artifact;
    use crate::world::Config;
    use std::collections::HashMap;

    fn world(population: u32) -> World {
        let cfg = Config { grid: 8, starting_population: population, ..Config::bare() };
        let mut w = World::new(cfg, 9);
        w.activate(0);
        w.tribe.customs[culture::DIVISION] = 0.0;
        w
    }

    fn strength(w: &mut World, id: SimId, power: f32) {
        w.sim_mut(id).traits.set(Trait::Strength, power);
        w.sim_mut(id).traits.set(Trait::Dexterity, power);
        w.sim_mut(id).traits.set(Trait::Constitution, power);
    }

    #[test]
    fn a_month_brings_a_child_as_often_as_its_chance_says() {
        let share = |even: bool, chance: f32| {
            let mut w = world(2);
            w.cfg.even_odds = even;
            (0..40_000).filter(|_| conceives(&mut w, chance)).count() as f32 / 40_000.0
        };
        assert!((share(true, 0.25) - 0.25).abs() < 0.008, "{}", share(true, 0.25));
        assert!(share(true, 0.005) > 0.002);
        // The old die fell a point short and never gave a chance under one in a hundred.
        assert!((share(false, 0.25) - 0.24).abs() < 0.008);
        assert_eq!(share(false, 0.005), 0.0);
    }

    #[test]
    fn nobody_lives_past_the_last_age_however_well_cared_for() {
        for capped in [false, true] {
            let mut survived = 0;
            for seed in 0..40 {
                let cfg = Config { grid: 8, starting_population: 2, ..Config::bare() };
                let mut w = World::new(cfg, seed);
                w.activate(0);
                w.cfg.age_cap = capped;
                let old = w.tribe.members[0];
                w.sim_mut(old).age = ages::MAX - 1;
                w.sim_mut(old).roof = 1.0;
                aging_stage(&mut w);
                survived += usize::from(w.sim(old).alive);
            }
            assert_eq!(survived == 0, capped, "{survived} of 40 lived on");
        }
    }

    #[test]
    fn the_dead_do_not_age_or_bear_before_they_are_buried() {
        for buried in [false, true] {
            let mut w = world(2);
            w.cfg.dead_at_rest = buried;
            let (mother, other) = (w.tribe.members[0], w.tribe.members[1]);
            let genome = w.sim(mother).genome.clone();
            let child = w.add_sim(genome, Some(mother), None, ages::BIRTH - 1);
            w.tribe.members.insert(0, child);
            w.sim_mut(mother).carrying = Some(child);
            let age = w.sim(other).age;
            w.kill(mother, DeathCause::Violence);
            w.kill(other, DeathCause::Violence);
            let births = w.stats.births;
            let deaths = w.stats.born_deaths;
            aging_stage(&mut w);
            assert_eq!(w.sim(other).age == age, buried, "the dead aged");
            assert_eq!(w.stats.births == births, buried, "a child was born to a dead mother");
            assert_eq!(w.sim(child).alive, !buried);
            assert_eq!(w.sim(child).is_born(), !buried);
            assert_eq!(w.stats.born_deaths, deaths);
        }
    }

    #[test]
    fn restrained_custom_spaces_births_further_apart() {
        let mut w = world(2);
        let (mother, child) = (w.tribe.members[0], w.tribe.members[1]);
        w.sim_mut(mother).children = vec![child];
        w.sim_mut(mother).traits.set(Trait::ParentalInvestment, 0.0);
        let c = w.sim_mut(child);
        (c.age, c.starvation) = (ages::BIRTH + 12, 0.0);
        assert!(wants_baby(&w, w.sim(mother)));
        w.tribe.customs[crate::culture::RESTRAINT] = 1.0;
        w.sim_mut(child).age = 18;
        assert!(!wants_baby(&w, w.sim(mother)));
        // Those who live on grain don't need to spare the wild.
        w.sim_mut(mother).sources[crate::diet::CROPS] = 1.0;
        assert!(wants_baby(&w, w.sim(mother)));
    }

    #[test]
    fn strongest_client_inherits_the_store_clients_captives_and_alliances() {
        let mut w = world(6);
        let m = w.tribe.members.clone();
        // The head has a weak client, a strong client with a client of their own,
        // and a bound captive. The stranger is outside the network.
        for &id in &m {
            strength(&mut w, id, 0.0);
        }
        strength(&mut w, m[1], 10.0);
        strength(&mut w, m[2], 100.0);
        strength(&mut w, m[3], 100.0);
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[0]);
        w.sim_mut(m[3]).patron = Some(m[2]);
        w.sim_mut(m[4]).patron = Some(m[0]);
        w.sim_mut(m[4]).bound_until = w.month + 12;
        w.sim_mut(m[0]).store = 12.5;
        w.sim_mut(m[0]).goods[Artifact::Bow as usize] = 2;
        w.sim_mut(m[0]).goods[Artifact::Clothing as usize] = 1;
        for &id in &m[1..=4] {
            w.sim_mut(id).debt = 2.0;
        }
        let pair = |a: SimId, b: SimId| (a.min(b), a.max(b));
        w.tribe.alliances = vec![pair(m[0], m[5]), pair(m[0], m[2])];
        w.sim_mut(m[0]).alive = false;

        handle_deaths(&mut w);

        assert_eq!(w.sim(m[0]).store, 0.0);
        assert_eq!(w.sim(m[0]).goods, [0; tech::Artifact::COUNT]);
        assert_eq!(w.sim(m[2]).goods[tech::Artifact::Bow as usize], 2);
        assert_eq!(w.sim(m[2]).goods[tech::Artifact::Clothing as usize], 1);
        assert_eq!(w.sim(m[2]).store, 12.5);
        assert_eq!(w.sim(m[2]).patron, None);
        for client in [m[1], m[3], m[4]] {
            assert_eq!(w.sim(client).patron, Some(m[2]));
            assert_eq!(w.sim(client).debt, 2.0);
        }
        assert!(w.sim(m[4]).is_bound(w.month));
        assert_eq!(w.tribe.alliances, vec![pair(m[2], m[5])], "the self-pair is dropped");
        assert_eq!(w.stats.inheritances, 1);
        assert_eq!(w.stats.defaulted, 0.0);
        assert_eq!(w.stats.captives_inherited, 0, "the estate takes captives directly");
        assert_eq!(w.stats.goods_inherited, 3);
        assert!(!w.tribe.members.contains(&m[0]));
    }

    #[test]
    fn food_nobody_heads_a_network_for_goes_to_kin_then_the_chief() {
        // An adult child who follows someone brings the food to that network.
        let mut w = world(4);
        let m = w.tribe.members.clone();
        w.sim_mut(m[0]).children = vec![m[1]];
        w.sim_mut(m[1]).patron = Some(m[2]);
        w.sim_mut(m[0]).store = 8.0;
        w.sim_mut(m[0]).alive = false;
        handle_deaths(&mut w);
        assert_eq!(w.sim(m[0]).store, 0.0);
        assert_eq!(w.sim(m[1]).store, 0.0);
        assert_eq!(w.sim(m[2]).store, 8.0);
        assert_eq!(w.stats.inheritances, 0);

        // With no kin or patron, the chief takes it.
        let mut w = world(4);
        let m = w.tribe.members.clone();
        w.tribe.chief = Some(m[3]);
        w.sim_mut(m[0]).store = 8.0;
        w.sim_mut(m[0]).alive = false;
        handle_deaths(&mut w);
        assert_eq!(w.sim(m[3]).store, 8.0);
    }

    #[test]
    fn dead_chief_leaves_estate_to_the_strongest_client_and_names_the_seat_heir() {
        let mut w = world(4);
        let m = w.tribe.members.clone();
        for &id in &m {
            strength(&mut w, id, 0.0);
        }
        strength(&mut w, m[1], 10.0);
        w.tribe.chief = Some(m[0]);
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[0]);
        w.sim_mut(m[2]).bound_until = w.month + 12;
        w.sim_mut(m[0]).store = 9.0;
        w.sim_mut(m[0]).goods[Artifact::Bow as usize] = 1;
        w.sim_mut(m[0]).alive = false;

        handle_deaths(&mut w);

        assert_eq!(w.tribe.chief, None);
        assert_eq!(w.tribe.seat_heir, Some(m[1]));
        assert_eq!(w.sim(m[0]).store, 0.0);
        assert_eq!(w.sim(m[0]).goods, [0; tech::Artifact::COUNT]);
        assert_eq!(w.sim(m[1]).goods[Artifact::Bow as usize], 1);
        assert_eq!(w.sim(m[1]).store, 9.0);
        assert_eq!(w.stats.inheritances, 1);
        assert_eq!(w.stats.goods_inherited, 1);
        assert_eq!(w.sim(m[1]).patron, None);
        assert_eq!(w.sim(m[2]).patron, Some(m[1]));
        assert!(w.sim(m[2]).is_bound(w.month));
        assert_eq!(w.stats.captives_inherited, 0, "the estate takes captives directly");
        assert_eq!(w.stats.captives_freed, 0);
        assert_eq!(w.stats.lapses, 0);
    }

    #[test]
    fn dead_chief_without_an_eligible_client_leaves_the_seat_empty() {
        let mut w = world(3);
        let m = w.tribe.members.clone();
        w.tribe.chief = Some(m[0]);
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[1]).bound_until = w.month + 12;
        w.sim_mut(m[0]).store = 9.0;
        w.sim_mut(m[0]).goods[Artifact::Bow as usize] = 1;
        w.sim_mut(m[0]).alive = false;

        handle_deaths(&mut w);

        assert_eq!(w.tribe.seat_heir, None);
        assert_eq!(w.sim(m[0]).store, 0.0);
        assert_eq!(w.sim(m[0]).goods, [0; tech::Artifact::COUNT]);
        assert_eq!(w.stats.inheritances, 0);
        assert_eq!(w.stats.lapses, 1);
        assert_eq!(w.sim(m[1]).patron, None);
        assert_eq!(w.stats.captives_freed, 1);
    }

    #[test]
    fn seat_heirs_death_passes_the_network_on() {
        let mut w = world(4);
        let m = w.tribe.members.clone();
        for &id in &m {
            strength(&mut w, id, 0.0);
        }
        strength(&mut w, m[2], 20.0);
        w.tribe.seat_heir = Some(m[0]);
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[0]);
        w.sim_mut(m[0]).store = 4.0;
        w.sim_mut(m[0]).alive = false;

        handle_deaths(&mut w);

        assert_eq!(w.tribe.seat_heir, Some(m[2]));
        assert_eq!(w.sim(m[2]).store, 4.0);
        assert_eq!(w.sim(m[1]).patron, Some(m[2]));
        assert_eq!(w.stats.lapses, 0);
    }

    #[test]
    fn a_loop_of_patrons_does_not_hang_the_funeral() {
        let mut w = world(3);
        let m = w.tribe.members.clone();
        w.sim_mut(m[0]).patron = Some(m[1]);
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).alive = false;
        handle_deaths(&mut w);
        assert_eq!(w.tribe.members, vec![m[0], m[1]]);
    }

    #[test]
    fn late_pregnancy_and_a_baby_slow_a_mother_down() {
        let mut w = world(3);
        let m = w.tribe.members.clone();
        let genome = w.sim(m[0]).genome.clone();
        w.sim_mut(m[0]).sex = crate::sim::Sex::Female;
        let baby = w.add_sim(genome, Some(m[0]), Some(m[1]), 0);
        w.sim_mut(m[0]).children = vec![baby];
        w.sim_mut(m[0]).carrying = Some(baby);
        let mut at = |age: u32| {
            w.sim_mut(baby).age = age;
            if age >= ages::BIRTH {
                w.sim_mut(m[0]).carrying = None;
            }
            set_labour(&mut w);
            (w.sim(m[0]).labour, w.sim(m[0]).sits_out)
        };
        assert_eq!(at(0), (1.0, false));
        assert_eq!(at(5), (1.0, false));
        let (seventh, eighth, ninth) = (at(6), at(7), at(8));
        assert!(1.0 > seventh.0 && seventh.0 > eighth.0 && eighth.0 > ninth.0);
        assert!((ninth.0 - BIRTH_LABOUR).abs() < 1e-6);
        assert!(seventh.1 && ninth.1, "heavily pregnant women keep out of fights");
        assert_eq!(at(ages::BIRTH), (NURSING_LABOUR, true));
        let year = at(ages::BIRTH + 12);
        assert!((year.0 - 0.9).abs() < 1e-6 && !year.1);
        assert_eq!(at(ages::BIRTH + NURSING_MONTHS), (1.0, false));
        let usual = w.sim(m[0]).effort(1.0);
        w.sim_mut(m[0]).labour = 0.5;
        assert!((w.sim(m[0]).effort(1.0) - 0.5 * usual).abs() < 1e-6);
    }

    #[test]
    fn a_baby_does_not_slow_the_father() {
        let mut w = world(2);
        let m = w.tribe.members.clone();
        let genome = w.sim(m[0]).genome.clone();
        let baby = w.add_sim(genome, Some(m[0]), Some(m[1]), ages::BIRTH);
        w.tribe.members.push(baby);
        for (id, sex) in [(m[0], crate::sim::Sex::Female), (m[1], crate::sim::Sex::Male)] {
            w.sim_mut(id).sex = sex;
            w.sim_mut(id).children = vec![baby];
        }
        set_labour(&mut w);
        assert!(w.sim(m[0]).labour < 1.0 && w.sim(m[0]).sits_out);
        assert_eq!((w.sim(m[1]).labour, w.sim(m[1]).sits_out), (1.0, false));
        w.sim_mut(m[1]).beaten_until = w.month + 1;
        set_labour(&mut w);
        assert_eq!(w.sim(m[1]).labour, crime::BEATEN_LABOUR);
    }

    #[test]
    fn thin_and_nursing_mothers_conceive_less() {
        let mut w = world(3);
        let m = w.tribe.members.clone();
        w.sim_mut(m[0]).partner = Some(m[1]);
        w.sim_mut(m[0]).age = 250;
        w.sim_mut(m[0]).starvation = -1.0;
        let full = conception_chance(&w, m[0]);
        w.sim_mut(m[0]).starvation = -0.25;
        assert!((conception_chance(&w, m[0]) - 0.25 * full).abs() < 1e-6);
        w.sim_mut(m[0]).starvation = 0.0;
        assert_eq!(conception_chance(&w, m[0]), 0.0);

        w.sim_mut(m[0]).starvation = -1.0;
        let genome = w.sim(m[0]).genome.clone();
        let baby = w.add_sim(genome, Some(m[0]), Some(m[1]), ages::BIRTH + 1);
        w.sim_mut(m[0]).children = vec![baby];
        assert!((conception_chance(&w, m[0]) - NURSING_FERTILITY * full).abs() < 1e-6);
        w.sim_mut(baby).age = ages::BIRTH + NURSING_MONTHS;
        assert_eq!(conception_chance(&w, m[0]), full, "weaned");
        w.sim_mut(baby).age = ages::BIRTH + 1;
        w.sim_mut(baby).alive = false;
        assert_eq!(conception_chance(&w, m[0]), full, "the baby died");
    }

    #[test]
    fn an_orphan_without_relatives_goes_to_the_parents_patron_or_the_chief() {
        for has_patron in [true, false] {
            let mut w = world(5);
            let m = w.tribe.members.clone();
            let genome = w.sim(m[0]).genome.clone();
            let child = w.add_sim(genome, Some(m[0]), None, 24);
            w.tribe.members.push(child);
            w.sim_mut(m[0]).children = vec![child];
            w.sim_mut(m[0]).patron = has_patron.then_some(m[1]);
            w.tribe.chief = Some(m[2]);
            w.sim_mut(m[0]).alive = false;
            handle_deaths(&mut w);
            assert_eq!(w.sim(child).patron, Some(if has_patron { m[1] } else { m[2] }));
            handle_deaths(&mut w);
            assert_eq!(w.stats.orphans_taken_in, 1);
        }
    }

    #[test]
    fn head_and_strongest_client_dying_together_pass_the_network_down() {
        for chief in [false, true] {
            for client_first in [false, true] {
                let mut w = world(4);
                let m = w.tribe.members.clone();
                for &id in &m {
                    strength(&mut w, id, 0.0);
                }
                strength(&mut w, m[2], 20.0);
                w.tribe.chief = chief.then_some(m[0]);
                w.sim_mut(m[0]).store = 5.0;
                w.sim_mut(m[1]).patron = Some(m[0]);
                w.sim_mut(m[2]).patron = Some(m[1]);
                w.sim_mut(m[3]).patron = Some(m[0]);
                if client_first {
                    w.tribe.members.swap(0, 1);
                }
                w.sim_mut(m[0]).alive = false;
                w.sim_mut(m[1]).alive = false;

                handle_deaths(&mut w);

                assert_eq!(w.sim(m[2]).patron, None, "nobody is left following the dead");
                assert_eq!(w.sim(m[2]).store, 5.0);
                assert_eq!(w.sim(m[3]).patron, Some(m[2]));
                assert_eq!(w.tribe.seat_heir, chief.then_some(m[2]));
                assert_eq!(w.stats.lapses, 0);
            }
        }
    }

    #[test]
    fn goods_go_to_the_eldest_adult_child_then_partner_then_patron() {
        for heir_kind in ["child", "partner", "patron"] {
            let mut w = world(5);
            let m = w.tribe.members.clone();
            let dead = m[0];
            for &id in &m {
                let s = w.sim_mut(id);
                s.mother = None;
                s.father = None;
                s.children.clear();
                s.partner = None;
                s.wives.clear();
                s.patron = None;
            }
            let (younger, eldest) = (m[1], m[2]);
            w.sim_mut(dead).children = vec![younger, eldest];
            w.sim_mut(younger).age = ages::ADULT + 12;
            w.sim_mut(eldest).age = ages::ADULT + 120;
            if heir_kind != "child" {
                w.sim_mut(younger).age = ages::ADULT - 1;
                w.sim_mut(eldest).age = ages::ADULT - 1;
            }
            if heir_kind == "patron" {
                w.sim_mut(dead).patron = Some(m[3]);
            } else {
                w.sim_mut(dead).partner = Some(m[3]);
            }
            let expected = match heir_kind {
                "child" => eldest,
                "partner" => m[3],
                _ => m[3],
            };
            w.sim_mut(dead).goods[tech::Artifact::Bow as usize] = 2;
            w.sim_mut(dead).goods[tech::Artifact::Clothing as usize] = 1;
            w.kill(dead, DeathCause::OldAge);

            handle_deaths(&mut w);

            assert_eq!(w.sim(expected).goods[tech::Artifact::Bow as usize], 2, "{heir_kind} inherits");
            assert_eq!(w.sim(expected).goods[tech::Artifact::Clothing as usize], 1);
            assert_eq!(w.sim(dead).goods, [0; tech::Artifact::COUNT]);
            assert_eq!(w.stats.goods_inherited, 3);
            for &id in &m[1..] {
                if id != expected {
                    assert_eq!(w.sim(id).goods, [0; tech::Artifact::COUNT], "all goods go to one {heir_kind}");
                }
            }
        }
    }

    #[test]
    fn goods_with_no_heir_are_buried_with_the_dead() {
        let mut w = world(1);
        let dead = w.tribe.members[0];
        w.sim_mut(dead).goods[tech::Artifact::Bow as usize] = 2;
        w.sim_mut(dead).goods[tech::Artifact::Clothing as usize] = 1;
        w.kill(dead, DeathCause::OldAge);

        handle_deaths(&mut w);

        assert_eq!(w.sim(dead).goods, [0; tech::Artifact::COUNT]);
        assert_eq!(w.stats.goods_inherited, 0);
    }

    #[test]
    fn partners_are_mutual_and_exclusive() {
        // In the Python version a woman stayed in the singles list after pairing,
        // so several men could end up "partnered" with her.
        let cfg = Config { grid: 8, starting_population: 200, ..Config::bare() };
        let mut w = World::new(cfg, 9);
        w.activate(0);
        w.tribe.customs[crate::culture::POLYGYNY] = 0.0;
        for _ in 0..5 {
            mating_stage(&mut w);
        }
        let mut claimed: HashMap<SimId, u32> = HashMap::new();
        for &id in &w.tribe.members {
            if let Some(p) = w.sim(id).partner {
                assert!(marriage::married(w.sim(p), id), "partnership not mutual");
                *claimed.entry(p).or_default() += 1;
            }
        }
        assert!(!claimed.is_empty());
        assert!(claimed.values().all(|&n| n == 1));
    }

    #[test]
    fn simulation_is_reproducible() {
        let cfg = Config { capacity: 60.0, grid: 8, years: 50, election: ElectionMethod::Vote, challenges: true, ..Config::bare() };
        let run = |seed| {
            let mut w = World::new(cfg.clone(), seed);
            w.run();
            (w.sims.len(), w.stats.challenges, w.stats.births)
        };
        assert_eq!(run(5), run(5));
    }
}
