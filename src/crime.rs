//! Crime and judgement. So far the only crime is theft.
//!
//! Nobody is born a thief. Hunger, their own or their children's, drives people
//! to take food from someone's store or granary; greed (ambition without generosity) to
//! take a tool or garment they could use. Loyalty, kinship and the fear of
//! being caught hold them back.
//!
//! A theft may be seen, more likely in a close-knit tribe, but a witness may
//! keep quiet for a relative or a patron. If nobody speaks up, the victim may
//! accuse whoever they suspect, rightly or not. The nearest boss above the
//! accused whom the victim also answers to judges, and favours their own. How
//! hard they punish is the tribe's custom (`culture::HARSHNESS`). Where there
//! is no such boss, a stronger victim takes back what they lost.

use crate::camp;
use crate::politics;
use crate::culture;
use crate::farm;
use crate::genes::Trait;
use crate::sim::{DeathCause, Sim, SimId};
use crate::social;
use crate::tech::{self, Artifact};
use crate::world::World;
use rand::Rng;
use rand::seq::SliceRandom;

/// Monthly chance that someone with the strongest motive and nothing to hold
/// them back steals.
const THEFT_RATE: f32 = 0.25;
/// How strong greed is as a motive, next to starvation.
const GREED: f32 = 0.3;
/// People whose belongings a would-be thief knows about.
const MARKS: usize = 4;
/// Most food one thief carries off, in months of food.
const CARRY: f32 = 2.0;
/// Less food than this in a store is not worth stealing.
const WORTHWHILE: f32 = 0.1;
/// Chance a theft is seen in a tribe with no cohesion, and what full cohesion adds.
const SEEN_BASE: f32 = 0.15;
const SEEN_COHESION: f32 = 0.45;
/// How convincing a witness is, and a victim's mere suspicion.
const TESTIMONY: f32 = 0.9;
const SUSPICION: f32 = 0.3;
/// How much a full record of offences adds to the doubt about the accused.
const RECORD: f32 = 0.5;
/// Chance that a victim of middling generosity who missed something accuses someone.
const ACCUSE_RATE: f32 = 0.5;
/// Suspicion that falls on anyone, before hunger and reputation add to it.
const SUSPECT_BASE: f32 = 0.1;
/// Grievance of a victim denied justice, and of someone punished for nothing.
const INJUSTICE: f32 = 0.5;
/// Infamy a conviction adds, out of what is left to lose, and monthly retention.
const DISGRACE: f32 = 0.4;
const INFAMY_DECAY: f32 = 0.98;
/// Infamy below which nobody remembers.
const FORGOTTEN: f32 = 0.01;
/// How readily a camp head sets aside a judgment from another camp.
const DEFY: f32 = 0.15;
/// Severity of judgments set aside that makes a camp a tribe of its own, and
/// the share of it still remembered each following month.
const BREAKING: f32 = 1.5;
const DEFIED_DECAY: f32 = 0.98;
/// Fewest adults who can leave, or be left.
const MIN_BAND: usize = 4;
/// How far judgement strays from custom, and how much a record hardens it.
const LEEWAY: f32 = 0.2;
const RECORD_SEVERITY: f32 = 0.2;
/// Severity from which a sentence is a beating, exile, or death. Below, the
/// convict only pays back what was taken.
const BEATING: f32 = 0.35;
const EXILE: f32 = 0.65;
const DEATH: f32 = 0.9;
/// How long a beating slows someone's work, in months, and how much work they manage.
const BEATEN_MONTHS: u32 = 3;
pub const BEATEN_LABOUR: f32 = 0.7;
/// Chance of dying of a beating.
const BEATING_DEATH: f64 = 0.02;
/// Food owed for a stolen artifact that can't be given back.
const ARTIFACT_PRICE: f32 = 1.0;

#[derive(Clone, Copy, Debug)]
enum Loot {
    /// Food from the store a network head keeps.
    Food(f32),
    /// Grain from a farming household's own granary.
    Grain(f32),
    Goods(Artifact),
}

struct Theft {
    thief: SimId,
    victim: SimId,
    loot: Loot,
    /// Chance the victim notices, if nobody tells them.
    noticed: f32,
}

/// Those who are driven to it steal, and whoever is accused is judged.
pub fn crime_stage(world: &mut World) {
    if !world.cfg.crime {
        return;
    }
    let mut members: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive).collect();
    members.sort_unstable();
    for &id in &members {
        let s = world.sim_mut(id);
        s.infamy *= INFAMY_DECAY;
        s.defied *= DEFIED_DECAY;
    }
    let mut adults: Vec<SimId> = members.iter().copied().filter(|&id| world.sim(id).is_adult()).collect();
    adults.shuffle(&mut world.rng);
    let harshness = harshness_band(world);
    world.stats.adult_months[harshness] += adults.len() as u32;
    for &id in &adults {
        if !world.sim(id).alive {
            continue;
        }
        let Some((theft, chance)) = temptation(world, &adults, &members, id) else { continue };
        if world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            world.stats.thefts[harshness] += 1;
            steal(world, &members, &theft);
            aftermath(world, &adults, &theft);
        }
    }
    break_away(world);
}

