//! Belief: what people hold sacred, what they keep off for it, and what they
//! build and give away in its name.
//!
//! Everyone holds a faith, which they get from their parents and may change
//! later, and may worship other gods beside it (see `pantheon`): people come round to what their patron and their chief believe,
//! sooner where rites are held. Whoever doesn't resents it a little. Faiths
//! cross borders with marriages, captives, and the preaching of devout
//! neighbours, and people who part over what is holy may found a new one.
//!
//! Every faith has a taboo: a kind of food its people leave alone, or a grove
//! that nobody may hunt, burn, plough or graze. That costs food now and leaves
//! more standing. How strictly a tribe keeps it, and how devout it is, are
//! customs like any other (see `culture`).
//!
//! Faiths part ways from within, too. Devout people whom their own faith no
//! longer speaks for may preach a new one, and those who rise from bondage or
//! come out of the wild may found theirs. Against that, harsh and devout chiefs
//! lean on whoever believes otherwise. People marry their own kind sooner, spare
//! them in war and bondage, and fight hardest against those who defile what is holy.
//!
//! Every faith also teaches how to live: it has a view of at least three
//! customs, and is silent on the rest. The more devout its people are, the more
//! they come to see those its way, and it wins over most easily those who do
//! already.
//!
//! The devout hold rites, where food is given up and shared out, feed priests
//! (see `specialists`) and raise monuments, which take the spare time of many
//! people over years. All that is lost to finding food. What it buys is that
//! more people can live together as one.

use crate::levant;
use crate::letters;
use crate::disasters;
use crate::bondage;
use crate::brewing;
use crate::calendar;
use crate::camp::{self, NO_CAMP};
use crate::crime;
use crate::culture::{self, Customs};
use crate::genes::Trait;
use crate::land::NO_OWNER;
use crate::marriage;
use crate::maths;
use crate::missions;
use crate::publicworks;
use crate::roles;
use crate::rest::{TRAIN_FOOD, TRAIN_RESERVE};
use crate::nobility;
use crate::pantheon::{self, Cause, Origin};
use crate::sim::{Sim, SimId, ages};
use crate::social;
use crate::specialists;
use crate::tech::{self, Tech};
use crate::wild;
use crate::world::{ChronicleKind, Tribe, World, people, person};
use rand::Rng;
use rand_chacha::ChaCha8Rng;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// The number of no faith at all.
pub const NO_FAITH: u32 = 0;

/// How many times the followers of a tribe's faith another needs to replace it.
const CLEARLY_MORE: f32 = 1.25;

/// Share of the work on a forbidden source given up where the taboo is kept as
/// strictly as can be, and the share of that which goes to other food instead.
const FORGONE: f32 = 0.7;
/// And how far those keep off beer whose faith forbids it, however loose they are.
const KEEPS_DRY: f32 = 0.4;
pub const REDIRECTED: f32 = 0.5;
/// How strictly a tribe must keep its taboos to have a sacred grove, and the
/// parcels it needs to spare one for each.
const KEEPS_GROVE: f32 = 0.3;
const PARCELS_PER_GROVE: usize = 4;

/// Monthly chance that someone of no particular mind comes round to the faith
/// of a patron or chief as devout as can be, and how many times that while a
/// rite is fresh in mind, without a priest and with one.
const CONVERT: f32 = 0.004;
const RITE_CONVERTS: f32 = 3.0;
const PRIEST_CONVERTS: f32 = 8.0;
/// How many times as readily someone comes round to a ruler or a preacher while
/// their patron, or whoever they are married to, holds their own faith.
const IN_COMPANY: f32 = 0.3;
/// The same for a priest of a faith other than the tribe's own.
const PREACH: f32 = 0.002;
/// Monthly grievance of someone devout who lives under another faith. It builds
/// up to ten times this.
const FRICTION: f32 = 0.03;
/// How many times that for someone whose own people share their faith: with a
/// congregation behind them, they would sooner live apart.
const CONGREGATION: f32 = 4.0;
/// How devout a tribe without a priest must be to preach to its neighbours, the
/// monthly chance that it wins someone over at its most devout, how many times
/// that with a priest, and the relations below which nobody listens.
const PREACHES: f32 = 0.3;
const ABROAD_RATE: f32 = 0.05;
const PRIEST_ABROAD: f32 = 3.0;
const HOSTILE: f32 = -0.1;
/// Monthly warmth between neighbours of one faith.
const FELLOWSHIP: f32 = 0.003;
/// How far apart a band and those it leaves must be over what is holy for it to
/// be a matter of faith, the chance that it founds its own faith then, and
/// otherwise if it is as devout as can be.
const SCHISM_GAP: f32 = 0.3;
const SCHISM: f32 = 0.5;
const VISION: f32 = 0.05;
/// How far on average a band must be from what the faith it leaves teaches for
/// that to be a matter of faith too, and the chance that it founds its own then.
const TENET_GAP: f32 = 0.25;
const TENET_SCHISM: f32 = 0.35;

/// How devout someone must be to preach a new way, how aggrieved, unless their
/// tribe is less bound together than this, and how many grown people must
/// answer to them if they are no priest.
const PROPHET: f32 = 0.55;
const PROPHET_GRIEVANCE: f32 = 0.4;
const LOOSE: f32 = 0.6;
const HEARERS: u32 = 2;
/// Monthly chance that they do, if they are as devout as can be and disagree
/// with all that their faith teaches; and the least they must disagree with it.
const REFORM: f32 = 0.07;
const DISSENT: f32 = 0.25;
/// Months a faith has been about before anyone breaks with it from within: those
/// who remember its founding do not.
const SETTLED_FAITH: u32 = 25 * 12;
/// Chance that a reformed faith keeps the taboo it had.
const KEEPS_TABOO: f64 = 0.5;
/// How readily a prophet's people and family go along: anyone, and what loyalty
/// or a care for kin adds.
const GOES_ALONG: f32 = 0.4;
const GOES_ALONG_LOYAL: f32 = 0.5;

/// Chance that people who rose from bondage found a faith, and that outcasts who
/// come to hold land do; and what the first teach of hereditary bondage.
const FREED_FAITH: f64 = 0.5;
const OUTCAST_FAITH: f64 = 0.2;
const FREE_BORN: f32 = 0.05;

/// How much less two people of different faiths, as devout as can be, take to
/// each other.
const ENDOGAMY: f32 = 0.55;

/// How devout a chief must be, and how harsh the tribe, for people of another
/// faith to be leaned on; the monthly chance of it at the most of both; and
/// how harsh it must be for some to be driven out, and the chance of that.
const PERSECUTES: f32 = 0.55;
const PERSECUTES_HARSH: f32 = 0.5;
const PERSECUTION: f32 = 0.08;
const DRIVES_OUT: f32 = 0.75;
const DRIVEN_OUT: f64 = 0.5;
/// Share of their food that those who will not give way are fined, the least
/// that is worth taking, and what they hold against the chief for it.
const FINE_SHARE: f32 = 0.25;
const LEAST_FINE: f32 = 0.5;
const PERSECUTED: f32 = 0.35;

/// How much less readily peoples of one faith attack each other if both are as
/// devout as can be.
const BRETHREN: f32 = 0.35;
/// How devout a tribe must be to make holy war, how many times as readily it
/// goes to war then and as hard it fights, how bad relations with people of
/// another faith must be if they defiled nothing, and the months a desecration
/// is remembered.
const ZEALOUS: f32 = 0.45;
const ZEAL_DRIVE: f64 = 1.35;
const ZEAL_FIGHTS: f32 = 1.1;
const HATED: f32 = -0.4;
const WRATH_LASTS: u32 = 120;
/// Monthly chance that the most devout priest makes peace between peoples of one
/// faith, how far their gods must overlap for it, and how much that warms them.
const MEDIATES: f32 = 0.04;
const SPEAKS_FOR_BOTH: f32 = 0.2;
const TRUCE: f32 = 0.15;

/// How devout a captor must be to spare people of their own faith bondage, and
/// the chance of it.
const SPARES: f32 = 0.4;
const SPARED: f64 = 0.5;
/// How devout someone must be for whom they hold to take on their faith sooner,
/// and to set free those who share it; and how many times sooner they take it on.
const DEVOUT_HOLDER: f32 = 0.5;
const HOUSEHOLD_CONVERTS: f32 = 1.5;
/// How strict about hereditary bondage a tribe can be where they do.
const FREES_BRETHREN: f32 = 0.5;

/// How many adults a priest speaks for when it is settled who leads, in a tribe
/// as devout as can be; how much they care for a hopeful's devotion, from where
/// it counts for them; and how much they mind another faith.
const PRIEST_VOICE: f32 = 4.0;
const BLESSING: f32 = 1.5;
const IMPIOUS: f32 = 0.3;
const HERESY: f32 = 0.9;
/// How much less heads resist a claimant with the blessing of the priests in
/// such a tribe, and how much more they do an unbeliever.
const ENDORSED: f32 = 0.3;
const UNBELIEVER: f32 = 0.3;

/// How many customs every faith has a view of at least, and the chance that a
/// founding one has a view of each other custom too.
pub const MIN_TENETS: usize = 3;
const MORE_TENETS: f32 = 0.25;
/// Chance that a new faith settles the second thing its people quarrelled over
/// too, and that it takes a view of something else or drops one.
const SECOND_QUARREL: f32 = 0.5;
const REVISED: f32 = 0.25;
/// Monthly pull of a faith's tenets on the views of someone as devout as can
/// be, and how many times that with a priest or a monument of that faith.
const TENET_PULL: f32 = 0.01;
const PREACHED: f32 = 1.5;
/// How many times as readily someone changes to a faith that they agree with in
/// everything it teaches, and to one that they disagree with in everything.
const AGREES: f32 = 1.5;
const DISAGREES: f32 = 0.5;

/// How devout a tribe must be to take on a priest, and to keep one; and from
/// where priests come before all others.
const WANTS_PRIEST: f32 = 0.3;
const KEEPS_PRIEST: f32 = 0.2;
pub const DEVOUT: f32 = 0.6;
/// How devout someone must be to become one.
const CALLED: f32 = 0.4;

/// How devout a tribe must be to hold rites, how often it does, in months, and
/// how long one is remembered.
const HOLDS_RITES: f32 = 0.25;
const RITE_EVERY: u32 = 3;
const RITE_LASTS: u32 = 4;
/// Share of everyone's time that goes to rites where people are as devout as
/// can be, and what a priest leaves of that by taking most of it on.
const RITE_TIME: f32 = 0.03;
const PRIEST_SPARES: f32 = 0.5;
/// Share of their store that heads give to a rite in such a tribe, what is left
/// of that without a priest to ask for it, and the months of food for their own
/// people that they never touch.
const GIVES: f32 = 0.03;
const UNASKED: f32 = 0.7;
const HELD_BACK: f32 = 1.0;
/// Share of what is given that is sacrificed. The rest is eaten together.
const SACRIFICED: f32 = 0.5;
/// Prestige per month of food given, for the giver and whoever leads the rite,
/// and the share of their grievance people let go of.
const GIVER_PRESTIGE: f32 = 0.5;
const LEADER_PRESTIGE: f32 = 0.25;
const SOOTHED: f32 = 0.05;

/// Months of work in a monument, and how devout a tribe must be to begin one or
/// look after it without a priest, and to go on with one.
const MONUMENT_WORK: f32 = 36.0;
const RAISES: f32 = 0.35;
const GOES_ON: f32 = 0.25;
/// Share of their free time that the most devout people give to it, and a
/// priest, who leads rites the rest of the time.
const GIVEN_TIME: f32 = 0.4;
const PRIEST_TIME: f32 = 0.75;
/// How much more gets done with a priest to direct the work.
const DIRECTED: f32 = 1.5;
/// Adults for each monument a tribe wants beyond its first.
const ADULTS_EACH: usize = 60;
/// Share of a monument that crumbles each month nobody looks after it, how many
/// times that where people of another faith live, and what is left when they
/// make it theirs.
const CRUMBLE: f32 = 0.002;
const DEFACED: f32 = 3.0;
const REDEDICATED: f32 = 0.5;
/// How many more people can know each other as one where a monument stands, what
/// each one after the best counts for, and the most they all do.
const GATHERS: f32 = 1.0;
const FURTHER: f32 = 0.25;
const MOST: f32 = 1.5;
/// What faith alone adds to how bound together the most devout people are, and
/// the parts of it that need fresh rites, a priest and a monument.
const BONDS: f32 = 0.1;
const BY_RITES: f32 = 0.4;
/// How much more rites do on days a calendar keeps.
const ON_THE_DAY: f32 = 1.25;
const BY_PRIEST: f32 = 0.3;
const BY_MONUMENT: f32 = 0.3;
/// Months of food the most devout would forgo to stay by a monument.
const LOYALTY: f32 = 1.0;
/// Relations lost when holy ground or a monument is taken by people of another
/// faith.
const DESECRATION: f32 = 0.3;

/// What a faith forbids.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taboo {
    BigGame,
    SmallGame,
    Plants,
    /// To touch anything in a sacred grove.
    Grove,
    /// Beer (see `brewing`). Nobody thinks to forbid it before anyone brews it.
    Drink,
}

impl Taboo {
    pub const ALL: [Taboo; 5] = [Taboo::BigGame, Taboo::SmallGame, Taboo::Plants, Taboo::Grove, Taboo::Drink];

    /// The wild food it makes people leave alone.
    pub fn source(self) -> Option<usize> {
        match self {
            Taboo::BigGame => Some(wild::BIG),
            Taboo::SmallGame => Some(wild::SMALL),
            Taboo::Plants => Some(wild::PLANTS),
            Taboo::Grove | Taboo::Drink => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Taboo::BigGame => "big game",
            Taboo::SmallGame => "small game",
            Taboo::Plants => "wild plants",
            Taboo::Grove => "sacred groves",
            Taboo::Drink => "beer",
        }
    }

    /// What a faith with it does, in plain words.
    fn rule(self) -> &'static str {
        match self {
            Taboo::BigGame => "forbids big game",
            Taboo::SmallGame => "forbids small game",
            Taboo::Plants => "forbids wild plants",
            Taboo::Grove => "keeps sacred groves untouched",
            Taboo::Drink => "forbids beer",
        }
    }
}

/// A faith, and where it came from.
#[derive(Clone, Debug, PartialEq)]
pub struct FaithInfo {
    pub id: u32,
    pub taboo: Taboo,
    /// The tribe that first held it, the month it did, and the faith it broke with.
    pub tribe: u32,
    pub founded: u32,
    pub from: Option<u32>,
    /// How it says people should live, for each custom it has a view of. How
    /// devout to be is not one of them.
    pub tenets: Tenets,
    /// When it was written down, if it was (see `letters`).
    pub scripture: Option<u32>,
    /// Which of the old cults it is, where the island has those (see `levant`).
    pub cult: Option<levant::Following>,
    /// The realm beyond the sea whose god it is, by its number (see `missions`).
    pub land: Option<usize>,
    /// It allows no other god beside its own (see `pantheon`).
    pub jealous: bool,
    /// What it became one with, and when; and the faiths that became one with it, each with the people who know it by that name.
    pub merged: Option<(u32, u32)>,
    pub also: Vec<(u32, u32)>,
    /// What it is known to help with, by what people thanked it for of late: rain, health, births and wars.
    pub known: [f32; 4],
    /// What its god is for, where each has a business of its own (see `roles`).
    pub role: Option<roles::Held>,
}

pub type Tenets = [Option<f32>; culture::COUNT];

/// What a faith teaches if it wants little of each custom, something in
/// between, or much.
const TEACHINGS: [[&str; 3]; culture::COUNT] = [
    ["monogamy", "few wives", "polygyny"],
    ["shared work", "loosely divided work", "divided work"],
    ["cautious war", "measured war", "fierce war"],
    ["no mercy to men", "some mercy to men", "mercy to men"],
    ["no mercy to women", "some mercy to women", "mercy to women"],
    ["no mercy to children", "some mercy to children", "mercy to children"],
    ["old ways", "careful invention", "invention"],
    ["lenient justice", "measured justice", "harsh justice"],
    ["large families", "moderate families", "small families"],
    ["plain food", "some rich food", "rich food"],
    ["little care for ancestors", "respect for ancestors", "reverence for ancestors"],
    ["loose taboos", "moderate taboos", "strict taboos"],
    ["little devotion", "some devotion", "deep devotion"],
    ["free-born children", "some children born to bondage", "hereditary bondage"],
    ["equal standing for all free folk", "modest differences of birth", "honour to the blood of the highborn"],
];

/// A view of one custom in plain words.
pub(crate) fn teaching(custom: usize, stance: f32) -> &'static str {
    TEACHINGS[custom][if stance < 1.0 / 3.0 { 0 } else if stance <= 2.0 / 3.0 { 1 } else { 2 }]
}

/// What a faith teaches, in plain words: "monogamy, fierce war, harsh justice".
pub fn describe_tenets(faith: &FaithInfo) -> String {
    let taught: Vec<&str> = tenets(faith).map(|(k, stance)| teaching(k, stance)).collect();
    taught.join(", ")
}

/// The customs a faith has a view of, and what it is.
fn tenets(faith: &FaithInfo) -> impl Iterator<Item = (usize, f32)> + '_ {
    faith.tenets.iter().enumerate().filter_map(|(k, t)| Some((k, (*t)?)))
}

/// A monument on a parcel: whose, how much of it stands, and whether it was
/// ever finished.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Monument {
    pub faith: u32,
    pub progress: f32,
    pub raised: bool,
}

/// What came of all this, over a run.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    /// Monuments finished, taken from others by people of the same faith, and by
    /// people of another; and the months of work put in.
    pub monuments_built: u32,
    pub monuments_captured: u32,
    pub desecrated: u32,
    pub monument_work: f32,
    pub rituals: u32,
    /// Food sacrificed at rites, and eaten there.
    pub offerings: f32,
    pub feast_food: f32,
    /// People who changed faith, within a tribe and through neighbours.
    pub conversions: u32,
    pub spread_abroad: u32,
    /// New faiths of bands that left; of prophets who stayed; and of people who
    /// rose from bondage or came out of the wild.
    pub schisms: u32,
    pub reforms: u32,
    pub liberation_faiths: u32,
    /// People leaned on for their faith, and those of them who gave it up.
    pub persecutions: u32,
    pub forced_conversions: u32,
    /// Quarrels between peoples of one faith that a priest calmed.
    pub truces_brokered: u32,
    pub groves_set: u32,
}

/// A new faith arises in a tribe that lives by `customs`, breaking with another
/// if `from` is given. Its taboo is one that few others have. It teaches what
/// sets its people apart: from most, or from the active tribe if they left it.
pub fn found(world: &mut World, tribe: u32, customs: Customs, from: Option<u32>) -> u32 {
    let old = from.and_then(|f| info(world, f));
    let (old_taboo, old_tenets) = (old.map(|f| f.taboo), old.map(|f| f.tenets));
    let taboo = fresh_taboo(world, old_taboo);
    let tenets = match old_tenets {
        Some(old) => reformed(world, old, customs),
        None => first_tenets(world, customs),
    };
    let mut tenets = tenets;
    nobility::take_a_view(world, &mut tenets, customs[culture::HIERARCHY]);
    add(world, tribe, taboo, from, tenets)
}

fn add(world: &mut World, tribe: u32, taboo: Taboo, from: Option<u32>, tenets: Tenets) -> u32 {
    let id = world.faiths.len() as u32 + 1;
    world.faiths.push(FaithInfo { id, taboo, tribe, founded: world.month, from, tenets, scripture: None, cult: None, land: None, jealous: false, merged: None, also: Vec::new(), known: [0.0; 4], role: None });
    id
}

