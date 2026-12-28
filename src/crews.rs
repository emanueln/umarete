//! Thieving crews: people who steal together, and bands of outcasts who live
//! by it.
//!
//! Nobody sets out to found a crew. A thief asks people they trust along, and
//! those who have shared a job do it again. Together they carry off more, keep
//! a lookout, and rob for gain as well as from hunger. What they don't eat
//! goes to whoever leads them, who may win followers by it. A judge who is one
//! of them looks the other way. Whoever is caught may name the rest.
//!
//! Outcasts steal from the camps around them, and those with little to lose at
//! home may run off to join a band that does well.

use crate::bosses;
use crate::camp;
use crate::crime;
use crate::culture;
use crate::farm;
use crate::genes::Trait;
use crate::intertribal;
use crate::outcasts::grown;
use crate::sim::{DeathCause, SimId};
use crate::social;
use crate::violence::{self, Cause};
use crate::warbands;
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;
use rand::seq::SliceRandom;

/// People who steal together.
#[derive(Clone, Debug)]
pub struct Crew {
    pub leader: SimId,
    pub members: Vec<SimId>,
    pub founded: u32,
    pub jobs: u32,
    /// Food taken in all.
    pub takings: f32,
    pub peak: usize,
    pub ended: Option<u32>,
    /// Whether a boss sends them out (see `bosses`), what they were paid to
    /// leave people alone, and how many bosses they have had.
    pub run: bool,
    pub dues: f32,
    pub bosses: u32,
    /// The last theft they were sent on.
    pub last: Option<Job>,
}

/// A theft a boss ordered, for whoever watches (see `live`).
#[derive(Clone, Copy, Debug)]
pub struct Job {
    pub month: u32,
    /// The camps they set out from and robbed.
    pub from: usize,
    pub at: usize,
    pub food: f32,
    pub caught: bool,
}

/// Most people on one job, and most who can keep a crew's secrets.
pub const MOST: usize = 8;
const TRUSTED: usize = 12;
/// People besides their own followers and mates a thief would ask.
const ASKED: usize = 3;
/// Trust between people with no tie to each other.
const ACQUAINTED: f32 = 0.15;
/// What each more pair of feet adds to the chance of being seen, and what a
/// lookout takes off it once there are enough to spare one.
const CLUMSY: f32 = 0.03;
const LOOKOUT: f32 = 0.12;
const SPARE_ONE: usize = 3;
/// Months without a job after which someone is no longer one of the crew.
const IDLE: u32 = 12;
/// Chance a member with nobody to answer to, or no love for their patron,
/// takes the crew's leader for a patron after a job.
const SWORN: f64 = 0.1;
/// What a judge does to the odds of a mate's conviction.
pub const LOOK_AWAY: f32 = 0.3;
/// How bitterly the betrayed take it.
pub const BETRAYED: f32 = 0.7;
/// Monthly chance that a band with every reason to robs a camp nearby.
const PROWL: f32 = 0.5;
/// Steps a band goes to steal.
pub const PROWL_REACH: usize = 3;
/// Keepers of food a band has its eye on.
const MARKS: usize = 6;
/// Months of food each thief can carry.
const CARRY: f32 = 2.0;
/// Chance of a death among outcasts caught stealing: at least, and what full ferocity adds.
const CAUGHT_DEAD: f32 = 0.1;
const CAUGHT_FIERCE: f32 = 0.3;
/// How much of the watch kept over the ground by day still tells at night.
const NIGHT_WATCH: f32 = 0.3;
/// How much a theft sours relations, when nobody saw who and when they did.
const SOURED: f32 = 0.02;
const KNOWN: f32 = 0.05;
/// Monthly chance that someone with nothing to keep them runs off to a band
/// nearby that has done well this past year.
const RUN_OFF: f32 = 0.02;
/// A haul worth telling of, in months of food.
pub const FAMOUS: f32 = 10.0;

/// The crew someone belongs to.
pub fn of(world: &World, id: SimId) -> Option<usize> {
    world.sim(id).crew.map(|c| c as usize)
}

