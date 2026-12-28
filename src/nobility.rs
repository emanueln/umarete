//! Rank by blood: noble houses in some tribes, and tribes of equals elsewhere.
//!
//! Every people has a view of how far some are born above others, from nought (all
//! free folk are equal) to one (blood is everything; see `culture::HIERARCHY`).
//! Those on top want more of it, and the bound, the hungry and the landless less.
//! So do slaves who won their freedom, and what a faith teaches weighs on either
//! side.
//!
//! Where birth counts for much, whoever has rank, armed followers or horses founds
//! a noble house, and their children belong to it. Nobles keep their rank with
//! little to show for it, marry one another, are chosen to lead, to command and to
//! lead rites, and live partly off those who follow them. Those who keep horses and
//! chariots are looked up to the most. Rich commoners put up with it only so long.
//!
//! Where it counts for little nobody rises far. The free folk call a chief who takes
//! too much to account, and put down one who won't listen; they hold together better
//! in a fight, and bind few of their own. Runaways, exiles and craftsmen who have had
//! enough of their betters make for such a people if there is one next door.
//!
//! All of it is drawn on `World::nobility_rng`, and nothing is where people hold no
//! view of rank.

use crate::combat;
use crate::culture::{self, HIERARCHY};
use crate::farm;
use crate::guards;
use crate::guilds;
use crate::herds;
use crate::intertribal;
use crate::marriage;
use crate::politics;
use crate::sim::{DeathCause, Sim, SimId};
use crate::social;
use crate::tech::{self, Artifact};
use crate::violence::{self, Cause};
use crate::warbands;
use crate::world::{ChronicleKind, Tribe, World, people, person};
use rand::Rng;

/// A family that is held to be better than others by birth.
#[derive(Clone, Debug)]
pub struct NobleHouse {
    /// Its place in `World::noble_houses`.
    pub id: u32,
    pub name: String,
    pub founder: SimId,
    pub head: SimId,
    /// Where its head lives.
    pub tribe: u32,
    pub founded: u32,
    pub ended: Option<u32>,
    /// The living, children among them.
    pub members: Vec<SimId>,
    /// What they keep between them.
    pub horses: u32,
    pub chariots: u32,
    /// Chiefs it has given its people, and the most members it ever had.
    pub chiefs: u16,
    pub peak: u16,
    /// Parcels it holds of the ruler, and what it holds against them (see `peerage`).
    pub lands: Vec<usize>,
    pub slight: f32,
}

impl NobleHouse {
    /// Whether they are nobles on horseback, the first among nobles.
    pub fn equites(&self) -> bool {
        self.horses > 0 || self.chariots > 0
    }
}

/// What came of horses, and of rank by blood.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Horses caught wild, when the first were, and the most there were at once.
    pub horses_tamed: u32,
    pub first_horses: Option<u32>,
    pub horses_peak: u32,
    /// Battles anyone rode into, and those with chariots.
    pub mounted_battles: u32,
    pub chariot_battles: u32,
    /// Raids on people too far off to reach on foot.
    pub far_raids: u32,
    pub chariots_built: u32,
    /// Trading journeys with horses to carry the load.
    pub caravans: u32,
    pub houses_formed: u32,
    pub houses_extinct: u32,
    /// People of younger branches who are nobles no longer.
    pub sunk: u32,
    /// Those who are for want of anything to live on like one, and commoners raised by their office.
    pub poor: u32,
    pub raised: u32,
    /// Camps given to a house to hold, passed on to an heir and kept from one, and
    /// lords who rose because another had.
    pub granted: u32,
    pub inherited: u32,
    pub refused: u32,
    pub joined: u32,
    /// Weddings of two nobles.
    pub noble_marriages: u32,
    pub noble_chiefs: u32,
    /// Grown nobles whose house keeps horses, and noble houses, as of last month.
    pub equites: u32,
    pub houses_active: u32,
    /// Food commoners gave nobles for no more than being that.
    pub rents: f64,
    /// Tribe-months under customs of either kind.
    pub egalitarian_months: u32,
    pub aristocratic_months: u32,
    /// Chiefs called to account by their equals, and put down.
    pub leveled: u32,
    pub depositions: u32,
    /// Fights between commoners of means and nobles.
    pub clashes: u32,
    /// Runaways, exiles, the hungry and craftsmen who found refuge among equals.
    pub sanctuary: u32,
}

/// Customs from which a people has nobles, and up to which it is one of equals.
pub const ARISTOCRATIC: f32 = 0.55;
pub const EGALITARIAN: f32 = 0.35;

/// Rank that makes someone fit to found a house, and what serves in its stead for
/// a captain or an owner of horses.
const HIGH: f32 = 0.55;
const RISING: f32 = 0.35;
/// Monthly chance that they do, and how much likelier the horses make it.
const FOUND: f64 = 0.015;
const EQUESTRIAN: f64 = 2.0;
/// Free grown-ups to each noble house there is room for, and members it takes in.
const ADULTS_EACH: usize = 18;
/// Rank within reach of a noble for their blood alone, and for their horses.
const BLOOD_RANK: f32 = 0.45;
const EQUES_RANK: f32 = 0.6;
/// Share of the usual fading of rank left to a noble.
const KEEPS_RANK: f32 = 0.35;
/// How much more of a parent's rank a noble child is born with.
const BORN_HIGHER: f32 = 1.25;
/// Share of a chief's rank out of reach, and how much sooner rank fades, among equals.
const LEVELED_RANK: f32 = 0.5;
const FADES_FASTER: f32 = 1.5;
/// Prestige a noble has every month from the horses of their house.
const SPLENDOUR: f32 = 0.05;

/// Chance that a noble passes over a commoner they might have married, and the other
/// way around, where blood is everything.
const ENDOGAMY: f32 = 0.85;
/// How much more people there would like a noble to lead, and nobles would.
const DEFERENCE: f32 = 0.25;
const PEERS: f32 = 0.2;
/// How much less equals would like someone of rank to, and the last chief's child.
const NO_BETTERS: f32 = 0.4;
/// How much sooner nobles command, and are called to lead rites.
const COMMAND: f32 = 0.8;
const ORDAINED: f32 = 0.3;

/// Grain left to a commoner, and the share of what is over that they give a noble
/// they follow each month.
const RENT_FREE: f32 = 3.0;
const RENT: f32 = 0.01;
const RENT_SOURS: f32 = 0.01;
/// Monthly grievance of a head who isn't noble where nobles have it all, and how
/// much more it is for people with means of their own.
const SLIGHTED: f32 = 0.03;
const SLIGHTED_RICH: f32 = 2.0;
/// How much nobles in power add to the unrest of a guild.
const GUILD_UNREST: f32 = 0.2;
/// Grievance from which commoners of means come to blows with nobles, and the
/// monthly chance at twice that; and that the beaten one dies.
const CLASH_GRIEVANCE: f32 = 0.25;
const CLASH: f64 = 0.03;
const CLASH_KILLS: f64 = 0.15;
const CLASH_LAID_UP: u32 = 2;

/// Monthly pull of slaves, war-horses and plenty on a chiefdom's customs, at most.
const DRIFT: f32 = 0.0015;
/// Food put by per head at which half the pull of plenty shows.
const PLENTY: f32 = 3.0;

