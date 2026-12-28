//! Who is praying: a short life of whoever asks something of the god one plays, and of
//! whoever else the prayer is about, so that a choice is about somebody.
//!
//! All of it is read off the world as it stands: nothing is made up, nobody is said to feel
//! anything, and what is empty is left out. A line or two of what is most telling of them is
//! always shown, and the rest under **Their life**. It only reads, draws no random number and
//! is asked for no more than the prayers the god is shown.

use crate::bondage::Kind;
use crate::chronicle::{list, text};
use crate::epithets::Epithet;
use crate::genes::Trait;
use crate::godhood::Plea;
use crate::live::told_as;
use crate::sim::{DeathCause, Sim, SimId, ages};
use crate::specialists::Role;
use crate::violence::{Cause, Grudge};
use crate::world::{World, people, person};
use std::collections::BTreeMap;
use crate::{crews, epithets, guilds, herds, levant, marriage, pantheon, roles, statecraft, warbands};

/// How hungry someone is said to be, and how many months since a death or a deed it is still news.
const HUNGRY: f32 = 0.2;
const LATELY: u32 = 24;
/// How grave a grudge must be to be told.
const GRAVE: f32 = 0.3;
/// How far from the middle a trait must be to be spoken of, and how many are.
const MARKED: f32 = 22.0;
const TRAITS: usize = 3;
/// How many entries of the chronicle are told, for whoever prays and for the other.
const DEEDS: usize = 4;
const FEWER: usize = 2;

/// Someone's life as the god is told it, with every name filled in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Life {
    /// One or two sentences of what is most telling.
    pub line: String,
    /// The rest, each under a heading, as sentences.
    pub rows: Vec<(&'static str, Vec<String>)>,
}

/// Who goes by the same name as somebody else, so that the god can tell them apart. Their people do by whose child they are.
pub(crate) struct Names<'a> {
    world: &'a World,
    alive: BTreeMap<(u32, &'a str), Vec<SimId>>,
    /// Those the prayers are about, who are told apart whatever peoples they are of.
    asked: Vec<SimId>,
}

impl<'a> Names<'a> {
    pub(crate) fn of(world: &'a World, prayers: impl Iterator<Item = (SimId, Plea)>) -> Self {
        let mut alive: BTreeMap<_, Vec<SimId>> = BTreeMap::new();
        for s in world.population().filter(|s| s.alive && s.is_born()) {
            alive.entry((s.tribe, s.name.as_str())).or_default().push(s.id);
        }
        Names { world, alive, asked: prayers.flat_map(|(who, plea)| [Some(who), other(who, plea)]).flatten().collect() }
    }

    /// Fill in the names a text leaves open, as `live::told` does. Where it is about `subject`, their children need no telling whose they are.
    pub(crate) fn told(&self, s: &str, month: u32, subject: Option<SimId>) -> String {
        told_as(self.world, s, |id| {
            let called = epithets::called(self.world, id, month);
            match self.apart(id, subject) {
                Some(by) if called == self.world.sim(id).name => format!("{called} ({by})"),
                _ => called,
            }
        })
    }

    /// What tells someone from the others of their name, if there are any.
    fn apart(&self, id: SimId, subject: Option<SimId>) -> Option<String> {
        let world = self.world;
        let s = world.sim(id);
        if subject == Some(id) {
            return None;
        }
        let of = |s: &Sim| subject.is_some() && (s.mother == subject || s.father == subject);
        let mut same: Vec<&Sim> = self.alive.get(&(s.tribe, s.name.as_str())).into_iter().flatten().chain(&self.asked).map(|&x| world.sim(x)).collect();
        same.retain(|x| x.id != id && x.name == s.name && epithets::called(world, x.id, world.month) == x.name && (!of(s) || of(x)));
        if same.is_empty() {
            return None;
        }
        let child = if s.is_female() { "daughter" } else { "son" };
        let named = |p: Option<SimId>| p.map(|p| world.sim(p).name.as_str());
        for parent in [|s: &Sim| s.mother, |s: &Sim| s.father] {
            if let Some(name) = named(parent(s)).filter(|_| parent(s) != subject) && same.iter().all(|x| named(parent(x)) != Some(name)) {
                return Some(format!("{name}'s {child}"));
            }
        }
        if let Some(name) = named(s.partner).filter(|_| s.partner != subject) && same.iter().all(|x| named(x.partner) != Some(name)) {
            return Some(format!("{name}'s {}", if s.is_female() { "wife" } else { "husband" }));
        }
        // The first people of a land have no parents there, and many are of an age.
        let born = |s: &Sim| if s.alive { world.month } else { s.died } as i64 - s.age as i64;
        Some(match () {
            _ if same.iter().all(|x| born(x) > born(s)) => "the elder".into(),
            _ if same.iter().all(|x| born(x) < born(s)) => "the younger".into(),
            _ => {
                same.sort_by_key(|x| x.id);
                same.dedup_by_key(|x| x.id);
                let before = same.iter().filter(|x| (born(x), x.id) < (born(s), id)).count();
                const NTH: [&str; 6] = ["first", "second", "third", "fourth", "fifth", "sixth"];
                NTH.get(before).map_or_else(|| format!("number {}", before + 1), |n| format!("the {n}"))
            }
        })
    }
}

/// Whom else a prayer is about.
fn other(who: SimId, plea: Plea) -> Option<SimId> {
    match plea {
        Plea::Life(id) | Plea::Health(id) => Some(id).filter(|&id| id != who),
        Plea::Justice(against, _) => Some(against),
        Plea::Love(id) | Plea::Child(id) | Plea::Seat(id) => Some(id),
        Plea::Food(_) | Plea::Birth(_) | Plea::Rain(_) | Plea::Hunt(_) => None,
    }
}

