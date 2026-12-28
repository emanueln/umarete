//! Priests from beyond the sea, who came to stay.
//!
//! Every realm over the horizon has a god of its own (see `offmap`). For a long time all that the island sees of it is
//! what sailors mutter on the beach. But now and then someone gets off a ship and doesn't get on again: a **priest**, who has
//! left everything behind to tell strangers of that god. They come more often where ships come often, less while there is war
//! at home, and then again some come because of it. The first to bring a realm's god ashore, be it a priest, a raider
//! or a merchant's son, makes it one of the island's **faiths**, and whoever brings it later brings the same one.
//!
//! Such a priest is a person like any other. They have to eat, and come with a sack of food, a craft (healing, or
//! letters where people know what those are) and a tongue nobody understands. Someone may take them in. They forage badly, are paid
//! when they heal, get a part of what is offered to their god, and live at the table of a chief or a patron if one of those wants them there.
//! They learn how people here speak month by month, and until then preach to the deaf. Whoever nobody listens to loses heart, and
//! goes home with a ship, or stays and speaks of it no more.
//!
//! **Whom they turn to** depends on them. The ambitious go to the chief and those around him, others to the poor, the hungry, the
//! enslaved and the bitter, who have the most reason to listen. Anyone takes up the god as they would any other, by `pantheon::turn`, a little at a time.
//!
//! **The chief** has a say. Ships that come more gladly are worth something to him, and so is a healer. A god who isn't his, with
//! followers who grumble, isn't, and the priests who are there already tell him what they think. He welcomes the stranger, shrugs, or
//! forbids them to preach. That is the only word on it, and holds for as long as he leads. Some obey it. Those who don't may be driven out or put to death, and
//! whatever a priest is driven out or put to death for gets known beyond the sea, where ships then pass that coast by. Some of the dead priest's people lose
//! their nerve, and some hold on all the harder. Whom nobody takes in after that lives among outcasts, until a ship puts in near by.
//!
//! **What comes of it** is for ordinary rules to say. A pupil may become a priest of that god if someone feeds them. Followers build
//! it a small shrine. Ships ask a little less of those who share their god, and like it better there, raiders who share a god with their prey are led to
//! spare them, and those ashore who hate their own masters help them the sooner for it. People who were abroad may bring the god home by themselves.
//!
//! It needs the world beyond the sea, belief, and many gods, and does nothing without them. With `--no-levant` realms still have a god, but no
//! name for it: it is the faith of that realm. What is decided here draws from `World::missions_rng`, and what follows from it elsewhere, such as a trial or a
//! month's work, from the streams of those. With `--no-foreign-priests` none of this happens, and worlds are the same as before to the last bit.

use crate::belief::{self, NO_FAITH};
use crate::camp::{self, NO_CAMP};
use crate::chronicle::list;
use crate::culture::{self, FAITH, HARSHNESS};
use crate::farm;
use crate::food;
use crate::genes::{Genome, Trait};
use crate::intertribal;
use crate::letters;
use crate::levant;
use crate::marriage;
use crate::maths::pick;
use crate::names::{FAMILY_COUNT, root};
use crate::offmap;
use crate::pantheon::{self, Cause, Origin, Trouble, Vow};
use crate::rest::TRAIN_FOOD;
use crate::skills;
use crate::social;
use crate::roles;
use crate::specialists::{self, Role};
use crate::sim::{DeathCause, Sim, SimId, ages};
use crate::tech::{self, Knowledge, Tech};
use crate::tongue;
use crate::world::{ChronicleKind, Tribe, World, people, person};
use crate::writing;
use rand::Rng;
use std::collections::BTreeMap;

// ---- Coming ashore ----

/// Chance that a ship which called leaves a priest behind: from a realm that hardly knows the island, and from one as fond of it as
/// can be; and the chance that a ship from a realm at its worst has one on board who fled.
const COMES: (f32, f32) = (0.015, 0.05);
const FLEES: f32 = 0.3;
/// How much less for each priest from there who is on the island already, and among people whom raiders from there have robbed, and for how
/// long that is remembered.
const ANOTHER: f32 = 0.3;
const HATED: f32 = 0.25;
const REMEMBERED: u32 = 12 * 25;
/// Ages in years, how devout they are at least, months of food they bring, and how good they are at finding any here next to others.
const AGES: (u32, u32) = (22, 45);
const DEVOTION: f32 = 0.7;
const PROVISIONS: f32 = 4.0;
const STRANGE_LAND: f32 = 0.5;
/// How good a healer one who heals is, and share of those who do where letters are known.
const HEALER: f32 = 0.6;
const HEALS: f64 = 0.6;
/// How many on the beach they ask for a place to stay.
const ASKS: usize = 4;

// ---- Living there ----

/// What they understand and say on the first day of a tongue that isn't theirs, and share of the rest a middling mind picks up in a month among
/// people who speak it. From this much on they can speak to a chief.
const FIRST_WORDS: f32 = 0.05;
const LEARNS: f32 = 0.035;
const BE_HEARD: f32 = 0.25;
/// Share of their time they give to their god while they have eaten, and while they haven't.
const SERVICE: (f32, f32) = (0.5, 0.15);
/// Share of a patron's devotion from which they feed a priest of a god at their own table.
const PATRON: f32 = 0.3;
/// What someone writes for a chief who has no scribe is worth to him each month, and what he has to have for it.
const CLERKS_FEE: f32 = 0.15;
const CAN_PAY: f32 = 6.0;
/// Monthly chance that someone fully given to a god who has its priest there gives something unasked.
const GIVES: f32 = 0.15;
/// What the most open-handed follower gives a priest who goes hungry in a month, and what they keep back for themselves.
const ALMS: f32 = 0.5;
const KEEPS: f32 = 2.0;
/// What a month among people of whom none believe them, a month of hunger and a ban on preaching take from their heart, and what someone who
/// listened gives back.
const WEARY: f32 = 0.01;
const HUNGER: f32 = 0.04;
const SILENCED: f32 = 0.02;
const HEARTENED: f32 = 0.08;
/// What being driven out takes from it.
const OUSTED: f32 = 0.3;
/// Months after which one who has lost heart and hasn't found a ship stays for good, and how many parcels outcasts walk to one.
const NO_SHIP: u32 = 36;
const WALKS: usize = 3;

// ---- Preaching ----

/// How many people someone with all month for it speaks to for a while, and the chance that one who understands every word and is
/// neither for nor against it is won over a little. That comes to about as much in a year as a priest of the island's own does.
const TALKS: f32 = 4.0;
const MOVED: f32 = 0.05;
/// How many times as often they seek out the great, or those who are badly off, if they are wholly that way inclined.
const TO_COURT: f32 = 12.0;
const TO_THE_POOR: f32 = 4.0;
/// How much more readily those listen who have reason to, for each: the hungry and the held, the bitter, and those who already know that god by its name.
const IN_NEED: f32 = 0.5;
const BITTER: f32 = 0.5;
const KNOWS_THE_NAME: f32 = 0.5;
/// Share someone has to have in a god to be asked nothing more.
const CONVINCED: f32 = 0.5;
/// How much of their time the forbidden give it who go on in secret.
const IN_SECRET: f32 = 0.3;

// ---- What the chief makes of it ----

/// Monthly chance that a chief makes up his mind about someone new, and that he thinks it over again.
const MAKES_UP: f64 = 0.15;
const THINKS_AGAIN: f64 = 1.0 / 60.0;
/// What counts with him, at the most: the ships, a craft he has use for, the god if he shares it, the grumbling of its followers, each priest of another god, what
/// raiders from there did, and his mood.
const SHIPS: f32 = 0.6;
const USEFUL: f32 = 0.15;
const SHARES_IT: f32 = 1.0;
const GRUMBLING: f32 = 1.5;
const RIVALS: f32 = 0.15;
const ROBBED: f32 = 0.5;
const MOOD: f32 = 0.25;
/// From where he welcomes them, and forbids them to preach.
const WELCOMES: f32 = 0.3;
const FORBIDS: f32 = -0.3;
/// Monthly chance that a priest who preaches against his word is caught, and that this costs them their life with the harshest chief of the
/// fiercest people.
const CAUGHT: f64 = 0.1;
const PUT_TO_DEATH: f32 = 0.7;
/// How bad the news of either is beyond the sea, and how much of a realm's gladness and of a port's name that takes.
const DRIVEN_OUT: f32 = 0.4;
const KILLED: f32 = 1.0;
const COOLS: f32 = 0.3;
const SHUNS: f32 = 0.8;
/// How bitter the followers of one who was killed are towards whoever did it.
const MOURNS: f32 = 0.4;

// ---- What comes of it ----

/// Most a ship takes off its prices for those who share its god, and what its crew thinks a stop among them is worth beside what they sold.
const TERMS: f32 = 0.15;
const AMONG_FRIENDS: f32 = 3.0;
/// How much less raiders like to land among people who share their god, how much of a camp's works a friend ashore is worth to them, and the most.
const SPARED: f32 = 0.4;
const GUIDE: f32 = 0.15;
const GUIDES: f32 = 0.5;
/// Grievance from which someone may help raiders sooner than fight them, and share of those as bitter as can be, or held, who do if the raiders' god means
/// nothing to them. Of those who are wholly given to it all do.
const TRAITOR: f32 = 0.6;
const HATES: f32 = 0.1;
/// Chance that one of a crew who has seen a god's own land takes it up, if they are as open to it as can be.
const SEEN_THERE: f32 = 0.2;
/// Chance that those who come back after generations over there worship like the people among whom they lived, and the share of it for each
/// hundred years.
const LIVED_THERE: f64 = 0.5;
const EACH_CENTURY: f32 = 0.4;
/// Monthly chance that a priest finds a pupil among the devout, how long they teach one at least, and how many times in a year what they say brings the
/// pupil nearer to the god.
const FINDS_PUPIL: f64 = 0.04;
const TEACHES: u32 = 48;
const LESSONS: f32 = 2.0;
/// Followers it takes to raise a shrine, how many of them work on it in a month, share of the month they give, and months of work it wants, which is a third of
/// what a monument does.
const FLOCK: usize = 4;
const BUILDERS: usize = 4;
const BUILDS: f32 = 0.2;
const SHRINE_WORK: f32 = 12.0;
/// How many more people come by to hear a priest who has one.
const DRAWS: f32 = 0.25;

/// What someone knows that is of use to strangers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Craft {
    Healing,
    Letters,
}

/// What the chief of the people they live among has said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Nothing,
    Welcome,
    Ignored,
    Forbidden,
}

/// How it ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Of old age, sickness, in childbed or by some mishap.
    Died,
    Starved,
    /// By others: raiders, robbers, and those they had a quarrel with.
    Slain,
    /// By order of a chief, for something other than their god.
    Executed,
    /// By order of a chief, for preaching.
    Killed,
    /// By raiders or corsairs.
    CarriedOff,
    WentHome,
    GaveUp,
}

pub const ENDS: usize = 8;
const TOLD: [&str; ENDS] = ["died of age, sickness or mishap", "starved", "killed by others", "put to death for a crime", "put to death for preaching", "carried off over the sea", "went home again", "gave up preaching"];

/// A priest who came to stay.
#[derive(Clone, Debug)]
pub struct Mission {
    pub priest: SimId,
    /// The realm they came from, its god, and when.
    pub realm: usize,
    pub faith: u32,
    pub came: u32,
    pub craft: Craft,
    /// The people they live among, by tribe id, and who took them in.
    pub people: u32,
    pub host: Option<SimId>,
    /// Whether anyone ever did, whether those people are outcasts, whether corsairs have caught them, and whether they were driven out this month.
    housed: bool,
    outcast: bool,
    caught: bool,
    ousted: bool,
    pub answer: Answer,
    /// The chief who gave it, and whether the priest goes on in spite of it.
    judge: Option<SimId>,
    defies: bool,
    /// How well they speak each tongue, and how much heart they have left, 0 to 1. Whoever has none waits for a ship since then.
    speaks: [f32; FAMILY_COUNT],
    heart: f32,
    waits: Option<u32>,
    pupil: Option<(SimId, u32)>,
    /// Pupils who became priests, people who first heard of the god from them and took it up, and the most followers they had around them.
    pub ordained: u32,
    pub won: u32,
    flock: u32,
    pub most: u32,
    /// Which answers they have had from any chief: welcome, a shrug, a ban.
    pub said: [bool; 3],
    pub end: Option<(End, u32)>,
}

/// All that is remembered of it.
#[derive(Clone, Debug, Default)]
pub struct State {
    pub missions: Vec<Mission>,
    /// When raiders from a realm last robbed a people, by its number and tribe id.
    robbed: BTreeMap<(usize, u32), u32>,
    /// Shrines that followers built, or began: at which parcel, to which god, and how much of it stands.
    shrines: Vec<(usize, u32, f32)>,
    /// What was done to a priest that nobody in their realm has heard of yet: which realm, the parcels of those who did it, and how bad it was.
    tidings: Vec<(usize, Vec<usize>, f32)>,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub came: u32,
    pub fled: u32,
    pub healers: u32,
    pub taken_in: u32,
    /// How many were ever welcomed by a chief, shrugged at and forbidden to preach; and those who preached on, and who were driven out for it.
    pub answers: [u32; 3],
    pub defied: u32,
    pub silenced: u32,
    /// How often one was driven out for anything, how often one came to live among outcasts, and those who ended there.
    pub driven_out: u32,
    pub outcasts: u32,
    pub lost_there: u32,
    pub ends: [u32; ENDS],
    /// Family from here whom those who went home took along.
    pub family: u32,
    /// People who first took up a god from them, and by having been abroad.
    pub won: u32,
    pub abroad: u32,
    pub ordained: u32,
    pub shrines: u32,
    /// Followers who held on when their priest was killed, and who lost their nerve.
    pub held_on: u32,
    pub fell_away: u32,
    /// People who helped raiders from a realm, and those of them who shared its god.
    pub guides: u32,
    pub same_god: u32,
    /// Fed by a chief or patron, in months.
    pub kept: u32,
    pub months: u32,
}

/// How it stands at the end of a year.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Year {
    came: u32,
    here: u32,
    killed: u32,
    /// Grown-ups with some share in a god from beyond the sea, those who hold one first, and its priests born here.
    pub followers: u32,
    pub first: u32,
    pub priests: u32,
}

pub fn on(world: &World) -> bool {
    world.cfg.foreign_priests && offmap::on(world) && pantheon::on(world)
}

// ---- The god of a realm ----

/// The faith of a realm as it goes by now, if anyone has brought it to the island yet.
pub(crate) fn god_of(world: &World, r: usize) -> Option<u32> {
    if !on(world) {
        return None;
    }
    world.offmap.realms.get(r).and_then(|x| x.faith).map(|f| pantheon::now(world, f))
}