/// Monthly chance that equals call the worst of chiefs to account.
const CALLED: f64 = 0.05;
/// How overbearing a chief has to be for that, and for equals to put them down.
const OVERBEARING: f32 = 0.42;
const UNBEARABLE: f32 = 0.6;
const PUT_DOWN: f64 = 0.35;
/// What is left of a chief's rank after that, and the months they share alike.
const HUMBLED: f32 = 0.7;
const SHARES_ALIKE: u32 = 12;
/// How much better equals hold together, and how much less they bind their own
/// for debts and fines, rise or are robbed of the seat, and give the chief.
const TOGETHER: f32 = 0.12;
const SPARES_OWN: f32 = 0.7;
const QUIET: f32 = 0.4;
const LIGHT_TRIBUTE: f32 = 0.4;
/// What a people of freed slaves holds of rank at first.
pub const FREED: f32 = 0.10;
/// Chance that a new faith takes a view of rank it has no other cause to, and how
/// far from the middle it is.
const TAKES_A_VIEW: f64 = 0.2;
const FIRM_VIEW: f32 = 0.42;
/// Chance that someone who is after a refuge goes to equals nearby if there are any.
const SEEKS_EQUALS: f64 = 0.8;
/// Monthly chance that someone as fed up with nobles as those who come to blows with
/// one leaves for a people of equals instead.
const TURNS_THEIR_BACK: f64 = 0.01;
/// Monthly chance that a house is forgotten where its people no longer hold with any.
const FORGOTTEN: f64 = 1.0 / 60.0;

// ---- What people hold of rank ----

/// How far a tribe goes by blood, 0 to 1: nothing below `ARISTOCRATIC`.
pub fn aristocracy(world: &World, tribe: &Tribe) -> f32 {
    if !world.cfg.hierarchy {
        return 0.0;
    }
    // From the first it makes some difference.
    let over = tribe.customs[HIERARCHY] - ARISTOCRATIC;
    if over < 0.0 { 0.0 } else { 0.4 + 0.6 * over / (1.0 - ARISTOCRATIC) }
}

/// How far a tribe is one of equals, 0 to 1: nothing above `EGALITARIAN`.
pub fn equality(world: &World, tribe: &Tribe) -> f32 {
    if !world.cfg.hierarchy {
        return 0.0;
    }
    ((EGALITARIAN - tribe.customs[HIERARCHY]) / EGALITARIAN).clamp(0.0, 1.0)
}

/// What someone's place in life makes of their view of rank, as a multiple of it.
/// (In proportion, so that where nobody holds any nothing comes of it.)
pub fn interest(s: &Sim) -> f32 {
    if s.bond.is_some() {
        return 0.4;
    }
    let owns = (s.holds as f32 / 4.0).min(1.0);
    let mounted = s.herd[herds::HORSES] >= 1.0 || tech::has(&s.goods, Artifact::Chariot);
    let hungry = s.starvation.clamp(0.0, 1.0);
    let landless = s.fields.is_empty() && s.rank < 0.1 && s.noble_house.is_none();
    1.0 + 0.6 * s.rank + 0.25 * owns + 0.15 * mounted as u8 as f32 + 0.3 * s.noble_house.is_some() as u8 as f32
        - 0.3 * hungry
        - 0.12 * landless as u8 as f32
}

/// The house someone belongs to, while it lasts.
pub fn house_of(world: &World, id: SimId) -> Option<&NobleHouse> {
    world.sim(id).noble_house.and_then(|h| world.noble_houses.get(h as usize)).filter(|h| h.ended.is_none())
}

pub fn noble(world: &World, id: SimId) -> bool {
    house_of(world, id).is_some()
}

/// Whether someone is one of the nobles on horseback.
pub fn eques(world: &World, id: SimId) -> bool {
    house_of(world, id).is_some_and(NobleHouse::equites)
}

// ---- Rank ----

/// Rank within reach of someone in the active tribe, given what is without regard
/// to blood, and how fast they lose what they have beyond it, next to the usual.
pub fn standing(world: &World, id: SimId, within_reach: f32) -> (f32, f32) {
    if !world.cfg.hierarchy {
        return (within_reach, 1.0);
    }
    let (high, equal) = (aristocracy(world, &world.tribe), equality(world, &world.tribe));
    if high > 0.0 && noble(world, id) {
        let blood = if eques(world, id) { EQUES_RANK } else { BLOOD_RANK };
        return (within_reach.max(blood * (0.6 + 0.4 * high) * crate::manors::regard(world, id)), KEEPS_RANK);
    }
    (within_reach * (1.0 - LEVELED_RANK * equal), 1.0 + FADES_FASTER * equal)
}

/// How much of its parents' rank a child of the active tribe has, next to the usual.
pub fn birthright(world: &World, mother: SimId, father: SimId) -> f32 {
    if aristocracy(world, &world.tribe) > 0.0 && (noble(world, mother) || noble(world, father)) {
        return BORN_HIGHER;
    }
    1.0 - equality(world, &world.tribe)
}

/// A child has been born: it is of its father's house, or failing that its mother's.
pub fn born(world: &mut World, child: SimId) {
    if !world.cfg.hierarchy || world.sim(child).bond.is_some() {
        return;
    }
    let s = world.sim(child);
    let Some(h) = [s.father, s.mother].into_iter().flatten().find_map(|p| house_of(world, p).map(|h| h.id)) else { return };
    join(world, h, child);
}

/// Someone is no longer thought to be of the house.
pub(crate) fn leave(world: &mut World, h: usize, id: SimId) {
    world.sim_mut(id).noble_house = None;
    world.noble_houses[h].members.retain(|&m| m != id);
}

pub(crate) fn join(world: &mut World, h: u32, id: SimId) {
    world.sim_mut(id).noble_house = Some(h);
    let house = &mut world.noble_houses[h as usize];
    house.members.push(id);
    house.peak = house.peak.max(house.members.len() as u16);
}

// ---- A month of it ----

/// A month in the active tribe: houses are founded, nobles live off those who follow
/// them and quarrel with those who don't, or equals see to it that there are none.
pub fn month(world: &mut World) {
    if !world.cfg.hierarchy || world.tribe.outcast.is_some() {
        return;
    }
    drift(world);
    let (high, equal) = (aristocracy(world, &world.tribe), equality(world, &world.tribe));
    world.stats.nobility.aristocratic_months += (high > 0.0) as u32;
    world.stats.nobility.egalitarian_months += (equal > 0.0) as u32;
    if high > 0.0 {
        ennoble(world, high);
        privileges(world);
        slights(world, high);
        clash(world, high);
    } else if equal > 0.0 {
        call_to_account(world, equal);
    }
    crate::gentry::raise(world);
    crate::manors::grant(world);
    crate::manors::provide(world);
}

/// Rich chiefdoms that live off slaves and war come to think more of blood.
fn drift(world: &mut World) {
    if world.tribe.chief.is_none() || !world.tribe.chiefdom {
        return;
    }
    let adults: Vec<&Sim> = world.tribe_population(&world.tribe).filter(|s| s.alive && s.is_adult()).collect();
    let n = adults.len().max(1) as f32;
    let share = |f: &dyn Fn(&Sim) -> bool| adults.iter().filter(|s| f(s)).count() as f32 / n;
    let slaves = (4.0 * share(&|s| s.bond.is_some())).min(1.0);
    let mounted = (6.0 * share(&|s| s.herd[herds::HORSES] >= 1.0)).min(1.0);
    let plenty = world.tribe.surplus.max(0.0) / (world.tribe.surplus.max(0.0) + PLENTY);
    // Those who hold that all are equal take a lot to change their minds.
    let pull = DRIFT * (0.45 * slaves + 0.35 * mounted + 0.2 * plenty) * world.tribe.customs[HIERARCHY];
    let learned = crate::peerage::whom_to_bow_to(world, share(&|s| s.patron.is_some()));
    let k = &mut world.tribe.customs[HIERARCHY];
    *k = (*k + pull * (1.0 - *k) + learned).clamp(0.0, 1.0);
}

