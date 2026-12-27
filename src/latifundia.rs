//! Great estates worked by the bound, the families who lose their land to them, and the quarrel
//! over land and debts that comes of it.
//!
//! **Estates.** Most who live off rents leave the plough alone and want only what keeps the
//! house. A great one who is more grasping than generous, and has bound people of their own,
//! puts them to all the land they can tend, and sells, lends or buys more with what it brings
//! in. So they keep buying land past what keeps the house (see `demesne`), and whoever sells to
//! them, hungry or deep in debt, isn't kept on for a share but goes. Before sowing, tenants who
//! work their land are turned off it for the bound to plough.
//!
//! **The displaced.** A family with no land left lives as it can: on another lord's land, in a
//! great house as servants, bound for what it owes, on the road with bandits, or in a town. Fewer
//! of the free men who march with the host have fields of their own to come home to. Whoever was
//! turned off holds it against the lord who did it.
//!
//! **Land and debts.** Where many have no land or owe much, they would rather have someone lead
//! them who has no estates and is known to give, and the great would rather have one of their
//! own. That is how they vote, and whom they stand by when it comes to blows (see `civil`). A ruler
//! of that sort, new to the seat, may strike off what the poor owe and give the land of the great
//! to whoever works it or has none. Those who lose by it don't forget it, and some act on it.
//!
//! Rolls are on `World::latifundia_rng`. `--no-latifundia` turns it off.

use crate::bondage::{self, Kind};
use crate::camp;
use crate::farm;
use crate::genes::Trait;
use crate::interest;
use crate::marriage;
use crate::sim::{DeathCause, Sim, SimId};
use crate::tenants;
use crate::urban::{self, Tier};
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, World, people, person};
use crate::writing;
use rand::Rng;

/// How many times as many plots a year a house buys while its bound are short of land.
const GRASPS: u32 = 3;
/// Most plots a lord turns tenants off in a year.
const MOST_TURNED_OUT: u32 = 4;
/// What being turned off land weighs, and what each plot adds.
const TURNED_OFF: f32 = 0.3;
const EACH_PLOT: f32 = 0.1;
/// Plots for each grown member that a household works for itself, past which it has an estate.
const KEEP: u32 = 6;
/// Months of what their household eats owed from which someone is poor.
const DEEP: f32 = 6.0;
/// How much it counts in a vote, and in taking sides, whether someone stands for the poor or the great.
const CLASS_VOTE: f32 = 20.0;
const SIDES: f32 = 0.3;
/// Years after taking the seat in which a ruler may set about it, the share of free households
/// that must be poor and the fewest of them, and the yearly chance for the most generous.
const NEW: u32 = 3;
const POOR: f32 = 0.3;
const LEAST: usize = 4;
const REFORMS: f32 = 0.5;
/// Plots given to each family without land, what one is worth to whoever loses it, and how much
/// of what they eat in a month lost makes a grudge as bad as can be.
const GIVEN: u32 = 3;
const PLOT_WORTH: f32 = writing::SALE_PRICE;
const LOST: f32 = 0.05;
/// What it does for a ruler's name, and how much of their grievance the poor let go.
const PRESTIGE: f32 = 2.0;
const EASED: f32 = 0.5;
/// Years after which a family without land, or a ruler who set about it, is looked at for the last time.
const FOLLOWED: u32 = 10;

/// What became of a family turned off its land: land of its own again, land of a lord's, bound,
/// serving in a great house, among outcasts and bandits, or dead.
pub const FATES: usize = 6;
const OWN: usize = 0;
const TENANT: usize = 1;
const BOUND: usize = 2;
const SERVES: usize = 3;
const OUTLAWED: usize = 4;
const DIED: usize = 5;

/// What became of a ruler who struck off debts and gave land away.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum After {
    #[default]
    Rules,
    /// Murdered, or killed in a fight for the seat or over a grudge.
    Killed,
    /// Alive, and somebody else sits there.
    Lost,
    Died,
}

/// A ruler who set about it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reform {
    pub ruler: SimId,
    pub month: u32,
    pub after: After,
    /// Whether it is settled what became of them.
    pub done: bool,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Plots taken in hand when they were bought, and taken back from tenants for the bound to plough.
    pub bought_in_hand: u32,
    pub turned_out: u32,
    /// Families left without land by it, and the first thing that became of them.
    pub displaced: u32,
    pub fates: [u32; FATES],
    /// Rulers who set about it, debts they struck off, people freed from bondage for a debt,
    /// leases ended in favour of who worked the land, plots given to families without any, and
    /// people who lost by it.
    pub reforms: Vec<Reform>,
    pub forgiven: f64,
    pub freed: u32,
    pub leases_ended: u32,
    pub given: u32,
    pub losers: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.latifundia && crate::demesne::on(world)
}

