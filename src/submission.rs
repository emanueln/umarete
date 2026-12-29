//! Submission: what an ambitious ruler asks of a weaker neighbour, friend or not.
//!
//! **Asking.** Now and then an ambitious ruler with a seat looks over the neighbours and sends to the
//! one most worth having to say: pay us. They reckon with how much stronger they are than the others and all who
//! would help them, whether they could hold that land, and whether their own people are fit for a
//! war. A loyal ruler is loath to do it to friends, or to those they swore peace with. Nobody asks
//! their own overlord, or those who pay them already.
//!
//! **Answering.** The others give in for fear, as they do when an attack is coming (see `tribute`), more
//! readily to people they get on with. Then they pay tribute like anybody else who does.
//!
//! **Being refused.** It sours things between the two. The ruler marches or lets it rest, by how
//! ambitious they are and how sure of winning, by what the citizens said at their last assembly and
//! by the signs. A war is a war of conquest like any other, and breaks what was sworn. Whoever threatens and then
//! stays at home is thought the less of.
//!
//! **Those who hear of it.** Peoples bound to the one that was threatened, by a treaty, a league or
//! tribute, like the one who did it a little less, whatever came of it.
//!
//! Whoever is played sends no demands but those they choose to (see `living`). When one is sent to them
//! they have a month to answer it, and silence is taken for a refusal.
//!
//! Rolls are on `World::submission_rng`. `--no-submission` turns it off.

use crate::genes::Trait;
use crate::sim::SimId;
use crate::world::{Aim, ChronicleKind, World, people, person};
use crate::{citizens, intertribal, legitimacy, letters, levies, living, omens, ravages, realms, tribute};
use rand::Rng;
use std::collections::{BTreeMap, BTreeSet};

/// Monthly chance that a ruler as ambitious as can be looks over the neighbours, and the ambition from which any do.
const LOOKS: f32 = 0.25;
const AMBITIOUS: f32 = 50.0;
/// Odds from which a ruler thinks of asking, and at which they are as sure of themselves as can be.
const TEMPTED: f32 = 1.5;
const SURE: f32 = 3.0;
/// How far the best of relations hold back a ruler of no loyalty, and how much further the most loyal.
const FRIENDS: f32 = 0.3;
const LOYAL: f32 = 0.6;
/// What is left of the wish to ask it of those they swore peace with, for a ruler of no loyalty and the most loyal.
const SWORN: [f32; 2] = [0.9, 0.2];
/// What is left of it for two years after a lost battle.
const BEATEN: f32 = 0.25;
/// Months before the same ruler asks the same people again.
const AGAIN: u32 = 60;
/// How much readier people give in to the best of friends, and less ready to the worst of enemies.
const WARMTH: f32 = 0.4;
/// How far a refusal sours things, and the demand itself with whoever is bound to those it was made of.
const REFUSED: f32 = 0.3;
const HEARD: f32 = 0.1;
/// Odds past even at which nothing but their own temper keeps a ruler who was refused at home.
const CERTAIN: f32 = 1.5;
/// Prestige and right to the seat it costs to threaten and stay at home.
const SHAME: f32 = 1.0;
const DOUBTED: f32 = 0.03;

/// A demand that somebody who is played has yet to answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Demand {
    pub by: u32,
    pub on: u32,
    pub ruler: SimId,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// Who last asked it of whom and when, by the peoples' ids.
    pub asked: BTreeMap<(u32, u32), (u32, SimId)>,
    pub waiting: Vec<Demand>,
    /// Those who were refused and sat down before the others' walls.
    pub at_walls: BTreeSet<(u32, u32)>,
}

/// What came of it, over a run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// Demands sent, those of them to people on good terms and to people peace was sworn with.
    pub asked: u32,
    pub of_friends: u32,
    pub of_sworn: u32,
    pub gave_in: u32,
    /// Those of them that had paid someone else until then.
    pub changed_hands: u32,
    pub refused: u32,
    /// Rulers who marched when they were refused, those the signs kept at home, and those who thought better of it.
    pub marched: u32,
    pub signs: u32,
    pub backed_down: u32,
    /// Peoples conquered in those wars, at once or by siege.
    pub won: u32,
    /// Times a people bound to the one that was asked thought the worse of the other for it.
    pub heard: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.submission && world.cfg.tributaries
}