/// The active tribe's place among mild (0), middling (1) and harsh (2) tribes.
fn harshness_band(world: &World) -> usize {
    ((world.tribe.customs[culture::HARSHNESS] * 3.0) as usize).min(2)
}

/// Whether people who know someone's record turn them away this time. Close
/// kin don't.
pub fn shuns(world: &mut World, who: SimId, offender: SimId) -> bool {
    let infamy = world.sim(offender).infamy;
    infamy > FORGOTTEN
        && !social::close_kin(world.sim(who), world.sim(offender))
        && world.rng.gen_bool(infamy.min(1.0) as f64)
}

/// A sim's dependent children in the tribe. `members` is sorted.
fn children<'a>(world: &'a World, members: &'a [SimId], id: SimId) -> impl Iterator<Item = SimId> + 'a {
    let kids = world.sim(id).children.iter().copied();
    kids.filter(|&c| world.sim(c).alive && world.sim(c).is_born() && !world.sim(c).is_adult())
        .filter(|c| members.binary_search(c).is_ok())
}

/// Food someone misses: for themself, and for their children as far as they
/// invest in them.
fn hunger(world: &World, members: &[SimId], id: SimId) -> f32 {
    let s = world.sim(id);
    let kids: f32 = children(world, members, id).map(|c| world.sim(c).starvation.max(0.0)).sum();
    s.starvation.max(0.0) + kids * s.t(Trait::ParentalInvestment) / 100.0
}

/// What ties someone to a victim: loyalty within one network, worn down by
/// grievance, or kinship.
fn bond(world: &World, thief: SimId, victim: SimId) -> f32 {
    let (t, v) = (world.sim(thief), world.sim(victim));
    let kin = if social::close_kin(t, v) { social::kin_bias(t) } else { 0.0 };
    let same_network = camp::leader_of(world, thief) == camp::leader_of(world, victim);
    let loyalty = if same_network { t.t(Trait::Loyalty) / 100.0 / (1.0 + t.grievance) } else { 0.0 };
    kin.max(loyalty)
}

/// The best theft open to someone among people they know, and the chance they
/// go through with it.
fn temptation(world: &mut World, adults: &[SimId], members: &[SimId], id: SimId) -> Option<(Theft, f32)> {
    let hunger = hunger(world, members, id);
    let s = world.sim(id);
    let greed = GREED * s.t(Trait::Ambition) / 100.0 * (1.0 - s.t(Trait::Generosity) / 100.0);
    let coveted: Vec<Artifact> =
        Artifact::ALL.into_iter().filter(|&a| tech::knows(s.knows, a.tech()) && !tech::has(&s.goods, a)).collect();
    if hunger <= 0.0 && (greed <= 0.0 || coveted.is_empty()) {
        return None;
    }
    let near: Vec<SimId> = adults.iter().copied().filter(|&x| camp::within_reach(world, id, x)).collect();
    let known = social::sample(&near, MARKS, &mut world.rng);
    let mut best: Option<(Theft, f32, f32)> = None;
    if hunger > 0.0 {
        // Food is in the keeping of network heads, the thief's own included,
        // and grain in that of the households that grew it.
        for x in std::iter::once(id).chain(known.iter().copied()) {
            let keeper = camp::leader_of(world, x);
            let k = world.sim(keeper);
            if keeper == id || !k.alive || !camp::within_reach(world, id, keeper) || members.binary_search(&keeper).is_err() || k.store < WORTHWHILE {
                continue;
            }
            let food = k.store.min(hunger).min(CARRY);
            let freedom = 1.0 - bond(world, id, keeper);
            let appeal = food * freedom;
            if best.as_ref().is_none_or(|b| appeal > b.1) {
                let noticed = (2.0 * food / k.store).min(1.0);
                best = Some((Theft { thief: id, victim: keeper, loot: Loot::Food(food), noticed }, appeal, freedom));
            }
        }
        for &x in known.iter().filter(|&&x| world.sim(x).alive) {
            let Some(farmer) = farm::grain_keeper(world, x) else { continue };
            let grain = world.sim(farmer).grain;
            if farm::same_household(world, farmer, id) || !camp::within_reach(world, id, farmer) || members.binary_search(&farmer).is_err() || grain < WORTHWHILE {
                continue;
            }
            let food = grain.min(hunger).min(CARRY);
            let freedom = 1.0 - bond(world, id, farmer);
            let appeal = food * freedom;
            if best.as_ref().is_none_or(|b| appeal > b.1) {
                let noticed = (2.0 * food / grain).min(1.0);
                best = Some((Theft { thief: id, victim: farmer, loot: Loot::Grain(food), noticed }, appeal, freedom));
            }
        }
    }
    let mut drive = hunger / (1.0 + hunger);
    if best.is_none() {
        drive = greed;
        for &x in known.iter().filter(|&&x| x != id && world.sim(x).alive) {
            let Some(&a) = coveted.iter().find(|&&a| tech::has(&world.sim(x).goods, a)) else { continue };
            let freedom = 1.0 - bond(world, id, x);
            if best.as_ref().is_none_or(|b| freedom > b.1) {
                best = Some((Theft { thief: id, victim: x, loot: Loot::Goods(a), noticed: 1.0 }, freedom, freedom));
            }
        }
    }
    let (theft, _, freedom) = best?;
    // The starving care less about what may happen to them.
    let fear = seen_chance(world) * world.tribe.customs[culture::HARSHNESS] / (1.0 + hunger);
    Some((theft, THEFT_RATE * drive * freedom * (1.0 - fear)))
}