/// Nobles of the active tribe who are grown, living and free.
fn peers(world: &World) -> Vec<SimId> {
    let here = |&id: &SimId| world.sim(id).alive && world.sim(id).is_adult() && !world.sim(id).is_bound(world.month) && noble(world, id);
    world.tribe.members.iter().copied().filter(here).collect()
}

/// Those with enough to show for themselves may found a house.
fn ennoble(world: &mut World, high: f32) {
    let adults: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult() && !world.sim(id).is_bound(world.month)).collect();
    let mut there = {
        let mut houses: Vec<u32> = adults.iter().filter_map(|&id| house_of(world, id).map(|h| h.id)).collect();
        houses.sort_unstable();
        houses.dedup();
        houses.len()
    };
    let room = 1 + adults.len() / crate::peerage::adults_each(world, ADULTS_EACH);
    for id in adults {
        if there >= room {
            return;
        }
        let s = world.sim(id);
        let (chief, captain) = (world.tribe.chief == Some(id), warbands::war_party(world, id).is_some());
        let horses = s.herd[herds::HORSES] >= 1.0 || tech::has(&s.goods, Artifact::Chariot);
        let fit = s.rank >= HIGH || s.rank >= RISING && (chief || captain || horses);
        if !fit || noble(world, id) || !crate::manors::could_found(world, id) {
            continue;
        }
        let chance = FOUND * (0.5 + high as f64) * if horses { EQUESTRIAN } else { 1.0 } * crate::peerage::founding(world);
        if world.nobility_rng.gen_bool(chance.min(1.0)) {
            found(world, id);
            there += 1;
        }
    }
}

/// Someone founds a house, with those of their children who live among the tribe.
pub(crate) fn found(world: &mut World, founder: SimId) -> u32 {
    let h = world.noble_houses.len() as u32;
    let name = world.tribe.language.person_name(false, &mut world.nobility_rng);
    let tribe = world.tribe.id;
    let text = format!("{} founded the noble house of {name} among the {}", person(founder), people(tribe));
    world.noble_houses.push(NobleHouse {
        id: h,
        name,
        founder,
        head: founder,
        tribe,
        founded: world.month,
        ended: None,
        members: Vec::new(),
        horses: 0,
        chariots: 0,
        chiefs: (world.tribe.chief == Some(founder)) as u16,
        peak: 0,
        lands: Vec::new(),
        slight: 0.0,
    });
    join(world, h, founder);
    for c in world.sim(founder).children.clone() {
        let s = world.sim(c);
        if s.alive && s.is_born() && s.bond.is_none() && s.tribe == world.sim(founder).tribe && !noble(world, c) {
            join(world, h, c);
        }
    }
    count_stables(world, h as usize);
    world.stats.nobility.houses_formed += 1;
    world.stats.nobility.noble_chiefs += (world.tribe.chief == Some(founder)) as u32;
    let first = world.stats.nobility.houses_formed == 1;
    world.chronicle(ChronicleKind::Leadership, if first { 3 } else { 2 }, tribe, text);
    h
}

/// Nobles are looked up to for their horses, and commoners who follow one give some
/// of what they grow.
fn privileges(world: &mut World) {
    for id in peers(world) {
        if eques(world, id) {
            world.sim_mut(id).prestige += SPLENDOUR;
        }
    }
    for id in world.tribe.members.clone() {
        let s = world.sim(id);
        let Some(lord) = s.patron.filter(|&p| s.alive && s.is_adult() && s.bond.is_none() && !noble(world, id) && noble(world, p)) else { continue };
        let due = RENT * (s.grain - RENT_FREE).max(0.0);
        if due <= 0.0 || !world.sim(lord).alive || marriage::married(s, lord) || social::close_kin(s, world.sim(lord)) {
            continue;
        }
        let seed = s.seed;
        let s = world.sim_mut(id);
        s.grain -= due;
        s.grievance += RENT_SOURS;
        farm::add_grain(world.sim_mut(lord), due, seed);
        world.stats.nobility.rents += due as f64;
        crate::manors::paid(world, lord, due);
    }
}

/// How far nobles have the active tribe to themselves, 0 to 1.
fn dominance(world: &World, tribe: &Tribe) -> f32 {
    let chief = tribe.chief.is_some_and(|c| world.sim(c).alive && noble(world, c));
    let captains = tribe.members.iter().filter(|&&id| world.sim(id).alive && noble(world, id) && warbands::led_by(world, id).is_some()).count();
    if chief { 0.7 + 0.15 * captains.min(2) as f32 } else { 0.2 * captains.min(2) as f32 }
}

/// Whether someone has means of their own: the head of a guild or a merchant house.
fn of_means(world: &World, id: SimId) -> bool {
    guilds::formal_led_by(world, id).is_some()
}

/// Heads who aren't noble hold it against those who are.
fn slights(world: &mut World, high: f32) {
    let sway = dominance(world, &world.tribe);
    if sway <= 0.0 {
        return;
    }
    for id in world.tribe.members.clone() {
        let s = world.sim(id);
        let heads = s.patron.is_none() || of_means(world, id);
        if !s.alive || !s.is_adult() || !heads || s.is_bound(world.month) || noble(world, id) || world.tribe.chief == Some(id) {
            continue;
        }
        let more = if of_means(world, id) { SLIGHTED_RICH } else { 1.0 };
        world.sim_mut(id).grievance += SLIGHTED * high * sway * more;
    }
}

/// How much more fed up a guild is with nobles in power over it.
pub fn unrest(world: &World, tribe: &Tribe, master: SimId) -> f32 {
    let high = aristocracy(world, tribe);
    if high <= 0.0 || noble(world, master) { 0.0 } else { GUILD_UNREST * high * dominance(world, tribe) }
}

