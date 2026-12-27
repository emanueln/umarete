//! Bargains of power: who stands with the ruler, for what, and who stands together against them.
//!
//! **The altar and the throne.** A ruler unsure of their people, among people who believe, may
//! strike a lasting bargain with the temple: the ruler leaves its goods alone and gives to it every
//! month, and the priests tell the faithful to obey and bless the ruler's wars. The priests want
//! it the more the more the great houses are against them and the more the ruler believes. It holds
//! while the ruler pays and keeps their hands off; a ruler who taxes the temple or is put out of it
//! has broken it, and priests left unpaid for half a year walk away.
//!
//! **The crown and the houses.** Where the great houses are many and restive, a ruler may take them
//! into a bargain: the collectors pass their people by, and in return the heads send the ruler aid
//! from what they have, stand by the ruler with their own in a war for the seat and let old slights
//! go. Ambitious heads want it, and slighted ones don't trust it. When the houses are sore again, they
//! walk out of it.
//!
//! **Charters.** Where there are guilds and merchant houses with coin, a grasping ruler may charter
//! them: the crown shelters them, from its own harshness and from the nobles over them, and they pay
//! a share of their chests each month and stand by the ruler in town. A strike ends it, and so does
//! a chest that has run dry.
//!
//! **Against the ruler.** A temple that has been taxed or put the ruler out, and houses with slights
//! to remember, may make common cause, if they have no quarrel of their own: then more try for the
//! seat, and priests and nobles side against the ruler when it comes to blows. A craft guild that has
//! had enough of the nobles over it, with no charter to shelter it, takes the commoners' side, and
//! they come to blows with nobles the sooner.
//!
//! Every bargain is with one ruler, or against them. When they are gone the next has to strike their
//! own. What any of it comes to is left to the people in it. Rolls are on `World::alliances_rng`.
//! `--no-alliances` turns it off.

use crate::banking::{self, Holder};
use crate::coin;
use crate::culture::{self, HARSHNESS};
use crate::genes::Trait;
use crate::guilds::{self, GuildKind};
use crate::household;
use crate::nobility;
use crate::sim::{Sim, SimId};
use crate::specialists;
use crate::statecraft::Regime;
use crate::temple_politics;
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;

/// Monthly chance that a bargain that would suit both is struck, and the noise on what each side
/// makes of it.
const STRIKES: f64 = 1.0 / 24.0;
const NOISE: f32 = 0.15;
/// What each side has to want of a bargain for it to be struck, and what the ruler has to go on
/// wanting for it to be kept up.
const WANTS: f32 = 0.45;
const KEEPS_UP: f32 = 0.2;
/// The share of what the ruler can spare that goes to the temple each month, and the most.
const TITHE: f32 = 0.02;
const MOST_TITHE: f32 = 0.5;
/// Months unpaid before the priests, or the guilds, walk away.
const UNPAID: u32 = 6;
/// How much of what the devout hold against the ruler the priests talk away in a month, for the most
/// devout.
const PREACHED: f32 = 0.03;
/// What the share of grown people who are of the great houses has to be for them to count in full,
/// and how much of what they have to spare house heads send the ruler each month; what is left each
/// month of a slight while the bargain holds, and the slight at which houses walk out.
const MANY: f32 = 0.25;
const AID: f32 = 0.02;
const FORGIVEN: f32 = 0.97;
const SORE_AGAIN: f32 = 0.8;
/// What guilds have in their chests and larders, in months of food to each person, at which a ruler
/// wants it most; the share of chest and larder paid for a charter each month; what a charter takes
/// off a guild's discontent.
const RICH: f32 = 0.2;
const FEE: f32 = 0.02;
const SHELTER: f32 = 0.2;
/// What the houses' grudges against the temple must stay under for the two to stand together, and the
/// slight from which the most slighted house is against the ruler.
const AT_ODDS: f32 = 1.5;
const SLIGHTED: f32 = 0.5;
/// How fed up with nobles a craft guild has to be to take the commoners' side.
const FED_UP: f32 = 0.1;