/// The same, for someone who brings it: it is new to the island the first time, and `tribe` are the people who first saw it there.
pub(crate) fn bring(world: &mut World, r: usize, tribe: u32) -> u32 {
    if let Some(god) = god_of(world, r) {
        return god;
    }
    let cult = world.offmap.realms[r].cult;
    let faith = land_with(world, r, tribe, cult);
    world.offmap.realms[r].faith = Some(faith);
    faith
}

/// All gods of a realm that are known on the island.
fn gods_of(world: &World, r: usize) -> Vec<u32> {
    let mut all: Vec<u32> = god_of(world, r).into_iter().collect();
    if roles::on(world) {
        for f in world.faiths.iter().filter(|f| f.land == Some(r)) {
            let god = pantheon::now(world, f.id);
            if !all.contains(&god) {
                all.push(god);
            }
        }
    }
    all
}

/// The same as `bring` where a realm has several gods (see `roles`): `which`, or whichever of them it is that someone serves or has seen.
/// Where no priests come from over the sea, settlers still bring their gods, and each of them only once.
pub(crate) fn bring_one(world: &mut World, r: usize, tribe: u32, which: Option<&'static levant::Cult>) -> u32 {
    if !roles::on(world) || !levant::on(world) {
        return bring(world, r, tribe);
    }
    let all: Vec<&'static levant::Cult> = levant::lore(world).tradition(world.offmap.realms[r].language.family).collect();
    let cult = which.unwrap_or_else(|| all[pick(&mut world.roles_rng, all.len())]);
    if on(world) && world.offmap.realms[r].cult == Some(cult) {
        return bring(world, r, tribe);
    }
    let here = world.faiths.iter().find(|f| f.land == Some(r) && levant::god(world, f.id) == Some(cult.god)).map(|f| f.id);
    match here {
        Some(f) => pantheon::now(world, f),
        None => land_with(world, r, tribe, Some(cult)),
    }
}

/// A god of a realm is seen on the island for the first time.
fn land_with(world: &mut World, r: usize, tribe: u32, cult: Option<&'static levant::Cult>) -> u32 {
    let realm = &world.offmap.realms[r];
    let (customs, tongue, name) = (realm.customs, realm.language.family, realm.name.clone());
    let faith = belief::found(world, tribe, customs, None);
    levant::take_cult(world, faith, tongue, &customs, cult, None);
    levant::of_land(world, faith, &name);
    world.faiths[faith as usize - 1].land = Some(r);
    // They have worshipped it for longer than anyone here can tell, so what this people did to others is no part of it.
    pantheon::begins(world, faith, Origin::Old, u32::MAX);
    faith
}

/// How much of a people's devotion goes to the god of a realm.
fn shared(world: &World, r: usize, t: &Tribe) -> f32 {
    gods_of(world, r).into_iter().fold(0.0, |all, god| all + pantheon::held(t, god))
}

/// Whether someone worships a god of the same name as this one already, held to be another.
fn knows_the_name(world: &World, s: &Sim, faith: u32) -> bool {
    levant::god(world, faith).is_some_and(|name| pantheon::gods(s).any(|(g, _)| g != faith && levant::god(world, g) == Some(name)))
}

// ---- Ships ----

/// What a ship asks next to its usual price of the people at `t`.
pub(crate) fn terms(world: &World, r: usize, t: usize) -> f32 {
    1.0 - TERMS * shared(world, r, &world.tribes[t])
}

/// What its crew thinks of a stop among them, beside what they sold.
pub(crate) fn among_friends(world: &World, r: usize, t: usize) -> f32 {
    AMONG_FRIENDS * shared(world, r, &world.tribes[t])
}

/// A ship of a realm has called at these camps. It brings news home, takes along priests who have had enough, and
/// may leave another behind.
pub(crate) fn ship(world: &mut World, r: usize, stops: &[usize]) {
    if !on(world) {
        return;
    }
    hear(world, r);
    take_home(world, stops);
    let (turmoil, fond) = (world.offmap.realms[r].turmoil, world.offmap.realms[r].drawn);
    let there = living(world).filter(|&k| world.missions.missions[k].realm == r).count();
    let settles = (COMES.0 + (COMES.1 - COMES.0) * fond) * (1.0 - turmoil);
    let flees = FLEES * turmoil * turmoil;
    let chance = (settles + flees) * ANOTHER.powi(there as i32);
    if !world.missions_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
        return;
    }
    let cell = stops[pick(&mut world.missions_rng, stops.len())];
    let Some(t) = who_lives_at(world, cell) else { return };
    let robbed = robbed(world, r, world.tribes[t].id);
    if robbed && !world.missions_rng.gen_bool(HATED as f64) {
        return;
    }
    let fled = world.missions_rng.gen_bool((flees / (settles + flees)).clamp(0.0, 1.0) as f64);
    come_ashore(world, r, t, cell, fled);
}

/// The missions that are still going on, by their places.
fn living(world: &World) -> impl Iterator<Item = usize> + '_ {
    world.missions.missions.iter().enumerate().filter(|m| m.1.end.is_none()).map(|m| m.0)
}

fn robbed(world: &World, r: usize, tribe: u32) -> bool {
    world.missions.robbed.get(&(r, tribe)).is_some_and(|&m| world.month < m + REMEMBERED)
}

/// The people that most of those in a camp belong to, if it has land of its own.
fn who_lives_at(world: &World, cell: usize) -> Option<usize> {
    let there = |t: &Tribe| world.tribe_population(t).filter(|s| s.camp == cell).count();
    let all = world.tribes.iter().enumerate().filter(|(_, t)| t.outcast.is_none()).map(|(k, t)| (there(t), std::cmp::Reverse(k)));
    all.max().filter(|x| x.0 > 0).map(|x| x.1.0)
}

/// Whatever most of the grown-ups at a camp know, a stranger from a greater country knows as well.
fn common_lore(world: &World, t: usize) -> Knowledge {
    let grown: Vec<Knowledge> = world.tribe_population(&world.tribes[t]).filter(|s| s.is_adult()).map(|s| s.knows).collect();
    (0..Knowledge::BITS).map(|b| 1 << b).filter(|bit| 2 * grown.iter().filter(|&&k| k & bit != 0).count() > grown.len()).sum()
}

/// Someone gets off a ship at a camp of the tribe at `t` and means to stay.
fn come_ashore(world: &mut World, r: usize, t: usize, cell: usize, fled: bool) -> SimId {
    let id = world.tribes[t].id;
    let faith = bring_one(world, r, id, None);
    let first = world.stats.missions.came == 0;
    let (language, customs) = (world.offmap.realms[r].language.clone(), world.offmap.realms[r].customs);
    let lore = common_lore(world, t);
    let written = world.population().any(writing::literate);
    let age = 12 * world.missions_rng.gen_range(AGES.0..=AGES.1) + ages::BIRTH;
    // They were brought up over there, so they are named and think like people there.
    let mut home = Tribe::new(id, world.cfg.election);
    (home.language, home.customs, home.faith) = (language.clone(), customs, faith);
    tongue::remember(world, &language);
    std::mem::swap(&mut *world.tribe, &mut home);
    let genome = Genome::founder(&mut world.missions_rng);
    let priest = world.add_sim(genome, None, None, age);
    if crate::heresies::on(world) {
        crate::heresies::born_abroad(world, priest);
    }
    let lactase = world.offmap.realms[r].lactase;
    let alleles = std::array::from_fn(|_| world.lactase_rng.gen_bool(lactase));
    world.sim_mut(priest).lactase = alleles;
    std::mem::swap(&mut *world.tribe, &mut home);
    crate::climate::found(world, &[priest], cell);
    crate::physique::found(world, &[priest]);
    crate::digestion::found(world, &[priest]);
    crate::imitation::found(world, &[priest]);
    crate::affairs::found(world, &[priest]);
    let craft = if !written || world.missions_rng.gen_bool(HEALS) { Craft::Healing } else { Craft::Letters };
    let devotion = world.missions_rng.gen_range(DEVOTION..=1.0);
    let came = world.month;
    let s = world.sim_mut(priest);
    (s.camp, s.tribe, s.store, s.starvation, s.ancestry) = (cell, id, PROVISIONS, -0.5, Default::default());
    (s.faith, s.others, s.norms[FAITH]) = (faith, Default::default(), devotion);
    s.knows = lore;
    s.skills.iter_mut().for_each(|x| *x *= STRANGE_LAND);
    match craft {
        Craft::Healing => {
            s.knows |= tech::with(&[Tech::Herbalism]);
            s.skills[skills::HEALING] = s.skills[skills::HEALING].max(HEALER);
        }
        Craft::Letters => s.knows |= tech::with(&[Tech::Writing]),
    }
    (s.role, s.service, s.retainer_of) = (Some(Role::Priest), SERVICE.0, None);
    // They have only just come, and don't move on at once.
    s.settled_until = came + intertribal::SETTLE_MONTHS;
    world.tribes[t].members.push(priest);

    let mut speaks = [FIRST_WORDS; FAMILY_COUNT];
    speaks[root(world.sim(priest).tongue as usize)] = 1.0;
    world.missions.missions.push(Mission { priest, realm: r, faith, came, craft, people: id, host: None, housed: false, outcast: false, caught: false, ousted: false, answer: Answer::Nothing, judge: None, defies: false, speaks, heart: devotion, waits: None, pupil: None, ordained: 0, won: 0, flock: 0, most: 0, said: [false; 3], end: None });
    let tally = &mut world.stats.missions;
    (tally.came, tally.fled, tally.healers) = (tally.came + 1, tally.fled + fled as u32, tally.healers + (craft == Craft::Healing) as u32);
    let host = look_for_host(world, world.missions.missions.len() - 1, &world.tribes[t].members.clone());
    let realm = levant::the(world, &world.offmap.realms[r].name);
    let why = if fled { format!("fled from {realm} over the sea") } else { format!("came over the sea from {realm}") };
    let who = if world.sim(priest).is_female() { "priestess" } else { "priest" };
    let taken = host.map_or_else(|| "Nobody would take them in, and they slept on the beach".to_string(), |h| format!("{} took them in", person(h)));
    let tail = if first { ". Nobody had ever come so far to speak of a god" } else { "" };
    let text = format!("{}, a {who} of {}, {why} to the {} and stayed when the ship left. {taken}{tail}", person(priest), pantheon::told(world, faith), people(id));
    world.chronicle(ChronicleKind::Tribe, if first { 3 } else { 1 }, id, text);
    priest
}

/// Someone in the camp of a stranger, one of `people`, who has them at their fire, for being open-handed, or because they know that god. They become the
/// stranger's patron, and give them seed for a field if they have any to spare, as they would a child of their own.
fn look_for_host(world: &mut World, k: usize, people: &[SimId]) -> Option<SimId> {
    let (stranger, faith) = (world.missions.missions[k].priest, world.missions.missions[k].faith);
    let cell = world.sim(stranger).camp;
    let there: Vec<SimId> = people.iter().map(|&x| world.sim(x)).filter(|s| s.id != stranger && s.alive && s.is_adult() && s.camp == cell && !s.is_bound(world.month) && s.patron != Some(stranger)).map(|s| s.id).collect();
    for _ in 0..ASKS.min(there.len()) {
        let id = there[pick(&mut world.missions_rng, there.len())];
        let s = world.sim(id);
        let kin = pantheon::share(s, faith).max(if knows_the_name(world, s, faith) { KNOWS_THE_NAME } else { 0.0 });
        let chance = 1.0 - (1.0 - intertribal::openness(world, id)) * (1.0 - kin as f64);
        if world.missions_rng.gen_bool(chance.clamp(0.0, 1.0)) {
            social::change_patron(world, stranger, Some(id));
            farm::start_off(world, id, stranger);
            lives_with(world, k, Some(id));
            return Some(id);
        }
    }
    None
}

/// Who has them at their fire from now on.
fn lives_with(world: &mut World, k: usize, host: Option<SimId>) {
    let m = &mut world.missions.missions[k];
    m.host = host;
    if host.is_some() && !std::mem::replace(&mut m.housed, true) {
        world.stats.missions.taken_in += 1;
    }
}

/// What was done to priests of a realm gets known there with the next ship: it comes less gladly, and shuns that coast.
fn hear(world: &mut World, r: usize) {
    let (heard, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut world.missions.tidings).into_iter().partition(|x| x.0 == r);
    world.missions.tidings = rest;
    for (_, cells, bad) in heard {
        let realm = &mut world.offmap.realms[r];
        realm.drawn *= 1.0 - COOLS * bad;
        for c in cells {
            *realm.ports.entry(c).or_insert(offmap::NO_WORD) *= 1.0 - SHUNS * bad;
        }
    }
}

/// Priests who have had enough go down to the first ship that puts in on the coast of the people they live with, or near by if they live among outcasts, and
/// take along whoever they have here.
fn take_home(world: &mut World, stops: &[usize]) {
    for k in living(world).collect::<Vec<_>>() {
        let m = &world.missions.missions[k];
        let priest = m.priest;
        if m.waits.is_none() || !world.sim(priest).alive || world.sim(priest).is_bound(world.month) {
            continue;
        }
        let Some(t) = world.tribes.iter().position(|t| t.members.contains(&priest) && t.chief != Some(priest)) else { continue };
        let (camp, tribe) = (world.sim(priest).camp, &world.tribes[t]);
        let near = |c: usize| c == camp || tribe.cells.contains(&c) || tribe.outcast.is_some() && camp != NO_CAMP && camp::distance(world, camp, c) <= WALKS;
        if !stops.iter().any(|&c| near(c)) {
            continue;
        }
        let family = intertribal::household(world, t, priest);
        if !all_go(world, priest, &family) {
            continue;
        }
        let id = world.tribes[t].id;
        specialists::release(world, priest);
        offmap::take_away(world, t, &family);
        finish(world, k, End::WentHome);
        world.stats.missions.family += family.len() as u32 - 1;
        let with = if family.len() > 1 { " with their family" } else { "" };
        let text = format!("{} found few among the {} who would listen, and went home over the sea{with}", person(priest), people(id));
        world.chronicle(ChronicleKind::Tribe, 1, id, text);
    }
}

