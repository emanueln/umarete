//! Tributaries: tribes that pay a stronger one to be left in peace.
//!
//! A chief about to attack a neighbour may ask for tribute first. Whoever is
//! afraid enough gives in, and one who has just been beaten may give in too.
//! Twice a year a tributary sends a share of its food to the other's chief.
//! In return the two leave each other alone, and the overlord's people help to
//! defend it. It stops paying when it no longer fears them, and lives with
//! what comes of that. An overlord may pay tribute to another in turn.
//!
//! An overlord's chief calls on those who pay them, too: when attacked, and
//! when leading the whole band to war for land or conquest, though not on a
//! raid. A tributary may refuse, which ends the bond. Those who come get a
//! small share of what is won, and resent the fighting done for others.

use crate::coin;
use crate::statecraft;
use crate::letters;
use crate::camp;
use crate::culture;
use crate::farm;
use crate::hosts;
use crate::genes::Trait;
use crate::mining;
use crate::intertribal::{self, defence, main_camp, relatedness_by_id};
use crate::kept::Fighter;
use crate::sim::SimId;
use crate::specialists;
use crate::tech::{self, Tech};
use crate::trade;
use crate::warbands;
use crate::world::{ChronicleKind, Tribe, World, people, person};
use rand::Rng;
use rand::seq::SliceRandom;

/// Whom a tribe pays, and since when.
#[derive(Clone, Copy, Debug)]
pub struct Bond {
    pub to: u32,
    pub since: u32,
    /// Food sent so far.
    pub paid: f32,
}

/// Chance that a chief whose people have enough asks for tribute before attacking.
const ASK: f32 = 0.7;
/// Odds from which a neighbour begins to be afraid, and by how much more it
/// takes to be as afraid as can be.
const AFRAID: f32 = 0.7;
const TERROR: f32 = 2.0;
/// How much readier a tribe is to give in when it has just been beaten.
const BEATEN: f32 = 1.5;
/// Months between payments, and the share of its stores a tribe sends to a
/// chief of middling generosity.
const EVERY: u32 = 6;
const SHARE: f32 = 0.15;
/// Share of it that is lost on the way.
const LOST: f32 = 0.1;
/// How much each payment sours relations.
const RESENTED: f32 = 0.05;
/// Monthly chance that a tributary of middling ambition, with nothing to fear,
/// stops paying, and how many times stronger an overlord has to be for it never to dare.
const DEFY: f32 = 0.05;
const NEVER: f32 = 3.0;
/// How an overlord takes that.
const DEFIED: f32 = 0.5;
/// Monthly chance that a tributary slips away from a people without a chief.
const LEADERLESS: f64 = 0.1;
/// What is left of the will to fight between tributaries of one overlord.
const KEPT_PEACE: f64 = 0.2;
/// Steps an overlord's people go to defend a tributary, and how many of them do.
const HELP_REACH: usize = 3;
const HELP: f32 = 0.4;
/// How far helping sours relations with the attacker, and taking over
/// someone's tributary with them.
const MEDDLING: f32 = 0.2;
const POACHED: f32 = 0.3;
/// Steps a tributary's people go to join their overlord's attack.
const LEVY_REACH: usize = 4;
/// Chance that a tributary of middling ambition, with nothing to fear and no
/// grudge or hunger, refuses to fight strangers for its overlord. Dying for
/// someone is worse than paying them, so it takes more fear than `NEVER`
/// to have no choice.
const REFUSE: f32 = 0.15;
const NEVER_FIGHT: f32 = 6.0;
/// How much a grudge against the overlord adds to that, and friendship and
/// kinship with those they would fight.
const GRUDGE: f32 = 0.5;
const FRIENDS: f32 = 2.0;
const KIN: f32 = 2.0;
/// How far fighting for an overlord sours a tributary on it, and how much
/// further if none of its fighters come back.
const LEVIED: f32 = 0.05;
const BLED: f32 = 0.5;
/// Share of a beaten people's food that would go to tributaries if they had
/// done all the fighting, and the most each of their fighters carries home.
const SPOILS: f32 = 0.35;
const CARRY: f32 = 1.5;

/// What came of tribute, over a run.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub asked: u32,
    /// Tribes that gave in when asked, and after they were beaten.
    pub gave_in: u32,
    pub after_defeat: u32,
    /// Those of them that had paid someone else until then.
    pub changed_hands: u32,
    pub food: f32,
    /// Tribe-months of paying.
    pub months: u32,
    pub defied: u32,
    /// Those freed by an overlord's end, distance or lack of a chief.
    pub slipped_away: u32,
    /// Attacks in which an overlord's people came to help, and how many did.
    pub defended: u32,
    pub helpers: u32,
    /// Calls to fight for an overlord that tributaries answered, and refused.
    pub answered: u32,
    pub refused: u32,
    /// Their people who fought in an overlord's attacks, and in its defence.
    pub levied_attack: u32,
    pub levied_defence: u32,
    /// Food they took home from an overlord's victories, before losses on the way.
    pub spoils: f32,
    /// Most tribes that paid one overlord at a time, directly or not.
    pub most: u32,
}

/// People of one tribe who fight beside another.
#[derive(Clone, Debug)]
pub struct Allies {
    pub tribe: u32,
    pub fighters: Vec<SimId>,
}

fn lord_of(world: &World, id: u32) -> Option<u32> {
    world.tribes.iter().chain([&*world.tribe]).find(|t| t.id == id).and_then(|t| t.pays_to).map(|b| b.to)
}

/// Everyone above a tribe, nearest first.
pub(crate) fn lords(world: &World, id: u32) -> Vec<u32> {
    let mut above = Vec::new();
    let mut at = id;
    while let Some(l) = lord_of(world, at).filter(|l| *l != id && !above.contains(l)) {
        above.push(l);
        at = l;
    }
    above
}

/// What is left of the will to attack, between tribes bound by tribute.
pub fn peace(world: &World, a: u32, b: u32) -> f64 {
    if !world.cfg.tributaries {
        return 1.0;
    }
    let (over_a, over_b) = (lords(world, a), lords(world, b));
    if over_a.contains(&b) || over_b.contains(&a) {
        0.0
    } else if over_a.iter().any(|l| over_b.contains(l)) {
        KEPT_PEACE
    } else {
        1.0
    }
}

/// Fighting strength that tribe `b`'s overlord and tributaries can be expected
/// to add against `foe`. Safe to ask while `foe` is the active tribe.
pub fn help(world: &World, foe: u32, b: usize) -> f32 {
    let sworn = statecraft::help(world, foe, b);
    if !world.cfg.tributaries {
        return sworn;
    }
    let Some(at) = main_camp(world, b) else { return sworn };
    let lord = protector(world, foe, b).map_or(0.0, |l| HELP * strength(world, l, at, HELP_REACH, HELP));
    let led = living_chief(world, &world.tribes[b]).is_some();
    let levy = if led { expected(world, world.tribes[b].id, defence(world, b), foe, at, HELP_REACH) } else { 0.0 };
    lord + levy + sworn
}

/// Fighting strength that tribe `t` can be expected to bring to the main camp of `b`, and those who
/// come from there to a parcel.
pub(crate) fn could_send(world: &World, t: usize, b: usize) -> f32 {
    main_camp(world, b).map_or(0.0, |at| HELP * strength(world, t, at, HELP_REACH, HELP))
}

pub(crate) fn come(world: &mut World, t: usize, at: usize) -> Vec<SimId> {
    turn_out(world, t, at, HELP_REACH, HELP)
}

/// Fighting strength the tributaries of `lord` can be expected to add to an
/// attack on `foe` at parcel `at`. The overlord may be the active tribe, so it
/// goes by its id and its strength in defence.
pub fn levy_help(world: &World, lord: u32, lord_defence: f32, foe: u32, at: usize) -> f32 {
    if world.cfg.tributaries { expected(world, lord, lord_defence, foe, at, LEVY_REACH) } else { 0.0 }
}

