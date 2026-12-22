//! The live view: a world in a browser page, watched as it runs.
//!
//! `live.html` keeps a world in a worker, moves it on a month at a time and asks
//! for a `view` of it as JSON to draw. A view only reads: watching a world
//! changes nothing in it, so a seed gives the same history as on the command
//! line (the fingerprints both show can be compared). `live.sh` builds the page.

use crate::chronicle::{KINDS, list, or_null, text};
use crate::diet;
use crate::herds;
use crate::land::NO_OWNER;
use crate::sim::{Sim, SimId};
use crate::tech::{self, Tech};
use crate::world::{Config, Tribe, World};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// Fill in the names a chronicle text leaves open.
fn told(world: &World, s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        let Some(end) = rest[at..].find('}').map(|e| at + e) else { break };
        let (kind, id) = rest[at + 1..end].split_at(1);
        match (kind, id.parse::<u32>()) {
            ("p", Ok(id)) => out.push_str(&world.sim(id).name),
            ("t", Ok(id)) => out.push_str(world.lineage.iter().find(|b| b.id == id).map_or("outcasts", |b| &b.name)),
            _ => out.push_str(&rest[at..=end]),
        }
        rest = &rest[end + 1..];
    }
    out + rest
}

/// One camp as `[parcel, people, farmers, goats, cattle, palisade %, head]`.
fn camps(world: &World, tribe: &Tribe) -> String {
    let mut at: BTreeMap<usize, Vec<&Sim>> = BTreeMap::new();
    for s in world.tribe_population(tribe).filter(|s| s.camp < world.land.len()) {
        at.entry(s.camp).or_default().push(s);
    }
    list(at, |(cell, people)| {
        let farmers = people.iter().filter(|s| diet::WAY_NAMES[s.way as usize] == "farmers").count();
        let herd = herds::kept_by(world, &people.iter().map(|s| s.id).collect::<Vec<SimId>>());
        // Somebody to tell the camp by as it moves: its eldest.
        let eldest = people.iter().max_by_key(|s| (s.age, s.id)).map(|s| s.id);
        let fort = 100.0 * world.land.fort[cell];
        format!("[{cell},{},{farmers},{:.0},{:.0},{fort:.0},{}]", people.len(), herd[0], herd[1], or_null(eldest))
    })
}

fn tribe(world: &World, t: &Tribe) -> String {
    let people: Vec<&Sim> = world.tribe_population(t).collect();
    let adults: Vec<&&Sim> = people.iter().filter(|s| s.is_adult()).collect();
    let ways: Vec<usize> = (0..diet::WAYS).map(|w| people.iter().filter(|s| s.way as usize == w).count()).collect();
    // What at least a fifth of the grown-ups know how to do.
    let known = Tech::ALL.into_iter().filter(|&k| 5 * adults.iter().filter(|s| tech::knows(s.knows, k)).count() >= adults.len().max(1));
    let branch = world.lineage.iter().find(|b| b.id == t.id);
    let root = world.root_of(world.known_tribe(t.id)).unwrap_or(0);
    // Peoples of one root get shades of one colour, in order of founding.
    let shade = world.lineage.iter().filter(|b| b.root == root && b.id < t.id).count();
    let hungry = adults.iter().filter(|s| s.starvation > 0.0).count();
    let relations = list(world.tribes.iter().filter(|o| o.id != t.id && world.relation(t.id, o.id).abs() >= 0.05), |o| {
        format!("[{},{:.2}]", o.id, world.relation(t.id, o.id))
    });
    format!(
        "{{\"id\":{},\"outcast\":{},\"name\":{},\"root\":{root},\"shade\":{shade},\"from\":{},\"parent\":{},\"people\":{},\"adults\":{},\"hungry\":{hungry},\"peak\":{},\"chief\":{},\"since\":{},\"cohesion\":{:.2},\"ways\":{},\"knows\":{},\"customs\":{},\"relations\":{relations},\"camps\":{}}}",
        t.id,
        t.outcast.is_some(),
        if t.outcast.is_some() { text("Outcasts") } else { text(&t.name) },
        or_null(branch.map(|b| b.founded)),
        t.outcast.map(|o| o.from).or(branch.and_then(|b| b.parent)).and_then(|p| world.lineage.iter().find(|b| b.id == p)).map_or_else(|| "null".into(), |b| text(&b.name)),
        people.len(),
        adults.len(),
        branch.map_or(people.len(), |b| b.peak.max(people.len())),
        t.chief.map_or_else(|| "null".into(), |c| text(&world.sim(c).name)),
        t.chief_since,
        t.cohesion,
        list(ways, |n| n.to_string()),
        list(known, |k| text(k.name())),
        list(t.customs, |c| format!("{c:.2}")),
        camps(world, t)
    )
}