/// Whether a priest leaves with the household they have here. Nobody goes who has a husband, a wife or a child elsewhere on the island, or while one of them is with
/// child, and those who married them may not want to leave their kin.
fn all_go(world: &mut World, priest: SimId, family: &[SimId]) -> bool {
    let s = world.sim(priest);
    let ties = marriage::spouses(s).into_iter().chain(s.children.iter().copied().filter(|&c| world.sim(c).is_born()));
    let left = |x: SimId| world.sim(x).alive && !family.contains(&x);
    if ties.into_iter().any(left) || family.iter().any(|&x| world.sim(x).carrying.is_some() || world.sim(x).is_bound(world.month)) {
        return false;
    }
    family.iter().filter(|&&x| x != priest && world.sims[x as usize].is_adult()).all(|&x| {
        let stays = world.sims[x as usize].t(Trait::KinPreference) / 100.0;
        !world.missions_rng.gen_bool(stays.clamp(0.0, 1.0) as f64)
    })
}

/// One of the tribe at `t` is driven out of it, whatever for. If it is a priest from beyond the sea, that is told there.
pub(crate) fn driven_out(world: &mut World, t: usize, id: SimId) {
    if !on(world) {
        return;
    }
    let Some(k) = living(world).find(|&k| world.missions.missions[k].priest == id) else { return };
    let m = &mut world.missions.missions[k];
    (m.heart, m.ousted) = ((m.heart - OUSTED).max(0.0), true);
    world.stats.missions.driven_out += 1;
    world.missions.tidings.push((m.realm, world.tribes[t].cells.clone(), DRIVEN_OUT));
}

fn finish(world: &mut World, k: usize, end: End) {
    let month = world.month;
    let m = &mut world.missions.missions[k];
    m.end = Some((end, month));
    world.stats.missions.lost_there += m.outcast as u32;
    world.stats.missions.ends[end as usize] += 1;
}

// ---- A month ----

/// Whether someone is a priest from beyond the sea who still preaches. They speak to people one by one, and have
/// to make themselves understood first (see `belief`).
pub(crate) fn preaches(world: &World, id: SimId) -> bool {
    on(world) && living(world).any(|k| world.missions.missions[k].priest == id)
}

/// Whether someone is such a priest and nobody follows them here. A guest who has nobody behind them is no head of anything: they don't reach for a chief's
/// seat, have no say in who gets it, and are nobody a chief has to beat (see `politics`).
pub(crate) fn bystander(world: &World, id: SimId) -> bool {
    (preaches(world, id) || crate::heresies::preaches(world, id)) && !world.tribe.members.iter().any(|&x| world.sim(x).patron == Some(id) && world.sim(x).alive)
}

/// They live among the people `id` from now on, where everything begins again.
fn among(world: &mut World, k: usize, id: u32, outcast: bool) {
    let m = &mut world.missions.missions[k];
    if m.people == id {
        return;
    }
    (m.people, m.outcast, m.answer, m.judge, m.defies, m.pupil) = (id, outcast, Answer::Nothing, None, false, None);
    let patron = world.sims[m.priest as usize].patron;
    lives_with(world, k, patron);
    world.stats.missions.outcasts += outcast as u32;
}

/// Between tribes' months: where those are who had to move on, and what became of those who are gone.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    for k in living(world).collect::<Vec<_>>() {
        let m = &world.missions.missions[k];
        let (priest, s) = (m.priest, world.sim(m.priest));
        if s.alive {
            let caught = offmap::caught(world, priest);
            let lives = world.tribes.iter().find(|t| t.members.contains(&priest)).map(|t| (t.id, t.outcast.is_some()));
            (world.missions.missions[k].caught, world.missions.missions[k].ousted) = (caught, false);
            if let Some((id, outcast)) = lives {
                among(world, k, id, outcast);
            }
            continue;
        }
        let (realm, tribe, won, most, ordained) = (m.realm, m.people, m.won, m.most, m.ordained);
        let end = match s.death {
            Some(DeathCause::Starvation) => End::Starved,
            // Without a wild to go to, whoever is driven out and taken in by nobody dies alone.
            Some(DeathCause::Punishment) if !m.ousted => End::Executed,
            Some(DeathCause::Raid | DeathCause::Massacre | DeathCause::Challenge | DeathCause::Violence | DeathCause::Murder) => End::Slain,
            Some(DeathCause::Departed) if m.caught || s.bond.is_some() || s.bound_until > world.month => End::CarriedOff,
            Some(DeathCause::Departed) => End::WentHome,
            _ => End::Died,
        };
        if end == End::Executed {
            let cells = world.tribe_index(tribe).map_or(Vec::new(), |t| world.tribes[t].cells.clone());
            world.missions.tidings.push((realm, cells, KILLED));
        }
        finish(world, k, end);
        let realm = levant::the(world, &world.offmap.realms[realm].name);
        let left = match (ordained, won) {
            (1.., _) => ", and left a pupil who serves the same god".to_string(),
            (_, 0) => ", and nobody had taken up their god".to_string(),
            _ if most > 1 => format!(", with {most} around them at one time who worshipped their god"),
            _ => String::new(),
        };
        let how = match end {
            End::Starved => "starved far from home",
            End::Slain => "was killed far from home",
            End::Executed => "was put to death far from home",
            End::CarriedOff => "was carried off over the sea by those who had caught them",
            End::WentHome => "sailed away again with others",
            _ => "died far from home",
        };
        let text = format!("{}, who had come from {realm} to preach, {how}{left}", person(priest));
        world.chronicle(ChronicleKind::Tribe, 1 + (ordained > 0) as u8, tribe, text);
    }
}

/// How well a priest makes themself understood to someone.
fn understood(world: &World, k: usize, s: &Sim) -> f32 {
    if world.cfg.tongues { world.missions.missions[k].speaks[root(s.tongue as usize)] } else { 1.0 }
}

/// The month of every such priest who lives in the active tribe.
pub(crate) fn tribe_month(world: &mut World) {
    if !on(world) || world.missions.missions.is_empty() {
        return;
    }
    let id = world.tribe.id;
    for k in living(world).collect::<Vec<_>>() {
        let priest = world.missions.missions[k].priest;
        // Whoever has moved since is with others now, whatever tribe they were counted in when the month began.
        if !world.sim(priest).alive || !world.tribe.members.contains(&priest) {
            continue;
        }
        world.missions.missions[k].faith = pantheon::now(world, world.missions.missions[k].faith);
        among(world, k, id, world.tribe.outcast.is_some());
        // What a chief has said holds for as long as he leads them.
        let chief = world.tribe.chief.filter(|&c| world.sim(c).alive);
        let m = &mut world.missions.missions[k];
        if m.judge.is_some() && m.judge != chief {
            (m.answer, m.judge, m.defies) = (Answer::Nothing, None, false);
        }
        world.stats.missions.months += 1;
        learn(world, k);
        // Nobody preaches in chains.
        if world.sim(priest).is_bound(world.month) || world.tribe.chief == Some(priest) {
            continue;
        }
        if !live(world, k) {
            continue;
        }
        before_the_chief(world, k);
        if !world.sim(priest).alive || world.exiles.iter().any(|x| x.0 == priest) {
            continue;
        }
        preach(world, k);
        tend(world, k);
        teach(world, k);
        shrine(world, k);
    }
}

/// They pick up how people around them speak, the clever sooner.
fn learn(world: &mut World, k: usize) {
    let s = world.sim(world.missions.missions[k].priest);
    let pace = LEARNS * (0.5 + s.t(Trait::Intelligence) / 100.0);
    let ours = world.tribe.language.family;
    let hosts = s.patron.map(|p| world.sim(p).tongue as usize).filter(|&f| f != ours);
    let m = &mut world.missions.missions[k];
    for (family, pace) in [(Some(ours), pace), (hosts, 0.5 * pace)] {
        if let Some(x) = family.map(|f| &mut m.speaks[root(f)]) {
            *x += (pace * (1.0 - *x)).max(0.0);
        }
    }
}

/// How they get by: at someone's table if anyone wants them there, and otherwise by what they find, heal, write and are given.
/// Returns whether they still preach.
fn live(world: &mut World, k: usize) -> bool {
    let m = &world.missions.missions[k];
    let (priest, faith, answer, craft) = (m.priest, m.faith, m.answer, m.craft);
    let hungry = world.sim(priest).starvation > 0.0;
    // Food runs out sooner or later for most who only have a god to offer.
    let m = &mut world.missions.missions[k];
    m.heart -= WEARY / (1 + m.flock) as f32 + if hungry { HUNGER } else { 0.0 } + if answer == Answer::Forbidden { SILENCED } else { 0.0 };
    m.heart = m.heart.min(1.0);
    if m.heart > 0.0 {
        m.waits = None;
    } else {
        m.heart = 0.0;
        let since = *m.waits.get_or_insert(world.month);
        if world.month >= since + NO_SHIP {
            finish(world, k, End::GaveUp);
            specialists::release(world, priest);
            let text = format!("{} no longer spoke of the god they had come over the sea with, and lived among the {} like anyone else", person(priest), people(world.tribe.id));
            world.chronicle(ChronicleKind::Tribe, 1, world.tribe.id, text);
            return false;
        }
    }
    if world.sim(priest).retainer_of.is_some() {
        world.stats.missions.kept += 1;
        return true;
    }
    let s = world.sim_mut(priest);
    s.role = Some(Role::Priest);
    s.service = if hungry { SERVICE.1 } else { SERVICE.0 };
    // Whoever goes hungry and belongs to nobody asks around again for a place at a fire.
    if hungry && s.patron.is_none() {
        look_for_host(world, k, &world.tribe.members.clone());
    }
    if let Some(employer) = feeds(world, priest, faith, answer) {
        specialists::take_on(world, employer, priest, Role::Priest);
    } else if craft == Craft::Letters && answer != Answer::Forbidden {
        // A chief without a scribe has things to write down now and then.
        let writes = |s: &Sim| s.alive && specialists::is_scribe(s);
        let chief = world.tribe.chief.filter(|&c| world.tribe.chiefdom && world.sim(c).alive && world.sim(crate::household::owner(world, c)).store >= CAN_PAY);
        if let Some(c) = chief.filter(|_| !world.tribe.members.iter().any(|&x| writes(world.sim(x)))) {
            let larder = crate::household::owner(world, c);
            world.sim_mut(larder).store -= CLERKS_FEE;
            crate::household::put(world, priest, CLERKS_FEE);
        }
    }
    true
}

/// Whoever in the active tribe has them live at their table: a chief who welcomed them, or a patron who worships that god. Only people who keep priests at all
/// do, and only in their own camp.
fn feeds(world: &World, priest: SimId, faith: u32, answer: Answer) -> Option<SimId> {
    if !world.cfg.specialists || answer == Answer::Forbidden || !belief::keeps_priests(&world.tribe) {
        return None;
    }
    let mut members = world.tribe.members.clone();
    members.sort_unstable();
    let chief = world.tribe.chief.filter(|_| answer == Answer::Welcome);
    let patrons = members.iter().copied().filter(|&p| p != priest && Some(p) != chief && pantheon::share(world.sim(p), faith) >= PATRON);
    let kept = |e: SimId| members.iter().filter(|&&x| world.sim(x).retainer_of == Some(e)).count();
    chief.into_iter().chain(patrons).filter(|&e| camp::same(world, priest, e)).find(|&e| specialists::can_feed_more(world, &world.tribe, &members, e, kept(e)))
}

/// The followers of a god in the active tribe, but for one of them, who may be its priest.
fn flock(world: &World, faith: u32, but: SimId) -> Vec<SimId> {
    world.tribe.members.iter().copied().filter(|&x| x != but).filter(|&x| world.sim(x).alive && world.sim(x).is_adult() && pantheon::share(world.sim(x), faith) > 0.0).collect()
}

/// They speak to a few people of those around them.
fn preach(world: &mut World, k: usize) {
    let m = &world.missions.missions[k];
    let (priest, faith) = (m.priest, m.faith);
    if m.answer == Answer::Forbidden && !m.defies {
        return;
    }
    let secret = if m.answer == Answer::Forbidden { IN_SECRET } else { 1.0 };
    let s = world.sim(priest);
    let (cell, ambition, time) = (s.camp, s.t(Trait::Ambition) / 100.0, s.service * secret);
    let poor = |s: &Sim| s.starvation > 0.0 || s.is_bound(world.month) || s.bond.is_some();
    let chief = world.tribe.chief;
    let great = |s: &Sim| Some(s.id) == chief || s.patron == chief && chief.is_some() && s.rank > 0.0 || s.partner == chief && chief.is_some();
    // Whom they seek out goes by what sort of person they are, and those who believe them already need no more talk.
    let there: Vec<(SimId, f32)> = world.tribe.members.iter().map(|&x| world.sim(x)).filter(|s| s.id != priest && s.alive && s.is_adult() && (s.camp == cell || cell == NO_CAMP) && pantheon::share(s, faith) < CONVINCED).map(|s| {
        let court = if great(s) { TO_COURT * ambition } else { 0.0 };
        let need = if poor(s) || s.grievance >= BITTER { TO_THE_POOR * (1.0 - ambition) } else { 0.0 };
        (s.id, 1.0 + court + need)
    }).collect();
    let talks = TALKS * time * if stands(world, cell, faith) { 1.0 + DRAWS } else { 1.0 };
    let n = talks as usize + world.missions_rng.gen_bool((talks - talks.floor()).clamp(0.0, 1.0) as f64) as usize;
    let realm = world.missions.missions[k].realm;
    for _ in 0..n {
        let Some(id) = drawn(world, &there) else { return };
        let s = world.sim(id);
        let had = pantheon::share(s, faith);
        // A chief sees the ships behind the god as well.
        let gain = if world.tribe.chief == Some(id) { world.offmap.realms[realm].drawn * s.t(Trait::Ambition) / 100.0 } else { 0.0 };
        let want = 1.0 + if s.starvation > 0.0 || s.bond.is_some() { IN_NEED } else { 0.0 } + BITTER * s.grievance.clamp(0.0, 1.0) + gain + if knows_the_name(world, s, faith) { KNOWS_THE_NAME } else { 0.0 };
        let chance = MOVED * understood(world, k, s) * belief::pliant(s) * belief::resonance(world, s, faith) * belief::company(world, s) * pantheon::kept_to(world, s) * letters::held_fast(world, s) * (0.5 + world.tribe.customs[FAITH]) * want * roles::hearing(world, &world.tribe, faith);
        if !world.missions_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            continue;
        }
        pantheon::turn(world, id, faith, Cause::Priest);
        let new = had == 0.0 && pantheon::share(world.sim(id), faith) > 0.0;
        let m = &mut world.missions.missions[k];
        m.heart += HEARTENED;
        (m.won, world.stats.missions.won) = (m.won + new as u32, world.stats.missions.won + new as u32);
    }
}

