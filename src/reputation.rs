//! Names: who is known for sound wares and a kept word, where, and for what else.
//!
//! Whoever sells something has **a name** among each people that knows of them, from as bad as can be to
//! as good. So have craft guilds and merchant houses, whoever is in them, and whole peoples.
//! It is made of what they did: honest wares and debts paid back make it slowly, and one bad deal costs
//! a good deal of it.
//!
//! **Bad wares.** The greedy, most of all when they are hard up and have no name to lose, pass off bad copper,
//! blunt tools, sour beer or short measure. What the buyer is out by, they keep. Peoples who weigh
//! things alike do it less, and so do those in a guild, which has a name of its own to lose.
//! Not everyone who is cheated finds out: smiths know bad metal, and who can weigh knows short weight.
//!
//! Whoever does find out sends to have it made good. The seller pays, or **brushes them off**, and
//! some send the messenger away with contempt. If they live under the same chief, the chief may make them
//! pay. If anyone among the buyer's people can write, it is **written down**, and carried to the
//! seller's own people. Such complaints pile up and are never forgotten, not even after the seller is dead.
//!
//! **Word travels** with those who trade: whoever comes to another people tells what is said of whom at home, and
//! more of it where there are taverns to sit in or letters to carry. So someone with a ruined name can start
//! again far enough off, until somebody comes by who has heard of them.
//!
//! A name matters for what a house gets for its wares, what it and innkeepers lend and to whom, and who
//! people would have lead them; peoples who broke their word are less trusted to swear another. From those with
//! a name that is bad enough nobody buys: **a boycott**. Guilds fine those of theirs who
//! cheat, and throw out the worst. When someone dies their eldest child has half of their name.
//!
//! With `--no-reputation` wares are always sound and nobody keeps count. Rolls are on `World::reputation_rng`.

use crate::banking::{self, Holder};
use crate::civic;
use crate::genes::Trait;
use crate::guilds::{self, GuildKind};
use crate::publicworks;
use crate::sim::{Sim, SimId};
use crate::tech::{self, Tech};
use crate::vice::Trade;
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, World, people, person};
use crate::writing;
use rand::Rng;

/// Deals below this, in months of food, are nothing to talk about.
const SMALL: f32 = 0.15;
/// Chance that the most grasping cheat, how much more when they have nothing left, and how much less with the best of names,
/// where both sides weigh things alike, and for being in a guild. A house lives off the difference, answers to no guild and
/// knows its way around a pair of scales: how much more it does.
const CHEATS: f32 = 0.2;
const MARGIN: f32 = 5.0;
/// Ambition that generosity doesn't hold back, 0 to 1, from which anyone cheats, and at which they do whenever they can.
const TEMPTED: f32 = 0.2;
const GRASPING: f32 = 0.7;
/// Months of food that are worth a letter, if the messenger was treated well enough.
const WORTH_A_LETTER: f32 = 0.4;
const HARD_UP: f32 = 0.6;
const TO_LOSE: f32 = 0.8;
const WEIGHED: f32 = 0.5;
const WATCHED: f32 = 0.6;
/// Share of what was paid that the buyer is out by.
const SHORT: f32 = 0.35;
/// Chance that a buyer finds out, and that one does who knows metal or can weigh things.
const FOUND_OUT: f64 = 0.45;
const KNOWS_BETTER: f64 = 0.85;

/// Chance that a seller of middling character brushes them off, what the greediest add, what the rich and mighty add, and
/// what the most generous leave out; and that one who does insults the messenger.
const BRUSHED_OFF: f32 = 0.35;
const GREEDY: f32 = 0.5;
const MIGHTY: f32 = 0.2;
const KIND: f32 = 0.4;
const SCORN: f64 = 0.4;
/// Coin from which someone thinks they can afford it.
const RICH: f32 = 20.0;
/// Chance that a chief they both live under makes them pay.
const JUDGED: f64 = 0.5;

/// What a sound deal is worth to a name, for each month of food in it and at most, what being cheated costs it, what being
/// brushed off does on top, and what is left of the harm if it was made good.
const SOUND: f32 = 0.01;
const MOST_AT_ONCE: f32 = 0.03;
const CHEATED: f32 = 0.2;
const REFUSED: f32 = 0.15;
const MADE_GOOD: f32 = 0.25;
/// What a written complaint costs it at home, where the letter is read out.
const READ_OUT: f32 = 0.12;
/// How much of what someone does goes to the name of their guild, and how much of the
/// guild's name they have to begin with.
const SHARED: f32 = 0.35;
const VOUCHED: f32 = 0.5;
/// What paying back and not paying back does to a debtor, and what a conviction does.
const PAID_BACK: f32 = 0.03;
const DEFAULTED: f32 = 0.25;
const CONVICTED: f32 = 0.15;
/// What breaking a sworn word does to a people's name everywhere.
const OATHBREAKER: f32 = 0.5;

/// Name at which nobody buys any more, and at which they do again.
const SHUNNED: f32 = -0.45;
const TAKEN_BACK: f32 = -0.25;
/// How much more a house with the best of names gets for its wares.
const PRICE: f32 = 0.15;
/// How far strangers are trusted with a loan, next to people whose name is known and neither good nor bad.
const STRANGER: f32 = 0.7;
const MOST_TRUSTED: f32 = 1.5;
/// How far a good name keeps suspicion off someone, and a bad one draws it.
const SUSPICION: f32 = 0.5;

/// How far what is said in one place takes hold in the next each time someone comes by, with taverns, and with
/// letters; what is left of a tale in the telling; and how much of everything is forgotten each month.
const TOLD: f32 = 0.05;
const OVER_BEER: f32 = 0.05;
const BY_LETTER: f32 = 0.05;
const RETOLD: f32 = 0.8;
const FORGOTTEN: f32 = 1.0 / 240.0;
/// What is too little to remember.
const NOTHING: f32 = 0.002;

