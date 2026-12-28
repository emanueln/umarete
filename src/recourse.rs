//! What a keeper can do before, while and after a ruler shuts their house (see `vice`).
//!
//! A ruler who would shut a tavern or a house for games weighs what it brings them
//! open, in fees for leave, travellers and food lent to the hungry, against what they
//! could take from its keeper once. Mostly they **warn** first, and the keeper answers as their
//! nature has it: shuts the door themselves, stops selling company, pays for a
//! **licence**, sends a **gift** to whoever has the ruler's ear (which may come out),
//! finds a **patron** to speak for them for a share, or **hides** what they can.
//!
//! When the ruler comes for them all the same there is a **hearing**, before their
//! governor or the ruler, where regulars, debtors and rivals have their say. It may
//! end with the door left open. If not, what is taken goes by how often they were
//! warned and how grasping whoever sits in judgment is, and a crowd may stop the
//! collectors. Afterwards some **appeal** to the next ruler, an overlord or the
//! nobles, take what is left to another people, or pour behind a shut door.
//!
//! Nothing here is done to a world where `Config::recourse` is off. Everything draws
//! from `World::recourse_rng`.

use crate::belief;
use crate::crime;
use crate::culture;
use crate::genes::Trait;
use crate::guilds;
use crate::maths::Maths;
use crate::nobility;
use crate::sim::SimId;
use crate::social;
use crate::statecraft::{self, Regime};
use crate::tabs;
use crate::trade;
use crate::vice::{self, House, Trade};
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;
use std::collections::BTreeMap;

/// Monthly chance at the harshest that a ruler first moves against a house, as `vice`
/// has it, and that they come back once a warning has run out unheeded.
const SHUTS: f32 = 0.06;
const FOLLOWS: f32 = 0.3;
/// Months a keeper has to answer a warning, and are left alone after being let off.
const GRACE: u32 = 4;
const LET_BE: u32 = 24;
/// Chance that the most grasping ruler comes without a word of warning.
const SNAP: f32 = 0.6;
/// What a ruler reckons an open house will bring them, in years of its dues, how much
/// of a market house's takings come from travellers, and how much the generous care
/// for what is lent from it, up to this much.
const YEARS_AHEAD: f32 = 3.0;
const TRAVELLERS: f32 = 0.5;
const LENDING: f32 = 0.5;
const MOST_LENT: f32 = 12.0;
/// How little and how much that weighing does to the chance.
const HELD_BACK: f32 = 0.4;
const SPURRED: f32 = 1.2;
/// Chance that the most timid and traditional shut their own door when warned, that
/// the most law-abiding stop selling company, and what a warned keeper will try.
const CLOSES: f32 = 0.35;
const MENDS: f32 = 0.6;
const GIFTS: f32 = 0.6;
const AGREES: f32 = 0.6;
const HIDES: f32 = 0.6;
/// A licence for a year, as a share of a year's takings and at the least, and the
/// chance that a ruler sells one, more readily the more grasping.
const LICENCE: f32 = 0.25;
const LEAST_FEE: f32 = 0.5;
const SELLS: f32 = 0.1;
const SELLS_GRASPING: f32 = 0.6;
/// A gift, as a share of what the keeper has and at the least, how long it is
/// remembered, the chance that it comes out, and what each rival adds to that.
const GIFT: f32 = 0.15;
const LEAST_GIFT: f32 = 0.5;
const FAVOUR: u32 = 24;
const EXPOSED: f32 = 0.08;
const PRYING: f32 = 0.04;
/// What a patron has of a year's takings, paid by the month.
const SHARE: f32 = 0.1;
/// What goes where no collector will look, the chance that it is found, and what
/// each accuser adds to that.
const HIDDEN: f32 = 0.6;
const FOUND: f32 = 0.15;
const TOLD_ON: f32 = 0.07;
/// Share of what a keeper has that goes for a first offence, after one warning, two
/// and more, and what comes on top for a gift that came out or goods found.
const FINES: [f32; 4] = [0.2, 0.3, 0.45, 0.6];
const CAUGHT_LYING: f32 = 0.25;
/// Chance of being let off, for a plea that everybody backs.
const ACQUITS: f32 = 0.6;
/// Chance that a keeper's friends go for the collectors, and how many of their own a
/// ruler sends with them.
const RIOTS: f32 = 0.4;
const COLLECTORS: usize = 3;
/// How much a ruler's act sours those who drank or borrowed there.
const SOURED: f32 = 0.15;
/// Chance that someone who lost much goes to another people, or pours in secret,
/// how much that keeps guests away, and the monthly chance that it is found out.
const FLEES: f32 = 0.3;
const UNDERGROUND: f32 = 0.35;
pub(crate) const SECRET_TRADE: f32 = 0.5;
const UNMASKED: f32 = 0.01;
/// Monthly chance that the boldest ask for some of it back, the chance that they are
/// heard, the share they get, and how long anyone remembers.
const ASKS: f32 = 0.08;
const HEARD: f32 = 0.5;
const RETURNS: f32 = 0.5;
/// The most of what they have that a ruler will part with to make good an old seizure.
const MOST_BACK: f32 = 0.25;
const REMEMBERED: u32 = 20 * 12;

/// Who speaks for a keeper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Patron {
    Noble(SimId),
    Merchant(SimId),
    Temple(SimId),
    Guild(SimId),
    /// The other innkeepers of the people, together.
    Innkeepers,
}

impl Patron {
    fn who(self) -> Option<SimId> {
        match self {
            Patron::Noble(id) | Patron::Merchant(id) | Patron::Temple(id) | Patron::Guild(id) => Some(id),
            Patron::Innkeepers => None,
        }
    }
}

/// How a house stands with its ruler.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Case {
    pub warnings: u8,
    /// The ruler it stands with, who warned them, was sent a gift or let them off, and
    /// until when they are waited on. None of it binds whoever rules next.
    pub ruler: Option<SimId>,
    pub until: u32,
    /// The ruler who took a fee to let it be, and when it was last paid.
    pub licence: Option<(SimId, u32)>,
    pub patron: Option<Patron>,
    /// Until when a gift is remembered, and how much it is worth, 0 to 1.
    pub favour: Option<(u32, f32)>,
    /// A gift came out.
    pub exposed: bool,
    /// Some of what the keeper has is out of sight.
    pub hidden: bool,
    /// No company is sold here any more.
    pub mended: bool,
    /// Kept behind a shut door.
    pub secret: bool,
}

/// What a ruler took from a keeper, which the keeper may ask back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Claim {
    pub keeper: SimId,
    pub from: SimId,
    pub tribe: u32,
    pub sum: f32,
    pub month: u32,
    /// Whoever has turned them down.
    pub refused: Option<SimId>,
}

#[derive(Clone, Debug, Default)]
pub struct State {
    /// By the house's place in `World::houses`.
    pub cases: BTreeMap<usize, Case>,
    pub claims: Vec<Claim>,
}

/// What came of it, over a run. Sums are in months of food.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Warnings given, houses shut by their own keepers after one, by `Trade`, and
    /// houses changed to sell no company.
    pub warnings: u32,
    pub closed: [u32; 2],
    pub mended: u32,
    /// Licences sold, what was paid for them and how many were thrown out, by a new
    /// ruler or one whose faith had come to forbid beer.
    pub licences: u32,
    pub fees: f32,
    pub revoked: u32,
    /// Gifts sent, what they were worth and how many came out.
    pub gifts: u32,
    pub given: f32,
    pub exposed: u32,
    /// Patrons found, and what they had.
    pub patrons: u32,
    pub shares: f32,
    /// Hearings, those let off, the houses shut with something taken from their keeper,
    /// by `Trade` (not those where the collectors were driven off), how many of those
    /// gave up less than the flat fine would have taken, and what was taken each time.
    pub hearings: u32,
    pub acquitted: u32,
    pub seized: [u32; 2],
    pub reduced: u32,
    pub taken: Vec<f32>,
    /// Keepers who hid goods, those found out and what stayed out of sight.
    pub hid: u32,
    pub found: u32,
    pub kept: f32,
    /// Times a crowd went for the collectors, drove them off, and were beaten for it.
    pub riots: u32,
    pub driven_off: u32,
    pub beaten: u32,
    /// Appeals, those heard and what was given back.
    pub appeals: u32,
    pub won: u32,
    pub returned: f32,
    /// Keepers who went elsewhere, those who went on in secret and how many were found.
    pub fled: u32,
    pub secret: u32,
    pub unmasked: u32,
}

impl Tally {
    /// The middling and the worst of what was taken at once.
    pub fn middle_and_most(&self) -> (f32, f32) {
        let mut taken = self.taken.clone();
        taken.sort_by(f32::total_cmp);
        (taken.get(taken.len() / 2).copied().unwrap_or(0.0), taken.last().copied().unwrap_or(0.0))
    }
}

fn case(world: &World, h: usize) -> Case {
    world.recourse.cases.get(&h).copied().unwrap_or_default()
}

/// Whether a house has given up selling company.
pub(crate) fn mended(world: &World, h: usize) -> bool {
    world.cfg.recourse && case(world, h).mended
}

/// Whether a house is kept behind a shut door.
pub(crate) fn secret(world: &World, h: usize) -> bool {
    world.cfg.recourse && case(world, h).secret
}

/// A house has shut: nothing hangs over it any more.
pub(crate) fn forget(world: &mut World, h: usize) {
    world.recourse.cases.remove(&h);
}

/// How grasping someone is, 0 to 1.
fn grasp(world: &World, id: SimId) -> f32 {
    crime::greed(world.sim(id)) / crime::GREED
}

fn t(world: &World, id: SimId, which: Trait) -> f32 {
    world.sim(id).t(which) / 100.0
}