pub fn mates(world: &World, a: SimId, b: SimId) -> bool {
    a != b && world.sim(a).crew.is_some() && world.sim(a).crew == world.sim(b).crew
}

/// How far someone would trust a thief: mates and kin, and those who follow
/// them, or whom they follow.
pub(crate) fn trust(world: &World, who: SimId, thief: SimId) -> f32 {
    let s = world.sim(who);
    let loyal = s.t(Trait::Loyalty) / 100.0;
    let mut trust = ACQUAINTED;
    if mates(world, who, thief) {
        trust = trust.max(0.4 + 0.6 * loyal);
    }
    if social::close_kin(s, world.sim(thief)) {
        trust = trust.max(0.3 + 0.7 * social::kin_bias(s));
    }
    if s.patron == Some(thief) || world.sim(thief).patron == Some(who) {
        trust = trust.max(loyal);
    }
    trust
}

/// What makes someone ready to steal: real want, greed, a grievance against those
/// above them, and having no good name to lose.
pub fn readiness(world: &World, id: SimId) -> f32 {
    ready(world, id, crime::desperation(world.sim(id).starvation))
}

fn ready(world: &World, id: SimId, want: f32) -> f32 {
    let s = world.sim(id);
    want / (1.0 + want) + crime::greed(s) + 0.2 * s.grievance.min(1.0) + 0.3 * s.infamy
}

/// Who goes along on a thief's job against `victim`. The thief comes first.
pub fn gather(world: &mut World, adults: &[SimId], thief: SimId, victim: SimId) -> Vec<SimId> {
    let mut party = vec![thief];
    if !world.cfg.crews {
        return party;
    }
    let crew = world.sim(thief).crew;
    let near: Vec<SimId> = adults
        .iter()
        .copied()
        .filter(|&x| x != thief && x != victim && world.sim(x).alive && !world.sim(x).sits_out && camp::within_reach(world, thief, x) && !crate::living::is(world, x))
        // Someone in another crew has mates of their own.
        .filter(|&x| world.sim(x).crew.is_none() || world.sim(x).crew == crew)
        .collect();
    let close = |x: SimId| {
        let s = world.sim(x);
        mates(world, x, thief) || s.patron == Some(thief) || social::close_kin(s, world.sim(thief))
    };
    let (mut asked, others): (Vec<SimId>, Vec<SimId>) = near.into_iter().partition(|&x| close(x));
    asked.extend(social::sample(&others, ASKED, &mut world.rng));
    for x in asked {
        if party.len() >= MOST {
            break;
        }
        let chance = 2.0 * readiness(world, x) * trust(world, x, thief) * (1.0 - crime::bond(world, x, victim));
        if world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            party.push(x);
        }
    }
    party
}

/// How much more, or less, likely a party of this size is to be seen.
pub fn exposure(n: usize) -> f32 {
    CLUMSY * (n - 1) as f32 - if n >= SPARE_ONE { LOOKOUT } else { 0.0 }
}

/// A party has done a job together: they are a crew, if they weren't already.
/// Returns whoever leads it.
pub fn bond_by_job(world: &mut World, party: &[SimId], food: f32) -> SimId {
    let thief = party[0];
    let month = world.month;
    let c = of(world, thief).unwrap_or_else(|| {
        world.crews.push(Crew { leader: thief, members: vec![thief], founded: month, jobs: 0, takings: 0.0, peak: 1, ended: None, run: false, dues: 0.0, bosses: 1, last: None });
        world.sim_mut(thief).crew = Some(world.crews.len() as u32 - 1);
        world.crews.len() - 1
    });
    for &id in party {
        world.sim_mut(id).last_job = month;
        // The sworn may lend a gang a hand, but their company is their warband.
        if world.cfg.warbands && world.crews[c].run && warbands::of(world, id).is_some() {
            continue;
        }
        if world.sim(id).crew.is_none() && world.crews[c].members.len() < TRUSTED {
            world.sim_mut(id).crew = Some(c as u32);
            world.crews[c].members.push(id);
        }
    }
    let crew = &mut world.crews[c];
    crew.jobs += 1;
    crew.takings += food;
    crew.peak = crew.peak.max(crew.members.len());
    let leader = crew.leader;
    for &id in party {
        let s = world.sim(id);
        let free = s.patron.is_none() || (s.grievance > 0.5 && s.patron != Some(leader));
        let leads = world.tribe.members.iter().any(|&m| world.sim(m).alive && world.sim(m).patron == Some(id));
        if id == leader || !free || leads || s.is_bound(month) || world.tribe.chief == Some(id) || !world.tribe.members.contains(&leader) {
            continue;
        }
        if !social::would_cycle(world, id, leader) && world.rng.gen_bool(SWORN) {
            social::change_patron(world, id, Some(leader));
            world.stats.crew_sworn += 1;
        }
    }
    leader
}

