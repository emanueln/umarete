//! Acts of god: stepping into a running world to change it, and watching what comes of it.
//!
//! Whoever runs a world may give it a list of **commands**, each a month, an act and whom or
//! where it falls on. Nothing else reaches into the world: the list is gone through between
//! months, before the month a command names, and each act is done there and then or refused
//! with a reason. A god may bring a **drought** or **years of plenty** over all the land, one
//! people's or the country around a parcel, **strike down** someone or **heal** them, **teach**
//! someone or a whole people a technique, or bring **strangers** to open land, who become a
//! people of their own. What follows is the world's own doing.
//!
//! The same seed and the same commands give the same world, and with no commands a world is
//! the same as one that never had a god. What an act draws by chance comes from its own
//! numbers. Each act is in the annals, marked as an act of god; a drought or years of plenty
//! end with how those it fell on fared.
//!
//! A world can be written down as its settings, its seed and its commands (`Saved`) and run
//! again from that. There is no limit on what a god may do: this is a laboratory.

use crate::land::{NO_OWNER, Outfit};
use crate::sim::{DeathCause, SimId, ages};
use crate::tech::{self, Knowledge, Tech};
use crate::world::{ChronicleKind, Tribe, World, people, person};
use crate::{affairs, belief, climate, culture, digestion, genes, imitation, levant, pantheon, physique, tongue};
use crate::genes::Genome;
use crate::roles::Role;
use crate::names::Language;
use rand::Rng;

/// What a drought leaves of what grows, and what always grows, as with those of nature (see
/// `disasters`); what years of plenty add, up to the best that weather ever brings.
const DROUGHT: f32 = 0.4;
const LEAST: f32 = 0.12;
const PLENTY: f32 = 1.5;
const BEST: f32 = 1.8;
/// How many parcels away from the one named an act on the country around it reaches.
const AROUND: usize = 3;
/// How few and how many strangers a god may bring at once, and what they bring to eat, in
/// months of food for each.
const STRANGERS: [u32; 2] = [2, 200];
const PROVISIONS: f32 = 5.0;
/// The share of grown-ups on the island who must know a technique for strangers to know it.
const COMMON: f32 = 0.5;

/// Where a drought or years of plenty fall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// All the land.
    All,
    /// The land a people holds when it falls.
    Tribe(u32),
    /// The country within a few parcels of this one, by column and row.
    Near(usize, usize),
}

/// Who an act falls on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Person {
    Id(SimId),
    /// Whoever leads this people when it falls.
    Chief(u32),
}

/// Who is taught.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pupils {
    One(Person),
    /// Every grown-up of a people who can take it in.
    Tribe(u32),
}

/// What a god does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Drought { place: Place, years: u32 },
    Plenty { place: Place, years: u32 },
    Strike(Person),
    Heal(Person),
    Teach { who: Pupils, tech: Tech },
    /// So many strangers come to the parcel at this column and row.
    Strangers { people: u32, at: (usize, usize) },
    /// Somebody plays this god from now on, or none any more if it is 0 (see `godhood`). The rest are for that god alone,
    /// and cost it power: to give someone what they ask of it, or strike down whoever wronged them,
    Play(u32),
    Answer(SimId),
    /// Give another answer to a small prayer.
    Instead(SimId),
    Avenge(SimId),
    /// or lay them low for a while; to send someone a dream that consoles them; to take whoever prays instead of whom they pray for;
    Humble(SimId),
    Console(SimId),
    Trade(SimId),
    /// to have the signs a people reads be good or bad for a year, and to bless its land.
    Sign { tribe: u32, good: bool },
    Bless(u32),
    /// Or to contend with the god that has it for what people ask of it.
    Challenge(Role),
    /// Somebody lives the life of this person from now on, or nobody's any more (see `living`), and does this in it.
    Live(Option<SimId>),
    Do(crate::living::Deed),
}

/// An act, and the month before which it is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Command {
    pub month: u32,
    pub act: Act,
}

/// What became of a command: what was done, or why it was not.
#[derive(Clone, Debug, PartialEq)]
pub struct Deed {
    pub command: Command,
    pub refused: Option<String>,
}

/// A drought or years of plenty upon the land.
#[derive(Clone, Debug, PartialEq)]
struct Spell {
    plenty: bool,
    cells: Vec<usize>,
    since: u32,
    /// The new year it ends at.
    until: u32,
    /// The peoples living there when it fell, and how many each was.
    heads: Vec<(u32, u32)>,
}

/// The commands a world was given, and what came of those it has reached.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hand {
    /// Every command, by month, those given first first within one.
    commands: Vec<Command>,
    /// How many of them have been gone through.
    next: usize,
    pub deeds: Vec<Deed>,
    spells: Vec<Spell>,
}

impl Hand {
    /// Every command this world was given, in the order they fall.
    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    /// How many of them are still to come.
    pub fn waiting(&self) -> usize {
        self.commands.len() - self.next
    }
}

/// Whether there is anything left for a god to do.
pub fn on(world: &World) -> bool {
    world.god.next < world.god.commands.len() || !world.god.spells.is_empty()
}

/// Give a world more commands. One for a month gone by is refused at once.
pub fn ordain(world: &mut World, commands: &[Command]) {
    for &c in commands {
        if c.month < world.month {
            world.god.deeds.push(Deed { command: c, refused: Some(format!("month {} has passed", c.month)) });
            continue;
        }
        let hand = &mut world.god;
        let at = hand.commands.partition_point(|x| x.month <= c.month).max(hand.next);
        hand.commands.insert(at, c);
    }
}

/// Between months: do what was asked for before this one.
pub(crate) fn between(world: &mut World) {
    debug_assert!(world.between_months(), "a god acts between months");
    while let Some(&c) = world.god.commands.get(world.god.next).filter(|c| c.month <= world.month) {
        world.god.next += 1;
        let refused = act(world, c.act).err();
        world.god.deeds.push(Deed { command: c, refused });
    }
}

