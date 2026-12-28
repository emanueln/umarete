//! Chiefs learn which way of sharing out food works.
//!
//! Every chief comes to the seat with a leaning they were born with (see
//! `Policy::chosen_by`). Whether they keep to it depends on how it turns out. Each year
//! a people remembers how it went: how hungry everybody was and how many starved, how
//! the chief's own kin fared, and how often the chief was defied or challenged. The
//! chief then weighs that against what they know or expect of the other ways, and by
//! what they care about themself: the generous mind everybody's hunger, those who favour
//! kin mind their kin's, and the ambitious mind for their seat. One who has seen their
//! way fail for a few years tries another. The more a chief holds to tradition, the
//! worse it has to get first.
//!
//! What was tried is remembered under the next chief too, and by those who leave to
//! found a people of their own, but it fades.

use crate::genes::Trait;
use crate::politics::Policy;
use crate::sim::{DeathCause, Sim, SimId};
use crate::social;
use crate::world::{ChronicleKind, World, people, person};

/// How long a chief gives a way of sharing before judging it again, in months: a year.
const TERM: u32 = 12;
/// Years a chief sticks to a way before leaving it for another.
const PATIENCE: u32 = 2;
/// What a death from hunger weighs, per head and year, against going without all year.
const PER_DEATH: f32 = 8.0;
/// What a year of being defied by everyone weighs against one challenge for the seat.
const DEFIED: f32 = 0.5;
/// What a year is like most often: hunger, the hunger of the chief's kin, and trouble.
/// Years are measured against it, and that is what a chief expects of a way nobody has
/// tried. No year counts for more than so many like it.
const USUAL: [f32; 3] = [0.06, 0.012, 0.06];
const WORST: f32 = 6.0;
/// Years' worth of doubt about anything they have seen for themselves.
const DOUBT: f32 = 1.5;
/// Share of what is remembered that is still worth something a year later.
const FADES: f32 = 0.93;
/// How much worse any way looks to a chief than the one they lean to.
const AGAINST_NATURE: f32 = 0.5;
/// How much better another way must look before a chief changes theirs, for one who
/// thinks nothing of tradition and what the most traditional add to it.
const HABIT: f32 = 0.2;
const TRADITION: f32 = 0.6;

/// How a year went: how hungry people were, how the chief's kin were, and how much the
/// chief's seat was in question, each as many times what is usual. Nothing is best.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Year {
    pub hunger: f32,
    pub kin: f32,
    pub trouble: f32,
}

/// What a people remembers of one way of sharing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Record {
    /// How many years it is worth.
    pub years: f32,
    pub like: Year,
}

/// The year under way, summed up month by month.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Running {
    chief: Option<SimId>,
    /// Its way of sharing, since when, and how many months were lived under it so far.
    policy: Policy,
    since: u32,
    months: u32,
    sum: Year,
}

/// A people's experience with ways of sharing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lessons {
    pub records: [Record; Policy::COUNT],
    running: Running,
    /// What the chief goes by, unless they have given in to a faction.
    chosen: Policy,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Changes by a sitting chief, over everybody's hunger, their kin's and their seat.
    pub changes: [u32; 3],
    /// Changes by the way they went to.
    pub to: [u32; Policy::COUNT],
    /// Months chiefs went by their own choice, and those against their nature.
    pub months: u32,
    pub against_nature: u32,
    /// Chiefs who started out with another way than they leaned to, for what their
    /// people had been through.
    pub forewarned: u32,
    /// How years went by way of sharing: number, and the sums of how they were.
    pub years: [u32; Policy::COUNT],
    pub like: [[f64; 3]; Policy::COUNT],
}

impl Year {
    fn parts(self) -> [f32; 3] {
        [self.hunger, self.kin, self.trouble]
    }
}

/// What a chief minds: everybody's hunger, their kin's, and trouble over their seat.
/// Adds up to one.
fn minds(chief: &Sim) -> [f32; 3] {
    let raw = [Trait::Generosity, Trait::KinPreference, Trait::Ambition].map(|t| 5.0 + chief.t(t).max(0.0));
    let all: f32 = raw.iter().sum();
    raw.map(|x| x / all)
}