/// For the page: the life of whoever prays, as `[line, [[heading, [sentence]]]]`, and then that
/// of the other one the prayer is about, or null.
pub(crate) fn shown(names: &Names, who: SimId, plea: Plea) -> String {
    let other = other(who, plea);
    // Only a prayer for justice says what they have against each other.
    let wronged = other.filter(|_| matches!(plea, Plea::Justice(..)));
    let told = |l: Life| format!("[{},{}]", text(&l.line), list(l.rows, |(head, rows)| format!("[{},{}]", text(head), list(rows, |r| text(&r)))));
    let theirs = other.map(|o| told(life(names, o, Some(who), false)));
    format!("[{},{}]", told(life(names, who, wronged, true)), theirs.unwrap_or_else(|| "null".into()))
}

/// The words for someone's sex.
struct Words {
    she: &'static str,
    her: &'static str,
}

fn words(s: &Sim) -> Words {
    if s.is_female() { Words { she: "She", her: "her" } } else { Words { she: "He", her: "his" } }
}

/// Years since birth, at death for the dead.
fn years(s: &Sim) -> u32 {
    s.age.saturating_sub(ages::BIRTH) / 12
}

fn count(n: usize) -> String {
    const SMALL: [&str; 11] = ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];
    SMALL.get(n).map_or_else(|| n.to_string(), |s| s.to_string())
}

fn some(n: usize, one: &str, many: &str) -> String {
    format!("{} {}", count(n), if n == 1 { one } else { many })
}

fn times(n: usize) -> String {
    match n {
        1 => "once".into(),
        2 => "twice".into(),
        n => format!("{} times", count(n)),
    }
}

fn joined(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

/// When something happened, in words.
fn when(world: &World, month: u32) -> String {
    match world.month.saturating_sub(month) {
        0..12 => "this past year".into(),
        12..LATELY => "a year ago".into(),
        _ => format!("in year {}", month / 12 + 1),
    }
}

/// How old the dead were, to follow how they ended.
fn aged(s: &Sim) -> String {
    match years(s) {
        0 => "as a baby".into(),
        n => format!("at {n}"),
    }
}

/// How someone ended, to follow their name.
pub(crate) fn ended(cause: Option<DeathCause>) -> &'static str {
    match cause.unwrap_or(DeathCause::OldAge) {
        DeathCause::Starvation | DeathCause::ChildhoodStarvation => "starved",
        DeathCause::OldAge => "died of old age",
        DeathCause::Challenge => "was killed in a fight over who leads",
        DeathCause::Childbirth => "died in childbirth",
        DeathCause::Raid => "fell in battle",
        DeathCause::Massacre => "was massacred",
        DeathCause::Punishment => "was put to death",
        DeathCause::Violence => "was killed over a grudge",
        DeathCause::Sickness => "died of a sickness",
        DeathCause::Epidemic => "died in an epidemic",
        DeathCause::PoorFood => "died of poor food",
        DeathCause::MineAccident => "was killed in a mine collapse",
        DeathCause::Murder => "was murdered",
        DeathCause::Disaster => "was killed in a disaster",
        DeathCause::Drowned => "drowned at sea",
        DeathCause::Departed => "sailed over the horizon",
        DeathCause::Struck => "was struck down by a god",
        DeathCause::Exposed => "was not raised",
        DeathCause::Sacrificed => "was killed to follow a ruler into death",
        DeathCause::Witch => "was killed as a witch",
        DeathCause::MotherDied => "died unborn",
    }
}

/// What earned someone a name.
fn earned(e: Epithet) -> &'static str {
    match e {
        Epithet::Old => "living to a great age",
        Epithet::Quiet => "a long rule without war or bloodshed",
        Epithet::Wary => "lasting in a seat whose last holder died by violence",
        Epithet::Rich => "heaped-up wealth",
        Epithet::Smith => "all they have made at the forge",
        Epithet::Grasping => "a greedy rule",
        Epithet::Godless => "ruling believers without believing",
        Epithet::Outlaw => "being found guilty again and again",
        Epithet::Wise => "a long and clever rule",
        Epithet::Good => "an open-handed rule that put nobody to death",
        Epithet::Just => "ruling without favouring kin",
        Epithet::Pious => "keeping faith, and a shrine to show for it",
        Epithet::Blessed => "a rule and a houseful of children",
        Epithet::Accursed => "the many who died under their rule",
        Epithet::Builder => "what they had built",
        Epithet::Lawgiver => "the laws they gave",
        Epithet::Founder => "being first to lead a new people",
        Epithet::Victorious => "winning battle after battle",
        Epithet::Hammer => "much killing in war",
        Epithet::RaidersBane => "beating back those who came raiding",
        Epithet::Unkillable => "coming through battle after battle alive",
        Epithet::Cruel => "putting many to death",
        Epithet::Black => "murder upon murder",
        Epithet::Usurper => "taking a seat that custom gave to another",
        Epithet::Tyrant => "putting people to death by the score",
        Epithet::Conqueror => "taking another people whole",
        Epithet::Regicide => "killing a chief",
        Epithet::Kinslayer => "killing their own kin",
        Epithet::Great => "a long rule full of victories",
        Epithet::Fox => "beating bigger hosts",
    }
}

/// What a grudge is over, to follow "against somebody".
pub(crate) fn over(g: &Grudge) -> String {
    match g.cause {
        Cause::Robbed => "for a theft".into(),
        Cause::Rustled => "for driving off animals".into(),
        Cause::Judged => "for an unjust judgement".into(),
        Cause::Beaten => "for a beating".into(),
        Cause::Refused(_) => "for what came of not paying for protection".into(),
        Cause::Killed(x) => format!("for killing {}", person(x)),
        Cause::Attempt => "for an attempt at murder".into(),
        Cause::Carried(x) => format!("for carrying off {}", person(x)),
        Cause::Cheated => "over a game".into(),
        Cause::Unpaid => "over a debt".into(),
        Cause::Usury => "over the price of a loan".into(),
        Cause::Hoarded => "for keeping grain back while others starved".into(),
        Cause::Betrayed => "for taking up with someone else".into(),
        Cause::Affair => "for coming between husband and wife".into(),
        Cause::Eclipsed => "for feasting so as to outshine them".into(),
        Cause::Dispossessed => "for turning them off their land".into(),
        Cause::Dismissed => "for taking away their command".into(),
        Cause::Bewitched => "for witchcraft".into(),
        Cause::PassedOver => "over a place at court".into(),
        Cause::PutOut => "for putting them out of office".into(),
        Cause::NoTriumph => "for refusing them a triumph".into(),
    }
}