/// Whether tribe `a` was refused by tribe `b` this very month, and asks no second time on the way there.
pub(crate) fn just_asked(world: &World, a: usize, b: usize) -> bool {
    on(world) && world.submission.asked.get(&(world.tribes[a].id, world.tribes[b].id)).is_some_and(|x| x.0 == world.month)
}

/// Whether a demand by the people `by` still waits for an answer from the people `of`.
pub(crate) fn waits(world: &World, by: u32, of: u32) -> bool {
    world.submission.waiting.iter().any(|d| (d.by, d.on) == (by, of))
}

/// A month of it. All tribes are in their places.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    walls(world);
    for d in std::mem::take(&mut world.submission.waiting) {
        unanswered(world, d);
    }
    for a in 0..world.tribes.len() {
        let Some(ruler) = seated(world, a) else { continue };
        let drive = ((world.sim(ruler).t(Trait::Ambition) - AMBITIOUS) / (100.0 - AMBITIOUS)).clamp(0.0, 1.0);
        if drive == 0.0 || living::is(world, ruler) || !world.submission_rng.gen_bool((LOOKS * drive) as f64) {
            continue;
        }
        let Some((b, odds, wish)) = choice(world, a, ruler) else { continue };
        if world.submission_rng.gen_bool(wish.clamp(0.0, 1.0) as f64) {
            demand(world, a, b, ruler, odds);
        }
    }
}

/// The ruler of tribe `a`, if they have a seat to rule from and a people with roots in the ground.
fn seated(world: &World, a: usize) -> Option<SimId> {
    let t = &world.tribes[a];
    let ruler = t.chief.filter(|&c| world.sim(c).alive)?;
    ((!world.cfg.realms || t.realm.seat.is_some()) && !t.members.is_empty() && realms::rooted(world, t)).then_some(ruler)
}

/// The neighbour that the ruler of tribe `a` would most like to have under them, the odds against it, and how much they want it.
fn choice(world: &World, a: usize, ruler: SimId) -> Option<(usize, f32, f32)> {
    let id = world.tribes[a].id;
    let ready = calm(world, a) * levies::season(world, a) as f32;
    let home = intertribal::muster_ground(world, a);
    let mut best: Option<(usize, f32, f32)> = None;
    for b in intertribal::neighbours_of(world, a) {
        let them = world.tribes[b].id;
        let lately = world.submission.asked.get(&(id, them)).is_some_and(|&(at, by)| by == ruler && world.month < at + AGAIN);
        if lately || waits(world, id, them) || !tribute::could_bind(world, a, b) || intertribal::over_sea(world, ruler, &home, b, intertribal::Attack::Conquest) {
            continue;
        }
        // Whoever couldn't go to war now threatens nobody with it.
        let Ok((_, _, odds)) = intertribal::estimate(world, a, b, ruler, Aim::Conquest, 0.0) else { continue };
        let wish = wish(world, a, b, ruler, odds) * ready;
        if wish > 0.0 && best.is_none_or(|x| wish > x.2) {
            best = Some((b, odds, wish));
        }
    }
    best
}

/// How much the ruler of tribe `a` would like tribe `b` to pay them, at such odds.
fn wish(world: &World, a: usize, b: usize, ruler: SimId, odds: f32) -> f32 {
    let (id, them) = (world.tribes[a].id, world.tribes[b].id);
    let loyal = world.sim(ruler).t(Trait::Loyalty) / 100.0;
    let sure = ((odds - TEMPTED) / (SURE - TEMPTED)).clamp(0.0, 1.0);
    let friends = 1.0 - world.relation(id, them).max(0.0) * (FRIENDS + LOYAL * loyal);
    let sworn = if letters::sworn(world, id, them).is_some() { SWORN[0] + (SWORN[1] - SWORN[0]) * loyal } else { 1.0 };
    sure * friends * sworn * realms::prize(world, &world.tribes[a], b) * intertribal::leanings(world, a, b) as f32
}

/// How far hunger, the last war and a lost battle leave tribe `a` free to think of another.
fn calm(world: &World, a: usize) -> f32 {
    let t = &world.tribes[a];
    let hunger = tribute::hunger(world, a);
    let weary = if ravages::on(world) { ravages::war_weariness(world, t.id, hunger, 0.0) as f32 } else { 1.0 };
    (1.0 - hunger) * weary * if world.month < t.realm.beaten_until { BEATEN } else { 1.0 }
}