/// How much less often anyone tries for the seat with the temple, the houses and the guilds behind
/// the ruler, and how much more with the temple and the houses against them; how much readier a people
/// is to go to war with the temple's blessing; how much those in a bargain lean to the ruler in a war
/// for the seat, and those against the ruler away; how much sooner commoners come to blows with nobles
/// with a guild behind them.
const WITH_TEMPLE: f64 = 0.85;
const WITH_HOUSES: f64 = 0.85;
const WITH_GUILDS: f64 = 0.9;
const DEFIED: f64 = 1.3;
const BLESSED: f64 = 1.15;
const SWORN: f32 = 0.15;
const AGAINST: f32 = 0.2;
const BACKED: f64 = 1.5;

/// Who a bargain is with, or between.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// The temple, with the ruler.
    Temple,
    /// The great houses, with the ruler.
    Houses,
    /// The guilds and merchant houses, with the ruler.
    Charter,
    /// The temple and the houses, against the ruler.
    Defiance,
    /// The craft guilds and the commoners, against the nobles.
    Commons,
}

pub const KINDS: usize = 5;

/// A bargain in a people, struck while one ruler holds its seat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pact {
    pub tribe: u32,
    pub kind: Kind,
    pub ruler: SimId,
    pub since: u32,
    /// Months in a row the ruler, or the guilds, could not pay.
    pub unpaid: u32,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Bargains struck of each kind, broken by the ruler, left by the other side, let lapse and
    /// ended with the ruler's time.
    pub struck: [u32; KINDS],
    pub broken: [u32; KINDS],
    pub left: [u32; KINDS],
    pub lapsed: [u32; KINDS],
    pub outlived: [u32; KINDS],
    /// Months each kind held, all told.
    pub months: [u32; KINDS],
    /// Food the temple was given, food the houses sent, and what the guilds paid, in months of food.
    pub tithes: f64,
    pub aid: f64,
    pub fees: f64,
}

pub fn on(world: &World) -> bool {
    world.cfg.alliances && world.cfg.statecraft
}

fn has(world: &World, tribe: u32, kind: Kind) -> bool {
    world.pacts.iter().any(|p| p.tribe == tribe && p.kind == kind)
}

/// Whether the active tribe has a bargain of this kind.
fn here(world: &World, kind: Kind) -> bool {
    on(world) && has(world, world.tribe.id, kind)
}

/// How much more often anyone tries for the seat of the active tribe, for who stands with its ruler and who against.
pub(crate) fn steady(world: &World) -> f64 {
    if !on(world) {
        return 1.0;
    }
    let mut f = 1.0;
    for (kind, by) in [(Kind::Temple, WITH_TEMPLE), (Kind::Houses, WITH_HOUSES), (Kind::Charter, WITH_GUILDS), (Kind::Defiance, DEFIED)] {
        if here(world, kind) {
            f *= by;
        }
    }
    f
}

/// How much readier tribe `t` is to go to war, with the temple's blessing.
pub(crate) fn blessed(world: &World, t: usize) -> f64 {
    if on(world) && has(world, world.tribes[t].id, Kind::Temple) { BLESSED } else { 1.0 }
}

/// Whether the collectors pass someone of the active tribe by: they are of a house in a bargain with the crown.
pub(crate) fn exempt(world: &World, id: SimId) -> bool {
    here(world, Kind::Houses) && nobility::house_of(world, id).is_some_and(|h| h.tribe == world.tribe.id)
}

/// What a charter takes off the discontent of guild `g`.
pub(crate) fn shelter(world: &World, g: usize) -> f32 {
    let guild = &world.guilds[g];
    if on(world) && matches!(guild.kind, GuildKind::Craft | GuildKind::Merchant) && has(world, guild.tribe, Kind::Charter) { SHELTER } else { 0.0 }
}

/// How much sooner commoners of the active tribe come to blows with nobles.
pub(crate) fn backed(world: &World) -> f64 {
    if here(world, Kind::Commons) { BACKED } else { 1.0 }
}

