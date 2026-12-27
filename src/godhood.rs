//! Playing a god: one of the gods people already worship is somebody, who hears what is asked of
//! it and may answer.
//!
//! Everything else in the world goes on believing as it did. People turn to whichever god they
//! would have turned to (see `pantheon` and `roles`), thank it when the trouble passes, whether or
//! not it did anything, and care less for it when it doesn't. The one who plays only hears the
//! prayers that were said to *their* god, and has so much **power**, which grows with how
//! many hold to it and how dearly. Answering costs power. Nobody can be told what to do.
//!
//! Two things are different while a god is played. Those who hold to it bring it anything, and not only what it is
//! known for (`all_ears`), and there is time to save the dying. Whether an illness kills is otherwise settled on
//! the day someone falls ill, so that whoever is still there to pray gets well. Here those who
//! would have died lie dying until the month after next (`lies_dying`), and if they or their
//! parents ask the god, there is something to be done about it.
//!
//! **Contests.** A god that has grown may contend with another for one of its roles. For three years people
//! ask either of them for it, and whichever is thanked for it more has it from then on. The thanks are people's own, who
//! give them whenever a trouble is over, so whoever is dearer to them has the better of it; but a wonder in
//! that line counts for many. Whoever loses a contest it began loses all its power, and the last role it won.
//!
//! What the god does are commands like any other act of god (see `god`): `play`, `answer`,
//! `instead`, `avenge`, `humble`, `console`, `trade`, `sign`, `bless` and `challenge`. So a game can be written down and run again, and a world where
//! nobody ever plays is the same to the last bit. Nothing here draws a random number.

use crate::chronicle::{list, or_null, text};
use crate::disasters;
use crate::god::{self, Act};
use crate::genes::Trait;
use crate::{skills, wild};
use crate::pantheon::{self, Cause, Trouble};
use crate::sim::{DeathCause, Sim, SimId, ages};
use crate::violence::Cause as Wrong;
use crate::world::{World, people, person};
use crate::roles::Role;
use crate::{levant, roles, specialists};
use std::collections::{BTreeMap, BTreeSet};

/// What a god begins with, the most it can put by, and what it gains in a month for the square
/// root of its devotion: everyone's share in it added up. By the root, so that a small cult can do
/// something and a great one not everything.
const BEGINS: f32 = 20.0;
const MOST: f32 = 100.0;
const GAINS: f32 = 0.07;
/// How fit the god is thought for anything at all, next to 1 for what it is known for: its own bring it everything.
const ALL_EARS: f32 = 0.25;
/// What each answer costs.
const GAME: f32 = 3.0;
const SKILL: f32 = 2.0;
const CHARM: f32 = 3.0;
const FORGET: f32 = 1.0;
const CHILD: f32 = 4.0;
const STORES: f32 = 2.0;
const FAME: f32 = 3.0;
const LOYALTY: f32 = 1.0;
/// How much standing the god gives a rival or a chief.
const HONOUR: f32 = 3.0;
const SAVE: f32 = 8.0;
const SAFE_BIRTH: f32 = 3.0;
const CREDIT: f32 = 1.0;
const FEED: f32 = 6.0;
const RAIN: f32 = 25.0;
const EASE: f32 = 3.0;
const AVENGE: f32 = 15.0;
const HUMBLE: f32 = 7.0;
const CONSOLE: f32 = 3.0;
const TRADE: f32 = 2.0;
const SIGN: f32 = 5.0;
const BLESS: f32 = 30.0;
/// What all of someone's devotion counts for on the page, so that what one prayer brings is a number worth reading.
const POINTS: f32 = 10.0;
/// The share of their devotion that someone gives a god who did a wonder for them, on top of the usual thanks,
/// and those who hold to it already when it blesses their fields.
const WONDER: f32 = 0.2;
const GRATEFUL: f32 = 0.05;
/// What a contest costs, how long it lasts in months, how much devotion it takes to begin one, and that much more for each role
/// won before, and what part of its rival's; and what a wonder counts for, in thanks, and that for each follower more.
const CHALLENGE: f32 = 30.0;
const CONTEST: u32 = 36;
const GROWN: f32 = 10.0;
const WEIGHTY: f32 = 0.5;
const WONDROUS: (f32, f32) = (3.0, 0.05);
/// A feast counts for so many thanks. A contest with fewer than `JUDGED` in all goes on, for up to `DRAGS` months more, and then nobody has won.
pub(crate) const FEASTED: f32 = 3.0;
const JUDGED: f32 = 10.0;
const DRAGS: u32 = 120;
/// How long a sign is read, in months.
const SIGN_LASTS: u32 = 12;
/// How hungry someone must be to pray for food, how much of their devotion must be the god's, and how many months of food each of the hungry
/// in their camp gets.
const HUNGRY: f32 = 0.2;
const TRUSTED: f32 = 0.25;
const FED: f32 = 1.0;
/// Prayers that weigh less than this are small. The god is shown so many of them at most, and only as far as there are no graver ones.
const SLIGHT: f32 = 6.0;
const SMALL: usize = 3;
/// How grave a grudge must be to be brought before the god, and what is left of one that it eased.
const GRAVE: f32 = 0.3;
const EASED: f32 = 0.1;
/// How long someone the god lays low is of little use, in months, and the part of their standing they keep.
const LAID_LOW: u32 = 6;
const HUMBLED: f32 = 0.5;
/// What a dream is worth to whoever has it, next to a wonder.
const DREAM: f32 = 0.08;
/// How many of the smaller prayers the god overhears.
const OVERHEARD: usize = 3;
/// How many prayers the god is shown at once, and how many people it keeps an eye on.
const SHOWN: usize = 5;
const WATCHED: usize = 300;
/// The god is called when the gravest new prayer and the months since it was last called come to this,
/// though never sooner than after so many months.
const CALLS: f32 = 14.0;
const REST: u32 = 2;
/// The first time it is as if the god had waited so many months already.
const EAGER: u32 = 10;

/// Someone who will die if nothing is done.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Dying {
    due: u32,
    cause: DeathCause,
    strain: Option<u16>,
}

/// What a god did for someone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Touch {
    Saved,
    Delivered,
    Eased,
    Avenged,
    Traded,
    /// It gave them somebody else's life. That is only remembered for when they pray again.
    Heard,
}

impl Touch {
    fn told(self) -> &'static str {
        match self {
            Touch::Saved => "whom you saved",
            Touch::Delivered => "whom you brought through childbirth",
            Touch::Eased => "whose anger you eased",
            Touch::Avenged => "whom you avenged",
            Touch::Traded => "whose life you took another for",
            Touch::Heard => "whose prayer you heard",
        }
    }
}

/// Someone the god did something for, and what has been told of them since.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Watched {
    id: SimId,
    month: u32,
    how: Touch,
    led: bool,
    served: bool,
}

/// Word that reaches the god: when, whether it is good (1), bad (-1) or neither, and what.
#[derive(Clone, Debug, PartialEq)]
pub struct Tiding {
    pub month: u32,
    pub good: i8,
    pub text: String,
}

/// What someone asks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Plea {
    /// For the life of this one, themselves or a small child of theirs.
    Life(SimId),
    /// To be well again, or for this small child of theirs to be. They will be, whatever the god does.
    Health(SimId),
    /// For food, with so many hungry in their camp.
    Food(u32),
    /// To come through a birth, with this chance of dying of it.
    Birth(f64),
    /// For rain, with so many others of their people.
    Rain(u32),
    /// For justice against this one, for this.
    Justice(SimId, Wrong),
    /// For game by this camp.
    Hunt(usize),
    /// For the favour of the woman who turned him away.
    Love(SimId),
    /// For a first child with this man.
    Child(SimId),
    /// To take this chief's place.
    Seat(SimId),
}

/// The ways to answer a prayer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    Answer, Instead, Console, Trade, Humble, Avenge,
}