/// The ruler of tribe `a` sends to tribe `b`.
fn demand(world: &mut World, a: usize, b: usize, ruler: SimId, odds: f32) {
    let (id, them) = (world.tribes[a].id, world.tribes[b].id);
    world.submission.asked.insert((id, them), (world.month, ruler));
    let (friends, sworn) = (world.relation(id, them) > 0.0, letters::sworn(world, id, them).is_some());
    let bound = bound_to(world, them, id);
    let t = &mut world.stats.submission;
    t.asked += 1;
    t.of_friends += friends as u32;
    t.of_sworn += sworn as u32;
    t.heard += bound.len() as u32;
    for x in bound {
        world.shift_relation(x, id, -HEARD);
    }
    if living::demanded(world, a, b) {
        world.submission.waiting.push(Demand { by: id, on: them, ruler });
        return;
    }
    let chance = gives_in(world, a, b, odds);
    if world.submission_rng.gen_bool(chance as f64) {
        submits(world, a, b);
    } else {
        refused(world, a, b, ruler, odds);
    }
}

/// Peoples bound to `them` by a treaty, a league or tribute, other than `by`.
fn bound_to(world: &World, them: u32, by: u32) -> BTreeSet<u32> {
    let mut bound: BTreeSet<u32> = world.treaties.iter().filter(|t| t.between.contains(&them)).flat_map(|t| t.between).collect();
    bound.extend(world.alliances.iter().filter(|l| l.members.contains(&them)).flat_map(|l| l.members.iter().copied()));
    for t in &world.tribes {
        match t.pays_to {
            Some(p) if p.to == them => bound.insert(t.id),
            Some(p) if t.id == them => bound.insert(p.to),
            _ => false,
        };
    }
    bound.retain(|&x| x != them && x != by && world.tribe_index(x).is_some_and(|t| !world.tribes[t].members.is_empty()));
    bound
}

/// How likely tribe `b` is to give in to `a` at such odds, which reckon with whoever would come to help it.
fn gives_in(world: &World, a: usize, b: usize, odds: f32) -> f32 {
    let relation = world.relation(world.tribes[a].id, world.tribes[b].id);
    (tribute::fear(world, a, b, odds) * (1.0 + WARMTH * relation)).clamp(0.0, 1.0)
}

/// Tribe `b` gives in, and pays from now on.
pub(crate) fn submits(world: &mut World, a: usize, b: usize) {
    let (id, them) = (world.tribes[a].id, world.tribes[b].id);
    world.submission.waiting.retain(|d| (d.by, d.on) != (id, them));
    let had = world.tribes[b].pays_to.is_some() as u32;
    world.stats.submission.gave_in += 1;
    world.stats.submission.changed_hands += had;
    let who = world.tribes[a].chief.map_or("they".into(), person);
    tribute::bind(world, a, b, &format!("when {who} demanded it of them"));
    // `tribute` counts only those who gave in on the eve of an attack or after one.
    world.stats.tribute.changed_hands -= had;
}

/// Someone who is played let a demand lie. If things are still as they were, that is an answer too.
fn unanswered(world: &mut World, d: Demand) {
    let (Some(a), Some(b)) = (world.tribe_index(d.by), world.tribe_index(d.on)) else { return };
    if world.tribes[a].chief != Some(d.ruler) || !world.sim(d.ruler).alive || world.tribes[b].members.is_empty() || !tribute::could_bind(world, a, b) {
        return;
    }
    // They look again at how things stand. Whoever can't go to war by now has no odds to speak of.
    let odds = intertribal::estimate(world, a, b, d.ruler, Aim::Conquest, 0.0).map_or(0.0, |x| x.2);
    world.submission.asked.insert((d.by, d.on), (world.month, d.ruler));
    refused(world, a, b, d.ruler, odds);
}

/// How likely a ruler who was refused is to march, at such odds: the citizens have their say in it, and hunger and
/// the last war.
fn marches(world: &World, a: usize, ruler: SimId, odds: f32) -> f32 {
    let ambition = world.sim(ruler).t(Trait::Ambition) / 100.0;
    let weary = if ravages::on(world) { ravages::war_weariness(world, world.tribes[a].id, tribute::hunger(world, a), 0.0) } else { 1.0 };
    (ambition * ((odds - 1.0) / CERTAIN).clamp(0.0, 1.0) * (citizens::war(world, a) * weary) as f32).clamp(0.0, 1.0)
}