fn chance(world: &mut World, p: f32) -> bool {
    p > 0.0 && world.recourse_rng.gen_bool(p.min(1.0) as f64)
}

fn sore(world: &World, who: SimId, against: SimId) -> f32 {
    world.sim(who).grudges.iter().filter(|g| g.against == against).map(|g| g.weight).sum()
}

fn what(house: &House) -> &'static str {
    ["house for games", "tavern"][house.trade as usize]
}

/// What a house has brought in, a year.
fn yearly(world: &World, house: &House) -> f32 {
    12.0 * house.takings / (world.month - house.opened + 1) as f32
}

/// The chance that a ruler sells leave to go on, more readily the more grasping: never
/// one whose faith forbids beer.
fn leave_sold(greed: f32, forbids: f32) -> f32 {
    if forbids > 0.0 { 0.0 } else { SELLS + SELLS_GRASPING * greed }
}

fn fee(world: &World, house: &House) -> f32 {
    (LICENCE * yearly(world, house)).max(LEAST_FEE)
}

/// How ready a ruler is to move, for what the house is worth to them open next to
/// what they could take from its keeper.
fn weigh(world: &World, house: &House, chief: SimId, forbids: f32) -> f32 {
    let greed = grasp(world, chief);
    let year = yearly(world, house);
    let travellers = if trade::is_market(world, house.cell) { TRAVELLERS * year } else { 0.0 };
    let lending = LENDING * t(world, chief, Trait::Generosity) * tabs::owed_to(world, house.keeper).min(MOST_LENT);
    // A ruler who minds a house has no dues of it, only the fee for leave to go on, if they sell it.
    let leave = leave_sold(greed, forbids) * fee(world, house) * YEARS_AHEAD;
    // Whoever's faith forbids beer doesn't count what it brings.
    let open = (leave + travellers + lending) * (1.0 - forbids) * (1.5 - greed);
    let once = vice::FINE * crime::means(world, house.keeper) * (0.5 + 1.5 * greed);
    HELD_BACK + SPURRED * once / (once + open + 1.0)
}

/// How much a patron's word for a keeper is worth to a ruler.
fn weight(world: &World, patron: Patron, chief: SimId, keeper: SimId) -> f32 {
    let stands = |base: f32, id: SimId| base * (0.5 + world.sim(id).rank) / (1.0 + sore(world, chief, id));
    match patron {
        Patron::Noble(id) => stands(1.0, id),
        Patron::Merchant(id) => stands(0.8, id),
        Patron::Temple(id) => stands(0.8, id),
        Patron::Guild(id) => stands(0.5, id),
        Patron::Innkeepers => (0.25 * fellows(world, chief, keeper).len() as f32).min(0.75),
    }
}

/// Whoever else keeps a tavern in the active tribe, the ruler aside.
fn fellows(world: &World, chief: SimId, keeper: SimId) -> Vec<SimId> {
    let tribe = world.tribe.id;
    let here = |h: &&House| h.closed.is_none() && h.tribe == tribe && h.trade == Trade::Tavern && h.keeper != chief && h.keeper != keeper && world.sim(h.keeper).alive;
    let mut others: Vec<SimId> = world.houses.iter().filter(here).map(|h| h.keeper).collect();
    others.sort_unstable();
    others.dedup();
    others
}

/// What stands between a house and its ruler.
fn shield(world: &World, case: &Case, chief: SimId, keeper: SimId) -> f32 {
    let spoken = case.patron.map_or(0.0, |p| weight(world, p, chief, keeper));
    let gift = case.favour.filter(|f| world.month < f.0).map_or(0.0, |f| f.1);
    (1.0 - gift) / (1.0 + spoken)
}

/// Those of the active tribe who are grown, about and in the same camp as a house.
fn about(world: &World, house: &House, not: &[SimId]) -> Vec<SimId> {
    let there = |id: &SimId| {
        let s = world.sim(*id);
        s.alive && s.is_adult() && vice::of_age(s) && s.camp == house.cell && !s.sits_out && !not.contains(id)
    };
    let mut about: Vec<SimId> = world.tribe.members.iter().copied().filter(there).collect();
    about.sort_unstable();
    about
}

/// What a patron has for speaking up, and a ruler's own change of mind about what
/// they have let be.
pub(crate) fn upkeep(world: &mut World, h: usize, strict: bool) {
    let Some(mut case) = world.recourse.cases.get(&h).copied() else { return };
    let house = world.houses[h];
    let gone = |id| !world.sim(id).alive || !world.tribe.members.contains(&id) || crime::liable(world, id) == crime::liable(world, house.keeper);
    if case.patron.and_then(Patron::who).is_some_and(gone) {
        case.patron = None;
    }
    if let Some(patron) = case.patron.and_then(Patron::who).filter(|_| house.last == world.month) {
        let share = SHARE * yearly(world, &house) / 12.0;
        world.stats.recourse.shares += crime::pay_at_home(world, house.keeper, patron, share);
    }
    if !strict {
        // Nobody minds any more: the door can stand open, company can be sold again and
        // nothing is held against the keeper.
        case.secret = false;
        case.mended = false;
        case.warnings = 0;
        case.exposed = false;
    }
    world.recourse.cases.insert(h, case);
}

/// A ruler who minds a house, as much as `zeal` and with `muscle` to make them think
/// twice, deals with it for a month.
pub(crate) fn month(world: &mut World, h: usize, chief: SimId, zeal: f32, forbids: f32, muscle: f32) {
    let mut case = case(world, h);
    let house = world.houses[h];
    let month = world.month;
    // What one ruler said, was sent or let pass binds no other.
    if case.ruler.is_some_and(|r| r != chief) {
        case = Case { warnings: 0, ruler: None, until: 0, favour: None, exposed: false, ..case };
    }
    if let Some((by, paid)) = case.licence {
        if by != chief {
            // A new ruler need not honour what the last one took.
            let honours = if forbids > 0.0 { 0.0 } else { 0.3 + 0.7 * t(world, chief, Trait::Tradition) };
            if chance(world, honours) {
                case.licence = Some((chief, paid));
            } else {
                case.licence = None;
                world.stats.recourse.revoked += 1;
                let text = format!("{} would not honour the leave {} had bought to keep their {}", person(chief), person(house.keeper), what(&house));
                world.chronicle(ChronicleKind::Blood, 1, house.tribe, text);
            }
        } else if forbids > 0.0 {
            // Their faith has come to forbid it since they took the fee.
            case.licence = None;
            world.stats.recourse.revoked += 1;
            let text = format!("{}, whose faith now forbade beer, took back the leave {} had bought to keep their {}", person(chief), person(house.keeper), what(&house));
            world.chronicle(ChronicleKind::Blood, 1, house.tribe, text);
        } else if month - paid >= 12 {
            let fee = fee(world, &house);
            // Whoever can't find half of it is left their few things, and has no leave.
            case.licence = None;
            if crime::means(world, house.keeper) >= 0.5 * fee {
                let had = crime::pay_at_home(world, house.keeper, chief, fee);
                world.stats.recourse.fees += had;
                case.licence = (had > 0.0).then_some((chief, month));
            }
        }
        if case.licence.is_some() {
            world.recourse.cases.insert(h, case);
            return;
        }
    }
    if month < case.until {
        world.recourse.cases.insert(h, case);
        return;
    }
    if case.secret {
        let prying = (fellows(world, chief, house.keeper).len() as f32).min(5.0);
        if chance(world, UNMASKED * (1.0 + prying)) {
            world.stats.recourse.unmasked += 1;
            case.warnings = 3;
            hearing(world, h, chief, case, forbids);
        } else {
            world.recourse.cases.insert(h, case);
        }
        return;
    }
    // Having said so, a ruler means to see it done.
    let minded = if case.warnings > 0 { FOLLOWS * zeal.sqrt() } else { SHUTS * zeal };
    let p = minded * muscle * weigh(world, &house, chief, forbids) * shield(world, &case, chief, house.keeper);
    if !chance(world, p) {
        world.recourse.cases.insert(h, case);
        return;
    }
    let greed = grasp(world, chief);
    // The grasping are soonest out of patience, and the generous slowest.
    let patience = if greed > 0.6 { 1 } else if t(world, chief, Trait::Generosity) > 0.6 { 3 } else { 2 };
    if case.warnings >= patience || case.warnings == 0 && chance(world, SNAP * greed * greed) {
        hearing(world, h, chief, case, forbids);
    } else {
        warn(world, h, chief, case, forbids);
    }
}

/// A ruler tells a keeper to mend their ways or shut, and the keeper answers.
fn warn(world: &mut World, h: usize, chief: SimId, mut case: Case, forbids: f32) {
    let house = world.houses[h];
    let keeper = house.keeper;
    case.warnings += 1;
    case.ruler = Some(chief);
    case.until = world.month + GRACE;
    world.stats.recourse.warnings += 1;
    let what = what(&house);
    world.chronicle(ChronicleKind::Blood, 0, house.tribe, format!("{} warned {} to shut their {what}", person(chief), person(keeper)));
    // Whoever is timid and keeps to the rules would sooner shut than be shut.
    let timid = (1.0 - t(world, keeper, Trait::Ambition)) * t(world, keeper, Trait::Tradition);
    if chance(world, CLOSES * timid * case.warnings as f32) {
        world.houses[h].closed = Some(world.month);
        world.stats.recourse.closed[house.trade as usize] += 1;
        world.chronicle(ChronicleKind::Blood, 0, house.tribe, format!("{} shut their {what} before {} could", person(keeper), person(chief)));
        forget(world, h);
        return;
    }
    if house.trade == Trade::Tavern && !case.mended && forbids == 0.0 && vice::has_company(world) {
        let lawful = (t(world, keeper, Trait::Tradition) + t(world, keeper, Trait::Loyalty)) / 2.0;
        if chance(world, MENDS * lawful) {
            case.mended = true;
            world.stats.recourse.mended += 1;
        }
    }
    license(world, h, chief, &mut case, forbids);
    if case.licence.is_none() {
        gift(world, h, chief, &mut case, forbids);
        seek_patron(world, h, chief, &mut case, forbids);
        let sly = (1.0 - t(world, keeper, Trait::Loyalty)) * (0.5 + t(world, keeper, Trait::Intelligence));
        if !case.hidden && chance(world, HIDES * sly) {
            case.hidden = true;
            world.stats.recourse.hid += 1;
        }
    }
    world.recourse.cases.insert(h, case);
}

