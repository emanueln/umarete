//! Schools in towns that write: where a rich patron keeps a learned master, and the
//! clever come to sit at their feet.
//!
//! **Founding.** A town with a library and enough people who read may get a school, if
//! somebody there has more than they need and cares to be known for it, and somebody clever
//! enough will teach. What is taught follows the master: a physician teaches physic, one
//! who knows the written law teaches the law, and anyone else who reads teaches what they
//! think of the world. Patrons go on giving as they please, and students pay to come
//! unless they are bright enough to be taken for nothing. Students come from
//! neighbouring peoples too, wherever there is a way to the town and no quarrel.
//!
//! **Hard times.** The master lives off what is given. When the patrons have nothing to
//! spare, or the master goes hungry, the school does not last. Nor does it outlive its
//! library, its town, or its last teacher.
//!
//! **Graduates.** Whoever finishes learns the school's craft where they are ready to, and
//! one more craft out of the library. A physician of the schools is better at the
//! bedside than one who learned at home, and charges for it: a household that can spare
//! the fee sends for one when somebody falls sick or a woman is brought to bed. A people
//! with jurists of the schools finds out more of those who steal from its chief, blames
//! the wrong one less often, and its lenders can trust the written law further.
//!
//! **Doubt.** A master who holds the gods lightly teaches their students to as well, and
//! those who read in the town hear of it. A devout chief may close such a school, and a
//! harsh one put its master to death.
//!
//! Everything here draws from `World::academies_rng`.

use crate::chronicle::text;
use crate::coin;
use crate::culture::{FAITH, HARSHNESS, TABOO};
use crate::disease;
use crate::genes::Trait;
use crate::guilds;
use crate::household;
use crate::letters;
use crate::patronage;
use crate::sim::{DeathCause, Sim, SimId, ages};
use crate::skills;
use crate::statecraft::{self, Regime};
use crate::tech::{self, Knowledge, Tech};
use crate::urban::{self, Tier};
use crate::world::{ChronicleKind, World, people, person};
use crate::writing;
use rand::Rng;
use std::collections::BTreeMap;

// ---- Founding ----

/// People who read, living in the town, before anyone thinks of a school there.
const LETTERED: usize = 5;
/// Wits a master must have.
const WITS: f32 = 55.0;
/// What a founding patron has to spare, in months of food, the share they give, and the most.
const ENDOW_MEANS: f32 = 8.0;
const ENDOWMENT: f32 = 0.3;
const MOST_ENDOWED: f32 = 6.0;
/// Monthly chance that it happens, with the most generous patron and the cleverest master.
const FOUNDS: f64 = 0.04;

// ---- Upkeep ----

/// What the master takes from the school each month, and how much of what it keeps is left
/// after a month.
const STIPEND: f32 = 0.3;
const KEEPS: f32 = 0.97;
/// Months the master goes unpaid before giving up, and how much faster that comes when
/// they are hungry besides.
const UNPAID: u32 = 24;
const HUNGRY: u32 = 2;
/// What a later patron has to spare, the share they give and the most, and the monthly
/// chance that they do at full generosity.
const GIVE_MEANS: f32 = 3.0;
const GIFT: f32 = 0.1;
const MOST_GIFT: f32 = 2.0;
const GIVES: f32 = 0.08;
/// Prestige for each month of food given, and for the master for each graduate.
const HONOURED: f32 = 0.4;
const TAUGHT: f32 = 0.5;

// ---- Students ----

/// Students at once, the monthly chance that a place is taken, and months of study.
const PLACES: usize = 4;
const ENROLS: f64 = 0.1;
const STUDY: u32 = 36;
/// The oldest a student is, beyond grown.
const YOUNG: u32 = 20 * 12;
/// What a student pays, and the wits that get a place for nothing.
const TUITION: f32 = 1.5;
const BRIGHT: f32 = 70.0;
/// How much less readily someone from another people comes.
const ABROAD: f32 = 0.5;

// ---- Physicians ----

/// What is left of a danger with a physician of the schools at a sickbed, and in childbirth,
/// on top of what any physician does.
const SCHOOLED_CARE: f64 = 0.6;
const BIRTH_CARE: f64 = 0.5;
/// Their fee, and how many fees a household must have put by to pay one.
const FEE: f32 = 0.3;
const AFFORD: f32 = 4.0;

// ---- Jurists ----

/// How much sooner theft at court comes out with a jurist about, what is left of the chance
/// that the wrong one is blamed, and what they add to a lender's trust in a written law.
const COUNSEL: f32 = 1.5;
const FAIR: f32 = 0.3;
const JURISTS: f32 = 0.15;

// ---- Doubt ----

/// A master's doubt from which their school is sceptical, the monthly loss of devotion and
/// of care for taboos in a student at full doubt, and the share of it others who read in
/// the town feel.
const SCEPTIC: f32 = 0.45;
const DOUBTS: f32 = 0.004;
const OVERHEARD: f32 = 0.15;
/// Devotion from which a chief minds, the monthly chance that the most devout closes a
/// school of full doubt, what a temple-state adds, and the harshness from which the
/// master may die for it.
const DEVOUT: f32 = 0.7;
const CRACKDOWN: f32 = 0.03;
const TEMPLE: f32 = 2.0;
const HANGS: f32 = 0.6;
/// What the students and those taught there hold against the chief.
const AGGRIEVED: f32 = 0.3;