/// Commoners who have had enough of nobles, those of means first, settle it with one.
fn clash(world: &mut World, high: f32) {
    let fit = |id: SimId| world.sim(id).alive && !world.sim(id).sits_out && world.month >= world.sim(id).beaten_until;
    let nobles: Vec<SimId> = peers(world).into_iter().filter(|&id| fit(id)).collect();
    if nobles.is_empty() {
        return;
    }
    let bitter = |id: SimId| world.sim(id).grievance * if of_means(world, id) { SLIGHTED_RICH } else { 1.0 };
    let angry = |&id: &SimId| {
        let s = world.sim(id);
        s.is_adult() && fit(id) && !s.is_bound(world.month) && !noble(world, id) && (s.patron.is_none() || of_means(world, id)) && bitter(id) >= CLASH_GRIEVANCE
    };
    let Some(commoner) = world.tribe.members.iter().copied().filter(angry).reduce(|a, b| if bitter(b) > bitter(a) { b } else { a }) else { return };
    let anger = (bitter(commoner) / (2.0 * CLASH_GRIEVANCE)).min(1.5) as f64;
    if !world.nobility_rng.gen_bool((CLASH * high as f64 * anger * crate::alliances::backed(world)).min(1.0)) {
        return;
    }
    let foe = nobles[crate::maths::pick(&mut world.nobility_rng, nobles.len())];
    // It is another thing when that is the ruler, with guards about.
    let ruler = guards::rules(world, foe);
    if ruler {
        let dares = guards::Watch::default().dares_openly(world, commoner, foe).clamp(0.0, 1.0);
        if !world.guards_rng.gen_bool(dares as f64) {
            return;
        }
    }
    let beside = guards::stands(world, foe, commoner);
    let won = combat::duel_with_backing(&world.sims[commoner as usize], 0.0, &world.sims[foe as usize], beside, &mut world.nobility_rng);
    let (winner, loser) = if won { (commoner, foe) } else { (foe, commoner) };
    world.stats.nobility.clashes += 1;
    let (tribe, month) = (world.tribe.id, world.month);
    let house = house_of(world, foe).map_or_else(String::new, |h| h.name.clone());
    let who = if guilds::patrician(world, commoner) {
        format!("{}, the head of a merchant house,", person(commoner))
    } else if of_means(world, commoner) {
        format!("{}, the master of a guild,", person(commoner))
    } else {
        format!("{}, a commoner,", person(commoner))
    };
    let end = if won { "and beat them" } else { "and was beaten" };
    let text = format!("{who} came to blows with {} of the noble house of {house} over who should have a say among the {}, {end}", person(foe), people(tribe));
    world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
    if world.nobility_rng.gen_bool(CLASH_KILLS) {
        guards::fell(world, loser, guards::End::Clash);
        world.kill_by(loser, DeathCause::Violence, Some(winner), None);
        if ruler && won {
            crate::crime::denounce(world, winner, loser, crate::crime::Deed::Killing);
        }
        return;
    }
    world.sim_mut(loser).beaten_until = month + CLASH_LAID_UP;
    world.sim_mut(commoner).grievance *= 0.4;
    violence::resent(world, loser, winner, 0.4, Cause::Beaten);
    if won {
        // The chief hears what it was about.
        let k = &mut world.tribe.customs[HIERARCHY];
        *k = (*k - 0.02).max(0.0);
    }
}

/// How far a chief lords it over people who hold themselves their equals.
fn overbearing(world: &World, chief: SimId) -> f32 {
    let c = world.sim(chief);
    let grabs = politics::tribute_rate(world, chief) / politics::MAX_TRIBUTE;
    let harsh = 0.5 * c.norms[culture::HARSHNESS] + 0.5 * world.tribe.customs[culture::HARSHNESS];
    0.4 * grabs + 0.35 * harsh + 0.25 * c.rank
}

/// Equals call an overbearing chief to account, who sees reason or loses the seat.
fn call_to_account(world: &mut World, equal: f32) {
    let Some(chief) = world.tribe.chief.filter(|&c| world.sim(c).alive) else { return };
    let worst = overbearing(world, chief);
    if worst < OVERBEARING || !world.nobility_rng.gen_bool((CALLED * equal as f64 * (worst / OVERBEARING) as f64).min(1.0)) {
        return;
    }
    let tribe = world.tribe.id;
    if worst >= UNBEARABLE && world.nobility_rng.gen_bool(PUT_DOWN * equal as f64) {
        politics::end_reign(world);
        let s = world.sim_mut(chief);
        (s.rank, s.prestige) = (s.rank * HUMBLED * HUMBLED, s.prestige * HUMBLED);
        world.stats.nobility.depositions += 1;
        let text = format!("The free folk of the {} would have nobody above them, and put {} down from the chief's seat", people(tribe), person(chief));
        world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
        return;
    }
    let until = world.month + SHARES_ALIKE;
    world.tribe.concession_until = world.tribe.concession_until.max(until);
    let s = world.sim_mut(chief);
    (s.rank, s.prestige) = (s.rank * HUMBLED, s.prestige * 0.9);
    world.stats.nobility.leveled += 1;
    let text = format!("The free folk of the {} called {} to account for taking too much on themselves", people(tribe), person(chief));
    world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
}

/// Once every tribe is in its place: the dead and those who are bound are struck off,
/// a new head follows the last, and a house with nobody left is no more.
pub fn upkeep(world: &mut World) {
    if world.cfg.horses {
        let horses = world.population().map(|s| s.herd[herds::HORSES]).sum::<f32>() as u32;
        world.stats.nobility.horses_peak = world.stats.nobility.horses_peak.max(horses);
    }
    if !world.cfg.hierarchy {
        return;
    }
    for h in 0..world.noble_houses.len() {
        if world.noble_houses[h].ended.is_none() {
            crate::gentry::sink(world, h);
            if world.noble_houses[h].ended.is_some() {
                continue;
            }
            settle(world, h);
            crate::peerage::branches(world, h);
        }
    }
    let active = |w: &World| w.noble_houses.iter().filter(|h| h.ended.is_none()).count() as u32;
    let grown = |h: &NobleHouse| h.members.iter().filter(|&&m| world.sim(m).is_adult()).count() as u32;
    let equites = world.noble_houses.iter().filter(|h| h.ended.is_none() && h.equites()).map(grown).sum();
    (world.stats.nobility.houses_active, world.stats.nobility.equites) = (active(world), equites);
}

/// Commoners who have had enough of their betters take their household to a people
/// that has none, if there is one within reach. Runs before the other upkeeps so
/// warbands, guilds and herds see their new tribe immediately.
pub fn dissent(world: &mut World) {
    if !world.cfg.hierarchy {
        return;
    }
    for t in 0..world.tribes.len() {
        if aristocracy(world, &world.tribes[t]) <= 0.0 {
            continue;
        }
        let (month, chief) = (world.month, world.tribes[t].chief);
        let fed_up = |&id: &SimId| {
            let s = world.sim(id);
            s.alive && s.is_adult() && !s.is_bound(month) && !noble(world, id) && Some(id) != chief && s.patron.is_none() && s.grievance >= CLASH_GRIEVANCE && month >= s.settled_until
        };
        let fed_up: Vec<SimId> = world.tribes[t].members.iter().copied().filter(fed_up).collect();
        for id in fed_up {
            if !world.tribes[t].members.contains(&id) || !world.nobility_rng.gen_bool(TURNS_THEIR_BACK) {
                continue;
            }
            let Some(b) = sanctuary(world, t) else { continue };
            let Some(sponsor) = intertribal::find_sponsor(world, b) else { continue };
            let household = intertribal::household(world, t, id);
            let (from, to) = (world.tribes[t].id, world.tribes[b].id);
            farm::leave_behind(world, t, &household);
            arrived(world, t, b, household.len());
            intertribal::resettle_household(world, t, b, &household, sponsor);
            for &m in &household {
                world.sim_mut(m).tribe = to;
            }
            world.sim_mut(id).grievance = 0.0;
            let text = format!("{} had enough of the highborn of the {}, and went to live among the {}, where all stand equal", person(id), people(from), people(to));
            world.chronicle(ChronicleKind::Tribe, 1, to, text);
        }
    }
}