/// How much more someone of the active tribe leans to `rival` against its ruler in a war for the seat.
pub(crate) fn lean(world: &World, s: &Sim, ruler: SimId) -> f32 {
    if !on(world) || world.tribe.chief != Some(ruler) {
        return 0.0;
    }
    let priest = specialists::is_priest(s) && temple_politics::wholehearted(world, s.id);
    let noble = nobility::house_of(world, s.id).is_some_and(|h| h.tribe == world.tribe.id);
    let guild = guilds::formal_of(world, s.id).is_some_and(|g| matches!(world.guilds[g].kind, GuildKind::Craft | GuildKind::Merchant));
    let mut lean = 0.0;
    if priest && here(world, Kind::Temple) || noble && here(world, Kind::Houses) || guild && here(world, Kind::Charter) {
        lean -= SWORN;
    }
    if (priest || noble) && here(world, Kind::Defiance) {
        lean += AGAINST;
    }
    lean
}

/// Grown, free people of the active tribe.
fn grown(world: &World) -> Vec<SimId> {
    world.tribe.members.iter().copied().filter(|&id| { let s = world.sim(id); s.alive && s.is_adult() && !s.is_bound(world.month) }).collect()
}

/// How unsure a ruler is of their people: what they hold against the ruler, and the houses' slights.
fn unsure(world: &World, grown: &[SimId]) -> f32 {
    let grievance = grown.iter().map(|&id| world.sim(id).grievance.clamp(0.0, 1.0)).sum::<f32>() / grown.len().max(1) as f32;
    0.6 * grievance + 0.4 * slights(world).min(1.0)
}

/// Noble houses of the active tribe with a grown head.
fn houses(world: &World) -> Vec<usize> {
    let tribe = world.tribe.id;
    let ours = |h: &&nobility::NobleHouse| h.ended.is_none() && h.tribe == tribe && { let s = world.sim(h.head); s.alive && s.is_adult() };
    world.noble_houses.iter().filter(ours).map(|h| h.id as usize).collect()
}

fn slights(world: &World) -> f32 {
    houses(world).into_iter().map(|h| world.noble_houses[h].slight).sum()
}

/// What a guild has in its chest and larder, in months of food.
fn worth(world: &World, g: usize) -> f32 {
    let guild = &world.guilds[g];
    guild.larder.max(0.0) + guild.coffer.max(0.0) / coin::price(world, guild.master)
}

/// Craft guilds and merchant houses of the active tribe whose master is at home.
fn guilds(world: &World) -> Vec<usize> {
    let tribe = world.tribe.id;
    let fit = |g: &guilds::Guild| g.ended.is_none() && g.tribe == tribe && !g.ring && matches!(g.kind, GuildKind::Craft | GuildKind::Merchant) && world.sim(g.master).alive && world.tribe.members.contains(&g.master);
    world.guilds.iter().enumerate().filter(|x| fit(x.1)).map(|x| x.0).collect()
}

/// Bargains nobody is left to keep end with the time of those who made them.
fn forget(world: &mut World, gone: impl Fn(&Pact) -> bool) {
    let ended = &mut world.stats.alliances.outlived;
    world.pacts.retain(|p| {
        let gone = gone(p);
        ended[p.kind as usize] += gone as u32;
        !gone
    });
}

/// Where the chiefdom has fallen apart there is no seat to bargain with.
pub(crate) fn lapse(world: &mut World) {
    if on(world) {
        let tribe = world.tribe.id;
        forget(world, |p| p.tribe == tribe);
    }
}

/// Once a month in the active tribe, which has `chief`, after the temple has had its month.
pub(crate) fn month(world: &mut World, chief: SimId) {
    if !on(world) {
        return;
    }
    let tribe = world.tribe.id;
    if world.month.is_multiple_of(12) {
        let live: std::collections::BTreeSet<u32> = world.tribes.iter().map(|t| t.id).chain([tribe]).collect();
        forget(world, |p| !live.contains(&p.tribe));
    }
    // Bargains made with the last ruler, or against them, end with their time.
    let mut k = 0;
    while k < world.pacts.len() {
        let p = world.pacts[k];
        if p.tribe == tribe && p.ruler != chief && p.kind != Kind::Commons {
            world.pacts.remove(k);
            world.stats.alliances.outlived[p.kind as usize] += 1;
        } else {
            k += 1;
        }
    }
    let grown = grown(world);
    temple(world, chief, &grown);
    houses_bargain(world, chief, &grown);
    charter(world, chief);
    defiance(world, chief);
    commons(world, chief);
    for p in world.pacts.iter().filter(|p| p.tribe == tribe) {
        world.stats.alliances.months[p.kind as usize] += 1;
    }
}