/// What a chief makes of a way of sharing by what is remembered of it.
fn expects(record: &Record) -> Year {
    let known = record.years / (record.years + DOUBT);
    let mix = |seen: f32| 1.0 + known * (seen - 1.0);
    Year { hunger: mix(record.like.hunger), kin: mix(record.like.kin), trouble: mix(record.like.trouble) }
}

/// How bad a way looks to a chief, by each thing they mind.
fn looks(minds: [f32; 3], record: &Record) -> [f32; 3] {
    let e = expects(record).parts();
    std::array::from_fn(|k| minds[k] * e[k])
}

/// How bad a way looks to a chief, all told.
fn cost(chief: &Sim, records: &[Record; Policy::COUNT], p: Policy) -> f32 {
    let against = if p == Policy::chosen_by(chief) { 0.0 } else { AGAINST_NATURE };
    looks(minds(chief), &records[p as usize]).iter().sum::<f32>() + against
}

/// The way that looks best to a chief. In doubt, the one they lean to.
fn best(chief: &Sim, records: &[Record; Policy::COUNT]) -> Policy {
    let lean = Policy::chosen_by(chief);
    let mut found = (lean, cost(chief, records, lean));
    for p in Policy::ALL {
        let c = cost(chief, records, p);
        if c < found.1 {
            found = (p, c);
        }
    }
    found.0
}

/// How the active tribe's chief shares out food when nobody has forced it on them.
pub(crate) fn choice(world: &World, chief: SimId) -> Policy {
    let l = &world.tribe.lessons;
    if world.cfg.lessons && l.running.chief == Some(chief) { l.chosen } else { Policy::chosen_by(world.sim(chief)) }
}

/// The way the active tribe lives by when it gives in to nobody. Where each household
/// keeps its own store that is custom, whatever the chief would like.
fn usual(world: &World, chosen: Policy) -> Policy {
    if world.cfg.household_stores && world.cfg.forced_policy.is_none() { world.tribe.sharing } else { chosen }
}

/// Somebody died in the active tribe or elsewhere. Only hunger counts.
pub(crate) fn died(world: &mut World, id: SimId, cause: DeathCause) {
    if !world.cfg.lessons || !matches!(cause, DeathCause::Starvation | DeathCause::ChildhoodStarvation) || world.sim(id).tribe != world.tribe.id {
        return;
    }
    let Some(chief) = world.tribe.lessons.running.chief else { return };
    let n = world.tribe.members.len().max(1) as f32;
    let own = chief == id || social::close_kin(world.sim(chief), world.sim(id));
    let kin = if own { kin_of(world, chief).count() as f32 } else { 0.0 };
    // A year holds twelve months, and is worth what they come to on average.
    let sum = &mut world.tribe.lessons.running.sum;
    sum.hunger += TERM as f32 * PER_DEATH / n;
    if own {
        sum.kin += TERM as f32 / kin.max(4.0);
    }
}

/// The chief of the active tribe was challenged for the seat.
pub(crate) fn challenged(world: &mut World) {
    if world.cfg.lessons {
        world.tribe.lessons.running.sum.trouble += TERM as f32;
    }
}

/// So many of these heads defied the chief of the active tribe this month.
pub(crate) fn defied(world: &mut World, heads: usize, defiant: usize) {
    if world.cfg.lessons && heads > 0 {
        world.tribe.lessons.running.sum.trouble += DEFIED * defiant as f32 / heads as f32;
    }
}

/// The chief and whoever is close to them in the active tribe.
fn kin_of(world: &World, chief: SimId) -> impl Iterator<Item = &Sim> {
    let c = world.sim(chief);
    world.tribe.members.iter().map(|&id| world.sim(id)).filter(move |s| s.alive && (s.id == chief || social::close_kin(c, s)))
}