/// A quarrel over a teaching leaves the branch with the same rites and god.
pub(crate) fn doctrinal_branch(world: &mut World, parent: u32, tenets: Tenets) -> u32 {
    let old = &world.faiths[parent as usize - 1];
    let (taboo, jealous, role, known) = (old.taboo, old.jealous, old.role, old.known);
    let id = add(world, world.tribe.id, taboo, Some(parent), tenets);
    let new = &mut world.faiths[id as usize - 1];
    new.jealous = jealous;
    new.known = known;
    new.role = role.map(|p| roles::Held { office: p.office, thanks: Default::default() });
    if jealous && pantheon::on(world) {
        world.stats.pantheon.jealous += 1;
    }
    id
}

/// One of the taboos that fewest faiths have, other than `old`.
fn fresh_taboo(world: &mut World, old: Option<Taboo>) -> Taboo {
    let held = |t: Taboo| world.faiths.iter().filter(|f| f.taboo == t).count();
    let brewed = brewing::on(world) && world.stats.inventions[Tech::Brewing as usize] > 0;
    let open: Vec<Taboo> = Taboo::ALL.into_iter().filter(|&t| Some(t) != old && (t != Taboo::Drink || brewed)).collect();
    let fewest = open.iter().map(|&t| held(t)).min().unwrap_or(0);
    let open: Vec<Taboo> = open.into_iter().filter(|&t| held(t) == fewest).collect();
    open[maths::pick(&mut world.belief_rng, open.len())]
}

/// The customs a faith can have a view of: any that people hold in this world,
/// but how devout to be.
pub(crate) fn open_customs(world: &World) -> Vec<usize> {
    let held = |k: usize| match k {
        culture::RESTRAINT => world.cfg.restraint,
        culture::RICH_FOOD => world.cfg.nutrition,
        culture::ANCESTORS => world.cfg.ancestors,
        culture::HEREDITARY => world.cfg.bondage,
        culture::HIERARCHY => world.cfg.hierarchy,
        _ => k != culture::FAITH,
    };
    (0..culture::COUNT).filter(|&k| held(k)).collect()
}

/// The customs a faith can have a view of, by how far `customs` are from
/// `others`, the furthest first. Ties are drawn.
fn most_apart(world: &mut World, customs: &Customs, others: &Customs) -> Vec<usize> {
    let open = open_customs(world);
    let mut apart: Vec<(f32, f32, usize)> = open.into_iter().map(|k| ((customs[k] - others[k]).abs(), world.belief_rng.gen_range(0.0..1.0), k)).collect();
    apart.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.total_cmp(&a.1)));
    apart.into_iter().map(|x| x.2).collect()
}

/// What a founding tribe's faith teaches: the most extreme of its customs, and
/// maybe others.
fn first_tenets(world: &mut World, customs: Customs) -> Tenets {
    let mut tenets = [None; culture::COUNT];
    for (i, k) in most_apart(world, &customs, &[0.5; culture::COUNT]).into_iter().enumerate() {
        if i < MIN_TENETS || world.belief_rng.gen_bool(MORE_TENETS as f64) {
            tenets[k] = Some(customs[k]);
        }
    }
    tenets
}

/// What a faith teaches that breaks with one that taught `old`: the same, but
/// for what its people, who want `customs`, disagreed on most with those they
/// left. Now and then it takes a view of something new, or drops one.
fn reformed(world: &mut World, old: Tenets, customs: Customs) -> Tenets {
    let mut tenets = old;
    let left = world.tribe.customs;
    let apart = most_apart(world, &customs, &left);
    let quarrels = 1 + world.belief_rng.gen_bool(SECOND_QUARREL as f64) as usize;
    let (settled, rest) = apart.split_at(quarrels);
    for &k in settled {
        tenets[k] = Some(customs[k]);
    }
    if world.belief_rng.gen_bool(REVISED as f64) {
        let adds = world.belief_rng.gen_bool(0.5);
        let choice: Vec<usize> = rest.iter().copied().filter(|&k| tenets[k].is_none() == adds).collect();
        if !choice.is_empty() && (adds || tenets.iter().flatten().count() > MIN_TENETS) {
            let k = choice[maths::pick(&mut world.belief_rng, choice.len())];
            tenets[k] = adds.then_some(customs[k]);
        }
    }
    tenets
}

/// How far some views are from what a faith teaches, 0 to 1. What weighs more in
/// politics weighs more here, and each teaching counts by how far apart they are
/// on it: people quarrel over what divides them, whatever else they agree on.
fn dissent(views: &Customs, faith: &FaithInfo) -> f32 {
    let (sum, all) = tenets(faith).fold((0.0f32, 0.0f32), |(sum, all), (k, stance)| {
        let apart = (views[k] - stance).abs();
        (sum + culture::WEIGHTS[k] * apart * apart, all + culture::WEIGHTS[k] * apart)
    });
    if all > 0.0 { sum / all } else { 0.0 }
}

/// How someone in the active tribe wants people to live.
pub(crate) fn wants(world: &World, s: &Sim) -> Customs {
    let mut p = culture::preference(s, world.tribe.standing.get(&s.id).copied());
    crate::unfree::hereditary(world, s, &mut p);
    p
}

/// What a prophet teaches who breaks with `old`: their own view of all they
/// disagree with, and what their people hold to most that it was silent on.
fn preached(world: &World, old: &FaithInfo, prophet: SimId, network: &[SimId]) -> Tenets {
    let own = wants(world, world.sim(prophet));
    let people: Vec<Customs> = network.iter().map(|&id| wants(world, world.sim(id))).collect();
    let mut views = own;
    for (k, v) in views.iter_mut().enumerate() {
        *v = people.iter().map(|p| p[k]).sum::<f32>() / network.len().max(1) as f32;
    }
    let apart = |(k, stance): (usize, f32)| (own[k] - stance).abs();
    let worst = tenets(old).map(apart).fold(0.0f32, f32::max);
    let mut taught = old.tenets;
    for (k, _) in tenets(old).filter(|&t| apart(t) >= DISSENT.min(worst)) {
        taught[k] = Some(own[k]);
    }
    let mut unspoken: Vec<usize> = open_customs(world).into_iter().filter(|&k| taught[k].is_none()).collect();
    unspoken.sort_by(|&a, &b| (views[b] - 0.5).abs().total_cmp(&(views[a] - 0.5).abs()).then(a.cmp(&b)));
    let missing = MIN_TENETS.saturating_sub(taught.iter().flatten().count()).max(1);
    for k in unspoken.into_iter().take(missing) {
        taught[k] = Some(views[k]);
    }
    taught
}

pub(crate) fn info(world: &World, faith: u32) -> Option<&FaithInfo> {
    faith.checked_sub(1).and_then(|i| world.faiths.get(i as usize))
}

/// What a faith forbids.
pub fn taboo(world: &World, faith: u32) -> Option<Taboo> {
    info(world, faith).map(|f| f.taboo)
}

/// What a faith does about what it holds sacred, in plain words.
pub(crate) fn rule(world: &World, faith: u32) -> &'static str {
    taboo(world, faith).map_or("forbids nothing", Taboo::rule)
}

/// The wild food that someone's own faith forbids them.
pub fn forbids(world: &World, s: &Sim) -> Option<usize> {
    if pantheon::on(world) {
        return Taboo::ALL.into_iter().filter(|t| t.source().is_some()).find(|&t| pantheon::heed(pantheon::forbidden(world, s, t)) >= 0.5).and_then(Taboo::source);
    }
    if world.cfg.belief { taboo(world, s.faith).and_then(Taboo::source) } else { None }
}

/// How much of a say a parent has in what their children believe.
pub(crate) fn weight(s: &Sim) -> f32 {
    s.norms[culture::FAITH] * (1.0 + s.rank) + 0.05
}

/// The faith a child grows up with: that of their parents, or of the one who is
/// more devout and looked up to if they differ. Founders hold their tribe's.
pub fn inherited(parents: &[&Sim], tribe: u32, rng: &mut ChaCha8Rng) -> u32 {
    let held: Vec<&&Sim> = parents.iter().filter(|p| p.faith != NO_FAITH).collect();
    match held[..] {
        [] => tribe,
        [a, b] if a.faith != b.faith => {
            let (x, y) = (weight(a), weight(b));
            if rng.gen_bool((x / (x + y)) as f64) { a.faith } else { b.faith }
        }
        [a, ..] => a.faith,
    }
}

/// How many living adults of a tribe hold each faith.
fn followings(world: &World, tribe: &Tribe) -> BTreeMap<u32, u32> {
    let mut held: BTreeMap<u32, u32> = Default::default();
    for s in tribe.members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult() && s.faith != NO_FAITH) {
        *held.entry(s.faith).or_default() += 1;
    }
    held
}

/// The faith most living adults of a tribe hold: the oldest, if several.
pub fn tribe_faith(world: &World, tribe: &Tribe) -> u32 {
    followings(world, tribe).into_iter().max_by_key(|&(faith, n)| (n, Reverse(faith))).map_or(NO_FAITH, |x| x.0)
}

/// The faith the active tribe goes by: its old one, until another has clearly
/// more people. Otherwise a tribe split down the middle would change its mind
/// about what is holy every month.
fn prevailing(world: &World) -> u32 {
    if let Some(faith) = crate::heresies::at_the_head(world) {
        return faith;
    }
    let held = followings(world, &world.tribe);
    if let Some(head) = roles::at_the_head(world, &held) {
        return head;
    }
    let count = |faith: u32| held.get(&faith).copied().unwrap_or(0);
    let (old, most) = (world.tribe.faith, tribe_faith(world, &world.tribe));
    let kept = count(old);
    if kept > 0 && count(most) as f32 <= CLEARLY_MORE * kept as f32 { old } else { most }
}

/// The faith the active tribe's rites are held in: its chief's, or failing that
/// what most people hold.
pub(crate) fn ruling_faith(world: &World) -> u32 {
    let chief = world.tribe.chief.map(|c| world.sim(c)).filter(|c| c.alive && c.faith != NO_FAITH);
    chief.map_or(world.tribe.faith, |c| c.faith)
}

/// How strongly someone is drawn to serve their faith, 0 to 1: devout people
/// first, then those who hold with tradition, give freely, and are old.
pub fn calling(s: &Sim) -> f32 {
    let old = (s.age.saturating_sub(ages::ADULT) as f32 / (ages::DECLINE_END - ages::ADULT) as f32).min(1.0);
    0.6 * s.norms[culture::FAITH] + 0.2 * s.t(Trait::Tradition) / 100.0 + 0.1 * s.t(Trait::Generosity) / 100.0 + 0.1 * old
}

/// Whether someone is devout enough to become a priest.
pub fn called(s: &Sim) -> bool {
    s.faith != NO_FAITH && s.norms[culture::FAITH] >= CALLED
}

/// Whether a tribe cares enough for rites to take a priest on, and to keep one.
pub fn wants_priests(tribe: &Tribe) -> bool {
    tribe.customs[culture::FAITH] >= WANTS_PRIEST
}

pub fn keeps_priests(tribe: &Tribe) -> bool {
    tribe.customs[culture::FAITH] >= KEEPS_PRIEST
}

/// A tribe's priest of a faith: of several, the most devout.
pub(crate) fn priest_of(world: &World, tribe: &Tribe, faith: u32) -> Option<SimId> {
    if !world.cfg.specialists {
        return None;
    }
    let serves = |s: &&Sim| specialists::is_priest(s) && s.alive && !s.is_bound(world.month) && s.faith == faith;
    best_called(tribe.members.iter().map(|&id| world.sim(id)).filter(serves))
}

fn best_called<'a>(sims: impl Iterator<Item = &'a Sim>) -> Option<SimId> {
    sims.reduce(|a, b| if calling(b) > calling(a) { b } else { a }).map(|s| s.id)
}

/// Whoever leads the active tribe in a faith: its priest, or where there are no
/// specialists at all, or for rites (`anyone`), the most devout.
fn leader(world: &World, faith: u32, anyone: bool) -> Option<SimId> {
    priest_of(world, &world.tribe, faith).or_else(|| {
        let devout = |s: &&Sim| s.alive && s.is_adult() && !s.is_bound(world.month) && s.faith == faith && called(s);
        best_called(world.tribe.members.iter().map(|&id| world.sim(id)).filter(devout)).filter(|_| anyone || !world.cfg.specialists)
    })
}

/// At the start of the active tribe's month: see what most of its people hold
/// sacred now, let people come round to it, or resent it, and to what their
/// faith teaches.
pub fn tribe_month(world: &mut World) {
    if !world.cfg.belief {
        return;
    }
    let old = world.tribe.faith;
    world.tribe.faith = prevailing(world);
    roles::heads(world, old);
    pantheon::count(world);
    set_grove(world);
    world.tribe.groves = groves(world);
    if !world.cfg.depletion && !world.tribe.groves.is_empty() {
        world.tribe.territory = world.land.wild_capacity(&open_ground(&world.tribe));
    }
    come_round(world);
    teach(world);
    pantheon::tribe_month(world);
}

/// Whether a parcel is sacred to a tribe that keeps its taboos.
pub fn reveres(world: &World, tribe: &Tribe, cell: usize) -> bool {
    tribe.faith != NO_FAITH && world.land.sacred[cell].is_some_and(|f| pantheon::heed(if f == tribe.faith { roles::regard(tribe, f) } else { pantheon::held(tribe, f) }) * tribe.customs[culture::TABOO] >= KEEPS_GROVE)
}

/// The active tribe's own land that it keeps off: never so much that it could
/// not live on the rest.
fn groves(world: &World) -> Vec<usize> {
    let tribe = &world.tribe;
    if tribe.outcast.is_some() {
        return Vec::new();
    }
    let mut groves: Vec<usize> = tribe.cells.iter().copied().filter(|&c| reveres(world, tribe, c) && world.land.plots[c] == 0).collect();
    groves.sort_unstable();
    groves.truncate((tribe.cells.len() / PARCELS_PER_GROVE).max(tribe.cells.len().min(2) / 2));
    groves
}

/// A tribe whose faith wants a sacred grove sets aside its lushest wild parcel,
/// if it has none.
fn set_grove(world: &mut World) {
    let tribe = &world.tribe;
    let wants = taboo(world, tribe.faith) == Some(Taboo::Grove) && tribe.customs[culture::TABOO] >= KEEPS_GROVE;
    if !wants || tribe.outcast.is_some() || tribe.cells.len() < PARCELS_PER_GROVE || tribe.cells.iter().any(|&c| reveres(world, tribe, c)) {
        return;
    }
    let lived_in = |c: usize| tribe.members.iter().any(|&m| world.sim(m).camp == c);
    let land = &world.land;
    let wild = tribe.cells.iter().copied().filter(|&c| land.plots[c] == 0 && land.monument[c].is_none() && !lived_in(c));
    let Some(grove) = wild.max_by(|&a, &b| land.worth(a).total_cmp(&land.worth(b)).then(b.cmp(&a))) else { return };
    let (id, faith) = (tribe.id, tribe.faith);
    world.land.sacred[grove] = Some(faith);
    world.stats.belief.groves_set += 1;
    world.chronicle(ChronicleKind::Tribe, 1, id, format!("The {} set aside a sacred grove", people(id)));
}

/// The parcels of a tribe that it does not hold sacred.
pub fn open_ground(tribe: &Tribe) -> Vec<usize> {
    tribe.cells.iter().copied().filter(|c| !tribe.groves.contains(c)).collect()
}

/// The wild food the active tribe is forbidden, and the share of their work on
/// it that people give up.
pub fn shuns(world: &World) -> Option<(usize, f32)> {
    if !world.cfg.belief {
        return None;
    }
    let strictness = FORGONE * world.tribe.customs[culture::TABOO];
    if pantheon::on(world) {
        // What most of their devotion forbids.
        let kept = |t: Taboo| pantheon::heed(pantheon::forbidden_to(world, &world.tribe, t));
        let most = Taboo::ALL.into_iter().filter_map(|t| Some((t.source()?, strictness * kept(t))));
        return most.reduce(|a, b| if b.1 > a.1 { b } else { a }).filter(|x| x.1 > 0.0);
    }
    taboo(world, world.tribe.faith).and_then(Taboo::source).filter(|_| strictness > 0.0).map(|k| (k, strictness))
}

/// How strictly someone in the active tribe keeps off beer, 0 to 1.
pub(crate) fn dry(world: &World, s: &Sim) -> f32 {
    if !world.cfg.belief || !brewing::on(world) {
        return 0.0;
    }
    let forbids = pantheon::heed(pantheon::forbidden(world, s, Taboo::Drink));
    if forbids > 0.0 { forbids * (KEEPS_DRY + (1.0 - KEEPS_DRY) * world.tribe.customs[culture::TABOO]) } else { 0.0 }
}

/// How far someone holds with a faith that teaches people to be mild with each other, 0 to 1.
pub(crate) fn mildness(world: &World, s: &Sim) -> f32 {
    if !world.cfg.belief {
        return 0.0;
    }
    let teaches = |(god, w): (u32, f32)| info(world, god).and_then(|f| f.tenets[culture::HARSHNESS]).map(|stance| (1.0 - stance) * s.norms[culture::FAITH] * w);
    pantheon::gods(s).filter_map(teaches).fold(0.0f32, |all, x| all + x).clamp(0.0, 1.0)
}

/// How strictly a tribe whose faith forbids beer goes by it.
pub(crate) fn sober(world: &World, tribe: &Tribe) -> f32 {
    let forbids = if world.cfg.belief { pantheon::heed(pantheon::forbidden_to(world, tribe, Taboo::Drink)) } else { 0.0 };
    if forbids > 0.0 { forbids * tribe.customs[culture::TABOO] } else { 0.0 }
}

/// How easily someone changes faith: 1 for someone who holds with nothing, and
/// less the more they keep to tradition and care for the faith they have.
pub(crate) fn pliant(s: &Sim) -> f32 {
    (1.0 - s.t(Trait::Tradition) / 200.0) * (1.0 - 0.5 * s.norms[culture::FAITH])
}

/// How many times as readily someone changes to a faith for what it teaches:
/// more if they see things its way already, and less if they do not.
pub(crate) fn resonance(world: &World, s: &Sim, faith: u32) -> f32 {
    let Some(faith) = info(world, faith) else { return 1.0 };
    let (sum, n) = tenets(faith).fold((0.0f32, 0), |(sum, n), (k, stance)| (sum + (s.norms[k] - stance).abs(), n + 1));
    if n == 0 { 1.0 } else { AGREES + (DISAGREES - AGREES) * sum / n as f32 }
}

/// How many times as readily someone listens to others than those around them:
/// less if their patron, or whoever they are married to, holds their faith.
pub(crate) fn company(world: &World, s: &Sim) -> f32 {
    let shared = |p: SimId| world.sim(p).alive && pantheon::share(world.sim(p), s.faith) >= 0.5;
    if s.patron.into_iter().chain(marriage::spouses(s)).any(shared) { IN_COMPANY } else { 1.0 }
}