fn seen_chance(world: &World) -> f32 {
    SEEN_BASE + SEEN_COHESION * world.tribe.cohesion
}

/// Stolen food is eaten at once, by the thief and then their children.
fn steal(world: &mut World, members: &[SimId], theft: &Theft) {
    world.sim_mut(theft.thief).thefts += 1;
    match theft.loot {
        Loot::Food(food) | Loot::Grain(food) => {
            if let Loot::Grain(_) = theft.loot {
                world.sim_mut(theft.victim).grain -= food;
                world.stats.grain_thefts += 1;
                world.stats.grain_stolen += food;
            } else {
                world.sim_mut(theft.victim).store -= food;
            }
            let mut left = food;
            let mouths: Vec<SimId> = std::iter::once(theft.thief).chain(children(world, members, theft.thief)).collect();
            for id in mouths {
                let sim = world.sim_mut(id);
                let eaten = sim.starvation.max(0.0).min(left);
                sim.starvation -= eaten;
                left -= eaten;
            }
            world.stats.food_thefts += 1;
            world.stats.food_stolen += food;
        }
        Loot::Goods(a) => {
            world.sim_mut(theft.victim).goods[a as usize] -= 1;
            world.sim_mut(theft.thief).goods[a as usize] += 1;
            world.stats.goods_thefts += 1;
        }
    }
}

/// A witness may name the thief. Otherwise a victim who misses something may
/// accuse whoever they suspect.
fn aftermath(world: &mut World, adults: &[SimId], theft: &Theft) {
    if world.rng.gen_bool(seen_chance(world).clamp(0.0, 1.0) as f64) {
        let others: Vec<SimId> =
            adults.iter().copied().filter(|&x| x != theft.thief && x != theft.victim && world.sim(x).alive && camp::within_reach(world, theft.thief, x)).collect();
        if let Some(&witness) = others.choose(&mut world.rng) {
            world.stats.thefts_seen += 1;
            if world.rng.gen_bool(hush_chance(world, witness, theft.thief).clamp(0.0, 1.0) as f64) {
                world.stats.thefts_hushed_up += 1;
            } else {
                return accuse(world, theft, theft.thief, TESTIMONY);
            }
        }
    }
    let victim = world.sim(theft.victim);
    let accuses = theft.noticed * ACCUSE_RATE * (1.5 - victim.t(Trait::Generosity) / 100.0);
    if world.rng.gen_bool(accuses.clamp(0.0, 1.0) as f64)
        && let Some(suspect) = suspect(world, adults, theft.victim)
    {
        accuse(world, theft, suspect, SUSPICION);
    }
}

/// Chance a witness keeps quiet: for a relative by kin preference, for a
/// patron by loyalty.
fn hush_chance(world: &World, witness: SimId, thief: SimId) -> f32 {
    let (w, t) = (world.sim(witness), world.sim(thief));
    let kin = if social::close_kin(w, t) { social::kin_bias(w) } else { 0.0 };
    let below = social::patrons_of(world, witness).any(|p| p == thief);
    kin.max(if below { w.t(Trait::Loyalty) / 100.0 } else { 0.0 })
}

/// Whom a victim suspects: the hungry and the infamous, and less readily
/// their own kin and people.
fn suspect(world: &mut World, adults: &[SimId], victim: SimId) -> Option<SimId> {
    let suspects: Vec<(SimId, f32)> = adults
        .iter()
        .copied()
        .filter(|&x| x != victim && world.sim(x).alive && camp::within_reach(world, victim, x))
        .map(|x| {
            let s = world.sim(x);
            (x, (SUSPECT_BASE + s.starvation.max(0.0) + s.infamy) * (1.0 - bond(world, victim, x)))
        })
        .collect();
    suspects.choose_weighted(&mut world.rng, |s| s.1).ok().map(|s| s.0)
}

/// Someone's boss, their boss's boss and so on, ending with the chief.
fn above(world: &World, id: SimId) -> Vec<SimId> {
    let mut chain: Vec<SimId> = social::patrons_of(world, id).take(world.tribe.members.len()).collect();
    if let Some(chief) = world.tribe.chief.filter(|&c| c != id && !chain.contains(&c)) {
        chain.push(chief);
    }
    chain
}

/// Who judges the accused: the nearest boss above them whom the victim answers
/// to as well, which may be the victim. Nobody judges a chief.
fn judge(world: &World, accused: SimId, victim: SimId) -> Option<SimId> {
    if world.tribe.chief == Some(accused) {
        return None;
    }
    let victims = above(world, victim);
    above(world, accused).into_iter().find(|&b| world.sim(b).alive && b != accused && (b == victim || victims.contains(&b)))
}