/// The traits that stand out in someone, the most first, in plain words.
fn nature(s: &Sim, parent: bool) -> Vec<String> {
    let words = |t: Trait| -> Option<(&'static str, &'static str)> {
        Some(match t {
            Trait::Intelligence => ("sharp-witted", "slow to learn"),
            Trait::Attractiveness => ("good to look at", "plain-faced"),
            Trait::Strength => ("strong", "weak in the arm"),
            Trait::Dexterity => ("deft", "clumsy"),
            Trait::Constitution => ("hardy", "sickly"),
            Trait::Ambition => ("ambitious", "content with little"),
            Trait::Generosity => ("open-handed", "tight-fisted"),
            Trait::Loyalty => ("loyal", "fickle"),
            Trait::ParentalInvestment if parent => ("devoted to the children", "careless of the children"),
            Trait::KinPreference => ("partial to kin", "cool towards kin"),
            Trait::Inventiveness => ("full of new ideas", "wary of anything new"),
            Trait::Tradition => ("set in the old ways", "careless of the old ways"),
            _ => return None,
        })
    };
    let mut all: Vec<(f32, &'static str)> = Trait::ALL
        .into_iter()
        .filter_map(|t| {
            // A man's build adds to his strength: what is remarked is how he compares with other men.
            let build = if t == Trait::Strength && !s.is_female() { 0.4 * s.t(Trait::Dimorphism) } else { 0.0 };
            let off = s.t(t) - build - 50.0;
            words(t).filter(|_| off.abs() >= MARKED).map(|w| (off.abs(), if off > 0.0 { w.0 } else { w.1 }))
        })
        .collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(b.1)));
    all.into_iter().take(TRAITS).map(|x| x.1.to_string()).collect()
}

/// Children of someone who were born: the living, and the dead by the month they died.
fn children<'a>(world: &'a World, s: &Sim) -> (Vec<&'a Sim>, Vec<&'a Sim>) {
    let born = s.children.iter().map(|&c| world.sim(c)).filter(|c| c.is_born());
    let (alive, mut dead): (Vec<&Sim>, Vec<&Sim>) = born.partition(|c| c.alive);
    dead.sort_by_key(|c| (c.died, c.id));
    (alive, dead)
}

/// Who leads someone's people, if anyone does, and what they are called for it.
fn chief(world: &World, s: &Sim) -> Option<(SimId, &'static str)> {
    let t = world.tribes.iter().find(|t| t.id == s.tribe && t.outcast.is_none())?;
    let id = t.chief.filter(|&c| world.sim(c).alive)?;
    let title = if world.cfg.statecraft { statecraft::title(world, t.state.regime, id) } else { "chief" };
    Some((id, title))
}

/// What someone is to whoever leads them.
fn kin_of_chief(world: &World, s: &Sim) -> Option<String> {
    let (id, title) = chief(world, s)?;
    if id == s.id {
        return None;
    }
    let c = world.sim(id);
    let f = s.is_female();
    let is = if s.partner == Some(id) || c.wives.contains(&s.id) || c.partner == Some(s.id) {
        if f { "wife" } else { "husband" }
    } else if s.mother == Some(id) || s.father == Some(id) {
        if f { "daughter" } else { "son" }
    } else if c.mother == Some(s.id) || c.father == Some(s.id) {
        if f { "mother" } else { "father" }
    } else if s.mother.is_some() && s.mother == c.mother || s.father.is_some() && s.father == c.father {
        if f { "sister" } else { "brother" }
    } else {
        return None;
    };
    Some(format!("{is} of the {title}, {}", person(id)))
}

/// What someone does for a living.
fn work(world: &World, s: &Sim) -> Option<String> {
    if !s.is_adult() {
        return None;
    }
    Some(match s.role {
        Some(Role::Priest) => "serves as a priest".into(),
        Some(Role::Smith) => "works as a smith".into(),
        Some(Role::Fighter) => "lives by fighting".into(),
        Some(Role::Scribe) => "keeps the records".into(),
        None if s.sells_company => "lives by selling company".into(),
        None if s.mining > 0.2 => "works in the mines".into(),
        None => {
            let [goats, cattle, ..] = herds::kept_by(world, &[s.id]);
            let animals = match (goats >= 1.0, cattle >= 1.0) {
                (true, true) => Some("goats and cattle"),
                (true, false) => Some("goats"),
                (false, true) => Some("cattle"),
                _ => None,
            };
            match (s.farming > 0.1, animals) {
                (true, Some(a)) => format!("farms and keeps {a}"),
                (true, None) => "farms".into(),
                (false, Some(a)) => format!("keeps {a}"),
                (false, None) if s.herding > 0.1 => "herds animals".into(),
                _ => "lives by hunting and gathering".into(),
            }
        }
    })
}

/// The work someone is notably good at.
fn skilled(world: &World, s: &Sim) -> Option<String> {
    if !world.cfg.skills || !s.is_adult() {
        return None;
    }
    let (k, &x) = s.skills.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1).then(b.0.cmp(&a.0)))?;
    let name = crate::skills::NAMES[k];
    (x >= 0.7).then(|| if x >= 0.9 { format!("a master of {name}") } else { format!("skilled at {name}") })
}

/// What the god called by this number goes by.
pub(crate) fn god_named(world: &World, god: u32) -> String {
    levant::god(world, god).map(String::from).or_else(|| roles::plainly(world, god)).unwrap_or_else(|| pantheon::name(world, god))
}