/// Adults of the active tribe come to see things the way their own faith
/// teaches: the devout most, and sooner where it has a priest or a monument.
fn teach(world: &mut World) {
    let tribe = &world.tribe;
    let monument = |faith: u32| tribe.cells.iter().filter_map(|&c| world.land.monument[c]).any(|m| m.raised && m.faith == faith);
    let held: BTreeSet<u32> = if pantheon::on(world) { pantheon::of_people(tribe).map(|g| g.0).collect() } else { followings(world, tribe).into_keys().collect() };
    let taught: BTreeMap<u32, (Tenets, f32)> = held
        .into_iter()
        .filter_map(|faith| {
            let preached = monument(faith) || priest_of(world, tribe, faith).is_some();
            Some((faith, (info(world, faith)?.tenets, TENET_PULL * letters::read_out(world, faith) * if preached { PREACHED } else { 1.0 })))
        })
        .collect();
    for id in world.tribe.members.clone() {
        let s = world.sim_mut(id);
        if !s.alive || !s.is_adult() {
            continue;
        }
        // Each god has a pull for its share of their devotion.
        let (devotion, others) = (s.norms[culture::FAITH], s.others);
        for (god, share) in pantheon::gods_of(s.faith, others) {
            let Some((tenets, pull)) = taught.get(&god) else { continue };
            let pull = pull * devotion * share;
            for (view, stance) in s.norms.iter_mut().zip(tenets) {
                if let Some(stance) = stance {
                    *view += pull * (stance - *view);
                }
            }
        }
    }
}

/// People of the active tribe come round to the faith of their patron, of
/// whoever rules, or of a priest who preaches another. Those who do not hold it
/// against the ruler. Priests never change, and children go with their parents.
fn come_round(world: &mut World) {
    let ruling = ruling_faith(world);
    if ruling == NO_FAITH {
        return;
    }
    let priest = priest_of(world, &world.tribe, ruling);
    let fresh = rite_fresh(world, ruling);
    let zeal = if !fresh { 1.0 } else if priest.is_some() { PRIEST_CONVERTS } else { RITE_CONVERTS };
    let devotion = world.tribe.customs[culture::FAITH];
    let preacher = world
        .tribe
        .members
        .iter()
        .map(|&id| world.sim(id))
        .find(|s| specialists::is_priest(s) && s.alive && s.faith != ruling && !missions::preaches(world, s.id) && !crate::heresies::preaches(world, s.id))
        .map(|s| (s.faith, PREACH * calling(s)));
    // Whom people answer to who hold the same faith, and which.
    let congregations: BTreeSet<(SimId, u32)> = {
        let grown = world.tribe.members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult() && s.faith != ruling);
        grown.filter_map(|s| Some((s.patron?, s.faith))).collect()
    };
    for id in world.tribe.members.clone() {
        let s = world.sim(id);
        if !s.alive {
            continue;
        }
        if !s.is_adult() {
            let raised_in: Vec<u32> = [s.mother, s.father].into_iter().flatten().map(|p| world.sim(p)).filter(|p| p.alive).map(|p| p.faith).collect();
            // What a parent believed who has died isn't forgotten.
            let late = |p: &Sim| !p.alive && pantheon::on(world) && pantheon::now(world, p.faith) == s.faith;
            let kept = [s.mother, s.father].into_iter().flatten().any(|p| late(world.sim(p)));
            if !raised_in.is_empty() && !raised_in.contains(&s.faith) && !kept {
                let parents: Vec<&Sim> = [s.mother, s.father].into_iter().flatten().map(|p| world.sim(p)).filter(|p| p.alive).collect();
                let others = pantheon::passed_on(world, &parents, raised_in[0], weight);
                let s = world.sim_mut(id);
                (s.faith, s.others) = (raised_in[0], others);
            }
            continue;
        }
        let patron = s.patron.map(|p| world.sim(p)).filter(|p| p.alive).map(|p| {
            let owned = s.bond.is_some() && p.norms[culture::FAITH] >= DEVOUT_HOLDER;
            (p.faith, CONVERT * (0.5 + 0.5 * p.norms[culture::FAITH]) * if owned { HOUSEHOLD_CONVERTS } else { 1.0 } * pantheon::kept_to(world, s), Cause::Patron)
        });
        let company = company(world, s);
        let ruler = Some((ruling, CONVERT * (0.5 + 0.5 * devotion) * zeal * company, Cause::Patron));
        let preacher = preacher.map(|(faith, chance)| (faith, chance * company, Cause::Priest));
        if !specialists::is_priest(s) && world.tribe.chief != Some(id) {
            for (faith, chance, cause) in [patron, ruler, preacher].into_iter().flatten() {
                let s = world.sim(id);
                if faith == NO_FAITH || faith == s.faith {
                    continue;
                }
                let chance = (chance * pliant(s) * letters::held_fast(world, s) * resonance(world, s, faith) * roles::room(world, &world.tribe, s, faith)).clamp(0.0, 1.0) as f64;
                if world.belief_rng.gen_bool(chance) {
                    world.stats.belief.conversions += pantheon::turn(world, id, faith, cause) as u32;
                    break;
                }
            }
        }
        let s = world.sim(id);
        if s.faith != ruling {
            let leads = congregations.contains(&(id, s.faith));
            let resents = pantheon::resents(world, s, ruling, world.tribe.chief.map(|c| world.sim(c)));
            let friction = FRICTION * s.norms[culture::FAITH] * if leads { CONGREGATION } else { 1.0 } * resents;
            world.sim_mut(id).grievance += friction;
        }
    }
}

/// Devout people whom their tribe's faith no longer speaks for, and who are ill
/// content or live among people who hold loosely together, may break with it and
/// preach their own. Only priests and those with people of their own are heard.
pub fn reform_stage(world: &mut World) {
    if !world.cfg.belief || world.tribe.outcast.is_some() {
        return;
    }
    let settled = |f: &&FaithInfo| f.from.is_none() || world.month >= f.founded + SETTLED_FAITH;
    let Some(old) = info(world, world.tribe.faith).filter(settled).cloned() else { return };
    let mut people: BTreeMap<SimId, u32> = Default::default();
    for s in world.tribe.members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult() && !s.is_bound(world.month)) {
        if let Some(p) = s.patron {
            *people.entry(p).or_default() += 1;
        }
    }
    // After a disaster people ask what they did wrong.
    let shaken = disasters::shaken(world);
    let loose = world.tribe.cohesion < LOOSE || shaken.is_some();
    let prophets: Vec<(SimId, f32)> = world
        .tribe
        .members
        .iter()
        .map(|&id| world.sim(id))
        .filter(|s| s.alive && s.is_adult() && !s.is_bound(world.month) && s.faith == old.id)
        .filter(|s| !crate::living::is(world, s.id))
        .filter(|s| specialists::is_priest(s) || people.get(&s.id).is_some_and(|&n| n >= HEARERS))
        .filter(|s| s.norms[culture::FAITH] >= PROPHET && (loose || s.grievance >= PROPHET_GRIEVANCE))
        .map(|s| (s.id, s.norms[culture::FAITH], dissent(&wants(world, s), &old)))
        .filter(|&(.., dissent)| dissent >= DISSENT)
        // Whoever has other gods to turn to has less of a reason to change this one.
        .map(|(id, devotion, dissent)| (id, REFORM * devotion * dissent * shaken.unwrap_or(1.0) * pantheon::share(world.sim(id), old.id)))
        .collect();
    for (prophet, chance) in prophets {
        if world.belief_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            world.stats.disasters.prophets += shaken.is_some() as u32;
            match kindred(world, prophet, &old) {
                Some(faith) => join(world, prophet, &old, faith),
                None => preach(world, prophet, &old),
            }
            return;
        }
    }
}

/// Where others broke with the `old` faith before, a prophet may find that they speak for them already: the likelier the
/// more of their quarrel with it is settled there, and the more they agree with the rest.
fn kindred(world: &mut World, prophet: SimId, old: &FaithInfo) -> Option<u32> {
    if !pantheon::on(world) {
        return None;
    }
    let s = world.sim(prophet);
    let views = wants(world, s);
    let quarrel = dissent(&views, old);
    let suits = |f: &FaithInfo| resonance(world, s, f.id) * (1.0 - dissent(&views, f) / quarrel.max(1e-6));
    let others = pantheon::of_people(&world.tribe).filter(|&(god, _)| pantheon::broke_with(world, god, old.id)).filter_map(|(god, _)| info(world, god));
    // Or that one of their other gods does.
    let others = others.chain(roles::others_of(world, old.id).into_iter().filter_map(|god| info(world, god)));
    let (faith, chance) = others.map(|f| (f.id, suits(f))).reduce(|a, b| if b.1 > a.1 { b } else { a })?;
    world.pantheon_rng.gen_bool(chance.clamp(0.0, 1.0) as f64).then_some(faith)
}

/// `prophet` leaves the `old` faith for one that broke with it before, with those who are willing to go along.
fn join(world: &mut World, prophet: SimId, old: &FaithInfo, faith: u32) {
    let (hearers, _) = hearers(world, prophet, old);
    let gone = lead(world, prophet, hearers, faith);
    world.stats.pantheon.joined += 1;
    let tribe = world.tribe.id;
    let tail = match gone {
        0 => String::new(),
        1 => ", and one other went along".to_string(),
        n => format!(", and {n} others went along"),
    };
    let text = format!("{} had enough of the faith of the {}, and found what they were looking for in {}{tail}", person(prophet), people(tribe), pantheon::told(world, faith));
    world.chronicle(ChronicleKind::Tribe, 1, tribe, text);
}

/// Those of a prophet's people and family in the active tribe who might go along with them, each with how much they are
/// drawn to; and the prophet with all who answer to them.
fn hearers(world: &World, prophet: SimId, old: &FaithInfo) -> (Vec<(SimId, f32)>, Vec<SimId>) {
    let able = |id: SimId| {
        let s = world.sim(id);
        id != prophet && !crate::living::is(world, id) && s.alive && s.is_adult() && s.faith == old.id && !specialists::is_priest(s) && world.tribe.chief != Some(id)
    };
    let mut hearers: Vec<(SimId, f32)> = Vec::new();
    let mut network = vec![prophet];
    for &id in world.tribe.members.iter().filter(|&&id| able(id)) {
        let s = world.sim(id);
        let kin = social::close_kin(s, world.sim(prophet)).then(|| social::kin_bias(s));
        let follows = social::patrons_of(world, id).any(|p| p == prophet).then(|| s.t(Trait::Loyalty) / 100.0);
        network.extend(follows.map(|_| id));
        if let Some(drawn) = kin.into_iter().chain(follows).reduce(f32::max) {
            hearers.push((id, drawn));
        }
    }
    (hearers, network)
}

/// `prophet` takes up the faith `new`, and so do those of `hearers` who are willing. Returns how many are.
fn lead(world: &mut World, prophet: SimId, hearers: Vec<(SimId, f32)>, new: u32) -> u32 {
    let mut gone = 0;
    pantheon::follow(world, prophet, new);
    for (id, drawn) in hearers {
        let chance = (GOES_ALONG + GOES_ALONG_LOYAL * drawn) * resonance(world, world.sim(id), new) * roles::dares(world, world.sim(id), new);
        if world.belief_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            pantheon::follow(world, id, new);
            gone += 1;
        }
    }
    // They answer to nobody of the faith they left.
    if world.sim(prophet).patron.is_some_and(|p| world.sim(p).faith != new) {
        social::change_patron(world, prophet, None);
    }
    gone
}

/// `prophet` founds a faith of their own, and those of their people and family
/// in the active tribe who are willing take it up at once.
fn preach(world: &mut World, prophet: SimId, old: &FaithInfo) {
    let (hearers, network) = hearers(world, prophet, old);
    let mut taught = preached(world, old, prophet, &network);
    nobility::take_a_view(world, &mut taught, world.sim(prophet).norms[culture::HIERARCHY]);
    let taboo = if world.belief_rng.gen_bool(KEEPS_TABOO) { old.taboo } else { fresh_taboo(world, Some(old.taboo)) };
    let tribe = world.tribe.id;
    let new = add(world, tribe, taboo, Some(old.id), taught);
    let (tongue, customs) = (world.tribe.language.family, world.tribe.customs);
    levant::take_cult(world, new, tongue, &customs, None, Some(prophet));
    pantheon::begins(world, new, Origin::Prophet, tribe);
    lead(world, prophet, hearers, new);
    pantheon::broke(world, new);
    world.stats.belief.reforms += 1;
    let over = letters::schism(world, prophet, old.id, new);
    let text = format!("{} broke with the faith of the {}{over} and began preaching a new way{}{}{}", person(prophet), people(tribe), levant::named(world, new), nobility::teaching(world, new), pantheon::claims(world, new));
    world.chronicle(ChronicleKind::Tribe, 3, tribe, text);
}

/// Tribe `t` has just come to hold land of its own, led by `founder`: people who
/// rose from bondage (`freed`), or outcasts. They may found a faith on what they
/// went through, and all take it up.
pub fn liberation_faith(world: &mut World, t: usize, founder: SimId, freed: bool) {
    if !world.cfg.belief || !world.belief_rng.gen_bool(if freed { FREED_FAITH } else { OUTCAST_FAITH }) {
        return;
    }
    let (id, customs) = (world.tribes[t].id, world.tribes[t].customs);
    let from = Some(tribe_faith(world, &world.tribes[t])).filter(|&f| f != NO_FAITH);
    let old = from.and_then(|f| taboo(world, f));
    let mut taught = first_tenets(world, customs);
    if freed {
        taught[culture::HEREDITARY] = Some(FREE_BORN);
        if world.cfg.hierarchy {
            taught[culture::HIERARCHY] = Some(nobility::FREED);
        }
    } else {
        nobility::take_a_view(world, &mut taught, customs[culture::HIERARCHY]);
    }
    let taboo = fresh_taboo(world, old);
    let new = add(world, id, taboo, from, taught);
    let tongue = world.tribes[t].language.family;
    levant::take_cult(world, new, tongue, &customs, None, Some(founder));
    pantheon::begins(world, new, if freed { Origin::Freed } else { Origin::Outcast }, id);
    for m in world.tribes[t].members.clone() {
        if !crate::living::is(world, m) { pantheon::follow(world, m, new); }
    }
    world.tribes[t].faith = new;
    pantheon::broke(world, new);
    world.tribes[t].gods = pantheon::gods_among(world, &world.tribes[t].members);
    world.stats.belief.liberation_faiths += 1;
    let teaches = if freed { "that nobody is born a slave" } else { "of their years in the wild" };
    let cult = levant::named(world, new);
    let comma = if cult.is_empty() { "" } else { "," };
    let text = format!("{} gave the {} a faith of their own{cult}{comma} which tells {teaches}{}{}", person(founder), people(id), nobility::teaching(world, new).replace(", which", " and"), pantheon::claims(world, new));
    world.chronicle(ChronicleKind::Tribe, 2, id, text);
}

/// Whether two people would still marry for all that they believe. People of one
/// faith always would; others less, the more devout they are.
pub fn would_wed(world: &mut World, a: SimId, b: SimId) -> bool {
    let (x, y) = (world.sim(a), world.sim(b));
    let apart = pantheon::estranged(world, x, y);
    if !world.cfg.belief || apart == 0.0 {
        return true;
    }
    let devotion = (x.norms[culture::FAITH] + y.norms[culture::FAITH]) / 2.0;
    world.belief_rng.gen_bool((1.0 - ENDOGAMY * devotion * apart).clamp(0.0, 1.0) as f64)
}

/// The active tribe's chief, if they are devout and their people harsh enough to
/// lean on those of other faiths, with the chief's faith and how devout they are.
pub(crate) fn persecutor(world: &World) -> Option<(SimId, u32, f32)> {
    let chief = world.sim(world.tribe.chief?);
    if !world.cfg.belief || !chief.alive || !harsh_and_devout(&world.tribe, chief) { return None; }
    if crate::living::is(world, chief.id) && world.living.as_ref()?.persecute != Some(world.tribe.id) { return None; }
    Some((chief.id, chief.faith, chief.norms[culture::FAITH]))
}

fn harsh_and_devout(tribe: &Tribe, chief: &Sim) -> bool {
    tribe.outcast.is_none() && tribe.customs[culture::HARSHNESS] >= PERSECUTES_HARSH && chief.faith != NO_FAITH && chief.norms[culture::FAITH] >= PERSECUTES
}

fn astray(world: &World, ruler: SimId, faith: u32, s: &Sim) -> bool {
    s.alive && s.is_adult() && s.id != ruler && !s.is_bound(world.month) && s.faith != faith && s.faith != NO_FAITH && !marriage::married(s, ruler) && !missions::preaches(world, s.id) && !crate::heresies::preaches(world, s.id) && pantheon::minds(world, world.sim(ruler), s) > 0.0
}

pub(crate) fn can_persecute(world: &World, tribe: &Tribe, chief: &Sim) -> Result<(), &'static str> {
    if !harsh_and_devout(tribe, chief) { return Err("you must be devout and your people harsh"); }
    if !tribe.members.iter().any(|&m| astray(world, chief.id, chief.faith, world.sim(m))) {
        return Err("there is nobody of another faith you can press");
    }
    Ok(())
}

/// A devout chief of a harsh people leans on someone who holds another faith. They
/// give it up, or they pay for it and hold it against the chief; and where custom
/// is harshest, some are driven out. Priests who came over the sea to preach are dealt with by what he said to them (see `missions`).
pub fn persecution_stage(world: &mut World) {
    if crate::heresies::on(world) {
        crate::heresies::before_persecution(world);
    }
    let harshness = world.tribe.customs[culture::HARSHNESS];
    let Some((ruler, faith, devotion)) = persecutor(world) else { return };
    let minority: Vec<SimId> = world.tribe.members.iter().map(|&id| world.sim(id)).filter(|s| astray(world, ruler, faith, s)).map(|s| s.id).collect();
    if minority.is_empty() || !world.belief_rng.gen_bool((PERSECUTION * devotion * harshness).clamp(0.0, 1.0) as f64) {
        return;
    }
    let id = minority[maths::pick(&mut world.belief_rng, minority.len())];
    if pantheon::lets_be(world, ruler, id) {
        return;
    }
    world.stats.belief.persecutions += 1;
    pantheon::leaned_on(world, ruler, id);
    let s = world.sim(id);
    // Priests never change.
    let gives_way = if specialists::is_priest(s) { 0.0 } else { (1.0 - s.norms[culture::FAITH]) * (1.0 - s.t(Trait::Tradition) / 200.0) };
    if world.belief_rng.gen_bool(gives_way.clamp(0.0, 1.0) as f64) {
        // One of many gods may only take the ruler's up beside their own.
        world.stats.belief.forced_conversions += pantheon::turn(world, id, faith, Cause::Force) as u32;
        return;
    }
    world.sim_mut(id).grievance += PERSECUTED;
    let tribe = world.tribe.id;
    if harshness >= DRIVES_OUT && world.belief_rng.gen_bool(DRIVEN_OUT) && !world.exiles.iter().any(|x| x.0 == id) {
        world.exiles.push((id, tribe));
        let text = format!("{} drove {} out of the {} for keeping another faith", person(ruler), person(id), people(tribe));
        world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
        return;
    }
    let s = world.sim_mut(id);
    let fine = FINE_SHARE * (s.store + s.grain).max(0.0);
    if fine >= LEAST_FINE {
        s.store *= 1.0 - FINE_SHARE;
        s.grain *= 1.0 - FINE_SHARE;
        crate::household::put(world, ruler, fine);
    } else {
        let until = world.month + 1 + crime::BEATEN_MONTHS;
        world.sim_mut(id).beaten_until = until;
    }
}

