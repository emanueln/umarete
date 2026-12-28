//! Labour owed to the ruler: farmers called up between harvest and sowing to build what the
//! ruler wants built.
//!
//! Without this, walls, temples and ditches are built by those who want them: patrons pay wages out
//! of a chest (see `publicworks`), townspeople give their free time to the wall (see `sieges`), and
//! households dig the ditches their own fields need (see `earthworks`). In the Bronze and Iron Ages a
//! ruler could also demand the work itself.
//!
//! **Who can call.** A chief of a settled people, whose harvest is in and who has something to build at
//! the seat: a wall of stone round the town where there is a palisade and someone knows masonry, a
//! great temple or another public work there that isn't finished, or else ditches for the fields near
//! a river where someone knows irrigation. How far the call reaches goes with how well the court keeps
//! records of who lives where, and further with clerks, but nobody calls up more men than the work
//! wants, nor for less than six months' work. Whether a ruler calls at all goes with their
//! ambition, once a year.
//!
//! **Who goes.** One man from each household that is called, the head if he can go, else a grown son.
//! The well-born, specialists, fighters by trade, the bound and those already out with a host stay
//! home. Whoever goes is gone for three months and does next to nothing for their household meanwhile;
//! if that runs into sowing, the household feels it.
//!
//! **What it costs.** Heavy work eats half again what someone eats at rest. The ruler feeds those at
//! work out of whatever their store holds beyond what their own household eats in four months; whoever
//! isn't fed goes hungry for it. Every month at the ruler's work adds to the grievance of the highest the
//! worker follows short of the ruler (or the worker, who follows nobody), and grievance is what turns people against a
//! ruler (see `politics`).
//!
//! Draws from `World::corvee_rng`. With `--no-corvee` nobody is called up, as before.

use std::collections::BTreeMap;

use rand::Rng;
use rand::seq::SliceRandom;

use crate::earthworks;
use crate::farm;
use crate::genes::Trait;
use crate::household;
use crate::nobility;
use crate::publicworks;
use crate::sieges;
use crate::sim::SimId;
use crate::social;
use crate::specialists;
use crate::tech::{self, Tech};
use crate::writing;
use crate::world::{ChronicleKind, World, people};

/// Share of households a chief can call up without any records, and how far good records and clerks
/// take it.
const CUSTOM: f32 = 0.1;
const ROLLS: f32 = 0.25;
const CLERKS: f32 = 0.1;
/// Months someone called up is gone.
const SERVICE: u32 = 3;
/// Share of a month's work that someone at the ruler's work gets done, and share of their own work
/// their household still has.
const PACE: f32 = 0.8;
pub(crate) const LEFT: f32 = 0.2;
/// Food heavy work eats in a month beyond what someone eats at rest, out of the ruler's store, and
/// months of what the ruler's household eats that the ruler keeps back before feeding anyone.
const RATION: f32 = 0.5;
const KEEPS: f32 = 4.0;
/// Grievance a month of it adds.
const GRUDGE: f32 = 0.05;
/// Households a people needs before anyone calls them up, and the fewest months of work worth
/// calling anyone up for.
const FEWEST: usize = 6;
const LEAST: f32 = 6.0;

/// What the ruler has people build.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Project {
    Wall(usize),
    /// Whatever public work on that parcel isn't finished, else isn't whole.
    PublicWork(usize),
    Ditch(usize),
    /// The ruler's own tomb on that parcel (see `afterlife`).
    Tomb(usize),
}

/// Someone called up: until when, for which people, on what.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Duty {
    pub until: u32,
    pub tribe: u32,
    pub work: Project,
}

/// Who is at the ruler's work now, and the year each people was last called up.
#[derive(Clone, Debug, Default)]
pub struct Corvee {
    pub duties: BTreeMap<SimId, Duty>,
    called: BTreeMap<u32, u32>,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Calls, people called up, months they served and months' rations rulers fed them.
    pub calls: u32,
    pub called: u32,
    pub months: f64,
    pub fed: f64,
    /// Months of work on walls, public works, ditches and rulers' tombs, and those finished by it.
    pub work: [f64; 4],
    pub finished: [u32; 4],
}

/// How it stands at a year's end.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Year {
    pub serving: u32,
    pub calls: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.corvee && world.cfg.farming
}

