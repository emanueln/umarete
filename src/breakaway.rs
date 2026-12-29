//! Breakaway wars: nobody simply leaves a large people.
//!
//! **Whether they may go** is up to the ruler. The more people there are, the less one is ready to see some of
//! them leave; the generous and mild relent sooner, as long as it is only a few. Among a few dozen, people part as easily as ever, and the ruler of a
//! small people may still bargain or give chase (see `secession`).
//!
//! **Whether they dare** is up to whoever leads them. They reckon with who would stand with them and who against, and with
//! how far the ruler's word carries to where they live. Those who don't dare stay, with all they have to complain of.
//!
//! **Then it is war**, and a war like any other a people has with itself (see `civil`): others take sides, change them
//! and fall. Those who live far from the ruler are harder to get at. It ends in one of three ways. The ruler wins and
//! they stay; they part; or whoever led them wins and has the seat, if they want it and the rest are people who speak as they do.
//! A province rises the same way, and goes home as the people it was.
//!
//! While there is war, and as long as people are tired of the last one, nobody follows anybody out either. A province
//! only waits for a war to be over.
//!
//! Rolls here are on `World::breakaway_rng`, and those of the wars on `World::civil_rng`. `--no-breakaway-wars` turns it off.

use crate::civil::{self, Outcome, Spark};
use crate::culture;
use crate::genes::Trait;
use crate::living;
use crate::realms;
use crate::sim::SimId;
use crate::social::{self, Factions};
use crate::world::World;
use rand::Rng;

/// Grown people among whom anybody may go, and how many more make a ruler half as ready again as not to let them.
const VILLAGE: f32 = 60.0;
const MANY: f32 = 150.0;
/// How much of that the most generous ruler of the mildest people gives up.
const RELENTS: f32 = 0.5;
/// Share of the people whom no ruler is mild enough to lose.
const TOO_MANY: f32 = 0.1;
/// Share of the ruler's strength below which nobody dares, and how much more leaves only their own nerve to ask.
const HOPE: f32 = 0.1;
const EVEN: f32 = 0.5;
/// How ready those are who neither want anything nor have anything to complain of.
const MEEK: f32 = 0.3;
/// What the ruler can bring to bear where nobody hears from them.
const FAR: f32 = 0.3;

/// What came of it, over a run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    /// Those a ruler let go or had nobody to stop, and those who stayed because they didn't dare or everybody was tired of war.
    pub let_go: u32,
    pub stayed: u32,
    /// Wars, of them those of provinces, and how they ended: brought back, parted, or with the rebel in the seat.
    pub wars: u32,
    pub provinces: u32,
    pub held: u32,
    pub parted: u32,
    pub taken: u32,
}

pub(crate) const CSV_HEAD: &str = ",breakaways_let_go,breakaways_stayed,breakaway_wars,breakaways_held,breakaways_parted,breakaways_took_seat";

impl Tally {
    fn all(&self) -> [u32; 7] {
        [self.let_go, self.stayed, self.wars, self.provinces, self.held, self.parted, self.taken]
    }

    pub(crate) fn csv(&self) -> String {
        format!(",{},{},{},{},{},{}", self.let_go, self.stayed, self.wars, self.held, self.parted, self.taken)
    }
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.breakaway_wars && civil::on(world)
}

pub(crate) fn line(world: &World) -> String {
    let t = world.stats.breakaway;
    format!(
        "Breakaways from large peoples: {} let go, {} stayed after all, {} went to war, {} of them provinces. The ruler brought back {}, {} parted and {} took the seat",
        t.let_go, t.stayed, t.wars, t.provinces, t.held, t.parted, t.taken
    )
}

pub(crate) fn fingerprint(world: &World, mix: impl FnMut(u32)) {
    world.stats.breakaway.all().into_iter().for_each(mix);
}