/// This year's weather is in: droughts and years of plenty sent by a god are laid over it,
/// and those that are over end.
pub(crate) fn new_year(world: &mut World) {
    let month = world.month;
    let (over, on): (Vec<Spell>, Vec<Spell>) = std::mem::take(&mut world.god.spells).into_iter().partition(|s| s.until <= month);
    world.god.spells = on;
    for s in over {
        lifted(world, s);
    }
    for i in 0..world.god.spells.len() {
        let plenty = world.god.spells[i].plenty;
        for k in 0..world.god.spells[i].cells.len() {
            let c = world.god.spells[i].cells[k];
            weather(world, c, plenty);
        }
    }
}

fn weather(world: &mut World, c: usize, plenty: bool) {
    let w = world.land.weather[c];
    world.land.weather[c] = if plenty { (w * PLENTY).min(BEST).max(w) } else { (w * DROUGHT).max(LEAST.min(w)) };
}

fn act(world: &mut World, act: Act) -> Result<(), String> {
    match act {
        Act::Drought { place, years } => spell(world, place, years, false),
        Act::Plenty { place, years } => spell(world, place, years, true),
        Act::Strike(who) => strike(world, who),
        Act::Heal(who) => heal(world, who),
        Act::Teach { who, tech } => teach(world, who, tech),
        Act::Strangers { people, at } => strangers(world, people, at),
        Act::Play(_) | Act::Answer(_) | Act::Instead(_) | Act::Avenge(_) | Act::Humble(_) | Act::Console(_) | Act::Trade(_) | Act::Sign { .. } | Act::Bless(_) | Act::Challenge(_) => crate::godhood::act(world, act),
        Act::Live(_) | Act::Do(_) => crate::living::act(world, act),
    }
}

/// A year of plenty over the land of a people.
pub(crate) fn plenty(world: &mut World, tribe: u32) -> Result<(), String> {
    spell(world, Place::Tribe(tribe), 1, true)
}

/// Mark what was just done as an act of god.
pub(crate) fn told(world: &mut World, tribe: u32, text: String, fallen: Option<SimId>) {
    world.chronicle(ChronicleKind::God, 3, tribe, text);
    world.chronicle.last_mut().expect("just added").fallen.extend(fallen);
}

/// A people that is still there, with somebody in it.
fn living(world: &World, id: u32) -> Result<&Tribe, String> {
    match world.tribes.iter().find(|t| t.id == id) {
        Some(t) if !t.members.is_empty() => Ok(t),
        _ if world.lineage.iter().any(|b| b.id == id) => Err(format!("the {} are no more", world.lineage.iter().find(|b| b.id == id).map_or("", |b| &b.name))),
        _ => Err(format!("there is no people numbered {id}")),
    }
}

/// Someone living, and born.
fn alive(world: &World, who: Person) -> Result<SimId, String> {
    let id = match who {
        Person::Id(id) => id,
        Person::Chief(t) => living(world, t)?.chief.filter(|&c| world.sim(c).alive).ok_or_else(|| format!("the {} have no chief", living(world, t).map_or("", |t| &t.name)))?,
    };
    let Some(s) = world.sims.get(id as usize) else { return Err(format!("nobody has ever been numbered {id}")) };
    if !s.alive {
        return Err(format!("{} is dead, since month {}", s.name, s.died));
    }
    if !s.is_born() {
        return Err(format!("{} is not born yet", s.name));
    }
    Ok(id)
}

fn parcel(world: &World, (x, y): (usize, usize)) -> Result<usize, String> {
    let side = world.land.side;
    if x >= side || y >= side {
        return Err(format!("there is no parcel at {x},{y} on a map {side} across"));
    }
    let c = y * side + x;
    if world.land.is_sea(c) { Err(format!("the parcel at {x},{y} is sea")) } else { Ok(c) }
}

/// The parcels a drought or years of plenty fall on, and what to call them.
fn ground(world: &World, place: Place) -> Result<(Vec<usize>, String, u32), String> {
    let land = &world.land;
    let largest = || world.landed().filter(|t| !t.members.is_empty()).max_by_key(|t| (t.members.len(), std::cmp::Reverse(t.id))).map_or(0, |t| t.id);
    match place {
        Place::All => Ok(((0..land.len()).filter(|&c| !land.is_sea(c)).collect(), "all the land".into(), largest())),
        Place::Tribe(id) => {
            let t = living(world, id)?;
            if t.cells.is_empty() {
                return Err(format!("the {} hold no land", t.name));
            }
            let mut cells = t.cells.clone();
            cells.sort_unstable();
            Ok((cells, format!("the land of the {}", people(id)), id))
        }
        Place::Near(x, y) => {
            let c = parcel(world, (x, y))?;
            let cells: Vec<usize> = (0..land.len()).filter(|&o| !land.is_sea(o) && land.distance(c, o) <= AROUND).collect();
            let owner = land.owner[c];
            let whose = if owner == NO_OWNER { "open country".into() } else { format!("the country of the {}", people(owner)) };
            Ok((cells, whose, if owner == NO_OWNER { largest() } else { owner }))
        }
    }
}

fn spell(world: &mut World, place: Place, years: u32, plenty: bool) -> Result<(), String> {
    if years == 0 {
        return Err("it would be over before it began".into());
    }
    let month = world.month;
    let until = (month / 12).checked_add(years).and_then(|y| y.checked_mul(12)).ok_or_else(|| format!("{} would outlast any world", years_of(years)))?;
    let (cells, whose, tribe) = ground(world, place)?;
    for &c in &cells {
        weather(world, c, plenty);
    }
    let mut heads: Vec<(u32, u32)> = world
        .landed()
        .filter(|t| t.cells.iter().any(|c| cells.binary_search(c).is_ok()))
        .map(|t| (t.id, world.tribe_population(t).filter(|s| s.alive).count() as u32))
        .filter(|&(_, n)| n > 0)
        .collect();
    heads.sort_by_key(|&(id, n)| (std::cmp::Reverse(n), id));
    world.god.spells.push(Spell { plenty, cells, since: month, until, heads });
    let what = if plenty { format!("A god gave {whose} {} of plenty", years_of(years)) } else { format!("A god sent a drought over {whose}, for {}", years_of(years)) };
    told(world, tribe, what, None);
    Ok(())
}