/// Complaints from which someone is notorious, and those after which a guild throws them out, or times they were caught
/// where nobody writes.
const NOTORIOUS: u32 = 4;
const THROWN_OUT: u32 = 3;
const CAUGHT_OUT: u32 = 6;
/// What watered beer costs the name of whoever sells it, next to bad wares, and what an evening of good beer adds to it.
const WATERED: f32 = 0.4;
const GOOD_BEER: f32 = 0.005;
/// Name at home from which a guild fines someone, the monthly chance of it, and how much.
const DISGRACE: f32 = -0.2;
const FINES: f64 = 0.1;
const FINE: f32 = 0.3;
/// Share of a name that is left to an heir.
const INHERITED: f32 = 0.5;
/// Name and deals from which a house is famous for its honesty.
const FAMED: f32 = 0.6;
const PROVEN: u32 = 30;

/// Most people the live view tells of.
const MOST_TOLD: u32 = 40;

/// Who has a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Who {
    Person(SimId),
    /// A guild or merchant house, by its place in `World::guilds`.
    Guild(u32),
    People(u32),
}

/// What each people says of someone. Few ever have a name with more than a handful, and
/// everyone's is gone through whenever two peoples meet, so it is a list, by people.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said(Vec<(u32, f32)>);

impl Said {
    pub fn get(&self, tribe: u32) -> Option<f32> {
        self.0.iter().find(|x| x.0 == tribe).map(|x| x.1)
    }