/// Whether someone is at the ruler's work this month.
pub(crate) fn out(world: &World, id: SimId) -> bool {
    world.corvee.duties.contains_key(&id)
}

/// What the active tribe's ruler would have built, if anything, and the months of work it wants.
fn project(world: &World) -> Option<(Project, f32)> {
    let tribe = &world.tribe;
    let chief = world.sim(tribe.chief?);
    let seat = tribe.realm.seat.unwrap_or(chief.camp);
    if seat < world.land.len() && sieges::wants_wall(world, seat) && sieges::wall_left(world, seat) >= LEAST {
        return Some((Project::Wall(seat), sieges::wall_left(world, seat)));
    }
    if let Some((cell, left)) = crate::afterlife::left(world, chief.id).filter(|&(_, left)| left >= LEAST) {
        return Some((Project::Tomb(cell), left));
    }
    if let Some((_, left)) = publicworks::unfinished(world, tribe.id, seat).filter(|&(_, left)| left >= LEAST) {
        return Some((Project::PublicWork(seat), left));
    }
    if !earthworks::on(world) || !tech::tribe_masters(world, Tech::Irrigation) {
        return None;
    }
    let left = |c: usize| earthworks::ditch_left(&world.land, c);
    let c = tribe.cells.iter().copied().filter(|&c| earthworks::water(&world.land, c) >= 0.7 && left(c) >= LEAST).max_by(|&a, &b| left(a).total_cmp(&left(b)).then(b.cmp(&a)))?;
    Some((Project::Ditch(c), left(c)))
}

/// The man of a household who would go: the head, else a grown son.
fn who_goes(world: &World, head: SimId, chosen: &[SimId]) -> Option<SimId> {
    let free = |id: SimId| {
        let s = world.sim(id);
        s.alive && s.is_adult() && !s.is_female() && s.bond.is_none() && s.role.is_none() && !specialists::is_fighter(s) && !nobility::noble(world, id) && !crate::levies::out(world, id) && world.tribe.chief != Some(id) && !out(world, id) && world.tribe.members.contains(&id)
    };
    std::iter::once(head).chain(world.sim(head).children.iter().copied()).find(|&id| free(id) && !chosen.contains(&id))
}

fn wanted(world: &World) -> Result<(Project, f32), &'static str> {
    if !on(world) || !world.tribe.chiefdom { return Err("your people owe no labour"); }
    if world.corvee.called.get(&world.tribe.id) == Some(&(world.month / 12)) { return Err("you already called them this year"); }
    if !farm::rests(world, &world.tribe.cells) { return Err("wait until the fields lie idle"); }
    project(world).ok_or("no work needs so many hands")
}

fn farms(world: &World) -> Vec<SimId> {
    world.tribe.members.iter().copied().filter(|&m| !world.sim(m).fields.is_empty() && world.sim(m).alive).collect()
}

fn workers(world: &World, heads: Vec<SimId>, left: f32) -> Vec<SimId> {
    let clerks = tech::tribe_masters(world, Tech::Bureaucracy) as u8 as f32;
    let reach = CUSTOM + ROLLS * world.tribe.records.clamp(0.0, 1.0) + CLERKS * clerks;
    // As many as the work wants, as far as the ruler's reach goes.
    let quota = ((reach * heads.len() as f32).round() as usize).min((left / (PACE * SERVICE as f32)).ceil() as usize);
    let mut chosen = Vec::new();
    for h in heads {
        if chosen.len() >= quota { break; }
        if let Some(w) = who_goes(world, h, &chosen) { chosen.push(w); }
    }
    chosen
}

fn call(world: &mut World) {
    let Some(chief) = world.tribe.chief else { return };
    if crate::living::is(world, chief) { return; }
    let Ok((work, left)) = wanted(world) else { return };
    world.corvee.called.insert(world.tribe.id, world.month / 12);
    let ambition = f64::from(world.sim(chief).t(Trait::Ambition) / 100.0);
    if !world.corvee_rng.gen_bool(ambition.clamp(0.0, 1.0)) { return; }
    let mut heads = farms(world);
    if heads.len() < FEWEST { return; }
    heads.shuffle(&mut world.corvee_rng);
    send(world, work, workers(world, heads, left), world.month + SERVICE);
}