/// Whether a bargain that suits both sides this much is struck this month.
fn struck(world: &mut World, ruler: f32, other: f32) -> bool {
    if !world.alliances_rng.gen_bool(STRIKES) {
        return false;
    }
    let (a, b) = (world.alliances_rng.gen_range(-NOISE..NOISE), world.alliances_rng.gen_range(-NOISE..NOISE));
    ruler + a >= WANTS && other + b >= WANTS
}

fn strike(world: &mut World, kind: Kind, chief: SimId, text: String) {
    let tribe = world.tribe.id;
    world.pacts.push(Pact { tribe, kind, ruler: chief, since: world.month, unpaid: 0 });
    let first = world.stats.alliances.struck[kind as usize] == 0;
    world.stats.alliances.struck[kind as usize] += 1;
    world.chronicle(ChronicleKind::Leadership, if first { 3 } else { 2 }, tribe, text);
}

/// How a bargain ended: broken by the ruler, left by the other side, or let lapse.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Broken,
    Left,
    Lapsed,
}

fn end(world: &mut World, kind: Kind, how: End, text: String) {
    let tribe = world.tribe.id;
    world.pacts.retain(|p| p.tribe != tribe || p.kind != kind);
    let t = &mut world.stats.alliances;
    match how {
        End::Broken => t.broken[kind as usize] += 1,
        End::Left => t.left[kind as usize] += 1,
        End::Lapsed => t.lapsed[kind as usize] += 1,
    }
    world.chronicle(ChronicleKind::Leadership, if how == End::Lapsed { 1 } else { 2 }, tribe, text);
}

fn pact_mut(world: &mut World, kind: Kind) -> Option<&mut Pact> {
    let tribe = world.tribe.id;
    world.pacts.iter_mut().find(|p| p.tribe == tribe && p.kind == kind)
}

/// What the ruler can spare.
fn spare(world: &World, id: SimId) -> f32 {
    let holder = household::owner(world, id);
    (world.sim(holder).store - temple_politics::keeps(world, holder)).max(0.0)
}

// ---- The altar and the throne ----

fn temple(world: &mut World, chief: SimId, grown: &[SimId]) {
    if !world.cfg.belief {
        return;
    }
    let (them, who) = (people(world.tribe.id), person(chief));
    let priests = temple_politics::priests(world);
    let clergy = &world.tribe.clergy;
    let (taxed, banned) = (clergy.taxed, clergy.banned.is_some_and(|b| b.0 == chief));
    let devotion = world.tribe.customs[culture::FAITH];
    let faith = world.sim(chief).norms[culture::FAITH];
    let ruler = 0.5 * unsure(world, grown) + 0.5 * devotion * (0.5 + 0.5 * faith);
    if here(world, Kind::Temple) {
        if priests.is_empty() {
            return end(world, Kind::Temple, End::Lapsed, format!("There were no priests left among the {them} to keep the bargain with {who}"));
        }
        if taxed || banned {
            return end(world, Kind::Temple, End::Broken, format!("{who} had laid hands on what was the temple's, and the priests of the {them} no longer told the faithful to obey"));
        }
        if ruler < KEEPS_UP {
            return end(world, Kind::Temple, End::Lapsed, format!("{who} no longer saw the need to give to the temple of the {them}, and the priests no longer spoke for them"));
        }
        let tithe = (TITHE * spare(world, chief)).min(MOST_TITHE);
        let unpaid = if tithe > 0.01 {
            temple_politics::offer(world, chief, &priests, tithe, 0.0);
            world.stats.alliances.tithes += tithe as f64;
            0
        } else {
            pact_mut(world, Kind::Temple).map_or(0, |p| p.unpaid + 1)
        };
        if let Some(p) = pact_mut(world, Kind::Temple) {
            p.unpaid = unpaid;
        }
        if unpaid >= UNPAID {
            return end(world, Kind::Temple, End::Left, format!("The priests of the {them} had had nothing from {who} for half a year, and walked away from the bargain"));
        }
        // The priests tell the faithful to obey.
        for &id in grown {
            let s = world.sim_mut(id);
            if s.id != chief {
                s.grievance *= 1.0 - PREACHED * s.norms[culture::FAITH].clamp(0.0, 1.0);
            }
        }
        return;
    }
    if priests.is_empty() || priests.contains(&chief) || taxed || banned || world.tribe.state.regime == Regime::Temple || here(world, Kind::Defiance) {
        return;
    }
    // The priests want a shield against the houses, and a ruler who believes.
    let calling = priests.iter().map(|&p| crate::belief::calling(world.sim(p))).sum::<f32>() / priests.len() as f32;
    let them_wants = 0.5 * (temple_politics::sore(world) / 1.5).min(1.0) + 0.5 * faith * calling + 0.2 * devotion;
    if struck(world, ruler, them_wants) {
        strike(world, Kind::Temple, chief, format!("{who} swore to protect the temple of the {them} and give to it every month, and its priests told the faithful to obey {who} and blessed their wars"));
    }
}