fn settle(world: &mut World, h: usize) {
    let members = std::mem::take(&mut world.noble_houses[h].members);
    let (stay, gone): (Vec<SimId>, Vec<SimId>) = members.into_iter().partition(|&m| world.sim(m).alive && world.sim(m).bond.is_none());
    for m in gone {
        world.sim_mut(m).noble_house = None;
    }
    let old = world.noble_houses[h].head;
    if !stay.contains(&old) {
        // The eldest child follows, or whoever has most rank, the grown before others.
        let child = |id: SimId| world.sim(old).children.contains(&id);
        let key = |id: SimId| (world.sim(id).is_adult(), child(id), if child(id) { world.sim(id).age as f32 } else { world.sim(id).rank });
        let next = stay.iter().copied().reduce(|a, b| if key(b).partial_cmp(&key(a)).is_some_and(|o| o.is_gt()) { b } else { a });
        if let Some(next) = next {
            world.noble_houses[h].head = next;
        }
    }
    world.noble_houses[h].members = stay;
    if world.noble_houses[h].members.is_empty() {
        end(world, h, "died out");
        return;
    }
    let head = world.noble_houses[h].head;
    if let Some(t) = world.tribes.iter().position(|t| t.members.contains(&head)) {
        world.noble_houses[h].tribe = world.tribes[t].id;
        // Nobody bows to them any more.
        if world.tribes[t].customs[HIERARCHY] < EGALITARIAN && world.nobility_rng.gen_bool(FORGOTTEN) {
            end(world, h, "was no longer held to be better than any other");
            return;
        }
    }
    count_stables(world, h);
}

fn count_stables(world: &mut World, h: usize) {
    let of = |f: &dyn Fn(&Sim) -> f32| world.noble_houses[h].members.iter().map(|&m| f(world.sim(m))).sum::<f32>() as u32;
    let (horses, chariots) = (of(&|s| s.herd[herds::HORSES]), of(&|s| s.goods[Artifact::Chariot as usize] as f32));
    let house = &mut world.noble_houses[h];
    (house.horses, house.chariots) = (horses, chariots);
}

pub(crate) fn end(world: &mut World, h: usize, how: &str) {
    for m in std::mem::take(&mut world.noble_houses[h].members) {
        world.sim_mut(m).noble_house = None;
    }
    let house = &mut world.noble_houses[h];
    house.ended = Some(world.month);
    let (tribe, text) = (house.tribe, format!("The noble house of {} {how}", house.name));
    world.stats.nobility.houses_extinct += 1;
    world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
}

// ---- Weddings ----

/// Whether two people of the active tribe would marry each other, so far as blood goes.
pub fn would_wed(world: &mut World, a: SimId, b: SimId) -> bool {
    let high = aristocracy(world, &world.tribe);
    high <= 0.0 || noble(world, a) == noble(world, b) || !world.nobility_rng.gen_bool((ENDOGAMY * high) as f64)
}

/// The first of some women whom a noble man would sooner marry for her blood than
/// anyone else for her looks.
pub fn match_for(world: &World, man: SimId, women: &[SimId]) -> Option<usize> {
    if aristocracy(world, &world.tribe) <= 0.0 || !noble(world, man) {
        return None;
    }
    let peer = |&w: &SimId| noble(world, w) && !social::close_kin(world.sim(man), world.sim(w));
    women.iter().position(peer)
}

/// Two people of the active tribe have married.
pub fn wed(world: &mut World, man: SimId, woman: SimId) {
    world.stats.nobility.noble_marriages += (noble(world, man) && noble(world, woman)) as u32;
}

// ---- Power ----

/// How much more, or less, someone of the active tribe would like another to lead
/// for their birth.
pub fn deference(world: &World, v: &Sim, c: &Sim) -> f32 {
    let (high, equal) = (aristocracy(world, &world.tribe), equality(world, &world.tribe));
    if high > 0.0 {
        let (theirs, own) = (noble(world, c.id), noble(world, v.id));
        // People of means have no love for them.
        let envy = if of_means(world, v.id) && !own { -2.0 * DEFERENCE } else { 0.0 };
        return if theirs { high * (DEFERENCE + if own { PEERS } else { envy }) } else { 0.0 };
    }
    -NO_BETTERS * equal * c.rank
}

/// How far custom still has the last chief's child follow them.
pub fn hereditary(world: &World) -> f32 {
    1.0 - 0.7 * equality(world, &world.tribe)
}

/// How much more, or less, a head resists a claimant to the seat for their birth.
pub fn resistance(world: &World, claimant: &Sim, head: &Sim) -> f32 {
    if !world.cfg.hierarchy { 0.0 } else { -0.6 * deference(world, head, claimant) }
}

/// Someone has become chief of the active tribe.
pub fn took_seat(world: &mut World, id: SimId) {
    let Some(h) = house_of(world, id).map(|h| h.id) else { return };
    world.noble_houses[h as usize].chiefs += 1;
    world.stats.nobility.noble_chiefs += 1;
}

/// How much likelier someone of the active tribe is to find followers in war, and to
/// be thought fit to lead rites, for their birth.
pub fn commands(world: &World, id: SimId) -> f32 {
    if noble(world, id) { 1.0 + COMMAND * aristocracy(world, &world.tribe) } else { 1.0 }
}

pub fn ordained(world: &World, id: SimId) -> f32 {
    if noble(world, id) { 1.0 + ORDAINED * aristocracy(world, &world.tribe) } else { 1.0 }
}

// ---- Among equals ----

/// How much better a tribe holds together for being one of equals.
pub fn together(world: &World, tribe: &Tribe) -> f32 {
    1.0 + TOGETHER * equality(world, tribe)
}

/// Share of the usual risings and coups in a tribe.
pub fn quiet(world: &World, tribe: &Tribe) -> f32 {
    1.0 - QUIET * equality(world, tribe)
}

/// Share of what a chief of the active tribe would ask that people stand for.
pub fn tribute_asked(world: &World) -> f32 {
    let asked = 1.0 - LIGHT_TRIBUTE * equality(world, &world.tribe);
    // Less, for a while, where the commons have risen (see `peasants`).
    match crate::peasants::asked(world) {
        Some(share) => asked * share,
        None => asked,
    }
}

/// Whether the active tribe lets one of its own off being bound for a debt or a fine.
pub fn lets_off(world: &mut World) -> bool {
    let equal = equality(world, &world.tribe);
    equal > 0.0 && world.nobility_rng.gen_bool((SPARES_OWN * equal) as f64)
}

/// Slaves who won their freedom are a people of their own, tribe `t`: they hold that
/// nobody is above another, or born a slave.
pub fn freed(world: &mut World, t: usize) {
    if !world.cfg.hierarchy {
        return;
    }
    let sworn = |c: &mut culture::Customs| {
        c[HIERARCHY] = c[HIERARCHY].min(FREED);
        c[culture::HEREDITARY] = c[culture::HEREDITARY].min(FREED);
    };
    sworn(&mut world.tribes[t].customs);
    for m in world.tribes[t].members.clone() {
        sworn(&mut world.sim_mut(m).norms);
        if let Some(h) = world.sim_mut(m).noble_house.take() {
            world.noble_houses[h as usize].members.retain(|&id| id != m);
        }
    }
}

// ---- What faiths teach ----

/// Now and then a new faith takes a view of rank that goes further than its people do.
pub fn take_a_view(world: &mut World, tenets: &mut crate::belief::Tenets, held: f32) {
    if world.cfg.hierarchy && world.nobility_rng.gen_bool(TAKES_A_VIEW) {
        tenets[HIERARCHY] = Some(if held < 0.5 { 0.5 - FIRM_VIEW } else { 0.5 + FIRM_VIEW });
    }
}

/// What a faith teaches of rank, to end a sentence with, if it makes much of it.
pub fn teaching(world: &World, faith: u32) -> &'static str {
    let view = world.faiths.get((faith as usize).wrapping_sub(1)).and_then(|f| f.tenets[HIERARCHY]);
    match view {
        Some(v) if v <= 0.2 => ", which teaches that all free folk stand equal",
        Some(v) if v >= 0.8 => ", which honours the blood of the highborn",
        _ => "",
    }
}