/// Chance a judge finds the accused guilty. A bad name counts against them.
/// Judges go easy on their kin and believe their kin's accusations; one who is
/// the victim is less fair the less generous they are.
fn conviction_chance(judge: &Sim, accused: &Sim, victim: &Sim, evidence: f32) -> f32 {
    let mut p = evidence + (1.0 - evidence) * RECORD * accused.infamy;
    if judge.id == victim.id {
        p += (1.0 - p) * (1.0 - judge.t(Trait::Generosity) / 100.0) * 0.5;
    } else if social::close_kin(judge, victim) {
        p += (1.0 - p) * social::kin_bias(judge) * 0.5;
    }
    if social::close_kin(judge, accused) {
        p *= 1.0 - social::kin_bias(judge);
    }
    p.clamp(0.0, 1.0)
}

fn accuse(world: &mut World, theft: &Theft, accused: SimId, evidence: f32) {
    world.stats.accusations += 1;
    world.stats.false_accusations += (accused != theft.thief) as u32;
    let Some(judge) = judge(world, accused, theft.victim) else {
        world.stats.without_judge += 1;
        // Nobody to judge: the victim takes back what they lost if they can.
        if following_strength(world, theft.victim) > following_strength(world, accused) {
            world.stats.taken_back += 1;
            repay(world, accused, theft);
            wronged(world, accused, theft);
        } else {
            world.sim_mut(theft.victim).grievance += INJUSTICE;
        }
        return;
    };
    if world.tribe.chief == Some(judge) {
        world.stats.judged_by_chief += 1;
    } else {
        world.stats.judged_by_patron += 1;
    }
    let p = conviction_chance(world.sim(judge), world.sim(accused), world.sim(theft.victim), evidence);
    if !world.rng.gen_bool(p as f64) {
        if judge != theft.victim {
            world.sim_mut(theft.victim).grievance += INJUSTICE;
        }
        return;
    }
    punish(world, theft, judge, accused);
}

/// Whether the head of the accused's camp sets aside a punishment ordered from
/// another camp and makes it stick. The judge may confront them, and a head who is
/// beaten submits; a judge who gives way or loses has been defied. A camp that
/// has set aside enough of the chief's word leaves the tribe.
fn set_aside(world: &mut World, judge: SimId, accused: SimId, severity: f32) -> bool {
    if !world.cfg.camps || !world.cfg.challenges || camp::same(world, judge, accused) {
        return false;
    }
    let theirs = camp_of(world, accused);
    let Some(head) = camp::head_of(world, &theirs).filter(|&h| h != judge) else { return false };
    let strength = |world: &World, camp: &[SimId]| {
        let adults = camp.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult());
        adults.map(|s| social::fighting_power(s, world.tribe.customs[culture::DIVISION])).sum::<f32>()
    };
    let (own, other) = (strength(world, &theirs), strength(world, &camp_of(world, judge)));
    let h = world.sim(head);
    let defies = DEFY
        * (1.0 - 0.5 * h.t(Trait::Loyalty) / 100.0)
        * (1.0 + 0.25 * camp::apart(world, judge, accused) as f32)
        * (own / other.max(1.0)).min(1.5)
        * (0.5 + h.grievance.min(1.0));
    if !world.rng.gen_bool(defies.clamp(0.0, 1.0) as f64) {
        return false;
    }
    world.stats.judgments_defied += 1;
    let nerve = world.sim(judge).t(Trait::Ambition) as f64 / 100.0;
    if world.rng.gen_bool(nerve) && politics::confront(world, judge, head) {
        world.stats.defiance_crushed += 1;
        return false;
    }
    if !world.sim(head).alive {
        return false;
    }
    world.sim_mut(head).defied += severity.max(0.1);
    if world.tribe.chief == Some(judge) && world.sim(head).defied >= BREAKING {
        world.tribe.breakaway.push(head);
    }
    true
}

/// The living members who camp with someone.
fn camp_of(world: &World, id: SimId) -> Vec<SimId> {
    let members = world.tribe.members.iter().copied();
    members.filter(|&m| world.sim(m).alive && world.sim(m).is_born() && camp::same(world, id, m)).collect()
}

/// Camps the chief could not make obey go their own way, as new tribes.
fn break_away(world: &mut World) {
    for head in std::mem::take(&mut world.tribe.breakaway) {
        let camp = camp_of(world, head);
        if !world.sim(head).alive || world.tribe.chief.is_none_or(|c| camp.contains(&c)) {
            continue;
        }
        // The head first, and whoever else there answers to nobody in the camp.
        let mut leaders: Vec<SimId> = camp.iter().copied().filter(|&id| world.sim(id).is_adult() && camp::leader_of(world, id) == id).collect();
        leaders.sort_by_key(|&id| (id != head, id));
        let f = social::Factions::build(world);
        let leaders: Vec<usize> = leaders.iter().filter_map(|&id| f.pos_of(id)).collect();
        let (leave, stay) = social::split_adult_counts(world, &f, &leaders);
        if leave >= MIN_BAND && stay >= MIN_BAND {
            social::split(world, &f, &leaders);
            world.stats.camps_left += 1;
            world.sim_mut(head).defied = 0.0;
        }
        f.release(world);
    }
}