/// Who someone worships, with what share of their devotion each god has.
fn devotion(world: &World, s: &Sim) -> Option<String> {
    let mine = world.godhood.as_ref()?.god;
    let share = pantheon::share(s, mine);
    let mut others: Vec<(u32, f32)> = pantheon::gods(s).filter(|x| x.0 != 0 && x.0 != mine && x.1 >= 0.005).collect();
    others.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    // The two dearest besides are named, and the rest only counted in.
    let more = others.len().saturating_sub(2);
    let mut others: Vec<String> = others.into_iter().take(2).map(|(g, x)| format!("{} {:.0}%", god_named(world, g), 100.0 * x)).collect();
    if more > 0 {
        others.push(format!("{} more", count(more)));
    }
    Some(match () {
        _ if share >= 0.995 => "All their devotion is yours.".into(),
        _ if share < 0.005 && others.is_empty() => return None,
        _ if share < 0.005 => format!("None of their devotion is yours: {}.", joined(&others)),
        _ if others.is_empty() => format!("{:.0}% of their devotion is yours.", 100.0 * share),
        _ => format!("{:.0}% of their devotion is yours, beside {}.", 100.0 * share, joined(&others)),
    })
}

/// The entries of the chronicle that name someone, in their lifetime: the weightiest, and of
/// those the latest, told in the order they happened.
fn deeds(names: &Names, s: &Sim, most: usize) -> Vec<String> {
    let world = names.world;
    let mark = person(s.id);
    let born = world.month.saturating_sub(s.age);
    let from = world.chronicle.partition_point(|e| e.month < born);
    let mut all: Vec<(u8, usize)> = world.chronicle[from..].iter().enumerate().filter(|(_, e)| e.text.contains(&mark)).map(|(i, e)| (e.rank, from + i)).collect();
    all.sort_by_key(|&x| std::cmp::Reverse(x));
    // What happened again and again is told the last time only.
    let mut seen = std::collections::BTreeSet::new();
    all.retain(|x| seen.insert(world.chronicle[x.1].text.as_str()));
    all.truncate(most);
    all.sort_by_key(|x| x.1);
    all.into_iter()
        .map(|(_, i)| {
            let e = &world.chronicle[i];
            let said = names.told(&e.text, e.month, Some(s.id));
            let stop = if said.ends_with(['.', '!', '?']) { "" } else { "." };
            format!("Year {}: {said}{stop}", e.month / 12 + 1)
        })
        .collect()
}

/// The other parents of someone's born children who have died, the last to die first.
fn lost_coparents<'a>(world: &'a World, s: &Sim) -> Vec<&'a Sim> {
    let mut all: Vec<&Sim> = s.children.iter().map(|&c| world.sim(c)).filter(|c| c.is_born()).filter_map(|c| if s.is_female() { c.father } else { c.mother }).map(|p| world.sim(p)).filter(|p| !p.alive && p.death != Some(DeathCause::Departed)).collect();
    all.sort_by_key(|p| std::cmp::Reverse((p.died, p.id)));
    all.dedup_by_key(|p| p.id);
    all
}

/// What the other parent of some of someone's children was to them.
fn coparent(world: &World, s: &Sim, p: SimId) -> String {
    let born: Vec<&Sim> = s.children.iter().map(|&c| world.sim(c)).filter(|c| c.is_born()).collect();
    let theirs = born.iter().filter(|c| c.mother == Some(p) || c.father == Some(p)).count();
    let (parent, her) = if s.is_female() { ("father", "her") } else { ("mother", "his") };
    match (theirs, born.len()) {
        (_, 1) => format!("{parent} of {her} child"),
        (n, all) if n == all => format!("{parent} of {her} children"),
        (n, _) => format!("{parent} of {} of {her} children", count(n)),
    }
}