/// What becomes of those who mean to leave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    /// Nobody stops them.
    Open,
    /// They stay, for now.
    Barred,
    /// They fight for it. They are still part of the people until it is over.
    War,
}

/// How unwilling the ruler of so many grown people is to see this many of them go, 0 to 1.
fn unwilling(world: &World, ruler: SimId, grown: usize, going: usize) -> f32 {
    let more = (grown as f32 - VILLAGE).max(0.0);
    let mild = world.sim(ruler).t(Trait::Generosity) / 100.0 * (1.0 - world.tribe.customs[culture::HARSHNESS]);
    let few = (1.0 - going as f32 / grown.max(1) as f32 / TOO_MANY).max(0.0);
    more / (more + MANY) * (1.0 - RELENTS * mild * few)
}

/// How likely someone is to fight for it with this much behind them, against that much.
fn dares(world: &World, head: SimId, own: f32, against: f32) -> f32 {
    let s = world.sim(head);
    let hope = ((own / (against * within_reach(world, head)).max(1.0) - HOPE) / EVEN).clamp(0.0, 1.0);
    hope * (MEEK + (1.0 - MEEK) * (s.t(Trait::Ambition) / 100.0).max(s.grievance.clamp(0.0, 1.0)))
}

/// Some of the active people mean to leave with `leaders`, the first of whom leads them.
pub(crate) fn way_out(world: &mut World, f: &Factions, leaders: &[usize]) -> Way {
    if !on(world) || !realms::rooted(world, &world.tribe) {
        return Way::Open;
    }
    let head = f.adults[leaders[0]];
    let Some(ruler) = world.tribe.chief.filter(|&c| c != head && world.sim(c).alive) else { return Way::Open };
    if living::is(world, ruler) || living::is(world, head) || !civil::ready(world, ruler) || !civil::ready(world, head) {
        return Way::Open;
    }
    let going = social::leaving(world, f, leaders);
    let unwilling = unwilling(world, ruler, f.len(), going.iter().filter(|&&x| world.sim(x).is_adult()).count());
    if unwilling <= 0.0 {
        return Way::Open;
    }
    if !world.breakaway_rng.gen_bool(unwilling as f64) {
        world.stats.breakaway.let_go += 1;
        return Way::Open;
    }
    let way = if !civil::rested(world) || going.contains(&ruler) { Way::Barred } else { fights(world, ruler, head, &going, false) };
    match way {
        Way::Open => world.stats.breakaway.let_go += 1,
        Way::Barred => world.stats.breakaway.stayed += 1,
        Way::War => {}
    }
    way
}

/// A province of the active people means to rise behind `governor`. If nobody makes a war of it, it is settled in a day (see `realms`).
/// That others are tired of the last war is no reason for it to wait, but while one is going on it bides its time.
pub(crate) fn province(world: &mut World, name: &str, governor: SimId, locals: &[SimId]) -> Way {
    if !on(world) || world.tribe.outcast.is_some() {
        return Way::Open;
    }
    let Some(ruler) = world.tribe.chief.filter(|&c| c != governor && !locals.contains(&c)) else { return Way::Open };
    if living::is(world, ruler) || living::is(world, governor) || !civil::ready(world, ruler) || !civil::ready(world, governor) {
        return Way::Open;
    }
    let grown = world.tribe_population(&world.tribe).filter(|s| s.is_adult()).count();
    let unwilling = unwilling(world, ruler, grown, locals.len());
    if unwilling > 0.0 && world.tribe.civil_war.is_some() {
        return Way::Barred;
    }
    if unwilling <= 0.0 || !world.breakaway_rng.gen_bool(unwilling as f64) {
        return Way::Open;
    }
    if fights(world, ruler, governor, locals, true) != Way::War {
        return Way::Open;
    }
    world.stats.breakaway.provinces += 1;
    if let Some(war) = &mut world.tribe.civil_war {
        war.province = Some(name.to_string());
    }
    Way::War
}