fn years_of(n: u32) -> String {
    if n == 1 { "a year".into() } else { format!("{n} years") }
}

/// A drought or years of plenty are over: how did those it fell on fare?
fn lifted(world: &mut World, s: Spell) {
    let now = |id: u32| world.tribes.iter().find(|t| t.id == id).map_or(0, |t| world.tribe_population(t).filter(|s| s.alive).count());
    let fared: Vec<String> = s.heads.iter().take(3).map(|&(id, then)| format!("the {} were {}, who had been {then}", people(id), now(id))).collect();
    let years = (s.until - s.since).div_ceil(12);
    let what = if s.plenty { "The years of plenty a god gave came to an end" } else { "The drought a god sent lifted" };
    let tail = match &fared[..] {
        [] => String::new(),
        [one] => format!(": {one}"),
        [rest @ .., last] => format!(": {}, and {last}", rest.join(", ")),
    };
    let tribe = s.heads.first().map_or(0, |h| h.0);
    told(world, tribe, format!("{what} after {}{tail}", years_of(years)), None);
}

fn strike(world: &mut World, who: Person) -> Result<(), String> {
    let id = alive(world, who)?;
    let tribe = world.tribe_of_sim(id).unwrap_or(world.sim(id).tribe);
    let chief = world.tribes.iter().any(|t| t.id == tribe && t.chief == Some(id));
    world.kill(id, DeathCause::Struck);
    let text = if chief { format!("A god struck down {}, chief of the {}", person(id), people(tribe)) } else { format!("A god struck down {} of the {}", person(id), people(tribe)) };
    told(world, tribe, text, Some(id));
    Ok(())
}

fn heal(world: &mut World, who: Person) -> Result<(), String> {
    let id = alive(world, who)?;
    let month = world.month;
    let s = world.sim(id);
    if s.sick.is_none() && s.ill_until <= month && s.beaten_until <= month {
        return Err(format!("{} is neither ill nor hurt", s.name));
    }
    let tribe = world.tribe_of_sim(id).unwrap_or(s.tribe);
    let s = world.sim_mut(id);
    (s.sick, s.ill_until, s.beaten_until) = (None, month, month);
    told(world, tribe, format!("A god made {} of the {} whole again", person(id), people(tribe)), None);
    Ok(())
}

fn teach(world: &mut World, who: Pupils, t: Tech) -> Result<(), String> {
    if !tech::knows(crate::eras::knowable(world), t) {
        return Err(format!("nobody can know {} in a world such as this", t.name()));
    }
    let builds_on = |k: Knowledge| t.requires().iter().filter(|&&r| !tech::knows(k, r)).map(|r| r.name()).collect::<Vec<_>>().join(" and ");
    match who {
        Pupils::One(p) => {
            let id = alive(world, p)?;
            let s = world.sim(id);
            if tech::knows(s.knows, t) {
                return Err(format!("{} knows {} already", s.name, t.name()));
            }
            if !tech::can_learn(s.knows, t) {
                return Err(format!("{} knows nothing yet of {}, which {} builds on", s.name, builds_on(s.knows), t.name()));
            }
            let tribe = world.tribe_of_sim(id).unwrap_or(s.tribe);
            world.learn(id, tech::with(&[t]));
            told(world, tribe, format!("A god taught {} of the {} {}", person(id), people(tribe), t.name()), None);
        }
        Pupils::Tribe(tribe) => {
            let grown: Vec<SimId> = world.tribe_population(living(world, tribe)?).filter(|s| s.alive && s.is_adult()).map(|s| s.id).collect();
            let pupils: Vec<SimId> = grown.iter().copied().filter(|&id| tech::can_learn(world.sim(id).knows, t)).collect();
            if pupils.is_empty() {
                let name = living(world, tribe)?.name.clone();
                return Err(if grown.iter().all(|&id| tech::knows(world.sim(id).knows, t)) {
                    format!("the {name} know {} already", t.name())
                } else {
                    format!("none of the {name} who don't know {} knows all it builds on", t.name())
                });
            }
            for &id in &pupils {
                world.learn(id, tech::with(&[t]));
            }
            let n = pupils.len();
            let all = if n == grown.len() { "all " } else { "" };
            told(world, tribe, format!("A god taught {all}{n} of the {} {}", people(tribe), t.name()), None);
        }
    }
    Ok(())
}

/// What most grown-ups on the island know.
fn common_knowledge(world: &World) -> Knowledge {
    let grown: Vec<Knowledge> = world.population().filter(|s| s.alive && s.is_adult()).map(|s| s.knows).collect();
    Tech::ALL.into_iter().filter(|&t| grown.iter().filter(|&&k| tech::knows(k, t)).count() as f32 >= COMMON * grown.len() as f32 && !grown.is_empty()).fold(0, |k, t| k | tech::with(&[t]))
}