/// What a school teaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Physic,
    Law,
    Philosophy,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Physic => "physic",
            Kind::Law => "law",
            Kind::Philosophy => "philosophy",
        }
    }

    /// The crafts a graduate comes away with, in the order they are learned.
    fn crafts(self) -> &'static [Tech] {
        match self {
            Kind::Physic => &[Tech::Herbalism, Tech::Physic],
            Kind::Law => &[Tech::WrittenLaw],
            Kind::Philosophy => &[],
        }
    }

    /// Whether someone could teach it.
    fn taught_by(self, world: &World, s: &Sim) -> bool {
        writing::literate(s) && match self {
            Kind::Physic => tech::masters(world, s, Tech::Physic),
            Kind::Law => tech::knows(s.knows, Tech::WrittenLaw),
            Kind::Philosophy => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct School {
    pub cell: usize,
    pub tribe: u32,
    pub since: u32,
    pub kind: Kind,
    pub head: SimId,
    /// Food it holds, the month until which the master is paid in coin already, and months
    /// gone unpaid.
    larder: f32,
    paid_until: u32,
    unpaid: u32,
    /// How lightly the master holds the gods, 0 to 1.
    pub doubt: f32,
    /// Who studies there, and since when.
    pub students: Vec<(SimId, u32)>,
}

/// How it ended for a school.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    Want,
    Lost,
    Closed,
}

#[derive(Clone, Debug, Default)]
pub struct State {
    pub schools: Vec<School>,
    /// Each graduate and subject, with the site and founding month of their school.
    schooled: BTreeMap<(SimId, Kind), (usize, u32)>,
    /// Physicians of the schools living in each people's towns, and jurists of each people,
    /// as of the last count.
    physicians: BTreeMap<(u32, usize), Vec<SimId>>,
    jurists: BTreeMap<u32, u32>,
}

/// What came of it, over a run. Sums are in months of food.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub founded: u32,
    /// Schools that ran out of patrons, lost their library, town or teacher, and that a chief closed.
    pub failed: u32,
    pub lost: u32,
    pub closed: u32,
    /// Masters put to death for it.
    pub killed: u32,
    pub given: f32,
    pub students: u32,
    pub foreign: u32,
    /// Students who went away or were bound before they were done, and who were still at a
    /// school when it closed.
    pub left: u32,
    pub unfinished: u32,
    /// Graduates of each kind, and crafts they came away with.
    pub graduates: [u32; 3],
    pub crafts: u32,
    /// Sickbeds and births attended, the fees paid, and deaths that would have been
    /// expected without it.
    pub patients: u32,
    pub births: u32,
    pub fees: f32,
    pub averted: f64,
    /// Thefts at court that came out with a jurist about.
    pub counsel: u32,
}

/// How things stand for a row of the CSV.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Year {
    pub schools: u32,
    pub students: u32,
    pub physicians: u32,
    pub jurists: u32,
    pub patients: u32,
    pub births: u32,
    pub averted: f64,
    pub failed: u32,
    pub closed: u32,
}

pub fn on(world: &World) -> bool {
    world.cfg.academies && letters::on(world)
}

fn schooled(world: &World, id: SimId, kind: Kind) -> bool {
    world.academies.schooled.contains_key(&(id, kind))
}

fn free(world: &World, id: SimId) -> bool {
    !crate::living::is(world, id) && patronage::free(world, id)
}

/// Whether someone is their own master, to teach or learn: a woman near her time still is.
fn own_master(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.alive && s.is_adult() && !s.is_bound(world.month) && s.bond.is_none()
}

/// What someone has to spare, in months of food.
fn means(world: &World, id: SimId) -> f32 {
    let (food, coin) = patronage::spare_at_home(world, id);
    food + coin
}

fn heads(world: &World, id: SimId) -> bool {
    world.academies.schools.iter().any(|s| s.head == id)
}

fn studying(world: &World, id: SimId) -> bool {
    world.academies.schools.iter().any(|s| s.students.iter().any(|x| x.0 == id))
}

/// Those of tribe `t` grown and living in a town.
fn living_at(world: &World, t: usize, cell: usize) -> Vec<SimId> {
    world.tribes[t].members.iter().copied().filter(|&id| {
        let s = world.sim(id);
        s.alive && s.is_adult() && s.camp == cell
    }).collect()
}

/// Once a month, with every people in its place.
pub(crate) fn month(world: &mut World) {
    count(world);
    let mut i = 0;
    while i < world.academies.schools.len() {
        if let Some(end) = keep(world, i) {
            close(world, i, end);
        } else {
            i += 1;
        }
    }
    found(world);
}

/// Who of the schools is still alive, and where.
fn count(world: &mut World) {
    let mut schooled = std::mem::take(&mut world.academies.schooled);
    schooled.retain(|&(id, _), _| world.sim(id).alive);
    let (mut physicians, mut jurists) = (BTreeMap::<(u32, usize), Vec<SimId>>::new(), BTreeMap::new());
    for &(id, kind) in schooled.keys() {
        let s = world.sim(id);
        match kind {
            Kind::Physic if s.is_adult() && tech::masters(world, s, Tech::Physic) => physicians.entry((s.tribe, s.camp)).or_default().push(id),
            Kind::Law if s.is_adult() && tech::knows(s.knows, Tech::WrittenLaw) => *jurists.entry(s.tribe).or_insert(0) += 1,
            _ => {}
        }
    }
    let a = &mut world.academies;
    (a.schooled, a.physicians, a.jurists) = (schooled, physicians, jurists);
}

// ---- Founding ----

