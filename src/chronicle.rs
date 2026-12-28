//! The chronicle: one run as a page to read in a browser.
//!
//! This side gathers what happened into JSON; `live.html` draws it: the peoples
//! through time, the map year by year, the annals, the feuds and the lives. It is
//! the page of the live view (see `live.rs`), which asks a running world for the
//! same `data`; here a finished history is written into it instead of a world to
//! run. The page is a single file and needs nothing else.

use crate::missions;
use crate::pantheon;
use crate::sim::{DeathCause, SimId};
use crate::violence::FeudEnd;
use crate::world::{ChronicleKind, Ending, World};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

const PAGE: &str = include_str!("live.html");
/// The drawing of the map, and where it goes in the page. The camp on foot (`walk.js`) is only for a
/// world that is still going on, so a chronicle leaves it out.
const MAP: (&str, &str) = ("/*MAP*/", include_str!("map.js"));
/// Where the data goes in the page. Without any it runs a world of its own.
const SLOT: &str = "/*DATA*/null";
/// How many of the most violent and most fruitful people the page knows about,
/// whether or not anything they did was chronicled.
const RECORDS: usize = 5;

pub fn write(world: &World, path: &Path) -> std::io::Result<()> {
    std::fs::write(path, render(world))
}

/// The page with the history in it, and the world as it stood at the end (without the
/// events and the years, which the history has).
fn render(world: &World) -> String {
    let end = crate::live::view(world, world.chronicle.len(), world.stats.yearly.len());
    PAGE.replacen(MAP.0, MAP.1, 1).replacen(SLOT, &format!("{{\"chronicle\":{},\"view\":{end}}}", data(world)), 1)
}

/// The lie of a land of hexes, as more fields of the data. Plain squares add none.
fn geography(world: &World) -> String {
    let land = &world.land;
    if !world.cfg.terrain {
        return String::new();
    }
    format!(
        "{}\"hex\":true,\"parcel_meters\":{:.1},\"terrain\":{},\"rivers\":{},",
        crate::starts::shown(world),
        land.parcel_meters,
        list(&land.terrain, |&t| (t as u8).to_string()),
        list(&land.river_edge, |r| r.to_string()),
    )
}

/// A JSON string that is also safe inside a `<script>`.
pub fn text(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '<' => out.push_str("\\u003c"),
            c if (c as u32) < 0x20 => write!(out, "\\u{:04x}", c as u32).expect("writing to a string"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn list<T>(items: impl IntoIterator<Item = T>, show: impl Fn(T) -> String) -> String {
    let items: Vec<String> = items.into_iter().map(show).collect();
    format!("[{}]", items.join(","))
}

pub fn or_null(x: Option<impl ToString>) -> String {
    x.map_or_else(|| "null".into(), |x| x.to_string())
}

/// Everyone a chronicle text mentions.
fn mentioned(text: &str) -> impl Iterator<Item = SimId> + '_ {
    text.split("{p").skip(1).filter_map(|s| s.split('}').next()?.parse().ok())
}

pub(crate) fn cause(c: DeathCause) -> &'static str {
    match c {
        DeathCause::Starvation | DeathCause::ChildhoodStarvation => "starved",
        DeathCause::MotherDied => "died unborn",
        DeathCause::OldAge => "died of old age",
        DeathCause::Challenge => "killed in a fight over who leads",
        DeathCause::Childbirth => "died in childbirth",
        DeathCause::Raid => "fell in battle",
        DeathCause::Massacre => "massacred",
        DeathCause::Punishment => "punished to death",
        DeathCause::Violence => "killed over a grudge",
        DeathCause::Sickness => "died of a sickness",
        DeathCause::Epidemic => "died in an epidemic",
        DeathCause::PoorFood => "died small, of poor food",
        DeathCause::MineAccident => "killed in a mine collapse",
        DeathCause::Murder => "murdered",
        DeathCause::Disaster => "killed in a disaster",
        DeathCause::Drowned => "drowned at sea",
        DeathCause::Departed => "sailed over the horizon",
        DeathCause::Struck => "struck down by a god",
        DeathCause::Exposed => "was not raised",
        DeathCause::Sacrificed => "killed to follow a ruler into death",
        DeathCause::Witch => "killed as a witch",
    }
}

