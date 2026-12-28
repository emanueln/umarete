//! Avengers: kin who go together, once a feud has cost too many who went alone.
//!
//! Whoever is after someone over blood goes for them openly, and mostly alone (see
//! `violence`). That is held in honour, and it is how a feud begins. But when several
//! have gone for the same person, or the same family, and never came back, the next
//! one thinks again. The proud, the old and the highborn take longer to.
//!
//! From then on they call the kin together: everybody who mourns the same dead, cousins,
//! clients, friends and warband fellows. They reckon up who they can see would stand by
//! the other side, kin, guards and sworn men, and go only if enough of them turn up. If
//! not, they ask a judge to end it, or the other side for blood money, or pay somebody
//! to see to it in the dark. If there is nothing for it they wait, and it weighs on them
//! less with every month they do.
//!
//! The other side knows by then that they are hunted. When an armed party shows up, more
//! turn out than could be seen: cousins, friends, their own people in the feud and their
//! clients, and the whole camp if the party came from outside it. Each side puts its
//! strongest in front.
//!
//! Everything here draws from `World::feud_rng`, but for trials and murders.

use crate::camp;
use crate::civic;
use crate::combat;
use crate::crime;
use crate::crews;
use crate::culture;
use crate::genes::Trait;
use crate::guards;
use crate::maths;
use crate::murder;
use crate::politics;
use crate::sim::{SimId, ages};
use crate::social;
use crate::specialists;
use crate::violence::{self, Cause, FeudEnd, Grudge};
use crate::warbands;
use crate::world::{ChronicleKind, World, person};
use rand::Rng;

/// How many have to fall, going alone, before the humblest think again, and how many
/// more before the proudest, the highborn and the old do.
const ALONE: f32 = 1.0;
const PROUD: f32 = 3.0;
const HIGHBORN: f32 = 1.0;
const OLD: f32 = 1.0;
/// Least odds the timid go at, and how much less the proud ask for.
const NERVE: f32 = 1.1;
const DARING: f32 = 0.6;
/// Most who go together, or stand by someone.
const MOST: usize = 24;
/// Less strength than this, about a quarter of a grown man's, is no use to anybody.
const USEFUL: f32 = 40.0;
/// How far people come for the dead they mourn themselves, next to how much it weighs on
/// them; how far cousins do, next to closer kin; and clients, friends and sworn fellows,
/// next to how loyal they are.
const MOURNS: f32 = 1.2;
const COUSIN: f32 = 0.6;
const CLIENT: f32 = 0.5;
const FRIEND: f32 = 0.4;
const SWORN: f32 = 0.7;
/// How readily those of the same camp turn out when a party comes from outside it, next
/// to how loyal they are.
const NEIGHBOUR: f32 = 0.2;
/// Chance that a guard is there, and how much less often those are who live in another camp.
const ON_GUARD: f32 = 0.9;
const ELSEWHERE: f32 = 0.5;
/// Chance that the one they came for is killed if they win; that each of the others is, on
/// either side, next to how strong those against them are; and how much more those who lose.
const KILL: f64 = 0.75;
const BLOODY: f32 = 0.2;
const ROUTED: f32 = 2.0;
/// Chance that a judge both sides answer to ends it when asked, in a tribe that holds
/// together fully, and that a generous family pays when asked. Most of a store it takes.
const APPEAL: f32 = 0.4;
const ASKED: f32 = 0.3;
const MOST_PAID: f32 = 0.5;
/// Chance that somebody who could pay for a murder does.
const HIRES: f32 = 0.3;
/// How much of a grudge is left each time someone finds there is nothing for it but to wait.
const RESIGNED: f32 = 0.8;

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Those who fell going for someone alone, or with the few who go along with
    /// anybody, and those who fell in a party.
    pub fell_alone: u32,
    pub fell_together: u32,
    /// Parties that went, those that won, everybody who went in them and the largest.
    pub parties: u32,
    pub won: u32,
    pub people: u32,
    pub largest: u32,
    /// Everybody who stood against them, those they came for included, and the most at once.
    pub stood: u32,
    pub most_stood: u32,
    /// Those they came for who were killed, and others who fell beside them.
    pub killed: u32,
    pub beside: u32,
    /// Times someone had too few to go, and what they did about it: had a judge end it, took
    /// blood money, paid for a murder or waited.
    pub too_few: u32,
    pub judged: u32,
    pub paid: u32,
    pub hired: u32,
    pub waited: u32,
}