/// One of a party was found guilty. They may name the others, the readier the
/// harsher the tribe and the less they care for them. Returns those named.
pub fn questioned(world: &mut World, caught: SimId, party: &[SimId]) -> Vec<SimId> {
    let others: Vec<SimId> = party.iter().copied().filter(|&x| x != caught && world.sim(x).alive).collect();
    if others.is_empty() {
        return others;
    }
    let harsh = world.tribe.customs[culture::HARSHNESS];
    let mut named = Vec::new();
    for x in others {
        let chance = (0.3 + 0.5 * harsh) * (1.0 - trust(world, caught, x));
        if world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            violence::resent(world, x, caught, BETRAYED, Cause::Judged);
            named.push(x);
        }
    }
    if named.is_empty() {
        world.stats.kept_silent += 1;
    } else {
        world.stats.crews_betrayed += 1;
        // Nobody works with them again.
        leave(world, caught);
        let tribe = world.tribe.id;
        let who = if named.len() == 1 { person(named[0]) } else { format!("{} and {} more", person(named[0]), named.len() - 1) };
        let text = format!("{}, caught stealing, gave away {who}", person(caught));
        world.chronicle(ChronicleKind::Blood, 1, tribe, text);
    }
    named
}

pub fn leave(world: &mut World, id: SimId) {
    if let Some(c) = world.sim_mut(id).crew.take() {
        world.crews[c as usize].members.retain(|&m| m != id);
    }
}

/// A big haul gets talked about, if not by name.
pub fn boast(world: &mut World, leader: SimId, party: usize, victim: SimId, tribe: u32, food: f32) {
    if food >= FAMOUS {
        let with = match party {
            0 | 1 => String::new(),
            2 => " and another".to_string(),
            n => format!(" and {} others", n - 1),
        };
        let text = format!("{}{with} robbed {} of {food:.0} months of food", person(leader), person(victim));
        world.chronicle(ChronicleKind::Blood, 1, tribe, text);
    }
}

