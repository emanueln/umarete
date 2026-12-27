//! Poets, and the songs that keep what a people lived through.
//!
//! **Who sings.** Someone with a quick mind and a way with people may take to making songs,
//! sooner where there is an older poet to learn from and somebody rich enough to feed one.
//! A people has room for about one poet to every fifty grown-ups.
//!
//! **What is sung.** Only what happened: the battles, feuds and long or famous reigns the
//! chronicle tells of, while somebody still remembers them (sixty years). A poet makes a song
//! of a deed of their own people, every few years at most, and a poet kept at court makes it
//! of their keeper and the keeper's forebears when they can. Nicknames (see `epithets`) are
//! only colour, and play no part here.
//!
//! **Oral memory.** A song lives only while somebody knows it. Poets learn from one another,
//! an apprentice from a master, and those who go about from one people to the next carry songs
//! to poets of their own tongue. Where a library or a scribe who can write is found, a song
//! that is sung there may be written down, and then it is never lost. Wherever it is sung,
//! a song of a ruler adds to the standing of their children and grandchildren, the song of a
//! battle keeps the old enemy hated (a lost one more than a won one), the song of a feud keeps
//! its grudges warm, and peoples who sing another's songs think better of them.
//!
//! **Patrons.** A poet with a name is fed by whoever bids most for them among the rich and
//! ambitious of their people, chief or not, and lured away by a much richer bid. Keeping one
//! is a mark of standing, and being sung of more so.
//!
//! **Satire.** A poet who is aggrieved, under a grasping or cruel chief, among a people with
//! much to complain of, may mock the chief in verse. Those who hear it bear the chief a
//! grudge, and the chief loses face. The chief may let it pass or have the poet beaten, driven
//! out or put to death, and a rich keeper may stand between them. A chief's own poet never mocks
//! them, and a rival's is the bolder.
//!
//! Everything here draws from `World::bards_rng`; `--no-bards` turns it all off.

use crate::crime;
use crate::culture::HARSHNESS;
use crate::genes::Trait;
use crate::letters;
use crate::maths::pick;
use crate::sim::{DeathCause, Sim, SimId};
use crate::specialists::Role;
use crate::vice::{self, Trade};
use crate::world::{ChronicleKind, World, people, person};
use crate::writing;
use rand::Rng;
use std::collections::{BTreeMap, BTreeSet};

/// How long a deed stays in living memory, for a poet to make a song of.
const LIVING_MEMORY: u32 = 60 * 12;
/// What it takes to make songs (see `gift`), and grown-ups for every poet a people has room for.
const GIFTED: f32 = 0.58;
const PER_POET: usize = 50;
/// Months between one song and the next, and the yearly chance of one for the most gifted.
const BETWEEN_SONGS: u32 = 36;
const COMPOSE: f64 = 0.4;
/// Yearly chance of learning a song another poet sings, and of going about among other peoples.
const LEARN: f64 = 0.35;
const WANDER: f64 = 0.25;
/// What is left of a name each year, and what each song sung, and a tavern, add to it.
const FAME_KEPT: f32 = 0.9;
const PERFORMED: f32 = 0.1;
const TAVERN: f32 = 0.3;
/// A name worth feeding, the yearly keep, what more a name asks, and the most anyone asks.
const NAMED: f32 = 1.0;
const FEE: f32 = 1.0;
const FEE_FAME: f32 = 0.4;
const MOST_FEE: f32 = 4.0;
/// How much more a new keeper must be worth to lure a poet away.
const LURED: f32 = 2.5;
/// Standing a year for keeping a poet, and for a song of oneself or one's forebears.
const COURT: f32 = 1.5;
const PRAISED: f32 = 2.0;
/// What a ruler's song does each year for their children and grandchildren.
const KIN_GLORY: f32 = 0.3;
/// How much a year a battle's song sours a people on the old enemy, a lost one twice over,
/// how much better a people thinks of those whose songs it sings, and how much warmer it keeps a grudge.
const OLD_WRONGS: f32 = 0.015;
const SHARED: f32 = 0.01;
const RENEWED: f32 = 0.04;
/// Yearly chance that a song sung where there is something to write it with is written down.
const WRITTEN: f64 = 0.15;
/// Yearly chance of mocking a chief for the boldest and most provoked, what it least takes,
/// the grudge it leaves in each who hears it, and what is left of the chief's standing.
const SATIRE: f32 = 0.35;
const PROVOKED: f32 = 0.3;
const STING: f32 = 0.1;
const MOCKED: f32 = 0.92;

/// What a song is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Subject {
    /// A ruler and their reign.
    Reign(SimId),
    /// A battle one people fought with another, when, and whether it went their way.
    Battle { people: u32, foe: u32, month: u32, won: bool },
    /// A feud (an index into `World::feuds`).
    Feud(usize),
}

/// Something done that somebody still remembers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Deed {
    subject: Subject,
    people: u32,
    hero: Option<SimId>,
    month: u32,
}