/// Strangers come to open land, and become a people of their own there. They are
/// founded as the first peoples were, but with what most here know by now. While they
/// are, the world's own draws are the god's.
fn strangers(world: &mut World, n: u32, at: (usize, usize)) -> Result<(), String> {
    if !(STRANGERS[0]..=STRANGERS[1]).contains(&n) {
        return Err(format!("a god may bring from {} to {} strangers at once", STRANGERS[0], STRANGERS[1]));
    }
    let c = parcel(world, at)?;
    let owner = world.land.owner[c];
    if owner != NO_OWNER {
        let name = world.lineage.iter().find(|b| b.id == owner).map_or("others", |b| &b.name);
        return Err(format!("the parcel at {},{} is held by the {name}", at.0, at.1));
    }
    std::mem::swap(&mut world.rng, &mut world.god_rng);
    let t = found(world, n, c);
    std::mem::swap(&mut world.rng, &mut world.god_rng);
    let id = world.tribes[t].id;
    world.arrive(t, None);
    // Their coming is told as the god's.
    world.chronicle.pop();
    told(world, id, format!("A god brought {n} strangers to open land, and they became the {}", people(id)), None);
    Ok(())
}

/// The new people, at its place in `World::tribes`.
fn found(world: &mut World, n: u32, c: usize) -> usize {
    let knows = common_knowledge(world);
    let id = world.next_tribe_id;
    world.next_tribe_id += 1;
    let mut tribe = Tribe::new(id, world.cfg.election);
    tribe.sharing = crate::household::custom(world);
    let taken: Vec<usize> = world.tribes.iter().filter(|t| !t.members.is_empty()).map(|t| t.language.family).collect();
    tribe.language = Language::random_other(world.cfg.spoken(), &taken, &mut world.rng);
    let cfg = world.cfg.clone();
    let own = [(culture::RESTRAINT, cfg.restraint), (culture::RICH_FOOD, cfg.nutrition), (culture::ANCESTORS, cfg.ancestors), (culture::HEREDITARY, cfg.bondage), (culture::HIERARCHY, cfg.hierarchy), (culture::TABOO, cfg.belief), (culture::FAITH, cfg.belief)];
    for v in &mut tribe.customs[..culture::RESTRAINT] {
        *v = world.rng.gen_range(0.0..=1.0);
    }
    for (k, on) in own {
        if on {
            tribe.customs[k] = world.rng.gen_range(0.0..=1.0);
        }
    }
    if cfg.levant {
        levant::lean(levant::lore(world), &mut tribe.customs, tribe.language.family);
    }
    if cfg.belief {
        tribe.faith = belief::found(world, id, tribe.customs, None);
        levant::take_cult(world, tribe.faith, tribe.language.family, &tribe.customs, None, None);
        pantheon::begins(world, tribe.faith, pantheon::Origin::Old, id);
        crate::roles::found(world, &mut tribe);
    }
    tribe.name = world.name_tribe(&tribe.language);
    tongue::remember(world, &tribe.language);
    // They are named in their own tongue, so they stand in as the tribe whose month it is.
    std::mem::swap(&mut *world.tribe, &mut tribe);
    let lactase = world.rng.gen_range(0.0..genes::FOUNDING_LACTASE);
    let mut head = None;
    for _ in 0..n {
        let genome = Genome::founder(&mut world.rng);
        let age = ages::ADULT + world.rng.gen_range(12..180);
        let sim = world.add_sim(genome, None, None, age);
        let alleles = std::array::from_fn(|_| world.rng.gen_bool(lactase));
        let s = world.sim_mut(sim);
        (s.lactase, s.camp, s.tribe, s.starvation, s.knows, s.patron) = (alleles, c, id, -0.5, knows, head);
        head = head.or(Some(sim));
        world.tribe.members.push(sim);
    }
    std::mem::swap(&mut *world.tribe, &mut tribe);
    crate::roles::devote(world, &mut tribe);
    let all = tribe.members.clone();
    climate::found(world, &all, c);
    physique::found(world, &all);
    digestion::found(world, &all);
    imitation::found(world, &all);
    affairs::found(world, &all);
    if let Some(h) = head {
        world.sim_mut(h).store = PROVISIONS * n as f32;
    }
    // They take as much open land around as the first peoples did.
    world.claim(&mut tribe, c);
    let bare = Outfit { boats: false, warm: false, farms: false, grazes: false, comfort: None };
    while world.land.capacity_of(&tribe.cells) < 1.5 * n as f32 {
        let Some(&next) = world.land.open_frontier(&tribe.cells, bare).first() else { break };
        world.claim(&mut tribe, next);
    }
    tribe.territory = world.land.capacity_of(&tribe.cells);
    world.tribes.push(tribe);
    world.tribes.len() - 1
}

// ---- Commands as text ----

/// Reads a technique by its name, in any case, with or without spaces, hyphens or "the".
fn technique(words: &str) -> Option<Tech> {
    let plain = |s: &str| {
        let s: String = s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
        s.strip_prefix("the").map(String::from).unwrap_or(s)
    };
    let want = plain(words);
    Tech::ALL.into_iter().find(|&t| plain(t.name()) == want || plain(&format!("{t:?}")) == want)
}

fn number<T: std::str::FromStr>(word: Option<&str>, what: &str) -> Result<T, String> {
    let word = word.ok_or_else(|| format!("{what} is missing"))?;
    word.parse().map_err(|_| format!("{what} should be a number, not \"{word}\""))
}

fn spot(word: Option<&str>) -> Result<(usize, usize), String> {
    let word = word.ok_or("the parcel is missing, as column,row")?;
    let (x, y) = word.split_once(',').ok_or_else(|| format!("a parcel is column,row, not \"{word}\""))?;
    Ok((number(Some(x), "the column")?, number(Some(y), "the row")?))
}

fn place<'a>(words: &mut impl Iterator<Item = &'a str>) -> Result<Place, String> {
    match words.next() {
        Some("all") => Ok(Place::All),
        Some("tribe") => Ok(Place::Tribe(number(words.next(), "the people's number")?)),
        Some("near") => {
            let (x, y) = spot(words.next())?;
            Ok(Place::Near(x, y))
        }
        Some(w) => Err(format!("a drought or plenty falls on all, tribe N or near X,Y, not \"{w}\"")),
        None => Err("where it falls is missing: all, tribe N or near X,Y".into()),
    }
}