fn expected(world: &World, lord: u32, lord_defence: f32, foe: u32, at: usize, reach: usize) -> f32 {
    let turnout = if hosts::on(world) { hosts::people(world, lord).map_or(HELP, |t| levy_turnout(world, t)) } else { HELP };
    let obeying = |&t: &usize| (1.0 - refusal(world, t, lord, lord_defence, foe)) * strength(world, t, at, reach, turnout);
    turnout * tributaries(world, lord, foe).iter().map(obeying).sum::<f32>()
}

/// Those who pay `lord` directly, other than `foe`.
fn tributaries(world: &World, lord: u32, foe: u32) -> Vec<usize> {
    let pays = |t: &Tribe| t.id != foe && t.id != lord && t.pays_to.is_some_and(|b| b.to == lord);
    (0..world.tribes.len()).filter(|&t| pays(&world.tribes[t])).collect()
}

/// A tribe's chief, unless they fell since anyone last looked.
fn living_chief(world: &World, tribe: &Tribe) -> Option<SimId> {
    tribe.chief.filter(|&c| world.sim(c).alive)
}

/// The overlord who would defend tribe `b`.
fn protector(world: &World, foe: u32, b: usize) -> Option<usize> {
    let lord = world.cfg.tributaries.then_some(world.tribes[b].pays_to?.to).filter(|&l| l != foe)?;
    let l = world.tribe_index(lord)?;
    world.tribes[l].chief.is_some().then_some(l)
}

/// Those of a tribe whom custom lets fight, and who could be at a parcel in
/// time to do it there.
fn near(world: &World, t: usize, at: usize, reach: usize) -> Vec<SimId> {
    let division = world.tribes[t].customs[culture::DIVISION];
    let could = |id: &SimId| {
        let s = world.sim(*id);
        let fit = s.alive && s.is_adult() && specialists::goes_to_war(s) && culture::fights(s, division) > 0.0;
        fit && s.camp != camp::NO_CAMP && camp::distance(world, at, s.camp) <= reach
    };
    world.tribes[t].members.iter().copied().filter(could).collect()
}

/// Fighting strength of all of them together, with those who live by fighting
/// counted for more: they all come, and of the others only some.
fn strength(world: &World, t: usize, at: usize, reach: usize, turnout: f32) -> f32 {
    let mut last = (camp::NO_CAMP, false);
    let could = |f: &&Fighter| {
        if f.camp != last.0 {
            last = (f.camp, camp::distance(world, at, f.camp) <= reach);
        }
        last.1 && f.alive && f.fights > 0.0
    };
    let brings = |f: &Fighter| if f.paid { f.power / turnout } else { f.power * f.fights };
    // Those of `near`.
    intertribal::fighters(world, t).iter().filter(could).map(|f| brings(f) * f.bonus).sum()
}

/// Those of them who come.
fn turn_out(world: &mut World, t: usize, at: usize, reach: usize, turnout: f32) -> Vec<SimId> {
    let division = world.tribes[t].customs[culture::DIVISION];
    let mut came = near(world, t, at, reach);
    came.retain(|&id| {
        let s = world.sim(id);
        let chance = if specialists::is_fighter(s) { 1.0 } else { turnout * culture::fights(s, division) };
        world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64)
    });
    came
}

/// Those a tribe sends when called: whoever turns out, or else one of them,
/// so that it never answers without sending anybody.
fn send(world: &mut World, t: usize, at: usize, reach: usize, turnout: f32) -> Vec<SimId> {
    let came = turn_out(world, t, at, reach, turnout);
    if !came.is_empty() {
        return came;
    }
    let division = world.tribes[t].customs[culture::DIVISION];
    let able: Vec<(SimId, f32)> = near(world, t, at, reach).into_iter().map(|id| (id, culture::fights(world.sim(id), division))).collect();
    able.choose_weighted(&mut world.rng, |x| x.1).ok().map(|x| x.0).into_iter().collect()
}

/// Who comes to defend tribe `b` against `foe` in a fight at parcel `at`: its
/// overlord's people, and those of its tributaries. All tribes must be in
/// their places.
pub fn defenders(world: &mut World, foe: u32, b: usize, at: Option<usize>) -> Vec<Allies> {
    defenders_against(world, foe, b, at, &[])
}

/// As `defenders`, but with `war_scale` anyone already committed in `attackers`
/// is left out before counting defensive help or shifting relations.
pub fn defenders_against(world: &mut World, foe: u32, b: usize, at: Option<usize>, attackers: &[SimId]) -> Vec<Allies> {
    let Some(at) = at else { return Vec::new() };
    let mut seen = hosts::on(world).then(|| attackers.iter().copied().collect::<std::collections::BTreeSet<_>>());
    let mut allies = statecraft::defenders_excluding(world, foe, b, at, seen.as_mut());
    // A mother people or a colony over the sea may come (see `colonies`).
    for o in crate::colonies::coming(world, b, foe) {
        let mut fighters = turn_out(world, o, at, crate::colonies::REACH, crate::colonies::TURNOUT);
        if let Some(seen) = &mut seen {
            fighters.retain(|&id| seen.insert(id));
        }
        fighters.retain(|id| !allies.iter().any(|x| x.fighters.contains(id)));
        crate::colonies::came(world, &fighters);
        if !fighters.is_empty() {
            let tribe = world.tribes[o].id;
            world.shift_relation(tribe, foe, -MEDDLING);
            allies.push(Allies { tribe, fighters });
        }
    }
    if !world.cfg.tributaries {
        return allies;
    }
    if let Some(l) = protector(world, foe, b) {
        let mut fighters = turn_out(world, l, at, HELP_REACH, HELP);
        if let Some(seen) = &mut seen {
            fighters.retain(|&id| seen.insert(id));
        }
        if !fighters.is_empty() {
            world.stats.tribute.defended += 1;
            world.stats.tribute.helpers += fighters.len() as u32;
            let tribe = world.tribes[l].id;
            world.shift_relation(tribe, foe, -MEDDLING);
            allies.push(Allies { tribe, fighters });
        }
    }
    let mut levied = call(world, b, foe, at, true);
    if let Some(seen) = &mut seen {
        levied.retain_mut(|x| {
            x.fighters.retain(|&id| seen.insert(id));
            !x.fighters.is_empty()
        });
    }
    world.stats.tribute.levied_defence += count(&levied);
    allies.extend(levied);
    allies
}

/// Tribe `a`'s chief calls on its tributaries for an attack on `foe` at parcel
/// `at`. All tribes must be in their places.
pub fn call_attackers(world: &mut World, a: usize, foe: u32, at: usize) -> Vec<Allies> {
    if !world.cfg.tributaries {
        return Vec::new();
    }
    let levied = call(world, a, foe, at, false);
    world.stats.tribute.levied_attack += count(&levied);
    levied
}

fn count(allies: &[Allies]) -> u32 {
    allies.iter().map(|x| x.fighters.len() as u32).sum()
}

/// Fighting strength of those who came.
pub fn power(world: &World, allies: &[Allies]) -> f32 {
    let power = |x: &Allies| -> Vec<f32> { x.fighters.iter().map(|&id| world.sim(id).combat_power(world) * warbands::formation_bonus(world, id, &x.fighters)).collect() };
    allies.iter().flat_map(power).sum()
}

/// The overlord can send rolls and orders with the summons.
fn levy_turnout(world: &World, lord: &Tribe) -> f32 {
    let levy = hosts::mobilization(world, lord);
    if levy > 0.0 { HELP + 0.30 * levy } else { HELP }
}