/// Someone who went for `target` over blood, on side `s` of a feud, never came back.
pub(crate) fn fell(world: &mut World, (f, s): (usize, usize), killer: SimId) {
    world.feuds[f].fell[s] += 1;
    *world.felled.entry(killer).or_default() += 1;
}

/// How many have to fall before someone thinks again.
fn patience(world: &World, id: SimId) -> f32 {
    let s = world.sim(id);
    ALONE + PROUD * pride(world, id) + HIGHBORN * s.rank.clamp(0.0, 1.0) + if s.age >= ages::SENESCENCE { OLD } else { 0.0 }
}

/// How proud someone is, and how much they hold to what was always done, 0 to 1.
fn pride(world: &World, id: SimId) -> f32 {
    let s = world.sim(id);
    (s.t(Trait::Ambition) + s.t(Trait::Tradition)) / 200.0
}

/// Whether someone with a score to settle with `target` knows better by now than to go alone.
pub(crate) fn thinks_again(world: &World, id: SimId, target: SimId, grudge: &Grudge) -> bool {
    if !world.cfg.feud_parties || !violence::over_blood(grudge) {
        return false;
    }
    let ours = grudge.feud.filter(|&(f, _)| world.feuds[f].ended.is_none()).map_or(0, |(f, s)| world.feuds[f].fell[s]);
    let theirs = world.felled.get(&target).copied().unwrap_or(0);
    ours.max(theirs) as f32 >= patience(world, id)
}

/// How a people lives: how far work is split by sex, and how readily they turn out for each other.
#[derive(Clone, Copy)]
struct Ways {
    division: f32,
    solidarity: f32,
}

fn ways(world: &World, id: SimId) -> Ways {
    let home = world.sim(id).tribe;
    let t = std::iter::once(&*world.tribe).chain(&world.tribes).find(|t| t.id == home).unwrap_or(&world.tribe);
    Ways { division: t.customs[culture::DIVISION], solidarity: 0.5 + t.cohesion }
}

/// Whether two are cousins, or one is a brother or sister of the other's mother or father.
fn cousins(world: &World, a: SimId, b: SimId) -> bool {
    let parents = |x: SimId| [world.sim(x).mother, world.sim(x).father].into_iter().flatten();
    let siblings = |x: SimId, y: SimId| x != y && world.sim(x).mother.is_some() && world.sim(x).mother == world.sim(y).mother;
    parents(a).any(|p| siblings(p, b) || parents(b).any(|q| p == q || siblings(p, q))) || parents(b).any(|q| siblings(q, a))
}

/// Chance that someone stands by another in a fight, for what is between the two of them.
fn stands_by(world: &World, x: SimId, by: SimId, w: Ways) -> f32 {
    let (s, l) = (world.sim(x), world.sim(by));
    let loyal = s.t(Trait::Loyalty) / 100.0 * w.solidarity;
    let mut chance: f32 = 0.0;
    if social::close_kin(s, l) {
        chance = loyal * (0.25 + 0.75 * social::kin_bias(s));
    }
    if s.patron == Some(by) {
        chance = chance.max(CLIENT * loyal);
    }
    if warbands::comrades(world, x, by) || crews::mates(world, x, by) {
        chance = chance.max(SWORN * loyal);
    }
    if s.retainer_of == Some(by) && specialists::is_fighter(s) {
        chance = chance.max(ON_GUARD);
    }
    chance
}

/// Those who might come along on one side, with the chance that each does.
type Side = Vec<(SimId, f32)>;

/// Whoever could fight beside `leader`, and has nothing to do with whom they are up against.
fn able(world: &World, leader: SimId, foe: SimId, from: &[SimId], w: Ways) -> Vec<SimId> {
    let could = |x: SimId| {
        let s = world.sim(x);
        x != leader
            && x != foe
            && s.alive
            && !s.sits_out
            && !s.is_bound(world.month)
            && camp::within_reach(world, leader, x)
            && !social::close_kin(s, world.sim(foe))
            && social::fighting_power(world, s, w.division) >= USEFUL
    };
    from.iter().copied().filter(|&x| could(x)).collect()
}

/// The likeliest to come, in order.
fn likeliest(mut side: Side) -> Side {
    side.retain(|x| x.1 > 0.0);
    side.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    side.truncate(MOST);
    side
}