fn someone<'a>(words: &mut impl Iterator<Item = &'a str>) -> Result<Person, String> {
    match words.next() {
        Some("person") => Ok(Person::Id(number(words.next(), "the person's number")?)),
        Some("chief") => Ok(Person::Chief(number(words.next(), "the people's number")?)),
        Some(w) => Err(format!("it falls on person N or chief N, not \"{w}\"")),
        None => Err("who it falls on is missing: person N or chief N".into()),
    }
}

impl std::str::FromStr for Command {
    type Err = String;

    /// One command, as `WHEN ACT ...`: see `README.md`.
    fn from_str(line: &str) -> Result<Command, String> {
        let mut words = line.split_whitespace();
        let when = words.next().ok_or("the line is empty")?;
        let month = match when.strip_prefix('y') {
            Some(years) => number::<u32>(Some(years), "the year")?.checked_mul(12).ok_or_else(|| format!("year {years} is further off than any world runs"))?,
            None => number(Some(when.strip_prefix('m').unwrap_or(when)), "the month")?,
        };
        let act = match words.next() {
            Some(w @ ("drought" | "plenty")) => {
                let place = place(&mut words)?;
                let years = match words.next() {
                    Some("years") => number(words.next(), "the years")?,
                    Some(w) => return Err(format!("after where it falls comes years N, not \"{w}\"")),
                    None => 1,
                };
                if w == "drought" { Act::Drought { place, years } } else { Act::Plenty { place, years } }
            }
            Some("strike") => Act::Strike(someone(&mut words)?),
            Some("heal") => Act::Heal(someone(&mut words)?),
            Some("teach") => {
                let mut ahead = words.clone();
                let who = match ahead.next() {
                    Some("tribe") => {
                        words.next();
                        Pupils::Tribe(number(words.next(), "the people's number")?)
                    }
                    _ => Pupils::One(someone(&mut words)?),
                };
                let rest: Vec<&str> = words.by_ref().collect();
                let tech = technique(&rest.join(" ")).ok_or_else(|| format!("there is no technique called \"{}\"", rest.join(" ")))?;
                Act::Teach { who, tech }
            }
            Some("strangers") => {
                let people = number(words.next(), "how many strangers")?;
                if words.next() != Some("at") {
                    return Err("strangers come at X,Y".into());
                }
                Act::Strangers { people, at: spot(words.next())? }
            }
            Some("play") => Act::Play(number(words.next(), "the god's number")?),
            Some("answer") => Act::Answer(number(words.next(), "the person's number")?),
            Some("instead") => Act::Instead(number(words.next(), "the person's number")?),
            Some("avenge") => Act::Avenge(number(words.next(), "the person's number")?),
            Some("humble") => Act::Humble(number(words.next(), "the person's number")?),
            Some("console") => Act::Console(number(words.next(), "the person's number")?),
            Some("trade") => Act::Trade(number(words.next(), "the person's number")?),
            Some("sign") => {
                let tribe = number(words.next(), "the people's number")?;
                match words.next() {
                    Some(w @ ("good" | "bad")) => Act::Sign { tribe, good: w == "good" },
                    _ => return Err("a sign is good or bad".into()),
                }
            }
            Some("challenge") => Act::Challenge(words.next().ok_or("what to contend for is missing")?.parse()?),
            Some("bless") => Act::Bless(number(words.next(), "the people's number")?),
            Some("live") => match words.next() {
                Some("nobody") => Act::Live(None),
                w => Act::Live(Some(number(w, "the person's number")?)),
            },
            Some("do") => {
                let rest: Vec<&str> = words.by_ref().collect();
                Act::Do(crate::living::Deed::read(&rest, technique)?)
            }
            Some(w) => return Err(format!("a god can bring drought or plenty, strike, heal, teach or bring strangers, but not \"{w}\"")),
            None => return Err("the act is missing".into()),
        };
        if let Some(w) = words.next() {
            return Err(format!("\"{w}\" and what follows mean nothing here"));
        }
        Ok(Command { month, act })
    }
}

impl std::fmt::Display for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Place::All => write!(f, "all"),
            Place::Tribe(t) => write!(f, "tribe {t}"),
            Place::Near(x, y) => write!(f, "near {x},{y}"),
        }
    }
}

impl std::fmt::Display for Person {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Person::Id(id) => write!(f, "person {id}"),
            Person::Chief(t) => write!(f, "chief {t}"),
        }
    }
}

impl std::fmt::Display for Command {
    /// As it is read back.
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if self.month.is_multiple_of(12) { write!(f, "y{} ", self.month / 12)? } else { write!(f, "m{} ", self.month)? }
        match self.act {
            Act::Drought { place, years } => write!(f, "drought {place} years {years}"),
            Act::Plenty { place, years } => write!(f, "plenty {place} years {years}"),
            Act::Strike(p) => write!(f, "strike {p}"),
            Act::Heal(p) => write!(f, "heal {p}"),
            Act::Teach { who: Pupils::One(p), tech } => write!(f, "teach {p} {}", tech.name()),
            Act::Teach { who: Pupils::Tribe(t), tech } => write!(f, "teach tribe {t} {}", tech.name()),
            Act::Strangers { people, at: (x, y) } => write!(f, "strangers {people} at {x},{y}"),
            Act::Play(god) => write!(f, "play {god}"),
            Act::Answer(id) => write!(f, "answer {id}"),
            Act::Instead(id) => write!(f, "instead {id}"),
            Act::Avenge(id) => write!(f, "avenge {id}"),
            Act::Humble(id) => write!(f, "humble {id}"),
            Act::Console(id) => write!(f, "console {id}"),
            Act::Trade(id) => write!(f, "trade {id}"),
            Act::Sign { tribe, good } => write!(f, "sign {tribe} {}", if good { "good" } else { "bad" }),
            Act::Challenge(role) => write!(f, "challenge {}", role.key()),
            Act::Bless(tribe) => write!(f, "bless {tribe}"),
            Act::Live(None) => write!(f, "live nobody"),
            Act::Live(Some(id)) => write!(f, "live {id}"),
            Act::Do(deed) => write!(f, "do {deed}"),
        }
    }
}