/// Tribe `l`'s chief calls on every tributary with fighters within reach, for
/// an attack or in its defence. Whoever refuses pays no longer.
fn call(world: &mut World, l: usize, foe: u32, at: usize, defending: bool) -> Vec<Allies> {
    if living_chief(world, &world.tribes[l]).is_none() {
        return Vec::new();
    }
    let lord = world.tribes[l].id;
    let reach = if defending { HELP_REACH } else { LEVY_REACH };
    let turnout = levy_turnout(world, &world.tribes[l]);
    let mut allies = Vec::new();
    for t in tributaries(world, lord, foe) {
        if near(world, t, at, reach).is_empty() {
            continue;
        }
        let refuses = refusal(world, t, lord, defence(world, l), foe);
        if world.rng.gen_bool(refuses as f64) {
            world.stats.tribute.refused += 1;
            let (who, foe, lords) = (speaker(world, t), people(foe), people(lord));
            let what = if defending { format!("help the {lords} against the {foe}") } else { format!("fight the {foe} for the {lords}") };
            let text = format!("{who} refused to {what}, and stopped paying the {lords} tribute");
            break_free(world, t, lord, text);
            continue;
        }
        world.stats.tribute.answered += 1;
        let mut fighters = send(world, t, at, reach, turnout);
        if !defending { crate::living::fall_out(world, t, &mut fighters); }
        let tribe = world.tribes[t].id;
        world.shift_relation(tribe, foe, -MEDDLING);
        allies.push(Allies { tribe, fighters });
    }
    allies
}

/// Chance that tributary `t` refuses to fight `foe` for its overlord: the
/// prouder its chief, the hungrier its people, the more they resent the
/// overlord, the closer they are to the foe as friends or kin, and the less
/// they have to fear. Safe to ask while `foe` is the active tribe.
fn refusal(world: &World, t: usize, lord: u32, lord_defence: f32, foe: u32) -> f32 {
    let id = world.tribes[t].id;
    let resentment = (-world.relation(id, lord)).max(0.0);
    let friendship = world.relation(id, foe).max(0.0);
    let kinship = relatedness_by_id(world, id, foe);
    let reasons = 1.0 + hunger(world, t) + GRUDGE * resentment + FRIENDS * friendship + KIN * kinship;
    let chance = statecraft::caution(world, id, lord) * REFUSE * (0.5 + pride(world, t)) * reasons * daring(world, t, lord_defence, NEVER_FIGHT);
    chance.clamp(0.0, 1.0)
}

/// Tributaries resent having fought for `lord`, the more of them fell. To be
/// called right after the battle.
pub fn served(world: &mut World, lord: u32, allies: &[Allies]) {
    for x in allies {
        // An overlord who came to help owes nobody anything.
        if lord_of(world, x.tribe) != Some(lord) {
            continue;
        }
        let fell = x.fighters.iter().filter(|&&id| !world.sim(id).alive).count() as f32 / x.fighters.len() as f32;
        world.shift_relation(x.tribe, lord, -(LEVIED + BLED * fell));
    }
}

/// Tributaries who fought in a victory over tribe `b` take home a small part
/// of its food, by how many of the `party` were theirs. Only those who live
/// carry anything. It goes to their chief, or else to the fighters themselves.
pub fn share_spoils(world: &mut World, b: usize, allies: &[Allies], party: usize) {
    let victims = world.tribes[b].members.clone();
    let available: f32 = victims.iter().map(|&id| world.sim(id).store + world.sim(id).grain).sum();
    if available <= 0.0 {
        return;
    }
    let mut portions: Vec<(Vec<SimId>, f32, f32)> = Vec::new();
    for x in allies {
        let living: Vec<SimId> = x.fighters.iter().copied().filter(|&id| world.sim(id).alive).collect();
        let part = x.fighters.len() as f32 / party.max(1) as f32;
        let take = (available * SPOILS * part).min(CARRY * living.len() as f32);
        let carriers = world.tribe_index(x.tribe).map(|t| &world.tribes[t]);
        let chief = carriers.and_then(|t| living_chief(world, t));
        let arrives = 1.0 - carriers.map_or(LOST, |t| lost(world, t));
        if take > 0.0 {
            portions.push((chief.map_or(living, |c| vec![c]), take / available, arrives));
        }
    }
    for id in victims {
        let (store, grain, seed) = (world.sim(id).store, world.sim(id).grain, world.sim(id).seed);
        for (to, share, arrives) in &portions {
            let s = world.sim_mut(id);
            s.store -= store * share;
            s.grain -= grain * share;
            crate::living::spent_food(world, id, store * share, grain * share, "was taken as spoils");
            world.stats.tribute.spoils += (store + grain) * share;
            let each = share * arrives / to.len() as f32;
            for &who in to {
                let keeper = crate::household::across_camps(world, who);
                world.sim_mut(keeper).store += store * each;
                if grain > 0.0 {
                    farm::add_grain(world.sim_mut(who), grain * each, seed);
                }
            }
        }
    }
}

/// Tribes in a sentence, after its first "the": "A, the B and the C".
fn listed(tribes: &[u32]) -> String {
    let names: Vec<String> = tribes.iter().map(|&t| people(t)).collect();
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and the {last}", rest.join(", the ")),
        _ => names.concat(),
    }
}

/// What the chronicle adds about those who fought beside either side. To be
/// asked before the battle changes who pays whom.
pub fn beside(world: &World, attacker: u32, attacking: &[Allies], defender: u32, defending: &[Allies]) -> String {
    let mut text = String::new();
    if !attacking.is_empty() {
        let who: Vec<u32> = attacking.iter().map(|x| x.tribe).collect();
        text += &format!(". The {} fought for the {}", listed(&who), people(attacker));
    }
    if !defending.is_empty() {
        let above = lord_of(world, defender);
        let (lords, others): (Vec<u32>, Vec<u32>) = defending.iter().map(|x| x.tribe).partition(|&t| Some(t) == above);
        let target = people(defender);
        let note = match (lords.is_empty(), others.is_empty()) {
            (true, _) => format!("The {} helped to defend the {target}", listed(&others)),
            (false, true) => format!("The {}, overlords of the {target}, helped to defend them", listed(&lords)),
            (false, false) => format!("The {}, overlords of the {target}, helped to defend them, as did the {}", listed(&lords), listed(&others)),
        };
        text += &format!(". {note}");
    }
    text
}

/// How likely a tribe is to give in to one that has such odds against it: the
/// fiercer the others, the less proud its chief and the less it hangs together.
pub(crate) fn fear(world: &World, a: usize, b: usize, odds: f32) -> f32 {
    let t = &world.tribes[b];
    let pride = t.chief.map_or(0.5, |c| world.sim(c).t(Trait::Ambition) / 100.0);
    let fierce = 0.7 + 0.6 * world.tribes[a].customs[culture::FEROCITY];
    ((odds - AFRAID) / TERROR).clamp(0.0, 1.0) * fierce * (1.0 - 0.5 * pride) * (1.2 - 0.4 * t.cohesion)
}

/// Whether tribe `a` could have `b` for a tributary: both hold land, they border on
/// each other, and neither is above the other already.
pub(crate) fn could_bind(world: &World, a: usize, b: usize) -> bool {
    let (x, y) = (&world.tribes[a], &world.tribes[b]);
    x.outcast.is_none() && y.outcast.is_none() && x.chief.is_some() && !lords(world, x.id).contains(&y.id) && !lords(world, y.id).contains(&x.id)
        && (!world.cfg.within_reach || borders(world, b, x.id))
}

/// Whether tribe `b` has the people `other` for a neighbour, by land or over water that one of them sails.
fn borders(world: &World, b: usize, other: u32) -> bool {
    world.neighbouring_tribes(&world.tribes[b].cells, world.tribes[b].id).contains(&other)
}