/// Everybody takes sides, those who are `going` with whoever leads them, and it comes to war unless that one thinks better
/// of it. `risen` is whether they are past thinking. Where hardly anybody would stand by the ruler, nobody stops them.
fn fights(world: &mut World, ruler: SimId, head: SimId, going: &[SimId], risen: bool) -> Way {
    let mut theirs: Vec<SimId> = going.iter().copied().filter(|&x| x != head && !living::is(world, x) && civil::ready(world, x)).collect();
    if theirs.len() < civil::LEAST {
        return Way::Barred;
    }
    let with: std::collections::BTreeSet<SimId> = theirs.iter().copied().collect();
    let [mut ours, others] = civil::take_sides(world, ruler, head);
    ours.retain(|x| !with.contains(x));
    let mut side = vec![head];
    side.append(&mut theirs);
    side.extend(others.into_iter().filter(|x| *x != head && !with.contains(x)));
    let power = |world: &World, side: &[SimId]| side.iter().map(|&x| social::fighting_power(world, world.sim(x), world.tribe.customs[culture::DIVISION])).sum::<f32>();
    let dares = dares(world, head, power(world, &side), power(world, &ours));
    if !risen && !world.breakaway_rng.gen_bool(dares as f64) {
        return Way::Barred;
    }
    if ours.len() <= civil::LEAST {
        // The seat is there for the taking, for whoever wants it.
        let seat = wants_seat(world, head, &side);
        if !world.breakaway_rng.gen_bool(seat as f64) {
            return Way::Open;
        }
    }
    let was = world.tribe.state.regime;
    match civil::ignite(world, (Spark::Parting, was), [ours, side], None) {
        Outcome::TooWeak => Way::Barred,
        Outcome::War => {
            world.stats.breakaway.wars += 1;
            Way::War
        }
        // Nobody stood by the ruler, and whoever would have left has the seat.
        Outcome::Abandoned => {
            world.stats.breakaway.wars += 1;
            world.stats.breakaway.taken += 1;
            Way::War
        }
    }
}

/// How likely someone who has won their way out is to take the seat instead: the ambitious sooner, and the more of
/// the others speak as they do.
pub(crate) fn wants_seat(world: &World, rebel: SimId, side: &[SimId]) -> f32 {
    let with: std::collections::BTreeSet<SimId> = side.iter().copied().collect();
    let tongue = world.sim(rebel).tongue;
    let rest: Vec<bool> = world.tribe_population(&world.tribe).filter(|s| s.alive && s.is_adult() && !with.contains(&s.id)).map(|s| s.tongue == tongue).collect();
    let alike = if world.cfg.tongues { rest.iter().filter(|&&x| x).count() as f32 / rest.len().max(1) as f32 } else { 1.0 };
    world.sim(rebel).t(Trait::Ambition) / 100.0 * alike
}