fn found(world: &mut World) {
    let libraries: Vec<(usize, u32)> = world.libraries.iter().map(|l| (l.cell, l.tribe)).collect();
    for (cell, tribe) in libraries {
        // A town with a school may get one of law beside it, where the courts want judges taught it.
        let open = world.academies.schools.iter().filter(|s| s.cell == cell).count();
        let beside = open == 1 && crate::courts::wants_jurists(world, tribe) && !world.academies.schools.iter().any(|s| s.tribe == tribe && s.kind == Kind::Law);
        if open > 0 && !beside || urban::tier(world, cell) < Tier::Town {
            continue;
        }
        let Some(t) = world.tribe_index(tribe) else { continue };
        if world.tribes[t].outcast.is_some() {
            continue;
        }
        let here = living_at(world, t, cell);
        if here.iter().filter(|&&id| writing::literate(world.sim(id))).count() < LETTERED {
            continue;
        }
        let wits = |id: &SimId| world.sim(*id).t(Trait::Intelligence);
        let master = here.iter().copied().filter(|&id| free(world, id) && writing::literate(world.sim(id)) && wits(&id) >= WITS && !heads(world, id) && !studying(world, id))
            .filter(|&id| !beside || Kind::Law.taught_by(world, world.sim(id)))
            .max_by(|a, b| wits(a).total_cmp(&wits(b)).then(b.cmp(a)));
        let Some(master) = master else { continue };
        let patron = here.iter().copied().filter(|&id| id != master && free(world, id) && world.sim(id).starvation <= 0.0 && means(world, id) >= ENDOW_MEANS)
            .max_by(|a, b| world.sim(*a).t(Trait::Generosity).total_cmp(&world.sim(*b).t(Trait::Generosity)).then(b.cmp(a)));
        let Some(patron) = patron else { continue };
        let chance = FOUNDS * (world.sim(patron).t(Trait::Generosity) / 100.0 * wits(&master) / 100.0) as f64;
        if !world.academies_rng.gen_bool(chance.clamp(0.0, 1.0)) {
            continue;
        }
        let kind = if beside { Kind::Law } else { teaching(world, t, master) };
        let doubt = 1.0 - world.sim(master).norms[FAITH].clamp(0.0, 1.0);
        world.academies.schools.push(School { cell, tribe, since: world.month, kind, head: master, larder: 0.0, paid_until: 0, unpaid: 0, doubt, students: Vec::new() });
        let i = world.academies.schools.len() - 1;
        let sum = (ENDOWMENT * means(world, patron)).min(MOST_ENDOWED);
        give(world, i, patron, sum);
        world.stats.academies.founded += 1;
        let first = world.stats.academies.founded == 1;
        let tail = if first { ", the first school anywhere" } else { "" };
        let text = format!("{} kept {} to teach {} to the young of the {} who could read{tail}", person(patron), person(master), kind.name(), people(tribe));
        world.chronicle(ChronicleKind::Discovery, if first { 3 } else { 1 }, tribe, text);
    }
}

/// What a master teaches: what they know of physic or law, and that a people has no school
/// of yet, or else how they see the world.
fn teaching(world: &World, t: usize, master: SimId) -> Kind {
    let tribe = world.tribes[t].id;
    let s = world.sim(master);
    let has = |k: Kind| world.academies.schools.iter().any(|x| x.tribe == tribe && x.kind == k);
    // Law first where the courts want judges taught it.
    let order = if crate::courts::wants_jurists(world, tribe) { [Kind::Law, Kind::Physic] } else { [Kind::Physic, Kind::Law] };
    order.into_iter().find(|&k| k.taught_by(world, s) && !has(k)).unwrap_or(Kind::Philosophy)
}

/// A patron gives to a school: coin to the master, which pays them for so many months,
/// and food into its keeping. Returns what was given.
fn give(world: &mut World, i: usize, giver: SimId, sum: f32) -> f32 {
    if sum <= 0.0 {
        return 0.0;
    }
    let head = world.academies.schools[i].head;
    let price = coin::price(world, giver);
    let coin = if giver == head { 0.0 } else { guilds::settle(world, giver, head, sum * price) / price };
    let food = (sum - coin).min(patronage::spare_at_home(world, giver).0).max(0.0);
    world.sim_mut(giver).store -= food;
    let month = world.month;
    let s = &mut world.academies.schools[i];
    s.larder += food;
    s.paid_until = s.paid_until.max(month) + (coin / STIPEND) as u32;
    world.sim_mut(giver).prestige += HONOURED * (coin + food);
    world.stats.academies.given += coin + food;
    coin + food
}

// ---- A month at a school ----

/// Whether a school goes on, and if not why.
fn keep(world: &mut World, i: usize) -> Option<End> {
    let (cell, tribe) = (world.academies.schools[i].cell, world.academies.schools[i].tribe);
    let Some(t) = world.tribe_index(tribe).filter(|&t| world.tribes[t].outcast.is_none()) else {
        return Some(End::Lost);
    };
    let library = world.libraries.iter().any(|l| l.cell == cell && l.tribe == tribe);
    if !library || urban::tier(world, cell) < Tier::Village {
        return Some(End::Lost);
    }
    if !master(world, i, t) {
        return Some(End::Lost);
    }
    patrons(world, i, t);
    if !pay(world, i) {
        return Some(End::Want);
    }
    study(world, i, t);
    enrol(world, i, t);
    if crackdown(world, i, t) {
        return Some(End::Closed);
    }
    None
}