/// Draw up the same roll for the offer and the order. Only the order spends the draw.
pub(crate) fn order(world: &mut World, send_now: bool) -> Result<String, &'static str> {
    let (work, left) = wanted(world)?;
    let mut heads = farms(world);
    if heads.len() < FEWEST { return Err("too few households have fields"); }
    let mut dice = world.living_rng.clone();
    heads.shuffle(&mut dice);
    let men = workers(world, heads, left);
    if men.is_empty() { return Err("no one can leave the fields"); }
    let what = match work {
        Project::Wall(_) => "the town wall",
        Project::PublicWork(cell) => {
            let (i, _) = publicworks::unfinished(world, world.tribe.id, cell).unwrap();
            world.public_works.all[i].kind.the()
        }
        Project::Ditch(_) => "irrigation ditches",
        Project::Tomb(_) => "your tomb",
    };
    let n = men.len();
    let who = if n == 1 { "one man".into() } else { format!("{n} men") };
    if send_now {
        world.living_rng = dice;
        world.corvee.called.insert(world.tribe.id, world.month / 12);
        // Between months their first month of work still lies ahead, before the next call.
        send(world, work, men, world.month + SERVICE - 1);
        Ok(format!("You called {who} to work on {what}"))
    } else {
        Ok(format!("Call {who} for up to {SERVICE} months on {what}. You feed them from your store."))
    }
}

fn send(world: &mut World, work: Project, men: Vec<SimId>, until: u32) {
    let id = world.tribe.id;
    let called = men.len() as u32;
    for w in men { world.corvee.duties.insert(w, Duty { until, tribe: id, work }); }
    if called == 0 {
        return;
    }
    let t = &mut world.stats.corvee;
    t.calls += 1;
    t.called += called;
    if t.calls == 1 {
        let what = match work {
            Project::Wall(_) => "a wall of stone round their town",
            Project::PublicWork(_) => "the ruler's great work",
            Project::Ditch(_) => "ditches for the fields",
            Project::Tomb(_) => "the ruler's tomb",
        };
        world.chronicle(ChronicleKind::Tribe, 2, id, format!("The {} called up {called} men from their fields to build {what}, the first anywhere a ruler did so", people(id)));
    }
}

/// Everyone of a people on a work goes home.
fn release(world: &mut World, tribe: u32, work: Project) {
    world.corvee.duties.retain(|_, x| !(x.tribe == tribe && x.work == work));
}

/// Once a month in the active tribe: those at the ruler's work do it, those whose time is up go
/// home, and the ruler may call up more.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let id = world.tribe.id;
    let month = world.month;
    // Those of a people that is no more have nobody to answer to.
    world.corvee.duties.retain(|_, d| d.until >= month);
    let mine: Vec<(SimId, Duty)> = world.corvee.duties.iter().filter(|(_, d)| d.tribe == id).map(|(&w, &d)| (w, d)).collect();
    let chief = world.tribe.chief.filter(|&c| world.sim(c).alive);
    // The food is in the larder of whoever's hearth the ruler eats at.
    let larder = chief.map(|c| household::owner(world, c));
    let mut spare = match chief {
        Some(c) if !mine.is_empty() => (world.sim(household::owner(world, c)).store - KEEPS * writing::need_among(world, c, &world.tribe.members)).max(0.0),
        _ => 0.0,
    };
    for (w, d) in mine {
        if !world.corvee.duties.contains_key(&w) {
            continue;
        }
        let s = world.sim(w);
        if !s.alive || s.tribe != id {
            world.corvee.duties.remove(&w);
            continue;
        }
        let (done, k) = match d.work {
            Project::Wall(cell) => (sieges::labour(world, cell, w, PACE), 0),
            Project::PublicWork(cell) => (publicworks::labour(world, cell, w, PACE), 1),
            Project::Ditch(cell) => (earthworks::dig(world, cell, w, PACE), 2),
            Project::Tomb(cell) => (crate::afterlife::labour(world, cell, PACE), 3),
        };
        // Whatever was to be built is up, or gone: everyone on it goes home.
        let Some(done) = done else {
            release(world, id, d.work);
            continue;
        };
        let fed = RATION.min(spare);
        if let Some(l) = larder {
            spare -= fed;
            world.sim_mut(l).store -= fed;
            crate::living::spent_food(world, l, fed, 0.0, "fed people called up to work");
        }
        world.sim_mut(w).starvation += RATION - fed;
        let follows = social::patrons_of(world, w).take_while(|&p| Some(p) != chief).last().unwrap_or(w);
        world.sim_mut(follows).grievance += GRUDGE;
        let t = &mut world.stats.corvee;
        (t.months, t.fed) = (t.months + 1.0, t.fed + f64::from(fed / RATION));
        t.work[k] += f64::from(PACE);
        if done {
            t.finished[k] += 1;
            release(world, id, d.work);
        } else if d.until <= month {
            world.corvee.duties.remove(&w);
        }
    }
    call(world);
}