/// How much of what the ruler has can be brought to bear where a rebel lives, and how often the two sides meet there.
pub(crate) fn within_reach(world: &World, rebel: SimId) -> f32 {
    FAR + (1.0 - FAR) * realms::word(&world.tribe, world.sim(rebel).camp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::ages;
    use crate::world::Config;
    use rand::SeedableRng;

    /// A rooted people of many strangers under a chief, m[0], of whom two in five follow m[1].
    fn realm(seed: u64) -> (World, Vec<SimId>) {
        let cfg = Config { breakaway_wars: true, civil_war: true, crowns: true, guards: true, crime: true, founding_tribes: 1, starting_population: 300, grid: 12, ..Config::bare() };
        let mut w = World::new(cfg, 5);
        for s in &mut w.sims {
            (s.partner, s.patron, s.age, s.mother, s.father, s.store) = (None, None, ages::ADULT + 100, None, None, 5.0);
            (s.wives, s.children) = (Vec::new(), Vec::new());
            for t in Trait::ALL {
                s.traits.set(t, 60.0);
            }
        }
        let m = w.tribes[0].members.clone();
        w.tribes[0].chief = Some(m[0]);
        w.tribes[0].last_chief = Some(m[0]);
        w.tribes[0].chiefdom = true;
        for (k, &id) in m.iter().enumerate().skip(2) {
            w.sim_mut(id).patron = Some(if k % 5 < 2 { m[1] } else { m[0] });
        }
        let c = w.tribes[0].cells[0];
        w.land.wall[c] = 1.0;
        w.month = 120;
        w.sim_mut(m[1]).grievance = 1.0;
        (w.breakaway_rng, w.civil_rng) = (SeedableRng::seed_from_u64(seed), SeedableRng::seed_from_u64(seed));
        w.activate(0);
        (w, m)
    }

    fn try_to_leave(w: &mut World, who: SimId) -> Way {
        let f = Factions::build(w);
        let i = f.pos_of(who).unwrap();
        let way = way_out(w, &f, &[i]);
        f.release(w);
        way
    }

    #[test]
    fn leaving_a_large_people_ends_in_any_of_three_ways() {
        let (mut held, mut parted, mut taken) = (0, 0, 0);
        for seed in 0..80 {
            let (mut w, m) = realm(seed);
            if try_to_leave(&mut w, m[1]) != Way::War || w.tribe.civil_war.is_none() {
                continue;
            }
            assert!(w.new_tribes.is_empty() && w.tribe.members.len() == m.len(), "they are one people until it is over");
            while w.tribe.civil_war.is_some() {
                w.month += 1;
                civil::month(&mut w);
                assert!(w.month < 720, "it has to end");
            }
            let t = w.stats.breakaway;
            if t.parted > 0 {
                assert!(w.new_tribes.len() == 1 && w.new_tribes[0].members.contains(&m[1]) && w.tribe.chief != Some(m[1]));
            } else {
                assert!(w.new_tribes.is_empty());
                assert_eq!(w.tribe.chief == Some(m[1]), t.taken > 0);
            }
            (held, parted, taken) = (held + t.held, parted + t.parted, taken + t.taken);
        }
        assert!(held > 5 && parted > 2 && taken > 2, "{held} {parted} {taken}");
    }

    #[test]
    fn villages_part_freely_and_so_does_everybody_with_it_off() {
        let (mut w, m) = realm(1);
        assert_eq!(unwilling(&w, m[0], 60, 30), 0.0);
        assert!(unwilling(&w, m[0], 3000, 30) > 1.5 * unwilling(&w, m[0], 200, 30));
        assert!(unwilling(&w, m[0], 3000, 900) > unwilling(&w, m[0], 3000, 30), "nobody lets a third of them go");
        let before = (w.breakaway_rng.clone(), w.civil_rng.clone());
        w.cfg.breakaway_wars = false;
        assert_eq!(try_to_leave(&mut w, m[1]), Way::Open);
        w.cfg.breakaway_wars = true;
        living::play_here(&mut w, m[1]);
        assert_eq!(try_to_leave(&mut w, m[1]), Way::Open, "whoever is played goes where they like");
        assert_eq!((w.breakaway_rng, w.civil_rng), before);
    }

    #[test]
    fn nobody_leaves_while_people_are_tired_of_war_or_hopelessly_few() {
        let (mut stayed, mut asked) = (0, 0);
        for seed in 0..30 {
            let (mut w, m) = realm(seed);
            w.tribe.war_weary = w.month + 12;
            let way = try_to_leave(&mut w, m[1]);
            assert_ne!(way, Way::War);
            stayed += (way == Way::Barred) as u32;
            asked += 1;
        }
        assert!(stayed * 2 > asked, "{stayed} of {asked}");
        let (w, m) = realm(1);
        assert_eq!(dares(&w, m[1], 1.0, 100.0), 0.0);
        assert!(dares(&w, m[1], 60.0, 100.0) > dares(&w, m[1], 30.0, 100.0));
    }
}