/// Tribe `a`'s chief, about to attack `b`, asks for tribute instead. Returns
/// whether they got it, and the attack is off.
pub fn demanded(world: &mut World, a: usize, b: usize, leader: SimId, odds: f32, hunger: f32) -> bool {
    if !world.cfg.tributaries || world.tribes[a].chief != Some(leader) || !could_bind(world, a, b) || crate::submission::just_asked(world, a, b) {
        return false;
    }
    // The hungry can't wait for the next payment.
    if !world.rng.gen_bool((ASK * (1.0 - hunger)).clamp(0.0, 1.0) as f64) {
        return false;
    }
    world.stats.tribute.asked += 1;
    let gives_in = world.rng.gen_bool(fear(world, a, b, odds).clamp(0.0, 1.0) as f64);
    if gives_in {
        world.stats.tribute.gave_in += 1;
        bind(world, a, b, "rather than fight");
    }
    gives_in
}

/// The chance that `b` would pay if `a`'s chief asked for tribute outright, or why there is no asking.
pub(crate) fn would_pay(world: &World, a: usize, b: usize, odds: f32) -> Result<f64, String> {
    if !world.cfg.tributaries {
        return Err("nobody pays tribute here".into());
    }
    if world.tribes[b].pays_to.is_some_and(|p| p.to == world.tribes[a].id) {
        return Err("they pay you already".into());
    }
    if !could_bind(world, a, b) {
        return Err("no such bond could hold between you".into());
    }
    Ok(fear(world, a, b, odds).clamp(0.0, 1.0) as f64)
}

/// They were asked. Whoever refuses remembers the asking.
pub(crate) fn answered(world: &mut World, a: usize, b: usize, pays: bool) {
    world.stats.tribute.asked += 1;
    if pays {
        world.stats.tribute.gave_in += 1;
        bind(world, a, b, "for fear of them");
    } else {
        let (x, y) = (world.tribes[a].id, world.tribes[b].id);
        world.shift_relation(x, y, -POACHED);
    }
}

pub(crate) fn others(world: &World, id: u32) -> impl Iterator<Item = (usize, &Tribe)> {
    world.tribes.iter().enumerate().filter(move |(_, t)| t.id != id && t.outcast.is_none() && t.members.iter().any(|&x| world.sim(x).alive))
}

/// How many peoples pay this one, themselves or through another, and how many others there are.
/// Bands of outcasts hold no land and answer to nobody, so they count for neither.
pub(crate) fn under(world: &World, id: u32) -> (usize, usize) {
    (others(world, id).filter(|(_, t)| lords(world, t.id).contains(&id)).count(), others(world, id).count())
}

/// Tribe `b` was beaten by `a`, and may give in now.
pub fn beaten(world: &mut World, a: usize, b: usize, odds: f32) {
    let standing = world.tribes[b].members.iter().any(|&id| world.sim(id).alive && world.sim(id).is_adult());
    if !world.cfg.tributaries || !standing || !could_bind(world, a, b) {
        return;
    }
    if world.rng.gen_bool((BEATEN * fear(world, a, b, odds)).clamp(0.0, 1.0) as f64) {
        world.stats.tribute.after_defeat += 1;
        bind(world, a, b, "after being beaten");
    }
}

pub(crate) fn bind(world: &mut World, a: usize, b: usize, why: &str) {
    let (lord, id) = (world.tribes[a].id, world.tribes[b].id);
    let before = world.tribes[b].pays_to.replace(Bond { to: lord, since: world.month, paid: 0.0 });
    let mut text = format!("The {} agreed to pay the {} tribute {why}", people(id), people(lord));
    if let Some(old) = before {
        world.stats.tribute.changed_hands += 1;
        world.shift_relation(lord, old.to, -POACHED);
        text += &format!(", and no longer pay the {}", people(old.to));
    }
    world.chronicle(ChronicleKind::War, 2, id, text);
}

/// A people was conquered: those who paid it pay the conquerors now, unless
/// the conquerors pay them, directly or not.
pub fn inherit(world: &mut World, from: u32, to: u32) {
    let above = lords(world, to);
    for t in &mut world.tribes {
        if let Some(b) = t.pays_to.as_mut().filter(|b| b.to == from) {
            b.to = to;
            if t.id == to || above.contains(&t.id) {
                t.pays_to = None;
            }
        }
    }
}

/// A month of tribute: payments, defiance, and bonds that lapse.
pub fn month(world: &mut World) {
    if !world.cfg.tributaries {
        return;
    }
    for b in 0..world.tribes.len() {
        let Some(bond) = world.tribes[b].pays_to else { continue };
        let id = world.tribes[b].id;
        let near = |world: &World| borders(world, b, bond.to);
        let lord = world.tribe_index(bond.to).filter(|&l| world.tribes[l].outcast.is_none() && !world.tribes[l].members.is_empty() && near(world));
        let leaderless = lord.is_some_and(|l| world.tribes[l].chief.is_none() && !letters::pact(world, l, b));
        let Some(l) = lord.filter(|_| !leaderless || !world.rng.gen_bool(LEADERLESS)) else {
            world.tribes[b].pays_to = None;
            world.stats.tribute.slipped_away += 1;
            world.chronicle(ChronicleKind::War, 1, id, format!("The {} no longer had to pay the {}", people(id), people(bond.to)));
            continue;
        };
        world.stats.tribute.months += 1;
        if !world.tribes[b].chief.is_some_and(|c| crate::living::is(world, c)) && defies(world, b, l) {
            continue;
        }
        let since = world.month - bond.since;
        if since > 0 && since.is_multiple_of(EVERY) {
            pay(world, b, l);
        }
    }
    let ids: Vec<u32> = world.tribes.iter().map(|t| t.id).collect();
    let under = ids.iter().map(|l| ids.iter().filter(|&&t| lords(world, t).contains(l)).count() as u32);
    let most = under.max().unwrap_or(0);
    world.stats.tribute.most = world.stats.tribute.most.max(most);
}

/// How proud a tribe's chief is, 0 to 1. Without one it is meeker than most.
fn pride(world: &World, t: usize) -> f32 {
    world.tribes[t].chief.map_or(0.3, |c| world.sim(c).t(Trait::Ambition) / 100.0)
}

/// How hungry a tribe is on average, 0 to 1.
pub(crate) fn hunger(world: &World, t: usize) -> f32 {
    let m = &world.tribes[t].members;
    world.kept.tribe(world, t, |k| &mut k.hunger, || m.iter().map(|&id| world.sim(id).starvation.clamp(0.0, 1.0)).sum::<f32>() / m.len().max(1) as f32)
}

/// How far tribe `t` dares to cross an overlord of such strength: 1 with
/// nothing to fear, 0 from `never` times its own.
fn daring(world: &World, t: usize, lord_defence: f32, never: f32) -> f32 {
    (1.0 - lord_defence / defence(world, t).max(1.0) / never).max(0.0)
}

/// Who speaks for a tribe: its chief, if it has one.
fn speaker(world: &World, t: usize) -> String {
    let id = world.tribes[t].id;
    living_chief(world, &world.tribes[t]).map_or_else(|| format!("The {}", people(id)), |c| format!("{} of the {}", person(c), people(id)))
}

/// Tribe `t` openly ends its bond, and makes an enemy of its overlord.
pub(crate) fn break_free(world: &mut World, t: usize, lord: u32, text: String) {
    let id = world.tribes[t].id;
    world.tribes[t].pays_to = None;
    world.shift_relation(id, lord, -DEFIED);
    world.chronicle(ChronicleKind::War, 2, id, text);
    statecraft::forfeit(world, id, lord);
}