/// How much more ambitious than generous someone is.
fn greed(s: &Sim) -> f32 {
    s.t(Trait::Ambition) - s.t(Trait::Generosity)
}

/// Whether someone is more ambitious and less generous than most of the grown people about them.
fn grasping(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    let (sum, n) = world.tribe_around(id).members.iter().map(|&m| world.sim(m)).filter(|m| m.alive && m.is_adult()).fold((0.0, 0u32), |(a, n), m| (a + greed(m), n + 1));
    greed(s) > sum / n.max(1) as f32
}

/// Whether the head of a household puts the bound it holds to all the land they can tend.
pub(crate) fn for_market(world: &World, head: SimId, workers: &[SimId]) -> bool {
    on(world) && !workers.is_empty() && tenants::lordly(world, head) && grasping(world, head)
}

/// Plots a lord keeps from tenants for the bound to plough, if they put the bound to all they can tend.
pub(crate) fn tends(world: &mut World, lord: SimId) -> Option<f32> {
    if !on(world) {
        return None;
    }
    let workers = bondage::workers(world, lord);
    if !for_market(world, lord, &workers) {
        return None;
    }
    // From their own camp, as every household reckons its plots (see `farm::short_of`).
    let home = world.sim(lord).camp;
    let camp = world.cfg.lords_camp.then(|| std::mem::replace(&mut world.tribe.camp, home));
    let wanted = farm::wants(world, lord) as f32;
    if let Some(camp) = camp {
        world.tribe.camp = camp;
    }
    Some(wanted)
}

/// Plots more than they hold that the bound of someone who puts them to all they can tend would plough.
pub(crate) fn short(world: &mut World, lord: SimId) -> u32 {
    tends(world, lord).map_or(0, |n| (n as u32).saturating_sub(held(world, lord)))
}

/// Most plots a house buys in a year.
pub(crate) fn most(world: &mut World, buyer: SimId, usual: u32) -> u32 {
    if short(world, buyer) > 0 { usual * GRASPS } else { usual }
}

/// How many plots of this piece the lord would keep for the bound.
pub(crate) fn keeps(world: &mut World, lord: SimId, piece: &farm::Field) -> u32 {
    if !on(world) {
        return 0;
    }
    let workers = bondage::workers(world, lord);
    if for_market(world, lord, &workers) { farm::short_of(world, lord, piece).min(piece.plots) } else { 0 }
}

/// A spouse who farms with the head shares the same land, including that of the other wives.
fn head(world: &World, id: SimId) -> SimId {
    let s = world.sim(id);
    if s.is_female() && s.bond.is_none() {
        return s.partner.filter(|&p| world.sim(p).alive && world.sim(p).bond.is_none()).unwrap_or(id);
    }
    id
}

fn family(world: &World, id: SimId) -> impl Iterator<Item = SimId> + '_ {
    let h = head(world, id);
    std::iter::once(h).chain(marriage::mates(world.sim(h)).filter(|&p| world.sim(p).alive && world.sim(p).bond.is_none()))
}

/// Whether nobody in someone's household has a field.
fn landless(world: &World, id: SimId) -> bool {
    family(world, id).all(|p| world.sim(p).fields.is_empty())
}

/// Someone sold plots to a lord who works them with the bound, and doesn't stay on them.
pub(crate) fn sold_off(world: &mut World, seller: SimId, lord: SimId, plots: u32) {
    let first = world.stats.latifundia.bought_in_hand == 0;
    world.stats.latifundia.bought_in_hand += plots;
    gone(world, seller);
    if first {
        let tribe = world.tribe.id;
        let text = format!("{} bought land of {} among the {}, and put the bound to plough it", person(lord), person(seller), people(tribe));
        world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
    }
}

/// A household is without land now: it is followed to see what becomes of it.
fn gone(world: &mut World, id: SimId) {
    let id = head(world, id);
    if landless(world, id) && !world.displaced.contains_key(&id) {
        world.displaced.insert(id, world.month);
        world.stats.latifundia.displaced += 1;
    }
}