/// A people looks back on however much of a year it lived under one way of sharing.
fn remember(world: &mut World) {
    let l = &mut world.tribe.lessons;
    let run = l.running;
    (l.running.months, l.running.sum) = (0, Year::default());
    for r in &mut l.records {
        r.years *= FADES;
    }
    if run.months == 0 {
        return;
    }
    let [hunger, kin, trouble] = std::array::from_fn(|k| (run.sum.parts()[k] / run.months.max(TERM / 2) as f32 / USUAL[k]).min(WORST));
    let year = Year { hunger, kin, trouble };
    let worth = (run.months as f32 / TERM as f32).min(1.0);
    let r = &mut l.records[run.policy as usize];
    let share = worth / (r.years + worth);
    let mix = |old: f32, new: f32| old + share * (new - old);
    r.like = Year { hunger: mix(r.like.hunger, year.hunger), kin: mix(r.like.kin, year.kin), trouble: mix(r.like.trouble, year.trouble) };
    r.years += worth;
    let t = &mut world.stats.lessons;
    t.years[run.policy as usize] += 1;
    for (sum, x) in t.like[run.policy as usize].iter_mut().zip(year.parts()) {
        *sum += x as f64;
    }
}

/// The active tribe's chief sees how things are going, and once a year whether to go on
/// that way. Before the month's policy is set.
pub(crate) fn month(world: &mut World) {
    if !world.cfg.lessons {
        return;
    }
    let month = world.month;
    let seated = world.tribe.chief;
    if world.tribe.lessons.running.chief != seated {
        remember(world);
        world.tribe.lessons.running = Running { chief: seated, since: month, ..Running::default() };
        if let Some(chief) = seated {
            let way = best(world.sim(chief), &world.tribe.lessons.records);
            world.stats.lessons.forewarned += (way != Policy::chosen_by(world.sim(chief))) as u32;
            (world.tribe.lessons.chosen, world.tribe.lessons.running.policy) = (way, usual(world, way));
        }
    }
    let Some(chief) = seated else { return };
    let conceded = month < world.tribe.concession_until;
    let ordered = crate::living::orders(world, chief).and_then(|o| o.sharing);
    let lived = if conceded { Policy::Equal } else { usual(world, ordered.unwrap_or(world.tribe.lessons.chosen)) };
    // Giving in to a faction is living under its way for a while: that teaches too.
    if world.tribe.lessons.running.policy != lived {
        remember(world);
        (world.tribe.lessons.running.policy, world.tribe.lessons.running.since) = (lived, month);
    }
    let mean = |it: &mut dyn Iterator<Item = f32>| {
        let (sum, n) = it.fold((0.0f32, 0u32), |(s, n), x| (s + x, n + 1));
        sum / n.max(1) as f32
    };
    let hungry = |s: &Sim| s.starvation.clamp(0.0, 1.0);
    let everybody = mean(&mut world.tribe.members.iter().map(|&id| world.sim(id)).filter(|s| s.alive).map(hungry));
    let kin = mean(&mut kin_of(world, chief).map(hungry));
    let run = &mut world.tribe.lessons.running;
    run.sum.hunger += everybody;
    run.sum.kin += kin;
    run.months += 1;
    if !conceded {
        let against = world.tribe.lessons.chosen != Policy::chosen_by(world.sim(chief));
        world.stats.lessons.months += 1;
        world.stats.lessons.against_nature += against as u32;
    }
    if world.tribe.lessons.running.months < TERM {
        return;
    }
    remember(world);
    if ordered.is_none() && !conceded && month - world.tribe.lessons.running.since >= PATIENCE * TERM - 1 {
        reconsider(world, chief);
    }
}