/// Someone punished for what they didn't do holds it against their boss.
fn wronged(world: &mut World, accused: SimId, theft: &Theft) {
    if accused != theft.thief {
        world.sim_mut(accused).grievance += INJUSTICE;
    }
}

/// Carry out a sentence. It follows the tribe's custom, harder on people with
/// a record and softer on the judge's kin.
fn punish(world: &mut World, theft: &Theft, judge: SimId, accused: SimId) {
    world.stats.convictions += 1;
    world.stats.wrongful_convictions += (accused != theft.thief) as u32;
    let (j, a) = (world.sim(judge), world.sim(accused));
    let kin = if social::close_kin(j, a) { social::kin_bias(j) } else { 0.0 };
    let custom = world.tribe.customs[culture::HARSHNESS] * (1.0 - 0.5 * kin) + RECORD_SEVERITY * a.infamy;
    let severity = custom + world.rng.gen_range(-LEEWAY..=LEEWAY);
    repay(world, accused, theft);
    let month = world.month;
    let s = world.sim_mut(accused);
    s.convictions += 1;
    s.infamy += DISGRACE * (1.0 - s.infamy);
    wronged(world, accused, theft);
    // What was taken goes back either way; a punishment can be set aside.
    if severity >= BEATING && set_aside(world, judge, accused, severity) {
        return;
    }
    if severity >= DEATH {
        world.stats.executions += 1;
        world.stats.wrongful_executions += (accused != theft.thief) as u32;
        for k in social::kin_of(world, accused).into_iter().filter(|k| world.tribe.members.contains(k)).collect::<Vec<_>>() {
            let s = world.sim_mut(k);
            s.grievance += INJUSTICE * social::kin_bias(s);
        }
        let context = if accused != theft.thief {
            "after a wrongful conviction for theft".to_string()
        } else {
            "after conviction for theft".to_string()
        };
        world.kill_by(accused, DeathCause::Punishment, Some(judge), Some(context));
    } else if severity >= EXILE && !world.sim(accused).is_bound(month) {
        if world.tribe.chief == Some(judge) {
            world.stats.exiled += 1;
            world.exiles.push((accused, world.tribe.id));
        } else {
            world.stats.cast_out += 1;
            social::change_patron(world, accused, None);
        }
    } else if severity >= BEATING {
        world.stats.beatings += 1;
        world.sim_mut(accused).beaten_until = month + 1 + BEATEN_MONTHS;
        if world.rng.gen_bool(BEATING_DEATH) {
            let context = if accused != theft.thief {
                "after a wrongful beating for theft".to_string()
            } else {
                "after being beaten for theft".to_string()
            };
            world.kill_by(accused, DeathCause::Punishment, Some(judge), Some(context));
        }
    }
}

/// Give back a stolen artifact, or its worth in food. The convict's network
/// pays from its store and they owe it, then they pay from their own grain and
/// reserves. What they can't pay is lost. Food goes back where it came from:
/// the store of the victim's network, or for grain, their own granary, even
/// when both belong to the same network.
fn repay(world: &mut World, accused: SimId, theft: &Theft) {
    let mut owed = match theft.loot {
        Loot::Food(food) | Loot::Grain(food) => food,
        Loot::Goods(a) if tech::has(&world.sim(accused).goods, a) => {
            world.sim_mut(accused).goods[a as usize] -= 1;
            world.sim_mut(theft.victim).goods[a as usize] += 1;
            return;
        }
        Loot::Goods(_) => ARTIFACT_PRICE,
    };
    let to_granary = matches!(theft.loot, Loot::Grain(_));
    let payer = camp::leader_of(world, accused);
    let payee = if to_granary { theft.victim } else { camp::leader_of(world, theft.victim) };
    let pay = |world: &mut World, paid: f32| {
        let s = world.sim_mut(payee);
        *if to_granary { &mut s.grain } else { &mut s.store } += paid;
        world.stats.restitution += paid;
    };
    if payer != payee {
        let paid = owed.min(world.sim(payer).store);
        world.sim_mut(payer).store -= paid;
        pay(world, paid);
        owed -= paid;
        if payer != accused {
            world.sim_mut(accused).debt += paid;
        }
        repay_oneself(world, accused, owed, pay);
    } else if to_granary && accused != payee {
        // The network's store is the victim's own: it can't pay them back, so
        // the convict owes it what they can't pay themselves.
        owed -= repay_oneself(world, accused, owed, pay);
        world.sim_mut(accused).debt += owed;
    } else if accused != payee {
        world.sim_mut(accused).debt += owed;
    }
}