/// Whether there is somebody to teach: the master, or else whoever is fit to take over,
/// those taught there first.
fn master(world: &mut World, i: usize, t: usize) -> bool {
    let s = &world.academies.schools[i];
    let (cell, tribe, kind, head) = (s.cell, s.tribe, s.kind, s.head);
    let h = world.sim(head);
    if h.tribe == tribe && h.camp == cell && own_master(world, head) {
        return true;
    }
    // Someone studying at another school stays a student there.
    let elsewhere = |id: SimId| world.cfg.one_school && world.academies.schools.iter().enumerate().any(|(j, x)| j != i && x.students.iter().any(|y| y.0 == id));
    let fit = |id: &SimId| own_master(world, *id) && kind.taught_by(world, world.sim(*id)) && !heads(world, *id) && !elsewhere(*id);
    let rank = |id: &SimId| (schooled(world, *id, kind), world.sim(*id).t(Trait::Intelligence));
    let next = living_at(world, t, cell).into_iter().filter(fit).max_by(|a, b| {
        let ((x, p), (y, q)) = (rank(a), rank(b));
        x.cmp(&y).then(p.total_cmp(&q)).then(b.cmp(a))
    });
    let Some(next) = next else { return false };
    let doubt = 1.0 - world.sim(next).norms[FAITH].clamp(0.0, 1.0);
    let s = &mut world.academies.schools[i];
    let before = s.students.len();
    s.students.retain(|x| x.0 != next);
    world.stats.academies.left += (before - s.students.len()) as u32;
    // The former master took any coin already paid with them.
    s.paid_until = world.month;
    (s.head, s.doubt) = (next, doubt);
    true
}

/// The well-off of the town give as they please: the generous, and those who love learning
/// or want to be seen with it.
fn patrons(world: &mut World, i: usize, t: usize) {
    let cell = world.academies.schools[i].cell;
    let head = world.academies.schools[i].head;
    for id in living_at(world, t, cell) {
        let s = world.sim(id);
        if id == head || !free(world, id) || s.starvation > 0.0 || s.store + s.coin < GIVE_MEANS {
            continue;
        }
        let spare = means(world, id);
        if spare < GIVE_MEANS {
            continue;
        }
        let s = world.sim(id);
        let liking = s.t(Trait::Generosity) / 100.0 * (s.t(Trait::Intelligence) + s.t(Trait::Ambition)) / 200.0 * if writing::literate(s) { 1.0 } else { 0.5 };
        if world.academies_rng.gen_bool((GIVES * liking).clamp(0.0, 1.0) as f64) {
            give(world, i, id, (GIFT * spare).min(MOST_GIFT));
        }
    }
}

/// The master is paid, by coin already given or out of the school's keeping. Returns
/// whether they keep at it.
fn pay(world: &mut World, i: usize) -> bool {
    let month = world.month;
    let head = world.academies.schools[i].head;
    let hungry = world.sim(head).starvation > 0.0;
    let s = &mut world.academies.schools[i];
    s.larder *= KEEPS;
    if month < s.paid_until {
        s.unpaid = 0;
    } else if s.larder >= STIPEND {
        s.larder -= STIPEND;
        s.unpaid = 0;
        household::put(world, head, STIPEND);
    } else {
        s.unpaid += if hungry { HUNGRY } else { 1 };
    }
    world.academies.schools[i].unpaid < UNPAID
}

/// Students who are gone leave; those who stay doubt as their master does, and those who
/// have done their years go out with what they learned.
fn study(world: &mut World, i: usize, t: usize) {
    let s = &world.academies.schools[i];
    let (cell, tribe, kind, doubt, head) = (s.cell, s.tribe, s.kind, s.doubt, s.head);
    let students = std::mem::take(&mut world.academies.schools[i].students);
    let mut stay = Vec::new();
    for (id, since) in students {
        let s = world.sim(id);
        let here = s.tribe == tribe && s.camp == cell;
        let abroad = world.tribe_index(s.tribe).is_some_and(|b| b != t && world.in_touch(t, b));
        if !own_master(world, id) || !(here || abroad) {
            world.stats.academies.left += 1;
            continue;
        }
        if kind == Kind::Philosophy && doubt >= SCEPTIC {
            unsettle(world, id, doubt);
        }
        if world.month >= since + STUDY {
            graduate(world, i, id, head);
        } else {
            stay.push((id, since));
        }
    }
    world.academies.schools[i].students = stay;
    if kind == Kind::Philosophy && doubt >= SCEPTIC {
        for id in living_at(world, t, cell) {
            if writing::literate(world.sim(id)) {
                unsettle(world, id, OVERHEARD * doubt);
            }
        }
    }
}

fn unsettle(world: &mut World, id: SimId, doubt: f32) {
    let s = world.sim_mut(id);
    for k in [FAITH, TABOO] {
        s.norms[k] = (s.norms[k] - DOUBTS * doubt).max(0.0);
    }
}