/// The chief weighs up whether another way would do better than theirs.
fn reconsider(world: &mut World, chief: SimId) {
    let l = &world.tribe.lessons;
    let (s, from) = (world.sim(chief), l.chosen);
    let to = best(s, &l.records);
    let sticks = HABIT + TRADITION * s.t(Trait::Tradition) / 100.0;
    if to == from || cost(s, &l.records, from) - cost(s, &l.records, to) < sticks {
        return;
    }
    // What was worst about it, next to how the other way looks.
    let (was, will) = (looks(minds(s), &l.records[from as usize]), looks(minds(s), &l.records[to as usize]));
    let over = (0..3).max_by(|&a, &b| (was[a] - will[a]).total_cmp(&(was[b] - will[b]))).expect("three");
    let reason = ["with too many going hungry", "with their own kin going hungry", "after too many had stood up to them"][over];
    // Where each hearth keeps its store, the people share by their own custom whatever
    // the chief favours. Only the chief's mind has changed.
    let changed = if world.cfg.household_stores {
        format!("came to favour {} sharing over {}", to.name(), from.name())
    } else {
        format!("gave up {} sharing for {}", from.name(), to.name())
    };
    let text = format!("{}, chief of the {}, {changed}, {reason}", person(chief), people(world.tribe.id));
    (world.tribe.lessons.chosen, world.tribe.lessons.running.policy, world.tribe.lessons.running.since) = (to, usual(world, to), world.month + 1);
    let t = &mut world.stats.lessons;
    t.changes[over] += 1;
    t.to[to as usize] += 1;
    world.chronicle(ChronicleKind::Leadership, 1, world.tribe.id, text);
}