/// Before sowing in the active tribe: great ones who put the bound to all the land they can
/// tend turn tenants off land of theirs that the bound could plough.
pub(crate) fn turn_out(world: &mut World) {
    if !on(world) || !farm::before_sowing(world) || world.leases.is_empty() {
        return;
    }
    let mut lords: Vec<SimId> = world.leases.iter().map(|l| l.lord).filter(|id| world.tribe.members.contains(id)).collect();
    lords.sort_unstable();
    lords.dedup();
    for lord in lords {
        let workers = bondage::workers(world, lord);
        if farm::household(world, lord).is_none() || !for_market(world, lord, &workers) {
            continue;
        }
        let mut taken = 0;
        while taken < MOST_TURNED_OUT {
            let bare = |w: &World, id: SimId| w.sim(id).fields.iter().position(|f| f.sown.is_none());
            let living = |w: &World, id: SimId| w.sim(id).alive || !w.cfg.living_tenants;
            let Some(i) = world.leases.iter().position(|l| l.lord == lord && living(world, l.tenant) && bare(world, l.tenant).is_some()) else { break };
            let tenant = world.leases[i].tenant;
            let Some(field) = bare(world, tenant) else { break };
            let short = farm::short_of(world, lord, &world.sim(tenant).fields[field].clone());
            let n = short.min(world.leases[i].plots).min(MOST_TURNED_OUT - taken);
            if n == 0 {
                break;
            }
            let piece = farm::carve(world, tenant, field, n);
            farm::hand_over(world, lord, piece);
            world.leases[i].plots -= piece.plots;
            world.leases.retain(|l| l.plots > 0);
            taken += piece.plots;
            world.stats.latifundia.turned_out += piece.plots;
            violence::resent(world, tenant, lord, (TURNED_OFF + EACH_PLOT * piece.plots as f32).min(1.0), Cause::Dispossessed);
            gone(world, tenant);
            if piece.plots == 0 {
                break;
            }
        }
    }
}

// ---- Rich and poor ----

/// Plots someone's household holds.
fn held(world: &World, id: SimId) -> u32 {
    family(world, id).map(|p| world.sim(p)).flat_map(|x| x.fields.iter()).map(|f| f.plots).sum()
}

/// Plots a household works for itself, past which it has an estate.
fn keep(world: &World, id: SimId) -> u32 {
    KEEP * family(world, id).count() as u32
}

/// A tenant works the plots, but the lord owns them.
fn surplus(world: &World, id: SimId) -> u32 {
    family(world, id).map(|p| tenants::free_plots(world, p)).sum::<u32>().saturating_sub(keep(world, id))
}

/// Whether someone has land that others work for them, or more of their own than keeps their house.
pub(crate) fn landed(world: &World, id: SimId) -> bool {
    family(world, id).any(|p| tenants::rented(world, p) > 0) || surplus(world, id) > 0
}

/// What someone owes: on the network's books and to neighbours.
pub(crate) fn owes(world: &World, id: SimId) -> f32 {
    world.sim(id).debt.max(0.0)
        + world.food_loans.get(&id).into_iter().flat_map(|loans| loans.values()).sum::<f32>()
        + world.tabs.iter().filter(|t| t.debtor == id).map(|t| t.owed).sum::<f32>()
        + world.credit.notes.iter().filter(|n| n.debtor == id && n.house.is_none()).map(|n| n.owed).sum::<f32>()
}

/// Whether someone free and grown is without land, or owes half a year of what their household eats.
pub(crate) fn poor(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.alive && s.is_adult() && s.bond.is_none() && !landed(world, id) && !tenants::lordly(world, id)
        && (landless(world, id) || owes(world, id) >= DEEP * writing::need_of_all(world, id).max(0.1))
}

/// How much someone is drawn to `leader`, from -1 to 1, for what they would do about land and debts.
fn pull(world: &World, id: SimId, leader: SimId) -> f32 {
    if id == leader {
        return 0.0;
    }
    let gives = world.sim(leader).t(Trait::Generosity) / 100.0;
    let great = landed(world, leader);
    if landed(world, id) {
        if great { 1.0 } else { -gives }
    } else if poor(world, id) {
        if great { -1.0 } else { gives }
    } else {
        0.0
    }
}

/// What `voter` adds to the appeal of `candidate` for it (see `politics::vote`).
pub(crate) fn appeal(world: &World, voter: SimId, candidate: SimId) -> f32 {
    CLASS_VOTE * pull(world, voter, candidate)
}

/// How far someone leans to `rival` over `ruler` for it, when it comes to blows (see `civil`).
pub(crate) fn side(world: &World, id: SimId, ruler: SimId, rival: SimId) -> f32 {
    SIDES * (pull(world, id, rival) - pull(world, id, ruler)) / 2.0
}

// ---- Land and debts ----