/// A song made of a deed.
#[derive(Clone, Debug, PartialEq)]
pub struct Epic {
    pub subject: Subject,
    /// Whose song it is.
    pub people: u32,
    pub hero: Option<SimId>,
    pub made: u32,
    pub maker: SimId,
    /// When and among whom it was written down, and when the last who knew it died.
    pub written: Option<(u32, u32)>,
    pub lost: Option<u32>,
    /// The most peoples it was ever sung among in one year.
    pub peoples: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Bard {
    /// The songs they know (indices into `State::epics`).
    known: BTreeSet<usize>,
    fame: f32,
    /// Who feeds them for their songs.
    keeper: Option<SimId>,
    last_song: u32,
}

#[derive(Clone, Debug, Default)]
pub struct State {
    bards: BTreeMap<SimId, Bard>,
    pub epics: Vec<Epic>,
    deeds: Vec<Deed>,
    /// How far into the chronicle deeds have been looked for.
    read: usize,
    /// Peoples that have had a poet.
    sung: BTreeSet<u32>,
    tally: Tally,
}

/// What came of it: poets and those at court this year, songs remembered now, and the rest so far.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub poets: u32,
    pub at_court: u32,
    pub remembered: u32,
    pub made: u32,
    pub written: u32,
    pub lost: u32,
    pub carried: u32,
    pub lured: u32,
    pub satires: u32,
    pub beaten: u32,
    pub exiled: u32,
    pub killed: u32,
    pub shielded: u32,
}

pub fn on(world: &World) -> bool {
    world.cfg.bards
}

/// A way with words: a quick mind, and a way with people.
fn gift(s: &Sim) -> f32 {
    (2.0 * s.t(Trait::Intelligence) + s.t(Trait::Attractiveness)) / 300.0
}

/// How many songs someone can carry in their head.
fn room(s: &Sim, b: &Bard) -> bool {
    b.known.len() < 3 + (8.0 * gift(s)) as usize
}

fn fee(fame: f32) -> f32 {
    (FEE + FEE_FAME * fame).min(MOST_FEE)
}

/// Whether someone is free to sing, or to listen to them.
fn free(world: &World, s: &Sim) -> bool {
    s.alive && s.is_adult() && !s.is_bound(world.month)
}

fn chief_of(world: &World, tribe: u32) -> Option<SimId> {
    world.tribe_index(tribe).and_then(|t| world.tribes[t].chief).filter(|&c| world.sim(c).alive)
}

/// A poet someone keeps at court, who is alive and free to sing.
pub(crate) fn court_poet(world: &World, keeper: SimId) -> Option<SimId> {
    if !on(world) {
        return None;
    }
    world.bards.bards.iter().find(|(id, b)| b.keeper == Some(keeper) && free(world, world.sim(**id))).map(|(&id, _)| id)
}

/// Who ruled a people in a given month.
fn chief_at(world: &World, tribe: u32, month: u32) -> Option<SimId> {
    world.reigns.iter().rev().find(|r| r.0 == tribe && r.2 <= month && r.3.is_none_or(|e| e >= month)).map(|r| r.1)
}

/// The first person a chronicle line names: whoever led, in the line of a battle.
fn first_named(text: &str) -> Option<SimId> {
    let at = text.find("{p")? + 2;
    let end = text[at..].find('}')? + at;
    text[at..end].parse().ok()
}

/// Someone, their parents or their grandparents.
fn of_the_line(world: &World, hero: SimId, id: SimId) -> bool {
    let s = world.sim(id);
    let parents = [s.mother, s.father];
    hero == id || parents.contains(&Some(hero))
        || parents.into_iter().flatten().any(|p| [world.sim(p).mother, world.sim(p).father].contains(&Some(hero)))
}

fn title(world: &World, e: &Epic) -> String {
    match e.subject {
        Subject::Reign(hero) => format!("the song of {}", person(hero)),
        Subject::Battle { people: p, foe, won: true, .. } => format!("the song of how the {} beat the {}", people(p), people(foe)),
        Subject::Battle { people: p, foe, won: false, .. } => format!("the lament of the {} beaten by the {}", people(p), people(foe)),
        Subject::Feud(f) => match world.feuds.get(f).and_then(|x| x.over) {
            Some(dead) => format!("the song of the feud over {}", person(dead)),
            None => format!("the song of the feud of the kin of {}", person(world.feuds[f].sides[0])),
        },
    }
}

/// Once a year.
pub(crate) fn month(world: &mut World) {
    if !on(world) || !world.month.is_multiple_of(12) {
        return;
    }
    remember(world);
    let gone: Vec<SimId> = world.bards.bards.keys().copied().filter(|&id| !world.sim(id).alive).collect();
    for id in gone {
        world.bards.bards.remove(&id);
    }
    for t in 0..world.tribes.len() {
        take_up(world, t);
    }
    keep(world);
    compose(world);
    learn(world);
    wander(world);
    let sung = sing(world);
    write_down(world, &sung);
    satire(world);
    forget(world);
}

/// Deeds the chronicle has told of since last year, and rulers who have made a name.
fn remember(world: &mut World) {
    let read = world.bards.read.min(world.chronicle.len());
    let mut found = Vec::new();
    for e in &world.chronicle[read..] {
        match (e.kind, e.battle, e.feud) {
            (ChronicleKind::War, Some(b), _) if e.rank >= 2 => {
                let led = first_named(&e.text).or_else(|| chief_at(world, e.tribe, e.month));
                found.push((Subject::Battle { people: e.tribe, foe: b.against, month: e.month, won: b.won }, e.tribe, led, e.month));
                let held = chief_at(world, b.against, e.month);
                found.push((Subject::Battle { people: b.against, foe: e.tribe, month: e.month, won: !b.won }, b.against, held, e.month));
            }
            (ChronicleKind::Feud, _, Some(f)) if e.rank >= 2 && f < world.feuds.len() => {
                let hero = world.feuds[f].over.or(Some(world.feuds[f].sides[0]));
                found.push((Subject::Feud(f), e.tribe, hero, e.month));
            }
            _ => {}
        }
    }
    world.bards.read = world.chronicle.len();
    for t in world.tribes.iter().filter(|t| t.outcast.is_none()) {
        let Some(chief) = t.chief.filter(|&c| world.sim(c).alive) else { continue };
        // A long reign, or a warlike one. Names earned are only colour, and nobody goes by them here.
        let years = world.month.saturating_sub(t.chief_since) / 12;
        if years >= 15 || years >= 5 && world.sim(chief).battles >= 5 {
            found.push((Subject::Reign(chief), t.id, Some(chief), world.month));
        }
    }
    let state = &mut world.bards;
    for (subject, people, hero, month) in found {
        if !state.deeds.iter().any(|d| d.subject == subject) && !state.epics.iter().any(|e| e.subject == subject) {
            state.deeds.push(Deed { subject, people, hero, month });
        }
    }
    let now = world.month;
    state.deeds.retain(|d| now < d.month + LIVING_MEMORY);
}