    /// What a people says, nothing so far if it is new to them.
    fn entry(&mut self, tribe: u32) -> &mut f32 {
        let at = self.0.partition_point(|x| x.0 < tribe);
        if self.0.get(at).is_none_or(|x| x.0 != tribe) {
            self.0.insert(at, (tribe, 0.0));
        }
        &mut self.0[at].1
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// All that is said, in the order of the ids of those who say it.
    pub fn values(&self) -> impl Iterator<Item = &f32> {
        self.0.iter().map(|x| &x.1)
    }
}

/// What is known of someone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Name {
    /// By the people who say so, from -1 to 1.
    pub said: Said,
    pub deals: u32,
    /// Times they were found out, complaints that were written down, and messengers sent away.
    pub caught: u32,
    pub complaints: u32,
    pub scorned: u32,
    /// What they are known to have passed off.
    pub wares: &'static str,
    /// Those who buy nothing from them.
    pub shunned_by: Vec<u32>,
    pub famed: bool,
    pub last: u32,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub deals: u32,
    /// Deals in which someone was cheated, what they were out by, and those that were found out.
    pub cheated: u32,
    pub kept: f64,
    pub found: u32,
    pub by_houses: u32,
    /// Evenings on which the beer was watered.
    pub watered: u32,
    pub made_good: u32,
    pub ordered: u32,
    pub brushed_off: u32,
    pub scorned: u32,
    pub complaints: u32,
    pub boycotts: u32,
    pub fined: u32,
    pub expelled: u32,
    pub defaults: u32,
    /// The most complaints written against anyone, who it was, whether as head of a house, and what for.
    pub most: u32,
    pub worst: Option<(SimId, bool, &'static str)>,
    /// Caravans of houses with a good and a bad name at home, and what they made.
    pub good: (u32, f64),
    pub bad: (u32, f64),
}

pub fn on(world: &World) -> bool {
    world.cfg.reputation && guilds::on(world)
}

// ---- What is said of whom ----

/// What a people has heard of someone, if anything.
fn heard(world: &World, tribe: u32, who: Who) -> Option<f32> {
    world.names.get(&who).and_then(|n| n.said.get(tribe))
}

/// What a people thinks of someone, -1 to 1: by their own name and by that of the guild they are in.
pub(crate) fn name(world: &World, tribe: u32, id: SimId) -> f32 {
    let guild = guilds::of(world, id).and_then(|g| heard(world, tribe, Who::Guild(g as u32)));
    match (heard(world, tribe, Who::Person(id)), guild) {
        (Some(own), Some(g)) => own + (1.0 - own.abs()) * SHARED * g,
        (Some(own), None) => own,
        (None, Some(g)) => VOUCHED * g,
        (None, None) => 0.0,
    }
}

pub(crate) fn of_house(world: &World, tribe: u32, house: u32) -> f32 {
    heard(world, tribe, Who::Guild(house)).unwrap_or(0.0)
}

fn note(world: &mut World, tribe: u32, who: Who, by: f32) {
    let month = world.month;
    let n = world.names.entry(who).or_default();
    n.last = month;
    let x = n.said.entry(tribe);
    // The better or worse it is already, the less there is to add.
    *x = (*x + by * if *x * by > 0.0 { 1.0 - x.abs() } else { 1.0 }).clamp(-1.0, 1.0);
}

/// The same for someone and, by a part of it, for their guild; or for a house and its master.
fn both(world: &mut World, tribe: u32, seller: SimId, house: Option<u32>, by: f32) {
    if let Some(h) = house {
        note(world, tribe, Who::Guild(h), by);
        note(world, tribe, Who::Person(seller), SHARED * by);
        return;
    }
    note(world, tribe, Who::Person(seller), by);
    if let Some(g) = guilds::of(world, seller) {
        note(world, tribe, Who::Guild(g as u32), SHARED * by);
    }
}

/// Whether nobody of a people buys from someone, or from their house.
pub(crate) fn shunned(world: &World, tribe: u32, seller: SimId, house: Option<u32>) -> bool {
    on(world) && [Some(Who::Person(seller)), house.map(Who::Guild)].into_iter().flatten().any(|w| world.names.get(&w).is_some_and(|n| n.shunned_by.contains(&tribe)))
}

/// What a house gets for its wares from a people, next to one nobody has heard of.
pub(crate) fn terms(world: &World, tribe: u32, house: u32) -> f32 {
    if on(world) { 1.0 + PRICE * of_house(world, tribe, house) } else { 1.0 }
}

/// How much more, or less, anyone of a people would lend someone for their name.
pub(crate) fn trusted(world: &World, tribe: u32, id: SimId) -> f32 {
    if !on(world) {
        return 1.0;
    }
    let known = heard(world, tribe, Who::Person(id)).is_some() || guilds::of(world, id).is_some_and(|g| heard(world, tribe, Who::Guild(g as u32)).is_some());
    // Strangers are, less than those one has grown up with.
    if !known && world.sim(id).tribe != tribe { STRANGER } else { (1.0 + name(world, tribe, id)).clamp(0.0, MOST_TRUSTED) }
}

/// How much more, or less, people of the active tribe would like someone to lead for it.
pub(crate) fn regard(world: &World, id: SimId) -> f32 {
    if on(world) { 0.25 * name(world, world.tribe.id, id) } else { 0.0 }
}

/// How readily someone of the active tribe is suspected of a theft, next to anyone else.
pub(crate) fn suspicion(world: &World, id: SimId) -> f32 {
    if on(world) { 1.0 - SUSPICION * name(world, world.tribe.id, id) } else { 1.0 }
}

/// How ready a people is to swear anything with another, for how that one has kept its word.
pub(crate) fn good_faith(world: &World, a: u32, b: u32) -> f32 {
    if !on(world) {
        return 1.0;
    }
    let of = |x: u32, by: u32| 1.0 + heard(world, by, Who::People(x)).unwrap_or(0.0);
    (of(a, b) * of(b, a)).max(0.0)
}

// ---- Wares ----

/// How far someone would go for a gain, 0 to 1.
pub(crate) fn grasp(s: &Sim) -> f32 {
    let grasping = s.t(Trait::Ambition) / 100.0 * (1.0 - s.t(Trait::Generosity) / 100.0);
    ((grasping - TEMPTED) / (GRASPING - TEMPTED)).clamp(0.0, 1.0)
}

/// Somebody of the first people sold something worth so many months of food to somebody of the second. They may have
/// cheated. All tribes are in their places.
pub(crate) fn sold(world: &mut World, (seller, house, from): (SimId, Option<u32>, usize), (buyer, to): (SimId, usize), worth: f32, wares: &'static str) {
    if !on(world) || worth < SMALL || seller == buyer || !world.sim(seller).alive || !world.sim(buyer).alive {
        return;
    }
    let (ours, theirs) = (world.tribes[from].id, world.tribes[to].id);
    world.stats.reputation.deals += 1;
    for who in [Some(Who::Person(seller)), house.map(Who::Guild)].into_iter().flatten() {
        world.names.entry(who).or_default().deals += 1;
    }
    let s = world.sim(seller);
    let has = house.map_or(s.coin + s.store, |h| world.guilds[h as usize].coffer);
    let greed = grasp(s);
    let good = name(world, ours, seller).max(name(world, theirs, seller)).max(0.0);
    let weighed = civic::fair_measure(world, from, to) > 1.0;
    let minds = if guilds::of(world, seller).is_some() { WATCHED } else { 1.0 };
    let held = if house.is_some() { MARGIN } else { minds * if weighed { WEIGHED } else { 1.0 } };
    let tempted = CHEATS * greed * (1.0 + HARD_UP / (1.0 + has.max(0.0))) * (1.0 - TO_LOSE * good) * held * publicworks::watched(world, [world.sim(seller).camp, world.sim(buyer).camp]);
    if !world.reputation_rng.gen_bool(tempted.clamp(0.0, 1.0) as f64) {
        both(world, theirs, seller, house, (SOUND * worth).min(MOST_AT_ONCE));
        return;
    }
    let short = take(world, buyer, seller, house, SHORT * worth);
    let t = &mut world.stats.reputation;
    t.cheated += 1;
    t.kept += short as f64;
    t.by_houses += house.is_some() as u32;
    let b = world.sim(buyer).knows;
    let metal = wares.contains("copper") || wares.contains("tin") || wares.contains("iron");
    let knows = weighed || metal && (tech::knows(b, Tech::Copperworking) || tech::knows(b, Tech::Ironworking));
    if world.reputation_rng.gen_bool(if knows { KNOWS_BETTER } else { FOUND_OUT }) {
        found_out(world, (seller, house, from), (buyer, to), short, wares);
    }
}

/// Someone who keeps a tavern in the active tribe poured for these. They may have put water in it.
pub(crate) fn poured(world: &mut World, keeper: SimId, guests: &[SimId], (malt, feeds): (f32, f32)) {
    if !on(world) || guests.is_empty() {
        return;
    }
    let tribe = world.tribe.id;
    let good = name(world, tribe, keeper).max(0.0);
    let tempted = CHEATS * grasp(world.sim(keeper)) * (1.0 - TO_LOSE * good);
    if !world.reputation_rng.gen_bool(tempted.clamp(0.0, 1.0) as f64) {
        note(world, tribe, Who::Person(keeper), GOOD_BEER);
        return;
    }
    world.holdings_mut(keeper).beer += SHORT * malt * guests.len() as f32;
    for &g in guests {
        world.holdings_mut(g).starvation += SHORT * feeds;
    }
    world.stats.reputation.watered += 1;
    if world.reputation_rng.gen_bool(FOUND_OUT) {
        world.stats.reputation.found += 1;
        note(world, tribe, Who::Person(keeper), -WATERED * CHEATED);
        let n = world.names.entry(Who::Person(keeper)).or_default();
        n.caught += 1;
        n.wares = "watered beer";
        shun(world, keeper, None, tribe);
    }
}

/// A short measure leaves its seller some of the buyer's coin or food.
fn take(world: &mut World, buyer: SimId, seller: SimId, house: Option<u32>, sum: f32) -> f32 {
    let s = world.sim_mut(buyer);
    let coin = sum.min(s.coin).max(0.0);
    let food = (sum - coin).min(s.store).max(0.0);
    s.coin -= coin;
    s.store -= food;
    let grain = if banking::on(world) {
        let to = house.map_or(Holder::Person(seller), |h| Holder::House(h as usize));
        banking::move_marks(world, Holder::Person(buyer), to, coin, None);
        if let Some(h) = house {
            world.guilds[h as usize].coffer += coin;
        } else {
            world.holdings_mut(seller).coin += coin;
        }
        food
    } else {
        coin + food
    };
    match house {
        Some(h) => world.guilds[h as usize].larder += grain,
        None => crate::household::put(world, seller, grain),
    }
    coin + food
}

fn label(world: &World, seller: SimId, house: Option<u32>, tribe: u32) -> String {
    match house {
        Some(_) => format!("{}, who heads a merchant house of the {}", person(seller), people(tribe)),
        None => format!("{} of the {}", person(seller), people(world.sim(seller).tribe)),
    }
}

/// Someone saw what they had been sold, and wants it made good.
fn found_out(world: &mut World, (seller, house, from): (SimId, Option<u32>, usize), (buyer, to): (SimId, usize), short: f32, wares: &'static str) {
    let (ours, theirs) = (world.tribes[from].id, world.tribes[to].id);
    world.stats.reputation.found += 1;
    for who in [Some(Who::Person(seller)), house.map(Who::Guild)].into_iter().flatten() {
        let n = world.names.entry(who).or_default();
        n.caught += 1;
        n.wares = wares;
    }
    let s = world.sim(seller);
    let mighty = s.coin >= RICH || house.is_some_and(|h| world.guilds[h as usize].coffer >= RICH) || world.tribes[from].chief == Some(seller);
    let shame = name(world, ours, seller).max(0.0);
    let refuses = BRUSHED_OFF + GREEDY * grasp(s) + if mighty { MIGHTY } else { 0.0 } - KIND * (s.t(Trait::Generosity) - 50.0) / 50.0 - 0.3 * shame;
    if !world.reputation_rng.gen_bool(refuses.clamp(0.02, 0.98) as f64) {
        pay_back(world, seller, house, buyer, short);
        world.stats.reputation.made_good += 1;
        both(world, theirs, seller, house, -MADE_GOOD * CHEATED);
        return;
    }
    // Under one chief there is someone to go to.
    if from == to && world.cfg.crime && world.tribes[from].chief.is_some_and(|c| c != seller) && world.reputation_rng.gen_bool(JUDGED) {
        pay_back(world, seller, house, buyer, short);
        world.stats.reputation.ordered += 1;
        both(world, theirs, seller, house, -CHEATED);
        return;
    }
    world.stats.reputation.brushed_off += 1;
    both(world, theirs, seller, house, -CHEATED - REFUSED);
    violence::resent(world, buyer, seller, 0.15 + (0.05 * short).min(0.35), Cause::Cheated);
    let scorned = world.reputation_rng.gen_bool(SCORN);
    if scorned {
        world.stats.reputation.scorned += 1;
        both(world, theirs, seller, house, -REFUSED);
        if ours != theirs {
            world.shift_relation(ours, theirs, -0.03);
        }
    }
    let writes = world.cfg.writing && world.tribes[to].members.iter().map(|&m| world.sim(m)).any(|s| s.alive && s.is_adult() && writing::literate(s));
    if writes && (scorned || short >= WORTH_A_LETTER) {
        complain(world, (seller, house, ours), (buyer, theirs), scorned, wares);
    }
    shun(world, seller, house, theirs);
}

fn pay_back(world: &mut World, seller: SimId, house: Option<u32>, buyer: SimId, sum: f32) {
    let paid = match house {
        Some(h) => {
            let g = &mut world.guilds[h as usize];
            let food = sum.min(g.larder).max(0.0);
            let coin = (sum - food).min(g.coffer).max(0.0);
            g.larder -= food;
            g.coffer -= coin;
            banking::move_marks(world, Holder::House(h as usize), Holder::Person(buyer), coin, None);
            world.holdings_mut(buyer).coin += coin;
            food
        }
        None => {
            let coin = sum.min(world.sim(seller).coin).max(0.0);
            banking::move_marks(world, Holder::Person(seller), Holder::Person(buyer), coin, None);
            world.holdings_mut(seller).coin -= coin;
            world.holdings_mut(buyer).coin += coin;
            let s = world.sim_mut(seller);
            let food = (sum - coin).min(s.store).max(0.0);
            s.store -= food;
            food
        }
    };
    crate::household::put(world, buyer, paid);
}

/// It is written down, and the letter goes to the seller's own people.
fn complain(world: &mut World, (seller, house, ours): (SimId, Option<u32>, u32), (buyer, theirs): (SimId, u32), scorned: bool, wares: &'static str) {
    world.stats.reputation.complaints += 1;
    if ours != theirs {
        both(world, ours, seller, house, -READ_OUT);
    }
    let mut n = 0;
    for who in [house.map(Who::Guild), Some(Who::Person(seller))].into_iter().flatten() {
        let name = world.names.entry(who).or_default();
        name.complaints += 1;
        name.scorned += scorned as u32;
        n = name.complaints;
    }
    let who = label(world, seller, house, ours);
    let comma = if house.is_some() { "," } else { "" };
    let t = &mut world.stats.reputation;
    if n > t.most {
        t.most = n;
        t.worst = Some((seller, house.is_some(), wares));
    }
    let first = t.complaints == 1;
    let messenger = if scorned { ", and had treated their messenger with contempt" } else { ", and would not make it good" };
    let nth = match n {
        1 => String::new(),
        2 => ". It was the second complaint of the kind against them".into(),
        3 => ". It was the third complaint of the kind against them".into(),
        n => format!(". It was the {n}th complaint of the kind against them"),
    };
    let tail = if first { ". Nobody had ever written such a letter" } else { "" };
    let rank = if first { 3 } else if n >= 2 { 2 } else { 1 };
    world.chronicle(ChronicleKind::Leadership, rank, theirs, format!("{} of the {} had it written down that {who}{comma} had sold them {wares}{messenger}{nth}{tail}", person(buyer), people(theirs)));
    if n == NOTORIOUS {
        let scorned = world.names.get(&Who::Person(seller)).map_or(0, |x| x.scorned);
        let how = if scorned > 1 { format!(" and {scorned} messengers sent home with contempt") } else { String::new() };
        world.chronicle(ChronicleKind::Leadership, 3, ours, format!("{who}{comma} was notorious by now: {n} letters about {wares}{how}, and still selling"));
    }
}

/// Whoever has too bad a name with a people sells nothing there any more.
fn shun(world: &mut World, seller: SimId, house: Option<u32>, tribe: u32) {
    for who in [house.map(Who::Guild), Some(Who::Person(seller))].into_iter().flatten() {
        let n = world.names.entry(who).or_default();
        if n.said.get(tribe).is_some_and(|x| x <= SHUNNED) && !n.shunned_by.contains(&tribe) {
            n.shunned_by.push(tribe);
            let wares = n.wares;
            world.stats.reputation.boycotts += 1;
            let them = match who {
                Who::Guild(_) => format!("the merchant house of {}", person(seller)),
                _ => person(seller),
            };
            world.chronicle(ChronicleKind::Leadership, 1, tribe, format!("The {} would buy no more from {them} after being sold {wares}", people(tribe)));
        }
    }
}

// ---- Debts, verdicts and oaths ----

/// Someone paid back all they owed among a people, or was given up on. Those they follow are thought the worse of for it.
pub(crate) fn paid_back(world: &mut World, tribe: u32, id: SimId) {
    if on(world) {
        note(world, tribe, Who::Person(id), PAID_BACK);
    }
}

pub(crate) fn defaulted(world: &mut World, tribe: u32, id: SimId) {
    if !on(world) {
        return;
    }
    world.stats.reputation.defaults += 1;
    note(world, tribe, Who::Person(id), -DEFAULTED);
    if let Some(p) = world.sim(id).patron {
        note(world, tribe, Who::Person(p), -SHARED * DEFAULTED);
    }
}

/// People have something to say of whoever has grain put by, or of their house (see `speculation`).
pub(crate) fn spoken_of(world: &mut World, tribe: u32, id: SimId, house: Option<u32>, by: f32) {
    if on(world) {
        both(world, tribe, id, house, by);
    }
}

/// A judge of the active tribe found someone guilty, rightly or not.
pub(crate) fn convicted(world: &mut World, id: SimId) {
    if on(world) {
        note(world, world.tribe.id, Who::Person(id), -CONVICTED);
    }
}

/// Someone of the active tribe was found to have sworn falsely before the gods, or to have sworn
/// beside someone who did (see `procedure`).
pub(crate) fn forsworn(world: &mut World, id: SimId, by: f32) {
    if on(world) {
        note(world, world.tribe.id, Who::Person(id), -by);
    }
}

/// The people who weighed a light coin remember whose seal was on it.
pub(crate) fn bad_mint(world: &mut World, buyer: u32, tribe: u32, ruler: SimId) {
    if on(world) {
        note(world, buyer, Who::Person(ruler), -0.15);
        if buyer != tribe {
            note(world, buyer, Who::People(tribe), -0.1);
        }
    }
}

/// A people broke what it had sworn, and everybody hears of it who goes by such things.
pub(crate) fn broke_its_word(world: &mut World, id: u32) {
    if !on(world) {
        return;
    }
    let near: Vec<u32> = world.tribes.iter().filter(|t| t.id != id && t.outcast.is_none() && !t.members.is_empty()).map(|t| t.id).collect();
    for t in near {
        note(world, t, Who::People(id), -OATHBREAKER);
    }
}

// ---- Word travels ----

/// People of one tribe have been to another, and told each other what they had heard.
pub(crate) fn talk(world: &mut World, a: usize, b: usize) {
    if !on(world) || a == b || world.names.is_empty() {
        return;
    }
    let inns = world.houses.iter().any(|h| h.closed.is_none() && h.trade == Trade::Tavern && [a, b].iter().any(|&t| world.tribes[t].id == h.tribe));
    let letters = [a, b].iter().all(|&t| world.tribes[t].records > 0.0);
    let told = TOLD + if inns { OVER_BEER } else { 0.0 } + if letters { BY_LETTER } else { 0.0 };
    let (a, b) = (world.tribes[a].id, world.tribes[b].id);
    for n in world.names.values_mut() {
        let (x, y) = (n.said.get(a).unwrap_or(0.0), n.said.get(b).unwrap_or(0.0));
        if x == 0.0 && y == 0.0 {
            continue;
        }
        // The stronger opinion wins the other over, by a little.
        let (from, to, there) = if x.abs() >= y.abs() { (x, y, b) } else { (y, x, a) };
        if (RETOLD * from).abs() > to.abs() || from * to < 0.0 {
            *n.said.entry(there) = to + told * (RETOLD * from - to);
        }
    }
}

/// Once a month between tribes: names fade, pass to heirs, and guilds see to their own.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    guilds_see_to_it(world);
    pass_on(world);
    let lives: std::collections::BTreeSet<u32> = world.tribes.iter().filter(|t| !t.members.is_empty()).map(|t| t.id).collect();
    for n in world.names.values_mut() {
        n.said.0.retain_mut(|(t, x)| {
            *x *= 1.0 - FORGOTTEN;
            lives.contains(t) && x.abs() >= NOTHING
        });
        let said = &n.said;
        n.shunned_by.retain(|t| said.get(*t).is_some_and(|x| x <= TAKEN_BACK));
    }
    fame(world);
    // Those nobody says anything about any more are gone, unless there are letters about them.
    world.names.retain(|_, n| !n.said.is_empty() || n.complaints > 0);
}