/// Once a year before sowing in the active tribe: a ruler new to the seat who has no estate may,
/// as far as they give, strike off what the poor owe and give them the land of the great.
pub(crate) fn month(world: &mut World) {
    if !on(world) || !farm::before_sowing(world) {
        return;
    }
    let Some(chief) = world.tribe.chief.filter(|&c| world.sim(c).alive) else { return };
    if world.month >= world.tribe.chief_since + 12 * NEW || landed(world, chief) || world.stats.latifundia.reforms.iter().any(|r| r.ruler == chief) {
        return;
    }
    let members = world.tribe.members.clone();
    if !members.iter().any(|&m| !world.sim(m).fields.is_empty()) {
        return;
    }
    let free: Vec<SimId> = members.iter().copied().filter(|&id| world.sim(id).bond.is_none() && farm::household(world, id).is_some()).collect();
    let poor: Vec<SimId> = free.iter().copied().filter(|&id| id != chief && poor(world, id)).collect();
    if poor.len() < LEAST || (poor.len() as f32) < POOR * free.len() as f32 || !anything(world, chief, &poor) {
        return;
    }
    let chance = (REFORMS * world.sim(chief).t(Trait::Generosity) / 100.0).clamp(0.0, 1.0);
    if world.latifundia_rng.gen_bool(chance as f64) {
        reform(world, chief, &poor);
    }
}

/// Whether the poor owe anything, or the great hold anything to give them.
fn anything(world: &World, chief: SimId, poor: &[SimId]) -> bool {
    let ours = |id: SimId| id == chief || farm::same_household(world, id, chief);
    let members = &world.tribe.members;
    poor.iter().any(|&id| owes(world, id) > 0.0)
        || members.iter().any(|&id| world.sim(id).bond.is_some_and(|b| b.kind == Kind::Debt && !ours(b.holder)))
        || world.leases.iter().any(|l| members.contains(&l.lord) && !ours(l.lord))
        || members.iter().any(|&id| !ours(id) && farm::household(world, id).is_some() && surplus(world, id) > 0)
}

/// Everything `debtors` owe is struck off: on the network's books, to neighbours, at taverns and
/// on notes. What each lender lost is added to `lost`, and the whole returned.
pub(crate) fn strike_off(world: &mut World, debtors: &[SimId], lost: &mut std::collections::BTreeMap<SimId, f32>) -> f32 {
    let mut forgiven = 0.0f32;
    for &id in debtors {
        let lender = writing::creditor(world, id);
        let debt = std::mem::take(&mut world.sim_mut(id).debt).max(0.0);
        forgiven += debt;
        if let Some(l) = lender {
            *lost.entry(l).or_default() += debt;
        }
        for (lender, owed) in world.food_loans.remove(&id).into_iter().flatten() {
            forgiven += owed;
            *lost.entry(lender).or_default() += owed;
        }
        for t in world.tabs.iter().filter(|t| t.debtor == id) {
            forgiven += t.owed;
            *lost.entry(t.keeper).or_default() += t.owed;
        }
        world.tabs.retain(|t| t.debtor != id);
        for (l, owed) in interest::strike_off(world, id) {
            forgiven += owed;
            *lost.entry(l).or_default() += owed;
        }
    }
    forgiven
}

fn reform(world: &mut World, chief: SimId, poor: &[SimId]) {
    let mut lost: std::collections::BTreeMap<SimId, f32> = Default::default();
    let mut forgiven = strike_off(world, poor, &mut lost);
    let mut freed = 0;
    let ours = |w: &World, id: SimId| id == chief || farm::same_household(w, id, chief);
    let members = world.tribe.members.clone();
    // Those bound for what they owed go free.
    for &id in &members {
        if let Some(b) = world.sim(id).bond.filter(|b| b.kind == Kind::Debt && !ours(world, b.holder)) {
            forgiven += b.owed.max(0.0);
            *lost.entry(b.holder).or_default() += b.owed.max(0.0);
            bondage::free(world, id);
            freed += 1;
        }
    }
    // Who works land for a lord has it for their own.
    let mut ended = 0;
    let mut leases = std::mem::take(&mut world.leases);
    leases.retain(|l| {
        let theirs = members.contains(&l.lord) && !ours(world, l.lord);
        if theirs {
            *lost.entry(l.lord).or_default() += PLOT_WORTH * l.plots as f32;
            ended += l.plots;
        }
        !theirs
    });
    world.leases = leases;
    // And the great give up what they hold past what keeps their house, to families who have none.
    let mut takers: Vec<SimId> = members.iter().copied().filter(|&id| farm::ready(world, id) && landless(world, id)).collect();
    let mut given = 0;
    for &lord in &members {
        if ours(world, lord) || farm::household(world, lord).is_none() {
            continue;
        }
        let mut over = surplus(world, lord);
        while over > 0 {
            let Some((owner, field, free)) = family(world, lord).find_map(|p| {
                let free = tenants::free_plots(world, p);
                world.sim(p).fields.iter().position(|f| free > 0 && f.sown.is_none()).map(|i| (p, i, free))
            }) else { break };
            let Some(i) = takers.iter().position(|&t| camp::within_reach(world, t, lord)) else { break };
            let taker = takers.remove(i);
            let piece = farm::carve(world, owner, field, GIVEN.min(over).min(free));
            farm::hand_over(world, taker, piece);
            over -= piece.plots;
            given += piece.plots;
            *lost.entry(owner).or_default() += PLOT_WORTH * piece.plots as f32;
            if piece.plots == 0 {
                break;
            }
        }
    }
    if forgiven == 0.0 && freed + ended + given == 0 {
        return;
    }
    for &id in poor {
        world.sim_mut(id).grievance *= 1.0 - EASED;
    }
    let mut losers = 0;
    for (id, loss) in lost {
        if loss <= 0.0 || ours(world, id) || !world.sim(id).alive {
            continue;
        }
        let sore = (LOST * loss / writing::need_of_all(world, id).max(0.1)).min(1.0);
        world.sim_mut(id).grievance += sore;
        violence::resent(world, id, chief, sore, Cause::Dispossessed);
        losers += 1;
    }
    world.sim_mut(chief).prestige += PRESTIGE;
    let t = &mut world.stats.latifundia;
    t.reforms.push(Reform { ruler: chief, month: world.month, after: After::Rules, done: false });
    t.forgiven += forgiven as f64;
    (t.freed, t.leases_ended, t.given, t.losers) = (t.freed + freed, t.leases_ended + ended, t.given + given, t.losers + losers);
    let tribe = world.tribe.id;
    let text = format!(
        "{} struck off what {} of the {} owed, {forgiven:.0} months of food in all, and gave {} plots of the great to those who worked them or had none",
        person(chief), poor.len(), people(tribe), ended + given
    );
    world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
}