/// Someone with a gift for words takes to making songs.
fn take_up(world: &mut World, t: usize) {
    let tribe = &world.tribes[t];
    if tribe.outcast.is_some() {
        return;
    }
    let adults: Vec<&Sim> = world.tribe_population(tribe).filter(|s| s.alive && s.is_adult()).collect();
    let masters: Vec<SimId> = adults.iter().map(|s| s.id).filter(|id| world.bards.bards.contains_key(id)).collect();
    if masters.len() > adults.len() / PER_POET {
        return;
    }
    let chief = tribe.chief;
    let best = adults.iter().filter(|s| free(world, s) && !world.bards.bards.contains_key(&s.id)
        && s.role.is_none() && chief != Some(s.id) && s.age < 45 * 12 && gift(s) >= GIFTED)
        .max_by(|a, b| gift(a).total_cmp(&gift(b)).then(b.id.cmp(&a.id)));
    let Some(best) = best else { return };
    let (id, talent) = (best.id, gift(best));
    let fed = adults.iter().any(|s| would_keep(world, s, fee(NAMED)));
    let (people_id, first) = (tribe.id, world.bards.sung.is_empty());
    let chance = (talent - 0.5) * 4.0 * (0.25 + 0.25 * !masters.is_empty() as u32 as f32 + 0.25 * fed as u32 as f32);
    if !world.bards_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
        return;
    }
    let mut bard = Bard { last_song: world.month, ..Default::default() };
    if !masters.is_empty() {
        let master = masters[pick(&mut world.bards_rng, masters.len())];
        bard.known.extend(world.bards.bards[&master].known.iter().take(2));
    }
    world.bards.bards.insert(id, bard);
    if world.bards.sung.insert(people_id) {
        let text = format!("{} was the first among the {} to make songs of what they had lived through", person(id), people(people_id));
        world.chronicle(ChronicleKind::Tribe, if first { 2 } else { 1 }, people_id, text);
    }
}

/// Whether someone has the means, and cares enough for a name, to feed a poet.
fn would_keep(world: &World, s: &Sim, fee: f32) -> bool {
    let chief = chief_of(world, s.tribe) == Some(s.id);
    free(world, s) && (chief || s.t(Trait::Ambition) >= 50.0) && crime::means(world, s.id) >= 4.0 * fee
}

/// What a keeper is worth to a poet.
fn bid(world: &World, id: SimId) -> f32 {
    let s = world.sim(id);
    let chief = chief_of(world, s.tribe) == Some(id);
    crime::means(world, id) * (0.5 + s.t(Trait::Ambition) / 100.0) * if chief { 1.5 } else { 1.0 }
}

/// Keepers pay for their poets or let them go, and poets with a name find the best one.
fn keep(world: &mut World) {
    let kept: Vec<(SimId, SimId, f32)> = world.bards.bards.iter().filter_map(|(&id, b)| b.keeper.map(|k| (id, k, b.fame))).collect();
    for (id, k, fame) in kept {
        let (s, keeper) = (world.sim(id), world.sim(k));
        let fee = fee(fame);
        if !free(world, s) || !keeper.alive || keeper.tribe != s.tribe || crime::means(world, k) < fee {
            world.bards.bards.get_mut(&id).expect("a poet").keeper = None;
            continue;
        }
        // Kin at the same hearth are fed there anyway.
        let home = crime::liable(world, k) == crime::liable(world, id);
        if !home && crime::pay_at_home(world, k, id, fee) < 0.5 * fee {
            world.bards.bards.get_mut(&id).expect("a poet").keeper = None;
            continue;
        }
        world.sim_mut(k).prestige += COURT;
    }
    let mut poets: Vec<(f32, SimId)> = world.bards.bards.iter().filter(|&(&id, b)| b.fame >= NAMED && free(world, world.sim(id))).map(|(&id, b)| (b.fame, id)).collect();
    poets.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    for (fame, id) in poets {
        let Some(t) = world.tribe_index(world.sim(id).tribe) else { continue };
        let keepers: BTreeSet<SimId> = world.bards.bards.iter().filter(|&(&p, _)| p != id).filter_map(|(_, b)| b.keeper).collect();
        let now = world.bards.bards[&id].keeper;
        let best = world.tribe_population(&world.tribes[t])
            .filter(|s| s.id != id && !keepers.contains(&s.id) && !world.bards.bards.contains_key(&s.id) && would_keep(world, s, fee(fame)))
            .map(|s| (bid(world, s.id), s.id))
            .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
        let Some((offer, patron)) = best else { continue };
        if now == Some(patron) || now.is_some_and(|k| offer < LURED * bid(world, k)) {
            continue;
        }
        world.bards.bards.get_mut(&id).expect("a poet").keeper = Some(patron);
        let tribe = world.tribes[t].id;
        if let Some(old) = now {
            world.bards.tally.lured += 1;
            let text = format!("{} lured the poet {} away from {} with richer gifts", person(patron), person(id), person(old));
            world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
        } else if chief_of(world, tribe) == Some(patron) {
            let text = format!("{} took the poet {} into their household", person(patron), person(id));
            world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
        }
    }
}