// ---- The crown and the houses ----

fn houses_bargain(world: &mut World, chief: SimId, grown: &[SimId]) {
    if !world.cfg.hierarchy {
        return;
    }
    let (them, who) = (people(world.tribe.id), person(chief));
    let houses: Vec<usize> = houses(world).into_iter().filter(|&h| world.noble_houses[h].head != chief).collect();
    let n = houses.len().max(1) as f32;
    let slight = houses.iter().map(|&h| world.noble_houses[h].slight.min(1.5)).sum::<f32>() / n;
    let nobles = grown.iter().filter(|&&id| nobility::house_of(world, id).is_some()).count();
    let clout = (nobles as f32 / (MANY * grown.len().max(1) as f32)).min(1.0);
    let ruler = 0.5 * clout + 0.5 * slights(world).min(1.0);
    if here(world, Kind::Houses) {
        if houses.is_empty() {
            return end(world, Kind::Houses, End::Lapsed, format!("No great house of the {them} was left to stand by {who}"));
        }
        if slight >= SORE_AGAIN {
            return end(world, Kind::Houses, End::Left, format!("The great houses of the {them} had been slighted once too often, and would no longer stand by {who}"));
        }
        if ruler < KEEPS_UP {
            return end(world, Kind::Houses, End::Lapsed, format!("{who} had no more need of the great houses of the {them}, and sent the collectors to their people again"));
        }
        for h in houses {
            let head = world.noble_houses[h].head;
            let aid = AID * spare(world, head);
            if aid > 0.0 {
                let holder = household::owner(world, head);
                world.sim_mut(holder).store -= aid;
                household::put(world, chief, aid);
                world.stats.alliances.aid += aid as f64;
            }
            world.noble_houses[h].slight *= FORGIVEN;
        }
        return;
    }
    if houses.is_empty() || here(world, Kind::Defiance) {
        return;
    }
    // Ambitious heads want office and exemptions; slighted ones don't trust it.
    let them_wants = houses.iter().map(|&h| { let s = world.sim(world.noble_houses[h].head); 0.5 * s.t(Trait::Ambition) / 100.0 + 0.5 * (1.0 - world.noble_houses[h].slight.min(1.0)) }).sum::<f32>() / n;
    if struck(world, ruler, them_wants) {
        strike(world, Kind::Houses, chief, format!("{who} let the great houses of the {them} keep what their people owed, and their heads swore aid and their swords to {who}"));
    }
}

// ---- Charters ----