/// The world as it stands, with what was chronicled and the population of each
/// year since those the page already has.
pub fn view(world: &World, events: usize, years: usize) -> String {
    let cells = 0..world.land.len();
    format!(
        "{{\"seed\":{},\"month\":{},\"mark\":\"{:08x}\",\"side\":{},\"land\":{},\"season\":{},\"owner\":{},\"plots\":{},\"tribes\":{},\"events\":{},\"years\":{}}}",
        world.seed,
        world.month,
        world.fingerprint(),
        world.land.side,
        list(&world.land.fertility, |f| format!("{f:.2}")),
        list(cells, |c| format!("{:.2}", world.land.season(c, world.month))),
        list(&world.land.owner, |&o| if o == NO_OWNER { "-1".into() } else { o.to_string() }),
        list(&world.land.plots, |p| p.to_string()),
        list(&world.tribes, |t| tribe(world, t)),
        list(world.chronicle.iter().skip(events), |e| {
            let kind = KINDS.iter().position(|&k| k == e.kind).expect("listed");
            // A battle as `[aim, from, at, against, won, fallen]`.
            let battle = e.battle.map(|b| format!("[{},{},{},{},{},{}]", b.aim as u8, b.from, b.at, b.against, b.won as u8, e.fallen.len()));
            format!("[{},{kind},{},{},{},{}]", e.month, e.rank, e.tribe, text(&told(world, &e.text)), or_null(battle))
        }),
        list(world.stats.yearly.iter().skip(years), |y| y.population.to_string()),
    )
}

thread_local! {
    static WORLD: RefCell<Option<World>> = const { RefCell::new(None) };
    static VIEW: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Begin the usual world of a seed, given in two halves.
#[unsafe(no_mangle)]
pub extern "C" fn live_start(low: u32, high: u32) {
    let seed = (high as u64) << 32 | low as u64;
    WORLD.with(|w| *w.borrow_mut() = Some(World::new(Config::default(), seed)));
}

/// Move on by a number of months, or until nobody is left.
#[unsafe(no_mangle)]
pub extern "C" fn live_run(months: u32) {
    WORLD.with(|w| {
        if let Some(world) = w.borrow_mut().as_mut() {
            for _ in 0..months {
                if world.is_extinct() {
                    break;
                }
                world.step();
            }
        }
    });
}

/// Write out a view for the page to read. Returns its length; `live_text` says where it is.
#[unsafe(no_mangle)]
pub extern "C" fn live_view(events: u32, years: u32) -> usize {
    let text = WORLD.with(|w| w.borrow().as_ref().map_or_else(String::new, |w| view(w, events as usize, years as usize)));
    VIEW.with(|v| {
        *v.borrow_mut() = text;
        v.borrow().len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn live_text() -> *const u8 {
    VIEW.with(|v| v.borrow().as_ptr())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_watched_world_runs_like_any_other() {
        let cfg = Config { years: 20, ..Config::default() };
        let mut alone = World::new(cfg, 3);
        alone.run();
        live_start(3, 0);
        let mut seen = 0;
        for _ in 0..240 {
            live_run(1);
            seen += live_view(0, 0);
        }
        let mark = WORLD.with(|w| w.borrow().as_ref().unwrap().fingerprint());
        assert_eq!(mark, alone.fingerprint());
        assert!(seen > 0);
    }

    #[test]
    fn a_view_shows_everyone_and_leaves_no_name_open() {
        let mut w = World::new(Config { years: 30, ..Config::default() }, 3);
        w.run();
        let v = view(&w, 0, 0);
        assert!(!v.contains("{p") && !v.contains("{t") && !w.chronicle.is_empty());
        for t in w.landed() {
            assert!(v.contains(&text(&t.name)));
        }
        assert_eq!(told(&w, "a {p0} of {t0}"), format!("a {} of {}", w.sim(0).name, w.lineage[0].name));
        let late = view(&w, w.chronicle.len(), w.stats.yearly.len());
        assert!(late.contains("\"events\":[]") && late.contains("\"years\":[]"), "only what is new");
    }

    #[test]
    fn battles_are_told_with_where_they_were() {
        let mut w = World::new(Config { years: 80, ..Config::default() }, 7);
        w.run();
        let battles: Vec<_> = w.chronicle.iter().filter_map(|e| e.battle.map(|b| (e.tribe, b))).collect();
        assert!(!battles.is_empty());
        for (tribe, b) in &battles {
            assert!(b.from < w.land.len() && b.at < w.land.len() && b.against != *tribe);
        }
        let (tribe, b) = battles[0];
        let shown = format!("[{},{},{},{},{},", b.aim as u8, b.from, b.at, b.against, b.won as u8);
        assert!(view(&w, 0, 0).contains(&shown), "{tribe}: {shown}");
    }

    #[test]
    fn a_seed_can_be_as_large_as_on_the_command_line() {
        live_start(5, 1);
        assert_eq!(WORLD.with(|w| w.borrow().as_ref().unwrap().seed), (1 << 32) + 5);
    }
}