// ---- Refuge ----

/// Whether a tribe is one of equals, where people in trouble find a welcome.
fn haven(world: &World, tribe: &Tribe) -> bool {
    world.cfg.hierarchy && tribe.outcast.is_none() && tribe.customs[HIERARCHY] <= EGALITARIAN
}

/// The most equal of some tribes that would be a haven, for someone of tribe `from`
/// who doesn't live in one. Draws nothing if there is none.
pub fn haven_among(world: &mut World, from: usize, near: &[usize]) -> Option<usize> {
    let best = haven_near(world, from, near)?;
    world.nobility_rng.gen_bool(SEEKS_EQUALS).then_some(best)
}

fn haven_near(world: &World, from: usize, near: &[usize]) -> Option<usize> {
    if !world.cfg.hierarchy || haven(world, &world.tribes[from]) {
        return None;
    }
    let held = |t: usize| world.tribes[t].customs[HIERARCHY];
    near.iter().copied().filter(|&t| t != from && !world.tribes[t].members.is_empty() && haven(world, &world.tribes[t])).reduce(|a, b| if held(b) < held(a) { b } else { a })
}

/// Where someone who runs from tribe `t` could find refuge: next door, or a people further on.
pub fn sanctuary(world: &mut World, t: usize) -> Option<usize> {
    let best = refuge(world, t)?;
    world.nobility_rng.gen_bool(SEEKS_EQUALS).then_some(best)
}

pub(crate) fn refuge_chance(world: &World, t: usize) -> f64 {
    if refuge(world, t).is_some() { SEEKS_EQUALS } else { 0.0 }
}

fn refuge(world: &World, t: usize) -> Option<usize> {
    if !world.cfg.hierarchy {
        return None;
    }
    let mut near = intertribal::neighbours_of(world, t);
    if haven(world, &world.tribes[t]) || !world.tribes.iter().any(|b| haven(world, b)) {
        return None;
    }
    let beyond: Vec<usize> = near.iter().flat_map(|&b| intertribal::neighbours_of(world, b)).collect();
    near.extend(beyond);
    haven_near(world, t, &near)
}

/// So many people of tribe `from` have come to live in tribe `to`.
pub fn arrived(world: &mut World, from: usize, to: usize, people: usize) {
    if world.cfg.hierarchy && haven(world, &world.tribes[to]) && !haven(world, &world.tribes[from]) {
        world.stats.nobility.sanctuary += people as u32;
    }
}

/// Someone who follows a runaway's welcome: whoever has most standing where they come to.
pub fn host(world: &World, t: usize) -> Option<SimId> {
    let chief = world.tribes[t].chief.filter(|&c| world.sim(c).alive);
    let free = |&id: &SimId| world.sim(id).alive && world.sim(id).is_adult() && !world.sim(id).is_bound(world.month);
    chief.or_else(|| world.tribes[t].members.iter().copied().filter(free).max_by(|&a, &b| world.sim(a).prestige.total_cmp(&world.sim(b).prestige).then(b.cmp(&a))))
}