/// The dead leave their name to their eldest child, and houses that are no more take theirs along.
fn pass_on(world: &mut World) {
    let gone: Vec<Who> = world
        .names
        .iter()
        .filter(|(w, n)| !n.said.is_empty() && match w {
            Who::Person(id) => !world.sim(*id).alive,
            Who::Guild(g) => world.guilds[*g as usize].ended.is_some(),
            Who::People(t) => world.tribe_index(*t).is_none(),
        })
        .map(|(w, _)| *w)
        .collect();
    for who in gone {
        let said = std::mem::take(&mut world.names.get_mut(&who).expect("just listed").said);
        let Who::Person(id) = who else { continue };
        let heir = world.sim(id).children.iter().copied().filter(|&c| world.sim(c).alive && world.sim(c).is_adult()).max_by_key(|&c| (world.sim(c).age, std::cmp::Reverse(c)));
        let Some(heir) = heir else { continue };
        for (tribe, x) in said.0 {
            if (INHERITED * x).abs() >= 2.0 * NOTHING {
                note(world, tribe, Who::Person(heir), INHERITED * x);
            }
        }
    }
}

/// Guilds fine those who drag their name down, and throw the worst out.
fn guilds_see_to_it(world: &mut World) {
    for g in 0..world.guilds.len() {
        let guild = &world.guilds[g];
        if guild.ended.is_some() || guild.kind == GuildKind::Slaver {
            continue;
        }
        let (tribe, master) = (guild.tribe, guild.master);
        for m in guild.members.clone() {
            let Some(n) = world.names.get(&Who::Person(m)).filter(|n| m != master && n.caught > 0 && n.said.get(tribe).is_some_and(|x| x <= DISGRACE)) else { continue };
            let (once_too_often, wares) = (n.complaints >= THROWN_OUT || n.caught >= CAUGHT_OUT, n.wares);
            if !world.reputation_rng.gen_bool(FINES) {
                continue;
            }
            if once_too_often {
                guilds::leave(world, m);
                world.stats.reputation.expelled += 1;
                note(world, tribe, Who::Guild(g as u32), 0.1);
                let text = format!("The {} of {} among the {} threw out {}, who had sold {wares} once too often", if world.guilds[g].kind == GuildKind::Merchant { "merchant house" } else { "guild" }, person(master), people(tribe), person(m));
                world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
            } else {
                let fine = FINE * world.sim(m).coin;
                banking::move_marks(world, Holder::Person(m), Holder::House(g), fine, Some(FINE));
                world.holdings_mut(m).coin -= fine;
                world.guilds[g].coffer += fine;
                world.stats.reputation.fined += 1;
            }
        }
    }
}