/// One of some people, the likelier the more they weigh.
fn drawn(world: &mut World, all: &[(SimId, f32)]) -> Option<SimId> {
    let sum: f32 = all.iter().map(|x| x.1).sum();
    if sum <= 0.0 {
        return None;
    }
    let mut x = world.missions_rng.gen_range(0.0..sum);
    for &(id, w) in all {
        if x < w {
            return Some(id);
        }
        x -= w;
    }
    all.last().map(|x| x.0)
}

/// They look after those who worship their god, and pray over the sick, who will remember whom to thank. The devout give something now and then.
fn tend(world: &mut World, k: usize) {
    let m = &world.missions.missions[k];
    let (priest, faith, heals, quiet) = (m.priest, m.faith, m.craft == Craft::Healing, m.answer == Answer::Forbidden && !m.defies);
    if quiet {
        return;
    }
    let cell = world.sim(priest).camp;
    let flock = flock(world, faith, priest);
    let m = &mut world.missions.missions[k];
    m.flock = flock.len() as u32;
    m.most = m.most.max(m.flock);
    for id in flock {
        let s = world.sim(id);
        let chance = GIVES * pantheon::share(s, faith) * s.norms[FAITH];
        if s.camp == cell && world.missions_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            pantheon::offer(world, id, faith);
        }
    }
    feed(world, priest, faith);
    if !heals || !roles::heals(world, &world.tribe, faith) {
        return;
    }
    for id in world.tribe.members.clone() {
        let s = world.sim(id);
        if s.alive && s.is_adult() && id != priest && s.camp == cell && s.sick.is_some() && s.vow.is_none() && !pantheon::jealous(world, s.faith) {
            let chance = understood(world, k, s) * belief::pliant(s);
            if world.missions_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
                let since = world.month;
                world.sim_mut(id).vow = Some(Vow { god: faith, trouble: Trouble::Sickness, since });
            }
        }
    }
}

/// Those who worship a god don't let its priest starve before their eyes, if they have enough themselves.
fn feed(world: &mut World, priest: SimId, faith: u32) {
    let cell = world.sim(priest).camp;
    let mut short = (food::need(world, priest) + world.sim(priest).starvation - world.sim(priest).store.max(0.0)).max(0.0);
    if world.sim(priest).starvation <= 0.0 {
        return;
    }
    for id in flock(world, faith, priest) {
        let s = world.sim_mut(id);
        let hand = ALMS * s.t(Trait::Generosity) / 100.0;
        let has = if s.grain > s.store { &mut s.grain } else { &mut s.store };
        if s.camp == cell && s.starvation <= 0.0 && *has > KEEPS {
            let gives = hand.min(*has - KEEPS).min(short);
            *has -= gives;
            short -= gives;
            crate::household::put(world, priest, gives);
        }
    }
}

/// They take a pupil among those who worship their god beside others. If it is the first of the pupil's gods after some years, they become a priest of
/// it as well, once there is anyone who feeds them.
fn teach(world: &mut World, k: usize) {
    let m = &world.missions.missions[k];
    let (priest, faith, answer, month) = (m.priest, m.faith, m.answer, world.month);
    let fit = |world: &World, id: SimId| {
        let s = world.sim(id);
        s.alive && s.is_adult() && world.tribe.members.contains(&id) && pantheon::share(s, faith) >= pantheon::THEIRS && belief::called(s) && s.role.is_none() && !s.is_bound(month) && world.tribe.chief != Some(id)
    };
    let Some((pupil, since)) = m.pupil else {
        let cell = world.sim(priest).camp;
        let able: Vec<SimId> = world.tribe.members.iter().copied().filter(|&x| x != priest && world.sim(x).camp == cell && fit(world, x)).collect();
        if !able.is_empty() && world.missions_rng.gen_bool(FINDS_PUPIL) {
            let pupil = able[pick(&mut world.missions_rng, able.len())];
            world.missions.missions[k].pupil = Some((pupil, month));
        }
        return;
    };
    if !fit(world, pupil) {
        world.missions.missions[k].pupil = None;
        return;
    }
    if world.sim(pupil).faith != faith {
        let chance = LESSONS / 12.0 * understood(world, k, world.sim(pupil)) * belief::resonance(world, world.sim(pupil), faith) * pantheon::kept_to(world, world.sim(pupil));
        if world.missions_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            pantheon::turn(world, pupil, faith, Cause::Priest);
        }
        return;
    }
    if month < since + TEACHES {
        return;
    }
    let Some(employer) = feeds(world, pupil, faith, answer) else { return };
    specialists::take_on(world, employer, pupil, Role::Priest);
    let m = &mut world.missions.missions[k];
    (m.pupil, m.ordained) = (None, m.ordained + 1);
    world.stats.missions.ordained += 1;
    let id = world.tribe.id;
    let text = format!("{}, whom {} had taught for years, became the first priest of {} born among the {}", person(pupil), person(priest), pantheon::told(world, faith), people(id));
    if world.missions.missions[k].ordained == 1 {
        world.chronicle(ChronicleKind::Tribe, 2, id, text);
    }
}

/// A handful of them, if they have the time and enough to eat, build something small for their god in the camp of its priest, beside whatever the people have built there for their
/// own. The rest needn't care for it.
fn shrine(world: &mut World, k: usize) {
    let m = &world.missions.missions[k];
    let (priest, faith, cell) = (m.priest, m.faith, world.sim(m.priest).camp);
    if m.answer == Answer::Forbidden || cell == NO_CAMP || world.tribe.outcast.is_some() || stands(world, cell, faith) {
        return;
    }
    let flock = flock(world, faith, priest);
    if flock.len() < FLOCK {
        return;
    }
    let free = |s: &Sim| !s.is_bound(world.month) && s.starvation <= 0.0 && s.camp == cell && s.free_time > BUILDS;
    let hands: Vec<SimId> = flock.into_iter().filter(|&id| free(world.sim(id))).take(BUILDERS).collect();
    let mut done = 0.0;
    for id in hands {
        let time = BUILDS * world.sim(id).norms[FAITH];
        world.sim_mut(id).starvation += TRAIN_FOOD * time;
        done += time * tech::mason_pace(world, id) / SHRINE_WORK;
    }
    if done <= 0.0 {
        return;
    }
    let at = world.missions.shrines.iter().position(|s| s.0 == cell && pantheon::now(world, s.1) == faith);
    let at = at.unwrap_or_else(|| {
        world.missions.shrines.push((cell, faith, 0.0));
        world.missions.shrines.len() - 1
    });
    let shrines = &mut world.missions.shrines;
    shrines[at].1 = faith;
    shrines[at].2 += done;
    if shrines[at].2 >= 1.0 {
        world.stats.missions.shrines += 1;
        let id = world.tribe.id;
        let text = format!("Those among the {} who had listened to {} raised a small shrine to {}", people(id), person(priest), pantheon::told(world, faith));
        world.chronicle(ChronicleKind::Tribe, 2, id, text);
    }
}

/// Shrines and living missions of `from` become `into`'s, combining any partial work on the same parcel.
pub(crate) fn renamed(world: &mut World, from: u32, into: u32) {
    let mut merged: Vec<(usize, u32, f32)> = Vec::new();
    for (cell, mut god, progress) in std::mem::take(&mut world.missions.shrines) {
        if god == from {
            god = into;
        }
        match merged.iter_mut().find(|s| (s.0, s.1) == (cell, god)) {
            Some(s) => {
                // Keep combined partial work just shy of done so the next tick counts and tells of it.
                let neither = s.2 < 1.0 && progress < 1.0;
                s.2 += progress;
                if neither && s.2 >= 1.0 {
                    s.2 = 0.999;
                }
            }
            None => merged.push((cell, god, progress)),
        }
    }
    world.missions.shrines = merged;
    for m in &mut world.missions.missions {
        if m.end.is_none() && m.faith == from {
            m.faith = into;
        }
    }
}

/// Whether there is a shrine to a god at a camp.
fn stands(world: &World, cell: usize, faith: u32) -> bool {
    world.missions.shrines.iter().any(|s| s.0 == cell && pantheon::now(world, s.1) == faith && s.2 >= 1.0)
}

// ---- The chief ----

/// The chief makes up his mind about them, and deals with those who don't do as he says.
fn before_the_chief(world: &mut World, k: usize) {
    let Some(chief) = world.tribe.chief.filter(|&c| world.sim(c).alive) else { return };
    let m = &world.missions.missions[k];
    let (priest, before) = (m.priest, m.answer);
    // Nobody can tell what they are about before they can say it, unless someone speaks for them.
    let known = understood(world, k, world.sim(chief)).max(m.host.filter(|&h| world.sim(h).alive).map_or(0.0, |h| if social::patrons_of(world, h).any(|p| p == chief) || h == chief { BE_HEARD } else { 0.0 }));
    let asked = if before == Answer::Nothing { MAKES_UP } else { THINKS_AGAIN };
    if known >= BE_HEARD && world.missions_rng.gen_bool(asked) {
        let mood = MOOD * world.missions_rng.gen_range(-1.0..=1.0);
        let x = thinks(world, k, chief) + mood;
        let answer = if x >= WELCOMES { Answer::Welcome } else if x <= FORBIDS { Answer::Forbidden } else { Answer::Ignored };
        let new = world.missions.missions[k].judge != Some(chief) || answer != before;
        let m = &mut world.missions.missions[k];
        (m.answer, m.judge) = (answer, Some(chief));
        if new {
            // Each of them counts once for each.
            let first = !std::mem::replace(&mut world.missions.missions[k].said[answer as usize - 1], true);
            world.stats.missions.answers[answer as usize - 1] += first as u32;
            if answer == Answer::Forbidden {
                // The devout and the stubborn don't take it from a chief.
                let s = world.sim(priest);
                let bold = s.norms[FAITH] * (0.5 + s.t(Trait::Tradition) / 200.0);
                let defies = world.missions_rng.gen_bool(bold.clamp(0.0, 1.0) as f64);
                world.missions.missions[k].defies = defies;
                world.stats.missions.defied += defies as u32;
                // Nor does a chief go on feeding whom he won't hear.
                if world.sim(priest).retainer_of == Some(chief) {
                    let s = world.sim_mut(priest);
                    (s.retainer_of, s.service) = (None, SERVICE.0);
                }
            }
        }
    }
    let m = &world.missions.missions[k];
    if m.answer != Answer::Forbidden || !m.defies || m.judge != Some(chief) || !world.missions_rng.gen_bool(CAUGHT) {
        return;
    }
    let harsh = 0.5 * (world.tribe.customs[HARSHNESS] + world.sim(chief).norms[HARSHNESS]);
    if !world.missions_rng.gen_bool(harsh.clamp(0.0, 1.0) as f64) {
        return;
    }
    let deadly = PUT_TO_DEATH * harsh * world.tribe.customs[culture::FEROCITY];
    if world.missions_rng.gen_bool(deadly.clamp(0.0, 1.0) as f64) {
        put_to_death(world, k, chief);
    } else if !world.exiles.iter().any(|x| x.0 == priest) {
        let id = world.tribe.id;
        world.exiles.push((priest, id));
        world.stats.missions.silenced += 1;
        let text = format!("{} had forbidden {} to preach among the {}, and drove them out when they went on", person(chief), person(priest), people(id));
        world.chronicle(ChronicleKind::Leadership, 1, id, text);
    }
}

/// What a chief thinks of having someone preach among his people: above nothing if he is for it.
fn thinks(world: &World, k: usize, chief: SimId) -> f32 {
    let m = &world.missions.missions[k];
    let (c, p, faith) = (world.sim(chief), world.sim(m.priest), m.faith);
    // Ships count with those who want more than they have, and have a coast.
    let realm = &world.offmap.realms[m.realm];
    let port = world.tribe.cells.iter().filter_map(|c| realm.ports.get(c)).fold(0.0f32, |a, &b| a.max(b));
    let ships = SHIPS * realm.drawn.max(port) * if port > 0.0 { 0.5 + c.t(Trait::Ambition) / 100.0 } else { 0.0 };
    let served = |craft: Craft| world.tribe.members.iter().map(|&x| world.sim(x)).any(|s| s.id != p.id && s.alive && match craft {
        Craft::Healing => s.is_adult() && tech::knows(s.knows, Tech::Herbalism) && s.skills[skills::HEALING] >= p.skills[skills::HEALING],
        Craft::Letters => specialists::is_scribe(s),
    });
    let useful = if served(m.craft) { 0.0 } else { USEFUL } + if roles::lacks(world, &world.tribe, faith) { USEFUL } else { 0.0 };
    let god = SHARES_IT * pantheon::share(c, faith) + if knows_the_name(world, c, faith) { 0.5 * SHARES_IT * KNOWS_THE_NAME } else { 0.0 };
    // Those who have lived by the old gods don't care for new ones, the devout least of all, and those who let everyone be don't care either way.
    let old = c.norms[FAITH] * (c.t(Trait::Tradition) / 100.0 - 0.5) + c.norms[FAITH] * pantheon::minds(world, c, p);
    let view = belief::resonance(world, c, faith) - 1.0;
    // Followers who hold something against him are a danger.
    let grown = world.tribe.members.iter().filter(|&&x| world.sim(x).alive && world.sim(x).is_adult()).count().max(1) as f32;
    let bitter = flock(world, faith, p.id).into_iter().map(|x| world.sim(x)).filter(|s| s.bond.is_some() || s.grievance >= BITTER).count() as f32 / grown;
    let wronged = if robbed(world, m.realm, world.tribe.id) { ROBBED } else { 0.0 };
    ships + useful + god + 0.5 * view + pressed(world, faith, p.id) - old - GRUMBLING * bitter - wronged
}

/// What the priests who are there already say to it: those who live by another god have less of it, the more go over to the new one,
/// and those who hold with it themselves speak up for it.
fn pressed(world: &World, faith: u32, but: SimId) -> f32 {
    let lost = 0.3 + pantheon::held(&world.tribe, faith);
    let says = |s: &Sim| match pantheon::share(s, faith) {
        x if x > 0.0 => x,
        _ if knows_the_name(world, s, faith) => KNOWS_THE_NAME,
        _ => -lost * (1.5 - s.t(Trait::Generosity) / 100.0) * roles::rivals(world, s.faith, faith),
    };
    world.tribe.members.iter().map(|&x| world.sim(x)).filter(|s| s.id != but && s.alive && specialists::is_priest(s)).map(|s| RIVALS * says(s)).sum::<f32>().clamp(-2.0 * RIVALS, 2.0 * RIVALS)
}