/// Once a month between tribes: the devout win over someone in a neighbouring
/// tribe that is not hostile, now and then. Priests are better at it.
pub fn spread_abroad(world: &mut World) {
    if !world.cfg.belief {
        return;
    }
    for a in 0..world.tribes.len() {
        let tribe = &world.tribes[a];
        let (my_id, faith, devotion) = (tribe.id, tribe.faith, tribe.customs[culture::FAITH]);
        let priest = priest_of(world, tribe, faith).is_some();
        if faith == NO_FAITH || tribe.outcast.is_some() || (devotion < PREACHES && !priest) {
            continue;
        }
        let rate = ABROAD_RATE * devotion.max(PREACHES) * if priest { PRIEST_ABROAD } else { 1.0 };
        for their_id in world.neighbouring_tribes(&world.tribes[a].cells, my_id) {
            let relation = world.relation(my_id, their_id);
            let Some(b) = world.tribe_index(their_id).filter(|_| relation >= HOSTILE) else { continue };
            if !world.belief_rng.gen_bool(rate.clamp(0.0, 1.0) as f64) {
                continue;
            }
            let hears = |s: &&Sim| s.alive && s.is_adult() && !s.is_bound(world.month) && s.faith != faith && !specialists::is_priest(s);
            let listeners: Vec<SimId> = world.tribes[b].members.iter().map(|&id| world.sim(id)).filter(hears).map(|s| s.id).collect();
            if listeners.is_empty() {
                continue;
            }
            let listener = listeners[maths::pick(&mut world.belief_rng, listeners.len())];
            let s = world.sim(listener);
            let moved = pliant(s) * letters::held_fast(world, s) * resonance(world, s, faith) * company(world, s) * (0.5 + 0.5 * relation.max(0.0)) * roles::room(world, &world.tribes[b], s, faith);
            if world.belief_rng.gen_bool(moved.clamp(0.0, 1.0) as f64) {
                world.stats.belief.spread_abroad += pantheon::turn(world, listener, faith, Cause::Neighbours) as u32;
            }
        }
    }
}

/// A band leaves the active tribe as `tribe`. If they part over what is holy,
/// and rarely otherwise, it breaks with the old faith and founds its own.
pub fn part_ways(world: &mut World, tribe: &mut Tribe) {
    (tribe.pantheon, tribe.calendar) = (world.tribe.pantheon.clone(), world.tribe.calendar.clone());
    if !world.cfg.belief {
        return;
    }
    let old = tribe_faith(world, tribe);
    tribe.faith = old;
    if old == NO_FAITH || world.tribe.outcast.is_some() {
        return;
    }
    let (theirs, left) = (tribe.customs, world.tribe.customs);
    let apart = |k: usize| (theirs[k] - left[k]).abs();
    let over_faith = apart(culture::FAITH).max(apart(culture::TABOO)) >= SCHISM_GAP;
    let over_tenets = info(world, old).is_some_and(|f| dissent(&theirs, f) >= TENET_GAP);
    let chance = if over_faith {
        SCHISM
    } else if over_tenets {
        TENET_SCHISM
    } else {
        VISION * tribe.customs[culture::FAITH]
    };
    if !world.belief_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
        return;
    }
    let new = found(world, tribe.id, tribe.customs, Some(old));
    levant::take_cult(world, new, tribe.language.family, &tribe.customs, None, None);
    pantheon::begins(world, new, Origin::Band, world.tribe.id);
    for &m in &tribe.members {
        if world.sim(m).faith == old && !crate::living::is(world, m) {
            pantheon::follow(world, m, new);
        }
    }
    tribe.faith = new;
    pantheon::broke(world, new);
    world.stats.belief.schisms += 1;
    let (parent, rule) = (world.tribe.id, taboo(world, new).map_or("", Taboo::rule));
    // What they quarrelled over most is always among what they teach.
    let quarrel = info(world, new).and_then(|f| tenets(f).max_by(|a, b| apart(a.0).total_cmp(&apart(b.0))));
    let teaches = quarrel.map_or("", |(k, stance)| teaching(k, stance));
    let cult = levant::named(world, new);
    let comma = if cult.is_empty() { "" } else { "," };
    let text = format!("Those who left the {} broke with its faith for one of their own{cult}{comma} which teaches {teaches} and {rule}{}", people(parent), pantheon::claims(world, new));
    world.chronicle(ChronicleKind::Tribe, 2, parent, text);
}

/// Whether the active tribe holds rites of its faith.
pub fn holds_rites(world: &World) -> bool {
    rites(world).is_some()
}

/// The faith the active tribe holds its rites in and whoever leads them, if it
/// is devout enough to hold any.
fn rites(world: &World) -> Option<(u32, SimId)> {
    if !world.cfg.belief || world.tribe.customs[culture::FAITH] < HOLDS_RITES {
        return None;
    }
    let faith = Some(ruling_faith(world)).filter(|&f| f != NO_FAITH)?;
    Some((faith, leader(world, faith, true)?))
}

/// Whether the active tribe's last rite is fresh in mind, and was in this faith:
/// a rite does nothing for any other.
fn rite_fresh(world: &World, faith: u32) -> bool {
    world.month < world.tribe.rite_until && world.tribe.rite_faith == faith
}

/// Share of their time the active tribe's people have left after rites: all of
/// it if they hold none, and more if a priest takes most of it on.
pub fn after_rites(world: &World) -> f32 {
    let Some((_, officiant)) = rites(world) else { return 1.0 };
    let eased = if specialists::is_priest(world.sim(officiant)) { PRIEST_SPARES } else { 1.0 };
    1.0 - RITE_TIME * world.tribe.customs[culture::FAITH] * eased
}

/// Every few months a devout tribe holds a rite. Heads of households or networks give from
/// their stores what they can spare; part is sacrificed and the rest eaten
/// together, by the hungry first. A people that knows several gods holds a feast for each in its month
/// instead (see `calendar`). `leader` is the position of whoever keeps the
/// store each of `members` eats from, and `alloc` what each has to eat so far.
pub fn hold_rite(world: &mut World, members: &[SimId], needs: &[f32], leader_of: &[usize], alloc: &mut [f32]) {
    let yearly = roles::on(world) && calendar::on(world, ruling_faith(world));
    if !yearly && !world.month.is_multiple_of(RITE_EVERY) {
        return;
    }
    let Some((faith, officiant)) = rites(world) else { return };
    let feast = if yearly { calendar::due(world, officiant) } else { None };
    if yearly && feast.is_none() {
        return;
    }
    let god = feast.map(|f| f.god).or_else(|| pantheon::honoured(world, faith));
    let (faith, officiant) = god.and_then(|f| Some((f, leader(world, f, true).or(yearly.then_some(officiant))?))).unwrap_or((faith, officiant));
    let size = feast.map_or(1.0, |f| f.size);
    let share = GIVES * world.tribe.customs[culture::FAITH] * if specialists::is_priest(world.sim(officiant)) { 1.0 } else { UNASKED } * size;
    let mut own_need = vec![0.0f32; members.len()];
    for (&l, need) in leader_of.iter().zip(needs) {
        own_need[l] += need;
    }
    // A retainer may serve someone whose spouse keeps the food.
    let mut bills = vec![0.0f32; members.len()];
    if world.cfg.household_stores {
        // They come in no particular order.
        let place: std::collections::BTreeMap<SimId, usize> = members.iter().enumerate().map(|(i, &id)| (id, i)).collect();
        for &id in members {
            if let Some(&i) = world.sim(id).retainer_of.and_then(|employer| place.get(&employer)) {
                bills[leader_of[i]] += specialists::wage(world, id);
            }
        }
    }
    let mut given = 0.0f32;
    for (i, &id) in members.iter().enumerate() {
        let s = world.sim(id);
        let part = feast.map_or_else(|| roles::part(world, s, faith), |f| calendar::part(world, s, &f) * calendar::lavish(world, s, &f));
        if leader_of[i] != i || !s.alive || !s.is_adult() || part == 0.0 {
            continue;
        }
        let wages = if world.cfg.household_stores { bills[i] } else { specialists::wage_bill(world, id) };
        let spare = s.store - HELD_BACK * own_need[i] - wages;
        let gift = (share * part * s.store).min(spare).max(0.0);
        let s = world.sim_mut(id);
        s.store -= gift;
        s.prestige += GIVER_PRESTIGE * gift;
        given += gift;
    }
    // Beasts from the herds, whose meat is eaten by all (see `sacrifice`).
    let meat = crate::sacrifice::at_rite(world, members, leader_of, faith, size);
    if given <= 0.0 && meat <= 0.0 {
        if let Some(f) = feast {
            calendar::missed(world, &f);
        }
        return;
    }
    if let Some(f) = feast {
        calendar::held(world, &f, given + meat);
    }
    let feast = (1.0 - SACRIFICED) * given + meat;
    let missing: Vec<f32> = needs.iter().zip(alloc.iter()).map(|(need, has)| (need - has).max(0.0)).collect();
    let (short, all) = (missing.iter().sum::<f32>(), needs.iter().sum::<f32>().max(1e-6));
    let to_hungry = feast.min(short);
    for (i, alloc) in alloc.iter_mut().enumerate() {
        *alloc += to_hungry * missing[i] / short.max(1e-6) + (feast - to_hungry) * needs[i] / all;
    }
    world.sim_mut(officiant).prestige += LEADER_PRESTIGE * given;
    for &id in members {
        let part = roles::part(world, world.sim(id), faith);
        if part > 0.0 {
            world.sim_mut(id).grievance *= 1.0 - SOOTHED * part * size;
        }
    }
    (world.tribe.rite_until, world.tribe.rite_faith) = (world.month + RITE_LASTS, faith);
    let tally = &mut world.stats.belief;
    tally.rituals += 1;
    tally.offerings += SACRIFICED * given;
    tally.feast_food += feast;
}

/// Where the active tribe's people work on a monument this month.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    pub cell: usize,
    pub faith: u32,
    /// How much a month of work there gets done.
    pace: f32,
}

/// The monument the active tribe builds or mends, if it is devout enough and
/// has someone to lead the work: one of its own that is not whole, one that
/// others left there, or a new one where most people live.
pub fn site(world: &World) -> Option<Site> {
    let tribe = &world.tribe;
    let (faith, devotion) = (roles::builds_for(world, tribe.faith), tribe.customs[culture::FAITH]);
    if !world.cfg.belief || faith == NO_FAITH || devotion < GOES_ON || tribe.outcast.is_some() {
        return None;
    }
    let lead = leader(world, faith, false)?;
    let pace = if specialists::is_priest(world.sim(lead)) { DIRECTED } else { 1.0 };
    let near = |c: &usize| camp::near_parcel(world, lead, *c);
    let standing = |c: usize| world.land.monument[c];
    let begun = tribe.cells.iter().copied().filter(near).filter_map(|c| Some((c, standing(c)?)));
    let ours = begun.clone().filter(|(_, m)| m.faith == faith && m.progress < 1.0);
    let ours = ours.max_by(|a, b| a.1.progress.total_cmp(&b.1.progress).then(b.0.cmp(&a.0))).map(|x| x.0);
    let cell = ours.or_else(|| {
        if devotion < RAISES {
            return None;
        }
        // A god of their own, if not the first, keeps what was built for it.
        if let Some((c, _)) = begun.clone().find(|(_, m)| m.faith != faith && !pantheon::theirs(tribe, m.faith)) {
            return Some(c);
        }
        let adults = tribe.members.iter().filter(|&&m| world.sim(m).alive && world.sim(m).is_adult()).count();
        let have = tribe.cells.iter().filter(|&&c| standing(c).is_some_and(|m| (m.faith == faith || roles::on(world) && roles::honours(tribe, m.faith)) && m.raised)).count();
        if have > adults / ADULTS_EACH {
            return None;
        }
        let home = world.sim(lead).camp;
        let home = if home == NO_CAMP { tribe.cells.iter().copied().find(|c| !tribe.groves.contains(c)) } else { Some(home) };
        home.filter(|&c| tribe.cells.contains(&c) && standing(c).is_none())
    })?;
    Some(Site { cell, faith, pace })
}

/// Someone gives part of their free time to a monument, or if they are the
/// priest, most of it. Returns how much.
pub fn build(world: &mut World, id: SimId, free: f32, site: Site) -> f32 {
    let s = world.sim(id);
    let priest = specialists::is_priest(s);
    let serves = specialists::is_smith(s) || specialists::is_fighter(s) || specialists::is_scribe(s);
    let part = pantheon::share(s, site.faith);
    if free <= 0.0 || serves || part == 0.0 || s.is_bound(world.month) || !camp::near_parcel(world, id, site.cell) {
        return 0.0;
    }
    let time = if priest {
        PRIEST_TIME * free
    } else {
        let affordable = ((TRAIN_RESERVE - s.starvation) / TRAIN_FOOD).max(0.0);
        (GIVEN_TIME * world.tribe.customs[culture::FAITH] * free * part).min(affordable)
    };
    raise(world, id, time, site, !priest)
}

/// Someone works on a monument for up to this long, whether or not they share
/// the faith it is for. Returns how long it took.
pub(crate) fn raise(world: &mut World, id: SimId, time: f32, site: Site, tiring: bool) -> f32 {
    let tribe = world.tribe.id;
    let pace = site.pace * tech::mason_pace(world, id);
    let stands = &mut world.land.monument[site.cell];
    let old = stands.map_or(0.0, |m| if m.faith == site.faith { m.progress } else { REDEDICATED * m.progress });
    let raised = stands.is_some_and(|m| m.faith == site.faith && m.raised);
    let time = time.min((1.0 - old).max(0.0) * MONUMENT_WORK / pace);
    if time <= 0.0 {
        return 0.0;
    }
    let progress = old + time * pace / MONUMENT_WORK;
    let whole = progress >= 1.0 - 1e-4;
    *stands = Some(Monument { faith: site.faith, progress: if whole { 1.0 } else { progress }, raised: raised || whole });
    if tiring {
        world.sim_mut(id).starvation += TRAIN_FOOD * time;
    }
    world.stats.belief.monument_work += time;
    if whole && !raised {
        world.stats.belief.monuments_built += 1;
        world.chronicle(ChronicleKind::Tribe, 3, tribe, format!("The {} raised a monument on their land", people(tribe)));
    }
    time
}

/// Food given to a monument pays someone to work on it, a month's work for each month
/// of food, and no more than it still wants.
pub(crate) fn endow(world: &mut World, tribe: u32, cell: usize, worker: SimId, months: f32) {
    let Some(stands) = world.land.monument[cell] else { return };
    let pace = tech::mason_pace(world, worker);
    let time = months.min((1.0 - stands.progress).max(0.0) * MONUMENT_WORK / pace);
    if time <= 0.0 {
        return;
    }
    let progress = stands.progress + time * pace / MONUMENT_WORK;
    let whole = progress >= 1.0 - 1e-4;
    world.land.monument[cell] = Some(Monument { faith: stands.faith, progress: if whole { 1.0 } else { progress }, raised: stands.raised || whole });
    world.stats.belief.monument_work += time;
    if whole && !stands.raised {
        world.stats.belief.monuments_built += 1;
        world.chronicle(ChronicleKind::Tribe, 3, tribe, format!("The {} raised a monument on their land", people(tribe)));
    }
}

/// How much a tribe's own finished monuments hold it together: 1 for one that
/// is whole, and a little more for others.
pub fn strength(world: &World, tribe: &Tribe) -> f32 {
    if !world.cfg.belief || tribe.faith == NO_FAITH || tribe.outcast.is_some() {
        return 0.0;
    }
    let ours = tribe.cells.iter().filter_map(|&c| world.land.monument[c]).filter(|m| m.raised).map(|m| m.progress * roles::regard(tribe, m.faith));
    let (sum, best) = ours.fold((0.0f32, 0.0f32), |(sum, best), m| (sum + m, best.max(m)));
    (best + FURTHER * (sum - best)).min(MOST) + publicworks::gather(world, tribe)
}

/// How many times more people of the active tribe can live as one for the
/// monuments they gather at.
pub fn gathers(world: &World) -> f32 {
    1.0 + GATHERS * strength(world, &world.tribe)
}

/// What rites, a priest and monuments add to how bound together the active
/// tribe is, as far as its `adults` share a faith.
pub fn bonds(world: &World, adults: &[SimId]) -> f32 {
    let tribe = &world.tribe;
    if !world.cfg.belief || tribe.faith == NO_FAITH || adults.is_empty() {
        return 0.0;
    }
    let shared = adults.iter().map(|&id| pantheon::among(world.sim(id), tribe)).sum::<f32>() / adults.len() as f32;
    let on_time = if tech::any_masters(world, adults, Tech::Calendar) { ON_THE_DAY } else { 1.0 };
    let rites = if rite_fresh(world, tribe.faith) || pantheon::on(world) && pantheon::theirs(tribe, tribe.rite_faith) && rite_fresh(world, tribe.rite_faith) { BY_RITES * on_time } else { 0.0 };
    let served = priest_of(world, tribe, tribe.faith).is_some() || roles::on(world) && voices(world).0.iter().any(|&p| roles::honours(tribe, world.sim(p).faith));
    let priest = if served { BY_PRIEST } else { 0.0 };
    BONDS * tribe.customs[culture::FAITH] * shared * (rites + priest + BY_MONUMENT * strength(world, tribe).min(1.0))
}

/// Whether a parcel has something on it that its holders would never leave: a
/// monument to their faith, or their sacred grove.
pub fn holds(world: &World, tribe: &Tribe, cell: usize) -> bool {
    let monument = world.land.monument[cell].is_some_and(|m| pantheon::theirs(tribe, m.faith));
    world.cfg.belief && (monument || reveres(world, tribe, cell))
}

/// Food the active tribe's people would forgo not to leave the monument on one
/// parcel for another.
pub fn reluctance(world: &World, need: f32, here: usize, there: usize) -> f32 {
    if !world.cfg.belief {
        return 0.0;
    }
    let stands = |c: usize| world.land.monument[c].map_or(0.0, |m| m.progress * roles::regard(&world.tribe, m.faith));
    LOYALTY * need * world.tribe.customs[culture::FAITH] * (stands(here) - stands(there))
}

/// Tribe `loser` lost a parcel to tribe `winner`. People of one faith keep its
/// holy places; those of another respect none, and are not forgiven for it.
pub fn taken(world: &mut World, winner: usize, loser: usize, cell: usize) {
    if !world.cfg.belief {
        return;
    }
    let (w, l) = (&world.tribes[winner], &world.tribes[loser]);
    let (w_id, l_id) = (w.id, l.id);
    let keeps = |f: u32| pantheon::theirs(w, f);
    let (at, on) = (world.land.monument[cell], world.land.sacred[cell]);
    let share = |f: Option<u32>| f.map_or(0.0, |f| roles::regard(l, f));
    let (kept, theirs) = (at.is_some_and(|m| keeps(m.faith)), share(at.map(|m| m.faith)));
    let (spared, sacred_to) = (on.is_some_and(keeps), share(on));
    let (devotion, strictness) = (l.customs[culture::FAITH], l.customs[culture::TABOO]);
    let mut wrong = 0.0;
    // The faiths that will not forget it.
    let mut wronged = Vec::new();
    if let Some(m) = at {
        if kept {
            world.stats.belief.monuments_captured += m.raised as u32;
        } else {
            world.stats.belief.desecrated += m.raised as u32;
            if m.raised {
                wronged.push(m.faith);
            }
            wrong += DESECRATION * devotion * m.progress * theirs;
        }
    }
    if let Some(sacred) = on.filter(|_| !spared) {
        world.land.sacred[cell] = None;
        wronged.push(sacred);
        wrong += DESECRATION * strictness * sacred_to;
    }
    if wrong > 0.0 {
        world.shift_relation(w_id, l_id, -wrong);
    }
    for f in wronged {
        world.holy_wrath.insert((f, w_id), world.month + WRATH_LASTS);
    }
}

/// People of a faith won't forget what a tribe did to a holy place of theirs.
pub(crate) fn defiled(world: &mut World, faith: u32, by: u32) {
    if world.cfg.belief {
        world.holy_wrath.insert((faith, by), world.month + WRATH_LASTS);
    }
}