/// Houses that are known far and wide for sound wares.
fn fame(world: &mut World) {
    let known: Vec<u32> = world
        .names
        .iter()
        .filter_map(|(w, n)| match w {
            Who::Guild(g) if !n.famed && n.deals >= PROVEN && n.said.len() >= 3 && n.said.values().sum::<f32>() / n.said.len() as f32 >= FAMED => Some(*g),
            _ => None,
        })
        .collect();
    for g in known {
        world.names.get_mut(&Who::Guild(g)).expect("just listed").famed = true;
        let (tribe, master, kind) = (world.guilds[g as usize].tribe, world.guilds[g as usize].master, world.guilds[g as usize].kind);
        let what = if kind == GuildKind::Merchant { "merchant house" } else { "craft guild" };
        world.chronicle(ChronicleKind::Leadership, 2, tribe, format!("The {what} of {} among the {} was known far and wide for honest measure", person(master), people(tribe)));
    }
}

/// A caravan of a house came home, having made so much.
pub(crate) fn came_home(world: &mut World, house: u32, profit: f32) {
    if !on(world) {
        return;
    }
    let n = world.names.get(&Who::Guild(house)).filter(|n| !n.said.is_empty()).map_or(0.0, |n| n.said.values().sum::<f32>() / n.said.len() as f32);
    let t = &mut world.stats.reputation;
    if n >= 0.1 {
        t.good = (t.good.0 + 1, t.good.1 + profit as f64);
    } else if n <= -0.1 {
        t.bad = (t.bad.0 + 1, t.bad.1 + profit as f64);
    }
}