/// Once a month: crews lose their dead and those who moved away, find a new
/// leader if they must, and drift apart when there are no more jobs.
fn upkeep(world: &mut World) {
    let month = world.month;
    let mut home: std::collections::HashMap<SimId, u32> = Default::default();
    for c in world.crews.iter().filter(|c| c.ended.is_none()) {
        for &m in &c.members {
            home.insert(m, u32::MAX);
        }
    }
    if home.is_empty() {
        return;
    }
    for t in &world.tribes {
        for m in &t.members {
            if let Some(h) = home.get_mut(m).filter(|_| world.sim(*m).alive) {
                *h = t.id;
            }
        }
    }
    for c in 0..world.crews.len() {
        if world.crews[c].ended.is_some() {
            continue;
        }
        let gone = |id: &SimId| home.get(id).is_none_or(|&h| h == u32::MAX);
        let mut crew = world.crews[c].clone();
        if gone(&crew.leader) || !crew.members.contains(&crew.leader) {
            // The boldest takes over.
            let bold = |id: &SimId| world.sim(*id).t(Trait::Ambition) + 20.0 * social::renown(world.sim(*id));
            let next = crew.members.iter().copied().filter(|m| !gone(m)).max_by(|a, b| bold(a).total_cmp(&bold(b)).then(b.cmp(a)));
            let next = if crew.run {
                let left: Vec<SimId> = crew.members.iter().copied().filter(|m| !gone(m)).collect();
                bosses::heir(world, &left)
            } else {
                next
            };
            if let Some(new) = next.filter(|_| crew.run && crew.members.len() > 2) {
                world.stats.bosses.inherited += 1;
                crew.bosses += 1;
                let text = format!("{} took over the thieves of {}", person(new), person(crew.leader));
                world.chronicle(ChronicleKind::Blood, 1, world.sim(new).tribe, text);
            }
            crew.leader = next.unwrap_or(crew.leader);
        }
        let place = home.get(&crew.leader).copied().unwrap_or(u32::MAX);
        let (stay, out): (Vec<SimId>, Vec<SimId>) = crew.members.iter().copied().partition(|m| !gone(m) && home[m] == place && month - world.sim(*m).last_job <= IDLE);
        for m in out {
            world.sim_mut(m).crew = None;
        }
        crew.members = stay;
        if crew.members.len() < 2 {
            for &m in &crew.members {
                world.sim_mut(m).crew = None;
            }
            crew.ended = Some(month);
        }
        world.stats.crew_months += crew.members.len() as u32;
        world.crews[c] = crew;
    }
}

/// A month's crime between tribes: outcasts steal, and people run off to them.
pub fn month(world: &mut World) {
    if !world.cfg.crews || !world.cfg.crime {
        return;
    }
    upkeep(world);
    for t in 0..world.tribes.len() {
        if world.tribes[t].outcast.is_some() {
            prowl(world, t);
        }
    }
    for t in 0..world.tribes.len() {
        if world.tribes[t].outcast.is_some() && world.month < world.tribes[t].fed_until {
            run_off(world, t);
        }
    }
}

/// A band of outcasts robs a camp within reach by night.
fn prowl(world: &mut World, t: usize) {
    let band: Vec<SimId> = grown(world, t).into_iter().filter(|&id| !crate::living::is(world, id) && !world.sim(id).sits_out && !world.sim(id).is_bound(world.month)).collect();
    if band.is_empty() {
        return;
    }
    // With no neighbours to answer to, any hunger will do.
    let ready = band.iter().map(|&id| ready(world, id, world.sim(id).starvation.max(0.0))).sum::<f32>() / band.len() as f32;
    if !world.rng.gen_bool((PROWL * ready).clamp(0.0, 1.0) as f64) {
        return;
    }
    let at = world.sim(band[0]).camp;
    if at == camp::NO_CAMP {
        return;
    }
    // Whoever keeps food in a camp nearby: the heads of networks, and farmers.
    let mut marks: Vec<(usize, SimId)> = Vec::new();
    for o in 0..world.tribes.len() {
        if world.tribes[o].outcast.is_some() {
            continue;
        }
        let keeps = |id: SimId| {
            let s = world.sim(id);
            s.camp != camp::NO_CAMP && s.store.max(s.grain) > 0.5 && camp::distance(world, at, s.camp) <= PROWL_REACH
        };
        marks.extend(grown(world, o).into_iter().filter(|&id| keeps(id)).map(|id| (o, id)));
    }
    let known: Vec<(usize, SimId)> = marks.choose_multiple(&mut world.rng, MARKS).copied().collect();
    // The most food for the least risk.
    let wealth = |id: SimId| {
        let s = world.sim(id);
        s.store.max(s.grain) * (1.0 - NIGHT_WATCH * world.land.watch[s.camp])
    };
    // Nobody robs their own kin.
    let kin = |id: SimId| band.iter().any(|&b| social::close_kin(world.sim(b), world.sim(id)));
    let Some(&(o, victim)) = known.iter().filter(|m| !kin(m.1)).max_by(|a, b| wealth(a.1).total_cmp(&wealth(b.1)).then(b.1.cmp(&a.1))) else {
        return;
    };
    let party: Vec<SimId> = band.iter().copied().take(MOST).collect();
    let (us, them) = (world.tribes[t].id, world.tribes[o].id);
    world.stats.prowls += 1;
    let killed = world.stats.deaths[DeathCause::Raid as usize];
    let Ok(food) = break_in(world, us, o, &party, victim, 0.0) else {
        world.stats.prowlers_caught += 1;
        world.stats.prowlers_killed += world.stats.deaths[DeathCause::Raid as usize] - killed;
        return;
    };
    world.stats.prowl_food += food;
    let mut left = food;
    for id in world.tribe_population(&world.tribes[t]).map(|s| s.id).collect::<Vec<_>>() {
        left = crime::eat_one(world, id, left);
    }
    let keeper = crate::household::kept(world, party[0]);
    world.sim_mut(keeper).store += left;
    for &id in &party {
        world.sim_mut(id).thefts += 1;
    }
    world.tribes[t].fed_until = world.month + 12;
    boast(world, keeper, party.len(), victim, them, food);
}

