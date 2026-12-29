//! When a following means to leave, what will the ruler do about it?

use crate::genes::Trait;
use crate::sim::SimId;
use crate::social::Factions;
use crate::world::{ChronicleKind, World, person};
use crate::{civil, culture, household, intertribal, living, politics, realms, sieges, social, violence};
use rand::Rng;
use std::collections::BTreeSet;

/// A quarter of a month's food at each hearth. The ruler keeps a month back.
const GIFT: f32 = 0.25;
const KEEP: f32 = 1.0;
const BITTER: f32 = -0.4;
const BEATEN: u32 = 24;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub deterred: u32,
    pub let_go: u32,
    pub bought: u32,
    pub refused: u32,
    pub marched: u32,
    pub won: u32,
}

/// As in the annals of the court, counts run from the founding.
pub type Year = Tally;

pub(crate) const CSV_HEAD: &str = ",secession_deterred,secession_let_go,secession_bought,secession_refused,secession_marched,secession_won";

impl Tally {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{},{},{},{},{}", self.deterred, self.let_go, self.bought, self.refused, self.marched, self.won)
    }
}

pub(crate) fn line(world: &World) -> String {
    let t = world.stats.secession;
    format!("Secession: {} thought better of it, {} let go, {} bought off, {} gifts refused. Rulers marched {} times and won {}.",
        t.deterred, t.let_go, t.bought, t.refused, t.marched, t.won)
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    let t = world.stats.secession;
    for n in [t.deterred, t.let_go, t.bought, t.refused, t.marched, t.won] {
        mix(n);
    }
}

/// Both sides reckon with the same chance of pursuit. Only the ruler gets to make the choice.
struct Reckoning {
    march: f32,
    offer: f32,
    fear: f32,
}

fn reckon(world: &World, ruler: SimId, head: SimId, advantage: f32, enough: bool) -> Reckoning {
    let t = &world.tribe;
    let r = world.sim(ruler);
    let ambition = r.t(Trait::Ambition) / 100.0;
    let generous = r.t(Trait::Generosity) / 100.0;
    let harsh = t.customs[culture::HARSHNESS];
    let word = realms::word(t, world.sim(head).camp);
    let free = if sieges::busy(world, t.id) { 0.25 } else { 1.0 };
    let ready = if world.month < t.realm.beaten_until { 0.4 } else { 1.0 };
    let march = ((0.2 + 0.6 * ambition + 0.5 * harsh) * word * advantage * free * ready).min(1.0);
    let offer = if enough { (1.0 - march) * generous * (1.0 - 0.5 * harsh) } else { 0.0 };
    let nerve = world.sim(head).t(Trait::Ambition) / 100.0;
    Reckoning { march, offer, fear: march * advantage * (1.0 - nerve) }
}

fn accepts(world: &mut World, head: SimId) -> bool {
    let s = world.sim(head);
    let chance = (0.6 + (s.t(Trait::Loyalty) - s.t(Trait::Ambition)) / 200.0 - 0.25 * s.grievance).clamp(0.0, 1.0);
    world.secession_rng.gen_bool(chance as f64)
}

fn settle(world: &mut World, ruler: SimId, head: SimId, going: &[SimId]) {
    let id = world.tribe.id;
    for &x in going {
        if world.sim(x).is_adult() {
            violence::resent(world, x, ruler, 0.4, violence::Cause::Beaten);
        }
    }
    if !world.sim(head).alive { return; }
    if civil::puts_to_death(world, ruler, head, false) {
        // They had wanted to go, not to take the seat.
        if let Some(e) = world.chronicle.last_mut() {
            e.text = format!("{} had {} put to death for leading them away", person(ruler), person(head));
        }
        return;
    }
    let chance = politics::forgiveness_chance(world, ruler, head).clamp(0.0, 1.0);
    if world.secession_rng.gen_bool(chance) {
        politics::forgive_challenger(world, head);
        if world.sim(ruler).alive {
            world.chronicle(ChronicleKind::Leadership, 2, id, format!("{} forgave {} for leading them away", person(ruler), person(head)));
        }
    } else {
        world.exiles.push((head, id));
        world.chronicle(ChronicleKind::Blood, 2, id, format!("{} sent {} into exile", person(ruler), person(head)));
    }
}

/// The ruler's following goes after them. A household going away cannot fight on both sides.
/// Those who stay out of other people's fights sit this one out too.
fn muster(world: &mut World, f: &Factions, leaders: &[usize], away: &BTreeSet<SimId>, pursuing: bool) -> Vec<SimId> {
    let division = world.tribe.customs[culture::DIVISION];
    let mut side = Vec::new();
    for &i in leaders {
        for j in f.following(i) {
            let x = f.adults[j];
            let s = world.sim(x);
            if !s.alive || s.sits_out || s.is_bound(world.month) || living::is(world, x) || pursuing && away.contains(&x) {
                continue;
            }
            let chance = if i == j { 1.0 } else { f.comes(world, j, i) * culture::fights(s, division) };
            if world.secession_rng.gen_bool(chance as f64) {
                side.push(x);
            }
        }
    }
    side
}