fn graduate(world: &mut World, i: usize, id: SimId, head: SimId) {
    let kind = world.academies.schools[i].kind;
    let (cell, tribe) = (world.academies.schools[i].cell, world.academies.schools[i].tribe);
    let taught = world.sim(head).knows;
    let mut crafts = 0;
    for &t in kind.crafts() {
        if tech::knows(taught, t) && tech::can_learn(world.sim(id).knows, t) {
            world.learn(id, tech::with(&[t]));
            crafts += 1;
        }
    }
    // And one thing more out of the scrolls.
    let holds: Knowledge = world.libraries.iter().filter(|l| l.cell == cell && l.tribe == tribe).fold(0, |k, l| k | l.holds);
    let open: Vec<Tech> = Tech::ALL.into_iter().filter(|&t| tech::knows(holds, t) && tech::can_learn(world.sim(id).knows, t)).collect();
    if !open.is_empty() {
        let t = open[crate::maths::pick(&mut world.academies_rng, open.len())];
        world.learn(id, tech::with(&[t]));
        crafts += 1;
    }
    world.academies.schooled.insert((id, kind), (cell, world.academies.schools[i].since));
    world.sim_mut(head).prestige += TAUGHT;
    let tally = &mut world.stats.academies;
    tally.graduates[kind as usize] += 1;
    tally.crafts += crafts;
}

/// A place is taken by the cleverest who would come: from the town, or from a people
/// nearby on good terms.
fn enrol(world: &mut World, i: usize, t: usize) {
    if world.academies.schools[i].students.len() >= PLACES || !world.academies_rng.gen_bool(ENROLS) {
        return;
    }
    let (cell, kind, head) = (world.academies.schools[i].cell, world.academies.schools[i].kind, world.academies.schools[i].head);
    let tribe = world.tribes[t].id;
    let month = world.month;
    let fit = |id: SimId| {
        let s = world.sim(id);
        id != head && !crate::living::is(world, id) && s.age < ages::ADULT + YOUNG && own_master(world, id) && writing::literate(s)
            && !schooled(world, id, kind) && !heads(world, id) && !studying(world, id) && month >= s.settled_until
    };
    let mut best: Option<(f32, SimId)> = None;
    let mut consider = |id: SimId, from: f32| {
        let s = world.sim(id);
        let pays = means(world, id) >= TUITION;
        if !pays && s.t(Trait::Intelligence) < BRIGHT {
            return;
        }
        let keen = from * (s.t(Trait::Intelligence) + s.t(Trait::Inventiveness)) / 200.0;
        if best.is_none_or(|(k, b)| keen > k || keen == k && id < b) {
            best = Some((keen, id));
        }
    };
    for id in living_at(world, t, cell) {
        if fit(id) {
            consider(id, 1.0);
        }
    }
    for b in 0..world.tribes.len() {
        if b == t || world.tribes[b].outcast.is_some() || !world.in_touch(t, b) || world.relation(tribe, world.tribes[b].id) < 0.0 {
            continue;
        }
        for &id in &world.tribes[b].members {
            if fit(id) {
                consider(id, ABROAD);
            }
        }
    }
    let Some((keen, id)) = best else { return };
    if !world.academies_rng.gen_bool(keen.clamp(0.0, 1.0) as f64) {
        return;
    }
    if means(world, id) >= TUITION {
        give(world, i, id, TUITION);
    }
    world.academies.schools[i].students.push((id, month));
    world.stats.academies.students += 1;
    if world.sim(id).tribe != tribe {
        world.stats.academies.foreign += 1;
    }
}

/// A devout chief may not suffer a school that teaches people to doubt.
fn crackdown(world: &mut World, i: usize, t: usize) -> bool {
    let s = &world.academies.schools[i];
    let (tribe, head, doubt) = (s.tribe, s.head, s.doubt);
    if s.kind != Kind::Philosophy || doubt < SCEPTIC {
        return false;
    }
    let Some(chief) = world.tribes[t].chief.filter(|&c| world.sim(c).alive && c != head && !crate::living::is(world, c)) else { return false };
    let devotion = world.sim(chief).norms[FAITH];
    if devotion < DEVOUT {
        return false;
    }
    let temple = statecraft::on(world) && world.tribes[t].state.regime == Regime::Temple;
    let chance = CRACKDOWN * (devotion - DEVOUT) / (1.0 - DEVOUT) * doubt * if temple { TEMPLE } else { 1.0 };
    if !world.academies_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
        return false;
    }
    let harsh = world.tribes[t].customs[HARSHNESS];
    let killed = harsh >= HANGS && world.academies_rng.gen_bool(harsh.clamp(0.0, 1.0) as f64);
    let taught: Vec<SimId> = world.academies.schools[i].students.iter().map(|x| x.0)
        .chain(world.academies.schooled.iter().filter(|&(&(_, k), &school)| k == Kind::Philosophy && school == (s.cell, s.since)).map(|(&(id, _), _)| id))
        .filter(|&id| world.sim(id).alive && world.sim(id).tribe == tribe).collect();
    for id in taught {
        world.sim_mut(id).grievance += AGGRIEVED;
    }
    // A death is told of where it happens.
    if killed {
        world.stats.academies.killed += 1;
        world.kill_by(head, DeathCause::Punishment, Some(chief), Some(format!("and shut the school of the {} for teaching the young to doubt the gods", people(tribe))));
    } else {
        if !world.exiles.iter().any(|x| x.0 == head) {
            world.exiles.push((head, tribe));
        }
        world.chronicle(ChronicleKind::Leadership, 2, tribe, format!("{} shut the school of the {} and drove {} out for teaching the young to doubt the gods", person(chief), people(tribe), person(head)));
    }
    true
}

fn close(world: &mut World, i: usize, end: End) {
    let s = world.academies.schools.remove(i);
    let tally = &mut world.stats.academies;
    tally.unfinished += s.students.len() as u32;
    match end {
        End::Want => tally.failed += 1,
        End::Lost => tally.lost += 1,
        End::Closed => {
            tally.closed += 1;
            return;
        }
    }
    let years = (world.month - s.since) / 12;
    if years >= 10 && world.tribe_index(s.tribe).is_some() {
        let why = if end == End::Want { "with nobody left to keep it" } else { "with nobody left to teach there" };
        world.chronicle(ChronicleKind::Tribe, 1, s.tribe, format!("The school of {} of the {} closed after {years} years, {why}", s.kind.name(), people(s.tribe)));
    }
}