/// A party of one tribe steals from a camp of tribe `o` by night. They take what
/// they can carry, or get nothing if they are seen, and one of them may be
/// killed: the one returned.
pub fn break_in(world: &mut World, us: u32, o: usize, party: &[SimId], victim: SimId, exposed: f32) -> Result<f32, SimId> {
    let (them, spot) = (world.tribes[o].id, world.sim(victim).camp);
    let seen = crime::SEEN_BASE + crime::SEEN_COHESION * world.tribes[o].cohesion + NIGHT_WATCH * world.land.watch[spot] + exposure(party.len()) + exposed;
    if world.rng.gen_bool(seen.clamp(0.0, 1.0) as f64) {
        world.shift_relation(us, them, -KNOWN);
        let thief = *party.choose(&mut world.rng).expect("not empty");
        violence::resent(world, victim, thief, 0.5, Cause::Robbed);
        let deadly = CAUGHT_DEAD + CAUGHT_FIERCE * world.tribes[o].customs[culture::FEROCITY];
        if world.rng.gen_bool(deadly.clamp(0.0, 1.0) as f64) {
            let guards = grown(world, o).into_iter().filter(|&m| !world.sim(m).sits_out);
            let guard = guards.min_by_key(|&m| (camp::steps_to(world, m, spot), m));
            world.kill_by(thief, DeathCause::Raid, guard, Some(format!("when caught stealing from the {}", people(them))));
        }
        return Err(thief);
    }
    let v = world.sim_mut(victim);
    let hoard = if v.grain > v.store { &mut v.grain } else { &mut v.store };
    let food = hoard.min(CARRY * party.len() as f32);
    *hoard -= food;
    if food > 0.0 && world.living.is_some() { crate::living::robbed(world, victim); }
    world.shift_relation(us, them, -SOURED);
    Ok(food)
}