/// Bands of outcasts that never became a people have no name to print.
fn named(world: &World, s: &str) -> String {
    let mut out = String::new();
    for (i, part) in s.split("{t").enumerate() {
        if i == 0 {
            out.push_str(part);
            continue;
        }
        let id = part.split('}').next().and_then(|id| id.parse().ok());
        match id {
            Some(id) if world.root_of(id).is_none() => {
                out.push_str("outcasts");
                out.push_str(part.split_once('}').map_or("", |x| x.1));
            }
            _ => {
                out.push_str("{t");
                out.push_str(part);
            }
        }
    }
    out
}

/// Who of those the page knows earned a nickname, as `id:[[name, since]]` in
/// turn, as one more field of the data. Without them there is none.
fn nicknames(world: &World, cast: &BTreeSet<SimId>) -> String {
    if !world.cfg.epithets {
        return String::new();
    }
    let each: Vec<String> = cast
        .iter()
        .filter_map(|id| Some((id, world.epithets.get(id)?)))
        .map(|(id, e)| format!("\"{id}\":{}", list(e.all(), |(name, since)| format!("[{},{since}]", text(name.title())))))
        .collect();
    format!(",\"epithets\":{{{}}}", each.join(","))
}

/// Everything the page tells of a history so far. Peoples have those living in them now, events the
/// battle as `[aim, from, at, against, won]` where it is known, and lives the parcel they camp on and, where people have many gods,
/// theirs as `[faith, share]`, the first before the others.
pub(crate) fn data(world: &World) -> String {
    let mut living = std::collections::HashMap::new();
    for s in world.population() {
        *living.entry(s.tribe).or_insert(0u32) += 1;
    }
    let tribes = list(&world.lineage, |b| {
        let (end, how, by) = match b.ended {
            None => (None, "null", None),
            Some((m, Ending::DiedOut)) => (Some(m), "\"died out\"", None),
            Some((m, Ending::Conquered(by))) => (Some(m), "\"conquered\"", Some(by)),
            Some((m, Ending::Joined(by))) => (Some(m), "\"joined\"", Some(by)),
            Some((m, Ending::WipedOut(by))) => (Some(m), "\"wiped out\"", Some(by)),
        };
        format!(
            "{{\"id\":{},\"name\":{},\"parent\":{},\"root\":{},\"from\":{},\"to\":{},\"how\":{how},\"by\":{},\"peak\":{},\"pop\":{},\"people\":{}}}",
            b.id,
            text(&b.name),
            or_null(b.parent),
            b.root,
            b.founded,
            or_null(end),
            or_null(by),
            b.peak,
            list(&b.history, |n| n.to_string()),
            living.get(&b.id).unwrap_or(&0)
        )
    });

    // Borders as what changed since the year before.
    let mut last: Vec<u32> = vec![crate::land::NO_OWNER; world.land.len()];
    let mut years = Vec::new();
    for year in &world.borders {
        let changed = year.iter().zip(&last).enumerate().filter(|(_, (now, then))| now != then);
        years.push(list(changed, |(c, (&now, _))| {
            format!("{c},{}", if now == crate::land::NO_OWNER { -1 } else { now as i64 })
        }));
        last.clone_from(year);
    }
    let borders = list(years, |y| y);

    let known = |k: ChronicleKind| KINDS.iter().position(|&x| x == k).expect("listed");
    let events = list(&world.chronicle, |e| {
        format!(
            "[{},{},{},{},{},{},{},{}]",
            e.month,
            known(e.kind),
            e.rank,
            world.known_tribe(e.tribe),
            text(&named(world, crate::crime::hearing::told(world, e))),
            list(&e.fallen, |id| id.to_string()),
            or_null(e.feud),
            or_null(e.battle.map(|b| format!("[{},{},{},{},{}]", b.aim as u8, b.from, b.at, b.against, b.won as u8)))
        )
    });

    let feuds = list(&world.feuds, |f| {
        let (end, how) = match f.ended {
            None => (None, "goes on"),
            Some((m, FeudEnd::Settled(_))) => (Some(m), "settled by a boss both sides answered to"),
            Some((m, FeudEnd::Paid)) => (Some(m), "ended with blood money"),
            Some((m, FeudEnd::Apart)) => (Some(m), "ended when they moved apart"),
            Some((m, FeudEnd::Faded)) => (Some(m), "let rest"),
        };
        format!(
            "{{\"from\":{},\"to\":{},\"how\":{},\"sides\":[{},{}],\"tribes\":[{},{}],\"over\":{},\"deaths\":[{},{}],\"blows\":[{},{}]}}",
            f.started,
            or_null(end),
            text(how),
            f.sides[0],
            f.sides[1],
            world.known_tribe(f.tribes[0]),
            world.known_tribe(f.tribes[1]),
            or_null(f.over),
            f.deaths[0],
            f.deaths[1],
            f.blows[0],
            f.blows[1]
        )
    });

    let reigns = list(world.reigns.iter().filter(|r| world.root_of(r.0).is_some()), |&(tribe, chief, from, to)| format!("[{tribe},{chief},{from},{}]", or_null(to)));

    // Everyone the page mentions, and their close family by name.
    let mut cast: BTreeSet<SimId> = BTreeSet::new();
    for e in &world.chronicle {
        cast.extend(mentioned(crate::crime::hearing::told(world, e)));
        cast.extend(&e.fallen);
    }
    cast.extend(world.reigns.iter().map(|r| r.1));
    cast.extend(world.feuds.iter().flat_map(|f| f.sides.into_iter().chain(f.over)));
    let raised = |id: SimId| world.sim(id).children.iter().filter(|&&c| world.sim(c).is_adult()).count();
    let by = |of: &dyn Fn(SimId) -> usize| {
        let mut all: Vec<SimId> = (0..world.sims.len() as SimId).collect();
        all.sort_by_cached_key(|&id| (std::cmp::Reverse(of(id)), id));
        all.truncate(RECORDS);
        all
    };
    cast.extend(by(&raised));
    cast.extend(by(&|id| world.sim(id).kills as usize));
    let mut family: Vec<SimId> = Vec::new();
    for &id in &cast {
        let s = world.sim(id);
        family.extend(s.mother.into_iter().chain(s.father));
        family.extend(s.children.iter().filter(|&&c| world.sim(c).is_adult()));
    }
    cast.extend(family);
    let lives = list(&cast, |&id| {
        let s = world.sim(id);
        // Ages count from conception.
        let end = if s.alive { world.month } else { s.died };
        let born = end as i64 - s.age as i64 + crate::sim::ages::BIRTH as i64;
        let kids = s.children.iter().filter(|c| cast.contains(c) && world.sim(**c).is_born());
        format!(
            "[{id},{},{},{born},{},{},{},{},{},{},{},{},{}{}]",
            text(&s.name),
            s.is_female() as u8,
            or_null((!s.alive).then_some(s.died)),
            s.death.map_or_else(|| "null".into(), |c| text(cause(c))),
            or_null(s.mother),
            or_null(s.father),
            world.known_tribe(s.tribe),
            s.kills,
            raised(id),
            list(kids, |c| c.to_string()),
            or_null((s.alive && s.camp < world.land.len()).then_some(s.camp)),
            if pantheon::on(world) { format!(",{}", pantheon::shares_shown(pantheon::gods(s))) } else { String::new() } + &if missions::on(world) { format!(",{}", missions::life(world, id)) } else { String::new() }
        )
    });

    format!(
        "{{\"seed\":{},\"months\":{},\"alive\":{},\"side\":{},{}\"fertility\":{},\"kinds\":{},\"tribes\":{tribes},\"borders\":{borders},\"events\":{events},\"feuds\":{feuds},\"reigns\":{reigns},\"lives\":{lives}{}}}",
        world.seed,
        world.month,
        world.population().count(),
        world.land.side,
        geography(world),
        list(world.land.fertility.iter(), |f| format!("{f:.2}")),
        list(kinds(world), |k| text(k.name())),
        pantheon::shown(world) + &nicknames(world, &cast),
    )
}