/// How much the blood of one side of a feud, or a death at `against`'s hands, weighs on someone.
fn weighs(world: &World, x: SimId, against: Option<SimId>, side: Option<(usize, usize)>) -> f32 {
    let same = |g: &&Grudge| violence::over_blood(g) && (against == Some(g.against) || g.feud.is_some() && g.feud == side);
    world.sim(x).grudges.iter().filter(same).map(|g| g.weight).fold(0.0, f32::max)
}

/// Those someone could call on to go for `target`.
fn callable(world: &World, id: SimId, target: SimId, grudge: &Grudge, from: &[SimId], w: Ways) -> Side {
    // How much it weighs on someone themselves.
    let mourns = |x: SimId| weighs(world, x, Some(grudge.against), grudge.feud);
    let comes = |x: SimId| {
        let s = world.sim(x);
        let loyal = s.t(Trait::Loyalty) / 100.0 * w.solidarity;
        let mut chance = stands_by(world, x, id, w).max(MOURNS * mourns(x));
        if cousins(world, x, id) {
            chance = chance.max(COUSIN * loyal * (0.25 + 0.75 * social::kin_bias(s)));
        }
        if s.gift_partners.iter().any(|g| g.partner == id) {
            chance = chance.max(FRIEND * loyal);
        }
        // The dead's own people follow one of those who mourn them by now.
        if s.patron.is_some_and(|p| p != target && world.sim(p).alive && mourns(p) > 0.0) {
            chance = chance.max(CLIENT * loyal);
        }
        (x, (chance * (1.0 - crime::bond(world, x, target))).min(1.0))
    };
    likeliest(able(world, id, target, from, w).into_iter().filter(|&x| !crate::living::is(world, x)).map(comes).collect())
}

/// Those who can be seen to stand by someone when avengers come for them.
fn guarded(world: &World, target: SimId, id: SimId, from: &[SimId], w: Ways) -> Side {
    let stands = |x: SimId| {
        let near = if camp::same(world, x, target) { 1.0 } else { ELSEWHERE };
        (x, (near * stands_by(world, x, target, w)).min(1.0))
    };
    likeliest(able(world, target, id, from, w).into_iter().map(stands).collect())
}

/// Those who do turn out when the avengers `party` comes for `target`: whoever could be seen
/// to stand by them, and, once blood has made them wary, whoever the alarm brings.
fn rallied(world: &World, target: SimId, party: &[SimId], grudge: &Grudge, from: &[SimId], w: Ways) -> Side {
    let id = party[0];
    let feud = grudge.feud.filter(|&(f, _)| world.feuds[f].ended.is_none());
    let wary = feud.is_some() || world.felled.contains_key(&target);
    // Their own side of the feud, and whether the party is from outside the camp.
    let theirs = feud.map(|(f, s)| (f, 1 - s));
    let outside = !camp::same(world, id, target);
    let mourns = |x: SimId| weighs(world, x, None, theirs);
    let comes = |x: SimId| {
        let s = world.sim(x);
        let near = if camp::same(world, x, target) { 1.0 } else { ELSEWHERE };
        let mut chance = stands_by(world, x, target, w);
        if wary {
            let loyal = s.t(Trait::Loyalty) / 100.0 * w.solidarity;
            let mut alarm = MOURNS * mourns(x);
            if cousins(world, x, target) {
                alarm = alarm.max(COUSIN * loyal * (0.25 + 0.75 * social::kin_bias(s)));
            }
            if s.gift_partners.iter().any(|g| g.partner == target) {
                alarm = alarm.max(FRIEND * loyal);
            }
            if s.patron.is_some_and(|p| p != id && world.sim(p).alive && mourns(p) > 0.0) {
                alarm = alarm.max(CLIENT * loyal);
            }
            if outside && camp::same(world, x, target) {
                alarm = alarm.max(NEIGHBOUR * loyal);
            }
            chance = chance.max(alarm * (1.0 - crime::bond(world, x, id)));
        }
        (x, (near * chance).min(1.0))
    };
    // Nobody stands against their own kin, or against those they mourn with.
    let torn = |x: SimId| {
        party.iter().any(|&p| p == x || social::close_kin(world.sim(x), world.sim(p)))
            || weighs(world, x, Some(target), grudge.feud) > 0.0
    };
    likeliest(able(world, target, id, from, w).into_iter().filter(|&x| !torn(x)).map(comes).collect())
}

fn power(world: &World, x: SimId, w: Ways) -> f32 {
    social::fighting_power(world, world.sim(x), w.division)
}

/// What a leader and those who may come can be expected to bring.
fn expected(world: &World, leader: SimId, side: &Side, w: Ways) -> f32 {
    world.sim(leader).combat_power(world) + side.iter().map(|&(x, p)| p * power(world, x, w)).sum::<f32>()
}