/// Guilds and houses that have a name, and living people who are notorious or whom somebody won't buy from, with their
/// guild if it is one, who they are or who heads it, their people, and what is said of them there. Those with the
/// most complaints first.
pub(crate) fn notable(world: &World) -> Vec<(Option<u32>, SimId, u32, f32, &Name)> {
    if !on(world) {
        return Vec::new();
    }
    let mut all: Vec<_> = world
        .names
        .iter()
        .filter_map(|(&who, n)| {
            let (guild, id, tribe) = match who {
                Who::Guild(g) if world.guilds[g as usize].ended.is_none() => (Some(g), world.guilds[g as usize].master, world.guilds[g as usize].tribe),
                Who::Person(p) if n.complaints > 0 || world.sim(p).alive && !n.shunned_by.is_empty() => (None, p, world.sim(p).tribe),
                _ => return None,
            };
            Some((guild, id, tribe, n.said.get(tribe).unwrap_or(0.0), n))
        })
        .collect();
    all.sort_by_key(|x| (std::cmp::Reverse((x.4.complaints, x.4.caught)), x.1));
    // Guilds all have a place in the list of guilds; of people only the worst are worth telling of.
    let mut people = 0;
    all.retain(|x| {
        people += x.0.is_none() as u32;
        x.0.is_some() || people <= MOST_TOLD
    });
    all
}