// ---- What became of them ----

/// The first thing that became of someone left without land, if anything has.
fn fate(world: &World, id: SimId) -> Option<usize> {
    let s = world.sim(id);
    if !s.alive {
        Some(DIED)
    } else if s.bond.is_some() {
        Some(BOUND)
    } else if world.tribes.iter().any(|t| t.id == s.tribe && t.outcast.is_some()) {
        Some(OUTLAWED)
    } else if !landless(world, id) {
        let rents = family(world, id).any(|p| world.leases.iter().any(|l| l.tenant == p));
        Some(if rents { TENANT } else { OWN })
    } else if family(world, id).any(|p| world.servants.staff.contains_key(&p)) {
        Some(SERVES)
    } else {
        None
    }
}

/// Once a month: what has become of families left without land, and of rulers who gave land away.
pub(crate) fn upkeep(world: &mut World) {
    if !on(world) {
        return;
    }
    let displaced = std::mem::take(&mut world.displaced);
    let mut left = std::collections::BTreeMap::new();
    for (id, since) in displaced {
        match fate(world, id) {
            Some(f) => world.stats.latifundia.fates[f] += 1,
            None if world.month < since + 12 * FOLLOWED => {
                left.insert(id, since);
            }
            None => {}
        }
    }
    world.displaced = left;
    let mut reforms = std::mem::take(&mut world.stats.latifundia.reforms);
    for r in reforms.iter_mut().filter(|r| !r.done) {
        let s = world.sim(r.ruler);
        let rules = world.tribes.iter().any(|t| t.chief == Some(r.ruler));
        r.after = if !s.alive {
            if matches!(s.death, Some(DeathCause::Murder | DeathCause::Violence | DeathCause::Challenge)) { After::Killed } else { After::Died }
        } else if rules {
            After::Rules
        } else {
            After::Lost
        };
        r.done = r.after != After::Rules || world.month >= r.month + 12 * FOLLOWED;
    }
    world.stats.latifundia.reforms = reforms;
}