enum Answer { Go, Stay, BrokeAway }

fn answer(world: &mut World, f: &Factions, leaders: &[usize]) -> Answer {
    let t = &world.tribe;
    let Some(ruler) = t.chief else { return Answer::Go };
    let head = f.adults[leaders[0]];
    if !world.cfg.secession || living::is(world, ruler) || !realms::rooted(world, t) {
        return Answer::Go;
    }
    let Some(c) = f.pos_of(ruler) else { return Answer::Go };
    let id = t.id;
    let going = social::leaving(world, f, leaders);
    let from = household::owner(world, ruler);
    let hearths: BTreeSet<_> = going.iter().map(|&x| household::owner(world, x)).filter(|&h| h != from).collect();
    let price = GIFT * hearths.len() as f32;
    let enough = price > 0.0 && world.sim(from).store >= KEEP + price;
    let away = going.iter().copied().collect();
    let ours = muster(world, f, &[c], &away, true);
    let theirs = muster(world, f, leaders, &away, false);
    let power = |side: &[SimId]| side.iter().map(|&x| world.sim(x).combat_power(world)).sum::<f32>();
    let (a, b) = (power(&ours), power(&theirs));
    let advantage = if b > 0.0 { a / (a + b) } else { 0.0 };
    let odds = reckon(world, ruler, head, advantage, enough);
    if world.secession_rng.gen_bool(odds.fear as f64) {
        world.stats.secession.deterred += 1;
        return Answer::Stay;
    }
    let roll = world.secession_rng.r#gen::<f32>();
    let (r, h) = (person(ruler), person(head));
    if roll < odds.march {
        world.stats.secession.marched += 1;
        let mark = world.chronicle.len();
        let ferocity = world.tribe.customs[culture::FEROCITY];
        let at = Some(world.sim(head).camp).filter(|&c| c != crate::camp::NO_CAMP);
        let won = intertribal::battle(world, &ours, &theirs, (ferocity, ferocity), (1.0, 1.0), (0.0, 1.0, at), ("over the parting of a people", None));
        let end = if won { "and brought them back" } else { "but could not hold them" };
        world.chronicle_battle(mark, ChronicleKind::War, 2, id, format!("{r} sent {} after the {} who stood with {h} {end}", ours.len(), theirs.len()), None);
        if won {
            world.stats.secession.won += 1;
            settle(world, ruler, head, &going);
            return Answer::Stay;
        }
        world.tribe.realm.beaten_until = world.month + BEATEN;
        return Answer::BrokeAway;
    }
    if roll < odds.march + odds.offer {
        if accepts(world, head) {
            world.holdings_mut(from).store -= price;
            for h in hearths {
                world.holdings_mut(h).store += GIFT;
            }
            world.sim_mut(head).grievance *= 0.5;
            world.stats.secession.bought += 1;
            world.chronicle(ChronicleKind::Tribe, 2, id, format!("{r} gave food to every hearth that would have gone with {h}, and they stayed"));
            return Answer::Stay;
        }
        world.stats.secession.refused += 1;
        world.chronicle(ChronicleKind::Tribe, 2, id, format!("{h} turned down the food {r} offered and led the others away"));
    } else {
        world.stats.secession.let_go += 1;
        world.chronicle(ChronicleKind::Tribe, 2, id, format!("{r} let {h} and those who followed go in peace"));
    }
    Answer::Go
}