/// Commands, one to a line. Blank lines, and whatever follows a `#`, are passed over.
pub fn read(text: &str) -> Result<Vec<Command>, String> {
    let mut all = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if !line.is_empty() {
            all.push(line.parse().map_err(|e| format!("line {}: {e}", i + 1))?);
        }
    }
    Ok(all)
}

/// A world written down: the settings it was run with (as they were given on the command
/// line), its seed and its commands.
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub settings: Vec<String>,
    pub seed: u64,
    pub commands: Vec<Command>,
}

impl Saved {
    pub fn write(&self) -> String {
        let mut out = String::from("# A world of umarete: its settings, its seed and the acts of god done in it.\n");
        out += &format!("settings {}\nseed {}\n", self.settings.join(" "), self.seed);
        for c in &self.commands {
            out += &format!("act {c}\n");
        }
        out
    }

    pub fn read(text: &str) -> Result<Saved, String> {
        let mut saved = Saved { settings: Vec::new(), seed: 1, commands: Vec::new() };
        for (i, line) in text.lines().enumerate() {
            let line = line.trim();
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            match word {
                "" => {}
                _ if word.starts_with('#') => {}
                "settings" => saved.settings = rest.split_whitespace().map(String::from).collect(),
                "seed" => saved.seed = number(Some(rest.trim()), "the seed").map_err(|e| format!("line {}: {e}", i + 1))?,
                "act" => saved.commands.push(rest.parse().map_err(|e| format!("line {}: {e}", i + 1))?),
                w => return Err(format!("line {}: a saved world has settings, seed and act lines, not \"{w}\"", i + 1)),
            }
        }
        Ok(saved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    fn small() -> Config {
        Config { capacity: 75.0, grid: 6, across_km: 32.0, founding_tribes: 2, farming_tribes: 2, years: 40, ..Config::default() }
    }

    fn world(seed: u64, commands: &str) -> World {
        let mut w = World::new(small(), seed);
        ordain(&mut w, &read(commands).unwrap());
        w
    }

    /// Run a world to a month.
    fn to(w: &mut World, month: u32) {
        while w.month < month {
            w.step();
        }
    }

    fn refusal(w: &World) -> Option<&str> {
        w.god.deeds.last().and_then(|d| d.refused.as_deref())
    }

    fn acts_told(w: &World) -> Vec<&str> {
        w.chronicle.iter().filter(|e| e.kind == ChronicleKind::God).map(|e| e.text.as_str()).collect()
    }

    #[test]
    fn commands_read_back_as_they_are_written() {
        let text = "y10 drought tribe 2 years 3\nm125 plenty all years 1\ny3 plenty near 4,5 years 2\ny20 strike person 1534\ny21 heal chief 1\ny30 teach person 88 smoking and drying\ny30 teach tribe 2 the plow\ny40 strangers 20 at 4,5";
        let commands = read(text).unwrap();
        assert_eq!(commands.len(), 8);
        assert_eq!(commands[0], Command { month: 120, act: Act::Drought { place: Place::Tribe(2), years: 3 } });
        assert_eq!(commands[5].act, Act::Teach { who: Pupils::One(Person::Id(88)), tech: Tech::Smoking });
        assert_eq!(commands[6].act, Act::Teach { who: Pupils::Tribe(2), tech: Tech::Plow });
        let written: Vec<String> = commands.iter().map(|c| c.to_string()).collect();
        assert_eq!(read(&written.join("\n")).unwrap(), commands);
        assert_eq!(read("# nothing\n\n  17 drought all # in month 17\n").unwrap(), vec![Command { month: 17, act: Act::Drought { place: Place::All, years: 1 } }]);
    }

    #[test]
    fn what_cannot_be_read_says_where_and_why() {
        for (line, why) in [
            ("y1 flood all", "not \"flood\""),
            ("y1 drought", "where it falls is missing"),
            ("y1 teach person 3 telepathy", "no technique called \"telepathy\""),
            ("y1 strangers 9 near 2,2", "strangers come at X,Y"),
            ("yx strike person 3", "the year should be a number"),
            ("y400000000 strike person 1", "further off than any world runs"),
            ("y1 heal person 3 twice", "\"twice\" and what follows"),
        ] {
            let e = read(&format!("\n{line}")).unwrap_err();
            assert!(e.starts_with("line 2: ") && e.contains(why), "{line}: {e}");
        }
    }

    #[test]
    fn with_no_commands_a_world_is_as_it_would_be() {
        let mut plain = World::new(small(), 3);
        let mut given = world(3, "# nothing to do\n");
        for _ in 0..12 * 15 {
            plain.step();
            given.step();
        }
        assert_eq!(plain.fingerprint(), given.fingerprint());
        assert_eq!(plain.chronicle.len(), given.chronicle.len());
        assert!(given.god.deeds.is_empty() && acts_told(&given).is_empty());
    }

    #[test]
    fn a_drought_longer_than_any_world_is_refused_and_leaves_the_land_be() {
        let mut w = world(1, "m5 drought all years 4000000000");
        to(&mut w, 5);
        let before = w.land.weather.clone();
        w.step();
        assert!(refusal(&w).is_some_and(|r| r.contains("would outlast any world")), "{:?}", refusal(&w));
        assert!(w.god.spells.is_empty() && acts_told(&w).is_empty());
        assert!(w.land.weather.iter().zip(&before).all(|(a, b)| a.to_bits() == b.to_bits()));
    }

    #[test]
    fn a_drought_withers_what_grows_and_ends_with_how_people_fared() {
        let mut w = world(1, "m65 drought tribe 0 years 2");
        to(&mut w, 65);
        let cells = w.tribes.iter().find(|t| t.id == 0).unwrap().cells.clone();
        let before: Vec<f32> = cells.iter().map(|&c| w.land.weather[c]).collect();
        w.step();
        assert!(refusal(&w).is_none() && w.god.deeds.len() == 1);
        assert!(cells.iter().zip(&before).all(|(&c, &b)| w.land.weather[c] <= b * DROUGHT + 1e-6 || w.land.weather[c] <= LEAST));
        to(&mut w, 73);
        assert!(cells.iter().all(|&c| w.land.weather[c] <= BEST * DROUGHT), "the next year is dry too");
        to(&mut w, 85);
        let told = acts_told(&w);
        assert_eq!(told.len(), 2, "{told:?}");
        assert!(told[0] == "A god sent a drought over the land of the {t0}, for 2 years", "{}", told[0]);
        assert!(told[1].starts_with("The drought a god sent lifted after 2 years: the {t0} were "), "{}", told[1]);
        assert!(!on(&w));
    }

    #[test]
    fn plenty_brings_good_years_over_all_the_land() {
        let mut w = world(2, "m49 plenty all");
        to(&mut w, 49);
        let before = w.land.weather.clone();
        w.step();
        assert!((0..w.land.len()).filter(|&c| !w.land.is_sea(c)).all(|c| w.land.weather[c] >= before[c] && w.land.weather[c] >= (before[c] * PLENTY).min(BEST) - 1e-6));
        assert!(acts_told(&w)[0].starts_with("A god gave all the land a year of plenty"));
        to(&mut w, 61);
        assert!(acts_told(&w)[1].starts_with("The years of plenty a god gave came to an end after a year"));
    }

    #[test]
    fn a_god_can_strike_down_a_chief_and_the_world_goes_on() {
        let mut w = world(4, "y6 strike chief 1\ny6 strike chief 1");
        to(&mut w, 72);
        let chief = w.tribes.iter().find(|t| t.id == 1).and_then(|t| t.chief).expect("they have a chief by now");
        w.step();
        assert_eq!((w.sim(chief).alive, w.sim(chief).death), (false, Some(DeathCause::Struck)));
        assert_eq!(w.stats.deaths[DeathCause::Struck as usize], 1);
        assert!(acts_told(&w)[0] == format!("A god struck down {}, chief of the {}", person(chief), people(1)));
        assert_eq!(w.chronicle.iter().find(|e| e.kind == ChronicleKind::God).unwrap().fallen, vec![chief]);
        // The second finds nobody in the seat yet.
        assert_eq!(w.god.deeds[1].refused, Some(format!("the {} have no chief", w.tribes.iter().find(|t| t.id == 1).unwrap().name)));
        to(&mut w, 12 * 12);
        assert!(!w.is_extinct());
    }

    #[test]
    fn the_dead_and_the_unknown_are_beyond_reach() {
        let mut w = world(5, "y2 strike person 3\ny3 strike person 3\ny3 heal person 3\ny3 strike person 999999\ny3 drought tribe 77\ny3 strike chief 77");
        to(&mut w, 37);
        let why: Vec<&str> = w.god.deeds.iter().map(|d| d.refused.as_deref().unwrap_or("done")).collect();
        let name = &w.sim(3).name;
        assert_eq!(why, ["done", &format!("{name} is dead, since month 24"), &format!("{name} is dead, since month 24"), "nobody has ever been numbered 999999", "there is no people numbered 77", "there is no people numbered 77"]);
        assert_eq!(acts_told(&w).len(), 1, "only what was done is told");
    }

    #[test]
    fn a_god_heals_the_sick_and_hurt_but_not_the_well() {
        let mut w = world(6, "");
        to(&mut w, 24);
        let ids: Vec<SimId> = w.population().filter(|s| s.alive).map(|s| s.id).take(2).collect();
        let month = w.month;
        let s = w.sim_mut(ids[0]);
        (s.sick, s.ill_until, s.beaten_until) = (Some(0), month + 5, month + 3);
        let s = w.sim_mut(ids[1]);
        (s.sick, s.ill_until, s.beaten_until) = (None, 0, 0);
        ordain(&mut w, &read(&format!("m24 heal person {}\nm24 heal person {}", ids[0], ids[1])).unwrap());
        w.step();
        let s = w.sim(ids[0]);
        assert!(s.ill_until <= w.month && s.beaten_until <= w.month);
        assert_eq!(w.god.deeds[0].refused, None);
        assert_eq!(w.god.deeds[1].refused, Some(format!("{} is neither ill nor hurt", w.sim(ids[1]).name)));
        assert!(acts_told(&w)[0].starts_with(&format!("A god made {} of the ", person(ids[0]))));
    }

    #[test]
    fn a_god_teaches_what_builds_on_what_they_know() {
        let mut w = world(7, "");
        to(&mut w, 24);
        let knowable = crate::eras::knowable(&w);
        let open = |k: Knowledge, t: Tech| tech::knows(knowable, t) && tech::can_learn(k, t);
        let shut = |k: Knowledge, t: Tech| tech::knows(knowable, t) && !tech::knows(k, t) && !tech::can_learn(k, t);
        let (one, ok, not) = w
            .population()
            .filter(|s| s.alive && s.is_adult())
            .find_map(|s| Some((s.id, Tech::ALL.into_iter().find(|&t| open(s.knows, t))?, Tech::ALL.into_iter().find(|&t| shut(s.knows, t))?)))
            .expect("someone with something to learn");
        ordain(&mut w, &read(&format!("m24 teach person {one} {}\nm24 teach person {one} {}\nm24 teach person {one} {}", not.name(), ok.name(), ok.name())).unwrap());
        w.step();
        let why: Vec<Option<&str>> = w.god.deeds.iter().map(|d| d.refused.as_deref()).collect();
        let name = w.sim(one).name.clone();
        assert!(why[0].unwrap().starts_with(&format!("{name} knows nothing yet of ")) && why[0].unwrap().ends_with(&format!(", which {} builds on", not.name())), "{:?}", why[0]);
        assert_eq!((why[1], why[2]), (None, Some(format!("{name} knows {} already", ok.name()).as_str())));
        assert!(tech::knows(w.sim(one).knows, ok));
        assert_eq!(acts_told(&w).len(), 1);
        let mut tribe = World::new(Config { farming_tribes: 0, ..small() }, 7);
        ordain(&mut tribe, &read("0 teach tribe 0 cordage\n0 teach tribe 0 cordage").unwrap());
        tribe.step();
        assert_eq!(tribe.god.deeds[0].refused, None);
        assert!(tribe.tribe_population(&tribe.tribes[0]).filter(|s| s.is_adult()).all(|s| tech::knows(s.knows, Tech::Cordage)));
        assert!(acts_told(&tribe)[0].starts_with("A god taught all ") && acts_told(&tribe)[0].ends_with(" of the {t0} cordage"));
        assert_eq!(tribe.god.deeds[1].refused, Some(format!("the {} know cordage already", tribe.tribes[0].name)));
        let mut bare = World::new(Config { advanced_tech: false, ..small() }, 7);
        ordain(&mut bare, &read("0 teach tribe 0 pottery").unwrap());
        bare.step();
        assert_eq!(bare.god.deeds[0].refused.as_deref(), Some("nobody can know pottery in a world such as this"));
    }

    #[test]
    fn strangers_come_only_to_open_land_and_become_a_people() {
        let mut w = world(8, "");
        to(&mut w, 36);
        let side = w.land.side;
        let open = (0..w.land.len()).find(|&c| !w.land.is_sea(c) && w.land.owner[c] == NO_OWNER).expect("open land");
        let held = (0..w.land.len()).find(|&c| w.land.owner[c] != NO_OWNER).unwrap();
        let sea = (0..w.land.len()).find(|&c| w.land.is_sea(c));
        let mut lines = vec![format!("m36 strangers 12 at {},{}", held % side, held / side), format!("m36 strangers 12 at {},{}", open % side, open / side), format!("m36 strangers 1 at {},{}", open % side, open / side), format!("m36 strangers 5 at {side},0")];
        lines.extend(sea.map(|c| format!("m36 strangers 5 at {},{}", c % side, c / side)));
        let (tribes, sims, main) = (w.tribes.len(), w.sims.len(), w.rng.clone());
        ordain(&mut w, &read(&lines.join("\n")).unwrap());
        crate::god::between(&mut w);
        let why: Vec<Option<&str>> = w.god.deeds.iter().map(|d| d.refused.as_deref()).collect();
        let owner = w.lineage.iter().find(|b| b.id == w.land.owner[held]).unwrap().name.clone();
        assert_eq!(why[0], Some(format!("the parcel at {},{} is held by the {owner}", held % side, held / side).as_str()));
        assert_eq!(why[1], None);
        assert_eq!(why[2], Some("a god may bring from 2 to 200 strangers at once"));
        assert_eq!(why[3], Some(format!("there is no parcel at {side},0 on a map {side} across").as_str()));
        if sea.is_some() {
            assert!(why[4].unwrap().ends_with("is sea"));
        }
        assert_eq!((w.tribes.len(), w.sims.len()), (tribes + 1, sims + 12));
        assert_eq!(w.rng, main, "the world's own draws are left alone");
        let new = w.tribes.last().unwrap();
        assert!(new.cells.contains(&open) && w.land.owner[open] == new.id && new.members.len() == 12);
        assert!(new.members.iter().all(|&m| w.sim(m).camp == open && w.sim(m).tribe == new.id && w.sim(m).is_adult()));
        assert!(w.root_of(new.id).is_some_and(|r| r >= w.founders.len()), "strangers have no forebears here");
        assert_eq!(acts_told(&w), [format!("A god brought 12 strangers to open land, and they became the {}", people(new.id))]);
        let id = new.id;
        to(&mut w, 36 + 12 * 8);
        assert!(w.lineage.iter().any(|b| b.id == id));
    }

    #[test]
    fn a_command_for_a_month_gone_by_is_refused() {
        let mut w = world(9, "");
        to(&mut w, 30);
        ordain(&mut w, &read("y2 plenty all").unwrap());
        assert_eq!(w.god.deeds[0].refused.as_deref(), Some("month 24 has passed"));
        assert!(!on(&w));
    }

    #[test]
    fn the_same_seed_and_commands_give_the_same_world_again() {
        let text = "y3 drought all years 2\ny5 strike chief 0\ny6 teach tribe 1 cordage\ny7 strangers 10 at 0,0\ny7 plenty tribe 1 years 2";
        let run = |text: &str| {
            let mut w = world(10, text);
            to(&mut w, 12 * 12);
            (w.fingerprint(), w.chronicle.iter().map(|e| e.text.clone()).collect::<Vec<_>>(), w.god.deeds.clone())
        };
        let first = run(text);
        let saved = Saved { settings: vec!["--grid".into(), "6".into()], seed: 10, commands: read(text).unwrap() };
        let again = Saved::read(&saved.write()).unwrap();
        assert_eq!(again, saved);
        let replayed: Vec<String> = again.commands.iter().map(|c| c.to_string()).collect();
        assert_eq!(run(&replayed.join("\n")), first);
        assert_ne!(run("").0, first.0, "the acts changed something");
    }

    #[test]
    fn a_saved_world_that_cannot_be_read_says_why() {
        assert!(Saved::read("settings --grid 6\nseed x\n").unwrap_err().contains("line 2: the seed should be a number"));
        assert!(Saved::read("weather fine\n").unwrap_err().contains("not \"weather\""));
        assert!(Saved::read("act y1 smite all\n").unwrap_err().starts_with("line 1: "));
    }
}