fn charter(world: &mut World, chief: SimId) {
    if !guilds::on(world) {
        return;
    }
    let (them, who) = (people(world.tribe.id), person(chief));
    let ours: Vec<usize> = guilds(world).into_iter().filter(|&g| world.guilds[g].master != chief).collect();
    let n = world.tribe.members.len().max(1) as f32;
    let chests: f32 = ours.iter().map(|&g| worth(world, g)).sum();
    let c = world.sim(chief);
    let ruler = 0.5 * (1.0 - c.t(Trait::Generosity) / 100.0) + 0.5 * (chests / (RICH * n)).min(1.0);
    if here(world, Kind::Charter) {
        if ours.is_empty() {
            return end(world, Kind::Charter, End::Lapsed, format!("No guild of the {them} was left to hold a charter of {who}"));
        }
        if ours.iter().any(|&g| world.month < world.guilds[g].strike_until) {
            return end(world, Kind::Charter, End::Left, format!("A guild of the {them} stopped work all the same, and the charters of {who} were torn up"));
        }
        if ruler < KEEPS_UP {
            return end(world, Kind::Charter, End::Lapsed, format!("{who} let the charters of the guilds of the {them} lapse"));
        }
        let mut paid = 0.0;
        for g in ours {
            paid += FEE * worth(world, g);
            let (coin, food) = (FEE * world.guilds[g].coffer.max(0.0), FEE * world.guilds[g].larder.max(0.0));
            if coin > 0.0 {
                banking::move_marks(world, Holder::House(g), Holder::Person(chief), coin, Some(FEE));
                world.guilds[g].coffer -= coin;
                world.sim_mut(chief).coin += coin;
            }
            world.guilds[g].larder -= food;
            household::put(world, chief, food);
        }
        world.stats.alliances.fees += paid as f64;
        let unpaid = if paid > 0.001 { 0 } else { pact_mut(world, Kind::Charter).map_or(0, |p| p.unpaid + 1) };
        if let Some(p) = pact_mut(world, Kind::Charter) {
            p.unpaid = unpaid;
        }
        if unpaid >= UNPAID {
            end(world, Kind::Charter, End::Lapsed, format!("The chests of the guilds of the {them} were empty, and the charters of {who} lapsed"));
        }
        return;
    }
    if ours.is_empty() {
        return;
    }
    // Guilds want a ruler who is not harsh, and shelter from the nobles over them.
    let harsh = 0.5 * c.norms[HARSHNESS] + 0.5 * world.tribe.customs[HARSHNESS];
    let pressed = ours.iter().map(|&g| nobility::unrest(world, &world.tribe, world.guilds[g].master)).sum::<f32>() / ours.len() as f32;
    let them_wants = 0.6 * (1.0 - harsh) + (2.0 * pressed).min(0.6);
    if struck(world, ruler, them_wants) {
        strike(world, Kind::Charter, chief, format!("{who} gave the guilds and merchant houses of the {them} charters and the crown's shelter, and they paid for it from their chests"));
    }
}

// ---- Against the ruler ----

fn defiance(world: &mut World, chief: SimId) {
    if !world.cfg.belief || !world.cfg.hierarchy {
        return;
    }
    let (them, who) = (people(world.tribe.id), person(chief));
    let clergy = &world.tribe.clergy;
    let wronged = clergy.taxed || clergy.banned.is_some_and(|b| b.0 == chief);
    let houses = houses(world);
    let slight = houses.iter().map(|&h| world.noble_houses[h].slight).fold(0.0, f32::max);
    let at_odds = temple_politics::sore(world);
    let priests = temple_politics::priests(world);
    if here(world, Kind::Defiance) {
        if priests.is_empty() || houses.is_empty() {
            return end(world, Kind::Defiance, End::Lapsed, format!("The temple and the great houses of the {them} had nobody left to stand against {who}"));
        }
        if at_odds >= 1.5 * AT_ODDS {
            return end(world, Kind::Defiance, End::Left, format!("The priests and the great houses of the {them} fell out among themselves, and {who} had nothing more to fear from them together"));
        }
        if !wronged && slight < SLIGHTED / 2.0 {
            return end(world, Kind::Defiance, End::Lapsed, format!("{who} made it up with the temple and the great houses of the {them}, who no longer stood together against them"));
        }
        return;
    }
    if !wronged || slight < SLIGHTED || at_odds >= AT_ODDS || priests.is_empty() || here(world, Kind::Temple) || here(world, Kind::Houses) {
        return;
    }
    if world.alliances_rng.gen_bool(STRIKES) {
        strike(world, Kind::Defiance, chief, format!("The priests and the great houses of the {them} put their quarrels aside and stood together against {who}"));
    }
}