/// A chief has a priest killed who won't be silent. Of those who worship that god, the devout hold on to it all the more and don't forgive it, and
/// the others think better of it.
fn put_to_death(world: &mut World, k: usize, chief: SimId) {
    let (priest, faith, id) = (world.missions.missions[k].priest, world.missions.missions[k].faith, world.tribe.id);
    let followers = flock(world, faith, priest);
    world.missions.missions[k].most = world.missions.missions[k].most.max(followers.len() as u32);
    pantheon::leaned_on(world, chief, priest);
    world.kill_by(priest, DeathCause::Punishment, Some(chief), Some(format!("for preaching {} when it had been forbidden", pantheon::told(world, faith))));
    finish(world, k, End::Killed);
    let (realm, cells) = (world.missions.missions[k].realm, world.tribe.cells.clone());
    world.missions.tidings.push((realm, cells, KILLED));
    let mut held_on = 0;
    let others: Vec<SimId> = followers.into_iter().filter(|&f| f != chief).collect();
    let n = others.len();
    for f in others {
        let s = world.sim(f);
        let firm = s.norms[FAITH] * (0.5 + pantheon::share(s, faith));
        if world.missions_rng.gen_bool(firm.clamp(0.0, 1.0) as f64) {
            held_on += 1;
            pantheon::turn(world, f, faith, Cause::Priest);
            let s = world.sim_mut(f);
            s.grievance += MOURNS * firm;
        } else {
            pantheon::lessen(world, f, faith);
        }
    }
    world.stats.missions.held_on += held_on;
    world.stats.missions.fell_away += n as u32 - held_on;
    if held_on >= 3 {
        let text = format!("{held_on} of the {} who had listened to {} swore to keep to {} in their memory", people(id), person(priest), pantheon::told(world, faith));
        world.chronicle(ChronicleKind::Tribe, 2, id, text);
    }
}

// ---- Raiders, and those who were abroad ----

/// Raiders of a realm stand on the beach of the tribe at `b`, a tribe of their own at `a`. They worship as people do where they come from.
pub(crate) fn raiders(world: &mut World, realm: Option<usize>, a: usize, b: usize) {
    let Some(r) = realm.filter(|_| on(world)) else { return };
    let god = bring(world, r, world.tribes[b].id);
    world.tribes[a].faith = god;
    for m in world.tribes[a].members.clone() {
        pantheon::bring_up(world, m, &[(god, 1.0)]);
    }
}

/// How much raiders from a realm like to land among a people next to any other.
pub(crate) fn lure(world: &World, realm: Option<usize>, t: usize) -> f32 {
    realm.map_or(1.0, |r| 1.0 - SPARED * shared(world, r, &world.tribes[t]))
}

/// Those in a camp who would rather help raiders of a realm than fight them: they are held there or hate whoever leads them, and do it the sooner the more they pray to
/// the raiders' gods. Returns how much of the camp's works is left to those who defend it.
pub(crate) fn friends_ashore(world: &mut World, realm: Option<usize>, b: usize, cell: usize) -> (Vec<SimId>, f32) {
    let Some(r) = realm.filter(|_| on(world)) else { return (Vec::new(), 1.0) };
    let gods = gods_of(world, r);
    let shares = |s: &Sim| gods.iter().fold(0.0, |all, &g| all + pantheon::share(s, g)).min(1.0);
    let reason = |s: &Sim| if s.bond.is_some() { 1.0 } else { s.grievance.min(1.0) };
    let there = world.tribe_population(&world.tribes[b]).filter(|s| s.alive && s.is_adult() && s.camp == cell && reason(s) >= TRAITOR);
    let may: Vec<(SimId, f32, f32)> = there.map(|s| (s.id, reason(s) * (HATES + (1.0 - HATES) * shares(s)), shares(s))).collect();
    let mut friends = Vec::new();
    for (id, chance, share) in may {
        if world.missions_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            friends.push(id);
            world.stats.missions.guides += 1;
            world.stats.missions.same_god += (share > 0.0) as u32;
        }
    }
    let left = (1.0 - GUIDE * friends.len() as f32).max(GUIDES);
    (friends, left)
}

/// Raiders of a realm have robbed a people, or been paid to leave them alone, and that is held against whoever comes from there.
pub(crate) fn paid_for_it(world: &mut World, realm: Option<usize>, tribe: u32) {
    if let Some(r) = realm.filter(|_| on(world)) {
        world.missions.robbed.insert((r, tribe), world.month);
    }
}

/// A ship's crew is back from a realm, and some of them have seen things there they won't forget.
pub(crate) fn been_there(world: &mut World, r: usize, crew: &[SimId]) {
    if !on(world) {
        return;
    }
    for &id in crew {
        let s = world.sim(id);
        if !s.alive || specialists::is_priest(s) {
            continue;
        }
        let tribe = s.tribe;
        let chance = SEEN_THERE * (0.5 + s.norms[FAITH]) * belief::pliant(s) * pantheon::kept_to(world, s);
        if !world.missions_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            continue;
        }
        let known = world.faiths.len();
        let god = bring_one(world, r, tribe, None);
        let new = world.faiths.len() > known;
        let had = pantheon::share(world.sim(id), god) > 0.0;
        pantheon::turn(world, id, god, Cause::Trade);
        if had || pantheon::share(world.sim(id), god) == 0.0 {
            continue;
        }
        world.stats.missions.abroad += 1;
        if new {
            let text = format!("{} came back from {} with {}, which nobody on {} had known", person(id), levant::the(world, &world.offmap.realms[r].name), pantheon::told(world, god), crate::starts::ground(world));
            world.chronicle(ChronicleKind::Tribe, 2, tribe, text);
        }
    }
}

/// What the children of those who left worship, who have lived beyond the sea for so many years: the gods they took along, and maybe that of
/// a realm there.
pub(crate) fn lived_there(world: &mut World, years: u32, from: u32, gods: &mut Vec<(u32, f32)>) {
    if !on(world) || gods.is_empty() || !world.missions_rng.gen_bool(LIVED_THERE) {
        return;
    }
    let r = pick(&mut world.missions_rng, world.offmap.realms.len());
    let god = bring(world, r, from);
    let share = (EACH_CENTURY * years as f32 / 100.0).min(0.8);
    gods.iter_mut().for_each(|g| g.1 *= 1.0 - share);
    gods.push((god, share));
    world.stats.missions.abroad += 1;
}

// ---- For those who look on ----

pub(crate) fn year(world: &World) -> Year {
    if !on(world) {
        return Year::default();
    }
    let t = &world.stats.missions;
    let foreign = |god: u32| god != NO_FAITH && world.faiths[god as usize - 1].land.is_some();
    let grown = || world.population().filter(|s| s.is_adult());
    Year {
        came: t.came,
        here: living(world).count() as u32,
        killed: t.ends[End::Killed as usize],
        followers: grown().filter(|s| pantheon::gods(s).any(|g| foreign(g.0))).count() as u32,
        first: grown().filter(|s| foreign(s.faith)).count() as u32,
        priests: grown().filter(|s| specialists::is_priest(s) && foreign(s.faith) && !world.missions.missions.iter().any(|m| m.priest == s.id)).count() as u32,
    }
}

pub(crate) const CSV_HEAD: &str = ",foreign_priests,foreign_priests_here,foreign_priests_killed,foreign_followers,foreign_first,foreign_ordained";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{},{},{},{},{}", self.came, self.here, self.killed, self.followers, self.first, self.priests)
    }
}

/// The report's line.
pub(crate) fn line(world: &World) -> Option<String> {
    if !on(world) {
        return None;
    }
    let (now, t) = (year(world), &world.stats.missions);
    let some = |n: u32, one: &str, more: &str| format!("{n} {}", if n == 1 { one } else { more });
    let ends: Vec<String> = TOLD.iter().zip(t.ends).filter(|e| e.1 > 0).map(|(how, n)| format!("{n} {how}")).collect();
    let ends = if ends.is_empty() { String::new() } else { format!("; {}", ends.join(", ")) };
    let [welcomed, ignored, forbidden] = t.answers;
    let unheard = world.missions.missions.iter().filter(|m| m.said == [false; 3]).count();
    let height = world.stats.yearly.iter().map(|y| y.missions.followers).max().unwrap_or(0).max(now.followers);
    Some(format!(
        "Foreign priests: {} from beyond the sea, {} of them in flight, {} healers, {} taken in by someone{ends}, and {} still at it. They lived at somebody's table for {} of {} months. \
         Chiefs welcomed {} of them, shrugged at {} and forbade {} to preach, and {} never came before one; {} preached on, and {} were driven out for it. \
         {} driven out in all, {} came to live among outcasts, and {} ended there. \
         They won {} for their gods, and {} came by one abroad; {} pupils became priests and {} raised. After a killing {} held on and {} lost their nerve. {} helped raiders, {} of them raiders of their own god. \
         {} grown-ups worship a god from beyond the sea, {} at the most, and {} hold one first",
        some(t.came, "came", "came"), t.fled, t.healers, t.taken_in, now.here, t.kept, t.months,
        welcomed, ignored, forbidden, unheard, t.defied, t.silenced,
        some(t.driven_out, "was", "were"), t.outcasts, t.lost_there,
        some(t.won, "person", "people"), t.abroad, t.ordained, some(t.shrines, "shrine was", "shrines were"), t.held_on, t.fell_away, t.guides, t.same_god,
        now.followers, height, now.first
    ))
}

/// For the page: where someone came from as a priest, as `[realm, month, how it ended or null]`, or null for everyone else.
pub(crate) fn life(world: &World, id: SimId) -> String {
    let Some(m) = world.missions.missions.iter().find(|m| m.priest == id) else { return "null".into() };
    let end = m.end.map_or_else(|| "null".to_string(), |(end, _)| format!("\"{}\"", TOLD[end as usize]));
    format!("[\"{}\",{},{end}]", world.offmap.realms[m.realm].name, m.came)
}