/// Tribe `b` won't pay, and the ruler of tribe `a` goes to war over it or doesn't.
fn refused(world: &mut World, a: usize, b: usize, ruler: SimId, odds: f32) {
    let (id, them) = (world.tribes[a].id, world.tribes[b].id);
    world.stats.submission.refused += 1;
    world.shift_relation(id, them, -REFUSED);
    let chance = marches(world, a, ruler, odds);
    let goes = chance > 0.0 && world.submission_rng.gen_bool(chance as f64);
    // The gods may say no.
    world.activate(a);
    let called_off = goes && omens::before_war(world, ruler);
    if !goes {
        world.stats.submission.backed_down += 1;
        legitimacy::sign(world, -DOUBTED);
        let s = world.sim_mut(ruler);
        s.prestige = (s.prestige - SHAME).max(0.0);
    }
    world.activate(a);
    let refuses = world.tribes[b].chief.filter(|&c| world.sim(c).alive).map_or("they".into(), person);
    let tail = match (goes, called_off) {
        (false, _) => ". Nothing came of it, and people thought the less of whoever had threatened",
        (true, true) => ". There was to be war, but the signs were against it",
        (true, false) => ". So it was to be war",
    };
    let text = format!("{} demanded that the {} pay the {} tribute, and {refuses} sent the messengers home with nothing{tail}", person(ruler), people(them), people(id));
    world.chronicle(ChronicleKind::War, 2, id, text);
    if called_off {
        world.stats.submission.signs += 1;
        return;
    }
    if !goes {
        return;
    }
    let before = (world.stats.conquests, world.stats.sieges.laid);
    if intertribal::lead(world, a, b, ruler, Aim::Conquest, 0.0).is_ok() {
        world.stats.submission.marched += 1;
        world.stats.submission.won += (world.stats.conquests > before.0) as u32;
        if world.stats.sieges.laid > before.1 {
            world.submission.at_walls.insert((id, them));
        }
    }
}

/// Sieges over a refusal that have come to an end: a people that is gone the same month was taken.
fn walls(world: &mut World) {
    let over = |&(by, on): &(u32, u32)| !world.sieges.iter().any(|s| s.by == by && s.on == on);
    let ended: Vec<(u32, u32)> = world.submission.at_walls.iter().copied().filter(over).collect();
    for x in ended {
        world.submission.at_walls.remove(&x);
        let gone = world.tribe_index(x.1).is_none_or(|b| world.tribes[b].members.is_empty());
        world.stats.submission.won += gone as u32;
    }
}

// ---- Reports ----

/// Yearly snapshot for CSV export: so many of each since the beginning.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub tally: Tally,
}

pub(crate) const CSV_HEAD: &str = ",submission_demands,submission_given,submission_refused,submission_wars,submission_won";

impl Year {
    pub(crate) fn csv(&self) -> String {
        let t = &self.tally;
        format!(",{},{},{},{},{}", t.asked, t.gave_in, t.refused, t.marched, t.won)
    }
}

/// Once a year: what was asked by or of peoples that are gone is forgotten.
pub(crate) fn year(world: &mut World) {
    let there: BTreeSet<u32> = world.tribes.iter().map(|t| t.id).collect();
    world.submission.asked.retain(|(a, b), _| there.contains(a) && there.contains(b));
}