/// The mean name of the merchant houses there are, among those who have heard of them.
pub(crate) fn of_houses(world: &World) -> f32 {
    let all: Vec<f32> = guilds::houses(world).into_iter().filter_map(|g| world.names.get(&Who::Guild(g))).flat_map(|n| n.said.values().copied()).collect();
    if all.is_empty() { 0.0 } else { all.iter().sum::<f32>() / all.len() as f32 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::genes::Trait;
    use crate::sim::ages;
    use crate::world::Config;

    /// Two peoples of grown, unrelated people with food and coin, none of them greedy, all in their places.
    fn world(n: u32) -> (World, Vec<SimId>, Vec<SimId>) {
        let cfg = Config { reputation: true, trade: true, guilds: true, crime: true, writing: true, founding_tribes: 2, starting_population: 2 * n, grid: 12, ..Config::flat() };
        let mut w = World::new(cfg, 5);
        for t in 0..2 {
            let (id, home) = (w.tribes[t].id, w.tribes[t].cells[0]);
            for m in w.tribes[t].members.clone() {
                let s = w.sim_mut(m);
                (s.age, s.partner, s.camp, s.patron, s.tribe, s.store, s.coin) = (ages::ADULT + 100, None, home, None, id, 100.0, 10.0);
                for x in Trait::ALL {
                    s.traits.set(x, 50.0);
                }
                s.traits.set(Trait::Generosity, 60.0);
            }
            w.tribes[t].chief = None;
        }
        let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        (w, a, b)
    }

    fn grasping(w: &mut World, id: SimId) {
        w.sim_mut(id).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(id).traits.set(Trait::Generosity, 0.0);
    }

    fn goods(w: &World) -> f32 {
        w.sims.iter().map(|s| s.store + s.coin).sum::<f32>() + w.guilds.iter().map(|g| g.coffer + g.larder).sum::<f32>()
    }

    fn told(w: &World, what: &str) -> bool {
        w.chronicle.iter().any(|e| e.text.contains(what))
    }

    #[test]
    fn honest_wares_make_a_name_and_bad_ones_ruin_it_and_nothing_is_lost() {
        let (mut w, a, b) = world(10);
        let (theirs, before) = (w.tribes[1].id, goods(&w));
        grasping(&mut w, a[1]);
        for _ in 0..200 {
            sold(&mut w, (a[0], None, 0), (b[0], 1), 1.0, "sour beer");
            sold(&mut w, (a[1], None, 0), (b[1], 1), 1.0, "bad copper");
        }
        assert!(name(&w, theirs, a[0]) > 0.5, "nobody without greed cheats");
        assert!(name(&w, theirs, a[1]) < 0.0);
        let t = &w.stats.reputation;
        assert!(t.cheated > 20 && t.found > 5 && t.brushed_off > 0 && t.kept > 0.0, "{t:?}");
        assert_eq!(t.found, t.made_good + t.ordered + t.brushed_off);
        assert!((goods(&w) - before).abs() < 0.05, "what buyers are out by, sellers have");
        assert!(w.sim(b[1]).grudges.iter().any(|g| g.against == a[1] && g.cause == Cause::Cheated));
        // Nobody could write, so there is nothing to read out at home.
        assert_eq!((t.complaints, heard(&w, w.tribes[0].id, Who::Person(a[1]))), (0, None));
        w.cfg.reputation = false;
        let before = w.names.clone();
        sold(&mut w, (a[1], None, 0), (b[1], 1), 1.0, "bad copper");
        assert_eq!(before, w.names);
        assert_eq!((trusted(&w, theirs, a[1]), suspicion(&w, a[1]), regard(&w, a[1])), (1.0, 1.0, 0.0));
    }

    #[test]
    fn complaints_pile_up_and_outlive_whoever_they_are_about() {
        let (mut w, a, b) = world(10);
        grasping(&mut w, a[0]);
        w.sim_mut(b[3]).knows = tech::with(&[Tech::Writing]);
        for k in 0..400 {
            sold(&mut w, (a[0], None, 0), (b[k % 8], 1), 2.0, "bad copper");
        }
        let n = w.names[&Who::Person(a[0])].clone();
        assert!(n.complaints >= NOTORIOUS && n.wares == "bad copper", "{n:?}");
        assert_eq!((n.complaints, w.stats.reputation.most), (w.stats.reputation.complaints, n.complaints));
        assert!(told(&w, "had it written down that") && told(&w, "was notorious by now") && told(&w, "Nobody had ever written such a letter"));
        assert!(name(&w, w.tribes[0].id, a[0]) < 0.0, "the letters are read out at home");
        assert!(shunned(&w, w.tribes[1].id, a[0], None) && told(&w, "would buy no more from"));
        w.sim_mut(a[0]).alive = false;
        for _ in 0..2000 {
            month(&mut w);
        }
        assert_eq!(w.names[&Who::Person(a[0])].complaints, n.complaints);
        assert!(!shunned(&w, w.tribes[1].id, a[0], None), "but nobody holds it against them for ever");
        assert_eq!(notable(&w).len(), 1);
    }

    #[test]
    fn word_gets_about_with_those_who_travel_and_fades() {
        let (mut w, a, _) = world(6);
        let (ours, theirs) = (w.tribes[0].id, w.tribes[1].id);
        note(&mut w, ours, Who::Person(a[0]), -0.8);
        assert_eq!(name(&w, theirs, a[0]), 0.0, "they have never heard of them");
        assert_eq!(trusted(&w, theirs, a[0]), STRANGER);
        talk(&mut w, 0, 1);
        let once = name(&w, theirs, a[0]);
        assert!(once < 0.0 && once > -0.1, "{once}");
        (0..200).for_each(|_| talk(&mut w, 0, 1));
        let often = name(&w, theirs, a[0]);
        assert!(often < 4.0 * once && often > -0.8, "a tale loses something in the telling: {often}");
        assert!(trusted(&w, theirs, a[0]) < STRANGER);
        assert_eq!(name(&w, ours, a[0]), -0.8);
        (0..240).for_each(|_| month(&mut w));
        let left = name(&w, ours, a[0]);
        assert!(left > -0.4 && left < -0.2, "{left}");
    }

    #[test]
    fn debts_are_remembered_and_children_have_part_of_the_name() {
        let (mut w, a, _) = world(8);
        let ours = w.tribes[0].id;
        w.sim_mut(a[1]).patron = Some(a[2]);
        (0..10).for_each(|_| paid_back(&mut w, ours, a[0]));
        defaulted(&mut w, ours, a[1]);
        assert!(trusted(&w, ours, a[0]) > 1.2 && trusted(&w, ours, a[1]) < 0.8);
        assert!(trusted(&w, ours, a[2]) < 1.0, "whoever they follow should have seen to it");
        let bad = name(&w, ours, a[1]);
        w.sim_mut(a[1]).children = vec![a[4], a[5]];
        w.sim_mut(a[5]).age += 50;
        w.sim_mut(a[1]).alive = false;
        pass_on(&mut w);
        assert_eq!((name(&w, ours, a[5]), name(&w, ours, a[4])), (INHERITED * bad, 0.0));
        // A people that breaks its word is trusted by nobody.
        let (x, y) = (w.tribes[0].id, w.tribes[1].id);
        assert_eq!(good_faith(&w, x, y), 1.0);
        broke_its_word(&mut w, x);
        assert_eq!(good_faith(&w, x, y), 1.0 - OATHBREAKER);
    }

    #[test]
    fn a_house_lives_by_its_name_and_a_guild_looks_after_its_own() {
        let (mut w, a, b) = world(10);
        let (ours, theirs) = (w.tribes[0].id, w.tribes[1].id);
        w.activate(0);
        let g = guilds::form(&mut w, GuildKind::Merchant, a[0], &a[1..4]);
        w.activate(0);
        w.guilds[g].coffer = 100.0;
        let house = g as u32;
        assert_eq!(terms(&w, theirs, house), 1.0);
        for _ in 0..100 {
            sold(&mut w, (a[0], Some(house), 0), (b[0], 1), 3.0, "bad copper");
        }
        assert!(terms(&w, theirs, house) > 1.08, "they pay more for wares they can rely on");
        assert!(name(&w, theirs, a[2]) > 0.3, "and trust those who come from it");
        // A stranger who has let them down before gets less from it.
        let before = guilds::credit(&w, house, a[7]);
        defaulted(&mut w, ours, a[7]);
        assert!(guilds::credit(&w, house, a[7]) < 0.8 * before);
        // The name is the house's, whoever heads it.
        let said = of_house(&w, theirs, house);
        w.guilds[g].master = a[1];
        month(&mut w);
        assert!((of_house(&w, theirs, house) - said).abs() < 0.01);
        // One of them drags it down: they pay for it, and then they are out.
        let who = Who::Person(a[2]);
        (0..3).for_each(|_| note(&mut w, ours, who, -0.4));
        (w.names.get_mut(&who).unwrap().caught, w.names.get_mut(&who).unwrap().wares) = (1, "bad copper");
        (0..60).for_each(|_| guilds_see_to_it(&mut w));
        assert!(w.stats.reputation.fined > 0 && w.sim(a[2]).coin < 10.0 && w.sim(a[2]).guild.is_some());
        w.names.get_mut(&who).unwrap().complaints = THROWN_OUT;
        (0..100).for_each(|_| guilds_see_to_it(&mut w));
        assert_eq!((w.stats.reputation.expelled, w.sim(a[2]).guild), (1, None));
        assert!(told(&w, "once too often") && !w.guilds[g].members.contains(&a[2]));
    }

    #[test]
    fn a_whole_world_has_its_cheats() {
        let mut w = World::new(Config { grid: 8, across_km: 42.0, capacity: 135.0, founding_tribes: 3, farming_tribes: 3, years: 200, ..Config::default() }, 3);
        w.run();
        let t = &w.stats.reputation;
        assert!(t.deals > 1000 && t.cheated > 50 && t.found > 20 && t.boycotts > 0, "{t:?}");
        assert!(t.cheated < t.deals / 5, "most wares are sound");
        assert!(w.names.values().flat_map(|n| n.said.values()).all(|x| x.abs() <= 1.0));
    }
}