/// Mean custom of rank among landed tribes, and how many of them are of either kind.
pub fn count(world: &World) -> (f32, u32, u32) {
    let held: Vec<f32> = world.landed().filter(|t| !t.members.is_empty()).map(|t| t.customs[HIERARCHY]).collect();
    let mean = held.iter().sum::<f32>() / held.len().max(1) as f32;
    let some = |f: &dyn Fn(f32) -> bool| held.iter().filter(|&&h| f(h)).count() as u32;
    (mean, some(&|h| h <= EGALITARIAN), some(&|h| h >= ARISTOCRATIC))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bondage;
    use crate::culture::HEREDITARY;
    use crate::land::Terrain;
    use crate::sim::{Sex, ages};
    use crate::tech::Tech;
    use crate::world::Config;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    /// Tribes of grown men who are nothing to each other, on halves of the map if
    /// there are two, who hold this of rank.
    fn world(tribes: u32, n: u32, held: f32) -> World {
        let cfg = Config { grid: 8, founding_tribes: tribes, starting_population: n, years: 0, farming: false, horses: true, hierarchy: true, ..Config::bare() };
        let mut w = World::new(cfg, 6);
        for s in &mut w.sims {
            (s.partner, s.patron, s.age, s.starvation, s.sex) = (None, None, 400, -0.5, Sex::Male);
            (s.wives, s.mother, s.father, s.children) = (Vec::new(), None, None, Vec::new());
            s.norms[HIERARCHY] = held;
        }
        for t in &mut w.tribes {
            t.customs[HIERARCHY] = held;
        }
        if tribes == 2 {
            for c in 0..w.land.len() {
                let t = (c % w.land.side >= w.land.side / 2) as usize;
                w.land.owner[c] = w.tribes[t].id;
            }
            for t in 0..2 {
                w.tribes[t].cells = (0..w.land.len()).filter(|&c| w.land.owner[c] == w.tribes[t].id).collect();
            }
        }
        w
    }

    /// The only tribe, which is the active one.
    fn alone(n: u32, held: f32) -> (World, Vec<SimId>) {
        let mut w = world(1, n, held);
        w.activate(0);
        let m = w.tribe.members.clone();
        (w, m)
    }

    fn mount(w: &mut World, id: SimId, chariot: bool) {
        let s = w.sim_mut(id);
        s.knows |= tech::with(&[Tech::Horsemanship]);
        s.herd[herds::HORSES] = 2.0;
        s.goods[Artifact::Chariot as usize] = chariot as u8;
    }

    // ---- Horses in a fight ----

    /// Share of a hundred battles won by the first tribe, all of it mounted or none.
    fn wins(mounted: Option<bool>, ground: Terrain) -> (f32, World) {
        let mut won = 0;
        let mut last = None;
        for i in 0..100 {
            let mut w = world(2, 16, 0.5);
            w.rng = ChaCha8Rng::seed_from_u64(i);
            w.land.terrain.fill(ground);
            let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
            for s in a.iter().chain(&b) {
                w.sim_mut(*s).traits = w.sims[0].traits;
            }
            if let Some(chariot) = mounted {
                a.iter().for_each(|&id| mount(&mut w, id, chariot));
            }
            won += intertribal::battle(&mut w, &a, &b, (0.5, 0.5), (1.0, 1.0), (0.0, 1.0, Some(0)), ("in a fight", None)) as u32;
            last = Some(w);
        }
        (won as f32 / 100.0, last.unwrap())
    }

    #[test]
    fn riders_and_chariots_win_in_the_open_and_not_among_trees() {
        let open = |mounted| {
            let (won, w) = wins(mounted, Terrain::Plains);
            (won, (w.stats.nobility.mounted_battles, w.stats.nobility.chariot_battles))
        };
        let ((foot, none), (horse, ridden), (chariot, driven)) = (open(None), open(Some(false)), open(Some(true)));
        assert!(foot + 0.1 < horse && horse <= chariot, "{foot} {horse} {chariot}");
        assert_eq!((none, ridden, driven), ((0, 0), (1, 0), (1, 1)));
        let wooded = |mounted| wins(mounted, Terrain::Forest).0;
        assert_eq!(wooded(None), wooded(Some(false)), "horses are no help among trees");
        assert!(wooded(Some(true)) <= wooded(None), "and chariots get stuck");
        use herds::{Mount::*, charge};
        let by_ground = |m| [Terrain::Plains, Terrain::Desert, Terrain::Hills, Terrain::Forest, Terrain::Mountain].map(|t| charge(m, t));
        assert_eq!(by_ground(Foot), [1.0; 5]);
        assert_eq!(by_ground(Horse), [1.35, 1.35, 1.2, 1.0, 1.0]);
        assert_eq!(by_ground(Chariot), [1.65, 1.65, 1.25, 0.9, 0.9]);
    }

    // ---- Houses ----

    #[test]
    fn whoever_stands_out_founds_a_house_where_birth_counts() {
        let founded = |held: f32, rank: f32, horses: bool| {
            let (mut w, m) = alone(12, held);
            m.iter().for_each(|&id| w.sim_mut(id).rank = 0.1);
            w.sim_mut(m[3]).rank = rank;
            if horses {
                mount(&mut w, m[3], false);
            }
            let high = aristocracy(&w, &w.tribe);
            for _ in 0..if high > 0.0 { 2000 } else { 0 } {
                ennoble(&mut w, high);
            }
            assert!(w.noble_houses.iter().all(|h| (h.head, h.founder, h.members.clone()) == (m[3], m[3], vec![m[3]])));
            w
        };
        let w = founded(0.8, 0.7, false);
        let house = &w.noble_houses[0];
        assert!(noble(&w, house.head) && !eques(&w, house.head) && w.stats.nobility.houses_formed == 1);
        assert!(w.chronicle.last().unwrap().text.contains(&format!("founded the noble house of {} among the", house.name)));
        assert!(eques(&founded(0.8, 0.4, true), house.head), "horses serve instead of rank");
        for (held, rank, horses) in [(0.8, 0.4, false), (0.4, 0.9, true), (0.1, 0.9, true)] {
            assert!(founded(held, rank, horses).noble_houses.is_empty(), "{held} {rank} {horses}");
        }
        let months = |horses: bool| {
            let mut months = 0;
            for i in 0..30 {
                let (mut w, m) = alone(12, 0.8);
                w.nobility_rng = ChaCha8Rng::seed_from_u64(i);
                w.sim_mut(m[0]).rank = 0.9;
                if horses {
                    mount(&mut w, m[0], false);
                }
                while w.noble_houses.is_empty() {
                    ennoble(&mut w, 0.7);
                    months += 1;
                }
            }
            months
        };
        let (with, without) = (months(true), months(false));
        assert!(3 * with < 2 * without, "sooner with horses: {with} against {without}");
    }

    #[test]
    fn children_are_born_into_a_house_and_it_ends_with_the_last() {
        let (mut w, m) = alone(6, 0.8);
        let h = found(&mut w, m[0]);
        w.sim_mut(m[1]).sex = Sex::Female;
        let child = |w: &mut World, father: SimId| {
            let genome = w.sim(m[1]).genome.clone();
            let c = w.add_sim(genome, Some(m[1]), Some(father), ages::BIRTH);
            w.tribe.members.push(c);
            born(w, c);
            c
        };
        let (heir, common) = (child(&mut w, m[0]), child(&mut w, m[2]));
        assert_eq!((w.sim(heir).noble_house, w.sim(common).noble_house), (Some(h), None));
        w.sim_mut(m[0]).children.push(heir);
        assert_eq!(birthright(&w, m[1], m[0]), BORN_HIGHER);
        assert_eq!(birthright(&w, m[1], m[2]), 1.0);
        w.activate(0);
        w.sim_mut(m[0]).alive = false;
        upkeep(&mut w);
        assert_eq!((w.noble_houses[0].head, w.noble_houses[0].members.clone(), w.noble_houses[0].peak), (heir, vec![heir], 2));
        assert_eq!(w.stats.nobility.houses_active, 1);
        w.sim_mut(heir).alive = false;
        upkeep(&mut w);
        assert!(w.noble_houses[0].ended.is_some() && !noble(&w, heir));
        assert_eq!((w.stats.nobility.houses_active, w.stats.nobility.houses_extinct), (0, 1));
    }

    #[test]
    fn nobles_marry_their_own_and_are_deferred_to() {
        let (mut w, m) = alone(8, 0.9);
        for &id in &m[4..] {
            w.sim_mut(id).sex = Sex::Female;
        }
        found(&mut w, m[0]);
        found(&mut w, m[6]);
        assert_eq!(match_for(&w, m[0], &m[4..]), Some(2), "the noble one, whoever comes first");
        assert_eq!(match_for(&w, m[1], &m[4..]), None);
        let agreed = |w: &mut World, a, b| (0..200).filter(|_| would_wed(w, a, b)).count();
        assert_eq!((agreed(&mut w, m[0], m[6]), agreed(&mut w, m[1], m[4])), (200, 200));
        assert!((1..80).contains(&agreed(&mut w, m[1], m[6])), "seldom beneath them");
        wed(&mut w, m[0], m[6]);
        wed(&mut w, m[0], m[4]);
        assert_eq!(w.stats.nobility.noble_marriages, 1);
        // Birth keeps up a rank that nothing else would, more so on horseback.
        let on_foot = standing(&w, m[0], 0.1);
        assert!(on_foot.0 > 0.3 && on_foot.1 < 1.0 && standing(&w, m[1], 0.1) == (0.1, 1.0));
        mount(&mut w, m[0], true);
        count_stables(&mut w, 0);
        assert!(eques(&w, m[0]) && w.noble_houses[0].chariots == 1 && standing(&w, m[0], 0.1).0 > on_foot.0);
        assert!(deference(&w, w.sim(m[1]), w.sim(m[0])) > 0.0 && deference(&w, w.sim(m[1]), w.sim(m[2])) == 0.0);
        assert!(commands(&w, m[0]) > 1.0 && ordained(&w, m[0]) > 1.0 && commands(&w, m[1]) == 1.0);
        took_seat(&mut w, m[0]);
        assert_eq!((w.noble_houses[0].chiefs, w.stats.nobility.noble_chiefs), (1, 1));
    }

    #[test]
    fn commoners_who_have_had_enough_come_to_blows_with_nobles() {
        let (mut w, m) = alone(12, 0.9);
        found(&mut w, m[0]);
        w.tribe.chief = Some(m[0]);
        let before = w.sim(m[1]).grievance;
        slights(&mut w, 1.0);
        assert!(w.sim(m[1]).grievance > before && w.sim(m[0]).grievance == 0.0);
        m[1..].iter().for_each(|&id| w.sim_mut(id).grievance = 0.0);
        (0..300).for_each(|_| clash(&mut w, 1.0));
        assert_eq!(w.stats.nobility.clashes, 0, "the content let them be");
        w.sim_mut(m[1]).grievance = 0.9;
        for _ in 0..300 {
            clash(&mut w, 1.0);
        }
        assert!(w.stats.nobility.clashes > 0);
        assert!(w.chronicle.iter().any(|e| e.text.contains("came to blows with")));
    }

    // ---- Equals ----

    #[test]
    fn equals_hold_together_and_nobody_rises_far_among_them() {
        let (equal, m) = alone(10, 0.0);
        let (middling, _) = alone(10, 0.5);
        assert!((together(&equal, &equal.tribe) - 1.12).abs() < 1e-6 && together(&middling, &middling.tribe) == 1.0);
        let (some, _) = alone(10, 0.2);
        assert!((1.0..1.12).contains(&together(&some, &some.tribe)), "smoothly");
        assert!(quiet(&equal, &equal.tribe) < quiet(&some, &some.tribe) && tribute_asked(&equal) < 1.0 && tribute_asked(&middling) == 1.0);
        let (reach, fades) = standing(&equal, m[0], 0.8);
        assert!(reach < 0.8 && fades > 1.0 && hereditary(&equal) < 0.5 && birthright(&equal, m[0], m[1]) == 0.0);
        let let_off = |mut w: World| (0..200).filter(|_| lets_off(&mut w)).count();
        assert!(let_off(equal) > 100);
        assert_eq!(let_off(middling), 0);
    }

    #[test]
    fn equals_call_a_chief_who_grabs_to_account() {
        let called = |held: f32, harsh: f32| {
            let (mut w, m) = alone(10, held);
            for _ in 0..400 {
                w.tribe.chief = Some(m[0]);
                w.tribe.customs[culture::HARSHNESS] = harsh;
                let s = w.sim_mut(m[0]);
                (s.rank, s.norms[culture::HARSHNESS]) = (0.9, harsh);
                s.traits.set(crate::genes::Trait::Generosity, 100.0 * (1.0 - harsh));
                let equal = equality(&w, &w.tribe);
                if equal > 0.0 {
                    call_to_account(&mut w, equal);
                }
            }
            (w.stats.nobility.leveled, w.stats.nobility.depositions)
        };
        let (leveled, put_down) = called(0.05, 1.0);
        assert!(leveled > 0 && put_down > 0, "{leveled} {put_down}");
        assert_eq!((called(0.05, 0.0), called(0.6, 1.0)), ((0, 0), (0, 0)));
    }

    #[test]
    fn freed_slaves_are_equals_and_runaways_find_refuge_with_such() {
        let mut w = world(2, 14, 0.9);
        freed(&mut w, 1);
        let c = w.tribes[1].customs;
        assert!(c[HIERARCHY] <= 0.15 && c[HEREDITARY] <= 0.15 && equality(&w, &w.tribes[1]) > 0.5);
        assert!(w.tribe_population(&w.tribes[1]).all(|s| s.norms[HIERARCHY] <= 0.15));
        assert!(sanctuary(&mut w, 1).is_none(), "they are there already");
        // A slave from nowhere either of them knows runs from the first to the second.
        let (holder, slave) = (w.tribes[0].members[0], w.tribes[0].members[1]);
        for _ in 0..200 {
            w.sim_mut(slave).beaten_until = 0;
            if w.sim(slave).bond.is_none() && w.tribes[0].members.contains(&slave) {
                bondage::bind(&mut w, slave, holder, bondage::Kind::Slave, 0.0);
            }
            bondage::run_away(&mut w, 0, slave);
            if w.stats.nobility.sanctuary > 0 {
                break;
            }
        }
        assert!(w.tribes[1].members.contains(&slave) && w.sim(slave).bond.is_none() && w.sim(slave).alive);
        assert!(w.chronicle.last().unwrap().text.contains("found refuge among the"));
    }

    #[test]
    fn those_fed_up_with_their_betters_leave_for_a_people_of_equals() {
        let went = |held: f32| {
            let mut w = world(2, 14, 0.9);
            w.tribes[1].customs[HIERARCHY] = held;
            let id = w.tribes[0].members[2];
            for _ in 0..2000 {
                if w.tribes[0].members.contains(&id) {
                    w.sim_mut(id).grievance = 1.0;
                    dissent(&mut w);
                }
            }
            (w.tribes[1].members.contains(&id), w.stats.nobility.sanctuary)
        };
        assert_eq!((went(0.1), went(0.5)), ((true, 1), (false, 0)));
    }

    // ---- What they hold ----

    #[test]
    fn those_on_top_think_more_of_blood_and_those_below_less() {
        let (mut w, m) = alone(8, 0.5);
        let usual = interest(w.sim(m[0]));
        w.sim_mut(m[1]).rank = 0.9;
        let high = interest(w.sim(m[1]));
        w.sim_mut(m[1]).holds = 4;
        mount(&mut w, m[1], true);
        assert!(usual < high && high < interest(w.sim(m[1])));
        w.sim_mut(m[2]).starvation = 0.9;
        bondage::bind(&mut w, m[3], m[1], bondage::Kind::Slave, 0.0);
        assert!(interest(w.sim(m[2])) < usual && interest(w.sim(m[3])) < interest(w.sim(m[2])));
        // A rich chiefdom on horseback comes to think more of it, and a poor one doesn't.
        let drifted = |mounted: bool| {
            let (mut w, m) = alone(8, 0.5);
            (w.tribe.chief, w.tribe.chiefdom) = (Some(m[0]), true);
            if mounted {
                m.iter().for_each(|&id| mount(&mut w, id, false));
            }
            w.tribe.surplus = 0.0;
            (0..120).for_each(|_| drift(&mut w));
            w.tribe.customs[HIERARCHY]
        };
        assert!(drifted(true) > 0.51 && drifted(false) == 0.5);
    }

    // ---- Whole worlds ----

    #[test]
    fn a_whole_world_has_nobles_and_equals_and_keeps_its_books() {
        let run = |temple_politics| {
            let mut w = World::new(Config { bards: false, years: 60, farming_tribes: 4, lifetimes: false, unfree: false, tenants: false, gentry: false, levies: false, random_ambition: false, rich_by_neighbours: false, wrongs: false, descent: false, temple_politics, ..Config::default() }, 4);
            while w.month < 60 * 12 {
                w.step();
                let mut seen = 0;
                for h in w.noble_houses.iter().filter(|h| h.ended.is_none()) {
                    assert!(h.members.contains(&h.head) || !w.sim(h.head).alive, "house {}", h.id);
                    seen += h.members.iter().filter(|&&m| w.sim(m).noble_house == Some(h.id)).count();
                }
                assert_eq!(seen, w.sims.iter().filter(|s| s.noble_house.is_some() && w.noble_houses[s.noble_house.unwrap() as usize].members.contains(&s.id)).count());
                assert!(w.tribes.iter().all(|t| (0.0..=1.0).contains(&t.customs[HIERARCHY])));
            }
            w
        };
        // The books are kept the same with temples and houses at odds. What happens in that world
        // is another history, without a noble wedding, so the tallies are read from the one without.
        run(true);
        let w = run(false);
        let t = &w.stats.nobility;
        assert!(t.houses_formed > 0 && t.noble_marriages > 0 && t.noble_chiefs > 0 && t.aristocratic_months > 0, "{t:?}");
        assert_eq!(run(false).fingerprint(), w.fingerprint());
    }

    #[test]
    fn switched_off_nothing_changes() {
        // What these worlds came to before there were horses or nobles (at 848b421).
        for (farming_tribes, was) in [(0, 0xf760_19fe_u32), (4, 0xb525_f71a)] {
            let mut w = World::new(Config { years: 40, farming_tribes, horses: false, hierarchy: false, steel: false, metal_tools: false, lasting_metal: false, ..Config::default().lawful() }, 5);
            let (horses, nobility) = (w.horses_rng.clone(), w.nobility_rng.clone());
            w.run();
            assert_eq!(w.fingerprint(), was, "{farming_tribes} farming tribes: {:08x}", w.fingerprint());
            assert!(w.horses_rng == horses && w.nobility_rng == nobility, "nobody drew from either");
            assert!(w.noble_houses.is_empty() && w.stats.nobility == Tally::default());
            assert!(w.sims.iter().all(|s| s.herd[herds::HORSES] == 0.0 && s.noble_house.is_none() && s.norms[HIERARCHY] == 0.0));
        }
    }
}