/// Whether a tributary refuses to pay from now on.
fn defies(world: &mut World, b: usize, l: usize) -> bool {
    let chance = statecraft::caution(world, world.tribes[b].id, world.tribes[l].id) * DEFY * (0.5 + pride(world, b)) * (1.0 + hunger(world, b)) * daring(world, b, defence(world, l), NEVER);
    if !world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
        return false;
    }
    let lord = world.tribes[l].id;
    world.stats.tribute.defied += 1;
    let text = format!("{} refused to pay the {} tribute any longer", speaker(world, b), people(lord));
    break_free(world, b, lord, text);
    true
}

/// Share of the food a tribe carries abroad that is lost on the way: less in carts.
fn lost(world: &World, tribe: &Tribe) -> f32 {
    if tech::any_masters(world, &tribe.members, Tech::Wheel) { tech::CART_LOSS * LOST } else { LOST }
}

/// A few of tribe `b` carry its tribute to the chief of `l`. Returns how much of
/// it gets past whoever lies in wait.
fn convoy(world: &mut World, b: usize, l: usize, chief: SimId, share: f32) -> (f32, Option<u32>) {
    let Some(from) = main_camp(world, b) else { return (1.0, None) };
    let food = share * world.tribes[b].members.iter().map(|&id| world.sim(id).store + world.sim(id).grain).sum::<f32>();
    let porters = trade::porters(world, b, from, food, None);
    let to = world.sim(chief).camp;
    let passage = trade::escort_shipment(world, b, l, from, to, &porters, food, trade::Cargo::Tribute);
    trade::meet(world, &porters, chief);
    (passage.kept, passage.robbed_by)
}

pub(crate) fn share(world: &World, chief: SimId) -> f32 {
    if let Some(n) = crate::living::orders(world, chief).and_then(|o| o.tribute) { return n as f32 / 100.0; }
    SHARE * (1.5 - world.sim(chief).t(Trait::Generosity) / 100.0)
}