pub(crate) fn year(world: &World) -> Year {
    Year { serving: world.corvee.duties.len() as u32, calls: world.stats.corvee.calls }
}

pub(crate) const CSV_HEAD: &str = ",corvee_serving,corvee_calls";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{}", self.serving, self.calls)
    }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.corvee;
    let tombs = if crate::afterlife::on(world) { format!("; {:.0} months on rulers' tombs, which finished {}", t.work[3], t.finished[3]) } else { String::new() };
    format!(
        "Labour owed to rulers: {} calls, {} men called up, {:.0} months served, {:.0} of them fed by the ruler; {:.0} months on walls, {:.0} on public works and {:.0} on ditches, which finished or mended {} walls and {} public works and watered all the fields of {} parcels{tombs}",
        t.calls, t.called, t.months, t.fed, t.work[0], t.work[1], t.work[2], t.finished[0], t.finished[1], t.finished[2]
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    #[test]
    fn nobody_is_called_without_it() {
        let cfg = Config { starting_population: 40, farming: true, corvee: false, ..Config::bare() };
        let mut w = World::new(cfg, 1);
        let rng = w.corvee_rng.clone();
        w.activate(0);
        month(&mut w);
        assert!(w.corvee.duties.is_empty());
        assert_eq!(w.corvee_rng, rng, "no draws");
    }

    #[test]
    fn men_at_work_are_fed_from_the_larder_the_ruler_eats_from() {
        let cfg = Config { starting_population: 40, farming: true, earthworks: true, household_stores: true, corvee: true, ..Config::bare() };
        let mut w = World::new(cfg, 1);
        w.activate(0);
        let m = w.tribe.members.clone();
        let (ruler, husband, worker) = (m[0], m[1], m[2]);
        for &id in &m {
            let s = w.sim_mut(id);
            (s.age, s.partner, s.patron, s.store, s.starvation, s.grievance) = (crate::sim::ages::ADULT + 80, None, None, 0.0, 0.0, 0.0);
            s.sex = if id == ruler { crate::sim::Sex::Female } else { crate::sim::Sex::Male };
        }
        (w.sim_mut(ruler).partner, w.sim_mut(husband).partner) = (Some(husband), Some(ruler));
        assert_eq!(household::owner(&w, ruler), husband);
        w.sim_mut(husband).store = 100.0;
        (w.tribe.chief, w.tribe.chiefdom) = (Some(ruler), true);
        w.land.plots[0] = 500;
        earthworks::untouched(&mut w.land);
        let until = w.month + SERVICE;
        w.corvee.duties.insert(worker, Duty { until, tribe: w.tribe.id, work: Project::Ditch(0) });
        assert!(out(&w, worker));
        for _ in 0..SERVICE {
            w.month += 1;
            month(&mut w);
        }
        assert!(!out(&w, worker), "home after three months");
        assert_eq!((w.sim(ruler).store, w.sim(husband).store), (0.0, 100.0 - SERVICE as f32 * RATION));
        assert_eq!(w.sim(worker).starvation, 0.0);
        assert!((w.sim(worker).grievance - SERVICE as f32 * GRUDGE).abs() < 1e-5);
        assert!(earthworks::share(&w.land, 0, earthworks::Work::Ditch) > 0.0);
    }

    #[test]
    fn csv_columns_match_header() {
        assert_eq!(Year::default().csv().matches(',').count(), CSV_HEAD.matches(',').count());
    }
}