/// Only those who actually leave give up their old patrons. After a fight the dead
/// have heirs to provide for before the households part.
pub(crate) fn depart(world: &mut World, f: &Factions, leaders: &[usize], ethnic: bool) {
    if crate::breakaway::way_out(world, f, leaders) != crate::breakaway::Way::Open { return; }
    let answer = answer(world, f, leaders);
    if matches!(answer, Answer::Stay) { return; }
    let fought = matches!(answer, Answer::BrokeAway);
    if fought {
        crate::life::handle_deaths(world);
    }
    let head = f.adults[leaders[0]];
    if ethnic && world.sim(head).alive {
        for &i in &leaders[1..] {
            if world.sim(f.adults[i]).alive {
                social::change_patron(world, f.adults[i], Some(head));
            }
        }
    }
    if fought {
        let old = world.tribe.id;
        let Some(new) = social::split_survivors(world, f, leaders) else { return };
        world.relations.insert((old.min(new), old.max(new)), BITTER);
    } else {
        social::split(world, f, leaders);
    }
    if ethnic {
        world.stats.tongues.ethnic_splits += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    fn two_sides(seed: u64) -> (World, Factions, Vec<SimId>) {
        let mut w = World::new(Config { grid: 6, starting_population: 32, secession: true, crime: true, household_stores: true, ..Config::bare() }, seed);
        w.activate(0);
        let m = w.tribe.members.clone();
        w.tribe.chief = Some(m[0]);
        w.tribe.cohesion = 1.0;
        w.tribe.customs[culture::DIVISION] = 0.0;
        w.tribe.customs[culture::HARSHNESS] = 1.0;
        let c = w.tribe.cells[0];
        w.land.wall[c] = 1.0;
        for (i, &x) in m.iter().enumerate() {
            let s = w.sim_mut(x);
            (s.age, s.partner, s.mother, s.father, s.store) = (300, None, None, None, 0.0);
            s.wives.clear();
            s.patron = (i >= 2).then_some(m[i % 2]);
            s.traits.set(Trait::Loyalty, 100.0);
            s.traits.set(Trait::Ambition, 100.0);
        }
        let f = Factions::build(&mut w);
        (w, f, m)
    }

    #[test]
    fn no_answer_in_the_wild_or_from_a_played_ruler() {
        let (mut w, f, m) = two_sides(1);
        let before = w.secession_rng.clone();
        let c = w.tribe.cells[0];
        w.land.wall[c] = 0.0;
        assert!(matches!(answer(&mut w, &f, &[1]), Answer::Go));
        w.land.wall[c] = 1.0;
        living::play_here(&mut w, m[0]);
        assert!(matches!(answer(&mut w, &f, &[1]), Answer::Go));
        assert_eq!(w.secession_rng, before);
        assert_eq!(w.stats.secession, Tally::default());
    }

    #[test]
    fn a_gift_is_shared_out_only_if_accepted() {
        let (mut w, f, m) = two_sides(5);
        w.tribe.customs[culture::HARSHNESS] = 0.0;
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 100.0);
        for &x in m.iter().step_by(2) { w.sim_mut(x).sits_out = true; }
        w.sim_mut(m[0]).store = 10.0;
        w.sim_mut(m[1]).grievance = 6.0;
        assert!(matches!(answer(&mut w, &f, &[1]), Answer::Go));
        assert_eq!(w.stats.secession.refused, 1);
        assert_eq!(w.sim(m[0]).store, 10.0);
        w.sim_mut(m[1]).grievance = 0.4;
        w.sim_mut(m[1]).traits.set(Trait::Ambition, 0.0);
        assert!(matches!(answer(&mut w, &f, &[1]), Answer::Stay));
        assert_eq!(w.stats.secession.bought, 1);
        assert_eq!(w.sim(m[1]).grievance, 0.2);
        assert!(m.iter().skip(1).step_by(2).all(|&x| w.sim(x).store == GIFT));
        assert_eq!(m.iter().map(|&x| w.sim(x).store).sum::<f32>(), 10.0);
    }

    #[test]
    fn the_timorous_think_twice_until_the_ruler_is_beaten() {
        let (mut w, _, m) = two_sides(1);
        let fear = |w: &World| reckon(w, m[0], m[1], 0.95, false).fear;
        assert_eq!(fear(&w), 0.0);
        w.sim_mut(m[1]).traits.set(Trait::Ambition, 0.0);
        let before = fear(&w);
        assert!(before > 0.0);
        w.tribe.realm.beaten_until = w.month + 1;
        assert!(fear(&w) < before);
    }

    #[test]
    fn a_march_can_cost_lives_and_leave_enemies_on_either_side_of_the_border() {
        let (mut held, mut free, mut dead) = (false, false, false);
        for seed in 1..=100 {
            let (mut w, f, m) = two_sides(seed);
            depart(&mut w, &f, &[1], true);
            if w.stats.secession.marched == 0 { continue; }
            dead |= m.iter().any(|&x| !w.sim(x).alive);
            if w.stats.secession.won > 0 {
                assert!(w.new_tribes.is_empty());
                assert_eq!(w.stats.tongues.ethnic_splits, 0);
                if w.sim(m[0]).alive {
                    assert!(m.iter().skip(1).step_by(2).any(|&x| w.sim(x).grudges.iter().any(|g| g.against == m[0])));
                    held = true;
                }
            } else {
                assert_eq!(w.stats.tongues.ethnic_splits, 1);
                assert_eq!(w.tribe.realm.beaten_until, w.month + BEATEN);
                let (old, new) = (w.tribe.id, w.new_tribes.pop().unwrap());
                assert!(new.members.iter().all(|&x| w.sim(x).alive));
                let id = new.id;
                w.activate(0);
                w.settle(new);
                assert_eq!(w.relation(old, id), BITTER);
                free = true;
            }
            if held && free && dead { return; }
        }
        panic!("held {held}, free {free}, dead {dead}");
    }
}