// ---- Physicians ----

/// What is left of a danger to a patient of the active tribe or between peoples' months
/// with a physician of the schools at hand: the healer already there, if they are one, or
/// else one in their town, if the household can spare the fee. `risk` is what it was.
pub(crate) fn care(world: &mut World, patient: SimId, healer: Option<SimId>, risk: f64, birth: bool) -> f64 {
    let s = world.sim(patient);
    let trained = |h: &SimId| schooled(world, *h, Kind::Physic) && tech::masters(world, world.sim(*h), Tech::Physic);
    let near = || world.academies.physicians.get(&(s.tribe, s.camp)).and_then(|d| skills::best(world, d.iter().copied().filter(|&d| {
        let doctor = world.sim(d);
        d != patient && doctor.alive && doctor.tribe == s.tribe && doctor.camp == s.camp
    }), skills::HEALING));
    let Some(doctor) = healer.filter(trained).or_else(near) else { return 1.0 };
    let payer = disease::payer(world, s);
    if payer != disease::payer(world, world.sim(doctor)) {
        if world.sim(payer).store < AFFORD * FEE {
            return 1.0;
        }
        world.sim_mut(payer).store -= FEE;
        household::put(world, doctor, FEE);
        world.stats.academies.fees += FEE;
    }
    if healer != Some(doctor) {
        skills::nurse(world, doctor);
    }
    let left = tech::healed(world, Some(doctor), if birth { BIRTH_CARE } else { SCHOOLED_CARE });
    let tally = &mut world.stats.academies;
    if birth { tally.births += 1 } else { tally.patients += 1 }
    tally.averted += risk * (1.0 - left);
    left
}

// ---- Jurists ----

/// Whether the active tribe has a jurist of the schools.
pub(crate) fn counsel(world: &World) -> bool {
    on(world) && world.academies.jurists.get(&world.tribe.id).is_some_and(|&n| n > 0)
}

/// How much sooner theft at the active tribe's court comes out.
pub(crate) fn finds_out(world: &World) -> f32 {
    if counsel(world) { COUNSEL } else { 1.0 }
}

/// What is left of the chance that the wrong one is blamed.
pub(crate) fn fair(world: &World) -> f32 {
    if counsel(world) { FAIR } else { 1.0 }
}

/// Whether someone was taught the law at a school.
pub(crate) fn jurist(world: &World, id: SimId) -> bool {
    on(world) && schooled(world, id, Kind::Law)
}

/// What jurists add to how far a lender of a people can count on its written law.
pub(crate) fn upheld(world: &World, tribe: u32) -> f32 {
    if world.academies.jurists.get(&tribe).is_some_and(|&n| n > 0) { JURISTS } else { 0.0 }
}

// ---- Telling of it ----

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.academies;
    let a = &world.academies;
    let [physic, law, philosophy] = t.graduates;
    let physicians: usize = a.physicians.values().map(Vec::len).sum();
    let jurists: u32 = a.jurists.values().sum();
    format!(
        "Schools: {} open of {} founded ({} for want of patrons, {} with no library, town or master left, {} shut by devout chiefs, {} masters put to death); {:.0} months of food given; {} students, {} from other peoples, {} gone before they were done and {} still there when their school closed; {} physicians, {} jurists and {} philosophers taught, who came away with {} crafts; {} living physicians attended {} of the sick and {} births for {:.0} in fees, some {:.1} deaths fewer than expected; {} jurists living, at {} thefts found out at court",
        a.schools.len(), t.founded, t.failed, t.lost, t.closed, t.killed, t.given, t.students, t.foreign, t.left, t.unfinished,
        physic, law, philosophy, t.crafts, physicians, t.patients, t.births, t.fees, t.averted, jurists, t.counsel
    )
}

pub(crate) const CSV_HEAD: &str = ",schools,school_students,school_physicians,school_jurists,schooled_patients,schooled_births,school_deaths_averted,schools_failed,schools_shut";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{},{},{},{},{},{:.1},{},{}", self.schools, self.students, self.physicians, self.jurists, self.patients, self.births, self.averted, self.failed, self.closed)
    }
}

pub(crate) fn year(world: &World) -> Year {
    if !on(world) {
        return Year::default();
    }
    let (a, t) = (&world.academies, &world.stats.academies);
    Year {
        schools: a.schools.len() as u32,
        students: a.schools.iter().map(|s| s.students.len() as u32).sum(),
        physicians: a.physicians.values().map(|d| d.len() as u32).sum(),
        jurists: a.jurists.values().sum(),
        patients: t.patients,
        births: t.births,
        averted: t.averted,
        failed: t.failed,
        closed: t.closed,
    }
}