/// A keeper who can pay for it asks leave to go on, which a ruler whose faith forbids
/// it won't sell and a grasping one is glad to.
fn license(world: &mut World, h: usize, chief: SimId, case: &mut Case, forbids: f32) {
    let house = world.houses[h];
    let fee = fee(world, &house);
    let sold = leave_sold(grasp(world, chief), forbids);
    if crime::means(world, house.keeper) < 2.0 * fee || !chance(world, sold) {
        return;
    }
    let had = crime::pay_at_home(world, house.keeper, chief, fee);
    if had <= 0.0 {
        return;
    }
    case.licence = Some((chief, world.month));
    case.warnings = 0;
    world.stats.recourse.licences += 1;
    world.stats.recourse.fees += had;
    let text = format!("{} paid {} {had:.0} months of food for leave to keep their {}", person(house.keeper), person(chief), what(&house));
    world.chronicle(ChronicleKind::Blood, 0, house.tribe, text);
}

/// A gift to whoever has the ruler's ear: their priest if it is their faith that
/// minds, the keeper's governor, or the ruler. It may come out.
fn gift(world: &mut World, h: usize, chief: SimId, case: &mut Case, forbids: f32) {
    let house = world.houses[h];
    let keeper = house.keeper;
    let has = crime::means(world, keeper);
    let scruple = 1.0 - 0.7 * t(world, keeper, Trait::Tradition);
    if has < 2.0 * LEAST_GIFT || !chance(world, GIFTS * scruple) {
        return;
    }
    let faith = world.sim(chief).faith;
    let priest = (forbids > 0.0).then(|| belief::priest_of(world, &world.tribe, faith)).flatten();
    let governor = statecraft::governor_of(world, keeper);
    let home = crime::liable(world, keeper);
    let taker = priest.or(governor).filter(|&x| x != chief && crime::liable(world, x) != home).unwrap_or(chief);
    if crime::liable(world, taker) == home { return }
    let sum = (GIFT * has).max(LEAST_GIFT);
    let had = crime::pay_at_home(world, keeper, taker, sum);
    world.stats.recourse.gifts += 1;
    world.stats.recourse.given += had;
    let rivals = fellows(world, chief, keeper).len() + about(world, &house, &[keeper, taker]).iter().filter(|&&x| sore(world, x, keeper) > 0.1).count();
    // Someone who wants nothing and keeps to the old ways takes it to the ruler.
    let honest = grasp(world, taker) == 0.0 && t(world, taker, Trait::Tradition) > 0.6;
    let out = EXPOSED + PRYING * rivals.min(5) as f32 + if honest { 0.5 } else { 0.0 };
    if chance(world, out) {
        world.stats.recourse.exposed += 1;
        case.exposed = true;
        case.warnings += 1;
        let s = world.sim_mut(keeper);
        s.infamy += 0.5 * vice::DISGRACE * (1.0 - s.infamy);
        let text = format!("It came out that {} had sent gifts to {} to be left alone", person(keeper), person(taker));
        world.chronicle(ChronicleKind::Blood, 1, house.tribe, text);
        return;
    }
    let sway = if Some(taker) == priest {
        // A priest's word goes as far as the ruler is devout.
        0.7 * world.sim(chief).norms[culture::FAITH]
    } else if taker == chief {
        0.3 + 0.6 * grasp(world, chief)
    } else {
        0.2 + 0.4 * t(world, taker, Trait::Loyalty)
    };
    case.favour = Some((world.month + FAVOUR, sway.min(0.9)));
}

/// Whoever carries most weight with the ruler and will speak for the keeper.
fn seek_patron(world: &mut World, h: usize, chief: SimId, case: &mut Case, forbids: f32) {
    let house = world.houses[h];
    let keeper = house.keeper;
    if case.patron.is_some() {
        return;
    }
    let home = crime::liable(world, keeper);
    let free = |x: SimId| x != chief && world.sim(x).alive && world.sim(x).is_adult() && world.tribe.members.contains(&x) && crime::liable(world, x) != home;
    let mut asked: Vec<Patron> = Vec::new();
    let mut nobles: Vec<SimId> = world.tribe.members.iter().copied().filter(|&x| free(x) && nobility::noble(world, x)).collect();
    nobles.sort_unstable();
    asked.extend(nobles.into_iter().max_by(|&a, &b| world.sim(a).rank.total_cmp(&world.sim(b).rank).then(b.cmp(&a))).map(Patron::Noble));
    let merchants = guilds::houses(world).into_iter().map(|g| world.guilds[g as usize].master).filter(|&x| free(x));
    asked.extend(merchants.min().map(Patron::Merchant));
    if forbids == 0.0 {
        let faith = world.sim(chief).faith;
        asked.extend(belief::priest_of(world, &world.tribe, faith).filter(|&x| free(x)).map(Patron::Temple));
    }
    asked.extend(guilds::formal_of(world, keeper).map(|g| world.guilds[g].master).filter(|&x| free(x)).map(Patron::Guild));
    if !fellows(world, chief, keeper).is_empty() {
        asked.push(Patron::Innkeepers);
    }
    let best = asked.into_iter().max_by(|&a, &b| weight(world, a, chief, keeper).total_cmp(&weight(world, b, chief, keeper)));
    let Some(patron) = best else { return };
    let ill = patron.who().map_or(0.0, |x| sore(world, x, keeper));
    if chance(world, AGREES / (1.0 + 4.0 * ill)) {
        case.patron = Some(patron);
        world.stats.recourse.patrons += 1;
    }
}

/// What people say of a keeper when it comes to it.
struct Witnesses {
    friends: Vec<SimId>,
    accusers: usize,
}

fn witnesses(world: &World, house: &House, not: &[SimId]) -> Witnesses {
    let keeper = house.keeper;
    let mut heard = Witnesses { friends: Vec::new(), accusers: 0 };
    for x in about(world, house, not) {
        let s = world.sim(x);
        let owes = world.tabs.iter().any(|t| (t.debtor, t.keeper) == (x, keeper) || (t.debtor, t.keeper) == (keeper, x));
        let rival = vice::keeps(world, x, Trade::Tavern).is_some();
        if rival || sore(world, x, keeper) > 0.1 {
            heard.accusers += 1;
        } else if s.thirst > 0.1 || owes || social::close_kin(s, world.sim(keeper)) || s.patron == Some(keeper) {
            heard.friends.push(x);
        }
    }
    heard
}

/// The ruler comes for a house: a hearing, perhaps a crowd, and whatever is taken.
fn hearing(world: &mut World, h: usize, chief: SimId, case: Case, forbids: f32) {
    let house = world.houses[h];
    let keeper = house.keeper;
    let judge = statecraft::governor_of(world, keeper).filter(|&g| g != keeper && world.sim(g).alive).unwrap_or(chief);
    let heard = witnesses(world, &house, &[keeper, chief, judge]);
    world.stats.recourse.hearings += 1;
    let spoken = case.patron.map_or(0.0, |p| weight(world, p, chief, keeper));
    let (yes, no) = (heard.friends.len() as f32 + 2.0 * spoken, heard.accusers as f32);
    let plea = (yes + 0.5) / (yes + no + 1.0);
    let greed = grasp(world, chief).max(grasp(world, judge));
    let lets_off = ACQUITS * plea * (1.0 - forbids) * (1.0 - 0.7 * greed) / (1.0 + 0.5 * case.warnings as f32) * if case.exposed { 0.3 } else { 1.0 };
    if crime::hearing::waits(world, judge) {
        let story = format!("{} keeps a {}. {} spoke for them and {} against. Closing it may bring a fine or a riot.",
            person(keeper), what(&house), heard.friends.len(), heard.accusers);
        let stands = move |w: &World| w.houses.get(h).is_some_and(|a| a.keeper == keeper && a.closed.is_none() && a.tribe == house.tribe)
            && [chief, keeper, judge].iter().all(|&i| w.sim(i).alive && w.sim(i).tribe == house.tribe);
        crime::hearing::plea(world, judge, 3, ["Leave the doors open", "Shut the doors"], story, stands, move |w, answer| {
            let spare = answer.map_or_else(|| chance(w, lets_off), |shut| !shut);
            let mut heard = heard;
            heard.friends.retain(|&x| w.sim(x).alive && w.tribe.members.contains(&x));
            settle_house(w, h, (chief, judge), case, heard, (greed, plea), spare);
        });
        return;
    }
    let spare = chance(world, lets_off);
    settle_house(world, h, (chief, judge), case, heard, (greed, plea), spare);
}