fn turn_up(world: &mut World, side: &Side) -> Vec<SimId> {
    side.iter().filter(|x| world.feud_rng.gen_bool(x.1.clamp(0.0, 1.0) as f64)).map(|x| x.0).collect()
}

/// Someone who won't go for `target` alone any more calls their people together. Whether
/// anybody went, and a fight came of it. `ours` and `theirs` are the grown-ups of either's tribe.
pub(crate) fn call(world: &mut World, id: SimId, target: SimId, grudge: Grudge, ours: &[SimId], theirs: &[SimId], home: bool) -> bool {
    let (w, v) = (ways(world, id), ways(world, target));
    let (posse, guard) = (callable(world, id, target, &grudge, ours, w), guarded(world, target, id, theirs, v));
    let against = expected(world, target, &guard, v).max(1.0);
    let least = NERVE - DARING * pride(world, id);
    if expected(world, id, &posse, w) >= least * against {
        let with = turn_up(world, &posse);
        // They look round at who came.
        let all = world.sim(id).combat_power(world) + with.iter().map(|&x| power(world, x, w)).sum::<f32>();
        if !with.is_empty() && all >= least * against {
            let party: Vec<SimId> = std::iter::once(id).chain(with.iter().copied()).collect();
            let beside = turn_up(world, &rallied(world, target, &party, &grudge, theirs, v));
            fight(world, (id, target, grudge), (&party, w), (&beside, v), ours, home);
            return true;
        }
    }
    bide(world, id, target, grudge, ours, home);
    false
}

/// A party goes for `target`, and whoever stands by them.
fn fight(world: &mut World, (id, target, grudge): (SimId, SimId, Grudge), (party, w): (&[SimId], Ways), (beside, v): (&[SimId], Ways), adults: &[SimId], home: bool) {
    let (f, s) = violence::take_up(world, id, target, grudge);
    for &x in party {
        world.sim_mut(x).attacks += 1;
    }
    // The strongest of each side goes first.
    let defenders: Vec<SimId> = std::iter::once(target).chain(beside.iter().copied()).collect();
    let held_by = |x: SimId| if x == target { world.sim(x).combat_power(world) } else { power(world, x, v) };
    let man = party.iter().copied().max_by(|&x, &y| power(world, x, w).total_cmp(&power(world, y, w)).then(y.cmp(&x))).unwrap_or(id);
    let champion = defenders.iter().copied().max_by(|&x, &y| held_by(x).total_cmp(&held_by(y)).then(y.cmp(&x))).unwrap_or(target);
    let (strength, first) = (defenders.iter().map(|&x| held_by(x)).sum::<f32>(), held_by(champion));
    let own = party.iter().filter(|&&x| x != man).map(|&x| power(world, x, w)).sum::<f32>();
    let roll = |power: f32| power / politics::POWER_PER_ROLL_BONUS;
    let held = combat::duel_with_backing(&world.sims[champion as usize], roll(strength - first), &world.sims[man as usize], roll(own), &mut world.feud_rng);
    let (own, other) = (own + power(world, man, w), strength);
    let risk = |against: f32, lost: bool| (BLOODY * against / (own + other).max(1.0) * if lost { ROUTED } else { 1.0 }) as f64;
    let (our_risk, their_risk) = (risk(other, held), risk(own, !held));

    let mark = world.chronicle.len();
    let killed = !held && world.feud_rng.gen_bool(KILL);
    let dead_ours: Vec<SimId> = party.iter().copied().filter(|_| world.feud_rng.gen_bool(our_risk)).collect();
    let dead_theirs: Vec<SimId> = beside.iter().copied().filter(|_| world.feud_rng.gen_bool(their_risk)).collect();
    // Whoever is killed was killed by someone on the other side, and their kin know by whom.
    world.feud_now = Some((f, 1 - s));
    for &x in &dead_ours {
        let by = defenders[maths::pick(&mut world.feud_rng, defenders.len())];
        guards::fell(world, x, guards::End::Attacking);
        violence::kill(world, x, by, true, String::new());
        fell(world, (f, s), by);
    }
    world.feud_now = Some((f, s));
    // Those left standing, and whoever of them struck the last blow.
    let left: Vec<SimId> = party.iter().copied().filter(|&x| world.sim(x).alive).collect();
    let hand = if left.is_empty() || world.sim(man).alive { man } else { left[maths::pick(&mut world.feud_rng, left.len())] };
    for &x in &dead_theirs {
        let by = if left.is_empty() { man } else { left[maths::pick(&mut world.feud_rng, left.len())] };
        guards::fell(world, x, guards::End::Clash);
        violence::kill(world, x, by, true, String::new());
    }
    if killed {
        violence::kill(world, target, hand, true, String::new());
    } else if !held {
        world.sim_mut(target).beaten_until = world.month + 1 + crime::BEATEN_MONTHS;
        violence::resent(world, target, hand, violence::BEATEN, Cause::Beaten);
        if champion != target && world.sim(champion).alive {
            world.sim_mut(champion).beaten_until = world.month + 1 + crime::BEATEN_MONTHS;
        }
    } else if world.sim(man).alive {
        world.sim_mut(man).beaten_until = world.month + 1 + crime::BEATEN_MONTHS;
    }
    world.feud_now = None;

    let t = &mut world.stats.avengers;
    t.parties += 1;
    t.won += !held as u32;
    t.people += party.len() as u32;
    t.largest = t.largest.max(party.len() as u32);
    t.stood += 1 + beside.len() as u32;
    t.most_stood = t.most_stood.max(1 + beside.len() as u32);
    t.killed += killed as u32;
    t.beside += dead_theirs.len() as u32;
    t.fell_together += dead_ours.len() as u32;

    let whose = if let Cause::Killed(d) = grudge.cause { d } else { world.feuds[f].sides[s] };
    let front = (champion != target).then_some(champion);
    let text = told((party.len(), dead_ours.len()), whose, target, (beside.len(), dead_theirs.len(), front), held, killed);
    let tribe = world.sim(id).tribe;
    let rank = if killed || !dead_ours.is_empty() || !dead_theirs.is_empty() { 2 } else { 1 };
    world.chronicle_battle(mark, ChronicleKind::Feud, rank, tribe, text, None);
    world.chronicle.last_mut().expect("just added").feud = Some(f);

    if !held {
        // Everyone who came has had their share of it.
        for &x in party {
            for g in world.sim_mut(x).grudges.iter_mut().filter(|g| g.against == grudge.against) {
                g.weight *= if killed { 0.0 } else { violence::VENTED };
            }
        }
        if home && world.sim(hand).alive {
            let mark = world.chronicle.len();
            violence::aftermath(world, adults, hand, target, true, mark);
        }
    }
}