/// For the live view: each school as `[parcel, people, what it teaches, students]`.
pub(crate) fn shown(world: &World) -> String {
    if !on(world) {
        return String::new();
    }
    let schools: Vec<String> = world.academies.schools.iter().map(|s| format!("[{},{},{},{}]", s.cell, s.tribe, text(s.kind.name()), s.students.len())).collect();
    format!(",\"schools\":[{}]", schools.join(","))
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    let a = &world.academies;
    if a.schools.is_empty() && a.schooled.is_empty() {
        return;
    }
    mix(a.schools.len() as u32);
    for s in &a.schools {
        [s.cell as u32, s.tribe, s.since, s.kind as u32, s.head, s.doubt.to_bits(), s.larder.to_bits(), s.paid_until, s.unpaid, s.students.len() as u32].into_iter().for_each(&mut mix);
        for &(id, since) in &s.students {
            mix(id);
            mix(since);
        }
    }
    mix(a.schooled.len() as u32);
    for (&(id, k), &(cell, since)) in &a.schooled {
        mix(cell as u32);
        mix(since);
        mix(id);
        mix(k as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::belief;
    use crate::letters::Library;
    use crate::world::Config;

    /// Two peoples who keep records, the first with a town and a library in it, six grown
    /// people there who read, a clever master and a rich patron. Nobody's month is running.
    fn world(master: &[Tech]) -> (World, Vec<SimId>, Vec<SimId>, usize) {
        let cfg = Config {
            academies: true,
            letters: true,
            civic: true,
            advanced_tech: true,
            writing: true,
            belief: true,
            trade: true,
            terrain: true,
            camps: true,
            urbanisation: true,
            founding_tribes: 2,
            ..Config::bare()
        };
        let mut w = World::new(cfg, 4);
        let home = w.tribes[0].cells[0];
        for t in 0..2 {
            let (m, cell) = (w.tribes[t].members.clone(), w.tribes[t].cells[0]);
            for &id in &m {
                let s = w.sim_mut(id);
                (s.knows, s.faith, s.camp, s.store, s.starvation) = (0, belief::NO_FAITH, cell, 0.0, 0.0);
                s.traits.set(Trait::Intelligence, 40.0);
                s.traits.set(Trait::Generosity, 0.0);
            }
            w.tribes[t].chief = Some(m[0]);
        }
        w.land.tier[home] = Tier::Town;
        let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        let reads = tech::with(&[Tech::Writing, Tech::Granary, Tech::Fortification]);
        for &id in &a[..7] {
            let s = w.sim_mut(id);
            (s.knows, s.age) = (reads, 300);
        }
        let s = w.sim_mut(a[1]);
        (s.knows, s.age) = (reads | tech::with(master), 400);
        s.traits.set(Trait::Intelligence, 100.0);
        let s = w.sim_mut(a[2]);
        s.store = 60.0;
        s.traits.set(Trait::Generosity, 100.0);
        let id = w.tribes[0].id;
        w.libraries.push(Library { cell: home, tribe: id, since: 0, holds: tech::with(&[Tech::Masonry]) });
        (w, a, b, home)
    }

    fn until(w: &mut World, done: impl Fn(&World) -> bool) {
        for _ in 0..5_000 {
            if done(w) {
                return;
            }
            w.month += 1;
            month(w);
        }
        panic!("it never came to that");
    }

    #[test]
    fn whoever_is_played_neither_founds_nor_pays_for_nor_closes_a_school() {
        let (mut w, a, _, _) = world(&[]);
        w.sim_mut(a[1]).norms[FAITH] = 0.0;
        w.sim_mut(a[0]).norms[FAITH] = 0.0;
        for id in [a[1], a[2]] {
            crate::living::act(&mut w, crate::god::Act::Live(Some(id))).unwrap();
            for _ in 0..500 { found(&mut w); }
            assert!(w.academies.schools.is_empty());
        }
        crate::living::act(&mut w, crate::god::Act::Live(Some(a[3]))).unwrap();
        until(&mut w, |w| !w.academies.schools.is_empty());
        w.sim_mut(a[3]).traits.set(Trait::Intelligence, 90.0);
        w.sim_mut(a[3]).store = 10.0;
        for _ in 0..500 { enrol(&mut w, 0, 0); }
        assert!(!studying(&w, a[3]));
        w.sim_mut(a[0]).norms[FAITH] = 1.0;
        crate::living::act(&mut w, crate::god::Act::Live(Some(a[0]))).unwrap();
        for _ in 0..500 { assert!(!crackdown(&mut w, 0, 0)); }
    }

    #[test]
    fn a_new_master_is_not_taken_from_another_schools_students() {
        for one in [false, true] {
            let (mut w, a, _, home) = world(&[Tech::Herbalism, Tech::Physic]);
            until(&mut w, |w| !w.academies.schools.is_empty());
            let first = w.academies.schools[0].clone();
            let (kind, t) = (first.kind, w.tribes.iter().position(|x| x.id == first.tribe).unwrap());
            let fit = |w: &World, id: SimId| id != first.head && own_master(w, id) && kind.taught_by(w, w.sim(id));
            // The ablest of the rest studies at a second school of the town.
            let pupil = *a.iter().find(|&&id| fit(&w, id)).unwrap_or(&a[3]);
            let knows = w.sim(first.head).knows;
            let s = w.sim_mut(pupil);
            (s.knows, s.age, s.camp) = (knows, 400, home);
            s.traits.set(Trait::Intelligence, 100.0);
            let other = *a.iter().find(|&&id| id != pupil && id != first.head && !heads(&w, id)).unwrap();
            w.academies.schools.push(School { head: other, students: vec![(pupil, w.month)], ..first.clone() });
            w.academies.schools[0].students.retain(|x| x.0 != pupil);
            w.sim_mut(first.head).alive = false;
            w.cfg.one_school = one;
            master(&mut w, 0, t);
            assert_eq!(w.academies.schools[0].head == pupil, !one);
        }
    }

    #[test]
    fn a_rich_patron_keeps_a_physician_who_teaches_physic_and_nothing_without_the_switch() {
        let (mut w, a, _, home) = world(&[Tech::Herbalism, Tech::Physic]);
        w.cfg.academies = false;
        assert!(!on(&w));
        w.cfg.academies = true;
        until(&mut w, |w| !w.academies.schools.is_empty());
        let s = &w.academies.schools[0];
        assert!((s.cell, s.kind, s.head) == (home, Kind::Physic, a[1]));
        assert!(w.sim(a[2]).store < 60.0 && w.stats.academies.given > 0.0);
        // A clever young reader with the means to pay comes, and goes out a physician.
        let s = w.sim_mut(a[3]);
        s.traits.set(Trait::Intelligence, 90.0);
        s.store = 10.0;
        until(&mut w, |w| schooled(w, a[3], Kind::Physic));
        let k = w.sim(a[3]).knows;
        assert!(tech::knows(k, Tech::Physic) && tech::knows(k, Tech::Masonry), "the school's craft, and one from the library");
        month(&mut w);
        let tribe = w.tribes[0].id;
        assert_eq!(w.academies.physicians.get(&(tribe, home)), Some(&vec![a[3]]));
    }

    #[test]
    fn a_household_that_can_pay_sends_for_the_physician_and_one_that_cannot_does_not() {
        let (mut w, a, _, _) = world(&[Tech::Herbalism, Tech::Physic]);
        w.academies.schooled.insert((a[1], Kind::Physic), (0, 0));
        count(&mut w);
        let patient = a[5];
        w.sim_mut(patient).store = 0.5;
        assert_eq!(care(&mut w, patient, None, 0.1, false), 1.0);
        w.sim_mut(patient).store = 10.0;
        let left = care(&mut w, patient, None, 0.1, false);
        assert!(left < 1.0 && w.sim(patient).store < 10.0 && w.sim(a[1]).store > 0.0);
        let births = care(&mut w, patient, None, 0.02, true);
        assert!(births < left && w.stats.academies.births == 1 && w.stats.academies.patients == 1);
        assert!(w.stats.academies.averted > 0.0);
        w.sim_mut(a[1]).camp = w.sim(a[5]).camp + 1;
        assert_eq!(care(&mut w, patient, None, 0.1, false), 1.0);
    }

    #[test]
    fn jurists_make_a_court_fairer_and_a_written_law_surer() {
        let (mut w, a, _, _) = world(&[Tech::WrittenLaw]);
        let tribe = w.tribes[0].id;
        assert_eq!(upheld(&w, tribe), 0.0);
        w.academies.schooled.insert((a[1], Kind::Law), (0, 0));
        count(&mut w);
        assert_eq!(upheld(&w, tribe), JURISTS);
        w.activate(0);
        assert!(counsel(&w) && finds_out(&w) > 1.0 && fair(&w) < 1.0);
        w.activate(0);
        w.activate(1);
        assert!(!counsel(&w) && finds_out(&w) == 1.0 && fair(&w) == 1.0);
    }

    #[test]
    fn a_second_school_leaves_the_first_degree_intact_and_a_lost_people_leaves_no_school() {
        let (mut w, a, _, home) = world(&[Tech::WrittenLaw]);
        until(&mut w, |w| !w.academies.schools.is_empty());
        w.academies.schooled.insert((a[3], Kind::Philosophy), (home, 0));
        graduate(&mut w, 0, a[3], a[1]);
        assert!(schooled(&w, a[3], Kind::Law) && schooled(&w, a[3], Kind::Philosophy));
        w.academies.schools[0].tribe = u32::MAX;
        w.libraries.clear();
        month(&mut w);
        assert!(w.academies.schools.is_empty());
        assert_eq!(w.stats.academies.lost, 1);
    }

    #[test]
    fn a_school_nobody_keeps_closes_in_hard_times() {
        let (mut w, a, _, _) = world(&[Tech::WrittenLaw]);
        until(&mut w, |w| !w.academies.schools.is_empty());
        assert_eq!(w.academies.schools[0].kind, Kind::Law);
        // Nothing is left to give, and the master was paid only for so long.
        for &id in &a {
            w.sim_mut(id).store = 0.0;
        }
        until(&mut w, |w| w.academies.schools.is_empty());
        assert_eq!((w.stats.academies.failed, w.stats.academies.closed), (1, 0));
    }

    #[test]
    fn a_devout_harsh_chief_shuts_a_school_of_doubters() {
        let (mut w, a, _, _) = world(&[]);
        w.sim_mut(a[1]).norms[FAITH] = 0.0;
        w.sim_mut(a[0]).norms[FAITH] = 0.0;
        until(&mut w, |w| !w.academies.schools.is_empty());
        assert!(w.academies.schools[0].kind == Kind::Philosophy && w.academies.schools[0].doubt == 1.0);
        // The town's readers come to care less for the gods.
        let before = w.sim(a[4]).norms[FAITH];
        w.month += 1;
        month(&mut w);
        assert!(w.sim(a[4]).norms[FAITH] < before || before == 0.0);
        w.sim_mut(a[0]).norms[FAITH] = 1.0;
        w.tribes[0].customs[HARSHNESS] = 1.0;
        until(&mut w, |w| w.academies.schools.is_empty());
        assert_eq!(w.stats.academies.closed, 1);
        assert_eq!(w.sim(a[1]).death, Some(DeathCause::Punishment));
    }
}