fn settle_house(world: &mut World, h: usize, (chief, judge): (SimId, SimId), case: Case, heard: Witnesses, (greed, plea): (f32, f32), spare: bool) {
    let house = world.houses[h];
    let keeper = house.keeper;
    let tribe = house.tribe;
    let what = what(&house);
    let no = heard.accusers as f32;
    if spare {
        world.stats.recourse.acquitted += 1;
        let case = Case { warnings: 0, ruler: Some(chief), until: world.month + LET_BE, exposed: false, secret: false, ..case };
        world.recourse.cases.insert(h, case);
        let text = format!("{} was heard before {} and kept their {what} open", person(keeper), person(judge));
        world.chronicle(ChronicleKind::Blood, 1, tribe, text);
        return;
    }
    let harsh = world.tribe.customs[culture::HARSHNESS];
    let infamy = world.sim(keeper).infamy;
    let mut share = FINES[(case.warnings as usize).min(3)] * (0.7 + 2.0 * greed.to_the(2.0)) * (0.5 + harsh) * (1.0 - 0.5 * plea) * (1.0 + infamy);
    share += if case.exposed { CAUGHT_LYING } else { 0.0 };
    let has = crime::means(world, keeper);
    let mut aside = 0.0;
    if case.hidden {
        if chance(world, FOUND + TOLD_ON * no.min(6.0)) {
            world.stats.recourse.found += 1;
            share += CAUGHT_LYING;
        } else {
            aside = HIDDEN * has;
        }
    }
    share = share.clamp(0.0, 1.0);
    let stopped = riot(world, chief, keeper, &heard.friends);
    let own_hearth = crime::liable(world, keeper) == crime::liable(world, chief);
    let mut taken = 0.0;
    if !stopped && !own_hearth {
        taken = crime::pay_at_home(world, keeper, chief, share * (has - aside));
        world.stats.recourse.seized[house.trade as usize] += 1;
        world.stats.recourse.reduced += (share < vice::FINE) as u32;
        world.stats.recourse.taken.push(taken);
    }
    world.stats.recourse.kept += aside;
    world.houses[h].closed = Some(world.month);
    world.stats.vice.shut[house.trade as usize] += 1;
    forget(world, h);
    let s = world.sim_mut(keeper);
    s.infamy += vice::DISGRACE * (1.0 - s.infamy);
    violence::resent(world, keeper, chief, vice::CHEATED, Cause::Judged);
    for &x in &heard.friends {
        if world.sim(x).alive && !social::close_kin(world.sim(x), world.sim(chief)) {
            world.sim_mut(x).grievance += SOURED;
            violence::resent(world, x, chief, SOURED, Cause::Judged);
        }
    }
    let warned = match case.warnings {
        0 => " without a word of warning",
        1 => " after one warning",
        _ => " after warnings that went unheeded",
    };
    let text = if stopped {
        format!("{} had the {what} of {} shut{warned}, but their friends drove off the collectors", person(chief), person(keeper))
    } else if own_hearth {
        format!("{} had the {what} of {} shut{warned}", person(chief), person(keeper))
    } else {
        format!("{} had the {what} of {} shut{warned}, and took {taken:.0} months of food from them", person(chief), person(keeper))
    };
    world.chronicle(ChronicleKind::Blood, 1, tribe, text);
    after(world, &house, chief, taken, has);
}

/// The keeper's friends may go for the collectors. Whether they drive them off.
fn riot(world: &mut World, chief: SimId, keeper: SimId, friends: &[SimId]) -> bool {
    let bold = |x: SimId| world.sim(x).grievance > 0.15 || world.sim(x).t(Trait::Ambition) > 60.0 || sore(world, x, chief) > 0.1;
    let crowd: Vec<SimId> = friends.iter().copied().filter(|&x| bold(x) && !social::close_kin(world.sim(x), world.sim(chief))).collect();
    let n = crowd.len() as f32;
    let fierce = 0.5 + world.tribe.customs[culture::FEROCITY];
    if !chance(world, RIOTS * fierce * n / (n + 3.0)) {
        return false;
    }
    world.stats.recourse.riots += 1;
    let division = world.tribe.customs[culture::DIVISION];
    let power = |x: SimId| social::fighting_power(world, world.sim(x), division);
    let theirs: f32 = crowd.iter().map(|&x| power(x)).sum();
    // The ruler sends a few of their own, the hardest there are.
    let serves = |&x: &SimId| {
        let s = world.sim(x);
        s.alive && s.is_adult() && (s.patron == Some(chief) || s.retainer_of == Some(chief)) && x != keeper && !crowd.contains(&x)
    };
    let mut men: Vec<f32> = world.tribe.members.iter().copied().filter(serves).map(power).collect();
    men.sort_by(|a, b| b.total_cmp(a));
    let ruler = power(chief) + men.iter().take(COLLECTORS).sum::<f32>();
    if chance(world, theirs / (theirs + ruler).max(1e-3)) {
        world.stats.recourse.driven_off += 1;
        for &x in &crowd {
            violence::resent(world, chief, x, SOURED, Cause::Beaten);
        }
        return true;
    }
    for &x in &crowd {
        if chance(world, 0.3) {
            world.stats.recourse.beaten += 1;
            world.sim_mut(x).beaten_until = world.month + 1 + crime::BEATEN_MONTHS;
            violence::resent(world, x, chief, SOURED, Cause::Beaten);
        }
    }
    false
}

/// What a keeper does who has had their house shut: remember what was taken, leave,
/// or open up again where nobody is meant to look.
fn after(world: &mut World, house: &House, chief: SimId, taken: f32, had: f32) {
    let keeper = house.keeper;
    // Whoever is leaving already, after losing another house, is only told of once.
    if !world.sim(keeper).alive || world.exiles.iter().any(|x| x.0 == keeper) {
        return;
    }
    let lost = if had > 0.0 { taken / had } else { 0.0 };
    let restless = t(world, keeper, Trait::Ambition);
    if world.cfg.outcasts && !world.sim(keeper).is_bound(world.month) && chance(world, FLEES * restless * lost) {
        world.stats.recourse.fled += 1;
        world.exiles.push((keeper, house.tribe));
        let text = format!("{} took what they had left and went to live among others than the {}", person(keeper), people(house.tribe));
        world.chronicle(ChronicleKind::Blood, 1, house.tribe, text);
        return;
    }
    if taken >= 1.0 {
        world.recourse.claims.push(Claim { keeper, from: chief, tribe: house.tribe, sum: taken, month: world.month, refused: None });
    }
    let sly = 1.0 - t(world, keeper, Trait::Tradition);
    if chance(world, UNDERGROUND * sly * (0.3 + lost)) {
        world.stats.recourse.secret += 1;
        world.stats.vice.opened[house.trade as usize] += 1;
        let h = world.houses.len();
        world.houses.push(House { opened: world.month, closed: None, takings: 0.0, last: world.month, ..*house });
        world.recourse.cases.insert(h, Case { secret: true, ..Case::default() });
        let text = format!("{} went on keeping their {} behind a shut door", person(keeper), what(house));
        world.chronicle(ChronicleKind::Blood, 0, house.tribe, text);
    }
}

/// Keepers ask for what was taken back: of the next ruler, of an overlord, or of the
/// nobles where they sit in council.
pub(crate) fn appeals(world: &mut World) {
    if world.recourse.claims.is_empty() {
        return;
    }
    let tribe = world.tribe.id;
    let mut claims = std::mem::take(&mut world.recourse.claims);
    claims.retain_mut(|claim| {
        // The dead ask nothing, and in time nobody remembers, whatever has become of their people.
        let stands = world.month - claim.month <= REMEMBERED && world.sim(claim.keeper).alive;
        stands && (claim.tribe != tribe || appeal(world, claim))
    });
    world.recourse.claims = claims;
}

/// Who would hear someone who was stripped by `from`.
fn hearer(world: &World, claim: &Claim) -> Option<SimId> {
    let alive = |x: &SimId| *x != claim.keeper && world.sim(*x).alive;
    let chief = world.tribe.chief.filter(alive);
    if let Some(next) = chief.filter(|&c| c != claim.from) {
        return Some(next);
    }
    let lord = world.tribe.pays_to.and_then(|b| world.tribe_index(b.to)).and_then(|l| world.tribes[l].chief).filter(alive);
    if lord.is_some() {
        return lord;
    }
    if !matches!(world.tribe.state.regime, Regime::Council | Regime::League) {
        return None;
    }
    let sits = |&x: &SimId| alive(&x) && x != claim.from && world.sim(x).is_adult() && nobility::noble(world, x);
    let mut nobles: Vec<SimId> = world.tribe.members.iter().copied().filter(sits).collect();
    nobles.sort_unstable();
    nobles.into_iter().max_by(|&a, &b| world.sim(a).rank.total_cmp(&world.sim(b).rank).then(b.cmp(&a)))
}

/// A month of one claim. Whether it still stands.
fn appeal(world: &mut World, claim: &mut Claim) -> bool {
    let keeper = claim.keeper;
    if !world.tribe.members.contains(&keeper) {
        return true;
    }
    let Some(judge) = hearer(world, claim).filter(|&j| claim.refused != Some(j)) else { return true };
    // Whoever rules there now is who would have to pay, and there is no asking while nobody can.
    let pays = |&c: &SimId| crime::liable(world, c) != crime::liable(world, keeper) && world.sim(c).alive && crime::means(world, c) > 0.0;
    let Some(payer) = world.tribe.chief.filter(pays) else { return true };
    if !chance(world, ASKS * (0.3 + t(world, keeper, Trait::Ambition))) {
        return true;
    }
    world.stats.recourse.appeals += 1;
    let mut heard = HEARD * (0.3 + t(world, judge, Trait::Generosity)) * (1.0 - belief::dry(world, world.sim(judge)));
    if sore(world, judge, claim.from) > 0.0 {
        heard *= 1.5;
    }
    if social::close_kin(world.sim(judge), world.sim(claim.from)) {
        heard *= 0.3;
    }
    if sore(world, judge, keeper) > 0.0 {
        heard *= 0.3;
    }
    if crime::hearing::waits(world, judge) {
        let original = *claim;
        let story = format!("{} asks for part of the {:.1} months of food taken by {}. The present ruler must pay.", person(keeper), claim.sum, person(claim.from));
        let stands = move |w: &World| w.recourse.claims.contains(&original) && w.sim(keeper).alive && w.sim(payer).alive
            && w.tribe_index(original.tribe).is_some_and(|t| w.tribes[t].chief == Some(payer) && w.tribes[t].members.contains(&keeper));
        crime::hearing::plea(world, judge, 2, ["Refuse the claim", "Order restitution"], story, stands, move |w, answer| {
            let Some(i) = w.recourse.claims.iter().position(|c| *c == original) else { return };
            let mut claim = original;
            let grant = answer.unwrap_or_else(|| chance(w, heard));
            if return_goods(w, &mut claim, judge, payer, grant) {
                w.recourse.claims[i] = claim;
            } else { w.recourse.claims.remove(i); }
        });
        return true;
    }
    let grant = chance(world, heard);
    return_goods(world, claim, judge, payer, grant)
}