/// How the chronicle tells of it.
fn told((came, fell): (usize, usize), whose: SimId, target: SimId, (beside, beside_fell, front): (usize, usize, Option<SimId>), held: bool, killed: bool) -> String {
    let y = person(target);
    let count = |n: usize| if n == 1 { "one".to_string() } else { n.to_string() };
    let mut text = format!("{came} of the kin of {} came for {y}", person(whose));
    let led = front.map_or_else(String::new, |c| format!(", {} in front", person(c)));
    text += &match (held, beside) {
        (true, 0) => ", who fought them off alone".to_string(),
        (true, n) if n + 1 >= came => format!(", but {} had turned out to stand by them{led}, and beat them off", count(n)),
        (true, n) => format!(", who fought them off with {} more{led}", count(n)),
        (false, 0) if killed => " and killed them".to_string(),
        (false, n) if killed => format!(" and the {} who stood by them, and killed {y}", count(n)),
        (false, 0) => " and left them beaten".to_string(),
        (false, _) => " and those who stood by them, and left them beaten".to_string(),
    };
    let lost = match (fell, beside_fell) {
        (0, 0) => String::new(),
        (n, 0) if n == came => "; none of those who came went home".to_string(),
        (n, 0) => format!("; {} of those who came fell", count(n)),
        (0, n) => format!("; {} who stood by {y} fell", count(n)),
        (n, m) => format!("; {} of those who came fell, and {} who stood by {y}", count(n), count(m)),
    };
    text + &lost
}

/// Too few to go with any hope: someone looks for another way, or waits.
fn bide(world: &mut World, id: SimId, target: SimId, grudge: Grudge, adults: &[SimId], home: bool) {
    world.stats.avengers.too_few += 1;
    if home {
        if let Some((f, s)) = grudge.feud.filter(|&(f, _)| world.feuds[f].ended.is_none())
            && settle(world, (f, s), id, target)
        {
            return;
        }
        // The proud won't have others do it.
        let chance = HIRES * (1.0 - pride(world, id));
        if world.feud_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) && murder::have_done(world, adults, id, target) {
            world.stats.avengers.hired += 1;
            return;
        }
    }
    world.stats.avengers.waited += 1;
    for g in world.sim_mut(id).grudges.iter_mut().filter(|g| g.against == grudge.against) {
        g.weight *= RESIGNED;
    }
}