impl How {
    fn key(self) -> &'static str {
        match self {
            How::Answer => "answer",
            How::Instead => "instead",
            How::Console => "console",
            How::Trade => "trade",
            How::Humble => "humble",
            How::Avenge => "avenge",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Small {
    Health, Justice, Love, Child, Seat, Hunt,
}

impl Plea {
    fn small(self) -> Option<Small> {
        match self {
            Plea::Health(_) => Some(Small::Health),
            Plea::Justice(..) => Some(Small::Justice),
            Plea::Hunt(_) => Some(Small::Hunt),
            Plea::Love(_) => Some(Small::Love),
            Plea::Child(_) => Some(Small::Child),
            Plea::Seat(_) => Some(Small::Seat),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Petition {
    pub who: SimId,
    pub plea: Plea,
    pub since: u32,
    pub weight: f32,
}

/// Two gods contend for a role.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contest {
    pub role: Role,
    pub rival: u32,
    pub until: u32,
    /// Thanks to the one who is played, and to the other.
    pub thanks: [f32; 2],
}

/// The god someone plays, and how it stands with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Godhood {
    pub god: u32,
    pub since: u32,
    pub power: f32,
    /// Everyone's share in it added up, how many hold to it at all, and the most it ever had.
    pub devotion: f32,
    pub followers: u32,
    pub most: f32,
    /// What is asked of it now, the gravest first, and how many smaller things.
    pub petitions: Vec<Petition>,
    pub small: u32,
    /// A few of those, as who asks and about what.
    pub overheard: Vec<(SimId, Trouble)>,
    /// Whether something came up this month that it should look at.
    pub calls: bool,
    pub tidings: Vec<Tiding>,
    /// When nobody was left who knew it.
    pub forgotten: Option<u32>,
    pub contest: Option<Contest>,
    /// What it has won, the last at the end, and from whom.
    pub won: Vec<(Role, u32)>,
    /// The devotion to every god.
    all: BTreeMap<u32, f32>,
    dying: BTreeMap<SimId, Dying>,
    shielded: BTreeSet<SimId>,
    signs: BTreeMap<u32, (bool, u32)>,
    watched: Vec<Watched>,
    heard: BTreeSet<(u32, SimId)>,
    recent: BTreeMap<(SimId, Small), u32>,
    hunters: BTreeSet<SimId>,
    refused: BTreeMap<SimId, SimId>,
    wish: Option<Petition>,
    /// Until which month a couple has help, or a suitor has charm or has lost interest.
    children: BTreeMap<(SimId, SimId), u32>,
    courtship: BTreeMap<(SimId, SimId), (bool, u32)>,
    called: u32,
    answered: u32,
    unheard: u32,
    /// Its devotion at the end of each month of the last year, the oldest first.
    year: Vec<f32>,
}

/// Whether anyone plays a god here, whom somebody still knows.
pub fn on(world: &World) -> bool {
    world.godhood.as_ref().is_some_and(|g| g.forgotten.is_none())
}

/// What the god is called.
fn name(world: &World, god: u32) -> String {
    levant::god(world, god).map(String::from).or_else(|| roles::plainly(world, god)).unwrap_or_else(|| pantheon::name(world, god))
}

fn tell(world: &mut World, good: i8, text: String) {
    let month = world.month;
    if let Some(g) = &mut world.godhood {
        g.tidings.push(Tiding { month, good, text });
    }
}

// ---- What the world does otherwise while a god is played ----

/// Someone has fallen ill and would die of it. They hold on until the god has had time to hear of it.
pub(crate) fn lies_dying(world: &mut World, id: SimId, cause: DeathCause, strain: Option<u16>) {
    let due = world.month + 2;
    if let Some(g) = &mut world.godhood {
        g.dying.entry(id).or_insert(Dying { due, cause, strain });
    }
}

/// How fit a god is thought for something. The one who is played is asked for anything, by those who hold to it.
pub(crate) fn all_ears(world: &World, god: u32, fit: f32) -> f32 {
    if world.godhood.as_ref().is_some_and(|g| g.god == god && g.forgotten.is_none()) { fit.max(ALL_EARS) } else { fit }
}

/// Whether someone lies dying.
pub(crate) fn dying(world: &World, id: SimId) -> bool {
    world.godhood.as_ref().is_some_and(|g| g.dying.contains_key(&id))
}

/// After the god's commands and before the month begins: those whom nobody saved die.
pub(crate) fn dawn(world: &mut World) {
    let month = world.month;
    let forgotten = !on(world);
    let Some(g) = &mut world.godhood else { return };
    let due: Vec<(SimId, Dying)> = g.dying.iter().filter(|(_, d)| forgotten || d.due <= month).map(|(&id, &d)| (id, d)).collect();
    g.dying.retain(|_, d| !forgotten && d.due > month);
    g.hunters.clear();
    g.refused.clear();
    g.children.retain(|_, until| *until > month);
    g.courtship.retain(|_, (_, until)| *until > month);
    g.recent.retain(|_, at| *at + 24 > month);
    g.signs.retain(|_, s| s.1 > month);
    let asked: BTreeMap<SimId, SimId> = g.petitions.iter().filter_map(|p| if let Plea::Life(x) = p.plea { Some((x, p.who)) } else { None }).collect();
    for (id, d) in due {
        if !world.sim(id).alive {
            continue;
        }
        let way = crate::diet::row(world, id);
        world.stats.ways[way].sick_deaths += 1;
        world.kill(id, d.cause);
        if let Some(&who) = asked.get(&id) {
            if let Some(g) = &mut world.godhood {
                g.unheard += 1;
            }
            let text = if who == id { format!("{} called on you, and died", person(id)) } else { format!("{} called on you for {}, who died", person(who), person(id)) };
            tell(world, -1, text);
        }
    }
}

/// Someone would die giving birth. Whether the god holds its hand over them.
pub(crate) fn delivers(world: &mut World, mother: SimId, dies: bool) -> bool {
    let month = world.month;
    let Some(g) = &mut world.godhood else { return false };
    if !g.shielded.remove(&mother) || !dies {
        return false;
    }
    g.watched.push(Watched { id: mother, month, how: Touch::Delivered, led: false, served: false });
    tell(world, 1, format!("{} would have died giving birth, had you not been there", person(mother)));
    true
}

/// What the god has the signs say to this people, if it has them say anything. The answer is whether they are good.
pub(crate) fn sign(world: &World, tribe: u32) -> Option<bool> {
    world.godhood.as_ref()?.signs.get(&tribe).map(|s| s.0)
}

/// Somebody acted on what the god had the signs say.
pub(crate) fn heeded(world: &mut World, good: i8, text: impl FnOnce() -> String) {
    if sign(world, world.tribe.id).is_some() {
        let text = text();
        tell(world, good, text);
    }
}

// ---- A month of a god ----

/// The month is over: who holds to the god, what became of those it helped, and what is asked of it now.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let old = world.godhood.as_ref().expect("on").god;
    let god = pantheon::now(world, old);
    if god != old {
        world.godhood.as_mut().expect("on").god = god;
        let text = format!("People no longer tell you and {} apart. You are one god now", name(world, god));
        tell(world, 0, text);
    }
    count(world);
    let known = world.tribes.iter().any(|t| pantheon::held(t, god) > 0.0 || roles::honours(t, god));
    let month = world.month;
    let g = world.godhood.as_mut().expect("on");
    g.power = (g.power + gain(g.devotion)).min(MOST);
    g.year.push(g.devotion);
    let over = g.year.len().saturating_sub(13);
    g.year.drain(..over);
    if g.followers == 0 && !known {
        g.forgotten = Some(month);
        (g.petitions, g.small, g.calls) = (Vec::new(), 0, true);
        tell(world, -1, "Nobody is left who knows your name".into());
        return;
    }
    settle(world);
    watch(world);
    let wish = wish(world);
    world.godhood.as_mut().expect("on").wish = wish;
    look(world);
    call(world);
}

// ---- Contests ----

/// How far a god is the one to ask for something, given what it is by itself: a role that was won is the winner's,
/// and one in dispute is as much the one's as the other's.
pub(crate) fn aspect(world: &World, god: u32, role: Role, own: f32) -> f32 {
    let Some(g) = &world.godhood else { return own };
    let won = g.won.iter().any(|w| w.0 == role);
    match god == g.god {
        true if won || g.contest.is_some_and(|c| c.role == role) => 1.0,
        false if won && g.won.iter().any(|&(r, from)| r == role && pantheon::now(world, from) == god) => own.min(roles::SECOND) * roles::SECOND,
        _ => own,
    }
}

/// A god has been thanked for something. In a contest, that counts.
pub(crate) fn thanked(world: &mut World, god: u32, role: Role, by: f32) {
    let Some(rival) = world.godhood.as_ref().and_then(|g| g.contest).filter(|c| c.role == role).map(|c| pantheon::now(world, c.rival)) else { return };
    let g = world.godhood.as_mut().expect("it has a contest");
    let side = if god == g.god { 0 } else if god == rival { 1 } else { return };
    if let Some(c) = &mut g.contest {
        c.thanks[side] += by;
    }
}

/// The god has done something in this line that people will talk about.
fn wondrous(world: &mut World, role: Role) {
    let g = world.godhood.as_ref().expect("on");
    let (god, by) = (g.god, renown(g));
    thanked(world, god, role, by);
}

/// How many thanks a wonder counts for in a contest.
fn renown(g: &Godhood) -> f32 {
    WONDROUS.0 + WONDROUS.1 * g.followers as f32
}

/// Whether the god is the one for a role already.
fn has(world: &World, role: Role) -> bool {
    world.godhood.as_ref().is_some_and(|g| g.won.iter().any(|w| w.0 == role) || roles::office(world, g.god).is_some_and(|o| o.main == role))
}

/// Whoever people hold dearest of the gods that are for something, other than the one who is played, and how dear.
fn rival(world: &World, role: Role) -> Option<(u32, f32)> {
    let g = world.godhood.as_ref()?;
    let of = |&(&god, _): &(&u32, &f32)| god != g.god && roles::office(world, god).is_some_and(|o| o.main == role);
    g.all.iter().filter(of).max_by(|a, b| a.1.total_cmp(b.1).then(b.0.cmp(a.0))).map(|(&god, &x)| (god, x))
}

/// How much devotion it takes to contend for a role.
fn enough(world: &World, role: Role) -> f32 {
    let won = world.godhood.as_ref().map_or(0, |g| g.won.len());
    (GROWN * (1 + won) as f32).max(WEIGHTY * rival(world, role).map_or(0.0, |r| r.1))
}

pub(crate) fn challenge(world: &mut World, role: Role) -> Result<(), String> {
    let g = player(world)?;
    if !roles::on(world) {
        return Err("no god is for anything in particular here".into());
    }
    if g.contest.is_some() {
        return Err("you are contending with a god already".into());
    }
    if has(world, role) {
        return Err(format!("{} is yours already", role.name()));
    }
    let need = enough(world, role);
    if g.devotion < need {
        return Err(format!("too few would take your side: it takes a devotion of {:.0}, and you have {:.0}", (POINTS * need).ceil(), (POINTS * g.devotion).floor()));
    }
    affords(world, CHALLENGE)?;
    let (god, month) = (g.god, world.month);
    let rival = rival(world, role);
    spend(world, CHALLENGE);
    let me = name(world, god);
    let tribe = seat(world, god);
    let Some((rival, _)) = rival else {
        world.godhood.as_mut().expect("on").won.push((role, 0));
        tell(world, 1, format!("Nobody was there to dispute {} with you. It is yours", role.name()));
        god::told(world, tribe, format!("People began to turn to {me} for {}, which no god had looked after", role.name()), None);
        return Ok(());
    };
    world.godhood.as_mut().expect("on").contest = Some(Contest { role, rival, until: month + CONTEST, thanks: [0.0; 2] });
    god::told(world, tribe, format!("Priests began to say that {} was the business of {me}, and not of {}", role.name(), name(world, rival)), None);
    Ok(())
}

/// The people that holds most to a god, for the annals.
fn seat(world: &World, god: u32) -> u32 {
    let all = world.tribes.iter().filter(|t| t.outcast.is_none() && !t.members.is_empty());
    all.max_by(|a, b| (pantheon::held(a, god) * a.members.len() as f32).total_cmp(&(pantheon::held(b, god) * b.members.len() as f32)).then(b.id.cmp(&a.id))).map_or(0, |t| t.id)
}

/// Whether a contest is over, and who has won it.
fn settle(world: &mut World) {
    let Some(g) = &world.godhood else { return };
    let (god, Some(c)) = (g.god, g.contest) else { return };
    let rival = pantheon::now(world, c.rival);
    let gone = rival == god || !g.all.contains_key(&rival);
    let judged = c.thanks[0] + c.thanks[1] >= JUDGED && c.thanks[0] != c.thanks[1];
    if !gone && (world.month < c.until || !judged && world.month < c.until + DRAGS) {
        return;
    }
    let (me, them, what) = (name(world, god), name(world, c.rival), c.role.name());
    let tribe = seat(world, god);
    let g = world.godhood.as_mut().expect("on");
    g.contest = None;
    // Of two gods that have become one, neither has lost.
    if rival == god {
        return;
    }
    if !gone && !judged {
        g.power = (g.power + 0.5 * CHALLENGE).min(MOST);
        tell(world, 0, format!("Too little happened for anybody to say whether {what} is yours or {them}'s. You both let it be"));
        return;
    }
    let score = format!("{:.0} to {:.0}", c.thanks[0], c.thanks[1]);
    if gone || c.thanks[0] > c.thanks[1] {
        g.won.push((c.role, rival));
        tell(world, 1, format!("You have won {what} from {them}, by {score}"));
        god::told(world, tribe, format!("{me} was held to have bested {them}, and people turned to {me} for {what}"), None);
        return;
    }
    g.power = 0.0;
    let lost = g.won.pop();
    let also = lost.map_or(String::new(), |(r, _)| format!(". You have lost {} too", r.name()));
    tell(world, -1, format!("{them} has kept {what}, by {score}, and your power is spent{also}"));
    god::told(world, tribe, format!("{them} was held to have put {me} in their place, and kept {what}"), None);
}

fn gain(devotion: f32) -> f32 {
    GAINS * devotion.sqrt()
}

fn count(world: &mut World) {
    let Some(god) = world.godhood.as_ref().map(|g| g.god) else { return };
    let mut all: BTreeMap<u32, f32> = BTreeMap::new();
    let mut followers = 0;
    for s in world.population().filter(|s| s.alive && s.is_adult()) {
        for (other, share) in pantheon::gods(s).filter(|x| x.0 != 0 && x.1 > 0.0) {
            *all.entry(other).or_default() += share;
            followers += (other == god) as u32;
        }
    }
    let g = world.godhood.as_mut().expect("there");
    (g.devotion, g.followers, g.all) = (all.get(&god).copied().unwrap_or(0.0), followers, all);
    g.most = g.most.max(g.devotion);
}

/// What has become of those the god did something for.
fn watch(world: &mut World) {
    let g = world.godhood.as_mut().expect("on");
    let god = g.god;
    let mut watched = std::mem::take(&mut g.watched);
    let over = watched.len().saturating_sub(WATCHED);
    watched.drain(..over);
    let mut news: Vec<(i8, String)> = Vec::new();
    watched.retain_mut(|w| {
        let s = world.sim(w.id);
        let whom = format!("{}, {} in year {}", person(w.id), w.how.told(), w.month / 12 + 1);
        if !s.alive {
            // How a quarrel once settled ended is no news.
            if matches!(w.how, Touch::Eased | Touch::Heard) {
                return false;
            }
            let children = s.children.iter().filter(|&&c| world.sim(c).alive && world.sim(c).is_born()).count();
            let left = match children {
                0 => String::new(),
                1 => ", leaving a child".into(),
                n => format!(", leaving {n} children"),
            };
            let how = crate::chronicle::cause(s.death.unwrap_or(DeathCause::OldAge));
            let old = s.age.saturating_sub(ages::BIRTH) / 12;
            news.push((0, format!("{whom}: {how}, at {old}{left}")));
            return false;
        }
        if !w.led && world.tribes.iter().any(|t| t.outcast.is_none() && t.chief == Some(w.id)) {
            w.led = true;
            news.push((1, format!("{whom}, leads the {}", people(s.tribe))));
        }
        if !w.served && specialists::is_priest(s) && s.faith == god {
            w.served = true;
            news.push((1, format!("{whom}, has become your priest")));
        }
        true
    });
    world.godhood.as_mut().expect("on").watched = watched;
    for (good, text) in news {
        tell(world, good, text);
    }
}

pub(crate) fn hunted(world: &mut World, id: SimId) {
    world.godhood.as_mut().expect("on").hunters.insert(id);
}

pub(crate) fn conception(world: &World, mother: SimId, father: SimId, chance: f32) -> f32 {
    if world.godhood.as_ref().expect("on").children.contains_key(&(mother, father)) { (2.0 * chance).min(1.0) } else { chance }
}

pub(crate) fn turned_away(world: &World, man: SimId, woman: SimId) -> bool {
    world.godhood.as_ref().expect("on").courtship.get(&(man, woman)).is_some_and(|x| !x.0)
}

/// He asked, and she would turn him down on looks alone. Even a little charm only goes so far.
pub(crate) fn court(world: &mut World, man: SimId, woman: SimId) -> bool {
    let (m, w) = (world.sim(man), world.sim(woman));
    if !crate::vice::of_age(m) || !crate::vice::of_age(w) || crate::social::close_kin(m, w)
        || m.father.is_some() && m.father == w.father || m.sire.is_some() && m.sire == w.sire {
        return false;
    }
    let gap = w.t(Trait::Attractiveness) - (w.t(Trait::Libido) / 2.0).floor() - m.t(Trait::Attractiveness);
    if gap >= 15.0 {
        return false;
    }
    let g = world.godhood.as_mut().expect("on");
    if let Some(&(charm, _)) = g.courtship.get(&(man, woman)) {
        return charm;
    }
    g.refused.insert(man, woman);
    false
}

/// One of the things people hope for even in good times. A year between two of a kind,
/// two for the same person or for the hunt, which comes round every month.
/// Hear the kind that has waited longest first. Keep the choice until dawn, so that
/// answering a prayer cannot put another in its place.
fn wish(world: &World) -> Option<Petition> {
    let g = world.godhood.as_ref()?;
    let mut last = BTreeMap::new();
    for (&(_, kind), &month) in &g.recent {
        let at = last.entry(kind).or_insert(0);
        *at = month.max(*at);
    }
    let mut wishes = Vec::new();
    for t in world.tribes.iter().filter(|t| t.outcast.is_none()) {
        for &id in &t.members {
            let s = world.sim(id);
            if !s.alive || !s.is_adult() || s.vow.is_some_and(|v| !matches!(v.trouble, Trouble::Ill(_) | Trouble::Sickness)) {
                continue;
            }
            let share = pantheon::share(s, g.god);
            if share < TRUSTED || dying(world, id) || s.vow.is_some_and(|v| matches!(v.trouble, Trouble::Ill(x) if dying(world, x))) {
                continue;
            }
            let mut ask = |plea: Plea| {
                let kind = plea.small().expect("a wish");
                let wait = if kind == Small::Hunt { 24 } else { 12 };
                if !g.recent.contains_key(&(id, kind)) && last.get(&kind).is_none_or(|m| m + wait <= world.month) {
                    wishes.push((last.get(&kind).copied(), Petition { who: id, plea, since: world.month, weight: 3.0 + share }));
                }
            };
            if g.hunters.contains(&id) && world.cfg.skills && s.skills[skills::HUNTING] < 1.0 && t.cells.contains(&s.camp)
                && !t.groves.contains(&s.camp) && world.land.wild.as_ref().is_some_and(|w| w.stock[s.camp][wild::BIG] < 0.9) {
                ask(Plea::Hunt(s.camp));
            }
            if let Some(&other) = g.refused.get(&id) && world.sim(other).alive && world.sim(other).partner.is_none() {
                ask(Plea::Love(other));
            }
            if s.is_female() && crate::vice::of_age(s) && s.age < ages::MENOPAUSE && s.carrying.is_none() && s.children.is_empty()
                && let Some(man) = s.partner && world.sim(man).alive && crate::vice::of_age(world.sim(man)) && world.sim(man).children.is_empty()
                && !crate::ascetics::holy(world, id) && !crate::ascetics::holy(world, man) {
                ask(Plea::Child(man));
            }
            if world.cfg.challenges && s.t(Trait::Ambition) >= 70.0 && !s.is_bound(world.month) && !s.sits_out
                && let Some(chief) = t.chief && chief != id && world.sim(chief).alive {
                ask(Plea::Seat(chief));
            }
        }
    }
    wishes.into_iter().min_by_key(|(when, p)| (*when, p.plea.small(), p.who)).map(|(_, p)| p)
}

/// Go through the prayers said to the god.
pub(crate) fn look(world: &mut World) {
    let Some(g) = world.godhood.as_ref().filter(|g| g.forgotten.is_none()) else { return };
    let mut all: Vec<Petition> = Vec::new();
    let mut rain: BTreeMap<u32, Petition> = BTreeMap::new();
    let mut little: Vec<(SimId, Trouble)> = Vec::new();
    let helped: BTreeSet<SimId> = g.watched.iter().map(|w| w.id).collect();
    let chiefs: BTreeSet<SimId> = world.tribes.iter().filter(|t| t.outcast.is_none()).filter_map(|t| t.chief).collect();
    let stature = |id: SimId| {
        4.0 * chiefs.contains(&id) as u8 as f32 + 3.0 * specialists::is_priest(world.sim(id)) as u8 as f32 + 3.0 * helped.contains(&id) as u8 as f32
    };
    for s in world.population().filter(|s| s.alive) {
        let Some(vow) = s.vow.filter(|v| pantheon::now(world, v.god) == g.god) else { continue };
        let ask = |plea, weight: f32| Petition { who: s.id, plea, since: vow.since, weight: weight + stature(s.id) + pantheon::share(s, g.god) };
        let life = |who: SimId| (world.sim(who).alive && g.dying.contains_key(&who)).then(|| ask(Plea::Life(who), if who == s.id { 9.0 } else { 9.5 }));
        let grave = match vow.trouble {
            Trouble::Ill(_) | Trouble::Sickness => {
                let who = if let Trouble::Ill(who) = vow.trouble { who } else { s.id };
                life(who).or_else(|| {
                    // Not one the god has raised from their deathbed since.
                    let raised = g.watched.iter().any(|w| w.id == who && w.month >= vow.since);
                    (world.sim(who).alive && !raised).then(|| ask(Plea::Health(who), 1.5))
                })
            }
            Trouble::Birth(child) if s.carrying == Some(child) => {
                let risk = s.childbirth_risk();
                (!g.shielded.contains(&s.id)).then(|| ask(Plea::Birth(risk), 2.5 + 60.0 * risk as f32))
            }
            Trouble::Birth(_) => None,
            Trouble::Drought => {
                if world.tribes.iter().any(|t| t.id == s.tribe && disasters::parched(world, t)) {
                    let mine = ask(Plea::Rain(1), 9.0);
                    rain.entry(s.tribe)
                        .and_modify(|p| {
                            let Plea::Rain(n) = p.plea else { return };
                            if mine.weight > p.weight {
                                *p = mine;
                            }
                            p.plea = Plea::Rain(n + 1);
                        })
                        .or_insert(mine);
                }
                continue;
            }
            Trouble::Wrong => {
                let worst = s.grudges.iter().filter(|x| x.weight >= GRAVE && world.sim(x.against).alive).max_by(|a, b| a.weight.total_cmp(&b.weight));
                worst.map(|x| ask(Plea::Justice(x.against, x.cause), 2.0 + 3.0 * x.weight + 0.5 * stature(x.against)))
            }
        };
        match grave {
            Some(p) => all.push(p),
            None => little.push((s.id, vow.trouble)),
        }
    }
    // Nobody else in this world prays for food, but those who hold to the god bring it anything. The hungriest of a people speaks for them.
    let mut food: BTreeMap<u32, Petition> = BTreeMap::new();
    for s in world.population().filter(|s| s.alive && s.is_adult() && s.starvation >= HUNGRY && s.camp < world.land.len()) {
        let share = pantheon::share(s, g.god);
        if share >= TRUSTED {
            let weight = 6.0 + 4.0 * s.starvation + stature(s.id) + share;
            let mine = Petition { who: s.id, plea: Plea::Food(0), since: world.month / 6 * 6, weight };
            food.entry(s.tribe).and_modify(|p| if weight > p.weight { *p = mine }).or_insert(mine);
        }
    }
    for p in food.into_values().filter(|p| !all.iter().any(|x| x.who == p.who)).collect::<Vec<_>>() {
        all.push(Petition { plea: Plea::Food(hungry(world, p.who).len() as u32), ..p });
    }
    all.extend(rain.into_values().map(|p| if let Plea::Rain(n) = p.plea { Petition { weight: p.weight + (n as f32 / 10.0).min(6.0), ..p } } else { p }));
    // Another act between months may have struck down someone named in the prayer.
    if let Some(p) = g.wish && world.sim(p.who).alive
        && !matches!(p.plea, Plea::Love(x) | Plea::Child(x) | Plea::Seat(x) if !world.sim(x).alive)
        && !all.iter().any(|x| x.who == p.who && !matches!(x.plea, Plea::Health(_))) {
        all.push(p);
    }
    all.sort_by(|a, b| b.weight.total_cmp(&a.weight).then(a.who.cmp(&b.who)));
    // Both parents may ask. The one whose prayer carries further speaks for both.
    let mut sick = BTreeSet::new();
    all.retain(|p| match p.plea {
        Plea::Life(x) | Plea::Health(x) => sick.insert(x),
        _ => true,
    });
    // A passing illness takes second place to a wish, even from a chief.
    let other = all.iter().any(|p| Some(*p) == g.wish);
    all.retain(|p| {
        let again = p.plea.small().is_some_and(|kind| g.recent.get(&(p.who, kind)).is_some_and(|&m| m < world.month));
        if (matches!(p.plea, Plea::Health(_)) && (other || again)) || (matches!(p.plea, Plea::Justice(..)) && p.weight < SLIGHT && again) {
            little.extend(world.sim(p.who).vow.map(|v| (p.who, v.trouble)));
            false
        } else {
            true
        }
    });
    let grave = all.iter().filter(|p| p.weight >= SLIGHT).count();
    for p in all.drain(grave.max(SMALL).min(all.len())..) {
        little.extend(world.sim(p.who).vow.map(|v| (p.who, v.trouble)));
    }
    let g = world.godhood.as_mut().expect("there");
    (g.petitions, g.small) = (all, little.len() as u32);
    // Not the same ones every month.
    let skip = world.month as usize % little.len().max(1);
    g.overheard = little.into_iter().cycle().skip(skip).take(OVERHEARD.min(g.small as usize)).collect();
}

/// The hungry who camp with someone, of their own people.
fn hungry(world: &World, who: SimId) -> Vec<SimId> {
    let at = world.sim(who);
    world.population().filter(|s| s.alive && s.is_born() && s.starvation > 0.0 && s.camp == at.camp && s.tribe == at.tribe).map(|s| s.id).collect()
}

/// Whether anything has come up that the god should stop for.
fn call(world: &mut World) {
    let month = world.month;
    let g = world.godhood.as_mut().expect("on");
    let since = month.saturating_sub(g.called) + if g.heard.is_empty() { EAGER } else { 0 };
    let new = g.petitions.iter().filter(|p| !g.heard.contains(&(p.since, p.who))).map(|p| p.weight).fold(0.0f32, f32::max);
    g.calls = new > 0.0 && since >= REST && new + since as f32 >= CALLS;
    if g.calls {
        g.called = month;
        for p in g.petitions.iter().take(SHOWN) {
            if let Some(kind) = p.plea.small() {
                g.recent.insert((p.who, kind), month);
            }
        }
        g.heard.extend(g.petitions.iter().take(SHOWN).map(|p| (p.since, p.who)));
        g.heard.retain(|&(m, _)| m + 60 > month);
    }
}

// ---- What the god does ----

/// Someone takes up the part of a god, or lays it down (0).
pub(crate) fn play(world: &mut World, god: u32) -> Result<(), String> {
    if !pantheon::on(world) {
        return Err("nobody here has gods to pray to".into());
    }
    if god == 0 {
        // Those who lie dying go now, and nothing is left behind.
        if let Some(g) = &mut world.godhood {
            g.forgotten = Some(world.month);
            g.petitions.clear();
        }
        dawn(world);
        world.godhood = None;
        return Ok(());
    }
    if god as usize > world.faiths.len() {
        return Err(format!("there is no god numbered {god}"));
    }
    if on(world) {
        return Err("a god is being played already".into());
    }
    let god = pantheon::now(world, god);
    let month = world.month;
    world.godhood = Some(Godhood {
        god,
        since: month,
        power: BEGINS,
        devotion: 0.0,
        followers: 0,
        most: 0.0,
        petitions: Vec::new(),
        small: 0,
        overheard: Vec::new(),
        calls: false,
        tidings: Vec::new(),
        forgotten: None,
        contest: None,
        won: Vec::new(),
        all: BTreeMap::new(),
        dying: BTreeMap::new(),
        shielded: BTreeSet::new(),
        signs: BTreeMap::new(),
        watched: Vec::new(),
        heard: BTreeSet::new(),
        recent: BTreeMap::new(),
        hunters: BTreeSet::new(),
        refused: BTreeMap::new(),
        wish: None,
        children: BTreeMap::new(),
        courtship: BTreeMap::new(),
        called: month,
        answered: 0,
        unheard: 0,
        year: Vec::new(),
    });
    count(world);
    if world.godhood.as_ref().is_some_and(|g| g.followers == 0) {
        world.godhood = None;
        return Err("nobody holds to that god any more".into());
    }
    look(world);
    Ok(())
}

fn player(world: &World) -> Result<&Godhood, String> {
    world.godhood.as_ref().filter(|g| g.forgotten.is_none()).ok_or_else(|| "nobody is playing a god".to_string())
}

/// Whether the god has the power for something.
fn affords(world: &World, cost: f32) -> Result<(), String> {
    let has = player(world)?.power;
    if has >= cost { Ok(()) } else { Err(format!("that takes {cost:.0} power, and you have {:.0}", has.floor())) }
}

fn spend(world: &mut World, cost: f32) {
    let g = world.godhood.as_mut().expect("affords it");
    g.power -= cost;
    g.answered += 1;
}

fn petition(world: &World, who: SimId) -> Result<Petition, String> {
    player(world)?.petitions.iter().find(|p| p.who == who).copied().ok_or_else(|| format!("{} asks nothing of you that you could answer", world.sims.get(who as usize).map_or("nobody", |s| &s.name)))
}

/// Someone has seen what the god can do.
fn wonder(world: &mut World, id: SimId, by: f32) {
    let god = world.godhood.as_ref().expect("on").god;
    let s = world.sim(id);
    if s.alive && s.is_adult() && !pantheon::jealous(world, god) && !pantheon::jealous(world, s.faith) && pantheon::share(s, god) < 1.0 {
        pantheon::deepen(world, id, god, by, Cause::Prayer);
    }
}

fn remember(world: &mut World, id: SimId, how: Touch) {
    let month = world.month;
    let g = world.godhood.as_mut().expect("on");
    match g.watched.iter_mut().find(|w| w.id == id) {
        Some(w) => (w.month, w.how) = (month, how),
        None => g.watched.push(Watched { id, month, how, led: false, served: false }),
    }
    // Who leads already, or serves the god, is no news.
    let leads = world.tribes.iter().any(|t| t.chief == Some(id));
    let serves = specialists::is_priest(world.sim(id));
    let w = world.godhood.as_mut().expect("on").watched.iter_mut().find(|w| w.id == id).expect("just put there");
    (w.led, w.served) = (w.led || leads, w.served || serves);
}

/// The other parent need not ask again after the god has answered.
fn heard(world: &mut World, who: SimId, child: SimId) {
    let god = world.godhood.as_ref().expect("on").god;
    for id in [Some(who), world.sim(child).mother, world.sim(child).father].into_iter().flatten() {
        if id == who || world.sim(id).vow.is_some_and(|v| v.trouble == Trouble::Ill(child) && pantheon::now(world, v.god) == god) {
            world.sim_mut(id).vow = None;
        }
    }
}

/// Half of what is left to learn.
fn taught(skill: f32) -> f32 {
    skill + 0.5 * (1.0 - skill)
}

fn grant(world: &mut World, p: Petition, instead: bool) {
    let who = p.who;
    // For what was asked, `answer` sees to this.
    let them = if instead { moved(world, &p, How::Instead) } else { Vec::new() };
    let g = world.godhood.as_mut().expect("on");
    g.wish = None;
    g.recent.insert((who, p.plea.small().expect("a wish")), world.month);
    match p.plea {
        Plea::Hunt(_) if instead => {
            let skill = &mut world.sim_mut(who).skills[skills::HUNTING];
            *skill = taught(*skill);
        }
        Plea::Hunt(c) => world.land.wild.as_mut().expect("hunting ground").stock[c][wild::BIG] = 1.0,
        Plea::Love(other) => { g.courtship.insert((who, other), (!instead, world.month + 12)); }
        Plea::Child(man) if instead => {
            crate::household::put(world, who, FED);
            crate::household::put(world, man, FED);
        }
        Plea::Child(man) => { g.children.insert((who, man), world.month + 12); }
        Plea::Seat(chief) if instead => world.sim_mut(chief).prestige += HONOUR,
        Plea::Seat(_) => world.sim_mut(who).prestige += HONOUR,
        _ => unreachable!("a wish"),
    }
    if !instead || !matches!(p.plea, Plea::Seat(_)) {
        remember(world, who, Touch::Heard);
    }
    move_them(world, them);
}

/// Who would give the god more of their devotion at once for this answer, and by what share. What it does and what the page says it will do both come from here.
fn moved(world: &World, p: &Petition, how: How) -> Vec<(SimId, f32)> {
    let who = p.who;
    match (how, p.plea) {
        (How::Answer, Plea::Life(id)) => [Some(who), Some(id).filter(|&x| x != who), world.sim(who).partner].into_iter().flatten().map(|x| (x, WONDER)).collect(),
        (How::Answer, Plea::Food(_)) => hungry(world, who).into_iter().map(|x| (x, if x == who { WONDER } else { GRATEFUL })).collect(),
        // These thank it when the time comes, like anybody whose prayer came true.
        (How::Answer, Plea::Birth(_) | Plea::Rain(_) | Plea::Justice(..)) => Vec::new(),
        (How::Answer | How::Avenge | How::Humble, _) => vec![(who, WONDER)],
        (How::Instead, Plea::Hunt(_)) => vec![(who, GRATEFUL)],
        (How::Instead, Plea::Child(man)) => vec![(who, GRATEFUL), (man, GRATEFUL)],
        // Nobody thanks a god for what they never asked.
        (How::Instead, _) => Vec::new(),
        (How::Console, _) => vec![(who, DREAM)],
        (How::Trade, _) => world.sim(who).partner.map(|x| (x, WONDER)).into_iter().collect(),
    }
}

fn move_them(world: &mut World, them: Vec<(SimId, f32)>) {
    for (id, by) in them {
        wonder(world, id, by);
    }
}

/// Give someone what they ask for.
pub(crate) fn answer(world: &mut World, who: SimId) -> Result<(), String> {
    look(world);
    let p = petition(world, who)?;
    affords(world, cost(p.plea))?;
    spend(world, cost(p.plea));
    let me = name(world, player(world)?.god);
    let tribe = world.tribe_of_sim(who).unwrap_or(world.sim(who).tribe);
    let them = moved(world, &p, How::Answer);
    match p.plea {
        Plea::Life(id) => {
            let strain = world.godhood.as_mut().expect("on").dying.remove(&id).and_then(|d| d.strain);
            // They were counted among the dead of the epidemic.
            if let Some(o) = strain.and_then(|k| world.outbreaks.iter_mut().rev().find(|o| o.strain == k as usize)) {
                o.deaths = o.deaths.saturating_sub(1);
            }
            let month = world.month;
            let s = world.sim_mut(id);
            (s.sick, s.ill_until) = (None, month);
            if id != who {
                remember(world, who, Touch::Heard);
            }
            remember(world, id, Touch::Saved);
            wondrous(world, Role::Healing);
            god::told(world, tribe, format!("{me} raised {} of the {} from their deathbed", person(id), people(tribe)), None);
        }
        Plea::Hunt(_) | Plea::Love(_) | Plea::Child(_) | Plea::Seat(_) => grant(world, p, false),
        Plea::Health(id) => {
            world.godhood.as_mut().expect("on").recent.insert((who, Small::Health), world.month);
            // They thank the god now, and more than they would have.
            heard(world, who, id);
            remember(world, who, Touch::Heard);
        }
        Plea::Food(_) => {
            let farms = !world.sim(who).fields.is_empty();
            for id in hungry(world, who) {
                world.sim_mut(id).starvation = 0.0;
                crate::household::put(world, id, FED);
            }
            remember(world, who, Touch::Heard);
            wondrous(world, if farms { Role::Grain } else { Role::Wild });
            let what = if farms { "filled the stores of" } else { "drove game to" };
            god::told(world, tribe, format!("{me} {what} a hungry camp of the {}, for {} had prayed for it", people(tribe), person(who)), None);
        }
        Plea::Birth(_) => {
            world.godhood.as_mut().expect("on").shielded.insert(who);
            wondrous(world, Role::Love);
        }
        Plea::Rain(_) => {
            let Some(at) = world.tribe_index(tribe) else { return Err("their people are gone".into()) };
            disasters::break_over(world, at);
            wondrous(world, Role::Storm);
            god::told(world, tribe, format!("{me} broke the drought over the {}", people(tribe)), None);
        }
        Plea::Justice(..) => {
            world.sim_mut(who).grudges.iter_mut().for_each(|g| g.weight = g.weight.min(EASED));
            remember(world, who, Touch::Eased);
            wondrous(world, Role::Sun);
        }
    }
    move_them(world, them);
    look(world);
    Ok(())
}

/// Strike down whoever wronged someone who asks for justice.
pub(crate) fn avenge(world: &mut World, who: SimId) -> Result<(), String> {
    look(world);
    let p = petition(world, who)?;
    let Plea::Justice(against, _) = p.plea else { return Err("nobody wronged them that they ask about".into()) };
    let them = moved(world, &p, How::Avenge);
    affords(world, AVENGE)?;
    spend(world, AVENGE);
    let me = name(world, player(world)?.god);
    let tribe = world.tribe_of_sim(against).unwrap_or(world.sim(against).tribe);
    world.kill(against, DeathCause::Struck);
    wondrous(world, Role::Sun);
    move_them(world, them);
    remember(world, who, Touch::Avenged);
    god::told(world, tribe, format!("{me} struck down {} of the {} for what they did to {}", person(against), people(tribe), person(who)), Some(against));
    look(world);
    Ok(())
}

/// Lay whoever wronged someone low for a while, for all to see.
pub(crate) fn humble(world: &mut World, who: SimId) -> Result<(), String> {
    look(world);
    let p = petition(world, who)?;
    let Plea::Justice(against, _) = p.plea else { return Err("nobody wronged them that they ask about".into()) };
    let them = moved(world, &p, How::Humble);
    affords(world, HUMBLE)?;
    spend(world, HUMBLE);
    let me = name(world, player(world)?.god);
    let tribe = world.tribe_of_sim(against).unwrap_or(world.sim(against).tribe);
    let month = world.month;
    let s = world.sim_mut(against);
    s.beaten_until = s.beaten_until.max(month + LAID_LOW);
    s.prestige *= HUMBLED;
    wondrous(world, Role::Sun);
    world.sim_mut(who).grudges.iter_mut().filter(|g| g.against == against).for_each(|g| g.weight = g.weight.min(EASED));
    move_them(world, them);
    remember(world, who, Touch::Avenged);
    god::told(world, tribe, format!("{me} laid {} of the {} low for what they did to {}", person(against), people(tribe), person(who)), None);
    look(world);
    Ok(())
}

/// Send someone a dream. It changes nothing but how they bear it: whoever loses a child doesn't hold it against the god,
/// and a people without rain waits for it as long again.
pub(crate) fn console(world: &mut World, who: SimId) -> Result<(), String> {
    look(world);
    let p = petition(world, who)?;
    let month = world.month;
    match p.plea {
        Plea::Life(id) if id != who => {
            affords(world, CONSOLE)?;
            spend(world, CONSOLE);
            heard(world, who, id);
        }
        Plea::Rain(_) => {
            affords(world, CONSOLE)?;
            spend(world, CONSOLE);
            let (god, tribe) = (player(world)?.god, world.sim(who).tribe);
            let waiting: Vec<SimId> = world.population().filter(|s| s.tribe == tribe && s.vow.is_some_and(|v| v.trouble == Trouble::Drought && pantheon::now(world, v.god) == god)).map(|s| s.id).collect();
            for id in waiting {
                if let Some(v) = &mut world.sim_mut(id).vow {
                    v.since = month;
                }
            }
        }
        _ => return Err("a dream would be no help to them".into()),
    }
    let them = moved(world, &p, How::Console);
    move_them(world, them);
    look(world);
    Ok(())
}

/// A life for a life: the child lives, and whoever begged for it dies in its place.
pub(crate) fn trade(world: &mut World, who: SimId) -> Result<(), String> {
    look(world);
    let p = petition(world, who)?;
    let id = match p.plea {
        Plea::Life(id) if id != who => id,
        _ => return Err("they don't ask for anybody else's life".into()),
    };
    affords(world, TRADE)?;
    spend(world, TRADE);
    let me = name(world, player(world)?.god);
    let tribe = world.tribe_of_sim(who).unwrap_or(world.sim(who).tribe);
    // The epidemic, if it was one, has its dead all the same.
    world.godhood.as_mut().expect("on").dying.remove(&id);
    let month = world.month;
    let s = world.sim_mut(id);
    (s.sick, s.ill_until) = (None, month);
    remember(world, id, Touch::Traded);
    wondrous(world, Role::Healing);
    let them = moved(world, &p, How::Trade);
    world.kill(who, DeathCause::Struck);
    move_them(world, them);
    god::told(world, tribe, format!("{} of the {} begged {me} for the life of {}, and died in their place", person(who), people(tribe), person(id)), Some(who));
    look(world);
    Ok(())
}

/// Whether a people is there and has heard of the god.
fn hears(world: &World, tribe: u32) -> Result<usize, String> {
    let god = player(world)?.god;
    let at = world.tribe_index(tribe).filter(|&t| !world.tribes[t].members.is_empty()).ok_or("that people is no more")?;
    let t = &world.tribes[at];
    if pantheon::held(t, god) > 0.0 || roles::honours(t, god) { Ok(at) } else { Err(format!("the {} don't know you", t.name)) }
}

/// Have the signs a people reads say good or bad, whatever they ask, for a year.
pub(crate) fn send_sign(world: &mut World, tribe: u32, good: bool) -> Result<(), String> {
    hears(world, tribe)?;
    if !crate::omens::on(world) {
        return Err("nobody reads signs here".into());
    }
    affords(world, SIGN)?;
    spend(world, SIGN);
    let until = world.month + SIGN_LASTS;
    world.godhood.as_mut().expect("on").signs.insert(tribe, (good, until));
    Ok(())
}

/// A year of plenty over a people's land.
pub(crate) fn bless(world: &mut World, tribe: u32) -> Result<(), String> {
    let at = hears(world, tribe)?;
    affords(world, BLESS)?;
    god::plenty(world, tribe)?;
    spend(world, BLESS);
    wondrous(world, Role::Grain);
    wondrous(world, Role::Grain);
    let god = player(world)?.god;
    for id in world.tribes[at].members.clone() {
        if pantheon::share(world.sim(id), god) > 0.0 {
            wonder(world, id, GRATEFUL);
        }
    }
    Ok(())
}

fn cost(plea: Plea) -> f32 {
    match plea {
        Plea::Hunt(_) => GAME,
        Plea::Love(_) => CHARM,
        Plea::Child(_) => CHILD,
        Plea::Seat(_) => FAME,
        Plea::Life(_) => SAVE,
        Plea::Health(_) => CREDIT,
        Plea::Food(_) => FEED,
        Plea::Birth(_) => SAFE_BIRTH,
        Plea::Rain(_) => RAIN,
        Plea::Justice(..) => EASE,
    }
}

/// Act on one of a god's own commands.
pub(crate) fn act(world: &mut World, act: Act) -> Result<(), String> {
    done(world, act)?;
    // What it brought shows at once.
    count(world);
    Ok(())
}

fn done(world: &mut World, act: Act) -> Result<(), String> {
    match act {
        Act::Play(god) => play(world, god),
        Act::Answer(who) => answer(world, who),
        Act::Instead(who) => {
            look(world);
            let p = petition(world, who)?;
            let (_, price) = alternative(p.plea).ok_or("there is no such answer to this prayer")?;
            affords(world, price)?;
            spend(world, price);
            grant(world, p, true);
            look(world);
            Ok(())
        }
        Act::Avenge(who) => avenge(world, who),
        Act::Humble(who) => humble(world, who),
        Act::Console(who) => console(world, who),
        Act::Trade(who) => trade(world, who),
        Act::Sign { tribe, good } => send_sign(world, tribe, good),
        Act::Bless(tribe) => bless(world, tribe),
        Act::Challenge(role) => challenge(world, role),
        _ => unreachable!("the rest are for `god`"),
    }
}

// ---- For the page ----

fn wronged(cause: Wrong) -> &'static str {
    match cause {
        Wrong::Killed(_) => "for a killing",
        Wrong::Unpaid => "over a debt",
        Wrong::Usury => "for what they ask for a loan",
        Wrong::Hoarded => "who kept grain back while others starved",
        Wrong::Betrayed | Wrong::Affair => "over a betrayal",
        Wrong::Dispossessed => "who turned them off their land",
        Wrong::Bewitched => "for witchcraft",
        _ => "for a wrong",
    }
}

/// Who someone is, in a few words.
fn station(world: &World, s: &Sim) -> String {
    let t = world.tribes.iter().find(|t| t.id == s.tribe);
    let of = people(s.tribe);
    let years = s.age.saturating_sub(ages::BIRTH) / 12;
    match () {
        _ if t.is_some_and(|t| t.chief == Some(s.id) && t.outcast.is_none()) => format!("leads the {of}"),
        _ if specialists::is_priest(s) => format!("a priest among the {of}"),
        _ => format!("{years}, of the {of}"),
    }
}

/// A prayer in words: what is asked, and what the god knows that they don't.
fn put(world: &World, p: &Petition) -> (String, String) {
    let who = world.sim(p.who);
    let she = who.is_female();
    let their = if she { "her" } else { "his" };
    let pronoun = if she { "She" } else { "He" };
    match p.plea {
        Plea::Hunt(c) => {
            let stock = world.land.wild.as_ref().expect("hunting ground").stock[c][wild::BIG];
            (format!("asks for luck on {their} next hunt."), format!("The herds by the camp are at {:.0}% of their full number. More game would help other hunters too.", 100.0 * stock))
        }
        Plea::Love(other) => (format!("has set his heart on {}, who turned him away.", person(other)), "He falls just short of catching her eye. She may yet marry someone else.".into()),
        Plea::Child(man) => {
            let food = if who.starvation >= 0.0 { "She has too little food in her to conceive just now." } else { "She has enough to eat just now." };
            (format!("asks for a first child with {}.", person(man)), format!("Neither has had a child. {food}"))
        }
        Plea::Seat(chief) => (format!("wants the seat of {}, chief of the {}.", person(chief), people(who.tribe)),
            format!("{} has {:.1} in standing, the chief {:.1}.", person(p.who), who.prestige, world.sim(chief).prestige)),
        Plea::Life(id) if id == p.who => (format!("prays for {their} own life."), "Dying. It will be over within the month.".into()),
        Plea::Life(id) => {
            let c = world.sim(id);
            let years = c.age.saturating_sub(ages::BIRTH) / 12;
            let child = if c.is_female() { "daughter" } else { "son" };
            let old = if years == 0 { "not a year old".into() } else { format!("{years}") };
            (format!("begs for the life of {their} {child} {}, {old}.", person(id)), "Dying. It will be over within the month.".into())
        }
        Plea::Health(id) if id == p.who => ("feels ill, and asks to be well.".into(), format!("The illness will pass without your help. {pronoun} needn't know that.")),
        Plea::Health(id) => (format!("frets over {their} sick child, {}.", person(id)), format!("The illness will pass without your help. {pronoun} needn't know that.")),
        Plea::Food(n) => ("asks for something to eat.".into(), if n > 1 { format!("{n} go hungry in that camp.") } else { "Nobody else there goes hungry.".into() }),
        Plea::Birth(risk) => (format!("is near {their} time, and afraid."), format!("One in {:.0} as frail as she is would die of it.", 1.0 / risk)),
        Plea::Rain(1) => ("asks for rain.".into(), "Ending the drought ends it for everyone it touches, whoever they thank.".into()),
        Plea::Rain(n) => (format!("asks for rain, with {} others of the {}.", n - 1, people(who.tribe)), "Ending the drought ends it for everyone it touches, whoever they thank.".into()),
        Plea::Justice(x, cause) => {
            let o = world.sim(x);
            (format!("wants justice against {}, {}.", person(x), wronged(cause)), format!("{}: {}.", person(x), station(world, o)))
        }
    }
}

/// What one of the smaller prayers comes to.
fn little(who: SimId, trouble: Trouble) -> String {
    let whom = person(who);
    match trouble {
        Trouble::Ill(id) if id != who => format!("{whom} frets over {}, who will be well by next month", person(id)),
        Trouble::Ill(_) | Trouble::Sickness => format!("{whom} feels poorly, and will be fine"),
        Trouble::Birth(_) => format!("{whom} hopes for an easy birth"),
        Trouble::Drought => format!("{whom} would like some rain"),
        Trouble::Wrong => format!("{whom} is still cross about something"),
    }
}

/// Everyone whose prayer to the god this answer is about, with what they asked: they thank it, or give up on it, in their own time.
fn waiting(world: &World, p: &Petition) -> Vec<(SimId, Trouble)> {
    let god = world.godhood.as_ref().expect("on").god;
    let tribe = world.sim(p.who).tribe;
    let about = |s: &Sim, t: Trouble| match (p.plea, t) {
        (Plea::Life(x) | Plea::Health(x), Trouble::Ill(y)) => x == y,
        (Plea::Life(x), Trouble::Sickness) => x == s.id,
        (Plea::Birth(_), Trouble::Birth(_)) | (Plea::Justice(..), Trouble::Wrong) => s.id == p.who,
        (Plea::Rain(_), Trouble::Drought) => s.tribe == tribe,
        _ => false,
    };
    let of = |s: &Sim| s.vow.filter(|v| s.alive && about(s, v.trouble) && pantheon::now(world, v.god) == god).map(|v| (s.id, v.trouble));
    if let Plea::Rain(_) = p.plea {
        return world.population().filter_map(of).collect();
    }
    let kin = match p.plea {
        Plea::Life(x) | Plea::Health(x) => [Some(x), world.sim(x).mother, world.sim(x).father],
        _ => [None; 3],
    };
    let all: BTreeSet<SimId> = kin.into_iter().flatten().chain([p.who]).collect();
    all.into_iter().filter_map(|id| of(world.sim(id))).collect()
}

/// What an answer brings in devotion at once, and about how much more once people give thanks. No answer at all brings only the second, if anything.
fn brings(world: &World, p: &Petition, how: Option<How>) -> (f32, f32) {
    let god = world.godhood.as_ref().expect("on").god;
    let mut steps: BTreeMap<SimId, Vec<Option<f32>>> = BTreeMap::new();
    for (id, by) in how.map_or(Vec::new(), |h| moved(world, p, h)) {
        steps.entry(id).or_default().push(Some(by));
    }
    let dies = match (how, p.plea) {
        (Some(How::Avenge), Plea::Justice(x, _)) => Some(x),
        (Some(How::Trade), _) => Some(p.who),
        (None, Plea::Life(x)) => Some(x),
        _ => None,
    };
    let sum = |steps: &BTreeMap<SimId, Vec<Option<f32>>>| steps.iter().filter(|x| Some(*x.0) != dies).map(|(&id, s)| pantheon::would_give(world, id, god, s)).sum::<f32>();
    let gone = dies.map(|x| world.sim(x)).filter(|s| s.alive && s.is_adult()).map_or(0.0, |s| pantheon::share(s, god));
    let now = sum(&steps);
    let settled = |against: SimId| world.sim(p.who).grudges.iter().all(|g| g.against == against || roles::let_go(g.weight));
    let good = match (how, p.plea) {
        (Some(How::Console), _) | (Some(How::Answer), Plea::Health(_)) => None,
        (Some(How::Humble | How::Avenge), Plea::Justice(x, _)) => settled(x).then_some(true),
        (None, Plea::Life(_) | Plea::Rain(_) | Plea::Justice(..)) => Some(false),
        _ => Some(true),
    };
    if let Some(good) = good {
        for (id, trouble) in waiting(world, p) {
            steps.entry(id).or_default().push(good.then(|| pantheon::thanks_for(trouble)));
        }
    }
    let later = sum(&steps) - now;
    if how.is_none() { (0.0, later - gone) } else { (now - gone, later) }
}

/// What an answer does, in numbers where there are any.
fn does(world: &World, p: &Petition, how: How) -> String {
    let who = world.sim(p.who);
    let their = if who.is_female() { "her" } else { "his" };
    let what = match (how, p.plea) {
        (How::Answer, Plea::Life(x)) => format!("{} lives", person(x)),
        (How::Console, Plea::Life(x)) => format!("{} still dies", person(x)),
        (How::Trade, Plea::Life(x)) => format!("{} lives, {} dies", person(x), person(p.who)),
        (How::Answer, Plea::Health(_)) => "changes nothing else".into(),
        (How::Answer, Plea::Food(_)) => format!("{FED:.0} month of food for each of {}", hungry(world, p.who).len()),
        (How::Answer, Plea::Birth(risk)) => format!("her risk of dying {:.0}% → 0%", 100.0 * risk),
        (How::Answer, Plea::Rain(_)) => "the drought ends".into(),
        (_, Plea::Rain(_)) => "12 more months of patience".into(),
        (How::Answer, Plea::Justice(..)) => {
            let worst = who.grudges.iter().fold(0.0f32, |m, g| m.max(g.weight));
            format!("{their} worst grudge {:.0}% → {:.0}%", 100.0 * worst, 100.0 * worst.min(EASED))
        }
        (How::Humble, Plea::Justice(x, _)) => {
            let had = world.sim(x).prestige;
            format!("{} is laid up {LAID_LOW} months, standing {had:.1} → {:.1}", person(x), HUMBLED * had)
        }
        (How::Avenge, Plea::Justice(x, _)) => format!("{} dies", person(x)),
        (How::Answer, Plea::Hunt(c)) => format!("herds {:.0}% → 100%", 100.0 * world.land.wild.as_ref().expect("hunting ground").stock[c][wild::BIG]),
        (_, Plea::Hunt(_)) => {
            let skill = who.skills[skills::HUNTING];
            format!("{their} hunting {:.0}% → {:.0}%", 100.0 * skill, 100.0 * taught(skill))
        }
        (How::Answer, Plea::Love(_)) => "she no longer minds his looks, for 12 months".into(),
        (_, Plea::Love(_)) => "he won't ask her again for 12 months".into(),
        (How::Answer, Plea::Child(_)) => "chance of conceiving ×2 for 12 months".into(),
        (_, Plea::Child(_)) => format!("{FED:.0} month of food for each of 2"),
        (How::Answer, Plea::Seat(_)) => format!("{their} standing {:.1} → {:.1}", who.prestige, who.prestige + HONOUR),
        (_, Plea::Seat(x)) => format!("the chief's standing {:.1} → {:.1}", world.sim(x).prestige, world.sim(x).prestige + HONOUR),
        _ => String::new(),
    };
    let g = world.godhood.as_ref().expect("on");
    match wonder_of(world, p, how) {
        Some(role) if g.contest.is_some_and(|c| c.role == role) => format!("{what}, +{:.0} in the contest", renown(g)),
        _ => what,
    }
}

/// In what line an answer is a wonder.
fn wonder_of(world: &World, p: &Petition, how: How) -> Option<Role> {
    match (how, p.plea) {
        (How::Console | How::Instead, _) => None,
        (_, Plea::Life(_)) => Some(Role::Healing),
        (_, Plea::Food(_)) => Some(if world.sim(p.who).fields.is_empty() { Role::Wild } else { Role::Grain }),
        (_, Plea::Birth(_)) => Some(Role::Love),
        (_, Plea::Rain(_)) => Some(Role::Storm),
        (_, Plea::Justice(..)) => Some(Role::Sun),
        _ => None,
    }
}

fn alternative(plea: Plea) -> Option<(&'static str, f32)> {
    match plea {
        Plea::Hunt(_) => Some(("Teach the hunter", SKILL)),
        Plea::Love(_) => Some(("Turn his thoughts elsewhere for a year", FORGET)),
        Plea::Child(_) => Some(("Fill the larder instead", STORES)),
        Plea::Seat(_) => Some(("Give the glory to the chief instead", LOYALTY)),
        _ => None,
    }
}

/// What the page needs to know, or nothing where nobody plays a god.
pub(crate) fn shown(world: &World) -> String {
    let Some(g) = &world.godhood else { return String::new() };
    let names = crate::petitioner::Names::of(world, g.petitions.iter().take(SHOWN).map(|p| (p.who, p.plea)));
    let named = |s: &str| text(&names.told(s, world.month, None));
    // Without a minus before nothing.
    let points = |x: f32| format!("{:.1}", (10.0 * POINTS * x).round() / 10.0 + 0.0);
    let petitions = list(g.petitions.iter().take(SHOWN), |p| {
        let s = world.sim(p.who);
        let (asks, knows) = put(world, p);
        let theirs = |s: &str| text(&names.told(s, world.month, Some(p.who)));
        let mut acts = vec![match p.plea {
            Plea::Hunt(_) => (How::Answer, "Bring back the herds", GAME),
            Plea::Love(_) => (How::Answer, "Give him charm for a year", CHARM),
            Plea::Child(_) => (How::Answer, "Double her chances for a year", CHILD),
            Plea::Seat(_) => (How::Answer, "Raise the rival's standing", FAME),
            Plea::Life(_) => (How::Answer, "Save them", SAVE),
            Plea::Health(_) => (How::Answer, "Take the credit", CREDIT),
            Plea::Food(_) => (How::Answer, if s.fields.is_empty() { "Send them game" } else { "Fill their stores" }, FEED),
            Plea::Birth(_) => (How::Answer, "Watch over the birth", SAFE_BIRTH),
            Plea::Rain(_) => (How::Answer, "Send rain", RAIN),
            Plea::Justice(..) => (How::Answer, "Ease their heart", EASE),
        }];
        match p.plea {
            Plea::Life(id) if id != p.who => acts.extend([(How::Console, "Send a dream", CONSOLE), (How::Trade, "A life for a life", TRADE)]),
            Plea::Rain(_) => acts.push((How::Console, "Bid them wait", CONSOLE)),
            Plea::Justice(..) => acts.extend([(How::Humble, "Lay them low", HUMBLE), (How::Avenge, "Strike them down", AVENGE)]),
            _ => {}
        }
        if let Some((label, price)) = alternative(p.plea) {
            acts.push((How::Instead, label, price));
        }
        let before = g.watched.iter().find(|w| w.id == p.who).map(|w| text(&format!("You have helped {} before, in year {}.", if s.is_female() { "her" } else { "him" }, w.month / 12 + 1)));
        format!(
            "{{\"who\":{},\"name\":{},\"is\":{},\"tribe\":{},\"cell\":{},\"asks\":{},\"knows\":{},\"before\":{},\"share\":{:.2},\"acts\":{},\"no\":{},\"life\":{}}}",
            p.who,
            named(&person(p.who)),
            named(&station(world, s)),
            s.tribe,
            s.camp as i64,
            theirs(&asks),
            theirs(&knows),
            or_null(before),
            pantheon::share(s, g.god),
            list(acts, |(how, label, cost)| {
                let (now, later) = brings(world, p, Some(how));
                format!("[{},{},{cost},{},{},{}]", text(&format!("{} {}", how.key(), p.who)), text(label), points(now), points(later), theirs(&does(world, p, how)))
            }),
            points(brings(world, p, None).1),
            crate::petitioner::shown(&names, p.who, p.plea)
        )
    });
    let more = g.petitions.len().saturating_sub(SHOWN);
    // Peoples that know the god, as `[tribe, its share in their devotion, whether the signs are good there or null, months left of them, what a year of plenty would bring in devotion]`.
    let known = list(world.tribes.iter().filter(|t| t.outcast.is_none() && hears(world, t.id).is_ok()), |t| {
        let sign = g.signs.get(&t.id);
        let plenty: f32 = t.members.iter().filter(|&&m| pantheon::share(world.sim(m), g.god) > 0.0).map(|&m| pantheon::would_give(world, m, g.god, &[Some(GRATEFUL)])).sum();
        format!("[{},{:.3},{},{},{}]", t.id, pantheon::held(t, g.god), or_null(sign.map(|s| s.0)), sign.map_or(0, |s| s.1.saturating_sub(world.month)), points(plenty))
    });
    let office = roles::office(world, g.god);
    let own: Vec<Role> = office.into_iter().flat_map(|o| std::iter::once(o.main).chain(o.second)).chain(g.won.iter().map(|w| w.0)).fold(Vec::new(), |mut l, r| {
        if !l.contains(&r) {
            l.push(r);
        }
        l
    });
    // What it could contend for, as `[word, what it is, whose it is or null, their devotion, how much it takes]`.
    let open = list(Role::ALL.into_iter().filter(|&r| roles::on(world) && !has(world, r)), |r| {
        let rival = rival(world, r);
        format!("[{},{},{},{:.1},{:.1}]", text(r.key()), text(r.name()), or_null(rival.map(|x| text(&name(world, x.0)))), POINTS * rival.map_or(0.0, |x| x.1), POINTS * enough(world, r))
    });
    let contest = g.contest.map(|c| format!("[{},{},{:.0},{:.0},{}]", text(c.role.name()), text(&name(world, c.rival)), c.thanks[0], c.thanks[1], c.until.saturating_sub(world.month)));
    format!(
        ",\"godhood\":{{\"id\":{},\"name\":{},\"since\":{},\"power\":{:.1},\"most_power\":{MOST},\"gain\":{:.2},\"devotion\":{:.1},\"grown\":{},\"over\":{},\"followers\":{},\"most\":{:.1},\"small\":{},\"more\":{more},\"calls\":{},\"answered\":{},\"unheard\":{},\"forgotten\":{},\"sign_cost\":{SIGN},\"bless_cost\":{BLESS},\"aspects\":{},\"open\":{open},\"contest\":{},\"challenge_cost\":{CHALLENGE},\"petitions\":{petitions},\"overheard\":{},\"known\":{known},\"tidings\":{}}}",
        g.god,
        text(&name(world, g.god)),
        g.since,
        g.power,
        gain(g.devotion),
        POINTS * g.devotion,
        points(g.devotion - g.year.first().copied().unwrap_or(g.devotion)),
        g.year.len().saturating_sub(1),
        g.followers,
        POINTS * g.most,
        g.small,
        g.calls,
        g.answered,
        g.unheard,
        or_null(g.forgotten),
        list(own, |r| text(r.name())),
        or_null(contest),
        list(&g.overheard, |&(who, t)| named(&little(who, t))),
        list(g.tidings.iter().rev().take(40), |t| format!("[{},{},{}]", t.month, t.good, text(&names.told(&t.text, t.month, None))))
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::god::{Command, ordain, read};
    use crate::roles::Role;
    use crate::world::Config;

    fn small() -> Config {
        Config { capacity: 75.0, grid: 6, across_km: 32.0, founding_tribes: 2, farming_tribes: 2, years: 60, ..Config::default() }
    }

    /// A world where someone plays a god that people turn to for this.
    fn played(seed: u64, role: Role) -> World {
        let mut w = World::new(small(), seed);
        w.step();
        begin_as(&mut w, role);
        w
    }

    fn begin_as(w: &mut World, role: Role) {
        let held = |god: u32| w.population().filter(|s| s.is_adult()).map(|s| pantheon::share(s, god)).sum::<f32>();
        let all = (1..=w.faiths.len() as u32).filter(|&g| roles::office(w, g).is_some_and(|o| o.main == role) && held(g) > 0.0);
        let god = all.max_by(|&a, &b| held(a).total_cmp(&held(b))).unwrap_or(w.sim(w.tribes[0].members[0]).faith);
        play(w, god).unwrap();
    }

    fn now(w: &mut World, act: Act) -> Option<String> {
        let month = w.month;
        ordain(w, &[Command { month, act }]);
        god::between(w);
        w.god.deeds.last().unwrap().refused.clone()
    }

    /// The same world, if `played(3, role)` came to it with nothing done in it.
    fn twin(w: &World, role: Role) -> World {
        let mut twin = played(3, role);
        while twin.month < w.month {
            twin.step();
        }
        twin
    }

    /// Run until someone asks for something of a kind.
    fn until(w: &mut World, asks: impl Fn(Plea) -> bool) -> Petition {
        for _ in 0..1200 {
            w.step();
            if let Some(&p) = w.godhood.as_ref().unwrap().petitions.iter().find(|p| asks(p.plea)) {
                return p;
            }
        }
        panic!("nobody ever asked");
    }

    /// Follow an actual petition through both answers, each in its own copy of the world.
    fn both(kind: Small, god: u32, check: impl Fn(&World, &mut World, Petition, bool)) {
        let asking = || {
            let cfg = if kind == Small::Seat { Config::default() } else { Config { grid: 12, across_km: 64.0, capacity: 300.0, founding_tribes: 2, ..Config::default() } };
            let mut w = World::new(cfg, 1);
            w.step();
            play(&mut w, god).unwrap();
            let p = until(&mut w, |plea| plea.small() == Some(kind));
            (w, p)
        };
        let (original, _) = asking();
        for instead in [false, true] {
            let (mut w, p) = asking();
            let before = player(&w).unwrap().power;
            let (act, price) = if instead { (Act::Instead(p.who), alternative(p.plea).unwrap().1) } else { (Act::Answer(p.who), cost(p.plea)) };
            assert_eq!(now(&mut w, act), None);
            assert_eq!(player(&w).unwrap().power, before - price);
            assert!(player(&w).unwrap().wish.is_none());
            assert!(player(&w).unwrap().recent.contains_key(&(p.who, kind)));
            check(&original, &mut w, p, instead);
        }
    }

    #[test]
    fn the_hunter_or_the_whole_camp() {
        both(Small::Hunt, 1, |old, w, p, instead| {
            let Plea::Hunt(c) = p.plea else { unreachable!() };
            assert!(player(w).unwrap().hunters.contains(&p.who));
            assert_eq!(w.land.wild.as_ref().unwrap().stock[c][wild::BIG] == 1.0, !instead);
            if instead {
                assert!(w.sim(p.who).skills[skills::HUNTING] > old.sim(p.who).skills[skills::HUNTING]);
            }
        });
    }

    #[test]
    fn a_suitor_has_another_chance_or_looks_elsewhere() {
        both(Small::Love, 3, |_, w, p, instead| {
            let Plea::Love(other) = p.plea else { unreachable!() };
            assert!(crate::vice::of_age(w.sim(p.who)) && crate::vice::of_age(w.sim(other)));
            assert!(!crate::life::accepts(w.sim(other), w.sim(p.who)));
            assert_eq!(turned_away(w, p.who, other), instead);
            assert_eq!(court(w, p.who, other), !instead);
            assert_ne!(w.sim(other).partner, Some(p.who));
            w.month += 12;
            dawn(w);
            assert!(!turned_away(w, p.who, other) && !court(w, p.who, other));
        });
    }

    #[test]
    fn a_child_or_food_for_two() {
        both(Small::Child, 2, |old, w, p, instead| {
            let Plea::Child(man) = p.plea else { unreachable!() };
            let mother = w.sim(p.who);
            assert_eq!(mother.partner, Some(man));
            assert!(crate::vice::of_age(mother) && crate::vice::of_age(w.sim(man)));
            assert!(mother.children.is_empty() && w.sim(man).children.is_empty() && mother.carrying.is_none());
            assert_eq!(conception(w, p.who, man, 0.1), if instead { 0.1 } else { 0.2 });
            assert_eq!(conception(w, p.who, man, 0.0), 0.0);
            if instead {
                for id in [p.who, man] {
                    let owner = crate::household::owner(w, id);
                    assert!(w.sim(owner).store > old.sim(owner).store);
                }
            }
            w.month += 12;
            dawn(w);
            assert_eq!(conception(w, p.who, man, 0.1), 0.1);
        });
    }

    #[test]
    fn the_chief_keeps_the_seat() {
        both(Small::Seat, 3, |old, w, p, instead| {
            let Plea::Seat(chief) = p.plea else { unreachable!() };
            assert!(w.tribes.iter().any(|t| t.chief == Some(chief)));
            assert!(w.sim(p.who).t(Trait::Ambition) >= 70.0);
            let raised = if instead { chief } else { p.who };
            assert_eq!(w.sim(raised).prestige, old.sim(raised).prestige + 3.0);
        });
    }

    #[test]
    fn a_small_request_can_wait_two_years() {
        let mut w = played(3, Role::Healing);
        let p = until(&mut w, |plea| matches!(plea, Plea::Hunt(_)));
        let g = w.godhood.as_mut().unwrap();
        g.called = 0;
        g.heard.clear();
        w.month = w.month.max(4);
        call(&mut w);
        assert!(player(&w).unwrap().calls);
        assert_eq!(petition(&w, p.who).unwrap(), p);
        assert!(!matches!(wish(&w), Some(Petition { plea: Plea::Hunt(_), .. })));
        w.month += 23;
        dawn(&mut w);
        assert!(player(&w).unwrap().recent.contains_key(&(p.who, Small::Hunt)));
        w.month += 1;
        dawn(&mut w);
        assert!(!player(&w).unwrap().recent.contains_key(&(p.who, Small::Hunt)));
    }

    #[test]
    fn one_child_one_prayer() {
        for fatal in [false, true] {
            let mut w = played(3, Role::Healing);
            let mut family = None;
            for _ in 0..120 {
                w.step();
                family = w.population().find_map(|s| {
                    let (a, b) = (s.mother?, s.father?);
                    (s.alive && !s.is_adult() && w.sim(a).alive && w.sim(b).alive).then_some((s.id, a, b))
                });
                if family.is_some() { break; }
            }
            let (child, a, b) = family.unwrap();
            let god = player(&w).unwrap().god;
            for s in w.sims.iter_mut() {
                s.vow = None;
                s.starvation = 0.0;
            }
            w.godhood.as_mut().unwrap().wish = None;
            for id in [a, b] {
                w.sim_mut(id).vow = Some(pantheon::Vow { god, since: w.month, trouble: Trouble::Ill(child) });
            }
            if fatal {
                lies_dying(&mut w, child, DeathCause::Sickness, None);
            }
            look(&mut w);
            let petitions = &player(&w).unwrap().petitions;
            assert_eq!(petitions.len(), 1);
            let p = petitions[0];
            assert_eq!(p.plea, if fatal { Plea::Life(child) } else { Plea::Health(child) });
            assert_eq!(now(&mut w, Act::Answer(p.who)), None);
            assert!(player(&w).unwrap().petitions.is_empty());
        }
    }

    #[test]
    fn whoever_is_saved_lives_and_whoever_is_not_dies() {
        let mut w = played(3, Role::Healing);
        let p = until(&mut w, |p| matches!(p, Plea::Life(_)));
        let Plea::Life(id) = p.plea else { unreachable!() };
        let mut left = twin(&w, Role::Healing);
        left.step();
        assert!(!left.sim(id).alive, "nobody did anything");
        assert!(left.godhood.as_ref().unwrap().tidings.iter().any(|t| t.good < 0));
        w.godhood.as_mut().unwrap().power = 50.0;
        assert_eq!(now(&mut w, Act::Answer(p.who)), None);
        assert_eq!(w.godhood.as_ref().unwrap().power, 50.0 - SAVE);
        assert!(!dying(&w, id) && w.sim(id).alive);
        assert!(now(&mut w, Act::Answer(p.who)).is_some(), "once is enough");
    }

    #[test]
    fn an_answer_brings_what_it_says() {
        let mut met = BTreeSet::new();
        for role in [Role::Healing, Role::Sun, Role::Love, Role::Wild] {
            let mut w = World::new(small(), 3);
            begin_as(&mut w, role);
            for _ in 0..240 {
                w.step();
                let Some(&p) = player(&w).unwrap().petitions.first() else { continue };
                let (how, act) = match p.plea {
                    Plea::Life(x) if x != p.who && !met.contains("trade") => (How::Trade, Act::Trade(p.who)),
                    Plea::Life(x) if x != p.who && !met.contains("console") => (How::Console, Act::Console(p.who)),
                    Plea::Justice(..) if !met.contains("humble") => (How::Humble, Act::Humble(p.who)),
                    Plea::Justice(..) if !met.contains("avenge") => (How::Avenge, Act::Avenge(p.who)),
                    plea if alternative(plea).is_some() && !met.contains("instead") => (How::Instead, Act::Instead(p.who)),
                    _ => (How::Answer, Act::Answer(p.who)),
                };
                count(&mut w);
                w.godhood.as_mut().unwrap().power = MOST;
                let (before, (said, _)) = (player(&w).unwrap().devotion, brings(&w, &p, Some(how)));
                assert!(!does(&w, &p, how).is_empty(), "{p:?}");
                assert_eq!(now(&mut w, act), None);
                let got = player(&w).unwrap().devotion - before;
                assert!((got - said).abs() < 1e-2, "{how:?} {p:?}: {got} and not {said}");
                met.insert(how.key());
            }
        }
        assert_eq!(met.len(), 6, "{met:?}");
    }

    #[test]
    fn a_god_without_power_does_nothing() {
        let mut w = played(3, Role::Healing);
        let p = until(&mut w, |p| matches!(p, Plea::Life(_)));
        w.godhood.as_mut().unwrap().power = 1.0;
        assert!(now(&mut w, Act::Answer(p.who)).unwrap().contains("power"));
        assert_eq!(w.godhood.as_ref().unwrap().power, 1.0);
    }

    #[test]
    fn a_wrong_is_eased_or_avenged() {
        let mut w = played(3, Role::Sun);
        let p = until(&mut w, |p| matches!(p, Plea::Justice(..)));
        let Plea::Justice(against, _) = p.plea else { unreachable!() };
        w.godhood.as_mut().unwrap().power = 50.0;
        let mut eased = twin(&w, Role::Sun);
        assert_eq!(now(&mut eased, Act::Answer(p.who)), None);
        assert!(eased.sim(against).alive && roles::righted(eased.sim(p.who)));
        assert_eq!(now(&mut w, Act::Avenge(p.who)), None);
        assert_eq!(w.sim(against).death, Some(DeathCause::Struck));
    }

    #[test]
    fn a_prayer_can_be_answered_in_more_ways_than_one() {
        let mut w = played(3, Role::Healing);
        let p = until(&mut w, |p| matches!(p, Plea::Life(_)));
        let mut p = p;
        // One that is for somebody else.
        while matches!(p.plea, Plea::Life(id) if id == p.who) {
            w.step();
            p = until(&mut w, |p| matches!(p, Plea::Life(_)));
        }
        let Plea::Life(child) = p.plea else { unreachable!() };
        w.godhood.as_mut().unwrap().power = 50.0;
        let mut dream = twin(&w, Role::Healing);
        assert_eq!(now(&mut dream, Act::Console(p.who)), None);
        assert!(dream.sim(p.who).vow.is_none() && dying(&dream, child));
        assert_eq!(now(&mut w, Act::Trade(p.who)), None);
        assert!(w.sim(child).alive && !w.sim(p.who).alive);
    }

    #[test]
    fn a_contest_goes_to_whoever_is_thanked_more() {
        for (wins, thanks) in [(true, [9.0e4, 0.0]), (false, [0.0, 9.0e4])] {
            let mut w = played(3, Role::Healing);
            w.godhood.as_mut().unwrap().power = 90.0;
            assert!(now(&mut w, Act::Challenge(Role::Healing)).is_some(), "it has that");
            w.godhood.as_mut().unwrap().devotion = 0.0;
            assert!(now(&mut w, Act::Challenge(Role::Storm)).unwrap().contains("devotion"));
            w.godhood.as_mut().unwrap().devotion = 500.0;
            assert!(rival(&w, Role::Storm).is_some());
            assert_eq!(now(&mut w, Act::Challenge(Role::Storm)), None);
            let c = w.godhood.as_ref().unwrap().contest.expect("a rival");
            assert_eq!(roles::fit(&w, w.godhood.as_ref().unwrap().god, Role::Storm), 1.0);
            w.godhood.as_mut().unwrap().contest = Some(Contest { thanks, until: w.month, ..c });
            w.step();
            let g = w.godhood.as_ref().unwrap();
            assert_eq!((g.contest, g.won.len()), (None, wins as usize));
            assert_eq!(roles::fit(&w, c.rival, Role::Storm) < 1.0, wins);
            assert_eq!(g.power < 5.0, !wins);
        }
    }

    #[test]
    fn signs_say_what_the_god_wants() {
        let mut w = played(3, Role::Healing);
        let tribe = w.tribes[0].id;
        let mut bad = twin(&w, Role::Healing);
        assert_eq!(now(&mut w, Act::Sign { tribe, good: true }), None);
        assert_eq!(now(&mut bad, Act::Sign { tribe, good: false }), None);
        assert_eq!((sign(&w, tribe), sign(&bad, tribe), sign(&w, tribe + 1)), (Some(true), Some(false), None));
        for _ in 0..=SIGN_LASTS {
            w.step();
        }
        assert_eq!(sign(&w, tribe), None);
    }

    #[test]
    fn rain_ends_a_drought() {
        let mut w = played(3, Role::Healing);
        let c = w.tribes[0].cells[0];
        let until = w.month + 120;
        w.skies.droughts.push(disasters::Drought { centre: c, radius: 12.0, depth: 0.7, since: w.month, until, year: 1.0, caught: Vec::new() });
        assert!(disasters::parched(&w, &w.tribes[0]));
        let before = w.land.weather[c];
        disasters::break_over(&mut w, 0);
        assert!(!disasters::parched(&w, &w.tribes[0]) && w.land.weather[c] > before);
    }

    /// A game is its commands: run again from them, it is the same world.
    #[test]
    fn a_game_can_be_run_again() {
        let mut w = World::new(small(), 3);
        w.step();
        let god = w.population().next().unwrap().faith;
        assert_eq!(now(&mut w, Act::Play(god)), None);
        for _ in 0..360 {
            w.step();
            let g = w.godhood.as_ref().unwrap();
            if let (true, Some(p)) = (g.calls, g.petitions.first().copied()) {
                let act = if alternative(p.plea).is_some() { Act::Instead(p.who) } else { Act::Answer(p.who) };
                now(&mut w, act);
            }
        }
        assert!(w.godhood.as_ref().unwrap().answered > 0);
        let text: String = w.god.commands().iter().map(|c| format!("{c}\n")).collect();
        assert!(text.contains("instead "));
        let mut again = World::new(small(), 3);
        ordain(&mut again, &read(&text).unwrap());
        // What was done last is done before the next month there.
        w.step();
        while again.month < w.month {
            again.step();
        }
        assert_eq!((again.fingerprint(), &again.godhood), (w.fingerprint(), &w.godhood));
    }

    #[test]
    fn a_god_can_be_laid_down() {
        let mut w = played(3, Role::Healing);
        assert_eq!(now(&mut w, Act::Play(0)), None);
        assert!(w.godhood.is_none() && shown(&w).is_empty());
        w.step();
    }

    /// Few people live in a young world of foragers, and hardly anything grave happens there. The god hears of smaller things.
    #[test]
    fn a_god_of_few_is_not_left_alone_for_years() {
        for role in [Role::Healing, Role::Storm] {
            let mut w = World::new(Config { grid: 12, across_km: 64.0, capacity: 300.0, founding_tribes: 2, ..Config::default() }, 1);
            w.step();
            begin_as(&mut w, role);
            let mut calls = 0;
            for _ in 0..240 {
                w.step();
                calls += w.godhood.as_ref().unwrap().calls as u32;
            }
            assert!(calls >= 7, "{role:?}: {calls} in 20 years");
        }
    }
}