/// Pay from someone's household's grain, then from their own reserves. Returns
/// how much they managed.
fn repay_oneself(world: &mut World, accused: SimId, owed: f32, pay: impl Fn(&mut World, f32)) -> f32 {
    let mut left = owed;
    if let Some(farmer) = farm::grain_keeper(world, accused) {
        let s = world.sim_mut(farmer);
        let paid = left.min(s.grain);
        s.grain -= paid;
        left -= paid;
        pay(world, paid);
    }
    let s = world.sim_mut(accused);
    let paid = left.min((-s.starvation).max(0.0));
    s.starvation += paid;
    pay(world, paid);
    owed - left + paid
}

/// Fighting strength of everyone in someone's network.
fn following_strength(world: &World, id: SimId) -> f32 {
    let leader = camp::leader_of(world, id);
    let division = world.tribe.customs[culture::DIVISION];
    let members = world.tribe.members.iter().copied();
    members
        .filter(|&m| world.sim(m).alive && world.sim(m).is_adult() && camp::leader_of(world, m) == leader)
        .map(|m| social::fighting_power(world.sim(m), division))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::politics::ElectionMethod;
    use crate::sim::Sex;
    use crate::world::Config;

    /// Six unrelated, content adults, each their own head, with an average
    /// person's middling traits.
    fn world() -> (World, Vec<SimId>) {
        world_of(6)
    }

    fn world_of(people: u32) -> (World, Vec<SimId>) {
        let cfg = Config {
            capacity: 300.0,
            grid: 4,
            founding_tribes: 1,
            starting_population: people,
            years: 0,
            election: ElectionMethod::Tournament,
            forced_policy: None,
            challenges: false,
            crime: true,
            mutation_rate: 0.01,
            spoilage: 0.0,
            farming: true,
            depletion: false,
            camps: false,
            restraint: false,
            war_prep: false,
        };
        let mut w = World::new(cfg, 3);
        w.activate(0);
        // Men and women fight alike, so everyone is as strong as the next.
        w.tribe.customs[culture::DIVISION] = 0.0;
        let m = w.tribe.members.clone();
        for &id in &m {
            for t in Trait::ALL {
                w.sim_mut(id).traits.set(t, 50.0);
            }
        }
        (w, m)
    }

    fn food_theft(thief: SimId, victim: SimId, food: f32) -> Theft {
        Theft { thief, victim, loot: Loot::Food(food), noticed: 1.0 }
    }

    /// Share of 2,000 months in which `m[0]` would steal, on average.
    fn chance(w: &mut World, m: &[SimId]) -> f32 {
        (0..2000).map(|_| temptation(w, m, m, m[0]).map_or(0.0, |t| t.1)).sum::<f32>() / 2000.0
    }

    #[test]
    fn a_camp_that_sets_aside_enough_of_the_chiefs_word_leaves() {
        let (mut w, m) = world_of(12);
        (w.cfg.camps, w.cfg.challenges) = (true, true);
        let (near, far) = m.split_at(m.len() / 2);
        let (chief, head) = (near[0], far[0]);
        for &id in &m {
            let s = w.sim_mut(id);
            (s.partner, s.patron, s.age, s.camp) = (None, Some(chief), 300, 0);
        }
        w.sim_mut(chief).patron = None;
        w.tribe.chief = Some(chief);
        for &id in far {
            (w.sim_mut(id).camp, w.sim_mut(id).patron) = (1, Some(head));
        }
        w.sim_mut(head).patron = Some(chief);
        // A chief with no stomach for a fight, and a head with a long memory.
        w.sim_mut(chief).traits.set(crate::genes::Trait::Ambition, 0.0);
        w.sim_mut(head).traits.set(crate::genes::Trait::Loyalty, 0.0);
        w.sim_mut(head).grievance = 1.0;
        let small = |w: &mut World| {
            while !set_aside(w, chief, far[1], 0.2) {}
        };
        small(&mut w);
        break_away(&mut w);
        assert!(w.new_tribes.is_empty(), "one small matter is not enough");
        assert!(!set_aside(&mut w, chief, near[1], 1.0), "nobody defies the chief to their face");
        for _ in 0..9 {
            small(&mut w);
        }
        break_away(&mut w);
        assert_eq!(w.stats.camps_left, 1);
        let gone = &w.new_tribes[0].members;
        assert!(far.iter().all(|id| gone.contains(id)) && !gone.contains(&chief));
    }

    #[test]
    fn hunger_drives_theft_and_loyalty_and_fear_hold_it_back() {
        let (mut w, m) = world();
        w.sim_mut(m[1]).store = 10.0;
        w.tribe.customs[culture::HARSHNESS] = 0.0;
        assert_eq!(chance(&mut w, &m), 0.0, "the fed don't steal food");
        w.sim_mut(m[0]).starvation = 1.0;
        let free = chance(&mut w, &m);
        assert!(free > 0.0);
        w.tribe.customs[culture::HARSHNESS] = 1.0;
        let afraid = chance(&mut w, &m);
        assert!(afraid < free);
        w.sim_mut(m[0]).starvation = 2.0;
        assert!(chance(&mut w, &m) > afraid);
        // A loyal client doesn't rob their patron, unless aggrieved.
        w.sim_mut(m[0]).patron = Some(m[1]);
        w.sim_mut(m[0]).traits.set(Trait::Loyalty, 100.0);
        assert_eq!(chance(&mut w, &m), 0.0);
        w.sim_mut(m[0]).grievance = 1.0;
        assert!(chance(&mut w, &m) > 0.0);
    }

    #[test]
    fn stolen_food_feeds_the_thief_then_their_children() {
        let (mut w, m) = world();
        let genome = w.sim(m[0]).genome.clone();
        let child = w.add_sim(genome, Some(m[0]), None, 60);
        w.tribe.members.push(child);
        w.sim_mut(m[0]).children.push(child);
        w.sim_mut(m[0]).starvation = 0.5;
        w.sim_mut(child).starvation = 1.0;
        w.sim_mut(m[1]).store = 5.0;
        let mut members = w.tribe.members.clone();
        members.sort_unstable();
        assert!((hunger(&w, &members, m[0]) - 1.0).abs() < 1e-6, "half the child's hunger, by parental investment");
        steal(&mut w, &members, &food_theft(m[0], m[1], 1.0));
        assert!((w.sim(m[1]).store - 4.0).abs() < 1e-6);
        assert!(w.sim(m[0]).starvation.abs() < 1e-6);
        assert!((w.sim(child).starvation - 0.5).abs() < 1e-6);
    }

    #[test]
    fn the_nearest_shared_boss_judges() {
        let (mut w, m) = world();
        assert_eq!(judge(&w, m[2], m[3]), None, "nobody above them");
        w.sim_mut(m[2]).patron = Some(m[1]);
        w.sim_mut(m[3]).patron = Some(m[1]);
        assert_eq!(judge(&w, m[2], m[3]), Some(m[1]));
        assert_eq!(judge(&w, m[2], m[1]), Some(m[1]), "a robbed patron judges their client");
        assert_eq!(judge(&w, m[1], m[2]), None, "a patron who robs a client answers to no one");
        w.tribe.chief = Some(m[0]);
        assert_eq!(judge(&w, m[1], m[2]), Some(m[0]), "until there is a chief");
        assert_eq!(judge(&w, m[2], m[4]), Some(m[0]));
        assert_eq!(judge(&w, m[0], m[4]), None, "who answers to no one");
    }

    #[test]
    fn a_judge_favours_kin() {
        let (mut w, m) = world();
        let fair = conviction_chance(w.sim(m[0]), w.sim(m[1]), w.sim(m[2]), TESTIMONY);
        assert!((fair - TESTIMONY).abs() < 1e-6);
        w.sim_mut(m[1]).mother = Some(m[0]);
        assert!(conviction_chance(w.sim(m[0]), w.sim(m[1]), w.sim(m[2]), TESTIMONY) < fair);
        assert!(conviction_chance(w.sim(m[0]), w.sim(m[2]), w.sim(m[1]), TESTIMONY) > fair);
    }

    #[test]
    fn harshness_decides_the_sentence() {
        for (harshness, beaten, dead) in [(0.0, false, false), (0.6 - 0.05, true, false), (1.2, false, true)] {
            let (mut w, m) = world();
            w.tribe.chief = Some(m[0]);
            w.tribe.customs[culture::HARSHNESS] = harshness;
            w.sim_mut(m[1]).starvation = -1.0;
            let mut seen = (false, false);
            for _ in 0..40 {
                let s = w.sim_mut(m[1]);
                (s.infamy, s.beaten_until) = (0.0, 0);
                punish(&mut w, &food_theft(m[1], m[2], 0.5), m[0], m[1]);
                seen.0 |= w.sim(m[1]).beaten_until > 0;
                seen.1 |= !w.sim(m[1]).alive;
                if seen.1 {
                    break;
                }
            }
            assert_eq!(seen.1 && !seen.0, dead, "harshness {harshness}");
            assert_eq!(seen.0, beaten, "harshness {harshness}");
            assert!(w.sim(m[2]).store > 0.0, "the victim is paid back from the thief's reserves");
        }
    }

    #[test]
    fn the_innocent_are_sometimes_accused_and_resent_it() {
        let (mut w, m) = world();
        w.tribe.chief = Some(m[0]);
        w.tribe.customs[culture::HARSHNESS] = 0.0;
        w.tribe.cohesion = 0.0;
        // The hungry thief has a hungrier neighbour.
        w.sim_mut(m[2]).starvation = 2.0;
        for _ in 0..200 {
            aftermath(&mut w, &m, &food_theft(m[1], m[3], 1.0));
        }
        let s = &w.stats;
        assert!(s.wrongful_convictions > 0 && s.convictions > s.wrongful_convictions);
        assert!(w.sim(m[2]).convictions > 0 && w.sim(m[2]).infamy > 0.0);
        assert!(w.sim(m[2]).grievance > 0.0);
        assert_eq!(w.sim(m[1]).grievance, 0.0, "the guilty have nothing to resent");
    }

    #[test]
    fn without_a_judge_the_stronger_side_takes_it_back() {
        let (mut w, m) = world();
        w.sim_mut(m[1]).store = 3.0;
        accuse(&mut w, &food_theft(m[1], m[2], 1.0), m[1], TESTIMONY);
        let evenly_matched = w.stats.taken_back;
        assert_eq!(evenly_matched, 0);
        assert!(w.sim(m[2]).grievance > 0.0);
        w.sim_mut(m[3]).patron = Some(m[2]);
        accuse(&mut w, &food_theft(m[1], m[2], 1.0), m[1], TESTIMONY);
        assert_eq!(w.stats.taken_back, 1);
        assert!((w.sim(m[1]).store - 2.0).abs() < 1e-6);
        assert!((w.sim(m[2]).store - 1.0).abs() < 1e-6);
    }

    #[test]
    fn hungry_thieves_take_grain_from_the_farmer_who_grew_it() {
        let (mut w, m) = world();
        // m1 farms under m2, whose store holds less.
        w.sim_mut(m[1]).patron = Some(m[2]);
        w.sim_mut(m[1]).grain = 10.0;
        w.sim_mut(m[2]).store = 0.5;
        w.sim_mut(m[0]).starvation = 3.0;
        let mut members = m.clone();
        members.sort_unstable();
        let theft = (0..50).find_map(|_| temptation(&mut w, &[m[1], m[2]], &members, m[0])).expect("tempted").0;
        assert!(matches!(theft.loot, Loot::Grain(food) if food == CARRY), "the fuller granary, as much as they can carry");
        assert_eq!(theft.victim, m[1], "the farmer loses it, not their patron");
        steal(&mut w, &members, &theft);
        assert!((w.sim(m[1]).grain - (10.0 - CARRY)).abs() < 1e-5);
        assert_eq!((w.sim(m[2]).store, w.stats.grain_thefts), (0.5, 1));
        assert_eq!(judge(&w, m[0], m[1]), None);
        w.sim_mut(m[0]).patron = Some(m[2]);
        assert_eq!(judge(&w, m[0], m[1]), Some(m[2]), "their shared patron judges");
        // A household doesn't rob itself.
        w.sim_mut(m[1]).sex = Sex::Male;
        w.sim_mut(m[3]).sex = Sex::Female;
        crate::marriage::marry(&mut w, m[1], m[3]);
        w.sim_mut(m[2]).store = 0.0;
        w.sim_mut(m[3]).starvation = 3.0;
        assert!((0..50).all(|_| temptation(&mut w, &[m[1], m[2]], &members, m[3]).is_none()));
    }

    #[test]
    fn stolen_grain_is_paid_back_into_the_granary() {
        let theft = |m: &[SimId]| Theft { thief: m[1], victim: m[2], loot: Loot::Grain(2.0), noticed: 1.0 };
        // Thief and farmer share a patron, whose store pays; the thief owes it.
        let (mut w, m) = world();
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[0]);
        w.sim_mut(m[0]).store = 5.0;
        repay(&mut w, m[1], &theft(&m));
        assert_eq!((w.sim(m[2]).grain, w.sim(m[0]).store, w.sim(m[1]).debt), (2.0, 3.0, 2.0));
        // The farmer is the thief's patron: their own store can't repay them.
        let (mut w, m) = world();
        w.sim_mut(m[1]).patron = Some(m[2]);
        w.sim_mut(m[2]).store = 5.0;
        w.sim_mut(m[1]).grain = 0.5;
        w.sim_mut(m[1]).starvation = -0.5;
        repay(&mut w, m[1], &theft(&m));
        assert_eq!((w.sim(m[2]).grain, w.sim(m[2]).store, w.sim(m[1]).debt), (1.0, 5.0, 1.0));
        assert_eq!((w.sim(m[1]).grain, w.sim(m[1]).starvation), (0.0, 0.0));
        // A head pays another network's farmer from their store, then their grain.
        let (mut w, m) = world();
        w.sim_mut(m[1]).store = 1.5;
        w.sim_mut(m[1]).grain = 5.0;
        repay(&mut w, m[1], &theft(&m));
        assert_eq!((w.sim(m[2]).grain, w.sim(m[1]).store, w.sim(m[1]).grain), (2.0, 0.0, 4.5));
    }

    #[test]
    fn being_thrown_out_of_a_network_costs_no_fields_or_grain() {
        let (mut w, m) = world();
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[0]);
        w.tribe.customs[culture::HARSHNESS] = 0.77;
        let cell = w.tribe.cells[0];
        w.sim_mut(m[1]).fields = vec![farm::Field { cell, plots: 2, sown: None, growth: 0.0, seed: 1.0, density: 1.0 }];
        w.sim_mut(m[1]).grain = 3.0;
        while w.stats.cast_out == 0 {
            w.sim_mut(m[1]).infamy = 0.0;
            punish(&mut w, &food_theft(m[1], m[2], 0.0), m[0], m[1]);
        }
        let s = w.sim(m[1]);
        assert_eq!((s.patron, s.fields.len(), s.grain), (None, 1, 3.0));
    }
}