/// Someone asks for an end to a feud: a judge both sides answer to, or else blood money.
fn settle(world: &mut World, (f, s): (usize, usize), id: SimId, target: SimId) -> bool {
    let boss = crime::judge(world, target, id).filter(|&b| b != id && b != target);
    if let Some(boss) = boss
        && world.feud_rng.gen_bool((APPEAL * world.tribe.cohesion * civic::summoned(world)).clamp(0.0, 1.0) as f64)
    {
        world.sim_mut(boss).prestige += 1.0;
        world.stats.avengers.judged += 1;
        violence::end(world, f, FeudEnd::Settled(boss));
        return true;
    }
    let deaths = world.feuds[f].deaths;
    let owed = deaths[s].saturating_sub(deaths[1 - s]) as f32 * crime::BLOOD_PRICE;
    let (payer, payee) = (crate::household::larder(world, target), crate::household::larder(world, id));
    // So many lives are more than anyone has; what they can spare will have to do.
    let sum = owed.min(MOST_PAID * world.sim(payer).store);
    if payer == payee || sum < crime::BLOOD_PRICE {
        return false;
    }
    let willing = ASKED * world.sim(target).t(Trait::Generosity) / 100.0 * 2.0 * civic::wergild(world);
    if !world.feud_rng.gen_bool(willing.clamp(0.0, 1.0) as f64) {
        return false;
    }
    world.stats.avengers.paid += 1;
    violence::pay_blood(world, f, target, (payer, payee), sum);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::DeathCause;
    use crate::violence::over_blood;
    use crate::world::Config;

    /// Unrelated, middling people, `m[0]` after `m[1]` over the death of `m[2]`, and
    /// `m[3..9]` mourning the same as far as `mourn` says.
    fn wronged(seed: u64, parties: bool, mourn: f32) -> (World, Vec<SimId>, Grudge) {
        let cfg = Config { capacity: 300.0, starting_population: 24, crime: true, spoilage: 0.0, feud_parties: parties, ..Config::bare() };
        let mut w = World::new(cfg, seed);
        w.activate(0);
        w.tribe.customs[culture::DIVISION] = 0.0;
        w.tribe.customs[culture::HARSHNESS] = 0.0;
        let m = w.tribe.members.clone();
        for &id in &m {
            for t in Trait::ALL {
                w.sim_mut(id).traits.set(t, 50.0);
            }
            (w.sim_mut(id).age, w.sim_mut(id).rank) = (300, 0.0);
        }
        w.sim_mut(m[2]).alive = false;
        for &x in m[3..9].iter().filter(|_| mourn > 0.0) {
            violence::resent(&mut w, x, m[1], mourn, Cause::Killed(m[2]));
        }
        violence::resent(&mut w, m[0], m[1], 1.0, Cause::Killed(m[2]));
        let g = w.sim(m[0]).grudges[0];
        (w, m, g)
    }

    #[test]
    fn the_first_go_alone_and_the_proud_longer_than_others() {
        let (mut w, m, g) = wronged(1, true, 0.0);
        assert!(over_blood(&g) && !thinks_again(&w, m[0], m[1], &g));
        let until = |w: &mut World| {
            w.felled.clear();
            (0..20).find(|&n| {
                w.felled.insert(m[1], n);
                thinks_again(w, m[0], m[1], &g)
            })
        };
        let usual = until(&mut w).expect("sooner or later");
        assert!((2..=4).contains(&usual), "{usual}");
        for t in [Trait::Ambition, Trait::Tradition] {
            w.sim_mut(m[0]).traits.set(t, 100.0);
        }
        let proud = until(&mut w).expect("even they do");
        w.sim_mut(m[0]).age = 700;
        let old = until(&mut w).expect("and the old");
        assert!(usual < proud && proud < old && old <= 6, "{usual} {proud} {old}");
        // A quarrel is nobody else's business, and nor is anything with this switched off.
        let quarrel = Grudge { cause: Cause::Robbed, ..g };
        assert!(!thinks_again(&w, m[0], m[1], &quarrel));
        w.cfg.feud_parties = false;
        assert!(!thinks_again(&w, m[0], m[1], &g));
    }

    #[test]
    fn those_who_fall_going_for_someone_are_counted() {
        for seed in 0..200 {
            let (mut w, m, g) = wronged(seed, true, 0.0);
            violence::attack(&mut w, m[0], m[1], g, &m, &m, true);
            if !w.sim(m[0]).alive {
                assert_eq!((w.felled[&m[1]], w.feuds[0].fell, w.stats.avengers.fell_alone), (1, [1, 0], 1));
                return;
            }
            assert!(w.felled.is_empty() && w.feuds[0].fell == [0, 0]);
        }
        panic!("nobody ever fell");
    }

    #[test]
    fn mourners_go_together_and_it_is_told_as_one_event() {
        let (mut won, mut lost_some) = (0, 0);
        for seed in 0..60 {
            let (mut w, m, g) = wronged(seed, true, 0.9);
            // Two who would stand by the target, whatever happens.
            for &x in &m[10..12] {
                (w.sim_mut(x).retainer_of, w.sim_mut(x).role) = (Some(m[1]), Some(specialists::Role::Fighter));
            }
            if !call(&mut w, m[0], m[1], g, &m, &m, true) {
                continue;
            }
            let t = w.stats.avengers.clone();
            assert!(t.parties == 1 && t.people >= 3 && t.people <= 7, "{t:?}");
            let told: Vec<_> = w.chronicle.iter().filter(|e| e.text.contains("of the kin of")).collect();
            assert_eq!(told.len(), 1);
            assert!(told[0].text.starts_with(&format!("{} of the kin of {} came for {}", t.people, person(m[2]), person(m[1]))), "{}", told[0].text);
            assert_eq!(told[0].fallen.len() as u32, t.killed + t.beside + t.fell_together);
            assert_eq!(w.feuds[0].fell[0], t.fell_together);
            assert_eq!(w.feuds[0].deaths, [1 + t.fell_together, t.killed + t.beside]);
            assert_eq!(t.killed == 1, !w.sim(m[1]).alive);
            assert_eq!(w.stats.deaths[DeathCause::Violence as usize], t.killed + t.beside + t.fell_together);
            won += t.won;
            lost_some += (t.fell_together > 0) as u32;
        }
        assert!(won > 30 && lost_some > 5, "{won} won, {lost_some} at a price");
    }

    #[test]
    fn too_few_to_win_do_not_go() {
        for seed in 0..40 {
            let (mut w, m, g) = wronged(seed, true, 0.0);
            // Nobody else cares, and there are guards.
            for &x in &m[10..18] {
                (w.sim_mut(x).retainer_of, w.sim_mut(x).role) = (Some(m[1]), Some(specialists::Role::Fighter));
            }
            let mark = w.chronicle.len();
            assert!(!call(&mut w, m[0], m[1], g, &m, &m, true));
            let t = &w.stats.avengers;
            assert_eq!((t.parties, t.too_few, t.waited), (0, 1, 1));
            assert!(w.chronicle.len() == mark && w.sim(m[0]).alive && w.sim(m[1]).alive);
            assert!(w.sim(m[0]).grudges[0].weight < g.weight, "it wears on them");
        }
    }

    #[test]
    fn those_who_wait_may_have_a_judge_or_blood_money_end_it() {
        let ended = |judge: bool| {
            let (mut w, m, _) = wronged(5, true, 0.0);
            let g = w.sim(m[0]).grudges[0];
            let side = violence::take_up(&mut w, m[0], m[1], g);
            w.feuds[side.0].deaths = [4, 0];
            w.tribe.cohesion = 1.0;
            if judge {
                w.tribe.chief = Some(m[20]);
            } else {
                w.sim_mut(m[1]).store = 20.0;
            }
            for &x in &m[10..18] {
                (w.sim_mut(x).retainer_of, w.sim_mut(x).role) = (Some(m[1]), Some(specialists::Role::Fighter));
            }
            while let Some(&g) = w.sim(m[0]).grudges.first() {
                assert!(!call(&mut w, m[0], m[1], g, &m, &m, true));
            }
            (w.feuds[0].ended.expect("over").1, w.sim(m[0]).store, m[20])
        };
        let (how, _, chief) = ended(true);
        assert_eq!(how, FeudEnd::Settled(chief));
        // Half of what there is, though more is owed.
        let (how, store, _) = ended(false);
        assert_eq!((how, store), (FeudEnd::Paid, 10.0));
    }

    #[test]
    fn the_hunted_have_more_round_them_than_can_be_seen() {
        let (mut w, m, _) = wronged(1, true, 0.9);
        w.cfg.camps = true;
        for &x in &m {
            w.sim_mut(x).camp = 0;
        }
        // A cousin of the target's, a gift partner and a neighbour who is nothing to them.
        let (cousin, friend, neighbour) = (m[11], m[12], m[13]);
        (w.sim_mut(m[1]).mother, w.sim_mut(cousin).mother) = (Some(m[14]), Some(m[15]));
        (w.sim_mut(m[14]).mother, w.sim_mut(m[15]).mother) = (Some(m[16]), Some(m[16]));
        w.sim_mut(friend).gift_partners.push(crate::exchange::Gift { partner: m[1], balance: 0.0 });
        let v = ways(&w, m[1]);
        let turns_out = |w: &World, g: &Grudge| -> Vec<SimId> { rallied(w, m[1], &[m[0], m[3]], g, &m, v).iter().map(|x| x.0).collect() };
        let g = w.sim(m[0]).grudges[0];
        let quiet = turns_out(&w, &g);
        assert!(![cousin, friend, neighbour].iter().any(|x| quiet.contains(x)), "{quiet:?}");
        // Once somebody has fallen going for them, they are on their guard.
        w.felled.insert(m[1], 2);
        let wary = turns_out(&w, &g);
        assert!(wary.contains(&cousin) && wary.contains(&friend) && !wary.contains(&neighbour), "{wary:?}");
        // Neighbours turn out too when the party comes from another camp.
        w.sim_mut(m[0]).camp = 1;
        let outside = turns_out(&w, &g);
        assert!(outside.contains(&neighbour), "{outside:?}");
        // Nobody stands against their own party or those they mourn with, but the other side of the feud does.
        assert!(![m[0], m[3], m[4]].iter().any(|x| outside.contains(x)), "{outside:?}");
        w.felled.clear();
        let (f, _) = violence::take_up(&mut w, m[0], m[1], g);
        violence::resent(&mut w, m[17], m[0], 0.9, Cause::Beaten);
        w.sim_mut(m[17]).grudges[0].feud = Some((f, 1));
        let g = w.sim(m[0]).grudges[0];
        assert!(turns_out(&w, &g).contains(&m[17]));
        // Avengers only reckon with those they can see.
        let seen = guarded(&w, m[1], m[0], &m, v);
        assert!(![cousin, friend, neighbour, m[17]].iter().any(|&x| seen.iter().any(|s| s.0 == x && s.1 > 0.0)), "{seen:?}");
    }

    #[test]
    fn the_strongest_of_those_standing_by_goes_in_front() {
        let mut told = 0;
        for seed in 0..40 {
            let (mut w, m, g) = wronged(seed, true, 0.9);
            let guard = m[10];
            (w.sim_mut(guard).retainer_of, w.sim_mut(guard).role) = (Some(m[1]), Some(specialists::Role::Fighter));
            for t in [Trait::Strength, Trait::Dexterity, Trait::Constitution] {
                w.sim_mut(guard).traits.set(t, 100.0);
            }
            if call(&mut w, m[0], m[1], g, &m, &m, true) {
                let here = w.chronicle.iter().find(|e| e.text.contains("of the kin of")).expect("told");
                told += here.text.contains(&format!("{} in front", person(guard))) as u32;
            }
        }
        assert!(told > 10, "{told}");
    }

    #[test]
    fn a_camp_that_is_roused_beats_off_more_of_them() {
        // The mourners come from the target's own camp, or from the next one over.
        let won = |outsiders: bool| {
            let (mut won, mut parties) = (0, 0);
            for seed in 0..200 {
                let (mut w, m, g) = wronged(seed, true, 0.9);
                w.cfg.camps = true;
                for (i, &x) in m.iter().enumerate() {
                    w.sim_mut(x).camp = (outsiders && (i == 0 || (3..9).contains(&i))) as usize;
                }
                w.felled.insert(m[1], 2);
                // A close-knit people: the neighbours don't look the other way.
                w.tribe.cohesion = 1.0;
                for &x in &m[9..] {
                    w.sim_mut(x).traits.set(Trait::Loyalty, 100.0);
                }
                call(&mut w, m[0], m[1], g, &m, &m, true);
                won += w.stats.avengers.won;
                parties += w.stats.avengers.parties;
            }
            won as f32 / parties.max(1) as f32
        };
        let (at_home, abroad) = (won(false), won(true));
        assert!(at_home > 0.75 && abroad < at_home - 0.2 && abroad > 0.2, "{at_home} {abroad}");
    }
}