/// A poet makes a song of something their people lived through.
fn compose(world: &mut World) {
    let ids: Vec<SimId> = world.bards.bards.iter().filter(|(_, b)| world.month >= b.last_song + BETWEEN_SONGS).map(|(&id, _)| id).collect();
    for id in ids {
        let s = world.sim(id);
        let (singing, talent, tribe, keeper) = (free(world, s), gift(s), s.tribe, world.bards.bards[&id].keeper);
        if !singing || !room(s, &world.bards.bards[&id]) || !world.bards_rng.gen_bool(COMPOSE * talent.min(1.0) as f64) {
            continue;
        }
        let chief = chief_of(world, tribe);
        // Nobody makes a song of themselves, and a keeper's own line is sung first.
        let weigh = |d: &Deed| 1.0 + d.hero.map_or(0.0, |h| 3.0 * keeper.is_some_and(|k| of_the_line(world, h, k)) as u32 as f32 + (chief == Some(h)) as u32 as f32);
        let deeds: Vec<(usize, f32)> = world.bards.deeds.iter().enumerate().filter(|(_, d)| d.people == tribe && d.hero != Some(id)).map(|(i, d)| (i, weigh(d))).collect();
        if deeds.is_empty() {
            continue;
        }
        let mut lot = world.bards_rng.gen_range(0.0..deeds.iter().map(|x| x.1).sum::<f32>());
        let &(i, _) = deeds.iter().find(|&&(_, w)| {
            lot -= w;
            lot <= 0.0
        }).unwrap_or(&deeds[deeds.len() - 1]);
        let deed = world.bards.deeds.remove(i);
        let epic = Epic { subject: deed.subject, people: deed.people, hero: deed.hero, made: world.month, maker: id, written: None, lost: None, peoples: 1 };
        let text = format!("{} made {}", person(id), title(world, &epic));
        world.bards.epics.push(epic);
        let n = world.bards.epics.len() - 1;
        let b = world.bards.bards.get_mut(&id).expect("a poet");
        (b.last_song, b.fame) = (world.month, b.fame + 1.0);
        b.known.insert(n);
        world.bards.tally.made += 1;
        if let (Some(k), Some(h)) = (keeper, deed.hero) && of_the_line(world, h, k) {
            world.sim_mut(k).prestige += PRAISED;
        }
        world.chronicle(ChronicleKind::Tribe, 1, tribe, text);
    }
}

/// Poets of a people learn one another's songs, and those that are written down there.
fn learn(world: &mut World) {
    let mut by_tribe: BTreeMap<u32, Vec<SimId>> = BTreeMap::new();
    for &id in world.bards.bards.keys() {
        let s = world.sim(id);
        if free(world, s) {
            by_tribe.entry(s.tribe).or_default().push(id);
        }
    }
    for (tribe, poets) in by_tribe {
        let books = world.bards.epics.iter().enumerate().filter(|(_, e)| e.written.is_some_and(|w| w.1 == tribe)).map(|(i, _)| i);
        let pool: BTreeSet<usize> = poets.iter().flat_map(|p| world.bards.bards[p].known.iter().copied()).chain(books).collect();
        for &p in &poets {
            for &e in &pool {
                let b = &world.bards.bards[&p];
                if b.known.contains(&e) || !room(world.sim(p), b) || !world.bards_rng.gen_bool(LEARN) {
                    continue;
                }
                world.bards.bards.get_mut(&p).expect("a poet").known.insert(e);
            }
        }
    }
}

/// A poet nobody keeps goes about among the next peoples over, and swaps songs with poets
/// there who speak their tongue.
fn wander(world: &mut World) {
    let ids: Vec<SimId> = world.bards.bards.iter().filter(|(_, b)| b.keeper.is_none() && !b.known.is_empty()).map(|(&id, _)| id).collect();
    for id in ids {
        let s = world.sim(id);
        let (tongue, singing) = (s.tongue, free(world, s));
        let Some(t) = world.tribe_index(s.tribe).filter(|_| singing) else { continue };
        if !world.bards_rng.gen_bool(WANDER) {
            continue;
        }
        let near = world.neighbouring_tribes(&world.tribes[t].cells, world.tribes[t].id);
        let hosts: Vec<u32> = near.into_iter().filter(|&n| world.bards.bards.keys().any(|&p| {
            let o = world.sim(p);
            o.tribe == n && o.tongue == tongue && free(world, o)
        })).collect();
        if hosts.is_empty() {
            continue;
        }
        let host = hosts[pick(&mut world.bards_rng, hosts.len())];
        let there: Vec<SimId> = world.bards.bards.keys().copied().filter(|&p| world.sim(p).tribe == host && world.sim(p).tongue == tongue && free(world, world.sim(p))).collect();
        for p in there {
            swap(world, id, p);
            swap(world, p, id);
        }
        world.bards.bards.get_mut(&id).expect("a poet").fame += 0.5;
    }
}