/// Whether tribe `a` would make holy war on tribe `b`: it is devout, and they are
/// people of another faith who defiled what its own holds sacred, or are hated.
pub(crate) fn zealous(world: &World, a: usize, b: usize) -> bool {
    let (x, y) = (&world.tribes[a], &world.tribes[b]);
    if crate::heresies::rival(world, x.faith, y.faith)
        && x.customs[culture::FAITH] >= ZEALOUS && world.relation(x.id, y.id) <= -0.12
    {
        return true;
    }
    let others = world.cfg.belief && x.faith != NO_FAITH && y.faith != NO_FAITH && pantheon::between(world, x, y) < 0.5;
    let wrath = |god: u32| world.holy_wrath.get(&(god, y.id)).is_some_and(|&until| world.month < until);
    others
        && x.customs[culture::FAITH] >= ZEALOUS
        && (pantheon::of_people(x).any(|(god, w)| w >= pantheon::THEIRS && wrath(god)) || world.relation(x.id, y.id) <= HATED && denies(world, x, y))
}

/// Whether peoples who hate each other would make it a matter of the gods. Those who worship many have fought over much else, and seldom over that.
fn denies(world: &World, x: &Tribe, y: &Tribe) -> bool {
    !roles::on(world) || pantheon::jealous(world, x.faith) || pantheon::jealous(world, y.faith)
}

/// How many times as readily tribe `a` attacks tribe `b` for what each believes:
/// less if they share a faith, and more in a holy war.
pub fn war_drive(world: &World, a: usize, b: usize) -> f64 {
    let (x, y) = (&world.tribes[a], &world.tribes[b]);
    if !world.cfg.belief || x.faith == NO_FAITH {
        return 1.0;
    }
    let shared = pantheon::between(world, x, y);
    if zealous(world, a, b) {
        ZEAL_DRIVE - (ZEAL_DRIVE - 1.0) * shared as f64
    } else {
        let devotion = (x.customs[culture::FAITH] + y.customs[culture::FAITH]) / 2.0;
        (1.0 - BRETHREN * devotion * shared) as f64
    }
}

/// How many times as hard tribe `a` fights tribe `b` for its faith.
pub fn zeal(world: &World, a: usize, b: usize) -> f32 {
    if zealous(world, a, b) { ZEAL_FIGHTS } else { 1.0 }
}

/// Once a month between tribes: a priest may make peace between peoples of their
/// faith who are at odds.
pub fn mediate(world: &mut World) {
    if !world.cfg.belief || !world.cfg.specialists {
        return;
    }
    for a in 0..world.tribes.len() {
        for b in a + 1..world.tribes.len() {
            let (x, y) = (&world.tribes[a], &world.tribes[b]);
            let (one, other, shared) = (x.id, y.id, pantheon::between(world, x, y));
            if x.faith == NO_FAITH || shared < SPEAKS_FOR_BOTH || x.outcast.is_some() || y.outcast.is_some() || world.relation(one, other) >= HOSTILE {
                continue;
            }
            let common = |t: &&Tribe| pantheon::of_people(t).map(|g| g.0).filter(|&g| pantheon::theirs(x, g) && pantheon::theirs(y, g)).filter_map(|g| priest_of(world, t, g)).collect::<Vec<_>>();
            let Some(priest) = best_called([x, y].iter().flat_map(common).map(|id| world.sim(id))) else { continue };
            let chance = MEDIATES * calling(world.sim(priest)) * shared;
            if world.belief_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
                world.shift_relation(one, other, TRUCE);
                world.stats.belief.truces_brokered += 1;
            }
        }
    }
}

/// Whether a devout captor lets someone of their own faith go rather than own them.
pub fn spares_captive(world: &mut World, captor: SimId, captive: SimId) -> bool {
    let (c, s) = (world.sim(captor), world.sim(captive));
    if !crate::unfree::spares_co_religionists(world, c.tribe) {
        return false;
    }
    let shared = pantheon::common(world, c, s);
    let brethren = world.cfg.belief && c.faith != NO_FAITH && shared > 0.0 && c.norms[culture::FAITH] >= SPARES;
    brethren && world.belief_rng.gen_bool(SPARED * shared as f64)
}

/// Whether a devout holder in the active tribe would sooner set free a slave who
/// shares their faith.
pub fn frees_brethren(world: &World, holder: SimId, slave: SimId) -> bool {
    let (h, s) = (world.sim(holder), world.sim(slave));
    world.cfg.belief
        && bondage::is_slave(s)
        && h.faith != NO_FAITH
        && pantheon::common(world, h, s) >= 0.5
        && h.norms[culture::FAITH] >= DEVOUT_HOLDER
        && world.tribe.customs[culture::HEREDITARY] < FREES_BRETHREN
}

/// The priests of the active tribe's own faith, and how many adults each speaks
/// for when it is settled who leads.
pub fn voices(world: &World) -> (Vec<SimId>, usize) {
    let tribe = &world.tribe;
    let weight = (PRIEST_VOICE * tribe.customs[culture::FAITH]).round() as usize;
    if !world.cfg.belief || tribe.faith == NO_FAITH || weight == 0 {
        return (Vec::new(), 0);
    }
    let serves = |s: &&Sim| s.alive && specialists::is_priest(s) && !s.is_bound(world.month) && pantheon::theirs(tribe, s.faith);
    (tribe.members.iter().map(|&id| world.sim(id)).filter(serves).map(|s| s.id).collect(), weight)
}

/// How much a priest of the active tribe's faith would like someone to lead for
/// what they believe: the devout of that faith, and nobody of another.
pub fn blessing(world: &World, hopeful: &Sim) -> f32 {
    let shared = pantheon::among(hopeful, &world.tribe);
    BLESSING * (hopeful.norms[culture::FAITH] - IMPIOUS) * shared - HERESY * (1.0 - shared)
}

/// How much more, or less, a head in the active tribe resists a claimant to the
/// seat for what they believe.
pub fn resistance(world: &World, claimant: &Sim, head: &Sim) -> f32 {
    let tribe = &world.tribe;
    let devotion = tribe.customs[culture::FAITH];
    if !world.cfg.belief || tribe.faith == NO_FAITH || head.faith != tribe.faith {
        return 0.0;
    }
    let shared = pantheon::among(claimant, tribe);
    if shared < 0.5 {
        if devotion >= ZEALOUS { UNBELIEVER * devotion * (1.0 - shared) } else { 0.0 }
    } else if claimant.norms[culture::FAITH] >= DEVOUT_HOLDER && world.kept.ours(world, |x| &mut x.priest, || priest_of(world, tribe, tribe.faith).is_some()) {
        -ENDORSED * devotion
    } else {
        0.0
    }
}

/// Once a month between tribes: monuments nobody looks after crumble, sooner
/// among people of another faith; groves are forgotten with the faith that kept
/// them; and neighbours who share a faith grow closer. Where there are masons
/// about, what is left crumbles more slowly.
pub fn month(world: &mut World) {
    if !world.cfg.belief {
        return;
    }
    for c in 0..world.land.len() {
        let owner = world.land.owner[c];
        let holder = if owner == NO_OWNER { None } else { world.tribes.iter().find(|t| t.id == owner) };
        if let Some(mut m) = world.land.monument[c] {
            let foreign = holder.is_some_and(|t| !pantheon::theirs(t, m.faith));
            if !holder.is_some_and(|t| looks_after(world, t, m.faith, c)) {
                let mended = holder.map_or(1.0, |t| tech::mason_decay(world, &t.members));
                m.progress -= mended * CRUMBLE * if foreign { DEFACED } else { 1.0 };
                world.land.monument[c] = Some(m).filter(|m| m.progress > 0.0);
            }
        }
        let kept = holder.is_some_and(|t| world.land.sacred[c].is_some_and(|f| pantheon::theirs(t, f))) && world.land.plots[c] == 0;
        if !kept && world.land.sacred[c].is_some() {
            world.land.sacred[c] = None;
        }
    }
    let (month, tribes) = (world.month, &world.tribes);
    world.holy_wrath.retain(|&(_, offender), &mut until| month < until && tribes.iter().any(|t| t.id == offender));
    let mut friends = Vec::new();
    for t in world.tribes.iter().filter(|t| t.faith != NO_FAITH) {
        for other in world.neighbouring_tribes(&t.cells, t.id) {
            let shared = world.tribes.iter().find(|o| o.id == other).filter(|_| other > t.id).map_or(0.0, |o| {
                if crate::heresies::on(world) && crate::heresies::rival(world, t.faith, o.faith) {
                    return 0.0;
                }
                (pantheon::between(world, t, o) + roles::in_law(world, t, o)).min(1.0)
            });
            if shared > 0.0 {
                friends.push((t.id, other, shared));
            }
        }
    }
    for (a, b, shared) in friends {
        world.shift_relation(a, b, FELLOWSHIP * shared);
    }
    pantheon::month(world);
}