/// For the page: priests from beyond the sea who are on the island now, as `[id, people, parcel or null]`.
pub(crate) fn shown(world: &World) -> String {
    if !on(world) {
        return String::new();
    }
    let here = list(living(world).map(|k| &world.missions.missions[k]), |m| {
        let camp = world.sim(m.priest).camp;
        format!("[{},{},{}]", m.priest, m.people, if camp == NO_CAMP { "null".into() } else { camp.to_string() })
    });
    format!(",\"missionaries\":{here}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mining::Deposit;
    use crate::offmap::tests::{children_return, open_the_sea, raid, ships_call, there_and_back, would_land};
    use crate::ships::tests::{HERE, THERE};
    use crate::world::Config;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    /// Two tribes of a dozen on either side of a sea that goes on past the edge of the map (see `ships`), who all worship a god of their own that
    /// teaches nothing, with realms beyond it. The chief of each is the first of them, middling in all things.
    fn world(seed: u64) -> World {
        let mut w = crate::ships::tests::world();
        w.cfg = Config { offmap: true, belief: true, many_gods: true, foreign_priests: true, tongues: true, specialists: true, ..w.cfg };
        w.offmap_rng = ChaCha8Rng::seed_from_u64(seed);
        w.missions_rng = ChaCha8Rng::seed_from_u64(seed);
        open_the_sea(&mut w);
        for t in 0..2 {
            let id = w.tribes[t].id;
            let faith = belief::found(&mut w, id, [0.5; culture::COUNT], None);
            w.faiths[faith as usize - 1].tenets = Default::default();
            (w.tribes[t].faith, w.tribes[t].gods, w.tribes[t].customs) = (faith, Vec::new(), [0.5; culture::COUNT]);
            for m in w.tribes[t].members.clone() {
                let s = w.sim_mut(m);
                (s.faith, s.norms, s.starvation, s.store, s.tribe) = (faith, [0.5; culture::COUNT], -1.0, 5.0, id);
                for x in [Trait::Ambition, Trait::Tradition, Trait::Generosity, Trait::KinPreference, Trait::Intelligence] {
                    s.traits.set(x, 50.0);
                }
            }
            w.tribes[t].chief = Some(w.tribes[t].members[0]);
        }
        w
    }

    /// Someone of the first realm gets off a ship among the first tribe. Returns who, and which god is theirs, who teaches nothing either.
    fn lands(w: &mut World) -> (SimId, u32) {
        let priest = come_ashore(w, 0, 0, HERE, false);
        let god = w.missions.missions[0].faith;
        (w.faiths[god as usize - 1].tenets, w.faiths[god as usize - 1].jealous) = (Default::default(), false);
        (priest, god)
    }

    /// A month of the first tribe's, in which the priest neither hungers nor runs out of heart if `fed`.
    fn passes(w: &mut World, fed: bool) {
        if fed {
            let p = w.missions.missions[0].priest;
            w.sim_mut(p).starvation = -1.0;
            w.missions.missions[0].heart = 1.0;
        }
        w.activate(0);
        pantheon::count(w);
        tribe_month(w);
        w.activate(0);
        w.month += 1;
    }

    /// A chief who sees it one way or the other: he worships the priest's god, or raiders from there have robbed his people and he is as set in his
    /// own god as can be, in a people as harsh and fierce as `harsh`.
    fn chief(w: &mut World, god: u32, friend: bool, harsh: f32) -> SimId {
        let c = w.tribes[0].chief.unwrap();
        for k in [HARSHNESS, culture::FEROCITY] {
            w.tribes[0].customs[k] = harsh;
            w.sim_mut(c).norms[k] = harsh;
        }
        if friend {
            w.sim_mut(c).faith = god;
        } else {
            w.sim_mut(c).norms[FAITH] = 1.0;
            w.sim_mut(c).traits.set(Trait::Tradition, 100.0);
            let (tribe, month) = (w.tribes[0].id, w.month);
            w.missions.robbed.insert((0, tribe), month);
        }
        w.missions.missions[0].speaks = [1.0; FAMILY_COUNT];
        c
    }

    fn holders(w: &World, god: u32) -> usize {
        w.tribe_population(&w.tribes[0]).filter(|s| pantheon::share(s, god) > 0.0).count()
    }

    #[test]
    fn ships_leave_a_priest_now_and_then() {
        let mut w = world(1);
        w.offmap.realms.iter_mut().for_each(|r| r.drawn = 1.0);
        for m in 0..12 * 150 {
            w.month = m;
            ships_call(&mut w);
            w.offmap.realms.iter_mut().for_each(|r| r.drawn = 1.0);
        }
        let n = w.stats.missions.came as usize;
        assert!((3..=40).contains(&n) && n == w.missions.missions.len(), "{n} came");
        for m in &w.missions.missions {
            let (s, r) = (w.sim(m.priest), &w.offmap.realms[m.realm]);
            assert!(s.is_adult() && specialists::is_priest(s) && s.norms[FAITH] >= DEVOTION);
            assert!(s.tongue as usize == r.language.family && Some(s.faith) == r.faith && s.others == Default::default());
            assert!(w.tribes[w.tribe_index(s.tribe).unwrap()].members.contains(&m.priest) && [HERE, THERE].contains(&s.camp));
        }
        assert!(w.chronicle.iter().any(|e| e.text.contains("over the sea from")));
    }

    #[test]
    fn a_realm_has_one_god_whoever_brings_it() {
        let mut w = world(2);
        let n = w.faiths.len();
        let (_, god) = lands(&mut w);
        assert!(w.faiths.len() == n + 1 && w.faiths[n].land == Some(0) && w.offmap.realms[0].faith == Some(god));
        // Raiders, a crew who were there and another priest.
        let b = w.tribes[1].id;
        assert_eq!((bring(&mut w, 0, b), god_of(&w, 0)), (god, Some(god)));
        raiders(&mut w, Some(0), 1, 0);
        assert!(w.tribes[1].faith == god && w.tribe_population(&w.tribes[1]).all(|s| s.faith == god));
        let crew = w.tribes[0].members[1..6].to_vec();
        (0..200).for_each(|_| been_there(&mut w, 0, &crew));
        assert!(holders(&w, god) > 3 && w.faiths.len() == n + 1 && w.stats.missions.abroad > 3);
        // Another realm has another, and what became one with something else goes by that.
        assert_ne!(bring(&mut w, 1, b), god);
        w.faiths[n].merged = Some((1, 0));
        assert_eq!(god_of(&w, 0), Some(1));
        let kin = come_ashore(&mut w, 0, 0, HERE, false);
        assert_eq!(w.sim(kin).faith, 1);
    }

    #[test]
    fn nobody_listens_to_whom_they_dont_understand() {
        let won = |fluent: bool| -> u32 {
            (1..=6).map(|seed| {
                let mut w = world(seed);
                lands(&mut w);
                for _ in 0..120 {
                    w.missions.missions[0].speaks = [if fluent { 1.0 } else { 0.0 }; FAMILY_COUNT];
                    w.missions.missions[0].answer = Answer::Ignored;
                    w.missions.missions[0].judge = w.tribes[0].chief;
                    passes(&mut w, true);
                }
                w.stats.missions.won
            }).sum()
        };
        let (some, none) = (won(true), won(false));
        assert!(some >= 10 && none == 0, "{some} and {none}");
        // They learn it, and get nowhere near as far in the first year as in ten.
        let mut w = world(1);
        lands(&mut w);
        let ours = w.tribes[0].language.family;
        assert!(w.missions.missions[0].speaks[ours] <= FIRST_WORDS);
        (0..12).for_each(|_| passes(&mut w, true));
        let year = w.missions.missions[0].speaks[ours];
        (0..108).for_each(|_| passes(&mut w, true));
        assert!(year < 0.5 && w.missions.missions[0].speaks[ours] > 0.9, "{year}");
    }

    #[test]
    fn the_ambitious_go_to_court_and_others_to_the_poor() {
        let court = |ambition: f32| -> (u32, u32) {
            (1..=8).fold((0, 0), |(c, p), seed| {
                let mut w = world(seed);
                let (priest, god) = lands(&mut w);
                w.sim_mut(priest).traits.set(Trait::Ambition, ambition);
                w.missions.missions[0].speaks = [1.0; FAMILY_COUNT];
                let poor = w.tribes[0].members[5];
                w.sim_mut(poor).starvation = 0.2;
                w.activate(0);
                for _ in 0..60 {
                    preach(&mut w, 0);
                }
                let has = |id: SimId| (pantheon::share(w.sim(id), god) > 0.0) as u32;
                (c + has(w.tribe.chief.unwrap()), p + has(poor))
            })
        };
        let (proud, humble) = (court(100.0), court(0.0));
        assert!(proud.0 > humble.0 && proud.1 < humble.1, "{proud:?} and {humble:?}");
    }

    #[test]
    fn a_priest_lives_at_the_table_of_whoever_wants_them_there_or_loses_heart() {
        let mut w = world(3);
        let (priest, god) = lands(&mut w);
        // Nobody has a use for them.
        passes(&mut w, true);
        assert!(w.sim(priest).retainer_of.is_none() && w.sim(priest).service == SERVICE.0);
        w.sim_mut(priest).starvation = 0.3;
        let heart = w.missions.missions[0].heart;
        passes(&mut w, false);
        assert!(w.sim(priest).service == SERVICE.1 && w.missions.missions[0].heart < heart - HUNGER);
        // Someone who shares their god and has plenty does.
        let host = w.tribes[0].members[2];
        w.sim_mut(host).store = 200.0;
        let old = w.sim(host).faith;
        pantheon::bring_up(&mut w, host, &[(old, 0.6), (god, 0.4)]);
        passes(&mut w, true);
        assert_eq!((w.sim(priest).retainer_of, w.sim(priest).role), (Some(host), Some(Role::Priest)));
        // Who has no heart left waits for a ship, and goes with it.
        w.missions.missions[0].heart = 0.0;
        w.missions.missions[0].flock = 0;
        passes(&mut w, false);
        assert!(w.missions.missions[0].waits.is_some());
        take_home(&mut w, &[THERE]);
        assert!(w.sim(priest).alive);
        take_home(&mut w, &[HERE]);
        assert_eq!((w.sim(priest).death, w.missions.missions[0].end.map(|e| e.0)), (Some(DeathCause::Departed), Some(End::WentHome)));
        assert!(!w.tribes[0].members.contains(&priest));
        // Whom no ship takes stays and is like anyone else, and whoever starves is told of.
        let mut w = world(3);
        let (priest, _) = lands(&mut w);
        for _ in 0..200 {
            w.missions.missions[0].heart = 0.0;
            passes(&mut w, false);
        }
        assert!(w.sim(priest).alive && w.sim(priest).role.is_none() && w.missions.missions[0].end.map(|e| e.0) == Some(End::GaveUp));
        let mut w = world(3);
        let (priest, _) = lands(&mut w);
        w.kill(priest, DeathCause::Starvation);
        month(&mut w);
        assert_eq!(w.missions.missions[0].end.map(|e| e.0), Some(End::Starved));
    }

    #[test]
    fn a_chief_who_shares_the_god_welcomes_and_feeds_its_priest() {
        let mut w = world(4);
        let (priest, god) = lands(&mut w);
        let c = chief(&mut w, god, true, 1.0);
        w.sim_mut(c).store = 200.0;
        w.tribes[0].chiefdom = true;
        (0..60).for_each(|_| passes(&mut w, true));
        assert_eq!((w.missions.missions[0].answer, w.sim(priest).retainer_of), (Answer::Welcome, Some(c)));
        assert!(w.missions.tidings.is_empty());
    }

    #[test]
    fn a_middling_chief_shrugs() {
        let shrugs = (1..=20).filter(|&seed| {
            let mut w = world(seed);
            let (_, god) = lands(&mut w);
            let c = chief(&mut w, god, true, 0.5);
            w.sim_mut(c).faith = w.tribes[0].faith;
            while w.missions.missions[0].answer == Answer::Nothing {
                passes(&mut w, true);
            }
            w.missions.missions[0].answer == Answer::Ignored
        });
        assert!(shrugs.count() > 10);
    }

    #[test]
    fn a_hostile_chief_forbids_it_and_ships_hear_what_he_does_to_those_who_go_on() {
        let (mut killed, mut driven, mut obeyed) = (0, 0, 0);
        for seed in 1..=30 {
            let mut w = world(seed);
            let (priest, god) = lands(&mut w);
            w.cfg.outcasts = true;
            chief(&mut w, god, false, 1.0);
            (w.offmap.realms[0].drawn, w.offmap.realms[1].drawn) = (0.8, 0.8);
            for c in w.tribes[0].cells.clone() {
                w.offmap.realms[0].ports.insert(c, 0.1);
            }
            for _ in 0..120 {
                passes(&mut w, true);
                if !w.sim(priest).alive || !w.exiles.is_empty() {
                    break;
                }
            }
            let driven_out = !w.exiles.is_empty();
            intertribal::exile(&mut w);
            assert_eq!(w.missions.missions[0].answer, Answer::Forbidden);
            let cost = |w: &mut World| {
                hear(w, 1);
                assert_eq!(w.offmap.realms[1].drawn, 0.8, "what is it to them");
                hear(w, 0);
                assert!(w.missions.tidings.is_empty());
                (w.offmap.realms[0].drawn, w.offmap.realms[0].ports[&HERE])
            };
            if !w.sim(priest).alive {
                killed += 1;
                assert!(w.sim(priest).death == Some(DeathCause::Punishment) && w.missions.missions[0].end.map(|e| e.0) == Some(End::Killed));
                let (drawn, port) = cost(&mut w);
                assert!(drawn < 0.6 && port < 0.03);
            } else if driven_out {
                driven += 1;
                assert!(!w.tribes[0].members.contains(&priest) && w.stats.missions.driven_out == 1 && w.stats.missions.silenced == 1);
                let (drawn, port) = cost(&mut w);
                assert!((0.6..0.8).contains(&drawn) && (0.03..0.1).contains(&port));
            } else {
                obeyed += 1;
                assert!(!w.missions.missions[0].defies && w.missions.tidings.is_empty());
            }
        }
        assert!(killed > 3 && driven > 3 && obeyed > 0, "{killed}, {driven} and {obeyed}");
    }

    #[test]
    fn the_devout_hold_on_harder_when_their_priest_is_killed() {
        let (mut firm, mut faint) = (0.0, 0.0);
        for seed in 1..=20 {
            let mut w = world(seed);
            let (_, god) = lands(&mut w);
            let c = chief(&mut w, god, false, 1.0);
            let m = w.tribes[0].members.clone();
            for (k, &id) in m[1..7].iter().enumerate() {
                let old = w.sim(id).faith;
                pantheon::bring_up(&mut w, id, &[(old, 0.6), (god, 0.4)]);
                w.sim_mut(id).norms[FAITH] = if k < 3 { 1.0 } else { 0.0 };
                w.sim_mut(id).grievance = 0.0;
            }
            w.activate(0);
            put_to_death(&mut w, 0, c);
            assert!(m[1..4].iter().filter(|&&id| w.sim(id).grievance > 0.0).count() as u32 == w.stats.missions.held_on);
            firm += m[1..4].iter().map(|&id| pantheon::share(w.sim(id), god)).sum::<f32>() / 60.0;
            faint += m[4..7].iter().map(|&id| pantheon::share(w.sim(id), god)).sum::<f32>() / 60.0;
        }
        assert!(firm > 0.44 && faint < 0.35, "{firm} and {faint}");
    }

    #[test]
    fn priests_who_lose_by_it_speak_against_it_and_those_of_the_same_name_for_it() {
        let mut w = world(5);
        let (priest, god) = lands(&mut w);
        let other = w.tribes[0].members[3];
        w.sim_mut(other).role = Some(Role::Priest);
        w.activate(0);
        let before = pressed(&w, god, priest);
        w.tribe.gods = vec![(1, 0.5), (god, 0.5)];
        let after = pressed(&w, god, priest);
        assert!(before < 0.0 && after < before);
        w.sim_mut(other).faith = god;
        assert!(pressed(&w, god, priest) > 0.0);
    }

    #[test]
    fn a_pupil_becomes_a_priest_if_someone_feeds_them() {
        let ordained = |rich: bool| {
            let mut w = world(6);
            let (_, god) = lands(&mut w);
            let c = chief(&mut w, god, true, 0.5);
            w.tribes[0].chiefdom = true;
            let flock = w.tribes[0].members[1..6].to_vec();
            for m in flock {
                if w.sim(m).role.is_none() {
                    let old = w.sim(m).faith;
                    pantheon::bring_up(&mut w, m, &[(old, 0.6), (god, 0.4)]);
                    w.sim_mut(m).norms[FAITH] = 1.0;
                }
            }
            for _ in 0..12 * 25 {
                w.sim_mut(c).store = if rich { 200.0 } else { 0.0 };
                passes(&mut w, true);
            }
            let native = w.tribe_population(&w.tribes[0]).filter(|s| specialists::is_priest(s) && s.faith == god && s.id != w.missions.missions[0].priest).count();
            assert_eq!(native as u32, w.stats.missions.ordained);
            native
        };
        assert!(ordained(true) > 0 && ordained(false) == 0);
    }

    #[test]
    fn enough_followers_raise_a_shrine_and_a_few_dont() {
        let raised = |followers: usize| {
            let mut w = world(9);
            let (_, god) = lands(&mut w);
            chief(&mut w, god, true, 0.5);
            // They hold little of all the devotion there is, and nobody else cares.
            let some = w.tribes[0].members[1..=followers].to_vec();
            for m in some {
                let old = w.sim(m).faith;
                pantheon::bring_up(&mut w, m, &[(old, 0.85), (god, 0.15)]);
                (w.sim_mut(m).norms[FAITH], w.sim_mut(m).free_time) = (1.0, 0.5);
            }
            // The people have built there for a god of their own already.
            let old = w.tribes[0].faith;
            w.land.monument[HERE] = Some(belief::Monument { faith: old, progress: 1.0, raised: true });
            w.activate(0);
            for _ in 0..12 * 10 {
                shrine(&mut w, 0);
                w.tribe.members.clone().into_iter().for_each(|m| w.sim_mut(m).starvation = -1.0);
            }
            (w.stats.missions.shrines, stands(&w, HERE, god))
        };
        // The chief is one of them as well.
        assert_eq!((raised(3), raised(2)), ((1, true), (0, false)));
        // Where one stands more people come by.
        let won = |stands: bool| -> u32 {
            (1..=12).map(|seed| {
                let mut w = world(seed);
                let (_, god) = lands(&mut w);
                w.missions.missions[0].speaks = [1.0; FAMILY_COUNT];
                if stands {
                    w.missions.shrines.push((HERE, god, 1.0));
                }
                (0..36).for_each(|_| passes(&mut w, true));
                w.stats.missions.won
            }).sum()
        };
        let (with, without) = (won(true), won(false));
        assert!(with > without, "{with} and {without}");
    }

    #[test]
    fn shrine_skips_empty_ticks_and_follows_a_merged_faith() {
        let mut w = world(24);
        let (_, god) = lands(&mut w);
        let other = w.tribes[0].faith;
        let some = w.tribes[0].members[1..=FLOCK].to_vec();
        for &m in &some {
            pantheon::bring_up(&mut w, m, &[(other, 0.8), (god, 0.2)]);
            (w.sim_mut(m).norms[FAITH], w.sim_mut(m).free_time) = (1.0, 0.0);
        }
        w.activate(0);
        shrine(&mut w, 0);
        assert!(w.missions.shrines.is_empty(), "empty-handed tick leaves no zero entry");
        // Start building, merge the two faiths mid-construction, and finish without an orphan entry.
        for &m in &some {
            w.sim_mut(m).free_time = 0.5;
        }
        shrine(&mut w, 0);
        assert_eq!(w.missions.shrines.len(), 1);
        let partial = w.missions.shrines[0].2;
        assert!(partial > 0.0 && partial < 1.0);
        // Merge through pantheon::merge so missions::renamed runs and combines partial entries too.
        w.missions.shrines.push((HERE, other, 0.5));
        w.activate(0);
        pantheon::merge(&mut w, god, other);
        let now_god = pantheon::now(&w, god);
        assert_eq!(w.missions.shrines.len(), 1);
        assert_eq!(w.missions.shrines[0].1, now_god);
        assert!((w.missions.shrines[0].2 - (partial + 0.5)).abs() < 1e-5);
        assert_eq!(w.missions.missions[0].faith, now_god);
        // Even if merged is set directly without rename, shrine matches by pantheon::now.
        let tid = w.tribes[0].id;
        let third = belief::found(&mut w, tid, [0.5; culture::COUNT], None);
        w.faiths[now_god as usize - 1].merged = Some((third, 0));
        w.missions.missions[0].faith = third;
        some.iter().for_each(|&m| pantheon::bring_up(&mut w, m, &[(third, 1.0)]));
        w.activate(0);
        shrine(&mut w, 0);
        assert_eq!(w.missions.shrines.len(), 1);
        assert_eq!(w.missions.shrines[0].1, third);
        assert!(w.missions.shrines[0].2 > partial + 0.5);
        // Two partial entries summing past 1.0 stay shy until the next tick counts the shrine.
        let (a, b) = (third, belief::found(&mut w, tid, [0.5; culture::COUNT], None));
        w.missions.shrines = vec![(HERE, a, 0.6), (HERE, b, 0.5)];
        renamed(&mut w, b, a);
        assert_eq!(w.missions.shrines, vec![(HERE, a, 0.999)]);
    }

    #[test]
    fn the_sick_remember_whom_a_healer_prayed_to() {
        let vows = |craft: Craft| {
            let mut w = world(10);
            let (_, god) = lands(&mut w);
            (w.missions.missions[0].craft, w.missions.missions[0].speaks) = (craft, [1.0; FAMILY_COUNT]);
            let some = w.tribes[0].members[1..6].to_vec();
            for m in some {
                w.sim_mut(m).sick = Some(0);
            }
            w.activate(0);
            (0..20).for_each(|_| tend(&mut w, 0));
            w.tribe.members.iter().filter(|&&m| w.sim(m).vow.is_some_and(|v| v.god == god && v.trouble == Trouble::Sickness)).count()
        };
        assert_eq!((vows(Craft::Healing), vows(Craft::Letters)), (5, 0));
    }

    #[test]
    fn those_who_come_back_may_have_taken_up_a_god_over_there() {
        let mut w = world(11);
        let from = w.tribes[0].id;
        let mixed = (0..100).filter(|_| {
            let mut gods = vec![(1, 1.0)];
            lived_there(&mut w, 100, from, &mut gods);
            assert!((gods.iter().map(|g| g.1).sum::<f32>() - 1.0).abs() < 1e-5);
            gods.len() == 2 && w.faiths[gods[1].0 as usize - 1].land.is_some()
        });
        assert!((30..70).contains(&mixed.count()));
        assert_eq!(w.faiths.iter().filter(|f| f.land.is_some()).count(), w.offmap.realms.len());
    }

    #[test]
    fn ships_and_raiders_go_easier_on_those_who_share_their_god() {
        let mut w = world(7);
        let (_, god) = lands(&mut w);
        assert_eq!((terms(&w, 0, 0), among_friends(&w, 0, 0), lure(&w, Some(0), 0)), (1.0, 0.0, 1.0));
        w.tribes[0].gods = vec![(god, 0.5), (1, 0.5)];
        assert!(terms(&w, 0, 0) < 1.0 && among_friends(&w, 0, 0) > 1.0 && lure(&w, Some(0), 0) < 1.0);
        assert_eq!((terms(&w, 1, 0), lure(&w, Some(1), 0), lure(&w, None, 0)), (1.0, 1.0, 1.0), "only from there");
        // Only those with a reason to help them do.
        let m = w.tribes[0].members.clone();
        (w.sim_mut(m[4]).faith, w.sim_mut(m[5]).faith, w.sim_mut(m[5]).grievance, w.sim_mut(m[6]).grievance) = (god, god, 0.9, 0.9);
        let mut helped = [0; 7];
        for _ in 0..400 {
            let (friends, works) = friends_ashore(&mut w, Some(0), 0, HERE);
            assert!((works - (1.0 - GUIDE * friends.len() as f32)).abs() < 1e-6);
            friends.iter().for_each(|f| helped[m.iter().position(|x| x == f).unwrap()] += 1);
        }
        // Hatred is what makes someone do it, and the god makes it easier.
        assert!(helped[..5] == [0; 5] && helped[5] > 300 && (10..80).contains(&helped[6]), "{helped:?}");
        assert!(w.stats.missions.guides == helped[5] + helped[6] && w.stats.missions.same_god == helped[5]);
    }

    #[test]
    fn whoever_prays_to_any_god_of_the_raiders_helps_them_the_sooner() {
        let mut w = world(7);
        w.cfg.pantheons = true;
        lands(&mut w);
        let id = w.tribes[0].id;
        let second = belief::found(&mut w, id, [0.5; culture::COUNT], None);
        w.faiths[second as usize - 1].land = Some(0);
        let m = w.tribes[0].members[5];
        pantheon::bring_up(&mut w, m, &[(second, 1.0)]);
        w.sim_mut(m).grievance = 1.0;
        for _ in 0..20 {
            assert_eq!(friends_ashore(&mut w, Some(0), 0, HERE).0, vec![m]);
        }
        assert_eq!(w.stats.missions.same_god, 20);
    }

    /// Everyone in a tribe worships a god beside their own, as much as they can.
    fn devoted(w: &mut World, t: usize, god: u32) {
        for m in w.tribes[t].members.clone() {
            pantheon::bring_up(w, m, &[(god, 1.0)]);
        }
        w.tribes[t].gods = vec![(god, 1.0)];
    }

    #[test]
    fn a_ship_asks_less_of_those_who_share_its_god_and_what_they_pay_with_is_worth_as_much() {
        // Food for a measure of tin, and what the crew thinks of the port, with tin from the first realm.
        let paid = |shares: bool, free: bool| {
            let mut w = world(1);
            (w.cfg.mining, w.cfg.fire, w.cfg.depletion, w.cfg.free_prices) = (true, true, true, free);
            let id = w.tribes[0].id;
            let god = bring(&mut w, 0, id);
            if shares {
                devoted(&mut w, 0, god);
            }
            for m in w.tribes[0].members.clone() {
                w.sim_mut(m).knows |= tech::with(&[Tech::Copperworking, Tech::BronzeWeapon]);
            }
            w.tribes[1].cells.clear();
            w.missions_rng = ChaCha8Rng::seed_from_u64(1);
            for _ in 0..200 {
                w.offmap.realms.iter_mut().for_each(|r| (r.turmoil, r.drawn) = (0.0, 1.0));
                w.month += 1;
                w.tribes[0].resources[Deposit::Tin as usize] = 0.0;
                let head = w.tribes[0].members[0];
                w.sim_mut(head).store = 400.0;
                ships_call(&mut w);
            }
            let t = &w.stats.offmap;
            assert!(t.tin > 10.0);
            (t.food / t.tin, w.offmap.realms[0].ports[&HERE])
        };
        for free in [false, true] {
            let (usual, friends) = (paid(false, free), paid(true, free));
            let less = friends.0 / usual.0;
            assert!((less - (1.0 - TERMS) as f64).abs() < 0.01, "{less}");
        }
    }

    #[test]
    fn crews_like_a_port_where_people_pray_as_they_do() {
        let liked = |shares: bool| {
            let mut w = world(1);
            let id = w.tribes[0].id;
            let god = bring(&mut w, 0, id);
            if shares {
                devoted(&mut w, 0, god);
            }
            for m in w.tribes[0].members.clone() {
                w.sim_mut(m).store = 0.0;
            }
            for _ in 0..100 {
                w.offmap.realms.iter_mut().for_each(|r| (r.turmoil, r.drawn) = (0.0, 1.0));
                w.month += 1;
                ships_call(&mut w);
            }
            w.offmap.realms[0].ports[&HERE]
        };
        let (friends, strangers) = (liked(true), liked(false));
        assert!(friends > strangers + 0.1, "{friends} and {strangers}");
    }

    #[test]
    fn raiders_bring_their_god_and_leave_those_who_share_it_alone_if_they_can() {
        // Whoever stays is a people of that god, whether or not anyone here knew it.
        for known in [false, true] {
            let mut settled = 0;
            for seed in 1..=8 {
                let mut w = world(seed);
                w.tribes.iter_mut().for_each(|t| t.chief = None);
                if known {
                    let id = w.tribes[1].id;
                    bring(&mut w, 0, id);
                }
                raid(&mut w, 0, 4, true);
                let god = god_of(&w, 0).expect("they brought it");
                let Some(&id) = w.offmap.strangers.first() else { continue };
                let t = w.tribe_index(id).unwrap();
                settled += 1;
                let free = w.tribe_population(&w.tribes[t]).filter(|s| s.bond.is_none() && !s.is_bound(w.month));
                assert!(w.tribes[t].faith == god && free.map(|s| s.faith).all(|f| f == god) && w.faiths[god as usize - 1].land == Some(0));
            }
            assert!(settled > 2, "{settled}");
        }
        let mut w = world(1);
        let id = w.tribes[0].id;
        let god = bring(&mut w, 0, id);
        let here = |w: &mut World| (0..2000).filter(|_| would_land(w, 0) == HERE).count() as f32;
        let before = here(&mut w);
        devoted(&mut w, 0, god);
        let after = here(&mut w);
        assert!(after < 0.85 * before, "{before} and {after}");
    }

    #[test]
    fn whoever_hates_their_masters_doesnt_stand_in_the_way_of_raiders_of_their_god() {
        let raids = |bitter: bool| -> (u32, u32) {
            (1..=12).fold((0, 0), |(won, dead), seed| {
                let mut w = world(seed);
                w.tribes[1].cells.clear();
                w.tribes[0].chief = None;
                let id = w.tribes[0].id;
                let god = bring(&mut w, 0, id);
                devoted(&mut w, 0, god);
                for m in w.tribes[0].members.clone() {
                    (w.sim_mut(m).grievance, w.sim_mut(m).store) = (if bitter { 1.0 } else { 0.0 }, 60.0);
                }
                // Those of the second tribe are out of reach.
                for m in w.tribes[1].members.clone() {
                    w.sim_mut(m).camp = NO_CAMP;
                }
                let won_it = raid(&mut w, 0, 1, false).expect("nobody pays them");
                // What they did is held against those of their realm, but not that they tried.
                assert_eq!((robbed(&w, 0, id), robbed(&w, 1, id)), (won_it, false));
                (won + won_it as u32, dead + w.stats.offmap.killed)
            })
        };
        let (friends, foes) = (raids(true), raids(false));
        assert!(friends == (12, 0) && foes.0 < 12 && foes.1 > 0, "{friends:?} and {foes:?}");
        // Whoever paid them to go away was robbed as well.
        let mut w = world(7);
        for t in 0..2 {
            let c = w.tribes[t].chief.unwrap();
            w.sim_mut(c).store = 300.0;
            w.sim_mut(c).traits.set(Trait::Ambition, 1.0);
        }
        assert!(raid(&mut w, 0, 5, false).is_none() && w.stats.offmap.paid_off == 1);
        assert_eq!(w.tribes.iter().filter(|t| robbed(&w, 0, t.id)).count(), 1);
    }

    #[test]
    fn whoever_was_beyond_the_sea_may_bring_a_god_home() {
        let (mut crews, mut children) = (0, 0);
        for seed in 1..=30 {
            let mut w = world(seed);
            for m in w.tribes[0].members.clone() {
                w.sim_mut(m).norms[FAITH] = 1.0;
            }
            there_and_back(&mut w, 1);
            crews += (w.stats.missions.abroad > 0) as u32;
            assert!(god_of(&w, 0).is_none() && god_of(&w, 1).is_some() == (w.stats.missions.abroad > 0));
            let mut w = world(seed);
            let old = w.tribes[0].faith;
            children_return(&mut w, old);
            children += (w.stats.missions.abroad > 0) as u32;
        }
        assert!(crews > 2 && children > 5, "{crews} and {children}");
    }

    #[test]
    fn the_months_of_the_world_go_by_with_a_priest_ashore() {
        let mut w = world(12);
        let (priest, _) = lands(&mut w);
        for _ in 0..3 {
            w.sim_mut(priest).starvation = -1.0;
            w.step_month();
        }
        let ours = w.tribes.iter().find(|t| t.members.contains(&priest)).unwrap().language.family;
        assert!(w.stats.missions.months == 3 && w.missions.missions[0].speaks[ours] > FIRST_WORDS);
        // What becomes of them is noted.
        w.kill(priest, DeathCause::OldAge);
        w.step_month();
        assert_eq!((w.missions.missions[0].end.map(|e| e.0), w.stats.missions.months), (Some(End::Died), 3));
    }

    #[test]
    fn nobody_comes_round_to_a_priest_they_dont_understand() {
        // One of the island's own preaches to everyone at once, and whoever came over the sea speaks to those who follow them.
        let turned = |foreign: bool| {
            let mut w = world(13);
            let (priest, god) = lands(&mut w);
            if !foreign {
                w.missions.missions.clear();
            }
            w.activate(0);
            for m in 0..400 {
                w.month = m;
                w.sim_mut(priest).patron = None;
                belief::tribe_month(&mut w);
            }
            w.activate(0);
            holders(&w, god)
        };
        assert!(turned(true) == 1 && turned(false) > 1);
    }

    #[test]
    fn followers_with_enough_dont_let_their_priest_starve() {
        let mut w = world(23);
        let (priest, god) = lands(&mut w);
        let m = w.tribes[0].members.clone();
        for &x in &m[1..4] {
            w.sim_mut(x).faith = god;
        }
        (w.sim_mut(m[2]).store, w.sim_mut(m[3]).camp) = (KEEPS, THERE);
        w.activate(0);
        let fed = |w: &mut World, starvation: f32| {
            (w.sim_mut(priest).starvation, w.sim_mut(priest).store) = (starvation, 0.0);
            feed(w, priest, god);
            w.sim(priest).store
        };
        assert_eq!(fed(&mut w, -0.1), 0.0);
        // Only one of them is there and has any to spare.
        let before = w.sim(m[1]).store;
        assert_eq!(fed(&mut w, 0.5), ALMS * 0.5);
        assert!(w.sim(m[1]).store == before - ALMS * 0.5 && w.sim(m[2]).store == KEEPS && w.sim(m[3]).store == 5.0);
        w.sim_mut(m[2]).grain = 10.0;
        assert_eq!((fed(&mut w, 0.5), w.sim(m[2]).grain), (ALMS, 10.0 - ALMS * 0.5));
    }

    #[test]
    fn a_priest_who_moved_has_one_month_and_one_chief() {
        let mut w = world(14);
        let (priest, _) = lands(&mut w);
        passes(&mut w, true);
        intertribal::move_sim(&mut w, 0, 1, priest);
        w.sim_mut(priest).camp = THERE;
        let months = w.stats.missions.months;
        for t in 0..2 {
            w.activate(t);
            tribe_month(&mut w);
            w.activate(t);
        }
        assert_eq!((w.stats.missions.months, w.missions.missions[0].people), (months + 1, w.tribes[1].id));
    }

    #[test]
    fn what_a_chief_said_holds_while_he_leads() {
        for (answer, gone) in [(Answer::Forbidden, true), (Answer::Welcome, true), (Answer::Forbidden, false)] {
            let mut w = world(15);
            let (_, _) = lands(&mut w);
            let c = w.tribes[0].chief.unwrap();
            let m = &mut w.missions.missions[0];
            (m.answer, m.judge, m.defies) = (answer, Some(c), false);
            if gone {
                w.kill(c, DeathCause::OldAge);
                w.tribes[0].chief = None;
            }
            passes(&mut w, true);
            let m = &w.missions.missions[0];
            assert_eq!((m.answer, m.judge), if gone { (Answer::Nothing, None) } else { (answer, Some(c)) });
        }
    }

    #[test]
    fn a_dead_host_vouches_for_nobody() {
        let judged = |alive: bool| {
            let mut w = world(16);
            lands(&mut w);
            let (chief, host) = (w.tribes[0].chief, w.tribes[0].members[3]);
            w.sim_mut(host).patron = chief;
            w.missions.missions[0].host = Some(host);
            if !alive {
                w.kill(host, DeathCause::OldAge);
            }
            for _ in 0..60 {
                w.missions.missions[0].speaks = [0.0; FAMILY_COUNT];
                passes(&mut w, true);
            }
            w.missions.missions[0].judge.is_some()
        };
        assert!(judged(true) && !judged(false));
    }

    #[test]
    fn nobody_feeds_a_priest_where_priests_arent_kept_or_from_another_camp() {
        let mut w = world(17);
        let (priest, god) = lands(&mut w);
        let host = w.tribes[0].members[2];
        w.sim_mut(host).store = 200.0;
        w.sim_mut(host).faith = god;
        let fed = |w: &mut World| {
            w.activate(0);
            let by = feeds(w, priest, god, Answer::Ignored);
            w.activate(0);
            by
        };
        assert_eq!(fed(&mut w), Some(host));
        w.tribes[0].customs[FAITH] = 0.0;
        assert_eq!(fed(&mut w), None);
        w.tribes[0].customs[FAITH] = 0.5;
        w.sim_mut(host).camp = THERE;
        assert_eq!(fed(&mut w), None);
    }

    #[test]
    fn the_chiefs_word_is_the_only_one_on_a_priest() {
        // The harshest chief there is, and as devout as can be, has welcomed one priest and never heard of the other.
        let leant_on = |preaching: bool| {
            let mut w = world(18);
            let (priest, _) = lands(&mut w);
            let c = w.tribes[0].chief.unwrap();
            w.tribes[0].customs[HARSHNESS] = 1.0;
            w.sim_mut(c).norms[FAITH] = 1.0;
            if !preaching {
                w.missions.missions.clear();
            }
            w.activate(0);
            for m in 0..240 {
                w.month = m;
                belief::persecution_stage(&mut w);
            }
            w.stats.belief.persecutions > 0 || w.exiles.iter().any(|x| x.0 == priest)
        };
        assert!(!leant_on(true) && leant_on(false));
    }

    #[test]
    fn a_guest_nobody_follows_is_no_party_to_who_leads() {
        let mut w = world(19);
        let (priest, _) = lands(&mut w);
        w.activate(0);
        assert!(bystander(&w, priest));
        let other = w.tribe.members[3];
        assert!(!bystander(&w, other));
        w.sim_mut(other).patron = Some(priest);
        assert!(!bystander(&w, priest));
        // One who is as ambitious and bitter as can be reaches for the chief's seat, holds back tribute, and stands in the way of whoever claims an empty seat. For a guest
        // it isn't there to be had.
        let quarrels = |guest: bool, empty: bool| {
            let mut w = world(19);
            (w.cfg.challenges, w.cfg.specialists) = (true, false);
            let (priest, _) = lands(&mut w);
            if !guest {
                w.missions.missions.clear();
            }
            w.activate(0);
            let m = w.tribe.members.clone();
            for _ in 0..12 * 40 {
                for &x in &m {
                    let s = w.sim_mut(x);
                    (s.alive, s.grievance, s.prestige) = (true, 0.0, 0.0);
                    s.patron = if empty && x != m[1] { Some(m[1]) } else { None };
                }
                w.tribe.members = m.clone();
                w.tribe.chief = if empty { None } else { Some(m[0]) };
                (w.sim_mut(priest).patron, w.sim_mut(priest).grievance) = (None, 5.0);
                w.sim_mut(priest).traits.set(Trait::Ambition, 100.0);
                w.sim_mut(m[0]).traits.set(Trait::Ambition, 100.0);
                w.sim_mut(m[0]).traits.set(Trait::Generosity, 0.0);
                crate::politics::politics_stage(&mut w);
                w.month += 1;
            }
            let t = &w.stats;
            [t.challenges, t.defiant_beaten + t.defiant_won, t.claims - t.claims_accepted]
        };
        let (guest, claims) = (quarrels(true, false), quarrels(true, true));
        assert!(guest[..2] == [0, 0] && claims[2] == 0, "{guest:?} and {claims:?}");
        let (ours, claims) = (quarrels(false, false), quarrels(false, true));
        assert!(ours[0] > 0 && ours[1] > 0 && claims[2] > 0, "{ours:?} and {claims:?}");
    }

    #[test]
    fn friends_ashore_let_raiders_past_the_works() {
        // Six who wouldn't fight anyway, and know a way in.
        let won = |bitter: bool| {
            let raids = (1..=60).filter(|&seed| {
                let mut w = world(seed);
                w.tribes[1].cells.clear();
                w.tribes[0].chief = None;
                let id = w.tribes[0].id;
                let god = bring(&mut w, 0, id);
                devoted(&mut w, 0, god);
                w.land.fort[HERE] = 1.0;
                for (k, m) in w.tribes[0].members.clone().into_iter().enumerate() {
                    w.sim_mut(m).store = 60.0;
                    if k < 6 {
                        (w.sim_mut(m).role, w.sim_mut(m).grievance) = (Some(Role::Priest), if bitter { 1.0 } else { 0.0 });
                    }
                }
                for m in w.tribes[1].members.clone() {
                    w.sim_mut(m).camp = NO_CAMP;
                }
                raid(&mut w, 0, 1, false).expect("nobody pays them")
            });
            raids.count()
        };
        let (open, shut) = (won(true), won(false));
        assert!(open > shut, "{open} and {shut}");
    }

    #[test]
    fn those_with_a_family_here_go_home_with_it() {
        let mut w = world(20);
        let (priest, _) = lands(&mut w);
        let m = w.tribes[0].members.clone();
        let mate = *m[1..].iter().find(|&&x| w.sim(x).sex != w.sim(priest).sex && w.sim(x).partner.is_none()).unwrap();
        (w.sim_mut(priest).partner, w.sim_mut(mate).partner) = (Some(mate), Some(priest));
        w.sim_mut(mate).traits.set(Trait::KinPreference, 0.0);
        let g = w.sim(mate).genome.clone();
        let mut child = |alive: bool, home: usize| {
            let id = w.add_sim(g.clone(), None, None, 40);
            let (s, tribe) = (w.sim_mut(id), 0);
            (s.camp, s.tribe) = (home, tribe);
            (s.mother, s.father) = (Some(mate), Some(priest));
            w.sim_mut(priest).children.push(id);
            if alive {
                w.tribes[(home == THERE) as usize].members.push(id);
            } else {
                w.sim_mut(id).alive = false;
            }
            id
        };
        let (_dead, young, away) = (child(false, HERE), child(true, HERE), child(true, THERE));
        w.missions.missions[0].waits = Some(0);
        take_home(&mut w, &[HERE]);
        assert!(w.sim(priest).alive, "one of them lives on the other shore");
        w.sim_mut(away).alive = false;
        // Whoever would miss their own kin too much doesn't go, nor does the priest without them.
        w.sim_mut(mate).traits.set(Trait::KinPreference, 100.0);
        take_home(&mut w, &[HERE]);
        assert!(w.sim(priest).alive);
        w.sim_mut(mate).traits.set(Trait::KinPreference, 0.0);
        take_home(&mut w, &[HERE]);
        assert!([priest, mate, young].iter().all(|&x| w.sim(x).death == Some(DeathCause::Departed)));
        assert_eq!((w.missions.missions[0].end.map(|e| e.0), w.stats.missions.family), (Some(End::WentHome), 2));
    }

    #[test]
    fn each_way_to_end_is_told_apart_and_what_chiefs_do_is_heard_of() {
        let ends = |cause: DeathCause, change: &dyn Fn(&mut World, SimId)| {
            let mut w = world(21);
            let (priest, _) = lands(&mut w);
            change(&mut w, priest);
            month(&mut w);
            w.kill(priest, cause);
            month(&mut w);
            (w.missions.missions[0].end.unwrap().0, w.missions.tidings.len())
        };
        let nothing = |_: &mut World, _: SimId| {};
        for (cause, end, heard) in [
            (DeathCause::OldAge, End::Died, 0),
            (DeathCause::Starvation, End::Starved, 0),
            (DeathCause::Raid, End::Slain, 0),
            (DeathCause::Challenge, End::Slain, 0),
            (DeathCause::Punishment, End::Executed, 1),
            (DeathCause::Departed, End::WentHome, 0),
        ] {
            assert_eq!(ends(cause, &nothing), (end, heard));
        }
        let held = |w: &mut World, p: SimId| w.sim_mut(p).bound_until = 100;
        assert_eq!(ends(DeathCause::Departed, &held).0, End::CarriedOff);
        // Whoever is driven out for anything at all is heard of, and counted when they come to live in the wild.
        let mut w = world(21);
        w.cfg.outcasts = true;
        let (priest, _) = lands(&mut w);
        w.exiles.push((priest, w.tribes[0].id));
        let hosts = w.tribes[1].cells.clone();
        w.tribes[1].cells.clear();
        intertribal::exile(&mut w);
        month(&mut w);
        w.tribes[1].cells = hosts;
        let t = &w.stats.missions;
        assert_eq!((t.driven_out, t.silenced, t.outcasts, w.missions.tidings.len()), (1, 0, 1, 1));
        assert!(w.missions.missions[0].outcast);
        // From there they walk to a ship that puts in near by.
        w.missions.missions[0].waits = Some(0);
        take_home(&mut w, &[THERE]);
        assert!(w.sim(priest).alive);
        take_home(&mut w, &[HERE]);
        assert_eq!((w.sim(priest).alive, w.stats.missions.lost_there), (false, 1));
    }

    #[test]
    fn a_newcomer_doesnt_run_off_at_once_and_gets_seed_from_a_host() {
        let mut w = world(22);
        for m in w.tribes[0].members.clone() {
            w.sim_mut(m).traits.set(Trait::Generosity, 100.0);
            w.sim_mut(m).traits.set(Trait::KinPreference, 0.0);
            (w.sim_mut(m).grain, w.sim_mut(m).seed) = (4.0, 1.0);
        }
        let priest = (0..20).find_map(|_| {
            let p = come_ashore(&mut w, 0, 0, HERE, false);
            w.missions.missions.last().unwrap().host.map(|h| (p, h))
        });
        let (priest, host) = priest.expect("somebody takes one of them in");
        assert!(w.sim(priest).settled_until == w.month + intertribal::SETTLE_MONTHS && w.sim(priest).patron == Some(host));
        assert!(w.sim(priest).grain > 1.0 && w.sim(priest).seed == 1.0);
        // Whoever has nobody asks again when they are hungry, and only then.
        let k = w.missions.missions.iter().position(|m| m.priest == priest).unwrap();
        w.missions.missions = vec![w.missions.missions[k].clone()];
        w.sim_mut(priest).patron = None;
        passes(&mut w, true);
        assert_eq!(w.sim(priest).patron, None);
        for _ in 0..12 {
            w.sim_mut(priest).starvation = 0.3;
            passes(&mut w, false);
        }
        assert!(w.sim(priest).patron.is_some());
    }

    #[test]
    fn foreign_priests_inherit_their_realms_lactase() {
        let mut w = world(14);
        w.offmap.realms[0].lactase = 1.0;
        let priest = come_ashore(&mut w, 0, 0, HERE, false);
        assert_eq!(w.sim(priest).lactase, [true, true]);
    }

    #[test]
    fn nothing_happens_without_it_or_what_it_needs() {
        for k in 0..4 {
            let mut w = world(8);
            match k {
                0 => w.cfg.foreign_priests = false,
                1 => w.cfg.many_gods = false,
                2 => w.cfg.belief = false,
                _ => w.cfg.offmap = false,
            }
            let (faiths, sims, before) = (w.faiths.len(), w.sims.len(), w.missions_rng.clone());
            for _ in 0..100 {
                ship(&mut w, 0, &[HERE]);
                let crew = w.tribes[0].members.clone();
                been_there(&mut w, 0, &crew);
                lived_there(&mut w, 100, 0, &mut vec![(1, 1.0)]);
                raiders(&mut w, Some(0), 1, 0);
                friends_ashore(&mut w, Some(0), 0, HERE);
                passes_idle(&mut w);
            }
            assert!(!on(&w) && w.missions_rng == before && (w.faiths.len(), w.sims.len()) == (faiths, sims));
            assert!(line(&w).is_none() && shown(&w).is_empty() && w.missions.missions.is_empty() && w.missions.robbed.is_empty());
        }
    }

    fn passes_idle(w: &mut World) {
        month(w);
        w.activate(0);
        tribe_month(w);
        w.activate(0);
        w.month += 1;
    }
}