/// One poet teaches another a song they don't know.
fn swap(world: &mut World, from: SimId, to: SimId) {
    let (a, b) = (&world.bards.bards[&from], &world.bards.bards[&to]);
    let new: Vec<usize> = a.known.difference(&b.known).copied().collect();
    if new.is_empty() || !room(world.sim(to), b) {
        return;
    }
    let e = new[pick(&mut world.bards_rng, new.len())];
    world.bards.bards.get_mut(&to).expect("a poet").known.insert(e);
    world.bards.tally.carried += 1;
}

/// Songs are sung wherever somebody knows them or they are written down, and what they tell of
/// stays with those who hear them. Returns where each song was sung.
fn sing(world: &mut World) -> BTreeMap<usize, BTreeSet<u32>> {
    let mut sung: BTreeMap<usize, BTreeSet<u32>> = BTreeMap::new();
    let ids: Vec<SimId> = world.bards.bards.keys().copied().collect();
    for id in ids {
        let s = world.sim(id);
        let (tribe, singing) = (s.tribe, free(world, s));
        let tavern = singing && vice::house_at(world, s.camp, Trade::Tavern).is_some();
        let b = world.bards.bards.get_mut(&id).expect("a poet");
        b.fame = b.fame * FAME_KEPT + if singing { PERFORMED * b.known.len() as f32 + TAVERN * tavern as u32 as f32 } else { 0.0 };
        if singing {
            for &e in &b.known {
                sung.entry(e).or_default().insert(tribe);
            }
        }
    }
    for (i, e) in world.bards.epics.iter().enumerate() {
        if let (Some((_, tribe)), None) = (e.written, e.lost) && world.tribe_index(tribe).is_some() {
            sung.entry(i).or_default().insert(tribe);
        }
    }
    let mut soured = BTreeSet::new();
    let mut warmed = BTreeSet::new();
    for (&i, tribes) in &sung {
        let e = world.bards.epics[i].clone();
        world.bards.epics[i].peoples = e.peoples.max(tribes.len() as u32);
        for &tribe in tribes {
            if tribe != e.people && world.tribe_index(e.people).is_some() && warmed.insert((tribe, e.people)) {
                world.shift_relation(tribe, e.people, SHARED);
            }
            match e.subject {
                Subject::Battle { people: p, foe, won, .. } if tribe == p && world.tribe_index(foe).is_some() && soured.insert((tribe, foe)) => {
                    world.shift_relation(tribe, foe, -OLD_WRONGS * if won { 1.0 } else { 2.0 });
                }
                Subject::Reign(hero) => glory(world, hero, tribe),
                Subject::Feud(f) if world.feuds[f].ended.is_none() => renew(world, f, tribe),
                _ => {}
            }
        }
    }
    sung
}

/// A ruler's children and grandchildren among those who sing of them.
fn glory(world: &mut World, hero: SimId, tribe: u32) {
    let line: Vec<SimId> = world.sim(hero).children.iter().flat_map(|&c| std::iter::once(c).chain(world.sim(c).children.iter().copied())).collect();
    for id in line {
        let s = world.sim(id);
        if s.alive && s.is_born() && s.tribe == tribe {
            world.sim_mut(id).prestige += KIN_GLORY;
        }
    }
}

/// Those who bear a grudge in a feud that is sung of among them.
fn renew(world: &mut World, f: usize, tribe: u32) {
    let Some(t) = world.tribe_index(tribe) else { return };
    for id in world.tribes[t].members.clone() {
        if world.sim(id).alive && world.sim(id).grudges.iter().any(|g| g.feud.is_some_and(|x| x.0 == f)) {
            for g in world.sim_mut(id).grudges.iter_mut().filter(|g| g.feud.is_some_and(|x| x.0 == f)) {
                g.weight = (g.weight + RENEWED).min(1.0);
            }
        }
    }
}

/// Where there is a library, or a scribe who can write, a song sung there may be written down.
fn write_down(world: &mut World, sung: &BTreeMap<usize, BTreeSet<u32>>) {
    if !letters::on(world) {
        return;
    }
    for (&i, tribes) in sung {
        if world.bards.epics[i].written.is_some() || world.bards.epics[i].lost.is_some() {
            continue;
        }
        for &tribe in tribes {
            let Some(t) = world.tribe_index(tribe) else { continue };
            let scribe = world.tribes[t].members.iter().copied()
                .find(|&id| world.sim(id).alive && world.sim(id).role == Some(Role::Scribe) && writing::literate(world.sim(id)));
            let library = world.libraries.iter().any(|l| l.tribe == tribe);
            if scribe.is_none() && !library || !world.bards_rng.gen_bool(WRITTEN) {
                continue;
            }
            world.bards.epics[i].written = Some((world.month, tribe));
            world.bards.tally.written += 1;
            let song = title(world, &world.bards.epics[i]);
            let text = match scribe {
                Some(s) => format!("{s} wrote down {song}", s = person(s)),
                None => format!("Among the {} {song} was written down", people(tribe)),
            };
            world.chronicle(ChronicleKind::Discovery, 2, tribe, text);
            break;
        }
    }
}