pub const KINDS: [ChronicleKind; 8] = [
    ChronicleKind::Tribe,
    ChronicleKind::War,
    ChronicleKind::Leadership,
    ChronicleKind::Blood,
    ChronicleKind::Feud,
    ChronicleKind::Discovery,
    ChronicleKind::Sickness,
    ChronicleKind::God,
];

/// The kinds of matter a history tells of: acts of god only where a god acted.
pub fn kinds(world: &World) -> &'static [ChronicleKind] {
    let god = world.chronicle.iter().any(|e| e.kind == ChronicleKind::God);
    &KINDS[..KINDS.len() - !god as usize]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Config, person};

    #[test]
    fn the_page_carries_everyone_it_mentions_and_cannot_be_broken_by_a_name() {
        let cfg = Config { capacity: 300.0, grid: 8, founding_tribes: 2, years: 3, challenges: true, crime: true, camps: true, ..Config::bare() };
        let mut w = World::new(cfg, 5);
        w.run();
        let (killer, dead) = (w.tribes[0].members[0], w.tribes[0].members[1]);
        w.sim_mut(killer).name = "</script>\"".into();
        w.kill_by(dead, DeathCause::Violence, Some(killer), None);
        assert_eq!(mentioned(&w.chronicle.last().expect("a death").text).collect::<Vec<_>>(), [killer, dead]);
        let page = render(&w);
        assert!(!page.contains(SLOT) && !page.contains(MAP.0) && page.contains(MAP.1));
        assert_eq!(page.matches("</script>").count(), PAGE.matches("</script>").count());
        let d = data(&w);
        assert!(d.contains(&format!("{} killed {}", person(killer), person(dead))));
        assert!(d.contains(&format!("[{killer},\"\\u003c/script>\\\"\",")) && d.contains(&format!("[{dead},")));
        assert_eq!(w.borders.len(), 3);
        assert!(w.lineage.iter().all(|b| b.history.len() == 3));
    }

    #[test]
    fn only_a_map_of_hexes_brings_its_terrain() {
        for terrain in [true, false] {
            let w = World::new(Config { terrain, ..Config::default() }, 3);
            let d = data(&w);
            let side = w.land.side;
            if terrain {
                assert!(d.contains(&format!("\"side\":{side},\"hex\":true,\"parcel_meters\":{:.1},\"terrain\":[", w.land.parcel_meters)));
                assert!(d.contains("],\"rivers\":["));
            } else {
                assert!(d.contains(&format!("\"side\":{side},\"fertility\":[")));
            }
        }
    }

    #[test]
    fn the_page_has_the_end_of_the_history_to_show_and_tells_where_battles_were() {
        let mut w = World::new(Config { years: 80, lifetimes: false, manors: false, ..Config::default() }, 7);
        w.run();
        let (page, d) = (render(&w), data(&w));
        assert!(page.contains(&format!("\"view\":{{\"seed\":7,\"month\":{},\"mark\":\"{:08x}\"", w.month, w.fingerprint())));
        let (e, b) = w.chronicle.iter().find_map(|e| Some((e, e.battle?))).expect("a battle in 80 years");
        assert!(d.contains(&format!(",{},[{},{},{},{},{}]]", or_null(e.feud), b.aim as u8, b.from, b.at, b.against, b.won as u8)));
        let t = &w.lineage[w.landed().next().expect("someone left").id as usize];
        let n = w.population().filter(|s| s.tribe == t.id).count();
        assert!(n > 0 && d.contains(&format!("{},\"people\":{n}}}", list(&t.history, |n| n.to_string()))));
    }
}