/// A tributary sends part of what every store and granary holds to the
/// overlord's chief.
pub(crate) fn pay(world: &mut World, b: usize, l: usize) {
    let chief = if world.cfg.living_lord { living_chief(world, &world.tribes[l]) } else { world.tribes[l].chief };
    let Some(chief) = chief else { return };
    let share = share(world, chief);
    if share == 0.0 { return; }
    // Tribute owed over the sea waits until there are boats to bring it.
    if !world.can_reach(b, l) {
        return;
    }
    let arrives = 1.0 - lost(world, &world.tribes[b]);
    let (kept, robbed_by) = if trade::on(world) { convoy(world, b, l, chief, share) } else { (1.0, None) };
    let arrives = arrives * kept;
    mining::pay_tribute(world, (b, l), share, kept, robbed_by);
    let mut sent = 0.0;
    let mut share = share;
    if let Some(payer) = world.tribes[b].chief.filter(|_| coin::first(world)) {
        // Their chief pays what they can of it in coin.
        let due: f32 = share * world.tribes[b].members.iter().map(|&id| world.sim(id).store + world.sim(id).grain).sum::<f32>();
        sent = coin::instead(world, payer, chief, due);
        share *= 1.0 - sent / due.max(1e-6);
    }
    for id in world.tribes[b].members.clone() {
        let s = world.sim_mut(id);
        let (food, grain, seed) = (s.store * share, s.grain * share, s.seed);
        s.store -= food;
        s.grain -= grain;
        crate::living::spent_food(world, id, food, grain, "went in tribute");
        sent += food + grain;
        crate::household::put(world, chief, food * arrives);
        if grain > 0.0 {
            farm::add_grain(world.sim_mut(chief), grain * arrives, seed);
        }
    }
    if let Some(bond) = &mut world.tribes[b].pays_to {
        bond.paid += sent;
    }
    world.stats.tribute.food += sent;
    let (id, lord) = (world.tribes[b].id, world.tribes[l].id);
    world.shift_relation(id, lord, -RESENTED);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// Two or three founding tribes, all with a chief and some food.
    fn world(seed: u64) -> World {
        let cfg = Config { grid: 8, founding_tribes: 3, starting_population: 60, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        w.rng = rand::SeedableRng::seed_from_u64(seed);
        for t in 0..3 {
            let first = w.tribe_population(&w.tribes[t]).find(|s| s.is_adult()).map(|s| s.id);
            w.tribes[t].chief = first;
            let chief = first.unwrap();
            w.sim_mut(chief).store = 100.0;
            w.sim_mut(chief).traits.set(Trait::Generosity, 50.0);
            w.sim_mut(chief).traits.set(Trait::Ambition, 50.0);
        }
        w
    }

    #[test]
    fn the_weak_give_in_and_the_strong_do_not() {
        let got = |odds: f32| {
            (0..80)
                .filter(|&seed| {
                    let mut w = world(seed);
                    let chief = w.tribes[0].chief.unwrap();
                    let gave = demanded(&mut w, 0, 1, chief, odds, 0.0);
                    assert_eq!(gave, w.tribes[1].pays_to.is_some());
                    gave
                })
                .count()
        };
        assert_eq!(got(0.6), 0);
        assert!(got(3.0) > 15, "{}", got(3.0));
    }

    #[test]
    fn tribute_goes_to_the_chief_and_buys_peace() {
        let mut w = world(1);
        bind(&mut w, 0, 1, "");
        bind(&mut w, 0, 2, "");
        let id = |w: &World, t: usize| w.tribes[t].id;
        let (a, b, c) = (id(&w, 0), id(&w, 1), id(&w, 2));
        assert_eq!((peace(&w, a, b), peace(&w, b, a), peace(&w, b, c)), (0.0, 0.0, KEPT_PEACE));
        let (from, to) = (w.tribes[1].chief.unwrap(), w.tribes[0].chief.unwrap());
        pay(&mut w, 1, 0);
        assert!((w.sim(from).store - 100.0 * (1.0 - SHARE)).abs() < 1e-3);
        assert!((w.sim(to).store - 100.0 * (1.0 + SHARE * (1.0 - LOST))).abs() < 1e-3);
        assert!(!could_bind(&w, 1, 0), "a tributary can't ask its overlord");
        // Their own tributaries come along when a people is conquered.
        inherit(&mut w, a, c);
        assert_eq!(w.tribes[1].pays_to.unwrap().to, c);
        assert!(w.tribes[2].pays_to.is_none(), "nobody pays themselves");
    }

    #[test]
    fn raiders_from_far_off_take_nobodys_tributary() {
        for reach in [false, true] {
            let (mut far, mut near) = (0, 0);
            for seed in 0..40 {
                let mut w = world(seed);
                w.cfg.within_reach = reach;
                // The first two share a border. The third lives at the other end of the land.
                let last = w.land.len() - 1;
                w.land.owner.iter_mut().for_each(|o| *o = crate::land::NO_OWNER);
                for (t, c) in [(0, 0), (1, 1), (2, last)] {
                    w.tribes[t].cells = vec![c];
                    w.land.owner[c] = w.tribes[t].id;
                }
                let a = w.tribes[0].id;
                beaten(&mut w, 0, 1, 3.0);
                near += (w.tribes[1].pays_to.map(|p| p.to) == Some(a)) as u32;
                w.tribes[1].pays_to = Some(Bond { to: a, since: 0, paid: 0.0 });
                beaten(&mut w, 2, 1, 3.0);
                far += (w.tribes[1].pays_to.map(|p| p.to) != Some(a)) as u32;
            }
            assert!(near > 10, "{near}");
            assert_eq!(far > 0, !reach, "{far}");
        }
    }

    #[test]
    fn tribute_waits_for_a_living_chief() {
        for living in [false, true] {
            let mut w = world(1);
            w.cfg.living_lord = living;
            bind(&mut w, 0, 1, "");
            let (from, to) = (w.tribes[1].chief.unwrap(), w.tribes[0].chief.unwrap());
            w.kill(to, crate::sim::DeathCause::Raid);
            pay(&mut w, 1, 0);
            assert_eq!(w.sim(from).store == 100.0, living, "the tributary paid a dead chief");
            assert_eq!(w.sim(to).store == 100.0, living);
        }
    }

    #[test]
    fn an_overlord_nearby_helps_to_defend() {
        let mut w = world(2);
        for t in 0..2 {
            for id in w.tribes[t].members.clone() {
                w.sim_mut(id).camp = t;
            }
        }
        let foe = w.tribes[2].id;
        assert_eq!(help(&w, foe, 1), 0.0);
        bind(&mut w, 0, 1, "");
        assert!(help(&w, foe, 1) > 0.0);
        let came = defenders(&mut w, foe, 1, Some(1));
        assert_eq!((came.len(), came[0].tribe), (1, w.tribes[0].id));
        assert!(!came[0].fighters.is_empty() && came[0].fighters.iter().all(|id| w.tribes[0].members.contains(id)));
        let lord = w.tribes[0].id;
        assert!(w.relation(lord, foe) < 0.0);
        assert!(defenders(&mut w, lord, 1, Some(1)).is_empty(), "not against themselves");
    }

    #[test]
    fn a_tributary_strong_enough_stops_paying() {
        let (mut weak, mut strong) = (0, 0);
        for seed in 0..100 {
            for (few, count) in [(1, &mut weak), (0, &mut strong)] {
                let mut w = world(seed);
                bind(&mut w, 0, 1, "");
                // Hardly anyone is left on one side.
                let chief = w.tribes[few].chief.unwrap();
                w.tribes[few].members.retain(|&m| m == chief);
                *count += defies(&mut w, 1, 0) as u32;
            }
        }
        assert_eq!(weak, 0);
        assert!(strong > 0);
    }

    /// Tribe 0 is the overlord of tribe 1, and everyone camps close together.
    /// The overlord is far too strong to be refused, or hardly there at all.
    fn levy_world(seed: u64, feared: bool) -> World {
        let mut w = world(seed);
        for t in 0..3 {
            for id in w.tribes[t].members.clone() {
                w.sim_mut(id).camp = t;
                w.sim_mut(id).sits_out = false;
            }
        }
        bind(&mut w, 0, 1, "");
        let few = if feared { 1 } else { 0 };
        let chief = w.tribes[few].chief.unwrap();
        let others: Vec<SimId> = w.tribes[few].members.iter().copied().filter(|&id| id != chief && w.sim(id).is_adult()).take(2).collect();
        w.tribes[few].members.retain(|m| *m == chief || feared && others.contains(m));
        w
    }

    #[test]
    fn tributaries_fight_for_a_feared_overlord() {
        let (mut attacked, mut defended) = (0, 0);
        for seed in 0..40 {
            let mut w = levy_world(seed, true);
            let (lord, vassal, foe) = (w.tribes[0].id, w.tribes[1].id, w.tribes[2].id);
            // Nothing makes them refuse someone that much stronger.
            assert!(defence(&w, 0) >= NEVER_FIGHT * defence(&w, 1));
            w.shift_relation(lord, vassal, -1.0);
            w.shift_relation(vassal, foe, 1.0);
            assert_eq!(refusal(&w, 1, lord, defence(&w, 0), foe), 0.0);
            let strong = defence(&w, 0);
            let expected = levy_help(&w, lord, strong, foe, 2);
            assert!(expected > 0.0 && help(&w, foe, 0) > 0.0);
            // It can be asked while the overlord is the active tribe.
            w.activate(0);
            assert_eq!(levy_help(&w, lord, strong, foe, 2), expected);
            w.activate(0);
            for defending in [false, true] {
                let came = if defending { defenders(&mut w, foe, 0, Some(0)) } else { call_attackers(&mut w, 0, foe, 2) };
                assert!(came.iter().all(|x| x.tribe == vassal && x.fighters.iter().all(|id| w.tribes[1].members.contains(id))));
                *(if defending { &mut defended } else { &mut attacked }) += count(&came);
                assert!(count(&came) > 0 && w.relation(vassal, foe) < 1.0);
            }
            assert_eq!((w.stats.tribute.answered, w.stats.tribute.refused), (2, 0));
            assert!(w.tribes[1].pays_to.is_some());
            assert_eq!((w.stats.tribute.defended, w.stats.tribute.helpers), (0, 0), "those count overlords");
        }
        assert!(attacked > 0 && defended > 0);
    }

    #[test]
    fn an_organized_overlords_summons_brings_more_of_its_tributary() {
        let run = |enabled| {
            (0..80).map(|seed| {
                let mut w = levy_world(seed, true);
                (w.cfg.war_scale, w.cfg.advanced_tech) = (enabled, true);
                let chief = w.tribes[0].chief.unwrap();
                w.learn(chief, tech::with(&[Tech::Writing, Tech::Bureaucracy, Tech::Coinage]));
                w.tribes[0].state.regime = statecraft::Regime::Council;
                w.tribes[0].records = 1.0;
                w.tribes[1].customs[culture::DIVISION] = 0.0;
                let foe = w.tribes[2].id;
                count(&call_attackers(&mut w, 0, foe, 1))
            }).sum::<u32>()
        };
        assert!(run(true) > run(false));
    }

    #[test]
    fn an_overlord_in_the_league_faces_one_capped_casualty_roll() {
        use crate::tech::Artifact;

        for seed in 0..24 {
            let mut w = world(seed);
            w.cfg.statecraft = true;
            w.cfg.war_scale = false;
            w.cfg.lifetimes = false;
            let victim = w.tribes[0].chief.unwrap();
            let (lord, vassal, foe) = (w.tribes[0].id, w.tribes[1].id, w.tribes[2].id);
            w.tribes[0].members.retain(|&id| id == victim);
            w.tribes[0].customs[culture::DIVISION] = 0.0;
            w.sim_mut(victim).role = Some(specialists::Role::Fighter);
            w.sim_mut(victim).camp = 0;
            bind(&mut w, 0, 1, "");
            w.alliances.push(statecraft::Alliance { members: vec![lord, vassal], against: foe, since: 0 });
            let rng = w.rng.clone();
            let duplicated: Vec<_> = defenders(&mut w, foe, 1, Some(0)).into_iter().flat_map(|a| a.fighters).collect();
            assert_eq!(duplicated, [victim, victim]);
            w.rng = rng;
            w.cfg.war_scale = true;
            let distinct: Vec<_> = defenders(&mut w, foe, 1, Some(0)).into_iter().flat_map(|a| a.fighters).collect();
            assert_eq!(distinct, [victim]);
            let armed = w.tribes[2].members.clone();
            for &id in &armed {
                w.sim_mut(id).goods[Artifact::SteelWeapon as usize] = 1;
            }
            let died = w.rng.clone().gen_bool(0.45);
            assert!(intertribal::battle(&mut w, &armed, &duplicated, (1.0, 1.0), (1.0, 0.0), (0.0, 1.0, None), ("in battle", None)));
            assert_eq!(w.stats.hosts.fighters, armed.len() as u64 + 1);
            assert_eq!(!w.sim(victim).alive, died, "seed {seed}");
        }
    }

    #[test]
    fn a_committed_attacker_is_not_counted_as_a_defender() {
        let mut w = world(1);
        w.cfg.statecraft = true;
        w.cfg.war_scale = true;
        let fighter = w.tribes[0].chief.unwrap();
        let (ally, defender, foe) = (w.tribes[0].id, w.tribes[1].id, w.tribes[2].id);
        w.tribes[0].members.retain(|&id| id == fighter);
        w.tribes[0].customs[culture::DIVISION] = 0.0;
        w.sim_mut(fighter).role = Some(specialists::Role::Fighter);
        w.sim_mut(fighter).camp = 0;
        w.alliances.push(statecraft::Alliance { members: vec![ally, defender], against: foe, since: 0 });
        let helpers = defenders_against(&mut w, foe, 1, Some(0), &[fighter]);
        assert!(helpers.is_empty());
        assert_eq!(w.stats.statecraft.helpers, 0);
        assert_eq!(w.stats.statecraft.defended, 0);
        assert_eq!(power(&w, &helpers), 0.0);

        w.cfg.war_scale = false;
        let legacy = defenders_against(&mut w, foe, 1, Some(0), &[fighter]);
        assert_eq!(legacy.iter().flat_map(|a| a.fighters.iter().copied()).collect::<Vec<_>>(), [fighter]);
    }

    #[test]
    fn a_call_refused_ends_the_bond() {
        let mut refused = 0;
        for seed in 0..60 {
            let mut w = levy_world(seed, false);
            let (lord, vassal, foe) = (w.tribes[0].id, w.tribes[1].id, w.tribes[2].id);
            let before = w.chronicle.len();
            if seed % 2 == 0 {
                call_attackers(&mut w, 0, foe, 2);
            } else {
                defenders(&mut w, foe, 0, Some(0));
            }
            assert_eq!(w.stats.tribute.refused + w.stats.tribute.answered, 1);
            assert_eq!(w.tribes[1].pays_to.is_none(), w.stats.tribute.refused == 1);
            if w.stats.tribute.refused == 1 {
                refused += 1;
                assert_eq!(w.relation(lord, vassal), -DEFIED);
                assert_eq!(w.chronicle.len(), before + 1);
                let e = w.chronicle.last().unwrap();
                assert!(e.rank == 2 && e.tribe == vassal && e.kind == ChronicleKind::War);
                let (who, foe_name, lord_name) = (speaker(&w, 1), people(foe), people(lord));
                let what = if seed % 2 == 0 { format!("fight the {foe_name} for the {lord_name}") } else { format!("help the {lord_name} against the {foe_name}") };
                assert_eq!(e.text, format!("{who} refused to {what}, and stopped paying the {lord_name} tribute"));
                assert_eq!(count(&call_attackers(&mut w, 0, foe, 2)), 0, "nobody is left to call");
            }
        }
        assert!((3..57).contains(&refused), "{refused}");
    }

    #[test]
    fn pride_hunger_grudges_and_friends_make_refusal_likelier() {
        let mut w = levy_world(1, false);
        let (lord, vassal, foe) = (w.tribes[0].id, w.tribes[1].id, w.tribes[2].id);
        let chance = |w: &World| refusal(w, 1, lord, defence(w, 0), foe);
        let mut last = chance(&w);
        let mut grew = |w: &World| {
            let now = chance(w);
            assert!(now > last, "{now} after {last}");
            last = now;
        };
        let chief = w.tribes[1].chief.unwrap();
        w.sim_mut(chief).traits.set(Trait::Ambition, 70.0);
        grew(&w);
        for id in w.tribes[1].members.clone() {
            w.sim_mut(id).starvation = 0.2;
        }
        grew(&w);
        w.shift_relation(lord, vassal, -0.2);
        grew(&w);
        w.shift_relation(vassal, foe, 0.2);
        grew(&w);
    }

    #[test]
    fn kin_of_the_foe_are_likelier_to_refuse() {
        let mut w = levy_world(1, false);
        let (lord, vassal, foe) = (w.tribes[0].id, w.tribes[1].id, w.tribes[2].id);
        let strong = defence(&w, 0);
        let mut ancestry = w.tribes[2].mean_ancestry;
        ancestry.fill(0.0);
        ancestry[0] = 1.0;
        w.tribes[2].mean_ancestry = ancestry;
        ancestry.rotate_right(1);
        w.tribes[1].mean_ancestry = ancestry;
        assert_eq!(relatedness_by_id(&w, vassal, foe), 0.0);
        let (strangers, levy, guard) = (refusal(&w, 1, lord, strong, foe), levy_help(&w, lord, strong, foe, 2), help(&w, foe, 0));
        w.tribes[1].mean_ancestry = w.tribes[2].mean_ancestry;
        let kinship = relatedness_by_id(&w, vassal, foe);
        assert!(kinship > 0.0);
        let kin = refusal(&w, 1, lord, strong, foe);
        assert!((kin / strangers - (1.0 + KIN * kinship)).abs() < 1e-4, "{kin} {strangers}");
        let (kin_levy, kin_guard) = (levy_help(&w, lord, strong, foe, 2), help(&w, foe, 0));
        assert!(kin_levy < levy && kin_guard < guard);
        // The foe is the active tribe when it weighs up who would come.
        w.activate(2);
        assert!(w.tribe_index(foe).is_none());
        assert_eq!(relatedness_by_id(&w, vassal, foe), kinship);
        assert_eq!((refusal(&w, 1, lord, strong, foe), help(&w, foe, 0)), (kin, kin_guard));
    }

    #[test]
    fn whoever_answers_a_call_sends_somebody() {
        let mut alone = 0;
        for seed in 0..60 {
            let mut w = levy_world(seed, true);
            // Only one of them can fight at all, and usually wouldn't turn out.
            let one = near(&w, 1, 2, LEVY_REACH)[0];
            for id in w.tribes[1].members.clone() {
                w.sim_mut(id).sits_out = id != one;
            }
            let foe = w.tribes[2].id;
            let came = if seed % 2 == 0 { call_attackers(&mut w, 0, foe, 2) } else { defenders(&mut w, foe, 0, Some(0)) };
            let t = &w.stats.tribute;
            assert_eq!((t.answered, t.refused, t.levied_attack + t.levied_defence), (1, 0, 1));
            assert_eq!(came.iter().map(|x| x.fighters.clone()).collect::<Vec<_>>(), [vec![one]]);
            assert!(w.relation(w.tribes[1].id, foe) < 0.0);
            alone += turn_out(&mut w, 1, 2, LEVY_REACH, HELP).is_empty() as u32;
        }
        assert!(alone > 0);
        // Nobody asks people of whom custom lets none fight.
        let mut w = levy_world(1, true);
        w.tribes[1].customs[culture::DIVISION] = 1.0;
        let (women, foe) = (w.tribes[1].members.iter().copied().filter(|&id| w.sim(id).is_female()).collect::<Vec<_>>(), w.tribes[2].id);
        w.tribes[1].members = women;
        assert!(w.tribes[1].members.iter().any(|&id| w.sim(id).is_adult()));
        assert!(call_attackers(&mut w, 0, foe, 2).is_empty());
        assert_eq!((w.stats.tribute.answered, w.stats.tribute.refused), (0, 0));
    }

    #[test]
    fn priests_answer_no_call() {
        for seed in 0..20 {
            let mut w = levy_world(seed, true);
            let (lord, foe, strong) = (w.tribes[0].id, w.tribes[2].id, defence(&w, 0));
            let one = near(&w, 1, 2, LEVY_REACH)[0];
            let levy = levy_help(&w, lord, strong, foe, 2);
            for id in w.tribes[1].members.clone() {
                w.sim_mut(id).role = (id != one).then_some(specialists::Role::Priest);
            }
            assert_eq!(near(&w, 1, 2, LEVY_REACH), [one]);
            assert!(levy_help(&w, lord, strong, foe, 2) < levy);
            let came = if seed % 2 == 0 { call_attackers(&mut w, 0, foe, 2) } else { defenders(&mut w, foe, 0, Some(0)) };
            assert_eq!(came.iter().flat_map(|x| x.fighters.clone()).collect::<Vec<_>>(), [one]);
            // Nor does an overlord's priest help to defend a tributary.
            for id in w.tribes[0].members.clone() {
                w.sim_mut(id).role = Some(specialists::Role::Priest);
            }
            assert!(defenders(&mut w, foe, 1, Some(0)).is_empty());
        }
    }

    #[test]
    fn the_chronicle_lists_allies_and_tells_overlords_from_tributaries() {
        let mut w = world(8);
        let allies = |ids: &[u32]| ids.iter().map(|&tribe| Allies { tribe, fighters: vec![0] }).collect::<Vec<_>>();
        let (a, b) = (w.tribes[0].id, w.tribes[1].id);
        let (x, y) = (people(a), people(b));
        assert_eq!(beside(&w, a, &[], b, &[]), "");
        assert_eq!(beside(&w, a, &allies(&[7]), b, &[]), format!(". The {{t7}} fought for the {x}"));
        assert_eq!(beside(&w, a, &allies(&[7, 8]), b, &[]), format!(". The {{t7}} and the {{t8}} fought for the {x}"));
        assert_eq!(beside(&w, a, &allies(&[7, 8, 9]), b, &[]), format!(". The {{t7}}, the {{t8}} and the {{t9}} fought for the {x}"));
        assert_eq!(beside(&w, a, &[], b, &allies(&[7, 8, 9])), format!(". The {{t7}}, the {{t8}} and the {{t9}} helped to defend the {y}"));
        w.tribes[1].pays_to = Some(Bond { to: 7, since: 0, paid: 0.0 });
        assert_eq!(beside(&w, a, &[], b, &allies(&[7])), format!(". The {{t7}}, overlords of the {y}, helped to defend them"));
        assert_eq!(
            beside(&w, a, &[], b, &allies(&[7, 8])),
            format!(". The {{t7}}, overlords of the {y}, helped to defend them, as did the {{t8}}")
        );
        assert_eq!(beside(&w, a, &[], b, &allies(&[8])), format!(". The {{t8}} helped to defend the {y}"));
    }

    #[test]
    fn nobody_is_called_out_of_reach_or_without_camps_a_chief_or_tributaries() {
        type Change = fn(&mut World);
        let far: Change = |w| {
            for id in w.tribes[1].members.clone() {
                w.sim_mut(id).camp = w.land.len() - 1;
            }
        };
        let campless: Change = |w| {
            w.cfg.camps = false;
            for s in &mut w.sims {
                s.camp = camp::NO_CAMP;
            }
        };
        let no_tributaries: Change = |w| w.cfg.tributaries = false;
        let leaderless: Change = |w| w.tribes[0].chief = None;
        for (change, estimated) in [(far, true), (campless, true), (no_tributaries, true), (leaderless, false)] {
            let mut w = levy_world(3, false);
            change(&mut w);
            let (lord, foe, rng, events) = (w.tribes[0].id, w.tribes[2].id, w.rng.clone(), w.chronicle.len());
            assert_eq!(help(&w, foe, 0), 0.0);
            // Only a chief leading a war asks for the other estimate at all.
            assert!(!estimated || levy_help(&w, lord, defence(&w, 0), foe, 2) == 0.0);
            assert!(call_attackers(&mut w, 0, foe, 2).is_empty() && defenders(&mut w, foe, 0, Some(0)).is_empty());
            assert_eq!((w.stats.tribute.answered, w.stats.tribute.refused), (0, 0));
            assert!(w.rng == rng && w.chronicle.len() == events && w.tribes[1].pays_to.is_some());
        }
    }

    #[test]
    fn nobody_fights_on_both_sides() {
        let mut w = levy_world(4, true);
        let (lord, vassal, foe) = (w.tribes[0].id, w.tribes[1].id, w.tribes[2].id);
        assert!(call_attackers(&mut w, 0, vassal, 1).is_empty(), "a tributary isn't called against itself");
        assert!(defenders(&mut w, vassal, 0, Some(0)).is_empty());
        // Tribe 0 pays tribe 2 as well: both of its neighbours come to defend it.
        bind(&mut w, 2, 0, "");
        let mut seen = std::collections::HashSet::new();
        for x in defenders(&mut w, u32::MAX - 1, 0, Some(0)) {
            assert!(x.tribe != lord && (x.tribe == vassal || x.tribe == foe));
            assert!(x.fighters.into_iter().all(|id| seen.insert(id)));
        }
        assert!(!seen.is_empty());
    }

    #[test]
    fn the_fallen_sour_a_tributary_on_its_overlord() {
        let mut w = levy_world(5, true);
        let (lord, vassal, other) = (w.tribes[0].id, w.tribes[1].id, w.tribes[2].id);
        let fighters: Vec<SimId> = w.tribes[1].members[..2].to_vec();
        let helpers = Allies { tribe: other, fighters: vec![w.tribes[2].members[0]] };
        let allies = [Allies { tribe: vassal, fighters: fighters.clone() }, helpers];
        served(&mut w, lord, &allies);
        assert!((w.relation(lord, vassal) + LEVIED).abs() < 1e-6);
        assert_eq!(w.relation(lord, other), 0.0, "only tributaries mind");
        w.kill(fighters[0], crate::sim::DeathCause::Raid);
        served(&mut w, lord, &allies);
        assert!((w.relation(lord, vassal) + 2.0 * LEVIED + 0.5 * BLED).abs() < 1e-6);
    }

    #[test]
    fn a_small_share_of_the_spoils_goes_home() {
        for leaderless in [false, true] {
            let mut w = levy_world(6, true);
            for s in &mut w.sims {
                (s.store, s.grain, s.patron) = (0.0, 0.0, None);
            }
            let (from, chief) = (w.tribes[2].members[0], w.tribes[1].chief.unwrap());
            (w.sim_mut(from).store, w.sim_mut(from).grain) = (6.0, 4.0);
            let fighters: Vec<SimId> = w.tribes[1].members.iter().copied().filter(|&id| id != chief).take(2).collect();
            if leaderless {
                w.kill(chief, crate::sim::DeathCause::Raid);
            }
            let allies = [Allies { tribe: w.tribes[1].id, fighters: fighters.clone() }];
            share_spoils(&mut w, 2, &allies, 8);
            // A quarter of the party.
            let taken = 10.0 * SPOILS * 0.25;
            assert!((w.stats.tribute.spoils - taken).abs() < 1e-4);
            assert!((w.sim(from).store + w.sim(from).grain - 10.0 + taken).abs() < 1e-4);
            let to = if leaderless { fighters.clone() } else { vec![chief] };
            for &id in &to {
                let part = taken * (1.0 - LOST) / to.len() as f32;
                assert!((w.sim(id).store - 0.6 * part).abs() < 1e-4 && (w.sim(id).grain - 0.4 * part).abs() < 1e-4);
            }
            // They carry only so much, and the dead nothing.
            w.sim_mut(from).store = 1000.0;
            w.kill(fighters[0], crate::sim::DeathCause::Raid);
            w.stats.tribute.spoils = 0.0;
            share_spoils(&mut w, 2, &allies, 2);
            assert!((w.stats.tribute.spoils - CARRY).abs() < 1e-3);
        }
    }

    #[test]
    fn conquest_never_makes_a_circle_of_tributaries() {
        let mut w = world(7);
        let (a, b, c) = (w.tribes[0].id, w.tribes[1].id, w.tribes[2].id);
        // a pays b, and b pays c. When a conquers c, b can't pay a.
        bind(&mut w, 1, 0, "");
        bind(&mut w, 2, 1, "");
        inherit(&mut w, c, a);
        assert!(w.tribes[1].pays_to.is_none());
        assert_eq!(lords(&w, a), [b]);
    }
}