/// A chief who is grasping or cruel, or whose people have much to complain of, may be mocked in verse.
fn satire(world: &mut World) {
    let ids: Vec<SimId> = world.bards.bards.keys().copied().collect();
    let mut sore: BTreeMap<u32, f32> = BTreeMap::new();
    for id in ids {
        let s = world.sim(id);
        let Some(t) = world.tribe_index(s.tribe).filter(|&t| free(world, s) && world.tribes[t].outcast.is_none()) else { continue };
        let tribe = world.tribes[t].id;
        let keeper = world.bards.bards[&id].keeper;
        let Some(chief) = chief_of(world, tribe).filter(|&c| c != id && keeper != Some(c)) else { continue };
        let complaint = *sore.entry(tribe).or_insert_with(|| {
            let adults: Vec<f32> = world.tribe_population(&world.tribes[t]).filter(|x| x.alive && x.is_adult()).map(|x| x.grievance.clamp(0.0, 2.0) / 2.0).collect();
            adults.iter().sum::<f32>() / adults.len().max(1) as f32
        });
        let c = world.sim(chief);
        let greed = ((c.t(Trait::Ambition) - c.t(Trait::Generosity)) / 100.0).clamp(0.0, 0.6);
        // Blood on their hands, their own or put to death at their word.
        let cruel = c.kills >= 5;
        let provoked = 0.6 * s.grievance.clamp(0.0, 2.0) / 2.0 + 0.6 * complaint + greed + 0.3 * cruel as u32 as f32;
        let rival = keeper.is_some_and(|k| world.sim(k).t(Trait::Ambition) >= 60.0);
        let bold = 0.6 * (1.0 - s.t(Trait::Tradition) / 100.0) + 0.2 * s.t(Trait::Ambition) / 100.0 + 0.2 * rival as u32 as f32;
        if provoked < PROVOKED || !world.bards_rng.gen_bool((SATIRE * provoked * bold).clamp(0.0, 0.5) as f64) {
            continue;
        }
        mock(world, t, id, chief);
    }
}

fn mock(world: &mut World, t: usize, poet: SimId, chief: SimId) {
    let (tribe, tongue) = (world.tribes[t].id, world.sim(poet).tongue);
    let fame = world.bards.bards[&poet].fame;
    let sting = STING * (0.5 + 0.5 * (fame / 4.0).min(1.0));
    let c = world.sim(chief);
    let kin = |x: &Sim| x.id == chief || x.partner == Some(chief) || x.mother == Some(chief) || x.father == Some(chief) || c.mother.is_some_and(|m| x.mother == Some(m));
    let hearers: Vec<SimId> = world.tribe_population(&world.tribes[t]).filter(|x| x.alive && x.is_adult() && x.tongue == tongue && !kin(x)).map(|x| x.id).collect();
    for id in hearers {
        world.sim_mut(id).grievance += sting;
    }
    world.sim_mut(chief).prestige *= MOCKED;
    world.bards.tally.satires += 1;
    world.bards.bards.get_mut(&poet).expect("a poet").fame += 0.5;
    let text = format!("{} made a song that mocked {}", person(poet), person(chief));
    world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
    // How the chief takes it is up to the chief, and to whoever feeds the poet.
    let c = world.sim(chief);
    let harsh = world.tribes[t].customs[HARSHNESS];
    let anger = 0.6 * (1.0 - c.t(Trait::Generosity) / 100.0) + 0.6 * harsh + 0.2 * c.t(Trait::Ambition) / 100.0;
    if !world.bards_rng.gen_bool((0.6 * anger).clamp(0.0, 1.0) as f64) {
        return;
    }
    let keeper = world.bards.bards[&poet].keeper.filter(|&k| world.sim(k).alive && k != chief);
    if let Some(k) = keeper && world.sim(k).prestige >= world.sim(chief).prestige && world.bards_rng.gen_bool(0.6) {
        world.bards.tally.shielded += 1;
        let text = format!("{} would not give up the poet {} to {}", person(k), person(poet), person(chief));
        world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
        return;
    }
    let roll: f32 = world.bards_rng.r#gen();
    if harsh >= 0.5 && anger >= 0.8 && roll < 0.25 {
        world.bards.tally.killed += 1;
        world.kill_by(poet, DeathCause::Punishment, Some(chief), Some("for a song that mocked them".into()));
    } else if roll < 0.5 {
        world.bards.tally.exiled += 1;
        if !world.exiles.iter().any(|x| x.0 == poet) {
            world.exiles.push((poet, tribe));
        }
        let text = format!("{} drove the poet {} out for a song", person(chief), person(poet));
        world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
    } else {
        world.bards.tally.beaten += 1;
        world.sim_mut(poet).beaten_until = world.month + 1 + crime::BEATEN_MONTHS;
        let text = format!("{} had the poet {} beaten for a song", person(chief), person(poet));
        world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
    }
}

/// A song nobody knows and nobody wrote down is gone.
fn forget(world: &mut World) {
    let known: BTreeSet<usize> = world.bards.bards.iter().filter(|&(&id, _)| world.sim(id).alive).flat_map(|(_, b)| b.known.iter().copied()).collect();
    for i in 0..world.bards.epics.len() {
        let e = &world.bards.epics[i];
        if e.lost.is_some() || e.written.is_some() || known.contains(&i) {
            continue;
        }
        let rank = (e.peoples >= 2 || world.month >= e.made + 30 * 12) as u8;
        let text = format!("Nobody was left who knew {}", title(world, e));
        let people_id = e.people;
        world.bards.epics[i].lost = Some(world.month);
        world.bards.tally.lost += 1;
        world.chronicle(ChronicleKind::Tribe, rank, people_id, text);
    }
}

pub(crate) fn year(world: &World) -> Tally {
    if !on(world) {
        return Tally::default();
    }
    let mut t = world.bards.tally;
    let living = world.bards.bards.iter().filter(|&(&id, _)| world.sim(id).alive);
    (t.poets, t.at_court) = living.fold((0, 0), |(n, k), (_, b)| (n + 1, k + b.keeper.is_some() as u32));
    t.remembered = world.bards.epics.iter().filter(|e| e.lost.is_none()).count() as u32;
    t
}