/// Free grown men of farming peoples, and those of them with land of their own.
pub(crate) fn free_farmers(world: &World) -> (u32, u32) {
    let mut n = (0, 0);
    for t in world.tribes.iter().filter(|t| t.outcast.is_none()) {
        if !t.members.iter().any(|&m| !world.sim(m).fields.is_empty()) {
            continue;
        }
        for &m in &t.members {
            let s = world.sim(m);
            if s.alive && s.is_adult() && !s.is_female() && s.bond.is_none() {
                n.0 += 1;
                n.1 += (tenants::free_plots(world, m) > 0) as u32;
            }
        }
    }
    n
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.latifundia;
    let f = &t.fates;
    let towns = world.displaced.keys().filter(|&&id| {
        let s = world.sim(id);
        s.alive && s.camp != camp::NO_CAMP && urban::tier(world, s.camp) == Tier::Town
    }).count();
    let count = |a: After| t.reforms.iter().filter(|r| r.after == a).count();
    let (men, farmers) = free_farmers(world);
    format!(
        "Latifundia: {} plots bought were worked by the bound and {} taken back from tenants for them; {} families were left without land, \
         of whom {} had land of their own again, {} a lord's, {} were bound, {} served in a great house, {} went to outcasts or bandits and {} died, \
         and {} are without land still ({towns} in a town). {} of {} free grown men of farming peoples have land of their own. \
         Reforms: {}, which struck off {:.0} months of food owed, freed {} bound for debt, ended leases of {} plots and gave {} plots to families without land; \
         {} lost by them, and of the rulers who made them {} were killed, {} lost the seat, {} died and {} still rule",
        t.bought_in_hand, t.turned_out, t.displaced, f[OWN], f[TENANT], f[BOUND], f[SERVES], f[OUTLAWED], f[DIED], world.displaced.len(), farmers, men,
        t.reforms.len(), t.forgiven, t.freed, t.leases_ended, t.given, t.losers, count(After::Killed), count(After::Lost), count(After::Died), count(After::Rules)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nobility;
    use crate::world::Config;

    /// A farming people before sowing, all of whose land is held by title, with a lord who has
    /// food to spare, a farmer who has a plot to sell, and ten without land.
    fn world() -> (World, SimId, SimId) {
        let cfg = Config { latifundia: true, house_estates: true, tenants: true, hierarchy: true, writing: true, bondage: true, farming: true, farming_tribes: 1, founding_tribes: 1, ..Config::bare() };
        let mut w = World::new(cfg, 3);
        w.activate(0);
        while !farm::before_sowing(&w) {
            w.month += 1;
        }
        let m: Vec<SimId> = w.tribe.members.iter().copied().filter(|&i| w.sim(i).is_adult() && !w.sim(i).is_female() && !w.sim(i).fields.is_empty()).collect();
        for &id in &w.tribe.members.clone() {
            let s = w.sim_mut(id);
            (s.store, s.grain, s.coin, s.debt, s.starvation) = (0.0, 5.0, 0.0, 0.0, 0.0);
            for f in &mut s.fields {
                (f.titled, f.sown) = (true, None);
            }
        }
        let (lord, farmer) = (m[0], m[1]);
        // Some have no land at all.
        let all = w.tribe.members.clone();
        for &id in all.iter().rev().filter(|&&i| i != lord && i != farmer).take(10) {
            w.sim_mut(id).fields.clear();
        }
        nobility::found(&mut w, lord);
        w.sim_mut(lord).store = 5000.0;
        (w, lord, farmer)
    }

    fn set(w: &mut World, id: SimId, ambition: f32, generosity: f32) {
        let s = w.sim_mut(id);
        s.traits.set(Trait::Ambition, ambition);
        s.traits.set(Trait::Generosity, generosity);
    }

    /// Gives `lord` some grown people of the tribe to hold.
    fn bind(w: &mut World, lord: SimId, n: usize) -> Vec<SimId> {
        let fit: Vec<SimId> = w.tribe.members.iter().copied().filter(|&i| i != lord && w.sim(i).is_adult() && w.sim(i).fields.is_empty() && w.sim(i).partner.is_none() && !farm::same_household(w, i, lord)).take(n).collect();
        for &id in &fit {
            assert!(bondage::bind(w, id, lord, Kind::Slave, 0.0));
        }
        fit
    }

    #[test]
    fn a_grasping_lord_with_slaves_wants_all_the_land_they_can_tend() {
        let (mut w, lord, _) = world();
        set(&mut w, lord, 90.0, 10.0);
        let piece = w.sim(lord).fields[0];
        let before = farm::short_of(&mut w, lord, &piece);
        let slaves = bind(&mut w, lord, 3);
        assert_eq!(slaves.len(), 3);
        assert_eq!(bondage::workers(&w, lord), slaves);
        assert!(for_market(&w, lord, &slaves));
        let grasping = farm::short_of(&mut w, lord, &piece);
        set(&mut w, lord, 10.0, 90.0);
        let generous = farm::short_of(&mut w, lord, &piece);
        assert!(grasping > generous && generous >= before, "{grasping} {generous} {before}");
        w.cfg.latifundia = false;
        assert_eq!(farm::short_of(&mut w, lord, &piece), generous);
    }


    #[test]
    fn a_lord_reckons_the_plots_they_want_from_their_own_camp() {
        let (mut w, lord, _) = world();
        set(&mut w, lord, 90.0, 10.0);
        bind(&mut w, lord, 3);
        (w.cfg.camps, w.cfg.lords_camp) = (true, true);
        let home = w.sim(lord).fields[0].cell;
        let all = w.tribe.members.clone();
        for id in all {
            w.sim_mut(id).camp = home;
        }
        w.tribe.camp = home;
        let at_home = tends(&mut w, lord);
        assert!(at_home.is_some());
        // Whatever camp the last reckoning left behind, and it is put back.
        let elsewhere = (0..w.land.tier.len()).max_by_key(|&c| w.land.distance(c, home)).unwrap();
        w.tribe.camp = elsewhere;
        assert_eq!(tends(&mut w, lord), at_home);
        assert_eq!(w.tribe.camp, elsewhere);
    }

    #[test]
    fn the_months_dead_are_not_turned_off_the_land() {
        for living in [false, true] {
            let (mut w, lord, farmer) = world();
            set(&mut w, lord, 90.0, 10.0);
            bind(&mut w, lord, 4);
            w.cfg.living_tenants = living;
            let field = w.sim(farmer).fields[0];
            w.leases.push(crate::tenants::Lease { lord, tenant: farmer, plots: field.plots });
            w.sim_mut(farmer).alive = false;
            let before = w.sim(farmer).fields.iter().map(|f| f.plots).sum::<u32>();
            turn_out(&mut w);
            let after = w.sim(farmer).fields.iter().map(|f| f.plots).sum::<u32>();
            assert_eq!(after == before, living, "{before} {after}");
        }
    }
    #[test]
    fn whoever_sells_to_them_goes_and_is_followed() {
        let (mut w, lord, _) = world();
        set(&mut w, lord, 90.0, 10.0);
        bind(&mut w, lord, 4);
        crate::demesne::market(&mut w);
        let t = &w.stats.latifundia;
        assert!(t.bought_in_hand > 0, "{t:?}");
        assert!(w.stats.demesne.bought >= t.bought_in_hand);
        assert!(w.leases.iter().all(|l| l.lord != lord) || w.stats.demesne.bought > t.bought_in_hand);
        for &id in w.displaced.keys() {
            assert!(landless(&w, id));
        }
        assert_eq!(t.displaced as usize, w.displaced.len());
    }

    #[test]
    fn tenants_are_turned_off_for_the_bound_and_hold_it_against_the_lord() {
        let (mut w, lord, farmer) = world();
        w.cfg.crime = true;
        let plots: u32 = w.sim(farmer).fields.iter().map(|f| f.plots).sum();
        tenants::let_to(&mut w, lord, farmer, plots);
        set(&mut w, lord, 10.0, 90.0);
        bind(&mut w, lord, 4);
        turn_out(&mut w);
        assert_eq!(w.stats.latifundia.turned_out, 0, "the generous leave them be");
        set(&mut w, lord, 90.0, 10.0);
        let had = held(&w, lord);
        turn_out(&mut w);
        let out = w.stats.latifundia.turned_out;
        assert!(out > 0 && out <= MOST_TURNED_OUT && held(&w, lord) == had + out, "{out}");
        assert_eq!(tenants::rented(&w, lord), plots - out);
        assert!(w.sim(farmer).grudges.iter().any(|g| g.against == lord && g.cause == Cause::Dispossessed));
    }

    #[test]
    fn the_poor_vote_for_one_who_gives_and_the_great_for_their_own() {
        let (mut w, lord, farmer) = world();
        let landless = *w.tribe.members.iter().find(|&&i| w.sim(i).is_adult() && landless(&w, i) && w.sim(i).bond.is_none()).unwrap();
        set(&mut w, farmer, 50.0, 80.0);
        tenants::let_to(&mut w, lord, farmer, 1);
        assert!(landed(&w, lord) && !landed(&w, farmer) && poor(&w, landless));
        assert!(appeal(&w, landless, farmer) > 0.0 && appeal(&w, landless, lord) < 0.0);
        assert!(appeal(&w, lord, farmer) < 0.0);
        assert!(side(&w, landless, lord, farmer) > 0.0 && side(&w, lord, lord, farmer) < 0.0);
    }

    #[test]
    fn a_new_ruler_who_gives_strikes_off_debts_and_hands_out_land() {
        let (mut w, lord, farmer) = world();
        w.cfg.crime = true;
        let ruler = *w.tribe.members.iter().find(|&&i| w.sim(i).is_adult() && !w.sim(i).is_female() && landless(&w, i) && !farm::same_household(&w, i, lord)).unwrap();
        set(&mut w, ruler, 50.0, 100.0);
        crate::politics::install_chief(&mut w, ruler);
        w.tribe.chief_since = w.month;
        let plots: u32 = w.sim(farmer).fields.iter().map(|f| f.plots).sum();
        tenants::let_to(&mut w, lord, farmer, plots);
        // The lord holds far more than keeps the house.
        let extra = farm::Field { plots: 40, ..w.sim(lord).fields[0] };
        farm::hand_over(&mut w, lord, extra);
        let poor: Vec<SimId> = w.tribe.members.iter().copied().filter(|&i| i != ruler && poor(&w, i)).collect();
        assert!(poor.len() >= LEAST);
        w.sim_mut(poor[0]).debt = 5.0;
        let debtor = poor[1];
        (w.sim_mut(debtor).grain, w.sim_mut(debtor).store) = (0.0, 0.0);
        assert!(bondage::bind(&mut w, debtor, lord, Kind::Debt, 20.0));
        reform(&mut w, ruler, &poor);
        let t = &w.stats.latifundia;
        assert_eq!((t.reforms.len(), t.leases_ended, t.freed), (1, plots, 1));
        assert!(w.sim(debtor).bond.is_none());
        assert!(t.given > 0 && t.forgiven >= 5.0 && w.sim(poor[0]).debt == 0.0);
        assert!(w.leases.is_empty() && !landless(&w, farmer));
        assert!(w.sim(lord).grudges.iter().any(|g| g.against == ruler && g.cause == Cause::Dispossessed));
        assert!(held(&w, lord) >= keep(&w, lord));
        // Nobody does it twice.
        let before = w.latifundia_rng.get_word_pos();
        month(&mut w);
        assert_eq!(w.latifundia_rng.get_word_pos(), before);
    }

    #[test]
    fn what_became_of_them_is_counted_once() {
        let (mut w, lord, farmer) = world();
        w.activate(0);
        let fields = std::mem::take(&mut w.sim_mut(farmer).fields);
        w.displaced.insert(farmer, w.month);
        upkeep(&mut w);
        assert_eq!((w.displaced.len(), w.stats.latifundia.fates), (1, [0; FATES]));
        w.sim_mut(farmer).fields = fields;
        tenants::let_to(&mut w, lord, farmer, 1);
        upkeep(&mut w);
        assert!(w.displaced.is_empty());
        assert_eq!(w.stats.latifundia.fates[TENANT], 1);
        assert!(line(&w).contains("1 a lord's"));
    }

    #[test]
    fn the_rulers_tenant_cannot_give_away_the_rulers_land() {
        let (mut w, ruler, tenant) = world();
        let field = farm::Field { plots: 40, ..w.sim(tenant).fields[0] };
        farm::hand_over(&mut w, tenant, field);
        let plots = tenants::free_plots(&w, tenant);
        tenants::let_to(&mut w, ruler, tenant, plots);
        assert!(!landed(&w, tenant));
        reform(&mut w, ruler, &[]);
        assert_eq!(tenants::rented(&w, ruler), plots);
        assert_eq!(held(&w, tenant), plots);
        assert!(w.stats.latifundia.reforms.is_empty());
    }

    #[test]
    fn one_family_is_followed_once_when_the_last_field_goes() {
        let (mut w, _, farmer) = world();
        let wife = w.sim(farmer).partner.unwrap_or_else(|| *w.tribe.members.iter().find(|&&id| w.sim(id).is_female() && w.sim(id).partner.is_none()).unwrap());
        marriage::marry(&mut w, farmer, wife);
        w.sim_mut(wife).fields.clear();
        gone(&mut w, wife);
        assert!(w.displaced.is_empty());
        w.sim_mut(farmer).fields.clear();
        gone(&mut w, wife);
        gone(&mut w, farmer);
        assert_eq!(w.stats.latifundia.displaced, 1);
        assert!(w.displaced.contains_key(&farmer));
    }

    #[test]
    fn debts_struck_off_match_the_books() {
        let (mut w, lender, debtor) = world();
        let ruler = *w.tribe.members.iter().find(|&&i| i != lender && i != debtor).unwrap();
        w.food_loans.entry(debtor).or_default().insert(lender, 3.0);
        w.tabs.push(crate::tabs::Tab { debtor, keeper: lender, owed: 2.0, since: 0, word: None });
        for house in [None, Some(0)] {
            w.credit.notes.push(interest::Note { debtor, lender, house, lent: 4.0, owed: 4.0, rate: 0.0, since: 0 });
        }
        assert_eq!(owes(&w, debtor), 9.0);
        reform(&mut w, ruler, &[debtor]);
        assert_eq!(w.stats.latifundia.forgiven, 9.0);
        assert_eq!(owes(&w, debtor), 0.0);
        assert_eq!(w.credit.notes.len(), 1);
        assert_eq!(w.credit.notes[0].house, Some(0));
    }

    #[test]
    fn switched_off_it_does_nothing() {
        let (mut w, lord, farmer) = world();
        w.cfg.latifundia = false;
        set(&mut w, lord, 90.0, 10.0);
        let slaves = bind(&mut w, lord, 3);
        tenants::let_to(&mut w, lord, farmer, 1);
        assert!(!for_market(&w, lord, &slaves) && short(&mut w, lord) == 0 && most(&mut w, lord, 4) == 4 && tends(&mut w, lord).is_none());
        turn_out(&mut w);
        month(&mut w);
        assert_eq!(w.stats.latifundia, Tally::default());
        assert_eq!(w.latifundia_rng.get_word_pos(), 0);
    }
}