fn commons(world: &mut World, chief: SimId) {
    if !guilds::on(world) || !world.cfg.hierarchy {
        return;
    }
    let them = people(world.tribe.id);
    let crafts: Vec<usize> = guilds(world).into_iter().filter(|&g| world.guilds[g].kind == GuildKind::Craft).collect();
    let fed_up = crafts.iter().copied().find(|&g| nobility::unrest(world, &world.tribe, world.guilds[g].master) >= FED_UP);
    if here(world, Kind::Commons) {
        if fed_up.is_none() {
            return end(world, Kind::Commons, End::Lapsed, format!("The craft guilds of the {them} no longer took the commoners' side against the nobles"));
        }
        if here(world, Kind::Charter) {
            return end(world, Kind::Commons, End::Left, format!("With the crown's charter to shelter them, the craft guilds of the {them} left the commoners to their quarrel with the nobles"));
        }
        return;
    }
    let Some(g) = fed_up.filter(|_| !here(world, Kind::Charter)) else { return };
    if world.alliances_rng.gen_bool(STRIKES) {
        let master = world.guilds[g].master;
        strike(world, Kind::Commons, chief, format!("The craft guild of the {them} under {} took the commoners' side against the nobles", person(master)));
    }
}

// ---- Reports ----

/// Yearly snapshot for CSV export.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    /// Bargains of each kind in force now, and struck so far.
    pub now: [u32; KINDS],
    pub struck: u32,
    pub broken: u32,
}

pub(crate) const CSV_HEAD: &str = ",pacts_temple,pacts_houses,pacts_charter,pacts_defiance,pacts_commons,pacts_struck,pacts_broken";

impl Year {
    pub(crate) fn csv(&self) -> String {
        let n = self.now;
        format!(",{},{},{},{},{},{},{}", n[0], n[1], n[2], n[3], n[4], self.struck, self.broken)
    }
}

pub(crate) fn year(world: &World) -> Year {
    let mut now = [0; KINDS];
    for p in &world.pacts {
        now[p.kind as usize] += 1;
    }
    let t = &world.stats.alliances;
    Year { now, struck: t.struck.iter().sum(), broken: t.broken.iter().sum::<u32>() + t.left.iter().sum::<u32>() }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.alliances;
    let years = |k: usize| t.months[k] as f64 / 12.0 / t.struck[k].max(1) as f64;
    let each = |k: usize| format!("{} struck, {} broken by the ruler, {} left by the other side, {} let lapse and {} ended with the ruler, holding {:.1} years each", t.struck[k], t.broken[k], t.left[k], t.lapsed[k], t.outlived[k], years(k));
    format!(
        "Bargains of power: with the temple {}; with the great houses {}; charters {}. Against the ruler, temple and houses together {}; guilds with the commoners against the nobles {}. {:.0} food given to temples, {:.0} sent by houses, {:.0} food's worth paid for charters; {} bargains in force now",
        each(0), each(1), each(2), each(3), each(4), t.tithes, t.aid, t.fees, world.pacts.len()
    )
}