/// What those who leave to found a people of their own take along.
pub(crate) fn taken_along(world: &World) -> Lessons {
    Lessons { records: world.tribe.lessons.records, ..Lessons::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// The only tribe, which is the active one, under a chief who does not care much for
    /// others and favours their kin, whose people have never gone hungry.
    fn world() -> (World, SimId) {
        let mut w = World::new(Config { lessons: true, ..Config::bare() }, 4);
        w.activate(0);
        let chief = w.tribe.members[0];
        for &m in &w.tribe.members.clone() {
            (w.sim_mut(m).starvation, w.sim_mut(m).tribe) = (0.0, w.tribe.id);
        }
        w.tribe.chief = Some(chief);
        nature(&mut w, chief, [20.0, 90.0, 20.0, 0.0]);
        (w, chief)
    }

    fn nature(w: &mut World, id: SimId, [generosity, kin, ambition, tradition]: [f32; 4]) {
        let t = &mut w.sim_mut(id).traits;
        for (which, v) in [(Trait::Generosity, generosity), (Trait::KinPreference, kin), (Trait::Ambition, ambition), (Trait::Tradition, tradition)] {
            t.set(which, v);
        }
    }

    /// Lives through years that are this hungry under each way of sharing.
    fn years(w: &mut World, years: u32, hunger: [f32; Policy::COUNT]) {
        for _ in 0..12 * years {
            w.month += 1;
            let way = w.tribe.lessons.chosen as usize;
            for &m in &w.tribe.members.clone() {
                w.sim_mut(m).starvation = hunger[way];
            }
            month(w);
        }
    }

    #[test]
    fn a_chief_gives_up_what_fails_and_stays_with_what_works() {
        let (mut w, chief) = world();
        assert_eq!(Policy::chosen_by(w.sim(chief)), Policy::KinFirst);
        years(&mut w, 10, [0.0; 4]);
        assert_eq!((choice(&w, chief), w.stats.lessons.changes), (Policy::KinFirst, [0; 3]), "nothing wrong with it");
        // Merit, equal, need, kin-first: only the last two fail.
        years(&mut w, 8, [0.0, 0.0, 0.5, 0.5]);
        let after = choice(&w, chief);
        assert!(matches!(after, Policy::Merit | Policy::Equal), "{after:?}");
        let changes: u32 = w.stats.lessons.changes.iter().sum();
        assert!(changes >= 1 && w.stats.lessons.against_nature > 0);
        assert!(w.chronicle.iter().any(|e| e.text.contains("gave up kin-first sharing")));
        years(&mut w, 8, [0.0, 0.0, 0.5, 0.5]);
        assert_eq!(choice(&w, chief), after, "and that was that");
        // One who never learns.
        let (mut w, chief) = world();
        w.cfg.lessons = false;
        years(&mut w, 8, [0.0, 0.0, 0.0, 0.9]);
        assert_eq!((choice(&w, chief), w.tribe.lessons), (Policy::KinFirst, Lessons::default()));
    }

    #[test]
    fn a_chief_minds_what_their_genes_have_them_mind() {
        // Kin eat well while everybody else goes hungry, or the other way around.
        let changed = |nat: [f32; 4], kin_hungry: bool| {
            let (mut w, chief) = world();
            nature(&mut w, chief, nat);
            let first = Policy::chosen_by(w.sim(chief));
            for _ in 0..36 {
                w.month += 1;
                for &m in &w.tribe.members.clone() {
                    let own = m == chief;
                    w.sim_mut(m).starvation = if own == kin_hungry { 0.3 } else { 0.0 };
                }
                month(&mut w);
            }
            choice(&w, chief) != first
        };
        let (family, everyone) = ([20.0, 95.0, 1.0, 40.0], [95.0, 1.0, 1.0, 40.0]);
        assert_eq!((changed(family, true), changed(everyone, true)), (true, false));
        assert_eq!((changed(family, false), changed(everyone, false)), (false, true));
    }

    #[test]
    fn the_ambitious_mind_being_stood_up_to_and_the_traditional_are_slow() {
        let changed = |nat: [f32; 4]| {
            let (mut w, chief) = world();
            nature(&mut w, chief, nat);
            for m in 0..36 {
                w.month += 1;
                month(&mut w);
                if m % 9 == 0 {
                    challenged(&mut w);
                }
            }
            w.stats.lessons.changes
        };
        assert_eq!(changed([20.0, 10.0, 95.0, 10.0]), [0, 0, 1]);
        assert_eq!(changed([20.0, 95.0, 1.0, 10.0]), [0; 3]);
        // Hungry for years: how long until something else is tried?
        let holds = |tradition: f32| {
            let (mut w, chief) = world();
            nature(&mut w, chief, [20.0, 40.0, 90.0, tradition]);
            (1..60).find(|_| {
                years(&mut w, 1, [0.12; 4]);
                choice(&w, chief) != Policy::KinFirst
            })
        };
        assert!(holds(0.0).unwrap() < holds(100.0).unwrap_or(60), "{:?} {:?}", holds(0.0), holds(100.0));
    }

    #[test]
    fn the_next_chief_and_those_who_leave_know_what_was_tried_and_it_fades() {
        let (mut w, chief) = world();
        years(&mut w, 2, [0.0, 0.0, 0.6, 0.6]);
        let known = w.tribe.lessons.records;
        assert!(known[Policy::KinFirst as usize].years > 1.5);
        assert_eq!(taken_along(&w).records, known);
        // The next one leans the same way, but has been warned.
        let next = w.tribe.members[1];
        nature(&mut w, next, [20.0, 60.0, 90.0, 50.0]);
        (w.sim_mut(chief).alive, w.tribe.chief) = (false, Some(next));
        assert_eq!(Policy::chosen_by(w.sim(next)), Policy::KinFirst);
        years(&mut w, 1, [0.0; 4]);
        assert_ne!(choice(&w, next), Policy::KinFirst);
        assert_eq!(w.stats.lessons.forewarned, 1);
        years(&mut w, 60, [0.0; 4]);
        assert!(w.tribe.lessons.records[Policy::KinFirst as usize].years < 0.1);
    }

    #[test]
    fn deaths_from_hunger_count_and_giving_in_teaches_too() {
        let (mut w, _) = world();
        years(&mut w, 1, [0.0; 4]);
        w.month += 1;
        month(&mut w);
        let of = |w: &World| w.tribe.lessons.running.sum;
        let (elder, starved) = (w.tribe.members[5], w.tribe.members[6]);
        w.kill(elder, DeathCause::OldAge);
        assert_eq!(of(&w), Year::default());
        w.kill(starved, DeathCause::Starvation);
        assert!(of(&w).hunger > 0.0 && of(&w).kin == 0.0);
        // The chief is made to share alike.
        w.tribe.concession_until = w.month + 25;
        years(&mut w, 2, [0.0; 4]);
        assert!(w.tribe.lessons.records[Policy::Equal as usize].years > 1.0);
        assert_eq!(w.stats.lessons.years[Policy::KinFirst as usize], 2, "the year and what there was of the next");
    }
}