/// Whether a tribe keeps a monument from crumbling: it holds the same faith, and
/// has a priest or devout people who live close by.
fn looks_after(world: &World, tribe: &Tribe, faith: u32, cell: usize) -> bool {
    if !pantheon::theirs(tribe, faith) {
        return false;
    }
    let near = |id: SimId| world.sim(id).alive && pantheon::share(world.sim(id), faith) >= pantheon::THEIRS && camp::near_parcel(world, id, cell);
    let devout = tribe.customs[culture::FAITH] >= RAISES;
    priest_of(world, tribe, faith).is_some_and(near) || (devout && tribe.members.iter().any(|&id| world.sim(id).is_adult() && near(id)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::social::{self, Factions};
    use crate::specialists::Role;
    use crate::world::Config;
    use crate::{culture::FAITH, culture::TABOO, intertribal, life, network, rest};

    /// One or two founding tribes of fed adults on land of their own, every one
    /// of the first faith, which forbids what `forbids` says.
    fn world(tribes: u32, people: u32, forbids: Taboo) -> World {
        let cfg = Config {
            capacity: 300.0,
            grid: 6,
            founding_tribes: tribes,
            starting_population: people,
            years: 0,
            challenges: false,
            crime: false,
            spoilage: 0.0,
            camps: false,
            nutrition: false,
            disease: false,
            farming: false,
            farming_tribes: 0,
            husbandry: false,
            skills: false,
            ancestors: false,
            specialists: false,
            ..Config::flat()
        };
        let mut w = World::new(cfg, 6);
        // It teaches nothing, but in the tests of just that.
        (w.faiths[0].taboo, w.faiths[0].tenets) = (forbids, [None; culture::COUNT]);
        for id in 0..w.sims.len() as SimId {
            let s = w.sim_mut(id);
            (s.starvation, s.age, s.faith) = (-1.0, 300, 1);
            s.norms[FAITH] = 0.5;
            s.traits.set(Trait::Tradition, 50.0);
        }
        for t in &mut w.tribes {
            (t.faith, t.customs[TABOO], t.customs[FAITH], t.customs[culture::DIVISION]) = (1, 0.0, 0.0, 0.0);
        }
        w
    }

    /// Two tribes hold half the land each, side by side.
    fn share_land(w: &mut World) {
        let half = w.land.len() / 2;
        for c in 0..w.land.len() {
            w.land.owner[c] = w.tribes[(c >= half) as usize].id;
        }
        (w.tribes[0].cells, w.tribes[1].cells) = ((0..half).collect(), (half..w.land.len()).collect());
    }

    /// A chiefdom with a rich chief whom everyone follows.
    fn chiefdom(people: u32, devotion: f32) -> (World, Vec<SimId>) {
        let mut w = world(1, people, Taboo::BigGame);
        w.cfg.specialists = true;
        w.activate(0);
        let m = w.tribe.members.clone();
        (w.tribe.chiefdom, w.tribe.chief, w.tribe.customs[FAITH]) = (true, Some(m[0]), devotion);
        for &c in &m[1..] {
            w.sim_mut(c).patron = Some(m[0]);
        }
        w.sim_mut(m[0]).store = 400.0;
        (w, m)
    }

    fn cohesion(w: &mut World) -> f32 {
        let f = Factions::build(w);
        social::cohesion(w, &f)
    }

    fn raise(w: &mut World, cell: usize, faith: u32) {
        w.land.monument[cell] = Some(Monument { faith, progress: 1.0, raised: true });
    }

    /// Food foraged from each source in a few years, and how full one is after.
    fn forage(forbids: Taboo, strictness: f32) -> (f64, f32) {
        let source = forbids.source().expect("a food");
        let mut w = world(1, 60, forbids);
        w.activate(0);
        w.tribe.customs[TABOO] = strictness;
        let m = w.tribe.members.clone();
        let mut gathered = 0.0;
        for month in 0..36 {
            w.month = month;
            wild::regrow(&mut w.land);
            // Everyone works all they can.
            let mut hauls = vec![Default::default(); m.len()];
            gathered += wild::harvest(&mut w, &m, &vec![1.0; m.len()], &mut hauls).iter().sum::<f32>() as f64;
        }
        let stock = &w.land.wild.as_ref().unwrap().stock;
        let left = w.tribe.cells.iter().map(|&c| stock[c][source]).sum::<f32>() / w.tribe.cells.len() as f32;
        (gathered, left)
    }

    #[test]
    fn a_played_ruler_can_order_and_end_persecution() {
        use crate::living::{act, offered, Deed::*};
        use crate::god::Act::*;
        let (mut w, m) = chiefdom(40, 0.8);
        w.tribe.customs[culture::HARSHNESS] = 0.7;
        w.sim_mut(m[0]).norms[FAITH] = 1.0;
        let other = other_faith(&mut w);
        w.sim_mut(m[1]).faith = other;
        w.sim_mut(m[1]).norms[FAITH] = 1.0;
        w.sim_mut(m[1]).partner = None;
        w.activate(0);
        act(&mut w, Live(Some(m[0]))).unwrap();
        offered(&w, Persecute);
        act(&mut w, Do(Persecute)).unwrap();
        w.activate(0);
        for _ in 0..240 { persecution_stage(&mut w); }
        assert!(w.stats.belief.persecutions > 0);
        w.activate(0);
        offered(&w, Tolerate);
        act(&mut w, Do(Tolerate)).unwrap();
        w.activate(0);
        assert!(persecutor(&w).is_none());
    }

    #[test]
    fn whoever_is_played_does_not_persecute_another_faith() {
        let (mut w, m) = chiefdom(40, 0.8);
        w.tribe.customs[culture::HARSHNESS] = 1.0;
        w.sim_mut(m[0]).norms[FAITH] = 1.0;
        assert!(persecutor(&w).is_some());
        crate::living::play_here(&mut w, m[0]);
        assert!(persecutor(&w).is_none());
    }

    #[test]
    fn what_a_faith_forbids_is_left_standing_and_people_eat_less() {
        for forbids in [Taboo::BigGame, Taboo::SmallGame, Taboo::Plants] {
            let (free, strict) = (forage(forbids, 0.0), forage(forbids, 1.0));
            assert!(strict.1 > free.1 + 0.02, "{forbids:?}: {free:?} then {strict:?}");
            assert!(strict.0 < 0.99 * free.0, "{forbids:?}: {free:?} then {strict:?}");
        }
    }

    #[test]
    fn a_taboo_costs_part_of_the_work_it_saves() {
        let mut w = world(1, 12, Taboo::Plants);
        w.activate(0);
        let m = w.tribe.members.clone();
        let all = wild::efforts_by_source(&w, &m);
        w.tribe.customs[TABOO] = 1.0;
        assert_eq!(shuns(&w), Some((wild::PLANTS, FORGONE)));
        let kept = wild::efforts_by_source(&w, &m);
        let (before, after) = (all.iter().sum::<f32>(), kept.iter().sum::<f32>());
        assert!((kept[wild::PLANTS] / all[wild::PLANTS] - (1.0 - FORGONE)).abs() < 1e-3);
        // People are not equally good at everything, so what is lost of their
        // effort is only about half of what they gave up.
        let lost = (before - after) / (all[wild::PLANTS] - kept[wild::PLANTS]);
        assert!((0.3..0.7).contains(&lost), "{all:?} then {kept:?}");
        assert!(kept[wild::BIG] > all[wild::BIG] && kept[wild::SMALL] > all[wild::SMALL]);
        // Where only what is forbidden pays, they still find something to do.
        w.tribe.returns = [0.0, 0.0, 1.0];
        assert!(wild::efforts_by_source(&w, &m).iter().all(|e| e.is_finite() && *e > 0.0));
        w.tribe.returns = [0.0; 3];
        assert!(wild::efforts_by_source(&w, &m).iter().all(|e| e.is_finite()));
    }

    #[test]
    fn nobody_hunts_or_burns_in_a_grove_and_its_game_spreads() {
        let after = |strictness: f32| {
            let mut w = world(1, 60, Taboo::Grove);
            w.activate(0);
            w.tribe.customs[TABOO] = strictness;
            let m = w.tribe.members.clone();
            for id in &m {
                w.sim_mut(*id).knows = crate::tech::with(&[crate::tech::Tech::Fire]);
            }
            set_grove(&mut w);
            let grove = w.tribe.cells.iter().copied().find(|&c| w.land.sacred[c].is_some());
            // The same parcel in both worlds.
            let cell = grove.unwrap_or_else(|| *w.tribe.cells.iter().max_by(|&&a, &&b| w.land.worth(a).total_cmp(&w.land.worth(b)).then(b.cmp(&a))).unwrap());
            for month in 0..120 {
                w.month = month;
                wild::regrow(&mut w.land);
                tribe_month(&mut w);
                wild::burn_stage(&mut w);
                let mut hauls = vec![Default::default(); m.len()];
                wild::harvest(&mut w, &m, &vec![1.0; m.len()], &mut hauls);
            }
            // Next door, outside the tribe's land or in it.
            let around = w.land.neighbours(cell);
            let stock = &w.land.wild.as_ref().unwrap().stock;
            let near = around.iter().map(|&c| stock[c][wild::BIG]).sum::<f32>() / around.len() as f32;
            (grove, stock[cell][wild::BIG], near, w.tribe.groves.clone())
        };
        let (none, open, _, _) = after(0.0);
        let (grove, sacred, near, kept) = after(1.0);
        assert!(none.is_none() && kept == vec![grove.expect("they set one aside")]);
        assert!(sacred > open + 0.1, "{open} then {sacred}");
        assert!(sacred > near, "it feeds the land around it: {sacred}, {near}");
    }

    #[test]
    fn a_grove_is_only_holy_to_those_who_share_the_faith() {
        let mut w = world(2, 10, Taboo::Grove);
        share_land(&mut w);
        for t in &mut w.tribes {
            t.customs[TABOO] = 0.8;
        }
        w.activate(0);
        tribe_month(&mut w);
        let grove = w.tribe.groves[0];
        assert_eq!(wild::standing(&w, grove), 0.0);
        w.activate(0);
        assert!(reveres(&w, &w.tribes[1], grove), "friends in faith keep off it too");
        assert!(holds(&w, &w.tribes[0], grove), "they never leave it");
        w.tribes[1].faith = 2;
        assert!(!reveres(&w, &w.tribes[1], grove));
        w.tribes[0].cells.retain(|&c| c != grove);
        w.tribes[1].cells.push(grove);
        w.land.owner[grove] = w.tribes[1].id;
        taken(&mut w, 1, 0, grove);
        assert!(w.land.sacred[grove].is_none() && w.relation(0, 1) < 0.0);
    }

    #[test]
    fn a_monument_holds_a_big_tribe_together() {
        for people in [30, 120] {
            let mut w = world(1, people, Taboo::BigGame);
            w.activate(0);
            let before = cohesion(&mut w);
            let cell = w.tribe.cells[0];
            w.land.monument[cell] = Some(Monument { faith: 1, progress: 0.9, raised: false });
            assert_eq!(cohesion(&mut w), before, "not before it is done");
            raise(&mut w, cell, 1);
            let with = cohesion(&mut w);
            if people > 60 { assert!(with > 1.1 * before, "{before} then {with}") } else { assert_eq!(with, before, "they all know each other") }
            w.tribe.customs[FAITH] = 1.0;
            assert!(cohesion(&mut w) > with, "the devout are bound by it at any size");
            raise(&mut w, cell, 2);
            w.tribe.customs[FAITH] = 0.0;
            assert_eq!(cohesion(&mut w), before, "someone else's means nothing");
        }
    }

    #[test]
    fn a_monument_outlasts_its_builders_on_the_land() {
        for shared in [true, false] {
            let mut w = world(2, 40, Taboo::BigGame);
            let cell = w.tribes[0].cells[0];
            raise(&mut w, cell, 1);
            for t in &mut w.tribes {
                t.customs[FAITH] = 0.8;
            }
            if !shared {
                w.tribes[1].faith = 2;
                for id in w.tribes[1].members.clone() {
                    w.sim_mut(id).faith = 2;
                }
            }
            w.tribes[0].cells.retain(|&c| c != cell);
            w.tribes[1].cells.push(cell);
            w.land.owner[cell] = w.tribes[1].id;
            taken(&mut w, 1, 0, cell);
            let (stands, relation) = (strength(&w, &w.tribes[1]), w.relation(0, 1));
            assert!(w.land.monument[cell].is_some());
            if shared {
                assert_eq!((stands, w.stats.belief.monuments_captured), (1.0, 1));
                assert!(relation >= 0.0);
            } else {
                assert_eq!((stands, w.stats.belief.desecrated), (0.0, 1));
                assert!(relation < -0.1, "{relation}");
                month(&mut w);
                assert!(w.land.monument[cell].unwrap().progress < 1.0 - 2.0 * CRUMBLE, "they let it fall down");
                // Until they make it theirs.
                w.activate(1);
                let site = site(&w).expect("devout people with someone to lead them");
                assert_eq!(site.cell, cell);
                let id = w.tribe.members[0];
                build(&mut w, id, 0.5, site);
                let m = w.land.monument[cell].unwrap();
                assert!(m.faith == 2 && !m.raised && m.progress > 0.4 && m.progress < 0.6);
            }
        }
    }

    #[test]
    fn unkept_monuments_crumble_and_kept_ones_do_not() {
        let mut w = world(1, 20, Taboo::BigGame);
        let cell = w.tribes[0].cells[0];
        raise(&mut w, cell, 1);
        w.tribes[0].customs[FAITH] = 0.8;
        month(&mut w);
        assert_eq!(w.land.monument[cell].unwrap().progress, 1.0);
        w.tribes[0].customs[FAITH] = 0.0;
        for _ in 0..250 {
            month(&mut w);
        }
        let left = w.land.monument[cell].unwrap().progress;
        assert!((0.45..0.55).contains(&left), "{left}");
        for _ in 0..260 {
            month(&mut w);
        }
        assert!(w.land.monument[cell].is_none());
    }

    #[test]
    fn a_devout_chief_takes_on_a_priest_and_an_indifferent_one_does_not() {
        for (devotion, on) in [(0.8, true), (0.1, true), (0.8, false)] {
            let (mut w, m) = chiefdom(40, devotion);
            w.cfg.belief = on;
            for &id in &m {
                w.sim_mut(id).norms[FAITH] = 0.4;
            }
            w.sim_mut(m[7]).norms[FAITH] = 1.0;
            for month in 0..24 {
                w.month = month;
                specialists::manage_retainers(&mut w);
            }
            let hired = m.iter().copied().find(|&id| specialists::is_priest(w.sim(id)));
            assert_eq!(hired, (on && devotion > 0.5).then_some(m[7]), "the most devout of them");
            assert_eq!(w.stats.specialists.priests_hired, hired.is_some() as u32, "and only one");
            if let Some(priest) = hired {
                let before = w.sim(priest).rank;
                specialists::update_strata(&mut w);
                assert!(w.sim(priest).rank > before && !specialists::is_fighter(w.sim(priest)));
                w.tribe.customs[FAITH] = 0.1;
                specialists::manage_retainers(&mut w);
                assert!(!specialists::is_priest(w.sim(priest)), "nobody feeds a priest they don't listen to");
            }
        }
    }

    #[test]
    fn when_food_runs_short_fighters_go_before_priests_and_priests_before_smiths() {
        for (devotion, last) in [(0.4, Role::Smith), (0.9, Role::Priest)] {
            let (mut w, m) = chiefdom(40, devotion);
            for (i, role) in [Role::Priest, Role::Fighter, Role::Smith].into_iter().enumerate() {
                specialists::take_on(&mut w, m[0], m[i + 1], role);
            }
            // The priest is the strongest of them all.
            w.sim_mut(m[1]).traits.set(Trait::Strength, 100.0);
            let left = |w: &World| -> Vec<Role> { m.iter().filter_map(|&id| w.sim(id).role).collect() };
            w.sim_mut(m[0]).store = 2.0 * specialists::DISMISS_RESERVE;
            specialists::manage_retainers(&mut w);
            assert_eq!(left(&w), vec![Role::Priest, Role::Smith]);
            w.sim_mut(m[0]).store = specialists::DISMISS_RESERVE;
            specialists::manage_retainers(&mut w);
            assert_eq!(left(&w), vec![last]);
        }
    }

    #[test]
    fn a_priest_sent_away_takes_their_faith_to_a_devout_neighbour() {
        let mut taken_in = [0; 2];
        for seed in 0..40 {
            let mut w = world(2, 40, Taboo::BigGame);
            w.cfg.specialists = true;
            w.specialist_rng = rand::SeedableRng::seed_from_u64(seed);
            share_land(&mut w);
            let devout = seed % 2 == 0;
            let (host, priest) = (w.tribes[1].members[0], w.tribes[0].members[3]);
            for id in w.tribes[1].members.clone() {
                w.sim_mut(id).patron = (id != host).then_some(host);
            }
            w.sim_mut(host).store = 400.0;
            (w.tribes[1].chief, w.tribes[1].chiefdom) = (Some(host), true);
            w.tribes[1].customs[FAITH] = if devout { 0.7 } else { 0.1 };
            w.sim_mut(priest).norms[FAITH] = 1.0;
            w.seeking_work.push((w.tribes[0].id, priest, Role::Priest));
            specialists::seek_service(&mut w);
            if w.tribes[1].members.contains(&priest) {
                assert!(specialists::is_priest(w.sim(priest)) && w.sim(priest).faith == 1);
                taken_in[devout as usize] += 1;
            }
        }
        assert!(taken_in[0] == 0 && taken_in[1] > 10, "{taken_in:?}");
    }

    /// Months until a tribe has raised a monument.
    fn months_to_build(w: &mut World) -> u32 {
        let m = w.tribe.members.clone();
        for month in 0..1200 {
            w.month = month;
            for &id in &m {
                w.sim_mut(id).starvation = -1.0;
            }
            life::set_labour(w);
            let work = vec![0.7; m.len()];
            rest::spend_free_time(w, &m, &work);
            if w.stats.belief.monuments_built > 0 {
                return month + 1;
            }
        }
        panic!("never done");
    }

    #[test]
    fn a_priest_speeds_the_building_and_nobody_starts_without_one() {
        let (mut led, m) = chiefdom(40, 0.8);
        assert_eq!(site(&led), None, "nobody to lead it");
        specialists::take_on(&mut led, m[0], m[5], Role::Priest);
        led.cfg.war_prep = false;
        let with = months_to_build(&mut led);
        assert_eq!(led.chronicle.last().map(|e| e.rank), Some(3));
        assert!(led.sim(m[8]).starvation > -1.0, "it costs those who work on it food");
        // Without specialists at all, the most devout lead.
        let (mut plain, _) = chiefdom(40, 0.8);
        plain.cfg.specialists = false;
        let without = months_to_build(&mut plain);
        assert!(with < without && without < 60, "{with} against {without} months");
        // Nor do people who care little.
        plain.tribe.customs[FAITH] = 0.3;
        plain.land.monument.fill(None);
        assert_eq!(site(&plain), None);
        // One is enough for so few.
        led.tribe.customs[FAITH] = 1.0;
        assert_eq!(site(&led), None);
    }

    #[test]
    fn a_client_brings_food_to_the_rite_from_their_own_hearth() {
        let (mut w, m) = chiefdom(30, 0.8);
        w.cfg.household_stores = true;
        w.month = 3;
        w.tribe.territory = 0.0;
        for &id in &m {
            let s = w.sim_mut(id);
            (s.store, s.partner, s.starvation) = (0.0, None, 0.0);
        }
        w.sim_mut(m[1]).store = 100.0;
        w.sim_mut(m[1]).age = 300;
        w.tribe.sharing = crate::politics::Policy::Merit;
        crate::food::food_stage(&mut w);
        let t = &w.stats.belief;
        assert!(t.offerings > 0.0 && w.stats.household.rites > 0.0);
        assert!(w.sim(m[1]).prestige > 0.0);
        let meals = w.stats.household;
        let eaten = meals.home + meals.pool + meals.wages + meals.patrons + meals.loans + meals.gifts + meals.relief + meals.rites;
        let bins: f64 = w.tribe.granaries.values().map(|g| f64::from(g.food)).sum();
        let stores: f64 = m.iter().map(|&id| f64::from(w.sim(id).store)).sum();
        let balance = 100.0 + w.stats.foraged - bins - stores - eaten - meals.rot - f64::from(w.stats.belief.offerings);
        assert!(balance.abs() < 1e-3, "unaccounted food {balance}");
    }

    #[test]
    fn rites_cost_the_rich_feed_the_hungry_and_bind_people() {
        for priest in [false, true] {
            let (mut w, m) = chiefdom(30, 0.8);
            if priest {
                specialists::take_on(&mut w, m[0], m[5], Role::Priest);
            }
            w.sim_mut(m[9]).grievance = 1.0;
            let needs = vec![1.0; m.len()];
            let leaders = vec![0; m.len()];
            let mut alloc = vec![1.0; m.len()];
            alloc[9] = 0.2;
            let before = cohesion(&mut w);
            w.month = 1;
            hold_rite(&mut w, &m, &needs, &leaders, &mut alloc);
            assert_eq!(w.stats.belief.rituals, 0, "not every month");
            w.month = 3;
            hold_rite(&mut w, &m, &needs, &leaders, &mut alloc);
            let (t, spent) = (&w.stats.belief, 400.0 - w.sim(m[0]).store);
            assert_eq!(t.rituals, 1);
            assert!(t.offerings > 0.0 && (t.offerings + t.feast_food - spent).abs() < 1e-3);
            assert!((alloc.iter().sum::<f32>() - (m.len() as f32 - 0.8) - t.feast_food).abs() < 1e-3, "nothing is lost but what is sacrificed");
            assert!(alloc[9] >= 1.0 && w.sim(m[9]).grievance < 1.0 && w.sim(m[0]).prestige > 0.0);
            assert!(cohesion(&mut w) > before);
            assert!(w.sim(m[5]).prestige > 0.0 || !priest);
            // Nobody gives what their own people need.
            w.sim_mut(m[0]).store = 30.0;
            w.month = 6;
            hold_rite(&mut w, &m, &needs, &leaders, &mut alloc);
            assert_eq!((w.sim(m[0]).store, w.stats.belief.rituals), (30.0, 1));
        }
    }

    #[test]
    fn only_tribes_that_hold_rites_spend_time_on_them() {
        let (mut w, m) = chiefdom(30, HOLDS_RITES);
        assert_eq!(after_rites(&w), 1.0 - RITE_TIME * HOLDS_RITES);
        specialists::take_on(&mut w, m[0], m[5], Role::Priest);
        assert_eq!(after_rites(&w), 1.0 - RITE_TIME * HOLDS_RITES * PRIEST_SPARES);
        w.tribe.customs[FAITH] = HOLDS_RITES - 0.01;
        assert_eq!(after_rites(&w), 1.0, "too few care");
        w.tribe.customs[FAITH] = 0.8;
        (w.sim_mut(m[0]).faith, w.sim_mut(m[0]).norms[FAITH]) = (2, 0.0);
        assert_eq!(after_rites(&w), 1.0, "nobody devout shares the chief's faith to lead one");
    }

    #[test]
    fn a_rite_binds_only_the_faith_it_was_held_in() {
        let (mut w, m) = chiefdom(30, 0.8);
        // A chief of another faith holds the rites, for it.
        w.sim_mut(m[0]).faith = 2;
        w.sim_mut(m[0]).norms[FAITH] = 1.0;
        let before = bonds(&w, &m);
        w.month = 3;
        hold_rite(&mut w, &m, &vec![1.0; m.len()], &vec![0; m.len()], &mut vec![1.0; m.len()]);
        assert_eq!((w.stats.belief.rituals, w.tribe.faith, w.tribe.rite_faith), (1, 1, 2));
        assert_eq!(bonds(&w, &m), before, "most hold another");
        assert!(rite_fresh(&w, 2) && !rite_fresh(&w, 1));
        w.tribe.rite_faith = 1;
        assert!(bonds(&w, &m) > before);
    }

    /// A tribe on 12 parcels in a closed land parts with a band that wants half
    /// of them. `holy` are its monument and its grove, and `faith` the band's.
    fn part_with_land(cells: usize, holy: [usize; 2], faith: u32) -> World {
        let mut w = world(1, 20, Taboo::Grove);
        (w.tribes[0].cells, w.tribes[0].customs[TABOO], w.tribes[0].customs[FAITH]) = ((0..cells).collect(), 0.8, 0.8);
        w.land.owner.fill(99);
        w.land.owner[..cells].fill(0);
        raise(&mut w, holy[0], 1);
        w.land.sacred[holy[1]] = Some(1);
        let mut band = Tribe::new(7, w.tribes[0].election);
        band.members = w.tribes[0].members.split_off(10);
        (band.faith, band.founding) = (faith, Some((0, cells / 2)));
        w.settle(band);
        assert_eq!((w.tribes[0].cells.len(), w.tribes[1].cells.len()), (cells - cells / 2, cells / 2));
        assert!(w.tribes.iter().all(|t| t.cells.iter().all(|&c| w.land.owner[c] == t.id)));
        w
    }

    #[test]
    fn a_band_that_leaves_does_not_carry_off_what_is_holy() {
        // The first parcels would be the first to go.
        for faith in [1, 2] {
            let w = part_with_land(12, [0, 1], faith);
            assert!([0, 1].iter().all(|c| w.tribes[0].cells.contains(c)), "{:?}", w.tribes[0].cells);
            assert!(w.land.monument[0].is_some() && w.land.sacred[1] == Some(1));
            assert_eq!((w.stats.belief.desecrated, w.relation(0, 7)), (0, 0.0));
        }
    }

    #[test]
    fn a_band_given_holy_ground_for_want_of_other_desecrates_it_unless_it_shares_the_faith() {
        for (faith, wronged) in [(1, false), (2, true)] {
            // Both parcels are holy, so one has to go.
            let w = part_with_land(2, [0, 1], faith);
            assert_eq!(w.relation(0, 7) < 0.0, wronged);
            let monument_went = w.tribes[1].cells == [0];
            assert_eq!(w.stats.belief.desecrated, (wronged && monument_went) as u32);
            assert_eq!(w.land.sacred[1].is_none(), wronged && !monument_went);
        }
    }

    #[test]
    fn priests_go_to_no_war() {
        let (mut w, m) = chiefdom(30, 0.8);
        w.activate(0);
        let estimate = |w: &mut World, role: Option<Role>| {
            w.sim_mut(m[5]).role = role;
            let defence = intertribal::defence(w, 0);
            w.activate(0);
            let f = Factions::build(w);
            let i = f.pos_of(m[0]).unwrap();
            let (quarrel, war) = (f.expected[i], f.at_war(w, i));
            f.release(w);
            w.activate(0);
            (defence, quarrel, war)
        };
        let (with, without) = (estimate(&mut w, None), estimate(&mut w, Some(Role::Priest)));
        assert!(without.0 < with.0, "nobody counts on them");
        assert_eq!(with.1, with.2);
        assert_eq!(without.1, with.1, "at home they stand by their patron");
        assert!(without.2 < without.1);
        // Someone who sits out counts for nothing in defence either.
        w.sim_mut(m[5]).sits_out = true;
        assert_eq!(estimate(&mut w, None).0, without.0);
    }

    #[test]
    fn people_come_round_to_their_rulers_faith_sooner_with_rites_and_a_priest() {
        let converted = |rites: bool, priest: bool| {
            let (mut w, m) = chiefdom(120, 0.6);
            w.faiths.push(FaithInfo { id: 2, taboo: Taboo::Plants, tribe: 9, founded: 0, from: None, tenets: [None; culture::COUNT], scripture: None, cult: None, land: None, jealous: false, merged: None, also: Vec::new(), known: [0.0; 4], role: None });
            for &id in &m[60..] {
                w.sim_mut(id).faith = 2;
                w.sim_mut(id).patron = None;
            }
            if priest {
                specialists::take_on(&mut w, m[0], m[5], Role::Priest);
            }
            // A captive priest keeps their own.
            specialists::take_on(&mut w, m[0], m[119], Role::Priest);
            for month in 0..24 {
                w.month = month;
                (w.tribe.rite_until, w.tribe.rite_faith) = (if rites { month + 1 } else { 0 }, 1);
                tribe_month(&mut w);
            }
            assert_eq!(w.sim(m[119]).faith, 2);
            let holdout = m[60..119].iter().find(|&&id| w.sim(id).faith == 2).expect("not everyone");
            assert!(w.sim(*holdout).grievance > 0.0 && w.sim(m[1]).grievance == 0.0, "they resent it");
            m[60..].iter().filter(|&&id| w.sim(id).faith == 1).count()
        };
        let (none, rites, both) = (converted(false, false), converted(true, false), converted(true, true));
        assert!(none < rites && rites < both, "{none}, {rites}, {both}");
    }

    #[test]
    fn children_take_a_parents_faith_and_the_devout_parents_more_often() {
        let mut w = world(1, 4, Taboo::BigGame);
        w.sim_mut(0).norms[FAITH] = 1.0;
        w.sim_mut(1).norms[FAITH] = 0.2;
        w.sim_mut(1).faith = 2;
        let (a, b) = (w.sim(0).clone(), w.sim(1).clone());
        let mut rng = w.belief_rng.clone();
        let firsts = (0..400).filter(|_| inherited(&[&a, &b], 3, &mut rng) == 1).count();
        assert!((280..380).contains(&firsts), "{firsts}");
        assert_eq!(inherited(&[], 3, &mut rng), 3, "founders hold their tribe's");
    }

    #[test]
    fn a_tribe_does_not_change_its_mind_over_one_person() {
        let mut w = world(1, 20, Taboo::BigGame);
        w.activate(0);
        let m = w.tribe.members.clone();
        for &id in &m[9..] {
            w.sim_mut(id).faith = 2;
        }
        assert_eq!((tribe_faith(&w, &w.tribe), prevailing(&w)), (2, 1), "11 against 9");
        for &id in &m[8..] {
            w.sim_mut(id).faith = 2;
        }
        assert_eq!(prevailing(&w), 2, "12 against 8");
    }

    #[test]
    fn devout_neighbours_win_people_over_unless_they_are_enemies() {
        let won = |relation: f32| {
            let mut w = world(2, 30, Taboo::BigGame);
            share_land(&mut w);
            for id in w.tribes[1].members.clone() {
                w.sim_mut(id).faith = 2;
            }
            w.tribes[1].faith = 2;
            w.tribes[0].customs[FAITH] = 1.0;
            w.shift_relation(0, 1, relation);
            for _ in 0..240 {
                spread_abroad(&mut w);
            }
            w.tribes[1].members.iter().filter(|&&id| w.sim(id).faith == 1).count()
        };
        assert!(won(0.5) > 2);
        assert_eq!(won(-0.5), 0);
    }

    #[test]
    fn a_shared_faith_warms_neighbours() {
        let mut w = world(2, 5, Taboo::BigGame);
        share_land(&mut w);
        month(&mut w);
        assert!(w.relation(0, 1) > 0.0);
        let warm = w.relation(0, 1);
        w.tribes[1].faith = 2;
        month(&mut w);
        assert_eq!(w.relation(0, 1), warm);
    }

    #[test]
    fn parting_over_what_is_holy_can_found_a_new_faith() {
        let schisms = |gap: f32| {
            (0..60u64)
                .filter(|&seed| {
                    let mut w = world(1, 10, Taboo::BigGame);
                    w.belief_rng = rand::SeedableRng::seed_from_u64(seed);
                    w.activate(0);
                    let mut band = Tribe::new(7, w.tribe.election);
                    band.members = w.tribe.members.split_off(5);
                    (band.customs[FAITH], w.tribe.customs[FAITH]) = (gap, 0.0);
                    part_ways(&mut w, &mut band);
                    let new = band.faith != 1;
                    if new {
                        assert_ne!(taboo(&w, band.faith), Some(Taboo::BigGame), "with a taboo of its own");
                        assert!(band.members.iter().all(|&id| w.sim(id).faith == band.faith));
                        assert!(w.tribe.members.iter().all(|&id| w.sim(id).faith == 1));
                    }
                    assert_eq!(w.stats.belief.schisms, new as u32);
                    new
                })
                .count()
        };
        let (apart, close) = (schisms(0.6), schisms(0.2));
        assert!((15..45).contains(&apart) && close < 5, "{apart}, {close}");
    }

    #[test]
    fn quarrels_over_what_is_holy_are_quarrels_over_customs() {
        for k in [TABOO, FAITH] {
            let mut w = world(1, 12, Taboo::BigGame);
            w.activate(0);
            let m = w.tribe.members.clone();
            w.tribe.chief = Some(m[0]);
            for &id in &m {
                w.sim_mut(id).norms = w.tribe.customs;
            }
            let angry = |w: &mut World| {
                for &id in &m {
                    w.sim_mut(id).grievance = 0.0;
                }
                let f = Factions::build(w);
                let networks = network::networks(w, &f);
                network::update_grievance(w, &f, &networks);
                m[1..].iter().map(|&id| w.sim(id).grievance).sum::<f32>()
            };
            let content = angry(&mut w);
            for &id in &m[1..] {
                w.sim_mut(id).norms[k] = 1.0;
            }
            let wanted = w.sim(m[1]).norms;
            assert!(angry(&mut w) > content + 0.01, "{}", culture::NAMES[k]);
            let before = w.tribe.customs[k];
            culture::concede(&mut w, wanted);
            assert!(w.tribe.customs[k] > before + 0.05, "a chief who gives way moves on it");
        }
    }

    #[test]
    fn a_band_never_leaves_its_monument_behind() {
        let stays = |monument: bool| {
            let mut w = world(1, 5, Taboo::BigGame);
            // Two parcels, one of them poor, with better land beside them.
            let cell = 0;
            w.tribes[0].cells = vec![cell, 1];
            for c in 0..w.land.len() {
                w.land.owner[c] = if c < 2 { w.tribes[0].id } else { NO_OWNER };
            }
            w.land.fertility.set(cell, 0.01);
            if monument {
                raise(&mut w, cell, 1);
            }
            intertribal::intertribal_stage(&mut w);
            w.tribes[0].cells.contains(&cell)
        };
        assert!(stays(true) && !stays(false));
    }

    fn count(faith: &FaithInfo) -> usize {
        faith.tenets.iter().flatten().count()
    }

    #[test]
    fn every_founding_faith_teaches_what_is_most_extreme_about_its_tribe() {
        let (mut fewest, mut most) = (usize::MAX, 0);
        for seed in 0..60 {
            let on = seed % 2 == 0;
            let cfg = Config { founding_tribes: 4, starting_population: 4, years: 0, restraint: on, nutrition: on, ancestors: on, ..Config::flat() };
            let w = World::new(cfg, seed);
            assert_eq!(w.faiths.len(), 4);
            for (f, t) in w.faiths.iter().zip(&w.tribes) {
                assert!(count(f) >= MIN_TENETS && f.tenets[FAITH].is_none(), "{f:?}");
                assert!(tenets(f).all(|(k, stance)| stance == t.customs[k]));
                let extreme = |k: usize| (t.customs[k] - 0.5).abs();
                let mut open = open_customs(&w);
                assert_eq!(open.len(), if on { 13 } else { 10 });
                assert!(tenets(f).all(|(k, _)| open.contains(&k)), "nothing on customs that nobody holds: {f:?}");
                open.sort_by(|&a, &b| extreme(b).total_cmp(&extreme(a)));
                assert!(open[..MIN_TENETS].iter().all(|&k| f.tenets[k].is_some()));
                (fewest, most) = (fewest.min(count(f)), most.max(count(f)));
            }
        }
        assert!(fewest == MIN_TENETS && most >= 7, "some teach little and some much: {fewest} to {most}");
    }

    #[test]
    fn a_new_faith_teaches_what_its_people_left_over() {
        let (mut changed, mut lost) = (0, 0);
        for seed in 0..80 {
            let mut w = world(1, 10, Taboo::BigGame);
            w.belief_rng = rand::SeedableRng::seed_from_u64(seed);
            w.activate(0);
            w.tribe.customs = [0.4; culture::COUNT];
            let old = [culture::POLYGYNY, culture::DIVISION, culture::INNOVATION];
            for k in old {
                w.faiths[0].tenets[k] = Some(0.4);
            }
            let mut band = Tribe::new(7, w.tribe.election);
            band.members = w.tribe.members.split_off(5);
            band.customs = [0.5; culture::COUNT];
            (band.customs[FAITH], band.customs[culture::HARSHNESS], band.customs[culture::POLYGYNY]) = (1.0, 0.9, 0.1);
            part_ways(&mut w, &mut band);
            let Some(new) = w.faiths.get(1) else { continue };
            assert!(count(new) >= MIN_TENETS && new.tenets[FAITH].is_none(), "{new:?}");
            assert_eq!(new.tenets[culture::HARSHNESS], Some(0.9), "what they were furthest apart on");
            assert!(w.chronicle.last().is_some_and(|e| e.text.contains("teaches harsh justice and ") && e.text.ends_with(taboo(&w, new.id).unwrap().rule())));
            changed += (new.tenets[culture::POLYGYNY] == Some(0.1)) as u32;
            lost += old.iter().any(|&k| new.tenets[k].is_none()) as u32;
            let kept = old[1..].iter().filter_map(|&k| new.tenets[k]);
            assert!(kept.clone().all(|v| v == 0.4) && kept.count() >= 1, "the rest is as it was: {new:?}");
        }
        assert!(changed > 5 && lost > 0 && lost < changed, "{changed} went further, {lost} dropped something");
    }

    /// A tribe whose faith teaches three things, and one member who disagrees.
    /// Returns their views after some months.
    fn taught(devotion: f32, preached: impl Fn(&mut World)) -> Customs {
        let (mut w, m) = chiefdom(20, 0.0);
        for (k, stance) in [(culture::POLYGYNY, 0.0), (culture::HARSHNESS, 1.0), (culture::INNOVATION, 0.5)] {
            w.faiths[0].tenets[k] = Some(stance);
        }
        let s = w.sim_mut(m[9]);
        s.norms = [0.5; culture::COUNT];
        s.norms[FAITH] = devotion;
        preached(&mut w);
        for month in 0..60 {
            w.month = month;
            tribe_month(&mut w);
        }
        w.sim(m[9]).norms
    }

    #[test]
    fn the_devout_come_to_live_as_their_faith_teaches() {
        let nothing = |_: &mut World| {};
        let (none, some, devout) = (taught(0.0, nothing), taught(0.4, nothing), taught(1.0, nothing));
        assert_eq!(none[..FAITH], [0.5; FAITH], "whoever does not care is not moved");
        for (views, devotion) in [(some, 0.4), (devout, 1.0)] {
            for (k, &view) in views.iter().enumerate() {
                match k {
                    culture::POLYGYNY => assert!(view < 0.49),
                    culture::HARSHNESS => assert!(view > 0.51),
                    FAITH => assert_eq!(view, devotion),
                    _ => assert_eq!(view, 0.5, "{}", culture::NAMES[k]),
                }
            }
        }
        assert!(devout[culture::HARSHNESS] > some[culture::HARSHNESS] + 0.05 && devout[culture::HARSHNESS] < 0.8, "{devout:?}");
        // A priest or a monument helps, if it is of their faith.
        let priest = |faith: u32| {
            move |w: &mut World| {
                let (chief, id) = (w.tribe.members[0], w.tribe.members[5]);
                specialists::take_on(w, chief, id, Role::Priest);
                w.sim_mut(id).faith = faith;
            }
        };
        let monument = |faith: u32| {
            move |w: &mut World| {
                let cell = w.tribe.cells[0];
                raise(w, cell, faith);
            }
        };
        assert!(taught(1.0, priest(1))[culture::HARSHNESS] > devout[culture::HARSHNESS] + 0.03);
        assert_eq!(taught(1.0, monument(1)), taught(1.0, priest(1)));
        assert_eq!(taught(1.0, monument(2)), devout);
        assert_eq!(taught(1.0, priest(2)), devout);
    }

    #[test]
    fn people_change_sooner_to_a_faith_they_agree_with() {
        let teach = |w: &mut World, view: f32, ids: &[SimId]| {
            for k in [culture::POLYGYNY, culture::FEROCITY, culture::HARSHNESS] {
                w.faiths[0].tenets[k] = Some(1.0);
                for &id in ids {
                    w.sim_mut(id).norms[k] = view;
                }
            }
        };
        let at_home = |view: f32| {
            let (mut w, m) = chiefdom(120, 0.6);
            teach(&mut w, view, &m);
            for &id in &m[1..] {
                w.sim_mut(id).faith = 2;
            }
            (w.tribe.rite_until, w.tribe.rite_faith) = (100, 1);
            for month in 0..24 {
                w.month = month;
                come_round(&mut w);
            }
            w.stats.belief.conversions
        };
        let abroad = |view: f32| {
            let mut w = world(2, 100, Taboo::BigGame);
            share_land(&mut w);
            let theirs = w.tribes[1].members.clone();
            teach(&mut w, view, &theirs);
            for &id in &theirs {
                w.sim_mut(id).faith = 2;
            }
            (w.tribes[1].faith, w.tribes[0].customs[FAITH]) = (2, 1.0);
            for _ in 0..1200 {
                spread_abroad(&mut w);
            }
            w.stats.belief.spread_abroad
        };
        for (against, with) in [(at_home(0.0), at_home(1.0)), (abroad(0.0), abroad(1.0))] {
            assert!(against > 0 && with as f32 > 1.4 * against as f32, "{against} against {with}");
        }
        let mut w = world(1, 2, Taboo::BigGame);
        assert_eq!(resonance(&w, w.sim(0), 1), 1.0, "a faith that teaches nothing");
        teach(&mut w, 1.0, &[0]);
        teach(&mut w, 0.0, &[1]);
        assert_eq!((resonance(&w, w.sim(0), 1), resonance(&w, w.sim(1), 1)), (AGREES, DISAGREES));
    }

    #[test]
    fn what_a_faith_forbids_reads_as_plain_words() {
        let rules = Taboo::ALL.map(Taboo::rule);
        assert_eq!(rules, ["forbids big game", "forbids small game", "forbids wild plants", "keeps sacred groves untouched", "forbids beer"]);
    }

    #[test]
    fn what_a_faith_teaches_reads_as_plain_words() {
        let mut f = FaithInfo { id: 1, taboo: Taboo::Plants, tribe: 0, founded: 0, from: None, tenets: [None; culture::COUNT], scripture: None, cult: None, land: None, jealous: false, merged: None, also: Vec::new(), known: [0.0; 4], role: None };
        assert_eq!(describe_tenets(&f), "");
        (f.tenets[culture::POLYGYNY], f.tenets[culture::SPARE_WOMEN], f.tenets[culture::HARSHNESS]) = (Some(0.1), Some(0.8), Some(0.5));
        assert_eq!(describe_tenets(&f), "monogamy, mercy to women, measured justice");
        (f.tenets[culture::POLYGYNY], f.tenets[culture::FEROCITY], f.tenets[culture::ANCESTORS]) = (Some(1.0), Some(0.9), Some(0.7));
        assert_eq!(describe_tenets(&f), "polygyny, fierce war, mercy to women, measured justice, reverence for ancestors");
        let all: std::collections::BTreeSet<&str> = TEACHINGS.iter().flatten().copied().collect();
        assert_eq!(all.len(), 3 * culture::COUNT, "each reads differently");
        f.tenets = [None; culture::COUNT];
        f.tenets[culture::HEREDITARY] = Some(0.9);
        assert_eq!(describe_tenets(&f), "hereditary bondage");
        f.tenets[culture::HEREDITARY] = Some(0.1);
        assert_eq!(describe_tenets(&f), "free-born children");
        let mut w = world(1, 2, Taboo::BigGame);
        for on in [true, false] {
            w.cfg.bondage = on;
            assert_eq!(open_customs(&w).contains(&culture::HEREDITARY), on);
        }
    }

    /// Fingerprints without any of this, taken again when intelligence took the
    /// place of food skill.
    #[test]
    fn without_belief_the_world_is_as_it_was() {
        // Taken again when crime came to be rarer; without crime they had not changed.
        // Taken again when courts came to bring prestige and a second priest or scribe; without either they had not changed.
        for (seed, before) in [(7, 0xf9d20f0du32), (11, 0xd83a7367)] {
            let cfg = Config { years: 40, belief: false, writing: false, urbanisation: false, advanced_tech: false, warbands: false, bondage: false, castes: false, tongues: false, trade: false, bandits: false, guilds: false, ..Config::flat().lawful() };
            let mut w = World::new(cfg, seed);
            for _ in 0..40 * 12 {
                w.step_month();
            }
            assert_eq!(w.fingerprint(), before, "seed {seed}");
            assert!(w.faiths.is_empty() && w.sims.iter().all(|s| s.faith == NO_FAITH && s.norms[TABOO] == 0.0 && s.norms[FAITH] == 0.0));
            assert!(w.land.sacred.iter().all(Option::is_none) && w.land.monument.iter().all(Option::is_none));
        }
    }

    #[test]
    fn a_world_with_beliefs_keeps_its_books_and_repeats() {
        for on in [true, false] {
            let run = || {
                let mut w = World::new(Config { years: 25, specialists: on, ..Config::flat() }, 3);
                for _ in 0..25 * 12 {
                    w.step_month();
                    for m in w.land.monument.iter().flatten() {
                        assert!(m.progress > 0.0 && m.progress <= 1.0);
                    }
                    assert!(w.population().all(|s| s.faith > 0 && s.faith as usize <= w.faiths.len() && s.starvation.is_finite() && s.store > -1e-4));
                }
                w
            };
            let (a, b) = (run(), run());
            assert_eq!(a.fingerprint(), b.fingerprint());
            assert!(a.stats.belief.rituals > 0 && a.stats.belief.offerings > 0.0);
        }
    }

    // ---- Reform, persecution, holy war and mercy ----

    fn seed(w: &mut World, seed: u64) {
        w.belief_rng = rand::SeedableRng::seed_from_u64(seed);
    }

    /// Another faith, which teaches nothing.
    fn other_faith(w: &mut World) -> u32 {
        super::add(w, 9, Taboo::Plants, None, [None; culture::COUNT])
    }

    /// A tribe taught mild justice, and an aggrieved head with ten people who are
    /// at odds with that as far as `view` says. Returns the head and the rest.
    fn unrest(view: f32, devotion: f32, grievance: f32) -> (World, Vec<SimId>) {
        let (mut w, m) = chiefdom(40, 0.8);
        w.tribe.cohesion = 0.9;
        for (k, stance) in [(culture::POLYGYNY, 0.0), (culture::HARSHNESS, 0.0), (culture::INNOVATION, 0.5)] {
            w.faiths[0].tenets[k] = Some(stance);
        }
        for &id in &m {
            let s = w.sim_mut(id);
            (s.norms, s.mother, s.father, s.partner) = ([0.5; culture::COUNT], None, None, None);
            (s.norms[culture::POLYGYNY], s.norms[culture::HARSHNESS]) = (0.0, 0.0);
            s.traits.set(Trait::Loyalty, 100.0);
        }
        for &id in &m[2..12] {
            (w.sim_mut(id).patron, w.sim_mut(id).norms[culture::HARSHNESS]) = (Some(m[1]), view);
        }
        let s = w.sim_mut(m[1]);
        (s.norms[culture::HARSHNESS], s.norms[FAITH], s.grievance) = (view, devotion, grievance);
        (w, m)
    }

    #[test]
    fn a_devout_dissenter_with_people_behind_them_reforms_the_faith() {
        let (mut w, m) = unrest(0.9, 0.9, 1.0);
        while w.stats.belief.reforms == 0 {
            reform_stage(&mut w);
        }
        let new = w.sim(m[1]).faith;
        assert_eq!((new, w.faiths.len(), w.faiths[1].from, w.stats.belief.schisms), (2, 2, Some(1), 0));
        let faith = &w.faiths[1];
        assert!(count(faith) > MIN_TENETS && faith.tenets[FAITH].is_none());
        assert!(faith.tenets[culture::HARSHNESS].unwrap() >= 0.9, "their own view of what they quarrelled over");
        assert_eq!(faith.tenets[culture::INNOVATION], Some(0.5), "and the rest as it was");
        let converts = m[2..12].iter().filter(|&&id| w.sim(id).faith == new).count();
        assert!(converts > 5, "{converts}");
        assert!(w.sim(m[0]).faith == 1 && m[12..].iter().all(|&id| w.sim(id).faith == 1), "nobody else");
        assert_eq!(w.sim(m[1]).patron, None);
        let news = w.chronicle.last().unwrap();
        assert_eq!((news.rank, news.text.clone()), (3, format!("{} broke with the faith of the {} and began preaching a new way", person(m[1]), people(w.tribe.id))));
        // Nobody breaks with a faith that young.
        (w.tribe.faith, w.sim_mut(m[1]).norms[culture::HARSHNESS], w.sim_mut(m[1]).grievance) = (new, 0.0, 1.0);
        let still = w.belief_rng.clone();
        reform_stage(&mut w);
        assert!(w.belief_rng == still);
    }

    #[test]
    fn the_content_the_lukewarm_and_those_who_agree_reform_nothing() {
        for (view, devotion, grievance) in [(0.9, 0.9, 0.0), (0.9, 0.5, 1.0), (0.1, 0.9, 1.0)] {
            let (mut w, _) = unrest(view, devotion, grievance);
            let fresh = w.belief_rng.clone();
            reform_stage(&mut w);
            assert!(w.belief_rng == fresh, "not so much as a chance: {view} {devotion} {grievance}");
        }
        // Nor anyone who has nobody to hear them, and is no priest.
        let (mut w, m) = unrest(0.9, 0.9, 1.0);
        m[2..12].iter().for_each(|&id| w.sim_mut(id).patron = None);
        let fresh = w.belief_rng.clone();
        reform_stage(&mut w);
        assert!(w.belief_rng == fresh);
        specialists::take_on(&mut w, m[0], m[1], Role::Priest);
        reform_stage(&mut w);
        assert!(w.belief_rng != fresh, "a priest is heard");
    }

    #[test]
    fn a_band_at_odds_with_what_its_faith_teaches_may_found_its_own() {
        let schisms = |view: f32| {
            let split = |s: &u64| {
                let mut w = world(1, 10, Taboo::BigGame);
                seed(&mut w, *s);
                w.activate(0);
                for k in [culture::POLYGYNY, culture::FEROCITY, culture::HARSHNESS] {
                    w.faiths[0].tenets[k] = Some(0.2);
                }
                let mut band = Tribe::new(7, w.tribe.election);
                band.members = w.tribe.members.split_off(5);
                band.customs = [view; culture::COUNT];
                (band.customs[FAITH], band.customs[TABOO]) = (0.0, 0.0);
                part_ways(&mut w, &mut band);
                band.faith != 1
            };
            (0..100u64).filter(split).count()
        };
        assert!((25..45).contains(&schisms(0.8)));
        assert_eq!(schisms(0.3), 0);
    }

    #[test]
    fn the_freed_may_found_a_faith_of_free_born_children() {
        let founded = |freed: bool| {
            let born = |s: &u64| {
                let mut w = world(1, 14, Taboo::BigGame);
                seed(&mut w, *s);
                w.tribes[0].customs[culture::HEREDITARY] = 0.9;
                let founder = w.tribes[0].members[0];
                liberation_faith(&mut w, 0, founder, freed);
                if w.stats.belief.liberation_faiths == 0 {
                    assert_eq!((w.faiths.len(), w.tribes[0].faith), (1, 1));
                    return false;
                }
                let f = &w.faiths[1];
                assert!(count(f) >= MIN_TENETS && f.from == Some(1) && f.taboo != Taboo::BigGame);
                assert_eq!(f.tenets[culture::HEREDITARY] == Some(FREE_BORN), freed);
                assert_eq!(describe_tenets(f).contains("free-born children"), freed);
                assert!(w.tribes[0].faith == 2 && w.sims.iter().all(|s| s.faith == 2));
                assert!(w.chronicle.last().unwrap().text.contains("a faith of their own"));
                true
            };
            (0..100u64).filter(born).count()
        };
        let (freed, outcast) = (founded(true), founded(false));
        assert!((38..62).contains(&freed) && (10..32).contains(&outcast), "{freed}, {outcast}");
    }

    #[test]
    fn devout_people_seldom_marry_outside_their_faith() {
        let weddings = |theirs: u32, devotion: f32| {
            let mut total = 0;
            for s in 0..40 {
                let mut w = world(1, 20, Taboo::BigGame);
                seed(&mut w, s);
                w.activate(0);
                for (i, id) in w.tribe.members.clone().into_iter().enumerate() {
                    let s = w.sim_mut(id);
                    (s.sex, s.partner, s.wives, s.faith) = if i % 2 == 0 { (crate::sim::Sex::Male, None, vec![], 1) } else { (crate::sim::Sex::Female, None, vec![], theirs) };
                    (s.mother, s.father, s.norms[FAITH]) = (None, None, devotion);
                    s.traits.set(Trait::Attractiveness, 50.0);
                    s.traits.set(Trait::Libido, 50.0);
                }
                // One suit each, so that nobody can look further.
                w.tribe.members.truncate(2);
                w.tribe.customs[culture::POLYGYNY] = 0.0;
                life::mating_stage(&mut w);
                total += w.tribe.members.iter().filter(|&&id| w.sim(id).partner.is_some()).count() / 2;
            }
            total
        };
        let (own, lukewarm, devout) = (weddings(1, 1.0), weddings(2, 0.0), weddings(2, 1.0));
        assert_eq!((own, lukewarm), (40, 40));
        assert!((10..28).contains(&devout), "{devout} of 40");
    }

    /// A tribe with a devout chief and ten people of another faith, leaned on
    /// for some years. Returns it and those ten.
    fn persecuted(harshness: f32, chief: f32, theirs: f32) -> (World, Vec<SimId>) {
        let (mut w, m) = chiefdom(40, 0.8);
        let other = other_faith(&mut w);
        w.tribe.customs[culture::HARSHNESS] = harshness;
        w.sim_mut(m[0]).norms[FAITH] = chief;
        for &id in &m[20..30] {
            let s = w.sim_mut(id);
            (s.faith, s.norms[FAITH], s.partner, s.store) = (other, theirs, None, 0.0);
            s.traits.set(Trait::Tradition, 100.0 * theirs);
        }
        w.sim_mut(m[20]).store = 40.0;
        for month in 0..240 {
            w.month = month;
            persecution_stage(&mut w);
        }
        (w, m[20..30].to_vec())
    }

    #[test]
    fn a_devout_and_harsh_chief_leans_on_other_faiths() {
        for (harshness, chief) in [(0.4, 1.0), (0.9, 0.5)] {
            let (w, _) = persecuted(harshness, chief, 0.5);
            assert!(w.stats.belief.persecutions == 0 && w.belief_rng == persecuted(harshness, chief, 0.5).0.belief_rng);
        }
        // Those who care little give in, and nobody is driven out unless custom is harshest.
        let (w, them) = persecuted(0.6, 1.0, 0.0);
        let t = &w.stats.belief;
        assert!(t.persecutions > 5 && t.forced_conversions == t.persecutions && w.exiles.is_empty());
        assert_eq!(them.iter().filter(|&&id| w.sim(id).faith == 1).count() as u32, t.forced_conversions);
        // Those who care pay for it, and hold it against the chief.
        let (w, them) = persecuted(0.7, 1.0, 1.0);
        let t = &w.stats.belief;
        assert!(t.persecutions > 5 && t.forced_conversions == 0 && w.exiles.is_empty());
        let grievance: f32 = them.iter().map(|&id| w.sim(id).grievance).sum();
        assert!((grievance - PERSECUTED * t.persecutions as f32).abs() < 1e-3);
        assert!(them.iter().any(|&id| w.sim(id).beaten_until > 0));
        let food: f32 = w.sims.iter().map(|s| s.store).sum();
        assert!((food - 440.0).abs() < 1e-2, "a fine goes to the chief");
        assert!(w.sims[20..30].iter().all(|s| s.faith == 2));
        // And in the harshest tribes some are driven out.
        let (w, them) = persecuted(0.9, 1.0, 1.0);
        assert!(!w.exiles.is_empty() && w.exiles.iter().all(|x| them.contains(&x.0) && x.1 == w.tribe.id));
        assert!(w.chronicle.iter().any(|e| e.text.contains("for keeping another faith")));
    }

    #[test]
    fn one_faith_holds_back_war_and_defiled_ground_brings_it_on() {
        let mut w = world(2, 10, Taboo::BigGame);
        share_land(&mut w);
        (w.tribes[0].customs[FAITH], w.tribes[1].customs[FAITH]) = (0.8, 0.4);
        assert!((war_drive(&w, 0, 1) - (1.0 - BRETHREN * 0.6) as f64).abs() < 1e-6);
        assert_eq!((war_drive(&w, 0, 1), zeal(&w, 0, 1)), (war_drive(&w, 1, 0), 1.0));
        w.tribes[1].faith = other_faith(&mut w);
        assert_eq!((war_drive(&w, 0, 1), zeal(&w, 0, 1)), (1.0, 1.0));
        // The others take their monument.
        let cell = w.tribes[0].cells[0];
        raise(&mut w, cell, 1);
        taken(&mut w, 1, 0, cell);
        assert_eq!((war_drive(&w, 0, 1), zeal(&w, 0, 1)), (ZEAL_DRIVE, ZEAL_FIGHTS));
        assert_eq!((war_drive(&w, 1, 0), zeal(&w, 1, 0)), (1.0, 1.0), "it is no wrong of theirs");
        w.tribes[0].customs[FAITH] = ZEALOUS - 0.01;
        assert_eq!(war_drive(&w, 0, 1), 1.0, "too few care");
        w.tribes[0].customs[FAITH] = 0.8;
        w.month = WRATH_LASTS;
        w.relations.clear();
        assert_eq!(war_drive(&w, 0, 1), 1.0, "it is forgotten");
        month(&mut w);
        assert!(w.holy_wrath.is_empty());
        w.shift_relation(0, w.tribes[1].id, HATED);
        assert_eq!(war_drive(&w, 0, 1), ZEAL_DRIVE, "or hatred will do");
        w.cfg.belief = false;
        assert_eq!((war_drive(&w, 0, 1), zeal(&w, 0, 1)), (1.0, 1.0));
    }

    #[test]
    fn a_priest_makes_peace_between_peoples_of_their_faith() {
        let calmed = |priest: bool, faith: u32, relation: f32| {
            let mut w = world(2, 10, Taboo::BigGame);
            w.cfg.specialists = true;
            other_faith(&mut w);
            w.tribes[1].faith = faith;
            let id = w.tribes[0].members[1];
            w.sim_mut(id).role = priest.then_some(Role::Priest);
            w.shift_relation(0, 1, relation);
            (0..60).for_each(|_| mediate(&mut w));
            assert!((w.relation(0, 1) - relation - TRUCE * w.stats.belief.truces_brokered as f32).abs() < 1e-5);
            w.stats.belief.truces_brokered
        };
        assert_eq!(calmed(true, 1, -0.2), 1, "until they are no longer at odds");
        assert_eq!([calmed(false, 1, -0.2), calmed(true, 2, -0.2), calmed(true, 1, 0.0)], [0; 3]);
    }

    #[test]
    fn the_devout_would_rather_not_own_their_own() {
        let mut w = world(2, 6, Taboo::BigGame);
        let (captor, captive) = (w.tribes[0].members[0], w.tribes[1].members[0]);
        let spared = |w: &mut World| (0..400).filter(|_| spares_captive(w, captor, captive)).count();
        assert!((160..240).contains(&spared(&mut w)));
        w.sim_mut(captor).norms[FAITH] = SPARES - 0.01;
        assert_eq!(spared(&mut w), 0);
        w.sim_mut(captor).norms[FAITH] = 1.0;
        w.sim_mut(captive).faith = 2;
        assert_eq!(spared(&mut w), 0);
    }

    #[test]
    fn heads_resist_an_unbeliever_and_accept_whom_the_priests_bless() {
        let (mut w, m) = chiefdom(20, 0.8);
        w.sim_mut(m[1]).norms[FAITH] = 0.9;
        let resist = |w: &World| resistance(w, w.sim(m[1]), w.sim(m[2]));
        assert_eq!(resist(&w), 0.0, "no priest to bless them");
        specialists::take_on(&mut w, m[0], m[5], Role::Priest);
        assert!(resist(&w) < -0.2);
        w.sim_mut(m[1]).faith = 2;
        assert!(resist(&w) > 0.2);
        w.sim_mut(m[2]).faith = 2;
        assert_eq!(resist(&w), 0.0, "nobody minds their own faith");
        w.sim_mut(m[2]).faith = 1;
        w.tribe.customs[FAITH] = 0.2;
        assert_eq!(resist(&w), 0.0, "nor do people who care little");
    }

    #[test]
    fn the_dead_are_remembered_at_the_rites_of_the_faith() {
        let (mut w, _) = chiefdom(30, 0.8);
        w.cfg.ancestors = true;
        w.tribe.customs[culture::ANCESTORS] = 0.8;
        let (dead, faith) = (crate::ancestors::after_rites(&w), after_rites(&w));
        let both = crate::ancestors::after_all_rites(&w);
        assert!(both > dead * faith + 0.01 && both < dead.min(faith), "{both}");
        w.tribe.customs[culture::ANCESTORS] = 1.0;
        assert!(crate::ancestors::after_all_rites(&w) <= crate::ancestors::after_rites(&w), "faith never saves time");
        w.tribe.customs[FAITH] = 0.0;
        assert_eq!(crate::ancestors::after_all_rites(&w), crate::ancestors::after_rites(&w), "with no rites to join, it all falls on them");
    }

    #[test]
    fn nobody_craves_what_their_faith_forbids() {
        let mut w = world(1, 4, Taboo::BigGame);
        w.activate(0);
        let id = w.tribe.members[0];
        w.tribe.customs[culture::RICH_FOOD] = 1.0;
        w.sim_mut(id).norms[culture::RICH_FOOD] = 1.0;
        let wants = crate::diet::wild_wants(&w, id);
        assert!(wants[wild::BIG] == 1.0 && wants[wild::SMALL] > 1.3);
        w.faiths[0].taboo = Taboo::Grove;
        assert_eq!(crate::diet::wild_wants(&w, id)[wild::BIG], wants[wild::SMALL]);
    }

    /// Everything else on, and belief off: it draws nothing and does nothing.
    #[test]
    fn switched_off_belief_never_draws() {
        let mut w = World::new(Config { years: 40, farming_tribes: 4, belief: false, ..Config::flat() }, 5);
        let fresh = w.belief_rng.clone();
        w.run();
        assert!(w.belief_rng == fresh, "no draws");
        assert_eq!(format!("{:?}", w.stats.belief), format!("{:?}", Tally::default()));
        assert!(w.holy_wrath.is_empty() && w.faiths.is_empty() && w.sims.iter().all(|s| s.faith == NO_FAITH));
    }

    /// Two faiths, of which the second broke with the first over harshness, and a prophet at odds with the first.
    fn torn(second: f32) -> (World, Vec<SimId>) {
        let (mut w, m) = chiefdom(30, 0.8);
        w.cfg.many_gods = true;
        w.faiths[0].tenets[culture::HARSHNESS] = Some(0.1);
        let mut other = w.faiths[0].clone();
        (other.id, other.from, other.tenets[culture::HARSHNESS]) = (2, Some(1), Some(second));
        w.faiths.push(other);
        for &id in &m[1..4] {
            w.sim_mut(id).faith = 2;
        }
        w.sim_mut(m[5]).norms[culture::HARSHNESS] = 0.9;
        w.sim_mut(m[5]).bent = Default::default();
        w.tribe.gods = pantheon::gods_among(&w, &m);
        (w, m)
    }

    #[test]
    fn a_prophet_joins_those_who_broke_with_the_old_faith_before_if_they_speak_for_them() {
        let went = |second: f32| {
            let (mut w, m) = torn(second);
            let old = w.faiths[0].clone();
            (0..200).filter(|_| kindred(&mut w, m[5], &old) == Some(2)).count()
        };
        let (w, m) = torn(0.9);
        let own = dissent(&wants(&w, w.sim(m[5])), &w.faiths[0]);
        assert!(own > DISSENT, "{own}");
        assert!(went(0.9) > 150 && went(0.12) < 60, "{} and {}", went(0.9), went(0.12));
        // Those who follow them may come along.
        let (mut w, m) = torn(0.9);
        w.sim_mut(m[6]).patron = Some(m[5]);
        w.sim_mut(m[6]).traits.set(Trait::Loyalty, 100.0);
        let old = w.faiths[0].clone();
        join(&mut w, m[5], &old, 2);
        assert_eq!((w.sim(m[5]).faith, w.faiths.len(), w.stats.pantheon.joined, w.stats.belief.reforms), (2, 2, 1, 0));
        assert!(w.chronicle.last().unwrap().text.contains("found what they were looking for"));
        w.cfg.many_gods = false;
        assert_eq!(kindred(&mut w, m[7], &old), None);
    }

    #[test]
    fn a_child_keeps_the_faith_of_a_parent_who_died() {
        for many in [true, false] {
            let mut w = world(1, 12, Taboo::BigGame);
            w.cfg.many_gods = many;
            w.faiths.push(FaithInfo { id: 2, jealous: true, ..w.faiths[0].clone() });
            let m = w.tribes[0].members.clone();
            (w.sim_mut(m[2]).mother, w.sim_mut(m[2]).father, w.sim_mut(m[2]).age) = (Some(m[0]), Some(m[1]), 100);
            for id in [m[0], m[2]] {
                w.sim_mut(id).faith = 2;
            }
            w.sim_mut(m[0]).alive = false;
            w.tribes[0].members.retain(|&x| x != m[0]);
            w.activate(0);
            come_round(&mut w);
            assert_eq!(w.sim(m[2]).faith, if many { 2 } else { 1 });
        }
    }

    #[test]
    fn only_those_who_change_their_first_god_have_given_in() {
        let mut leaned = 0;
        for seed in 0..40 {
            let (mut w, m) = chiefdom(30, 1.0);
            (w.cfg.many_gods, w.pantheon_rng) = (true, rand::SeedableRng::seed_from_u64(seed));
            w.belief_rng = rand::SeedableRng::seed_from_u64(seed);
            w.faiths.push(FaithInfo { id: 2, ..w.faiths[0].clone() });
            w.tribe.customs[culture::HARSHNESS] = 0.7;
            w.sim_mut(m[0]).norms[FAITH] = 1.0;
            w.sim_mut(m[4]).faith = 2;
            w.sim_mut(m[4]).norms[FAITH] = 0.0;
            for _ in 0..60 {
                persecution_stage(&mut w);
            }
            leaned += w.stats.pantheon.taken_up.iter().sum::<u32>();
            assert_eq!(w.stats.belief.forced_conversions, (w.sim(m[4]).faith == 1) as u32);
        }
        assert!(leaned > 0);
    }

    #[test]
    fn a_new_people_spares_the_holy_places_of_all_its_gods() {
        let mut w = world(1, 40, Taboo::BigGame);
        w.cfg.many_gods = true;
        w.faiths.push(FaithInfo { id: 2, ..w.faiths[0].clone() });
        let group: Vec<SimId> = w.tribes[0].members[..12].to_vec();
        for &id in &group {
            pantheon::turn(&mut w, id, 2, Cause::Trade);
        }
        let cell = w.tribes[0].cells[0];
        raise(&mut w, cell, 2);
        let new = crate::outcasts::found_free(&mut w, 0, &group, &[cell]);
        let t = w.tribes.iter().find(|t| t.id == new).unwrap();
        assert!(pantheon::theirs(t, 2) && w.stats.belief.desecrated == 0 && w.holy_wrath.is_empty());
    }

    #[test]
    fn wages_are_kept_back_from_a_rite_in_whatever_order_people_come() {
        let (mut w, mut m) = chiefdom(30, 0.8);
        w.cfg.household_stores = true;
        w.month = 3;
        for &id in &m {
            (w.sim_mut(id).store, w.sim_mut(id).partner) = (0.0, None);
        }
        specialists::take_on(&mut w, m[0], m[5], Role::Fighter);
        let wages = specialists::wage(&w, m[5]);
        assert!(wages > 0.0);
        // A month's food and the wages, with nothing over for the god.
        let needs = vec![1.0; m.len()];
        w.sim_mut(m[0]).store = HELD_BACK + wages;
        m.reverse();
        let leaders: Vec<usize> = (0..m.len()).collect();
        let mut alloc = vec![1.0; m.len()];
        hold_rite(&mut w, &m, &needs, &leaders, &mut alloc);
        assert!((w.sim(m[29]).store - HELD_BACK - wages).abs() < 1e-5, "{}", w.sim(m[29]).store);
        w.sim_mut(m[29]).store += 50.0;
        hold_rite(&mut w, &m, &needs, &leaders, &mut alloc);
        assert!(w.sim(m[29]).store < HELD_BACK + wages + 50.0, "there was a rite to give to");
    }
}