/// A line for the live view (see `live::notes`), or nothing.
pub(crate) fn shown(world: &World) -> String {
    if !on(world) || world.pacts.is_empty() {
        return String::new();
    }
    let y = year(world);
    format!("Bargains of power. {} with temples, {} with great houses, {} charters; {} against rulers, {} guilds with the commoners.", y.now[0], y.now[1], y.now[2], y.now[3], y.now[4])
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for p in &world.pacts {
        [p.tribe, p.kind as u32, p.ruler, p.since, p.unpaid].into_iter().for_each(&mut mix);
    }
    let draws = world.alliances_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::ages;
    use crate::specialists::Role;
    use crate::world::Config;

    /// One devout people under a chief, with two priests, two noble houses and a full store.
    fn world(seed: u64) -> (World, Vec<SimId>) {
        let cfg = Config { statecraft: true, belief: true, specialists: true, hierarchy: true, alliances: true, founding_tribes: 1, starting_population: 40, ..Config::bare() };
        let mut w = World::new(cfg, seed);
        w.alliances_rng = rand::SeedableRng::seed_from_u64(seed);
        let m = w.tribes[0].members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            (s.age, s.partner, s.wives, s.faith, s.store, s.coin, s.grievance) = (ages::ADULT + 80, None, Vec::new(), 1, 20.0, 0.0, 0.8);
            s.norms[culture::FAITH] = 0.9;
            for x in Trait::ALL {
                s.traits.set(x, 50.0);
            }
        }
        (w.tribes[0].faith, w.tribes[0].chief, w.tribes[0].chiefdom) = (1, Some(m[0]), true);
        w.tribes[0].customs[culture::FAITH] = 0.9;
        for &id in &m[1..3] {
            w.sim_mut(id).role = Some(Role::Priest);
        }
        w.activate(0);
        for pair in [[m[3], m[4]], [m[5], m[6]]] {
            let h = nobility::found(&mut w, pair[0]);
            nobility::join(&mut w, h, pair[1]);
        }
        (w, m)
    }

    fn months(w: &mut World, chief: SimId, n: u32) {
        for _ in 0..n {
            w.month += 1;
            month(w, chief);
        }
    }

    #[test]
    fn an_unsure_ruler_and_the_temple_strike_a_bargain_and_the_faithful_obey() {
        let (mut w, m) = world(1);
        months(&mut w, m[0], 240);
        assert!(w.stats.alliances.struck[Kind::Temple as usize] >= 1, "{:?}", w.stats.alliances);
        assert!(w.stats.alliances.tithes > 0.0);
        assert!(here(&w, Kind::Temple) && steady(&w) < 1.0 && w.sim(m[9]).grievance < 0.8);
        let s = w.sim(m[1]).clone();
        assert!(lean(&w, &s, m[0]) < 0.0);
        // A ruler who taxes the temple has broken it.
        w.tribe.clergy.taxed = true;
        months(&mut w, m[0], 1);
        assert!(!here(&w, Kind::Temple) && w.stats.alliances.broken[Kind::Temple as usize] == 1);
    }

    #[test]
    fn bargains_end_with_the_chiefdom_and_with_the_people() {
        let (mut w, m) = world(1);
        let (tribe, ruler) = (w.tribe.id, m[0]);
        let pact = |tribe| Pact { tribe, kind: Kind::Temple, ruler, since: 0, unpaid: 0 };
        w.pacts = vec![pact(tribe), pact(tribe + 99)];
        w.month = 11;
        months(&mut w, ruler, 1);
        assert!(w.pacts.iter().all(|p| p.tribe == tribe), "a people that is gone keeps no bargain");
        assert!(here(&w, Kind::Temple));
        lapse(&mut w);
        assert!(w.pacts.is_empty());
        assert_eq!(w.stats.alliances.outlived[Kind::Temple as usize], 2);
    }

    #[test]
    fn houses_in_a_bargain_pay_aid_and_no_dues_and_walk_out_when_slighted() {
        let (mut w, m) = world(2);
        for h in &mut w.noble_houses {
            h.slight = 0.3;
        }
        for _ in 0..240 {
            if here(&w, Kind::Houses) {
                break;
            }
            months(&mut w, m[0], 1);
        }
        assert!(here(&w, Kind::Houses), "{:?}", w.stats.alliances);
        months(&mut w, m[0], 1);
        assert!(exempt(&w, m[3]) && !exempt(&w, m[9]) && w.stats.alliances.aid > 0.0);
        for h in &mut w.noble_houses {
            h.slight = 1.2;
        }
        months(&mut w, m[0], 1);
        assert!(!here(&w, Kind::Houses) && w.stats.alliances.left[Kind::Houses as usize] == 1);
    }

    #[test]
    fn a_wronged_temple_and_slighted_houses_stand_together_against_the_ruler() {
        let (mut w, m) = world(3);
        for h in &mut w.noble_houses {
            h.slight = 1.0;
        }
        w.tribe.clergy.taxed = true;
        months(&mut w, m[0], 240);
        assert!(here(&w, Kind::Defiance), "{:?}", w.stats.alliances);
        assert!(steady(&w) > 1.0);
        let s = w.sim(m[3]).clone();
        assert!(lean(&w, &s, m[0]) > 0.0);
        // A new ruler has to strike their own bargains, and has nobody against them yet.
        months(&mut w, m[7], 1);
        assert!(!here(&w, Kind::Defiance) && w.stats.alliances.outlived[Kind::Defiance as usize] == 1);
    }

    #[test]
    fn nothing_when_switched_off() {
        let (mut w, m) = world(4);
        w.cfg.alliances = false;
        months(&mut w, m[0], 240);
        assert!(w.pacts.is_empty() && steady(&w) == 1.0 && w.alliances_rng.get_word_pos() == 0);
    }

    #[test]
    fn csv_columns_match_header() {
        let (w, _) = world(1);
        assert_eq!(CSV_HEAD.split(',').count(), year(&w).csv().split(',').count());
    }
}