pub(crate) fn year_row(world: &World) -> Year {
    Year { tally: world.stats.submission }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.submission;
    format!(
        "Submission: rulers demanded tribute of a weaker neighbour {} times, {} of them of people they got on with and {} of people they had sworn peace with; {} gave in ({} had paid someone else) and {} refused; over that {} went to war and conquered {}, {} stayed at home for the signs and {} thought better of it; friends of the threatened took it amiss {} times",
        t.asked, t.of_friends, t.of_sworn, t.gave_in, t.changed_hands, t.refused, t.marched, t.won, t.signs, t.backed_down, t.heard
    )
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    let s = &world.submission;
    for (&(a, b), &(at, by)) in &s.asked {
        [a, b, at, by].into_iter().for_each(&mut mix);
    }
    for d in &s.waiting {
        [d.by, d.on, d.ruler].into_iter().for_each(&mut mix);
    }
    for &(a, b) in &s.at_walls {
        [a, b].into_iter().for_each(&mut mix);
    }
    let draws = world.submission_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// Three peoples side by side, each in one camp with a chief and fields. The first is strong and its ruler as
    /// ambitious as can be; of the second only `few` are left. All get on.
    fn world(seed: u64, few: usize) -> World {
        let cfg = Config { grid: 8, founding_tribes: 3, starting_population: 40, realms: true, submission: true, tributaries: true, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        w.submission_rng = rand::SeedableRng::seed_from_u64(seed);
        w.rng = rand::SeedableRng::seed_from_u64(seed);
        let at = w.tribes[0].cells[0];
        let near = w.land.neighbours(at).to_vec();
        let camps = [at, near[0], near[1]];
        w.land.owner.fill(crate::land::NO_OWNER);
        for (t, cell) in camps.into_iter().enumerate() {
            let id = w.tribes[t].id;
            for m in w.tribes[t].members.clone() {
                let s = w.sim_mut(m);
                (s.camp, s.starvation, s.sits_out, s.age) = (cell, 0.0, false, 25 * 12);
                s.traits.set(Trait::Ambition, 50.0);
                s.traits.set(Trait::Loyalty, 50.0);
            }
            w.land.owner[cell] = id;
            w.land.plots[cell] = 4;
            let tribe = &mut w.tribes[t];
            (tribe.cells, tribe.realm.seat, tribe.chief) = (vec![cell], Some(cell), Some(tribe.members[0]));
        }
        w.tribes[1].members.truncate(few);
        let ruler = w.tribes[0].chief.unwrap();
        w.sim_mut(ruler).traits.set(Trait::Ambition, 100.0);
        let ids = [0, 1, 2].map(|t| w.tribes[t].id);
        w.shift_relation(ids[0], ids[1], 0.5);
        w.shift_relation(ids[1], ids[2], 0.5);
        w
    }

    fn odds(w: &World) -> f32 {
        intertribal::estimate(w, 0, 1, w.tribes[0].chief.unwrap(), Aim::Conquest, 0.0).unwrap().2
    }

    fn sworn(w: &mut World, a: usize, b: usize) {
        let (x, y) = (w.tribes[a].id, w.tribes[b].id);
        let sworn_by = [a, b].map(|t| w.tribes[t].chief.unwrap());
        w.treaties.push(letters::Treaty { between: [x.min(y), x.max(y)], since: 0, sworn_by, outlived: false });
    }

    #[test]
    fn a_ruler_wants_a_weak_neighbour_though_they_get_on_and_a_loyal_one_less() {
        let mut w = world(1, 4);
        let ruler = w.tribes[0].chief.unwrap();
        let wants = |w: &World| wish(w, 0, 1, ruler, odds(w));
        let usual = wants(&w);
        assert!(usual > 0.0 && choice(&w, 0, ruler).is_some_and(|x| x.0 == 1));
        w.sim_mut(ruler).traits.set(Trait::Loyalty, 100.0);
        let loyal = wants(&w);
        sworn(&mut w, 0, 1);
        let bound = wants(&w);
        assert!(usual > loyal && loyal > bound && bound > 0.0, "{usual} {loyal} {bound}");
        assert_eq!(wish(&w, 0, 1, ruler, TEMPTED), 0.0, "an even match is left alone");
        // Trouble at home leaves less room for it.
        let rested = calm(&w, 0);
        w.tribes[0].realm.beaten_until = w.month + 1;
        assert!(calm(&w, 0) < rested);
    }

    #[test]
    fn neither_a_tributary_nor_an_overlord_is_asked() {
        for (payer, lord) in [(0, 1), (1, 0)] {
            let mut w = world(1, 4);
            let to = w.tribes[lord].id;
            w.tribes[payer].pays_to = Some(tribute::Bond { to, since: 0, paid: 0.0 });
            let ruler = w.tribes[0].chief.unwrap();
            assert!(choice(&w, 0, ruler).is_none_or(|x| x.0 != 1));
        }
    }

    #[test]
    fn only_an_ambitious_ruler_with_a_seat_ever_asks() {
        for (ambition, seated, asks) in [(100.0, true, true), (50.0, true, false), (100.0, false, false)] {
            let mut asked = 0;
            for seed in 0..60 {
                let mut w = world(seed, 4);
                let ruler = w.tribes[0].chief.unwrap();
                w.sim_mut(ruler).traits.set(Trait::Ambition, ambition);
                if !seated {
                    w.tribes[0].realm.seat = None;
                }
                month(&mut w);
                asked += w.stats.submission.asked;
            }
            assert_eq!(asked > 0, asks, "{ambition} {seated}: {asked}");
        }
    }

    #[test]
    fn the_weak_may_give_in_or_refuse_and_friends_of_theirs_take_it_amiss() {
        let (mut gave, mut marched, mut stayed) = (0, 0, 0);
        for seed in 0..60 {
            let mut w = world(seed, 4);
            sworn(&mut w, 0, 1);
            sworn(&mut w, 1, 2);
            let (id, them, third) = (w.tribes[0].id, w.tribes[1].id, w.tribes[2].id);
            let ruler = w.tribes[0].chief.unwrap();
            w.sim_mut(ruler).prestige = 5.0;
            // A proud chief, and people who hold together.
            let proud = w.tribes[1].chief.unwrap();
            w.sim_mut(proud).traits.set(Trait::Ambition, 100.0);
            w.tribes[1].cohesion = 1.0;
            let odds = odds(&w);
            demand(&mut w, 0, 1, ruler, odds);
            let t = w.stats.submission;
            assert_eq!((t.asked, t.of_friends, t.of_sworn, t.heard, t.gave_in + t.refused), (1, 1, 1, 1, 1));
            assert!(w.relation(id, third) < 0.0);
            // They asked already: no other demand on the way there.
            assert_eq!(w.stats.tribute.asked, 0);
            if t.gave_in == 1 {
                gave += 1;
                assert_eq!(w.tribes[1].pays_to.map(|p| p.to), Some(id));
                assert!(letters::sworn(&w, id, them).is_some() && w.relation(id, them) == 0.5);
                continue;
            }
            assert!(w.relation(id, them) < 0.5);
            if t.marched == 1 {
                marched += 1;
                assert!(letters::sworn(&w, id, them).is_none(), "marching breaks the peace");
                assert_eq!((w.stats.letters.broken, w.stats.conquests + w.stats.conquests_failed), (1, 1));
                assert_eq!(t.won, w.stats.conquests);
            } else {
                stayed += 1;
                assert!(letters::sworn(&w, id, them).is_some());
                assert_eq!((t.backed_down, w.sim(ruler).prestige), (1, 5.0 - SHAME));
            }
        }
        assert!(gave > 0 && marched > 0, "{gave} gave in, {marched} wars, {stayed} at home");
    }

    #[test]
    fn a_ruler_marches_the_sooner_the_surer_and_the_more_ambitious_they_are() {
        let mut w = world(1, 4);
        let ruler = w.tribes[0].chief.unwrap();
        let bold = marches(&w, 0, ruler, 3.0);
        assert!(bold > marches(&w, 0, ruler, 1.5) && marches(&w, 0, ruler, 1.0) == 0.0);
        w.sim_mut(ruler).traits.set(Trait::Ambition, 60.0);
        assert!(bold > marches(&w, 0, ruler, 3.0));
    }

    #[test]
    fn those_on_good_terms_give_in_sooner() {
        let mut w = world(1, 4);
        let (id, them) = (w.tribes[0].id, w.tribes[1].id);
        let friends = gives_in(&w, 0, 1, 2.0);
        w.shift_relation(id, them, -1.5);
        assert!(friends > gives_in(&w, 0, 1, 2.0) && gives_in(&w, 0, 1, 2.0) > 0.0);
        assert_eq!(gives_in(&w, 0, 1, 0.5), 0.0);
    }

    #[test]
    fn silence_is_taken_for_a_refusal() {
        let mut w = world(1, 4);
        let (by, on, ruler) = (w.tribes[0].id, w.tribes[1].id, w.tribes[0].chief.unwrap());
        w.submission.waiting.push(Demand { by, on, ruler });
        assert!(waits(&w, by, on) && !waits(&w, on, by));
        month(&mut w);
        assert_eq!((w.stats.submission.refused, waits(&w, by, on)), (1, false));
        // Whoever comes to the seat after them has asked for nothing.
        let mut w = world(1, 4);
        w.submission.waiting.push(Demand { by, on, ruler: w.tribes[0].members[1] });
        month(&mut w);
        assert_eq!(w.stats.submission.refused, 0);
    }

    #[test]
    fn switched_off_nothing_is_asked_or_drawn() {
        let mut w = world(1, 4);
        w.cfg.submission = false;
        (0..50).for_each(|_| month(&mut w));
        assert_eq!((w.submission_rng.clone(), w.stats.submission, &w.submission), (rand::SeedableRng::seed_from_u64(1), Tally::default(), &State::default()));
    }

    #[test]
    fn csv_columns_match_header() {
        assert_eq!(Year::default().csv().matches(',').count(), CSV_HEAD.matches(',').count());
    }
}