/// People with a grievance, a bad name or mates among the outcasts run off to
/// a band nearby that lives well.
fn run_off(world: &mut World, t: usize) {
    let Some(at) = grown(world, t).first().map(|&id| world.sim(id).camp).filter(|&c| c != camp::NO_CAMP) else { return };
    let month = world.month;
    for o in 0..world.tribes.len() {
        if world.tribes[o].outcast.is_some() {
            continue;
        }
        for id in grown(world, o) {
            let s = world.sim(id);
            if crate::living::is(world, id) || s.camp == camp::NO_CAMP || camp::distance(world, at, s.camp) > PROWL_REACH || s.is_bound(month) || month < s.settled_until {
                continue;
            }
            // Those with something of their own to leave stay.
            if s.store > 0.0 || !s.fields.is_empty() || world.tribes[o].chief == Some(id) {
                continue;
            }
            let tie = world.tribes[t].members.iter().any(|&m| social::close_kin(s, world.sim(m)));
            let pull = 0.5 * s.grievance.min(2.0) + s.infamy + s.starvation.clamp(0.0, 1.0) + if tie { 0.5 } else { 0.0 };
            let chance = RUN_OFF * pull * (1.0 - 0.7 * s.t(Trait::Loyalty) / 100.0);
            if pull < 0.5 || !world.tribes[o].members.contains(&id) || !world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
                continue;
            }
            let Some(head) = crate::outcasts::head(world, t) else { return };
            let household = intertribal::household(world, o, id);
            farm::leave_behind(world, o, &household);
            intertribal::move_household(world, o, t, &household, head);
            world.stats.ran_off += household.len() as u32;
            let text = format!("{} left the {} to live with outcasts", person(id), people(world.tribes[o].id));
            world.chronicle(ChronicleKind::Blood, 1, world.tribes[o].id, text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::NO_OWNER;
    use crate::sim::ages;
    use crate::world::{Config, Tribe};

    /// A tribe of `n` single, unrelated adults in one camp, nobody hungry, all
    /// of middling character.
    fn world(n: u32, seed: u64) -> (World, Vec<SimId>) {
        let cfg = Config { grid: 8, founding_tribes: 1, starting_population: n, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        w.rng = rand::SeedableRng::seed_from_u64(seed);
        let m = w.tribes[0].members.clone();
        for &p in &m {
            let s = w.sim_mut(p);
            (s.age, s.partner, s.camp, s.starvation) = (ages::ADULT + 100, None, 0, 0.0);
            for t in Trait::ALL {
                s.traits.set(t, 50.0);
            }
        }
        w.activate(0);
        (w, m)
    }

    #[test]
    fn whoever_is_played_does_not_run_off_to_the_outcasts() {
        let (mut w, m) = world(10, 1);
        crate::living::play_here(&mut w, m[1]);
        w.activate(0);
        let mut band = Tribe::new(w.next_tribe_id, w.tribes[0].election);
        band.outcast = Some(crate::outcasts::Outcast { from: w.tribes[0].id, judge: None });
        band.members = w.tribes[0].members.split_off(7);
        for &x in &band.members { w.sim_mut(x).tribe = band.id; }
        w.tribes.push(band);
        w.sim_mut(m[1]).infamy = 1000.0;
        w.sim_mut(m[1]).store = 0.0;
        run_off(&mut w, 1);
        assert!(w.tribes[0].members.contains(&m[1]));
    }

    #[test]
    fn the_ready_and_trusting_go_along_and_become_a_crew() {
        let (mut joined, mut unready) = (0, 0);
        for seed in 0..40 {
            let (mut w, m) = world(6, seed);
            w.sim_mut(m[1]).patron = Some(m[0]);
            w.sim_mut(m[1]).traits.set(Trait::Loyalty, 100.0);
            for (hungry, count) in [(0.0, &mut unready), (2.0, &mut joined)] {
                w.sim_mut(m[1]).starvation = hungry;
                w.sim_mut(m[1]).traits.set(Trait::Ambition, 0.0);
                let party = gather(&mut w, &m, m[0], m[5]);
                assert_eq!(party[0], m[0]);
                assert!(!party.contains(&m[5]), "nobody robs themselves");
                *count += party.contains(&m[1]) as u32;
            }
            assert_eq!(bond_by_job(&mut w, &[m[0], m[1]], 3.0), m[0]);
            assert!(mates(&w, m[0], m[1]) && !mates(&w, m[0], m[2]));
            assert_eq!((w.crews.len(), w.crews[0].jobs, w.crews[0].takings), (1, 1, 3.0));
        }
        assert_eq!(unready, 0);
        assert!(joined > 35, "{joined} of 40");
    }

    #[test]
    fn the_loyal_keep_quiet_and_the_faithless_talk() {
        let named = |loyalty: f32| {
            (0..40)
                .map(|seed| {
                    let (mut w, m) = world(6, seed);
                    bond_by_job(&mut w, &[m[0], m[1]], 1.0);
                    w.sim_mut(m[1]).traits.set(Trait::Loyalty, loyalty);
                    w.tribe.customs[culture::HARSHNESS] = 1.0;
                    let named = questioned(&mut w, m[1], &[m[0], m[1]]);
                    if !named.is_empty() {
                        assert_eq!(named, vec![m[0]]);
                        assert!(w.sim(m[1]).crew.is_none(), "nobody works with them again");
                        assert!(w.sim(m[0]).grudges.iter().any(|g| g.against == m[1]));
                    }
                    named.len()
                })
                .sum::<usize>()
        };
        assert_eq!(named(100.0), 0);
        assert!(named(0.0) > 10);
    }

    #[test]
    fn crews_end_with_their_jobs() {
        let (mut w, m) = world(6, 1);
        bond_by_job(&mut w, &[m[0], m[1], m[2]], 1.0);
        w.activate(0);
        w.sim_mut(m[0]).alive = false;
        upkeep(&mut w);
        assert_eq!(w.crews[0].members, vec![m[1], m[2]]);
        assert!([m[1], m[2]].contains(&w.crews[0].leader), "someone takes over");
        w.month += IDLE + 1;
        upkeep(&mut w);
        assert!(w.crews[0].ended.is_some());
        assert!(m.iter().all(|&id| !w.sim(id).alive || w.sim(id).crew.is_none()));
    }

    #[test]
    fn what_a_party_brings_home_goes_to_whoever_feeds_them() {
        let put_by = |belonging: bool| {
            (0..200).find_map(|seed| {
                let (mut w, m) = world(10, seed);
                w.cfg.belonging = belonging;
                w.activate(0);
                let id = w.next_tribe_id;
                w.next_tribe_id += 1;
                let mut band = Tribe::new(id, w.tribes[0].election);
                band.outcast = Some(crate::outcasts::Outcast { from: w.tribes[0].id, judge: None });
                band.members = m[7..].to_vec();
                w.tribes[0].members.retain(|x| !m[7..].contains(x));
                w.tribes.push(band);
                for &x in &m[7..] {
                    (w.sim_mut(x).camp, w.sim_mut(x).starvation, w.sim_mut(x).store) = (2, 1.0, 0.0);
                }
                w.sim_mut(m[7]).patron = Some(m[8]);
                w.sim_mut(m[0]).store = 20.0;
                prowl(&mut w, 1);
                (w.sim(m[0]).store < 20.0).then(|| [w.sim(m[7]).store, w.sim(m[8]).store])
            })
        };
        assert_eq!((put_by(true), put_by(false)), (Some([0.0, 3.0]), Some([3.0, 0.0])));
    }

    #[test]
    fn hungry_outcasts_rob_the_camp_next_door() {
        let (mut robbed, mut caught) = (0, 0);
        for seed in 0..150 {
            let (mut w, m) = world(10, seed);
            w.activate(0);
            let id = w.next_tribe_id;
            w.next_tribe_id += 1;
            let mut band = Tribe::new(id, w.tribes[0].election);
            band.outcast = Some(crate::outcasts::Outcast { from: w.tribes[0].id, judge: None });
            band.members = m[7..].to_vec();
            w.tribes[0].members.retain(|x| !m[7..].contains(x));
            w.tribes.push(band);
            w.land.owner.iter_mut().filter(|o| **o == id).for_each(|o| *o = NO_OWNER);
            for &x in &m[7..] {
                (w.sim_mut(x).camp, w.sim_mut(x).starvation) = (2, 1.0);
            }
            w.sim_mut(m[0]).store = 20.0;
            prowl(&mut w, 1);
            let taken = 20.0 - w.sim(m[0]).store;
            caught += w.stats.prowlers_caught;
            if taken > 0.0 {
                robbed += 1;
                assert_eq!(taken, 6.0, "what three can carry");
                assert!(m[7..].iter().all(|&x| w.sim(x).starvation == 0.0));
                assert_eq!(m[7..].iter().map(|&x| w.sim(x).store).sum::<f32>(), 3.0, "the rest is put by");
                assert!(w.month < w.tribes[1].fed_until);
            }
        }
        assert!(robbed > 5 && caught > 5, "{robbed} robbed, {caught} caught");
    }
}