pub(crate) const CSV_HEAD: &str = ",poets,court_poets,songs_made,songs_remembered,songs_written,songs_lost,songs_carried,satires,poets_punished";

impl Tally {
    pub(crate) fn csv(self, out: &mut impl std::io::Write) -> std::io::Result<()> {
        write!(out, ",{},{},{},{},{},{},{},{},{}", self.poets, self.at_court, self.made, self.remembered, self.written, self.lost, self.carried, self.satires, self.beaten + self.exiled + self.killed)
    }
}

/// A line for the live view (see `live::notes`), or nothing.
pub(crate) fn shown(world: &World) -> String {
    let t = year(world);
    if t.made == 0 {
        return String::new();
    }
    format!("Poets. {} making songs, {} of them kept at court; {} songs remembered ({} written down), {} forgotten, and {} satires.",
        t.poets, t.at_court, t.remembered, t.written, t.lost, t.satires)
}

pub(crate) fn summary(worlds: &[World]) -> Option<String> {
    let all: Vec<Tally> = worlds.iter().filter(|w| on(w)).map(year).collect();
    if all.is_empty() {
        return None;
    }
    let sum = |f: fn(&Tally) -> u32| all.iter().map(f).sum::<u32>();
    Some(format!("Bards: {} poets at the end, {} of them at court; {} songs made, {} remembered, {} written down, {} forgotten, {} carried to other peoples' poets. {} lured away by richer keepers. {} satires: {} poets beaten, {} driven out, {} put to death, {} shielded by their keepers.",
        sum(|t| t.poets), sum(|t| t.at_court), sum(|t| t.made), sum(|t| t.remembered), sum(|t| t.written), sum(|t| t.lost), sum(|t| t.carried),
        sum(|t| t.lured), sum(|t| t.satires), sum(|t| t.beaten), sum(|t| t.exiled), sum(|t| t.killed), sum(|t| t.shielded)))
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for (&id, b) in &world.bards.bards {
        [id, b.known.len() as u32, b.keeper.unwrap_or(u32::MAX), b.fame.to_bits()].into_iter().for_each(&mut mix);
    }
    for e in &world.bards.epics {
        [e.made, e.maker, e.written.map_or(0, |w| w.0 + 1), e.lost.map_or(0, |l| l + 1)].into_iter().for_each(&mut mix);
    }
    let draws = world.bards_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Aim, Battle, Config};
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    fn world() -> World {
        let mut w = World::new(Config { bards: true, founding_tribes: 2, ..Config::bare() }, 3);
        w.month = 40 * 12;
        w
    }

    fn adults(w: &World, t: usize) -> Vec<SimId> {
        w.tribes[t].members.iter().copied().filter(|&id| w.sim(id).is_adult()).collect()
    }

    fn poet(w: &mut World, id: SimId) {
        w.sim_mut(id).traits.set(Trait::Intelligence, 100.0);
        w.sim_mut(id).traits.set(Trait::Attractiveness, 100.0);
        w.bards.bards.insert(id, Bard::default());
    }

    #[test]
    fn a_master_does_not_start_over_as_their_own_apprentice() {
        let mut w = World::new(Config { bards: true, starting_population: 100, ..Config::bare() }, 3);
        let ids = adults(&w, 0);
        assert!(ids.len() >= PER_POET);
        let mut gifted = ids.into_iter().filter(|&id| Some(id) != w.tribes[0].chief && w.sim(id).role.is_none());
        let (master, pupil) = (gifted.next().unwrap(), gifted.next().unwrap());
        poet(&mut w, master);
        w.bards.bards.get_mut(&master).unwrap().fame = 3.0;
        for id in [master, pupil] {
            let s = w.sim_mut(id);
            s.age = 25 * 12;
            s.traits.set(Trait::Intelligence, 100.0);
            s.traits.set(Trait::Attractiveness, 100.0);
        }
        take_up(&mut w, 0);
        assert_eq!(w.bards.bards[&master].fame, 3.0);
        assert!(w.bards.bards.contains_key(&pupil));
    }

    #[test]
    fn a_song_is_made_of_a_battle_its_people_fought_and_keeps_the_enemy_hated() {
        let mut w = world();
        let (a, b) = (w.tribes[0].id, w.tribes[1].id);
        let m = adults(&w, 0);
        w.chronicle(ChronicleKind::War, 3, a, format!("{} led the {} in a raid on the {}", person(m[0]), people(a), people(b)));
        w.chronicle.last_mut().expect("just added").battle = Some(Battle { aim: Aim::Raid, from: 0, at: 1, against: b, won: true });
        w.chronicle(ChronicleKind::War, 1, a, "a skirmish nobody sings of".into());
        remember(&mut w);
        assert_eq!(w.bards.deeds.len(), 2, "one for each side");
        poet(&mut w, m[1]);
        while w.bards.epics.is_empty() {
            w.bards.bards.get_mut(&m[1]).expect("a poet").last_song = 0;
            compose(&mut w);
        }
        let e = &w.bards.epics[0];
        assert_eq!((e.people, e.hero, e.maker), (a, Some(m[0]), m[1]));
        assert!(matches!(e.subject, Subject::Battle { people: p, foe, won: true, .. } if p == a && foe == b));
        assert_eq!(w.bards.deeds.len(), 1, "the other side's deed is left for their own poets");
        assert!(w.chronicle.last().expect("told").text.contains("beat the"));
        sing(&mut w);
        sing(&mut w);
        assert!((w.relation(a, b) + 2.0 * OLD_WRONGS).abs() < 1e-6, "once a year for the pair");
    }

    #[test]
    fn a_song_nobody_knows_is_lost_unless_it_was_written_down() {
        let mut w = world();
        let (a, m) = (w.tribes[0].id, adults(&w, 0));
        for written in [None, Some((0, a))] {
            w.bards.epics.push(Epic { subject: Subject::Reign(m[0]), people: a, hero: Some(m[0]), made: 0, maker: m[1], written, lost: None, peoples: 1 });
        }
        poet(&mut w, m[1]);
        w.bards.bards.get_mut(&m[1]).expect("a poet").known.insert(0);
        forget(&mut w);
        assert_eq!(w.bards.tally.lost, 0, "the poet still knows it");
        w.kill(m[1], DeathCause::OldAge);
        forget(&mut w);
        assert_eq!((w.bards.epics[0].lost, w.bards.epics[1].lost), (Some(w.month), None));
        // The written song is still read out to its people, and those of the ruler's line are the prouder.
        let child = m[2];
        w.sim_mut(m[0]).children.push(child);
        let before = w.sim(child).prestige;
        let sung = sing(&mut w);
        assert_eq!(sung.keys().copied().collect::<Vec<_>>(), [1]);
        assert!((w.sim(child).prestige - before - KIN_GLORY).abs() < 1e-6);
    }

    #[test]
    fn mocking_a_chief_angers_those_who_hear_it_but_the_chiefs_own_poet_never_does() {
        let mut w = world();
        let m = adults(&w, 0);
        let chief = m[0];
        w.tribes[0].chief = Some(chief);
        w.sim_mut(chief).prestige = 10.0;
        poet(&mut w, m[1]);
        let before: Vec<f32> = m.iter().map(|&id| w.sim(id).grievance).collect();
        mock(&mut w, 0, m[1], chief);
        assert_eq!(w.bards.tally.satires, 1);
        assert!((w.sim(chief).prestige - 10.0 * MOCKED).abs() < 1e-5);
        let hearer = m.iter().position(|&id| id != chief && id != m[1] && w.sim(id).tongue == w.sim(m[1]).tongue && w.sim(id).partner != Some(chief)
            && w.sim(id).mother != Some(chief) && w.sim(id).father != Some(chief) && (w.sim(chief).mother.is_none() || w.sim(id).mother != w.sim(chief).mother)).expect("someone hears it");
        assert!(w.sim(m[hearer]).grievance > before[hearer]);
        let p = m[3];
        poet(&mut w, p);
        w.bards.bards.get_mut(&p).expect("a poet").keeper = Some(chief);
        for &id in &m {
            w.sim_mut(id).grievance = 2.0;
        }
        w.sim_mut(chief).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(chief).traits.set(Trait::Generosity, 0.0);
        let (satires, beaten) = (w.bards.tally.satires, w.bards.tally.beaten + w.bards.tally.exiled + w.bards.tally.killed + w.bards.tally.shielded);
        w.bards.bards.remove(&m[1]);
        for _ in 0..200 {
            satire(&mut w);
        }
        assert_eq!((w.bards.tally.satires, beaten), (satires, w.bards.tally.beaten + w.bards.tally.exiled + w.bards.tally.killed + w.bards.tally.shielded));
    }

    #[test]
    fn a_poet_with_a_name_is_kept_by_whoever_can_pay_and_the_keeper_gains_standing() {
        let mut w = world();
        let m = adults(&w, 0);
        w.tribes[0].chief = Some(m[0]);
        w.sim_mut(m[0]).store = 100.0;
        poet(&mut w, m[1]);
        w.bards.bards.get_mut(&m[1]).expect("a poet").fame = 2.0;
        keep(&mut w);
        assert_eq!(w.bards.bards[&m[1]].keeper, Some(m[0]));
        let (prestige, means) = (w.sim(m[0]).prestige, crime::means(&w, m[0]));
        keep(&mut w);
        assert!((w.sim(m[0]).prestige - prestige - COURT).abs() < 1e-5);
        assert!(crime::means(&w, m[0]) < means, "the keeper pays");
        // A much richer and hungrier name to make lures them away.
        w.sim_mut(m[2]).store = 1000.0;
        w.sim_mut(m[2]).traits.set(Trait::Ambition, 100.0);
        keep(&mut w);
        assert_eq!((w.bards.bards[&m[1]].keeper, w.bards.tally.lured), (Some(m[2]), 1));
    }

    #[test]
    fn switched_off_nothing_is_drawn_and_a_seed_sings_the_same_songs() {
        let run = |bards| {
            // The herders of #228 change this world so that nobody sings in 150 years.
            let cfg = Config { bards, grid: 6, across_km: 32.0, capacity: 75.0, founding_tribes: 2, farming_tribes: 2, years: 150, tech_pace: 4.0, marginal_grass: false, herding_camps: false, ..Config::default() };
            let mut w = World::new(cfg, 5);
            w.run();
            w
        };
        let (on, again, off) = (run(true), run(true), run(false));
        assert!(!on.bards.bards.is_empty(), "somebody takes to making songs in 150 years");
        assert_eq!(on.bards.epics, again.bards.epics);
        assert_eq!(on.fingerprint(), again.fingerprint());
        assert!(off.bards.bards.is_empty() && off.bards.epics.is_empty());
        assert_eq!(off.bards_rng, ChaCha8Rng::seed_from_u64(5 ^ crate::world::BARDS_STREAM));
    }
}