/// The life of someone, told to the god. `about` is the other one in the prayer, so that what
/// the prayer says already is not said again, and `asks` whether this is who prays.
pub(crate) fn life(names: &Names, id: SimId, about: Option<SimId>, asks: bool) -> Life {
    let world = names.world;
    let s = world.sim(id);
    let w = words(s);
    let month = world.month;
    let name = |id: SimId| person(id);
    let adult = s.is_adult();
    let age = years(s);
    let (alive, dead) = children(world, s);
    let spouses: Vec<SimId> = marriage::spouses(s).into_iter().filter(|&p| world.sim(p).alive).collect();
    let lost = lost_coparents(world, s);
    // The dead are unpaired at their burial: what is left is grief, and the children.
    let widowed = adult && spouses.is_empty() && (s.partner.is_some() || s.is_grieving(month) || !lost.is_empty());
    let parents: Vec<&Sim> = [s.mother, s.father].into_iter().flatten().map(|p| world.sim(p)).collect();
    let orphan = !adult && !parents.is_empty() && parents.iter().all(|p| !p.alive);
    let leads = chief(world, s).filter(|c| c.0 == id);
    let kin = kin_of_chief(world, s);
    let priest = s.role == Some(Role::Priest);
    let house = s.noble_house.and_then(|h| world.noble_houses.get(h as usize)).filter(|h| h.ended.is_none());
    let bound = s.bond.filter(|_| s.alive);
    let outcast = world.tribes.iter().any(|t| t.id == s.tribe && t.outcast.is_some());
    let guild = guilds::of(world, id).map(|g| {
        let kind = world.guilds[g].kind.name();
        if world.guilds[g].master == id { format!("master of a {kind}") } else { format!("of a {kind}") }
    });
    let band = warbands::of(world, id).map(|b| if world.warbands[b].captain == id { "captain of a warband" } else { "sworn to a warband" });
    let crew = crews::of(world, id).filter(|&c| world.cfg.crews && world.crews[c].ended.is_none());
    let holder = bound.map(|b| match b.kind {
        Kind::Slave => format!("a slave of {}", name(b.holder)),
        Kind::Debt => format!("working off a debt to {}", name(b.holder)),
        Kind::Penal => format!("working off a theft for {}", name(b.holder)),
    });
    let dying = crate::godhood::dying(world, id);
    let ill = s.sick.is_some() || s.ill_until > month;
    let starving = s.starvation >= 0.6 * s.starvation_limit();
    let hungry = s.starvation >= HUNGRY;
    let epithet = world.epithets.get(&id).filter(|e| world.cfg.epithets && e.since <= month).map(|e| e.epithet);
    let grudge = s.grudges.iter().filter(|g| g.weight >= GRAVE && world.sim(g.against).alive && !(asks && Some(g.against) == about)).max_by(|a, b| a.weight.total_cmp(&b.weight).then(b.against.cmp(&a.against)));
    let lover = s.lover.filter(|&(x, _)| world.sim(x).alive);
    let traits = if age >= 6 { nature(s, !alive.is_empty() || !dead.is_empty()) } else { Vec::new() };
    // Those who were born and are gone, without those who only went away.
    let buried: Vec<&Sim> = dead.iter().copied().filter(|c| c.death != Some(DeathCause::Departed)).collect();
    let lately = |m: u32| month.saturating_sub(m) < LATELY;
    // What the other one is to whoever asks for them.
    let theirs = about.filter(|_| !asks).and_then(|a| {
        let p = world.sim(a);
        (s.mother == Some(a) || s.father == Some(a)).then(|| {
            let n = children(world, p).0.len();
            let her = words(p).her;
            if n <= 1 { format!("{} only living child", cap(her)) } else { format!("One of {her} {} living children", count(n)) }
        })
    });

    // ---- The line ----
    let noun = match () {
        _ if age == 0 => "A baby",
        _ if orphan => if s.is_female() { "An orphan girl" } else { "An orphan boy" },
        _ if !adult => if s.is_female() { "A girl" } else { "A boy" },
        _ if widowed => if s.is_female() { "A widow" } else { "A widower" },
        _ if !alive.is_empty() => if s.is_female() { "A mother" } else { "A father" },
        _ => if s.is_female() { "A woman" } else { "A man" },
    };
    let mut who = theirs.clone().unwrap_or_else(|| {
        let mut who = noun.to_string();
        // Three are enough to say that there are many.
        if adult && !alive.is_empty() {
            let of = if noun == "A mother" || noun == "A father" { "of" } else { "with" };
            who += &format!(" {of} {}", if of == "of" { count(alive.len()) } else { some(alive.len(), "living child", "living children") });
        }
        // The prayer gives the age of most, but not of those it names by their office.
        if leads.is_some() || priest {
            who += &format!(", {age}");
        }
        who
    });
    let title = if let Some((_, title)) = leads {
        Some(format!("{title} of the {}", people(s.tribe)))
    } else if let Some(k) = &kin {
        Some(k.clone())
    } else if let Some(t) = crate::honors::title(world, id) {
        Some(format!("{t} of the {}", people(s.tribe)))
    } else if priest {
        Some("a priest".into())
    } else if let Some(h) = &holder {
        Some(h.clone())
    } else if outcast {
        Some("an outcast".into())
    } else if let Some(h) = house {
        Some(if h.head == id { format!("head of the house of {}", h.name) } else { format!("of the house of {}", h.name) })
    } else if let Some(b) = band {
        Some(b.into())
    } else if let Some(g) = &guild {
        Some(g.strip_prefix("of ").map_or_else(|| g.clone(), |rest| format!("in {rest}")))
    } else {
        // A child with nothing else to be known by is somebody's.
        let of = if s.is_female() { "daughter" } else { "son" };
        parents.iter().find(|p| !adult && asks && p.alive).map(|p| format!("{of} of {}", name(p.id)))
    };
    match (title, work(world, s)) {
        (Some(t), _) => who += &format!(", {t}"),
        (None, Some(job)) if asks || theirs.is_none() => who += &format!(" who {job}"),
        _ => {}
    }

    // What is most telling of them, the weightiest first, each to follow "She".
    let mut telling: Vec<(u32, String)> = Vec::new();
    if let Some(last) = buried.last() {
        let recent = lately(last.died);
        let n = buried.len();
        let said = if n == 1 {
            format!("has buried a child, {}, who {} {}", name(last.id), ended(last.death), when(world, last.died))
        } else {
            format!("has buried {} children, the last {}", count(n), when(world, last.died))
        };
        telling.push((if recent { 100 } else { 50 + 8 * n.min(4) as u32 }, said));
    }
    if let Some(p) = lost.first().filter(|p| widowed && lately(p.died)) {
        telling.push((90, format!("lost {}, {}, {}", name(p.id), coparent(world, s, p.id), when(world, p.died))));
    } else if widowed && s.is_grieving(month) {
        telling.push((90, "was widowed not long ago".into()));
    }
    if starving {
        telling.push((88, "is starving".into()));
    } else if hungry {
        telling.push((55, "is going hungry".into()));
    }
    if let Some(e) = epithet {
        telling.push((if e.tier() >= 2 { 85 } else { 60 }, format!("is called {} for {}", e.title(), earned(e))));
    }
    // A parent gone: much to a child, and for a while to anybody.
    if let Some(p) = parents.iter().filter(|p| !p.alive && (!adult || lately(p.died))).max_by_key(|p| (p.died, p.id)) {
        let is = if p.is_female() { "mother" } else { "father" };
        if !orphan {
            telling.push((if adult { 48 } else { 80 }, format!("lost {} {is} {}", w.her, when(world, p.died))));
        }
    }
    if s.kills > 0 {
        telling.push((75, format!("has killed {}", some(s.kills as usize, "person", "people"))));
    }
    if s.thefts > 0 {
        telling.push((70, format!("has stolen {}", times(s.thefts as usize))));
    } else if s.convictions > 0 {
        telling.push((62, format!("has been found guilty {}", times(s.convictions as usize))));
    }
    // Whoever prays with a child on the way mostly prays about that.
    if s.carrying.is_some() && !asks {
        telling.push((58, "is with child".into()));
    }
    if ill && !dying && asks {
        telling.push((52, "is ill".into()));
    }
    if let Some(g) = grudge {
        telling.push((40 + (30.0 * g.weight) as u32, format!("holds a grudge against {} {}", name(g.against), over(g))));
    }
    if crew.is_some() {
        telling.push((56, "runs with a band of thieves".into()));
    }
    if let Some((x, _)) = lover.filter(|_| !spouses.is_empty()) {
        telling.push((45, format!("has been seeing {} in secret", name(x))));
    }
    if let Some((_, tribe)) = s.captured_from {
        telling.push((54, format!("was carried off from the {}", people(tribe))));
    }
    if s.holds > 0 {
        telling.push((42, format!("owns {}", some(s.holds as usize, "slave", "slaves"))));
    }
    for (what, m) in crate::honors::told(world, id) {
        telling.push((58, format!("{what} {}", when(world, m))));
    }
    if s.battles >= 3 {
        telling.push((35, format!("has come through {} battles", count(s.battles as usize))));
    }
    if let Some(k) = skilled(world, s) {
        telling.push((30, format!("is {k}")));
    }
    if !traits.is_empty() {
        telling.push((20, format!("is {}", joined(&traits[..traits.len().min(2)]))));
    }
    if adult && spouses.is_empty() && !widowed && alive.is_empty() && buried.is_empty() && age >= 25 {
        telling.push((15, "has no partner and no children".into()));
    }
    telling.sort_by_key(|x| std::cmp::Reverse(x.0));
    // Of a second thing, only one that is worth as much as a nature.
    let said: Vec<String> = telling.into_iter().take(if asks { 2 } else { 1 }).map(|x| x.1).collect();
    let mut line = format!("{who}.");
    if !said.is_empty() {
        let both = match said.as_slice() {
            [a, b] => format!("{a}, and {b}"),
            _ => said[0].clone(),
        };
        line += &format!(" {} {both}.", w.she);
    }

    // ---- The rest ----
    let mut rows: Vec<(&'static str, Vec<String>)> = Vec::new();
    let mut row = |head: &'static str, said: Vec<String>| {
        if !said.is_empty() {
            rows.push((head, said));
        }
    };

    let mut life = vec![if age == 0 { "Not a year old.".to_string() } else { format!("{age} years old.") }];
    if dying {
        life.push("Lies dying.".into());
    } else if ill {
        life.push("Ill.".into());
    }
    if starving {
        life.push("Starving.".into());
    } else if hungry {
        life.push("Going hungry.".into());
    }
    if s.carrying.is_some() {
        life.push("With child.".into());
    }
    if s.beaten_until > month {
        life.push("Still hurting from a beating.".into());
    }
    row("Now", life);

    let mut family = Vec::new();
    if !spouses.is_empty() {
        let called: Vec<String> = spouses.iter().map(|&p| name(p)).collect();
        family.push(match (s.is_female(), called.len()) {
            (true, _) => format!("Married to {}.", joined(&called)),
            (false, 1) => format!("Married to {}.", called[0]),
            (false, n) => format!("Has {} wives: {}.", count(n), joined(&called)),
        });
    }
    for p in lost.iter().take(2) {
        family.push(format!("{}, {}, {} {}.", name(p.id), coparent(world, s, p.id), ended(p.death), when(world, p.died)));
    }
    if widowed && lost.is_empty() {
        family.push("Widowed.".into());
    }
    if let Some(m) = s.concubine_of.filter(|&m| world.sim(m).alive) {
        family.push(format!("Kept as a concubine by {}.", name(m)));
    }
    if !s.concubines.is_empty() {
        family.push(format!("Keeps {}.", some(s.concubines.len(), "concubine", "concubines")));
    }
    if let Some((x, _)) = lover {
        family.push(format!("Has been seeing {} in secret.", name(x)));
    }
    if !alive.is_empty() {
        let mut called: Vec<String> = alive.iter().take(5).map(|c| format!("{} ({})", name(c.id), if years(c) == 0 { "a baby".to_string() } else { years(c).to_string() })).collect();
        if alive.len() > 5 {
            called.push(format!("{} more", count(alive.len() - 5)));
        }
        family.push(format!("{}: {}.", if alive.len() == 1 { "Living child" } else { "Living children" }, joined(&called)));
    }
    for c in buried.iter().rev().take(3) {
        family.push(format!("Lost {}, who {} {} {}.", name(c.id), ended(c.death), aged(c), when(world, c.died)));
    }
    if buried.len() > 3 {
        family.push(format!("And {} more before them.", count(buried.len() - 3)));
    }
    for c in dead.iter().filter(|c| c.death == Some(DeathCause::Departed)) {
        family.push(format!("{} sailed over the horizon {}.", name(c.id), when(world, c.died)));
    }
    if !parents.is_empty() {
        for (p, is) in [(s.mother, "Mother"), (s.father, "Father")] {
            let Some(p) = p.map(|p| world.sim(p)) else { continue };
            family.push(if p.alive { format!("{is}: {}, {}.", name(p.id), years(p)) } else { format!("{is}: {}, who {} {}.", name(p.id), ended(p.death), when(world, p.died)) });
        }
    }
    row("Family", family);

    let mut standing = Vec::new();
    if let Some((_, title)) = leads {
        let since = world.tribes.iter().find(|t| t.id == s.tribe).map_or(0, |t| t.chief_since);
        standing.push(format!("{} of the {} since year {}.", cap(title), people(s.tribe), since / 12 + 1));
    } else {
        standing.push(format!("Of the {}.", people(s.tribe)));
        if let Some((_, _, from, to)) = world.reigns.iter().rev().find(|r| r.1 == id) {
            standing.push(format!("Led them from year {} to {}.", from / 12 + 1, to.unwrap_or(month) / 12 + 1));
        }
    }
    if let Some(k) = &kin {
        standing.push(format!("{}.", cap(k)));
    }
    if let Some(h) = house {
        standing.push(if h.head == id { format!("Head of the house of {}.", h.name) } else { format!("Of the house of {}.", h.name) });
    }
    if let Some(h) = &holder {
        standing.push(format!("{}.", cap(h)));
    }
    if let Some((_, tribe)) = s.captured_from {
        standing.push(format!("Carried off from the {}.", people(tribe)));
    }
    if s.holds > 0 {
        standing.push(format!("Owns {}.", some(s.holds as usize, "slave", "slaves")));
    }
    let following = world.tribes.iter().find(|t| t.id == s.tribe).map_or(0, |t| t.members.iter().map(|&m| world.sim(m)).filter(|m| m.alive && m.is_adult() && m.patron == Some(id)).count());
    if following > 0 && leads.is_none() {
        standing.push(format!("{} {} them.", cap(&some(following, "other", "others")), if following == 1 { "follows" } else { "follow" }));
    } else if let Some(p) = s.patron.filter(|&p| adult && bound.is_none() && world.sim(p).alive) {
        standing.push(format!("Follows {}.", name(p)));
    }
    if let Some(e) = epithet {
        standing.push(format!("Called {} for {}.", e.title(), earned(e)));
    }
    if adult {
        standing.push(format!("Has {:.1} in standing.", s.prestige));
    }
    row("Standing", standing);

    let mut work_told = Vec::new();
    if let Some(job) = work(world, s) {
        work_told.push(format!("{}.", cap(&job)));
    }
    if let Some(k) = skilled(world, s) {
        work_told.push(format!("{}.", cap(&k)));
    }
    if let Some(g) = &guild {
        work_told.push(format!("{}.", cap(g.strip_prefix("of ").map_or(g.clone(), |rest| format!("belongs to {rest}")).as_str())));
    }
    if let Some(b) = band {
        work_told.push(format!("{}.", cap(b)));
    }
    if s.battles > 0 {
        work_told.push(format!("Has come through {}.", some(s.battles as usize, "battle", "battles")));
    }
    row("Work", work_told);

    if !traits.is_empty() {
        row("Nature", vec![format!("{}.", cap(&joined(&traits)))]);
    }

    let mut wrongs = Vec::new();
    if s.thefts > 0 {
        wrongs.push(format!("Has stolen {}.", times(s.thefts as usize)));
    }
    if s.convictions > 0 {
        wrongs.push(format!("Found guilty {}.", times(s.convictions as usize)));
    }
    if s.kills > 0 {
        wrongs.push(format!("Has killed {}.", some(s.kills as usize, "person", "people")));
    }
    if crew.is_some() {
        wrongs.push("Runs with a band of thieves.".into());
    }
    if s.infamy >= 0.4 {
        wrongs.push("Has a bad name.".into());
    }
    if s.habit >= 0.6 {
        wrongs.push("Cannot leave a game alone.".into());
    }
    if s.thirst >= 0.6 {
        wrongs.push("Drinks hard.".into());
    }
    let mut grudges: Vec<&Grudge> = s.grudges.iter().filter(|g| g.weight >= GRAVE && world.sim(g.against).alive && !(asks && Some(g.against) == about)).collect();
    grudges.sort_by(|a, b| b.weight.total_cmp(&a.weight).then(a.against.cmp(&b.against)));
    for g in grudges.into_iter().take(2) {
        let feud = if g.feud.is_some() { ", and their families are at feud" } else { "" };
        wrongs.push(format!("Holds a grudge of {:.0}% against {} {}{feud}.", 100.0 * g.weight, name(g.against), over(g)));
    }
    row("Trouble", wrongs);

    row("Gods", devotion(world, s).into_iter().collect());
    if age > 0 {
        row("Remembered", deeds(names, s, if asks { DEEDS } else { FEWER }));
    }

    let fill = |s: &str| names.told(s, month, Some(id));
    // The line is about someone the prayer has named already, the other one is named here.
    let line = if asks { fill(&line) } else { format!("{}: {}", names.told(&person(id), month, None), fill(&line)) };
    Life { line, rows: rows.into_iter().map(|(h, r)| (h, r.iter().map(|x| fill(x)).collect())).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::god::{Act, Command, ordain};
    use crate::live::tests::json_error;
    use crate::violence;
    use crate::world::Config;

    fn names(w: &World) -> Names<'_> {
        Names::of(w, std::iter::empty())
    }

    fn small() -> Config {
        Config { capacity: 75.0, grid: 6, across_km: 32.0, founding_tribes: 2, farming_tribes: 2, years: 60, ..Config::default() }
    }

    fn world() -> World {
        let mut w = World::new(small(), 3);
        w.step();
        w
    }

    /// Someone with nobody and nothing: a young woman.
    fn bare(w: &mut World) -> SimId {
        let id = w.tribes[0].members.iter().copied().find(|&i| w.sim(i).is_female() && w.tribes[0].chief != Some(i)).unwrap();
        w.tribes[0].chief = None;
        let s = w.sim_mut(id);
        s.age = ages::BIRTH + 18 * 12;
        (s.partner, s.mother, s.father, s.lover, s.bond, s.patron, s.captured_from) = (None, None, None, None, None, None, None);
        (s.noble_house, s.guild, s.warband, s.crew, s.role, s.carrying, s.concubine_of) = (None, None, None, None, None, None, None);
        (s.kills, s.thefts, s.convictions, s.battles, s.holds) = (0, 0, 0, 0, 0);
        (s.starvation, s.grieving_until, s.ill_until, s.sick, s.infamy, s.habit, s.thirst) = (0.0, 0, 0, None, 0.0, 0.0, 0.0);
        (s.farming, s.herding, s.mining, s.service) = (0.0, 0.0, 0.0, 0.0);
        s.skills = Default::default();
        for t in Trait::ALL {
            s.traits.set(t, 50.0);
        }
        s.children.clear();
        s.wives.clear();
        s.grudges.clear();
        let s = w.sim_mut(id);
        s.herd = Default::default();
        w.epithets.remove(&id);
        w.reigns.retain(|r| r.1 != id);
        w.chronicle.retain(|e| !e.text.contains(&person(id)));
        id
    }

    fn all(l: &Life) -> String {
        l.rows.iter().flat_map(|r| r.1.iter().map(move |x| format!("{}: {x}", r.0))).fold(l.line.clone(), |a, b| a + "\n" + &b)
    }

    #[test]
    fn an_empty_life_reads_well() {
        let mut w = world();
        let id = bare(&mut w);
        let l = life(&names(&w), id, None, true);
        assert_eq!(l.line, "A woman who lives by hunting and gathering.");
        let heads: Vec<&str> = l.rows.iter().map(|r| r.0).collect();
        assert_eq!(heads, ["Now", "Standing", "Work"], "{}", all(&l));
        assert_eq!(l.rows[0].1, ["18 years old."]);
    }

    #[test]
    fn the_dead_are_told_rightly() {
        let mut w = world();
        let id = bare(&mut w);
        let men: Vec<SimId> = w.tribes[0].members.iter().copied().filter(|&i| i != id && !w.sim(i).is_female()).take(3).collect();
        let [man, child, father] = men[..] else { panic!("three men") };
        let (father, mother) = (father, w.tribes[0].members.iter().copied().find(|&i| i != id && w.sim(i).is_female()).unwrap());
        let month = w.month;
        for (who, cause) in [(man, DeathCause::Raid), (child, DeathCause::Sickness), (mother, DeathCause::Starvation)] {
            let s = w.sim_mut(who);
            (s.alive, s.death, s.died) = (false, Some(cause), month);
        }
        w.sim_mut(child).age = ages::BIRTH + 24;
        w.sim_mut(child).father = Some(man);
        let s = w.sim_mut(id);
        s.children = vec![child];
        (s.mother, s.father) = (Some(mother), Some(father));
        let l = life(&names(&w), id, None, true);
        let said = all(&l);
        assert!(l.line.starts_with("A widow who "), "{said}");
        assert!(l.line.contains("She has buried a child, "), "{said}");
        assert!(l.line.contains("died of a sickness this past year"), "{said}");
        assert!(said.contains("father of her child, fell in battle this past year."), "{said}");
        assert!(said.contains("Lost ") && said.contains("who died of a sickness at 2 this past year."), "{said}");
        assert!(said.contains("Mother: ") && said.contains("who starved this past year."), "{said}");
        assert!(!said.contains("Married"), "{said}");
    }

    #[test]
    fn a_grudge_and_the_other_in_the_prayer_are_not_said_twice() {
        let mut w = world();
        let id = bare(&mut w);
        let foe = w.tribes[0].members.iter().copied().find(|&i| i != id).unwrap();
        w.sim_mut(id).grudges.push(violence::Grudge { against: foe, weight: 0.8, cause: violence::Cause::Robbed, feud: None });
        assert!(all(&life(&names(&w), id, None, true)).contains("for a theft"));
        assert!(!all(&life(&names(&w), id, Some(foe), true)).contains("for a theft"));
    }

    #[test]
    fn everyone_has_a_life_with_no_name_left_open_and_the_view_is_json() {
        let mut w = World::new(Config { years: 80, ..small() }, 5);
        for _ in 0..600 {
            w.step();
        }
        let god = w.sim(w.tribes[0].members[0]).faith;
        let month = w.month;
        ordain(&mut w, &[Command { month, act: Act::Play(god) }]);
        crate::god::between(&mut w);
        let everyone: Vec<SimId> = w.population().map(|s| s.id).collect();
        let before = w.fingerprint();
        for (i, &id) in everyone.iter().enumerate() {
            let other = everyone[(i + 1) % everyone.len()];
            for plea in [Plea::Life(other), Plea::Justice(other, violence::Cause::Robbed), Plea::Food(1)] {
                let json = shown(&names(&w), id, plea);
                assert!(!json.contains("{p") && !json.contains("{t"), "{json}");
                assert_eq!(json_error(&json), None, "{json}");
            }
        }
        assert_eq!(before, w.fingerprint(), "telling a life changes nothing");
        for _ in 0..240 {
            w.step();
            assert_eq!(json_error(&crate::live::view(&w, 0, 0)), None);
        }
    }

    #[test]
    fn two_of_one_name_are_told_apart() {
        let mut w = world();
        let of = w.tribes[0].members.clone();
        let [a, b, mum, dad, far] = [of[0], of[1], of[2], of[3], w.tribes[1].members[0]];
        for (id, name) in [(a, "Wija"), (b, "Wija"), (far, "Wija"), (mum, "Yawani"), (dad, "Sanu")] {
            w.sim_mut(id).name = name.into();
            w.epithets.remove(&id);
        }
        for id in [a, b, far] {
            (w.sim_mut(id).mother, w.sim_mut(id).father, w.sim_mut(id).partner) = (None, None, None);
        }
        for s in w.sims.iter_mut().filter(|s| ![a, b, far].contains(&s.id) && s.name == "Wija") {
            s.name = "Other".into();
        }
        (w.sim_mut(a).age, w.sim_mut(b).age) = (400, 300);
        let told = |w: &World, id, subject| names(w).told(&person(id), w.month, subject);
        assert_eq!((told(&w, a, None), told(&w, b, None)), ("Wija (the elder)".into(), "Wija (the younger)".into()));
        assert_eq!((told(&w, far, None), told(&w, mum, None), told(&w, a, Some(a))), ("Wija".into(), "Yawani".into(), "Wija".into()));
        w.sim_mut(b).age = 400;
        assert_ne!(told(&w, a, None), told(&w, b, None), "of an age, and still two");
        w.sim_mut(b).partner = Some(dad);
        let wed = if w.sim(b).is_female() { "wife" } else { "husband" };
        assert_eq!(told(&w, b, None), format!("Wija (Sanu's {wed})"));
        assert!(told(&w, b, Some(dad)).starts_with("Wija (the "));
        (w.sim_mut(b).age, w.sim_mut(b).partner) = (300, None);
        // Two in one prayer are told apart wherever they are from.
        let both = Names::of(&w, [(a, Plea::Justice(far, violence::Cause::Robbed))].into_iter());
        assert!(both.told(&person(far), w.month, None).starts_with("Wija ("));
        let child = if w.sim(b).is_female() { "daughter" } else { "son" };
        w.sim_mut(b).father = Some(dad);
        assert_eq!(told(&w, b, None), format!("Wija (Sanu's {child})"));
        w.sim_mut(b).mother = Some(mum);
        assert_eq!(told(&w, b, None), format!("Wija (Yawani's {child})"));
        assert_eq!(told(&w, b, Some(mum)), "Wija", "her only one of that name");
        // Two children of one mother.
        w.sim_mut(a).mother = Some(mum);
        w.sim_mut(a).father = Some(dad);
        assert_eq!(told(&w, b, Some(mum)), "Wija (the younger)");
        w.sim_mut(b).alive = false;
        assert_eq!(told(&w, a, None), "Wija");
    }
}