fn return_goods(world: &mut World, claim: &mut Claim, judge: SimId, payer: SimId, grant: bool) -> bool {
    let keeper = claim.keeper;
    if !grant {
        claim.refused = Some(judge);
        return true;
    }
    // It comes out of the ruler's own stores and purse, whoever judged, and takes no more
    // than a share of them.
    let due = (RETURNS * claim.sum).min(MOST_BACK * crime::means(world, payer));
    let back = crime::pay_at_home(world, payer, keeper, due);
    if back <= 0.0 {
        return true;
    }
    world.stats.recourse.won += 1;
    world.stats.recourse.returned += back;
    let text = format!("{} had {back:.0} months of food given back to {}, who had lost it to {}", person(judge), person(keeper), person(claim.from));
    world.chronicle(ChronicleKind::Blood, 1, claim.tribe, text);
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bosses::tests::world as tribe;
    use crate::sim::Sex;
    use crate::tabs::Tab;

    /// A tribe of twelve in one camp, the sixth of whom is chief and the first keeps a
    /// tavern, with nothing hidden in anybody's nature but what a test puts there.
    fn world(seed: u64) -> (World, Vec<SimId>) {
        let (mut w, m) = tribe(12, 1);
        w.cfg.recourse = true;
        w.recourse_rng = rand::SeedableRng::seed_from_u64(seed);
        for &id in &m {
            let s = w.sim_mut(id);
            (s.store, s.grain, s.coin, s.patron, s.sex, s.sits_out) = (0.0, 0.0, 0.0, None, Sex::Male, false);
            (s.mother, s.father, s.children, s.age) = (None, None, Vec::new(), 30 * 12);
            (s.infamy, s.grievance, s.thirst) = (0.0, 0.0, 0.0);
            s.grudges.clear();
        }
        w.tribe.chief = Some(m[5]);
        w.tribe.customs[culture::HARSHNESS] = 0.8;
        w.month = 100;
        w.sim_mut(m[0]).store = 20.0;
        w.houses.push(House { trade: Trade::Tavern, keeper: m[0], tribe: w.tribe.id, cell: 0, opened: 90, closed: None, takings: 2.0, last: 100 });
        (w, m)
    }

    fn food(w: &World) -> f32 {
        w.sims.iter().map(|s| s.store + s.grain - s.starvation).sum()
    }

    fn coin(w: &World) -> f32 {
        w.sims.iter().map(|s| s.coin).sum()
    }

    fn set(w: &mut World, id: SimId, which: Trait, v: f32) {
        w.sim_mut(id).traits.set(which, v);
    }

    /// Nothing is made or lost by any of it, only handed on.
    fn balanced(w: &World, had: f32, coins: f32) {
        assert!((food(w) - had).abs() < 1e-3 && (coin(w) - coins).abs() < 1e-3, "{} {had}", food(w));
    }

    #[test]
    fn a_warning_comes_first_and_the_keeper_has_time_to_answer_it() {
        let mut warned = 0;
        for seed in 0..40 {
            let (mut w, m) = world(seed);
            set(&mut w, m[5], Trait::Ambition, 20.0);
            let (had, coins) = (food(&w), coin(&w));
            month(&mut w, 0, m[5], 100.0, 0.0, 1.0);
            balanced(&w, had, coins);
            assert!(w.stats.recourse.warnings == 1 && w.stats.recourse.hearings == 0 && w.stats.vice.shut == [0, 0]);
            if w.houses[0].closed.is_some() || case(&w, 0).licence.is_some() {
                continue;
            }
            warned += 1;
            let c = case(&w, 0);
            // A gift that came out counts as a warning of its own.
            assert_eq!((c.warnings, c.ruler, c.until), (1 + c.exposed as u8, Some(m[5]), 100 + GRACE));
            // Nothing more until the time is up.
            month(&mut w, 0, m[5], 100.0, 0.0, 1.0);
            assert_eq!(w.stats.recourse.warnings, 1);
        }
        assert!(warned > 10, "{warned}");
    }

    #[test]
    fn a_keeper_pays_from_the_hearth_where_the_takings_went() {
        let (mut w, m) = world(1);
        (w.cfg.household_stores, w.cfg.guards) = (true, false);
        let (keeper, husband, chief) = (m[0], m[1], m[5]);
        w.sim_mut(keeper).sex = Sex::Female;
        crate::marriage::marry(&mut w, husband, keeper);
        set(&mut w, chief, Trait::Ambition, 100.0);
        set(&mut w, chief, Trait::Generosity, 0.0);
        w.tribe.customs[culture::HARSHNESS] = 1.0;
        w.recourse.cases.insert(0, Case { patron: Some(Patron::Noble(husband)), ..Case::default() });
        upkeep(&mut w, 0, true);
        assert!(case(&w, 0).patron.is_none() && w.stats.recourse.shares == 0.0);
        let mut c = Case::default();
        for _ in 0..20 {
            license(&mut w, 0, chief, &mut c, 0.0);
            if c.licence.is_some() { break }
        }
        let paid = w.stats.recourse.fees;
        assert!(paid > 0.0 && c.licence.is_some());
        assert_eq!((w.sim(keeper).store, w.sim(husband).store), (0.0, 20.0 - paid));
        hearing(&mut w, 0, chief, Case { warnings: 3, exposed: true, ..Case::default() }, 1.0);
        assert!((w.stats.recourse.taken[0] + paid - 20.0).abs() < 1e-3);
        assert_eq!(w.sim(husband).store, 0.0);
        balanced(&w, 20.0, 0.0);
    }

    #[test]
    fn shutting_a_spouses_house_records_no_zero_seizure() {
        let (mut w, m) = world(1);
        (w.cfg.household_stores, w.cfg.guards) = (true, false);
        let (keeper, chief) = (m[0], m[5]);
        w.sim_mut(keeper).sex = Sex::Female;
        w.sim_mut(chief).sex = Sex::Male;
        crate::marriage::marry(&mut w, chief, keeper);
        hearing(&mut w, 0, chief, Case { warnings: 3, exposed: true, ..Case::default() }, 1.0);
        assert_eq!(w.stats.recourse.seized.iter().sum::<u32>(), 0);
        assert!(w.stats.recourse.taken.is_empty());
        assert!(w.chronicle.iter().all(|e| !e.text.contains("0 months of food")));
    }

    #[test]
    fn a_licence_keeps_the_ruler_off_until_a_new_one_will_not_have_it() {
        let (mut bought, mut honoured, mut thrown_out) = (0, 0, 0);
        for seed in 0..40 {
            let (mut w, m) = world(seed);
            set(&mut w, m[5], Trait::Ambition, 100.0);
            set(&mut w, m[5], Trait::Generosity, 0.0);
            let (had, coins) = (food(&w), coin(&w));
            let mut c = Case::default();
            license(&mut w, 0, m[5], &mut c, 0.0);
            balanced(&w, had, coins);
            if c.licence.is_none() {
                continue;
            }
            bought += 1;
            assert!(w.sim(m[5]).store > 0.0 && w.stats.recourse.fees > 0.0);
            w.recourse.cases.insert(0, c);
            for _ in 0..24 {
                w.month += 1;
                month(&mut w, 0, m[5], 100.0, 0.0, 1.0);
            }
            assert!(w.stats.recourse.warnings == 0 && w.houses[0].closed.is_none(), "left alone");
            assert!(w.stats.recourse.fees > LEAST_FEE, "for a fee each year");
            balanced(&w, had, coins);
            // A new ruler who forbids it won't have it.
            month(&mut w, 0, m[6], 0.0, 1.0, 1.0);
            thrown_out += w.stats.recourse.revoked;
            let (mut w, m) = world(seed);
            w.recourse.cases.insert(0, Case { licence: Some((m[5], 100)), ..Case::default() });
            set(&mut w, m[6], Trait::Tradition, 100.0);
            month(&mut w, 0, m[6], 100.0, 0.0, 1.0);
            honoured += case(&w, 0).licence.is_some_and(|l| l.0 == m[6]) as u32;
        }
        assert!(bought > 5 && thrown_out == bought && honoured == bought, "{bought} {honoured} {thrown_out}");
    }

    #[test]
    fn gifts_buy_time_unless_they_come_out_and_then_make_it_worse() {
        let (mut bought, mut out) = (0, 0);
        for seed in 0..80 {
            let (mut w, m) = world(seed);
            set(&mut w, m[0], Trait::Tradition, 0.0);
            set(&mut w, m[5], Trait::Ambition, 100.0);
            set(&mut w, m[5], Trait::Generosity, 0.0);
            let (had, coins) = (food(&w), coin(&w));
            let mut c = Case::default();
            gift(&mut w, 0, m[5], &mut c, 0.0);
            balanced(&w, had, coins);
            if let Some((until, sway)) = c.favour {
                bought += 1;
                assert!(until == 100 + FAVOUR && sway > 0.5 && shield(&w, &c, m[5], m[0]) < 0.5);
            }
            if c.exposed {
                out += 1;
                assert!(c.favour.is_none() && c.warnings == 1 && w.sim(m[0]).infamy > 0.0);
            }
        }
        assert!(bought > 20 && out > 0, "{bought} {out}");
    }

    #[test]
    fn a_patron_is_paid_a_share_and_their_word_holds_the_ruler_back() {
        let mut found = 0;
        for seed in 0..20 {
            let (mut w, m) = world(seed);
            w.houses.push(House { trade: Trade::Tavern, keeper: m[1], tribe: w.tribe.id, cell: 0, opened: 90, closed: None, takings: 2.0, last: 100 });
            let mut c = Case::default();
            seek_patron(&mut w, 0, m[5], &mut c, 0.0);
            let Some(p) = c.patron else { continue };
            found += 1;
            assert_eq!(p, Patron::Innkeepers);
            assert!(shield(&w, &c, m[5], m[0]) < 1.0);
            let patron = Patron::Noble(m[2]);
            w.recourse.cases.insert(0, Case { patron: Some(patron), ..c });
            let (had, coins) = (food(&w), coin(&w));
            upkeep(&mut w, 0, true);
            balanced(&w, had, coins);
            assert!(w.sim(m[2]).store > 0.0 && w.stats.recourse.shares > 0.0);
            // A dead patron speaks for nobody.
            w.sim_mut(m[2]).alive = false;
            upkeep(&mut w, 0, true);
            assert_eq!(case(&w, 0).patron, None);
        }
        assert!(found > 5, "{found}");
    }

    #[test]
    fn the_ruler_can_spare_a_house_and_hear_a_claim_from_abroad() {
        use crate::living::{self, Deed::*};
        let (mut w, m) = world(1);
        living::play_here(&mut w, m[5]);
        hearing(&mut w, 0, m[5], Case::default(), 1.0);
        assert!(w.houses[0].closed.is_none());
        w.activate(0);
        living::offered(&w, Acquit(1));
        living::act(&mut w, crate::god::Act::Do(Acquit(1))).unwrap();
        assert_eq!(w.stats.recourse.acquitted, 1);

        let (mut w, m) = under_a_lord(1);
        w.sim_mut(m[5]).store = 30.0;
        w.sim_mut(m[7]).tribe = 99;
        living::play_here(&mut w, m[7]);
        for _ in 0..100 {
            if w.stats.recourse.appeals > 0 { break; }
            appeals(&mut w);
        }
        assert_eq!(w.stats.recourse.won, 0);
        w.activate(0);
        living::offered(&w, Guilty(1));
        living::act(&mut w, crate::god::Act::Do(Guilty(1))).unwrap();
        assert_eq!(w.stats.recourse.won, 1);
        assert!(w.recourse.claims.is_empty());
    }

    #[test]
    fn friends_and_patience_tell_at_a_hearing() {
        let run = |friends: bool, warnings: u8| {
            let (mut off, mut taken) = (0, 0.0);
            for seed in 0..200 {
                let (mut w, m) = world(seed);
                set(&mut w, m[5], Trait::Ambition, 20.0);
                set(&mut w, m[0], Trait::Ambition, 0.0);
                set(&mut w, m[0], Trait::Tradition, 100.0);
                for &x in &m[1..5] {
                    if friends {
                        w.tabs.push(Tab { debtor: x, keeper: m[0], owed: 1.0, since: 0, word: None });
                    } else {
                        violence::resent(&mut w, x, m[0], 0.5, Cause::Beaten);
                    }
                }
                let (had, coins) = (food(&w), coin(&w));
                hearing(&mut w, 0, m[5], Case { warnings, ..Case::default() }, 0.0);
                balanced(&w, had, coins);
                off += w.stats.recourse.acquitted;
                taken += w.stats.recourse.taken.iter().sum::<f32>();
                if w.houses[0].closed.is_some() {
                    assert_eq!(w.stats.vice.shut, [0, 1]);
                }
            }
            (off, taken / (200 - off) as f32)
        };
        let (friends, accused, warned) = (run(true, 0), run(false, 0), run(true, 3));
        assert!(friends.0 > 2 * accused.0 && friends.1 < accused.1, "{friends:?} {accused:?}");
        assert!(warned.0 < friends.0 && warned.1 > 1.5 * friends.1, "{warned:?} {friends:?}");
    }

    #[test]
    fn a_grasping_ruler_takes_all_from_one_who_lied_to_them() {
        let (mut w, m) = world(1);
        set(&mut w, m[5], Trait::Ambition, 100.0);
        set(&mut w, m[5], Trait::Generosity, 0.0);
        w.tribe.customs[culture::HARSHNESS] = 1.0;
        let had = food(&w);
        hearing(&mut w, 0, m[5], Case { warnings: 3, exposed: true, ..Case::default() }, 1.0);
        assert!((w.stats.recourse.taken[0] - 20.0).abs() < 1e-3 && (food(&w) - had).abs() < 1e-3, "{:?}", w.stats.recourse.taken);
    }

    #[test]
    fn hidden_goods_are_safe_unless_somebody_talks() {
        let (mut safe, mut found) = (0, 0);
        for seed in 0..60 {
            let (mut w, m) = world(seed);
            set(&mut w, m[5], Trait::Ambition, 20.0);
            let had = food(&w);
            hearing(&mut w, 0, m[5], Case { hidden: true, ..Case::default() }, 1.0);
            assert!((food(&w) - had).abs() < 1e-3);
            found += w.stats.recourse.found;
            safe += (w.stats.recourse.kept > 0.0) as u32;
            if w.stats.recourse.kept > 0.0 {
                assert!(w.stats.recourse.taken[0] <= 20.0 * (1.0 - HIDDEN) + 1e-3);
            }
        }
        assert!(safe > 30 && found > 0, "{safe} {found}");
    }

    #[test]
    fn a_keepers_friends_may_drive_off_the_collectors() {
        let (mut stopped, mut beaten) = (0, 0);
        for seed in 0..400 {
            let (mut w, m) = world(seed);
            w.tribe.customs[culture::FEROCITY] = 1.0;
            let friends = &m[1..5];
            friends.iter().for_each(|&x| w.sim_mut(x).grievance = 1.0);
            stopped += riot(&mut w, m[5], m[0], friends) as u32;
            beaten += w.stats.recourse.beaten;
        }
        assert!(stopped > 5 && beaten > 0, "{stopped} {beaten}");
    }

    #[test]
    fn the_next_ruler_may_give_some_of_it_back() {
        let mut won = 0;
        for seed in 0..40 {
            let (mut w, m) = world(seed);
            (w.cfg.household_stores, w.cfg.guards) = (true, true);
            w.sim_mut(m[6]).sex = Sex::Female;
            crate::marriage::marry(&mut w, m[7], m[6]);
            w.sim_mut(m[7]).store = 30.0;
            set(&mut w, m[6], Trait::Generosity, 100.0);
            set(&mut w, m[0], Trait::Ambition, 100.0);
            w.recourse.claims.push(Claim { keeper: m[0], from: m[5], tribe: w.tribe.id, sum: 10.0, month: 100, refused: None });
            let (had, coins) = (food(&w), coin(&w));
            (0..100).for_each(|_| appeals(&mut w));
            assert_eq!(w.stats.recourse.appeals, 0, "nothing while the same one rules");
            w.tribe.chief = Some(m[6]);
            (0..100).for_each(|_| appeals(&mut w));
            balanced(&w, had, coins);
            if w.stats.recourse.won > 0 {
                won += 1;
                assert_eq!((w.sim(m[6]).store, w.sim(m[7]).store), (0.0, 30.0 - 10.0 * RETURNS));
                assert!((w.stats.recourse.returned - 10.0 * RETURNS).abs() < 1e-3 && w.recourse.claims.is_empty());
            }
        }
        assert!(won > 10, "{won}");
    }

    #[test]
    fn some_go_elsewhere_or_go_on_in_secret() {
        let (mut fled, mut secret) = (0, 0);
        for seed in 0..100 {
            let (mut w, m) = world(seed);
            set(&mut w, m[0], Trait::Ambition, 100.0);
            set(&mut w, m[0], Trait::Tradition, 0.0);
            w.cfg.outcasts = true;
            let house = w.houses[0];
            w.houses[0].closed = Some(w.month);
            after(&mut w, &house, m[5], 10.0, 20.0);
            fled += w.stats.recourse.fled;
            assert_eq!(w.exiles.len() as u32, w.stats.recourse.fled);
            if w.stats.recourse.secret > 0 {
                secret += 1;
                assert!(crate::recourse::secret(&w, 1) && w.houses[1].keeper == m[0] && w.houses[1].closed.is_none());
                // Once nobody minds, the door stands open.
                upkeep(&mut w, 1, false);
                assert!(!crate::recourse::secret(&w, 1));
            }
        }
        assert!(fled > 3 && secret > 3, "{fled} {secret}");
    }

    #[test]
    fn a_warned_keeper_may_give_up_company_or_shut_their_own_door() {
        let (mut mends, mut shuts) = (0, 0);
        for seed in 0..60 {
            let (mut w, m) = world(seed);
            w.sim_mut(m[4]).knows |= crate::tech::with(&[crate::tech::Tech::Coinage]);
            assert!(vice::has_company(&w) && vice::keeps_brothel(&w, m[0]));
            set(&mut w, m[0], Trait::Tradition, 100.0);
            set(&mut w, m[0], Trait::Loyalty, 100.0);
            set(&mut w, m[0], Trait::Ambition, 20.0);
            let (had, coins) = (food(&w), coin(&w));
            warn(&mut w, 0, m[5], Case::default(), 0.0);
            balanced(&w, had, coins);
            if w.houses[0].closed.is_some() {
                shuts += 1;
                assert!(w.stats.vice.shut == [0, 0] && w.recourse.cases.is_empty() && w.sim(m[0]).infamy == 0.0, "nothing is taken");
            } else if mended(&w, 0) {
                mends += 1;
                assert!(!vice::keeps_brothel(&w, m[0]));
            }
        }
        assert!(mends > 10 && shuts > 5, "{mends} {shuts}");
    }

    #[test]
    fn switched_off_nothing_is_drawn_and_nobody_is_spared() {
        let (mut w, _) = world(1);
        w.cfg.recourse = false;
        let had = w.recourse_rng.clone();
        w.recourse.cases.insert(0, Case { mended: true, secret: true, ..Case::default() });
        assert!(!mended(&w, 0) && !secret(&w, 0) && w.recourse_rng == had);
        w.recourse.cases.clear();
        w.tribe.customs[culture::HARSHNESS] = 1.0;
        (0..600).for_each(|_| {
            w.month += 1;
            w.houses[0].last = w.month;
            vice::watch_over(&mut w);
        });
        assert!(w.houses[0].closed.is_some() && w.recourse_rng == had && w.stats.recourse == Tally::default() && w.recourse.cases.is_empty());
    }

    /// Everybody knows what a coin is, and some have nothing else to pay with. With
    /// `open`, what is taken for a price is for each to say (`money`).
    fn coined(w: &mut World, m: &[SimId], open: bool, purses: &[(usize, f32)]) {
        if open {
            (w.cfg.free_prices, w.cfg.emergent_money) = (true, true);
            w.prices.insert(0, crate::trade::Prices::USUAL);
            w.market_of.insert(0, 0);
        }
        for &id in m {
            let s = w.sim_mut(id);
            s.knows |= crate::tech::with(&[crate::tech::Tech::Coinage]);
            // They have seen others take it.
            if open {
                crate::money::tests::expects(w, id, crate::money::Kind::Coin, 1.0);
            }
        }
        for &(k, coins) in purses {
            (w.sim_mut(m[k]).store, w.sim_mut(m[k]).coin) = (0.0, coins);
        }
        assert_eq!(crate::money::on(w), open);
    }

    #[test]
    fn coin_is_only_handed_on_however_it_is_paid() {
        for open in [false, true] {
            let (mut licensed, mut gifts, mut shares, mut seized, mut returned) = (0, 0, 0, 0, 0);
            for seed in 0..40 {
                let paid = |w: &World, m: &[SimId], to: usize, had: (f32, f32)| {
                    balanced(w, had.0, had.1);
                    (w.sim(m[to]).coin > 0.0) as u32
                };
                let (mut w, m) = world(seed);
                coined(&mut w, &m, open, &[(0, 20.0)]);
                set(&mut w, m[5], Trait::Ambition, 100.0);
                set(&mut w, m[5], Trait::Generosity, 0.0);
                let had = (food(&w), coin(&w));
                license(&mut w, 0, m[5], &mut Case::default(), 0.0);
                licensed += paid(&w, &m, 5, had);

                let (mut w, m) = world(seed);
                coined(&mut w, &m, open, &[(0, 20.0)]);
                set(&mut w, m[0], Trait::Tradition, 0.0);
                let had = (food(&w), coin(&w));
                gift(&mut w, 0, m[5], &mut Case::default(), 0.0);
                gifts += paid(&w, &m, 5, had);

                let (mut w, m) = world(seed);
                coined(&mut w, &m, open, &[(0, 20.0)]);
                w.recourse.cases.insert(0, Case { patron: Some(Patron::Noble(m[2])), ..Case::default() });
                let had = (food(&w), coin(&w));
                upkeep(&mut w, 0, true);
                shares += paid(&w, &m, 2, had);

                let (mut w, m) = world(seed);
                coined(&mut w, &m, open, &[(0, 20.0)]);
                let had = (food(&w), coin(&w));
                hearing(&mut w, 0, m[5], Case { warnings: 3, ..Case::default() }, 1.0);
                seized += paid(&w, &m, 5, had);

                let (mut w, m) = world(seed);
                coined(&mut w, &m, open, &[(6, 40.0)]);
                w.sim_mut(m[0]).store = 0.0;
                set(&mut w, m[6], Trait::Generosity, 100.0);
                set(&mut w, m[0], Trait::Ambition, 100.0);
                w.tribe.chief = Some(m[6]);
                w.recourse.claims.push(Claim { keeper: m[0], from: m[5], tribe: w.tribe.id, sum: 10.0, month: 100, refused: None });
                let had = (food(&w), coin(&w));
                (0..100).for_each(|_| appeals(&mut w));
                returned += paid(&w, &m, 0, had);
            }
            let all = [licensed, gifts, shares, seized, returned];
            assert!(all.iter().all(|&n| n > 5), "open {open}: {all:?}");
        }
    }

    #[test]
    fn what_one_ruler_was_sent_or_let_pass_binds_no_other() {
        let (mut w, m) = world(1);
        let was = Case { warnings: 2, ruler: Some(m[5]), until: 500, favour: Some((500, 0.9)), exposed: true, hidden: true, ..Case::default() };
        w.recourse.cases.insert(0, was);
        month(&mut w, 0, m[5], 0.0, 0.0, 1.0);
        assert_eq!(case(&w, 0), was, "while they rule, it stands");
        month(&mut w, 0, m[6], 0.0, 0.0, 1.0);
        assert_eq!(case(&w, 0), Case { hidden: true, ..Case::default() });
        // Nor does being let off.
        let mut let_off = 0;
        for seed in 0..60 {
            let (mut w, m) = world(seed);
            set(&mut w, m[5], Trait::Ambition, 20.0);
            hearing(&mut w, 0, m[5], Case::default(), 0.0);
            if w.stats.recourse.acquitted == 0 {
                continue;
            }
            let_off += 1;
            assert_eq!((case(&w, 0).ruler, case(&w, 0).until), (Some(m[5]), 100 + LET_BE));
            month(&mut w, 0, m[6], 100.0, 0.0, 1.0);
            assert!(w.stats.recourse.warnings + w.stats.recourse.hearings > 1 || case(&w, 0).until == 0);
        }
        assert!(let_off > 3, "{let_off}");
    }

    #[test]
    fn a_lenient_ruler_lets_it_all_lapse() {
        let (mut w, m) = world(1);
        let was = Case { warnings: 2, ruler: Some(m[5]), mended: true, secret: true, exposed: true, hidden: true, ..Case::default() };
        w.recourse.cases.insert(0, was);
        upkeep(&mut w, 0, true);
        assert_eq!(case(&w, 0), was);
        upkeep(&mut w, 0, false);
        assert_eq!(case(&w, 0), Case { ruler: Some(m[5]), hidden: true, ..Case::default() });
    }

    #[test]
    fn a_licence_is_not_renewed_against_a_faith_or_out_of_nothing() {
        let (mut w, m) = world(1);
        w.recourse.cases.insert(0, Case { licence: Some((m[5], 100)), ..Case::default() });
        w.month = 112;
        month(&mut w, 0, m[5], 0.0, 0.5, 1.0);
        assert!(case(&w, 0).licence.is_none() && w.stats.recourse.revoked == 1 && w.stats.recourse.fees == 0.0);
        let (mut w, m) = world(1);
        w.sim_mut(m[0]).store = 0.2;
        w.recourse.cases.insert(0, Case { licence: Some((m[5], 100)), ..Case::default() });
        w.month = 112;
        month(&mut w, 0, m[5], 0.0, 0.0, 1.0);
        assert!(case(&w, 0).licence.is_none() && w.sim(m[0]).store == 0.2 && w.stats.recourse.fees == 0.0, "half a fee buys nothing and is left to them");
        assert_eq!(leave_sold(1.0, 0.5), 0.0);
    }

    #[test]
    fn a_keeper_who_comes_to_rule_is_left_alone_and_starts_afresh_after() {
        let (mut w, m) = world(1);
        let was = Case { warnings: 2, ruler: Some(m[5]), until: 500, favour: Some((500, 0.9)), exposed: true, ..Case::default() };
        w.recourse.cases.insert(0, was);
        w.recourse.claims.push(Claim { keeper: m[0], from: m[5], tribe: w.tribe.id, sum: 10.0, month: 100, refused: None });
        w.tribe.chief = Some(m[0]);
        w.tribe.customs[culture::HARSHNESS] = 1.0;
        let had = food(&w);
        for _ in 0..60 {
            w.month += 1;
            w.houses[0].last = w.month;
            vice::watch_over(&mut w);
        }
        assert_eq!(case(&w, 0), was);
        assert!(w.houses[0].closed.is_none() && w.stats.recourse.appeals == 0 && w.recourse.claims.len() == 1 && food(&w) == had, "nobody pays themselves");
        month(&mut w, 0, m[6], 0.0, 0.0, 1.0);
        assert_eq!(case(&w, 0), Case::default());
    }

    #[test]
    fn claims_are_forgotten_even_where_their_people_are_no_more() {
        let (mut w, m) = world(1);
        let claim = Claim { keeper: m[0], from: m[5], tribe: 99, sum: 10.0, month: 100, refused: None };
        w.recourse.claims = vec![claim, Claim { keeper: m[1], ..claim }];
        w.sim_mut(m[1]).alive = false;
        appeals(&mut w);
        assert_eq!(w.recourse.claims, [claim], "the dead ask nothing");
        w.month = 100 + REMEMBERED + 1;
        appeals(&mut w);
        assert!(w.recourse.claims.is_empty());
    }

    /// The first was stripped by the chief, who still rules, under another people whose
    /// chief is the eighth.
    fn under_a_lord(seed: u64) -> (World, Vec<SimId>) {
        let (mut w, m) = world(seed);
        let mut lords = (*w.tribe).clone();
        (lords.id, lords.members, lords.chief) = (99, vec![m[7]], Some(m[7]));
        w.tribes.push(lords);
        w.tribe.members.retain(|&x| x != m[7]);
        w.tribe.pays_to = Some(crate::tribute::Bond { to: 99, since: 0, paid: 0.0 });
        set(&mut w, m[0], Trait::Ambition, 100.0);
        w.recourse.claims.push(Claim { keeper: m[0], from: m[5], tribe: w.tribe.id, sum: 10.0, month: 100, refused: None });
        (w, m)
    }

    #[test]
    fn an_overlord_may_make_a_ruler_give_it_back() {
        let mut won = 0;
        for seed in 0..40 {
            let (mut w, m) = under_a_lord(seed);
            w.sim_mut(m[5]).store = 30.0;
            set(&mut w, m[7], Trait::Generosity, 100.0);
            assert_eq!(hearer(&w, &w.recourse.claims[0]), Some(m[7]));
            let had = food(&w);
            (0..100).for_each(|_| appeals(&mut w));
            assert!((food(&w) - had).abs() < 1e-3);
            if w.stats.recourse.won > 0 {
                won += 1;
                assert!((w.sim(m[5]).store - 25.0).abs() < 1e-3, "out of the ruler's own");
            }
        }
        assert!(won > 10, "{won}");
    }

    #[test]
    fn a_council_of_nobles_may_hear_it() {
        let mut won = 0;
        for seed in 0..40 {
            let (mut w, m) = world(seed);
            w.sim_mut(m[5]).store = 30.0;
            w.noble_houses.push(crate::nobility::NobleHouse { id: 0, name: String::new(), founder: m[8], head: m[8], tribe: w.tribe.id, founded: 0, ended: None, members: vec![m[8]], horses: 0, chariots: 0, chiefs: 0, peak: 1, lands: Vec::new(), slight: 0.0 });
            w.sim_mut(m[8]).noble_house = Some(0);
            set(&mut w, m[8], Trait::Generosity, 100.0);
            set(&mut w, m[0], Trait::Ambition, 100.0);
            w.recourse.claims.push(Claim { keeper: m[0], from: m[5], tribe: w.tribe.id, sum: 10.0, month: 100, refused: None });
            (0..100).for_each(|_| appeals(&mut w));
            assert_eq!(w.stats.recourse.appeals, 0, "a chief alone hears nothing against themselves");
            w.tribe.state.regime = Regime::Council;
            assert_eq!(hearer(&w, &w.recourse.claims[0]), Some(m[8]));
            (0..100).for_each(|_| appeals(&mut w));
            won += w.stats.recourse.won;
        }
        assert!(won > 10, "{won}");
    }

    #[test]
    fn nobody_asks_while_nobody_can_pay_and_no_ruler_pays_more_than_a_share() {
        let (mut w, m) = under_a_lord(1);
        (0..100).for_each(|_| appeals(&mut w));
        w.tribe.chief = None;
        w.sim_mut(m[5]).store = 30.0;
        (0..100).for_each(|_| appeals(&mut w));
        assert_eq!((w.stats.recourse.appeals, w.recourse.claims.len()), (0, 1), "neither with nothing nor with nobody");
        let mut won = 0;
        for seed in 0..40 {
            let (mut w, m) = under_a_lord(seed);
            w.sim_mut(m[5]).store = 30.0;
            set(&mut w, m[7], Trait::Generosity, 100.0);
            w.recourse.claims[0].sum = 1000.0;
            (0..100).for_each(|_| appeals(&mut w));
            if w.stats.recourse.won > 0 {
                won += 1;
                assert!((w.stats.recourse.returned - 30.0 * MOST_BACK).abs() < 1e-3);
            }
        }
        assert!(won > 10, "{won}");
    }

    #[test]
    fn a_secret_door_is_found_out_in_time() {
        let (mut shut, mut open) = (0, 0);
        for seed in 0..60 {
            let (mut w, m) = world(seed);
            set(&mut w, m[5], Trait::Ambition, 20.0);
            for &x in &m[1..5] {
                w.tabs.push(Tab { debtor: x, keeper: m[0], owed: 1.0, since: 0, word: None });
            }
            w.recourse.cases.insert(0, Case { secret: true, ..Case::default() });
            for _ in 0..5000 {
                month(&mut w, 0, m[5], 100.0, 0.0, 1.0);
                if w.stats.recourse.unmasked > 0 {
                    break;
                }
            }
            assert_eq!((w.stats.recourse.unmasked, w.stats.recourse.hearings, w.stats.recourse.warnings), (1, 1, 0));
            if w.houses[0].closed.is_some() {
                shut += 1;
            } else {
                open += 1;
                assert!(!secret(&w, 0), "let off, they need hide it no longer");
            }
        }
        assert!(shut > 10 && open > 3, "{shut} {open}");
    }

    #[test]
    fn nothing_is_counted_as_taken_where_the_collectors_are_driven_off() {
        let mut driven = 0;
        for seed in 0..400 {
            let (mut w, m) = world(seed);
            w.tribe.customs[culture::FEROCITY] = 1.0;
            for &x in &m[1..5] {
                w.tabs.push(Tab { debtor: x, keeper: m[0], owed: 1.0, since: 0, word: None });
                w.sim_mut(x).grievance = 1.0;
            }
            hearing(&mut w, 0, m[5], Case { warnings: 3, ..Case::default() }, 1.0);
            let r = &w.stats.recourse;
            if r.driven_off == 0 {
                assert_eq!((r.seized, r.taken.len()), ([0, 1], 1));
                continue;
            }
            driven += 1;
            assert!(r.taken.is_empty() && r.seized == [0, 0] && r.reduced == 0, "{r:?}");
            assert!(w.houses[0].closed.is_some() && w.stats.vice.shut == [0, 1] && w.sim(m[0]).store == 20.0);
        }
        assert!(driven > 5, "{driven}");
    }

    #[test]
    fn a_keeper_is_no_fellow_or_collector_of_their_own() {
        let (mut w, m) = world(1);
        let house = w.houses[0];
        w.houses.push(House { cell: 1, ..house });
        w.houses.push(House { keeper: m[1], ..house });
        w.houses.push(House { keeper: m[1], cell: 1, ..house });
        assert_eq!(fellows(&w, m[5], m[0]), [m[1]]);
        // Their own patron's men, the keeper is not sent against their own door.
        let mut driven = [0, 0];
        for (k, follows) in [false, true].into_iter().enumerate() {
            for seed in 0..400 {
                let (mut w, m) = world(seed);
                w.tribe.customs[culture::FEROCITY] = 1.0;
                m[1..5].iter().for_each(|&x| w.sim_mut(x).grievance = 1.0);
                w.sim_mut(m[0]).patron = follows.then_some(m[5]);
                driven[k] += riot(&mut w, m[5], m[0], &m[1..5]) as u32;
            }
        }
        assert_eq!(driven[0], driven[1]);
    }

    #[test]
    fn whoever_loses_two_houses_at_once_leaves_once() {
        let mut fled = 0;
        for seed in 0..100 {
            let (mut w, m) = world(seed);
            set(&mut w, m[0], Trait::Ambition, 100.0);
            w.cfg.outcasts = true;
            let house = w.houses[0];
            after(&mut w, &house, m[5], 20.0, 20.0);
            if w.stats.recourse.fled == 0 {
                continue;
            }
            fled += 1;
            let (told, claims, drawn) = (w.chronicle.len(), w.recourse.claims.len(), w.recourse_rng.clone());
            after(&mut w, &House { trade: Trade::Gaming, ..house }, m[5], 20.0, 20.0);
            assert_eq!((w.stats.recourse.fled, w.exiles.len(), w.chronicle.len(), w.recourse.claims.len()), (1, 1, told, claims));
            assert!(w.recourse_rng == drawn);
        }
        assert!(fled > 10, "{fled}");
    }

    #[test]
    fn a_whole_world_answers_its_rulers_the_same_way_twice() {
        let run = || {
            let cfg = crate::world::Config { years: 60, farming_tribes: 4, ..Default::default() }.plain();
            let mut w = World::new(crate::world::Config { recourse: true, ..cfg }, 5);
            let known = crate::tech::with(&[crate::tech::Tech::Coinage, crate::tech::Tech::Pottery, crate::tech::Tech::Brewing]);
            w.sims.iter_mut().for_each(|s| s.knows |= known);
            w.stats.inventions[crate::tech::Tech::Brewing as usize] = 1;
            w.tribes.iter_mut().for_each(|t| t.customs[culture::HARSHNESS] = 0.95);
            w.run();
            w
        };
        let (w, again) = crate::twice(run);
        assert!(w.stats.recourse.warnings > 0 && w.stats.recourse.hearings > 0, "{:?}", w.stats.recourse);
        assert_eq!(w.stats.recourse.taken.len() as u32, w.stats.recourse.seized.iter().sum::<u32>());
        assert_eq!((w.fingerprint(), &w.stats.recourse, &w.recourse.cases, &w.recourse.claims), (again.fingerprint(), &again.stats.recourse, &again.recourse.cases, &again.recourse.claims));
        assert!(w.recourse_rng == again.recourse_rng);
    }
}
