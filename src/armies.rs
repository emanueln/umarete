//! Standing armies: soldiers a ruler pays all year round, war or no war.
//!
//! A people goes to war with whoever turns out, and most who turn out are farmers
//! (see `levies`). Every time they go there is less to eat at home. A ruler whose
//! people write and keep rolls of names can do it another way: **keep an army**,
//! people who do nothing else and are paid for it every month by whoever holds the seat.
//! Nobody has to. A ruler weighs a year's pay against what they fear from their
//! neighbours, what a call to arms costs their farmers and how much they want to make
//! war themselves, and a grasping one grudges the pay more than most. One who can't
//! go on paying lets soldiers go.
//!
//! **Who serves.** Young people whom custom lets fight, the strongest first, and of
//! those the ones without fields of their own or with ambition, or hungry; a farmer
//! seldom gives up a field for it. They find no food of their own while they serve:
//! what they are paid, in coin where they would rather have it, goes to their household. They drill all year, always turn out
//! and stand by the ruler in their camp in peacetime (see `guards`). They are let go
//! when they get old, and the ruler calls fewer farmers to a war of their own making
//! for each soldier they have.
//!
//! **Officers.** For every few soldiers one is made a captain, and one of the captains
//! commands. Those who have fought most, longest and best, and want it, rise. They are
//! paid more and come to be looked up to (rank) as long as they hold the post.
//!
//! **When the pay stops.** After a few months without pay, soldiers start to go home,
//! the least loyal first. Then the army may rise: under an ambitious commander strong
//! enough, it takes the seat; otherwise it robs the town it was kept to guard and
//! scatters, or just goes home.
//!
//! Rolls are on `World::armies_rng`. `--no-standing-armies` turns it off.

use crate::crime;
use crate::culture;
use crate::genes::Trait;
use crate::hosts;
use crate::intertribal;
use crate::outcasts;
use crate::politics;
use crate::sieges;
use crate::sim::{DeathCause, SimId, ages};
use crate::skills;
use crate::specialists::{self, Role};
use crate::statecraft::Regime;
use crate::tech::{Artifact, Tech, knows};
use crate::violence::{self, Cause};
use crate::warbands;
use crate::world::{ChronicleKind, Tribe, World, people, person};
use crate::worth;
use rand::Rng;

/// Fewest a ruler keeps as an army, adults a people needs for one, and adults it has for
/// each soldier at most.
const FEWEST: usize = 6;
const PEOPLE: usize = 40;
const ADULTS_EACH: usize = 8;
/// Records a people has to keep to know who is owed what.
const ROLLS: f32 = 0.5;
/// Months of pay for the whole army a ruler wants in hand, and the pay of one soldier they
/// reckon with when they count, in months of food.
const IN_HAND: f32 = 12.0;
const RECKONED: f32 = 1.4;
/// Monthly chance a ruler who could raises one, when they fear the worst, call out
/// nothing but farmers and want war as much as can be; and what thrift takes off.
const RAISES: f64 = 0.02;
const THRIFT: f32 = 0.5;
/// Soldiers taken on in a month at most, and chance someone asked takes the pay: a
/// farmer much less.
const MUSTERED: usize = 3;
const ENLISTS: f32 = 0.5;
const FARMER: f32 = 0.2;
/// Soldiers for each captain, and what a captain and the commander are paid, in soldiers' pay.
const SQUAD: usize = 8;
const CAPTAIN_PAY: f32 = 2.0;
const COMMANDER_PAY: f32 = 3.0;
/// Rank a captain and a commander come to while they hold the post, and the share of the
/// way they go each month.
const CAPTAIN_RANK: f32 = 0.3;
const COMMANDER_RANK: f32 = 0.5;
const RISES: f32 = 1.0 / 60.0;
/// Farmers a soldier spares from a call to arms, and the share of the usual call a ruler with
/// an army makes at the least.
const SPARES: f32 = 3.0;
const FLOOR: f32 = 0.3;
/// Monthly chance as greedy a ruler as can be keeps the pay.
const WITHHELD: f32 = 0.05;
/// Months without pay from which soldiers leave, the monthly chance that one who is not loyal
/// at all goes home, and that the army rises.
const PATIENT: u32 = 3;
const DESERTS: f64 = 0.3;
const RISES_UP: f64 = 0.25;
/// How ambitious a commander has to be to want the seat, and how strong the army has to be to
/// take it, and to rob the town, next to everybody else.
const WANTS_IT: f32 = 50.0;
const TAKES_IT: f32 = 0.4;
const ROBS_IT: f32 = 0.2;
/// Share of the others who are there to stop them, and chance that the ruler dies of it.
const AWAKE: f64 = 0.4;
const DIES: f64 = 0.5;

/// Where a soldier stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Post {
    Soldier,
    Captain,
    Commander,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Soldier {
    pub id: SimId,
    pub since: u32,
    pub post: Post,
}

/// The army that serves a people.
#[derive(Clone, Debug, PartialEq)]
pub struct Army {
    /// Whom it serves, by tribe id.
    pub serves: u32,
    pub since: u32,
    /// Sorted by id.
    pub soldiers: Vec<Soldier>,
    /// Months in a row it wasn't paid.
    pub unpaid: u32,
}

impl Army {
    fn of(&self, id: SimId) -> Option<&Soldier> {
        self.soldiers.binary_search_by_key(&id, |s| s.id).ok().map(|i| &self.soldiers[i])
    }

    fn commander(&self) -> Option<SimId> {
        self.soldiers.iter().find(|s| s.post == Post::Commander).map(|s| s.id)
    }

    fn ids(&self) -> Vec<SimId> {
        self.soldiers.iter().map(|s| s.id).collect()
    }
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Armies raised, soldiers taken on, and those of them who had fields.
    pub raised: u32,
    pub enlisted: u32,
    pub farmers: u32,
    /// Captains and commanders made.
    pub captains: u32,
    pub commanders: u32,
    /// Months of service, food's worth paid, and months the army went unpaid.
    pub months: u32,
    pub pay: f64,
    pub unpaid: u32,
    /// Soldiers who got too old, were let go because the pay ran short, and who went home unpaid.
    pub retired: u32,
    pub let_go: u32,
    pub deserted: u32,
    /// Weapons a ruler handed out to soldiers who had none.
    pub armed: u32,
    /// Farmers spared from a call to arms by the army.
    pub spared: f64,
    /// How armies ended: paid off, a commander took the seat or failed to, the town robbed, gone home.
    pub disbanded: u32,
    pub seized: u32,
    pub failed: u32,
    pub robbed: u32,
    pub left: u32,
    /// Most soldiers in one army at once.
    pub largest: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.standing_armies && world.cfg.specialists && world.cfg.statecraft && world.cfg.advanced_tech
}

/// The army that serves a people, by its place in `World::armies`.
fn serving(world: &World, tribe: u32) -> Option<usize> {
    world.armies.iter().position(|a| a.serves == tribe)
}

/// Whether someone is in a ruler's pay as a soldier, in the ruler's own camp, and paid: they
/// stand by the ruler as fighters they keep do (see `guards`).
pub(crate) fn on_guard(world: &World, id: SimId, ruler: SimId) -> bool {
    if world.armies.is_empty() {
        return false;
    }
    let tribe = world.sim(ruler).tribe;
    world.armies.iter().any(|a| a.serves == tribe && a.unpaid == 0 && a.of(id).is_some())
}

/// Whether someone is a soldier of a standing army of `tribe`.
pub(crate) fn soldier(world: &World, tribe: u32, id: SimId) -> bool {
    world.armies.iter().any(|a| a.serves == tribe && a.of(id).is_some())
}

/// Whether someone is a captain or the commander of a standing army of `tribe`.
pub(crate) fn officer(world: &World, tribe: u32, id: SimId) -> bool {
    world.armies.iter().any(|a| a.serves == tribe && a.of(id).is_some_and(|s| s.post != Post::Soldier))
}

/// Who commands the standing army of `tribe`, if it has one.
pub(crate) fn commander_of(world: &World, tribe: u32) -> Option<SimId> {
    world.armies.iter().find(|a| a.serves == tribe).and_then(Army::commander)
}

/// Share of the usual call to arms that a ruler of `tribe` makes for a war of their own: fewer
/// farmers for each soldier they have.
pub(crate) fn call(world: &World, tribe: &Tribe) -> f64 {
    let Some(a) = serving(world, tribe.id) else { return 1.0 };
    let adults = tribe.members.iter().filter(|&&m| world.sim(m).alive && world.sim(m).is_adult()).count().max(1);
    let soldiers = world.armies[a].soldiers.len();
    (1.0 - SPARES * soldiers as f32 / adults.saturating_sub(soldiers).max(1) as f32).clamp(FLOOR, 1.0) as f64
}

/// The share of the active tribe's `adults` that turn out for a war of their own, `turnout`
/// without an army: fewer for each soldier its ruler has. Counts the farmers spared.
pub(crate) fn call_up(world: &mut World, turnout: f64, adults: &[SimId], party: &[SimId]) -> f64 {
    if world.armies.is_empty() || world.cfg.rulers_army && party.first() != world.tribe.chief.as_ref() {
        return turnout;
    }
    let call = call(world, &world.tribe);
    if call < 1.0 {
        // Only farmers still waiting to be called can be spared the march.
        let division = world.tribe.customs[culture::DIVISION];
        let farmers: f64 = adults.iter().filter_map(|&id| {
            let s = world.sim(id);
            (!s.fields.is_empty() && specialists::goes_to_war(s) && !specialists::is_fighter(s) && !party.contains(&id))
                .then(|| culture::fights(s, division) as f64)
        }).sum();
        world.stats.armies.spared += farmers * turnout * (1.0 - call);
    }
    turnout * call
}

/// Whether a people knows what it takes to keep an army: rolls of names, kept up to date.
fn knows_how(world: &World, tribe: &Tribe) -> bool {
    tribe.records >= ROLLS && knows(hosts::lore(world, tribe), Tech::Writing)
}

/// The ruler who could keep an army for tribe `t`.
fn ruler(world: &World, t: usize) -> Option<SimId> {
    let tribe = &world.tribes[t];
    let able = tribe.outcast.is_none() && tribe.chiefdom && tribe.state.regime != Regime::Chiefs;
    tribe.chief.filter(|&c| able && world.sim(c).alive)
}

fn adults(world: &World, t: usize) -> usize {
    world.tribes[t].members.iter().filter(|&&m| world.sim(m).alive && world.sim(m).is_adult()).count()
}

/// How many soldiers a ruler can keep paying, with what they have in hand.
fn affords(world: &World, t: usize, ruler: SimId) -> usize {
    let means = crime::wealth(world, ruler).max(0.0);
    let adults = adults(world, t);
    // A people big enough for an army can keep the fewest one needs.
    let most = if world.cfg.army_floor && adults >= PEOPLE { (adults / ADULTS_EACH).max(FEWEST) } else { adults / ADULTS_EACH };
    ((means / (IN_HAND * RECKONED)) as usize).min(most)
}

/// How much a people has to fear from those around it: its worst neighbour, or a host at its walls.
fn threat(world: &World, t: usize) -> f32 {
    let id = world.tribes[t].id;
    let shut_in = if sieges::busy(world, id) { 1.0 } else { 0.0 };
    let foes = intertribal::neighbours_of(world, t).into_iter().map(|b| -world.relation(id, world.tribes[b].id)).fold(0.0f32, f32::max);
    foes.clamp(0.0, 1.0).max(shut_in)
}

/// Share of a people's adults who have fields, and would be missed at home if called up.
fn farmers(world: &World, t: usize) -> f32 {
    let (mut all, mut farm) = (0usize, 0usize);
    for s in world.tribes[t].members.iter().map(|&m| world.sim(m)).filter(|s| s.alive && s.is_adult()) {
        all += 1;
        farm += !s.fields.is_empty() as usize;
    }
    farm as f32 / all.max(1) as f32
}

/// A month of every army, and of rulers who think of raising one. All tribes must be in their places.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    for army in std::mem::take(&mut world.armies) {
        if let Some(army) = serve(world, army) {
            world.armies.push(army);
        }
    }
    for t in 0..world.tribes.len() {
        consider(world, t);
    }
}

// ---- Raising one ----

fn consider(world: &mut World, t: usize) {
    let Ok(ruler) = ready(world, t) else { return };
    if crate::living::is(world, ruler) { return; }
    let s = world.sim(ruler);
    let (ambition, thrift) = (s.t(Trait::Ambition) / 100.0, crime::greed(s) / crime::GREED);
    let wants = ((threat(world, t) + farmers(world, t) + ambition) / 3.0) * (1.0 - THRIFT * thrift);
    if !world.armies_rng.gen_bool((RAISES * wants as f64).clamp(0.0, 1.0)) {
        return;
    }
    muster(world, t, ruler);
}

pub(crate) fn ready(world: &World, t: usize) -> Result<SimId, &'static str> {
    let chief = ruler(world, t).ok_or("your people need a state to keep an army")?;
    if serving(world, world.tribes[t].id).is_some() { return Err("you already have an army"); }
    if adults(world, t) < PEOPLE { return Err("you need forty adults"); }
    if !knows_how(world, &world.tribes[t]) { return Err("you need writing and rolls of names"); }
    if affords(world, t, chief) < FEWEST { return Err("you need enough adults and a year's pay for six soldiers"); }
    Ok(chief)
}

pub(crate) fn paid(world: &World, t: usize) -> Result<usize, &'static str> {
    let i = serving(world, world.tribes[t].id).ok_or("you have no army")?;
    if world.armies[i].unpaid > 0 { return Err("the soldiers are still owed their pay"); }
    Ok(i)
}

pub(crate) fn disband(world: &mut World, t: usize) {
    let i = paid(world, t).unwrap();
    let army = world.armies.remove(i);
    end(world, &army, "The {} paid off the last of their army");
    world.stats.armies.disbanded += 1;
}

pub(crate) fn muster(world: &mut World, t: usize, ruler: SimId) -> bool {
    let mut army = Army { serves: world.tribes[t].id, since: world.month, soldiers: Vec::new(), unpaid: 0 };
    recruit(world, t, ruler, &mut army, FEWEST);
    if army.soldiers.len() < FEWEST {
        return false;
    }
    world.stats.armies.raised += 1;
    let first = if world.stats.armies.raised == 1 { ", the first army anyone kept in peace as in war" } else { "" };
    let text = format!("{} of the {} took {} into their pay as soldiers, to serve all year round{first}", person(ruler), people(army.serves), army.soldiers.len());
    world.chronicle(ChronicleKind::War, 2, army.serves, text);
    promote(world, &mut army);
    world.armies.push(army);
    true
}

/// Someone a ruler could take on as a soldier.
fn could_serve(world: &World, t: usize, id: SimId, division: f32) -> bool {
    let s = world.sim(id);
    let tribe = &world.tribes[t];
    // Nobody leaves small children without anyone to find them food.
    let alone = s.partner.is_none_or(|p| !world.sim(p).alive);
    let needed = alone && s.children.iter().map(|&c| world.sim(c)).any(|c| c.alive && c.is_born() && !c.is_adult());
    !crate::living::is(world, id)
        && s.alive
        && s.is_adult()
        && s.age <= ages::PEAK_END
        && !s.sits_out
        && s.role.is_none()
        && s.retainer_of.is_none()
        && s.bond.is_none()
        && !s.is_bound(world.month)
        && tribe.chief != Some(id)
        && warbands::led_by(world, id).is_none()
        && crate::bosses::gang_of(world, id).is_none()
        && !crate::kidnap::held(world, id)
        && !needed
        && culture::fights(s, division) > 0.0
}

/// The ruler asks the strongest who could serve, until `wanted` more have taken the pay.
fn recruit(world: &mut World, t: usize, ruler: SimId, army: &mut Army, wanted: usize) {
    let division = world.tribes[t].customs[culture::DIVISION];
    let mut asked: Vec<(f32, SimId)> = world.tribes[t]
        .members
        .iter()
        .copied()
        .filter(|&m| m != ruler && could_serve(world, t, m, division))
        .map(|m| (crate::social::fighting_power(world, world.sim(m), division), m))
        .collect();
    asked.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut volunteers = Vec::new();
    for (_, id) in asked {
        if volunteers.len() >= wanted {
            break;
        }
        let s = world.sim(id);
        let farms = !s.fields.is_empty();
        let pull = (if farms { FARMER } else { 1.0 }) * (0.5 + 0.5 * s.t(Trait::Ambition) / 100.0) * (1.0 + 0.5 * s.starvation.clamp(0.0, 1.0));
        if !world.armies_rng.gen_bool((ENLISTS * pull).clamp(0.0, 1.0) as f64) {
            continue;
        }
        volunteers.push((id, farms));
    }
    // Until enough agree to form an army, nobody leaves their work.
    if army.soldiers.is_empty() && volunteers.len() < FEWEST {
        return;
    }
    for (id, farms) in volunteers {
        let s = world.sim_mut(id);
        (s.role, s.service, s.retainer_of, s.jobs) = (Some(Role::Fighter), 1.0, None, 0);
        (s.farming, s.herding, s.mining, s.crafted) = (0.0, 0.0, 0.0, 0.0);
        let at = army.soldiers.partition_point(|x| x.id < id);
        army.soldiers.insert(at, Soldier { id, since: world.month, post: Post::Soldier });
        world.stats.armies.enlisted += 1;
        world.stats.armies.farmers += farms as u32;
    }
}

// ---- Service ----

/// Whether a soldier can go on serving: alive, among those they serve, not too old, and nothing else.
fn still_serves(world: &World, t: usize, members: &std::collections::BTreeSet<SimId>, id: SimId) -> bool {
    let s = world.sim(id);
    s.alive && !s.is_bound(world.month) && !crate::kidnap::held(world, id) && members.contains(&id) && s.role == Some(Role::Fighter) && s.retainer_of.is_none() && s.bond.is_none() && world.tribes[t].chief != Some(id) && warbands::led_by(world, id).is_none()
}

/// Someone leaves the army and goes back to finding their own food.
fn discharge(world: &mut World, id: SimId) {
    let s = world.sim(id);
    if s.role == Some(Role::Fighter) && s.retainer_of.is_none() {
        specialists::release(world, id);
    }
}

/// The ruler may give someone who served for years land to go home to (see `agrarian`).
fn rewarded(world: &mut World, tribe: u32, s: &Soldier) {
    if let Some(t) = world.tribe_index(tribe) {
        crate::agrarian::discharged(world, t, s.id, world.month.saturating_sub(s.since));
    }
}

fn wage(world: &World, s: &Soldier) -> f32 {
    let times = match s.post {
        Post::Soldier => 1.0,
        Post::Captain => CAPTAIN_PAY,
        Post::Commander => COMMANDER_PAY,
    };
    specialists::wage(world, s.id) * times
}

fn serve(world: &mut World, mut army: Army) -> Option<Army> {
    let Some(t) = world.tribe_index(army.serves).filter(|&t| world.tribes[t].outcast.is_none()) else {
        for s in &army.soldiers {
            discharge(world, s.id);
        }
        return None;
    };
    let members: std::collections::BTreeSet<SimId> = world.tribes[t].members.iter().copied().collect();
    let mut kept = Vec::with_capacity(army.soldiers.len());
    for s in std::mem::take(&mut army.soldiers) {
        if !still_serves(world, t, &members, s.id) {
            discharge(world, s.id);
        } else if world.sim(s.id).age >= ages::SENESCENCE {
            discharge(world, s.id);
            rewarded(world, army.serves, &s);
            world.stats.armies.retired += 1;
        } else {
            kept.push(s);
        }
    }
    army.soldiers = kept;
    let ruler = ruler(world, t);
    if army.soldiers.len() < 2 {
        end(world, &army, "The last soldiers of the {} went home");
        world.stats.armies.disbanded += 1;
        return None;
    }
    world.stats.armies.months += 1;
    world.stats.armies.largest = world.stats.armies.largest.max(army.soldiers.len() as u32);
    pay(world, &mut army, ruler);
    if army.unpaid >= PATIENT {
        desert(world, &mut army, ruler);
        if army.soldiers.len() < 2 || world.armies_rng.gen_bool(RISES_UP) {
            mutiny(world, t, &army, ruler);
            return None;
        }
        return Some(army);
    }
    // Those who weren't paid this month wait for it; nobody is let go owing them.
    let Some(ruler) = ruler.filter(|_| army.unpaid == 0) else { return Some(army) };
    // Fewer if the pay runs short, more if there is plenty.
    let wanted = affords(world, t, ruler);
    if army.soldiers.len() > wanted {
        let least = army.soldiers.iter().enumerate().filter(|(_, s)| s.post == Post::Soldier).min_by(|a, b| merit(world, a.1).total_cmp(&merit(world, b.1)).then(b.1.id.cmp(&a.1.id)));
        if let Some((i, _)) = least {
            let s = army.soldiers.remove(i);
            discharge(world, s.id);
            rewarded(world, army.serves, &s);
            world.stats.armies.let_go += 1;
        }
        if army.soldiers.len() < FEWEST && wanted < FEWEST {
            end(world, &army, "The {} paid off the last of their army");
            world.stats.armies.disbanded += 1;
            return None;
        }
    } else if army.soldiers.len() < wanted && (!crate::living::is(world, ruler) || world.living.as_ref().is_some_and(|l| l.recruit == Some(army.serves))) {
        let more = (wanted - army.soldiers.len()).min(MUSTERED);
        recruit(world, t, ruler, &mut army, more);
    }
    promote(world, &mut army);
    arm(world, &army, ruler);
    Some(army)
}

fn end(world: &mut World, army: &Army, text: &str) {
    for s in &army.soldiers {
        discharge(world, s.id);
        rewarded(world, army.serves, s);
    }
    world.chronicle(ChronicleKind::War, 1, army.serves, text.replace("{}", &people(army.serves)));
}

/// Whoever holds the seat pays every soldier, unless they can't or won't.
fn pay(world: &mut World, army: &mut Army, ruler: Option<SimId>) {
    let due: f32 = army.soldiers.iter().map(|s| wage(world, s)).sum();
    let keeps = ruler.is_some_and(|r| {
        let greed = crime::greed(world.sim(r)) / crime::GREED;
        !crate::living::is(world, r) && world.armies_rng.gen_bool((WITHHELD * greed).clamp(0.0, 1.0) as f64)
    });
    let Some(ruler) = ruler.filter(|&r| !keeps && crime::wealth(world, r) >= due) else {
        army.unpaid += 1;
        world.stats.armies.unpaid += 1;
        return;
    };
    let wages: Vec<(SimId, f32)> = army.soldiers.iter().map(|s| (s.id, wage(world, s))).collect();
    let got = wages.into_iter().fold(0.0, |all, (id, w)| all + worth::earns(world, ruler, id, w));
    world.stats.armies.pay += got as f64;
    if got + 0.00001 * due < due {
        army.unpaid += 1;
        world.stats.armies.unpaid += 1;
    } else {
        army.unpaid = 0;
    }
}

/// Unpaid, the least loyal go home, and hold it against whoever should have paid them.
fn desert(world: &mut World, army: &mut Army, ruler: Option<SimId>) {
    let mut kept = Vec::with_capacity(army.soldiers.len());
    for s in std::mem::take(&mut army.soldiers) {
        let loyal = world.sim(s.id).t(Trait::Loyalty) / 100.0;
        if s.post != Post::Commander && !crate::living::is(world, s.id) && world.armies_rng.gen_bool(DESERTS * (1.0 - loyal as f64).clamp(0.0, 1.0)) {
            discharge(world, s.id);
            world.stats.armies.deserted += 1;
            if let Some(r) = ruler {
                violence::resent(world, s.id, r, 0.3, Cause::Unpaid);
            }
        } else {
            kept.push(s);
        }
    }
    army.soldiers = kept;
}

fn power(world: &World, who: &[SimId]) -> f32 {
    who.iter().filter(|&&id| world.sim(id).alive).map(|&id| world.sim(id).combat_power(world)).sum()
}

/// They have waited long enough.
fn mutiny(world: &mut World, t: usize, army: &Army, ruler: Option<SimId>) {
    let id = army.serves;
    let men = army.ids();
    let Some(head) = army.commander().or_else(|| men.iter().copied().max_by(|&a, &b| world.sim(a).combat_power(world).total_cmp(&world.sim(b).combat_power(world)).then(b.cmp(&a)))) else { return };
    let ours = power(world, &men);
    let theirs = (intertribal::band(world, t, intertribal::defence(world, t)) - ours).max(1.0);
    if let Some(r) = ruler {
        violence::resent(world, head, r, 0.8, Cause::Unpaid);
    }
    let wants = world.sim(head).t(Trait::Ambition) >= WANTS_IT;
    match ruler {
        Some(r) if wants && ours >= TAKES_IT * theirs => seize(world, t, army, head, &men, r),
        _ if ours >= ROBS_IT * theirs => {
            let camp = world.sim(head).camp;
            let victims: Vec<SimId> = world.tribes[t].members.iter().copied().filter(|&m| world.sim(m).alive && world.sim(m).camp == camp && men.binary_search(&m).is_err()).collect();
            let before = world.stats.loot;
            intertribal::carry_off(world, &victims, head, &men, 0.5, 3.0, None);
            let loot = world.stats.loot - before;
            world.stats.armies.robbed += 1;
            let text = format!("The army of the {}, unpaid for {} months, robbed the town it was kept to guard of {loot:.0} months of food, and scattered", people(id), army.unpaid);
            for &m in &men {
                discharge(world, m);
                let s = world.sim_mut(m);
                s.infamy += 0.1 * (1.0 - s.infamy);
            }
            world.chronicle(ChronicleKind::War, 2, id, text);
        }
        _ => {
            world.stats.armies.left += 1;
            for &m in &men {
                discharge(world, m);
            }
            world.chronicle(ChronicleKind::War, 1, id, format!("The army of the {}, unpaid for {} months, went home", people(id), army.unpaid));
        }
    }
}

/// The commander goes for the seat, with everybody in the town who is awake against them.
fn seize(world: &mut World, t: usize, army: &Army, head: SimId, men: &[SimId], ruler: SimId) {
    let id = army.serves;
    let camp = world.sim(ruler).camp;
    let mut against: Vec<SimId> = Vec::new();
    for m in world.tribes[t].members.clone() {
        let s = world.sim(m);
        let could = s.alive && s.is_adult() && s.camp == camp && men.binary_search(&m).is_err() && specialists::goes_to_war(s) && !s.is_bound(world.month);
        if could && (m == ruler || specialists::is_fighter(s) || world.armies_rng.gen_bool(AWAKE)) {
            against.push(m);
        }
    }
    let mark = world.chronicle.len();
    let fierce = world.tribes[t].customs[culture::FEROCITY];
    let won = intertribal::battle(world, men, &against, (fierce, fierce), (1.0, 1.0), (0.0, 1.0, Some(camp)), ("in a mutiny", None)) && world.sim(head).alive;
    if won && world.sim(ruler).alive && world.armies_rng.gen_bool(DIES) {
        world.kill_by(ruler, DeathCause::Challenge, Some(head), Some("in a mutiny".to_string()));
    }
    let rose = format!("The army of the {}, unpaid for {} months, rose against {} under {}", people(id), army.unpaid, person(ruler), person(head));
    for &m in men {
        discharge(world, m);
    }
    world.activate(t);
    let seated = won && politics::seat_winner(world, head);
    world.activate(t);
    if seated {
        world.stats.armies.seized += 1;
        world.chronicle_battle(mark, ChronicleKind::Leadership, 3, id, format!("{rose}, and made their commander ruler"), None);
        return;
    }
    world.stats.armies.failed += 1;
    let left: Vec<SimId> = men.iter().copied().filter(|&m| world.sim(m).alive && world.tribes[t].members.contains(&m)).collect();
    let end = if left.is_empty() { "and was cut down to the last of them" } else { "and was driven out" };
    world.chronicle_battle(mark, ChronicleKind::Leadership, 3, id, format!("{rose} {end}"), None);
    if let Some(&first) = left.iter().find(|&&m| m == head).or(left.first()) {
        let b = outcasts::new_band(world, t);
        intertribal::move_household(world, t, b, &left, first);
        let to = world.tribes[b].id;
        for &m in &left {
            world.sim_mut(m).tribe = to;
        }
        world.shift_relation(id, to, -0.5);
    }
}

// ---- Officers ----

/// What makes someone fit to lead the others: how well they fight, how often they have, how
/// long they have served, and how much they want it; and how well they lead a host, where that
/// is an art (see `generals`).
fn merit(world: &World, s: &Soldier) -> f32 {
    let x = world.sim(s.id);
    let years = world.month.saturating_sub(s.since) as f32 / 12.0;
    let merit = x.skills[skills::FIGHTING] + 0.1 * (x.battles.min(10) as f32) + 0.05 * years.min(10.0) + 0.5 * x.t(Trait::Ambition) / 100.0 + 0.2 * x.t(Trait::Loyalty) / 100.0;
    if crate::generals::on(world) { merit + crate::generals::known(world, s.id) } else { merit }
}

/// Places that fall empty are filled with the best, and those who hold one come to be looked up to.
fn promote(world: &mut World, army: &mut Army) {
    let best = |world: &World, army: &Army, of: Post| {
        army.soldiers.iter().enumerate().filter(|(_, s)| s.post == of).max_by(|a, b| merit(world, a.1).total_cmp(&merit(world, b.1)).then(b.1.id.cmp(&a.1.id))).map(|(i, _)| i)
    };
    if army.commander().is_none() && let Some(i) = best(world, army, Post::Captain).or_else(|| best(world, army, Post::Soldier)) {
        army.soldiers[i].post = Post::Commander;
        world.stats.armies.commanders += 1;
        let text = format!("{} was given command of the army of the {}", person(army.soldiers[i].id), people(army.serves));
        world.chronicle(ChronicleKind::War, 1, army.serves, text);
    }
    let wanted = army.soldiers.len() / SQUAD;
    // When a squad goes home, the most able captains keep their posts.
    let mut captains: Vec<_> = army.soldiers.iter().enumerate().filter(|(_, s)| s.post == Post::Captain).map(|(i, s)| (i, merit(world, s))).collect();
    captains.sort_by(|a, b| b.1.total_cmp(&a.1));
    for &(i, _) in captains.iter().skip(wanted) {
        army.soldiers[i].post = Post::Soldier;
    }
    while army.soldiers.iter().filter(|s| s.post == Post::Captain).count() < wanted {
        let Some(i) = best(world, army, Post::Soldier) else { break };
        army.soldiers[i].post = Post::Captain;
        world.stats.armies.captains += 1;
    }
    for s in &army.soldiers {
        let to = match s.post {
            Post::Soldier => continue,
            Post::Captain => CAPTAIN_RANK,
            Post::Commander => COMMANDER_RANK,
        };
        let x = world.sim_mut(s.id);
        if x.rank < to {
            x.rank += RISES * (to - x.rank);
        }
    }
}

// ---- Arms ----

const WEAPONS: [Artifact; 4] = [Artifact::SteelWeapon, Artifact::IronWeapon, Artifact::BronzeWeapon, Artifact::CopperWeapon];

/// A ruler with a weapon to spare hands it to a soldier who has none, the best first.
fn arm(world: &mut World, army: &Army, ruler: SimId) {
    let Some(&w) = WEAPONS.iter().find(|&&w| world.sim(ruler).goods[w as usize] > 1) else { return };
    let unarmed = |id: SimId| WEAPONS.iter().all(|&w| world.sim(id).goods[w as usize] == 0);
    let Some(to) = army.soldiers.iter().filter(|s| unarmed(s.id) && world.sim(s.id).alive).max_by(|a, b| merit(world, a).total_cmp(&merit(world, b)).then(b.id.cmp(&a.id))).map(|s| s.id) else { return };
    world.sim_mut(ruler).goods[w as usize] -= 1;
    world.sim_mut(to).goods[w as usize] += 1;
    world.stats.armies.armed += 1;
}

// ---- Reports ----

/// Yearly snapshot for CSV export.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub armies: u32,
    pub soldiers: u32,
    pub officers: u32,
    pub raised: u32,
    pub unpaid: u32,
    pub deserted: u32,
    pub risings: u32,
    pub spared: f64,
}

pub(crate) const CSV_HEAD: &str = ",armies,soldiers,army_officers,armies_raised,army_unpaid_months,army_deserters,army_risings,farmers_spared";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{},{},{},{},{},{},{:.1}", self.armies, self.soldiers, self.officers, self.raised, self.unpaid, self.deserted, self.risings, self.spared)
    }
}

pub(crate) fn year(world: &World) -> Year {
    let t = &world.stats.armies;
    Year {
        armies: world.armies.len() as u32,
        soldiers: world.armies.iter().map(|a| a.soldiers.len() as u32).sum(),
        officers: world.armies.iter().map(|a| a.soldiers.iter().filter(|s| s.post != Post::Soldier).count() as u32).sum(),
        raised: t.raised,
        unpaid: t.unpaid,
        deserted: t.deserted,
        risings: t.seized + t.failed + t.robbed + t.left,
        spared: t.spared,
    }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.armies;
    let now: usize = world.armies.iter().map(|a| a.soldiers.len()).sum();
    format!(
        "Standing armies: {} raised, {} serving now with {} soldiers (at most {} in one); {} soldiers taken on, {} of them farmers; {} captains and {} commanders made; {:.0} food's worth paid over {} army-months, {} of them unpaid; {} retired, {} let go, {} deserted; {} weapons handed out; {:.0} farmers spared a call to arms. Ended: {} paid off, {} took the seat and {} failed to, {} robbed the town, {} went home",
        t.raised, world.armies.len(), now, t.largest, t.enlisted, t.farmers, t.captains, t.commanders, t.pay, t.months, t.unpaid, t.retired, t.let_go, t.deserted, t.armed, t.spared, t.disbanded, t.seized, t.failed, t.robbed, t.left
    )
}

/// A line for the live view (see `live::notes`), or nothing.
pub(crate) fn shown(world: &World) -> String {
    if !on(world) || world.armies.is_empty() {
        return String::new();
    }
    let soldiers: usize = world.armies.iter().map(|a| a.soldiers.len()).sum();
    let unpaid = world.armies.iter().filter(|a| a.unpaid > 0).count();
    format!("Standing armies. {} kept, with {soldiers} soldiers; {unpaid} of them unpaid.", world.armies.len())
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for a in &world.armies {
        [a.serves, a.since, a.unpaid, a.soldiers.len() as u32].into_iter().for_each(&mut mix);
        for s in &a.soldiers {
            [s.id, s.since, s.post as u32].into_iter().for_each(&mut mix);
        }
    }
    let draws = world.armies_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// One people of 60 under a king who keeps rolls of them, with a full store.
    fn kingdom(seed: u64) -> (World, SimId) {
        let cfg = Config { standing_armies: true, specialists: true, statecraft: true, advanced_tech: true, starting_population: 60, ..Config::bare() };
        let mut w = World::new(cfg, 6);
        w.armies_rng = rand::SeedableRng::seed_from_u64(seed);
        let ids = w.tribes[0].members.clone();
        for &id in &ids {
            let s = w.sim_mut(id);
            (s.age, s.mother, s.father, s.partner) = (ages::ADULT + 24, None, None, None);
            s.children.clear();
            s.traits.set(Trait::Ambition, 60.0);
        }
        let king = ids[0];
        w.tribes[0].chief = Some(king);
        w.tribes[0].chiefdom = true;
        w.tribes[0].state.regime = Regime::Kingship;
        w.tribes[0].records = 1.0;
        w.sim_mut(king).store = 400.0;
        w.sim_mut(king).traits.set(Trait::Generosity, 100.0);
        w.activate(0);
        w.learn(king, crate::tech::with(&[Tech::Writing]));
        w.activate(0);
        w.month = 300;
        (w, king)
    }

    #[test]
    fn a_played_king_calls_for_soldiers_and_sends_them_home() {
        use crate::living::{act, offered, Deed::*};
        use crate::god::Act::*;
        let (mut w, king) = kingdom(1);
        act(&mut w, Live(Some(king))).unwrap();
        offered(&w, RaiseArmy);
        act(&mut w, Do(RaiseArmy)).unwrap();
        assert_eq!(w.armies[0].soldiers.len(), FEWEST);
        month(&mut w);
        assert!(w.stats.armies.pay > 0.0);
        offered(&w, Disband);
        act(&mut w, Do(Disband)).unwrap();
        assert!(w.armies.is_empty());
        assert!(act(&mut w, Do(RaiseArmy)).is_err());
    }

    fn raise(w: &mut World) {
        for _ in 0..2000 {
            consider(w, 0);
            if !w.armies.is_empty() {
                return;
            }
        }
        panic!("no army");
    }

    #[test]
    fn whoever_is_played_neither_withholds_pay_nor_deserts() {
        let (mut w, king) = kingdom(1);
        raise(&mut w);
        let mut army = w.armies.remove(0);
        w.sim_mut(king).traits.set(Trait::Generosity, 0.0);
        w.sim_mut(king).traits.set(Trait::Ambition, 100.0);
        crate::living::act(&mut w, crate::god::Act::Live(Some(king))).unwrap();
        let before = w.armies_rng.get_word_pos();
        pay(&mut w, &mut army, Some(king));
        assert_eq!(w.armies_rng.get_word_pos(), before);
        let id = army.soldiers.iter().find(|s| s.post != Post::Commander).unwrap().id;
        w.sim_mut(id).traits.set(Trait::Loyalty, 0.0);
        crate::living::act(&mut w, crate::god::Act::Live(Some(id))).unwrap();
        for _ in 0..100 { desert(&mut w, &mut army, Some(king)); }
        assert!(army.ids().contains(&id));
    }

    #[test]
    fn whoever_is_played_neither_raises_an_army_nor_volunteers() {
        let (mut w, king) = kingdom(1);
        crate::living::act(&mut w, crate::god::Act::Live(Some(king))).unwrap();
        for _ in 0..200 { consider(&mut w, 0); }
        assert!(w.armies.is_empty());
        let id = w.tribes[0].members.iter().copied().find(|&x| could_serve(&w, 0, x, 0.0)).unwrap();
        crate::living::act(&mut w, crate::god::Act::Live(Some(id))).unwrap();
        assert!(!could_serve(&w, 0, id, 0.0));
    }

    #[test]
    fn a_ruler_who_can_pay_raises_an_army_and_it_is_paid_and_drills() {
        let (mut w, king) = kingdom(1);
        raise(&mut w);
        let army = w.armies[0].clone();
        assert!(army.soldiers.len() >= FEWEST && army.commander().is_some());
        for s in &army.soldiers {
            let x = w.sim(s.id);
            assert!(specialists::is_fighter(x) && x.service == 1.0 && x.retainer_of.is_none() && s.id != king && x.away() <= 1.0);
        }
        let before = crime::wealth(&w, king);
        for _ in 0..12 {
            month(&mut w);
        }
        assert!(w.armies.len() == 1 && w.armies[0].unpaid == 0 && crime::wealth(&w, king) < before);
        assert!(w.stats.armies.pay > 0.0);
        assert!(w.armies[0].soldiers.len() > army.soldiers.len(), "it grows to what they can pay");
        let commander = w.armies[0].commander().unwrap();
        assert!(w.sim(commander).rank > 0.0, "the commander comes to be looked up to");
        // The king calls fewer farmers to his wars.
        assert!(call(&w, &w.tribes[0]) < 1.0);
        // And those in his camp stand by him.
        let camp = w.sim(king).camp;
        let near = w.armies[0].soldiers.iter().find(|s| w.sim(s.id).camp == camp).map(|s| s.id).unwrap();
        assert!(on_guard(&w, near, king));
    }


    #[test]
    fn a_people_of_forty_can_keep_an_army() {
        let (mut w, king) = kingdom(1);
        let all = w.tribes[0].members.clone();
        for &id in &all[42..] {
            w.sim_mut(id).alive = false;
        }
        assert!((PEOPLE..PEOPLE + ADULTS_EACH).contains(&adults(&w, 0)));
        w.cfg.army_floor = false;
        assert!(affords(&w, 0, king) < FEWEST);
        w.cfg.army_floor = true;
        assert_eq!(affords(&w, 0, king), FEWEST);
    }

    #[test]
    fn the_army_spares_farmers_only_in_the_rulers_own_wars() {
        let (mut w, king) = kingdom(1);
        raise(&mut w);
        w.activate(0);
        let adults = w.tribe.members.clone();
        let rival = *adults.iter().find(|&&id| id != king && !soldier(&w, w.tribe.id, id)).unwrap();
        w.cfg.rulers_army = true;
        assert!(call_up(&mut w, 0.5, &adults, &[king]) < 0.5);
        assert_eq!(call_up(&mut w, 0.5, &adults, &[rival]), 0.5);
        w.cfg.rulers_army = false;
        assert!(call_up(&mut w, 0.5, &adults, &[rival]) < 0.5);
    }
    #[test]
    fn a_short_payroll_does_not_clear_arrears() {
        let (mut w, king) = kingdom(1);
        raise(&mut w);
        let mut army = w.armies.pop().unwrap();
        let due: f32 = army.soldiers.iter().map(|s| wage(&w, s)).sum();
        // There is coin in the treasury, but nobody here takes it.
        let s = w.sim_mut(king);
        (s.store, s.grain, s.coin) = (0.75 * due, 0.0, due);
        army.unpaid = 1;
        pay(&mut w, &mut army, Some(king));
        assert!((w.stats.armies.pay - 0.75 * due as f64).abs() < 0.001);
        assert_eq!(army.unpaid, 2);
    }

    #[test]
    fn a_failed_muster_leaves_people_at_work() {
        let (mut w, king) = kingdom(3);
        let mut army = Army { serves: w.tribes[0].id, since: w.month, soldiers: Vec::new(), unpaid: 0 };
        for id in w.tribes[0].members.clone() {
            w.sim_mut(id).farming = 0.5;
        }
        recruit(&mut w, 0, king, &mut army, FEWEST - 1);
        assert!(army.soldiers.is_empty());
        assert_eq!(w.stats.armies.enlisted, 0);
        assert!(w.tribes[0].members.iter().all(|&id| w.sim(id).farming == 0.5));
    }

    #[test]
    fn a_captive_leaves_the_roll_and_a_lost_squad_costs_a_captain() {
        let (mut w, _) = kingdom(3);
        raise(&mut w);
        let mut army = w.armies.pop().unwrap();
        let id = army.soldiers[0].id;
        w.sim_mut(id).bound_until = w.month + 2;
        army.soldiers[1].post = Post::Captain;
        let army = serve(&mut w, army).unwrap();
        assert!(army.of(id).is_none() && w.sim(id).role.is_none());
        assert_eq!(army.soldiers.iter().filter(|s| s.post == Post::Captain).count(), army.soldiers.len() / SQUAD);
    }

    #[test]
    fn nobody_raises_one_without_rolls_or_means() {
        for change in 0..4 {
            let (mut w, king) = kingdom(2);
            match change {
                0 => w.sim_mut(king).store = 10.0,
                1 => w.tribes[0].state.regime = Regime::Chiefs,
                2 => w.tribes[0].records = 0.2,
                _ => w.cfg.standing_armies = false,
            }
            for _ in 0..500 {
                month(&mut w);
            }
            assert!(w.armies.is_empty(), "{change}");
            assert_eq!(call(&w, &w.tribes[0]), 1.0);
        }
        // And it takes no draws while switched off.
        let (mut w, _) = kingdom(2);
        w.cfg.standing_armies = false;
        let before = w.armies_rng.get_word_pos();
        month(&mut w);
        assert_eq!(w.armies_rng.get_word_pos(), before);
    }

    #[test]
    fn unpaid_soldiers_go_home_or_rise() {
        let mut ends = [0u32; 4];
        for seed in 0..12 {
            let (mut w, king) = kingdom(seed);
            raise(&mut w);
            // The store is gone.
            let s = w.sim_mut(king);
            (s.store, s.grain, s.coin) = (0.0, 0.0, 0.0);
            for _ in 0..60 {
                month(&mut w);
                if w.armies.is_empty() {
                    break;
                }
            }
            assert!(w.armies.is_empty(), "nobody serves for nothing");
            assert!(w.sims.iter().all(|s| !(s.role == Some(Role::Fighter) && s.retainer_of.is_none())), "all are let go");
            let t = &w.stats.armies;
            ends[0] += t.deserted.min(1);
            ends[1] += t.seized + t.failed;
            ends[2] += t.robbed;
            ends[3] += t.left + t.disbanded;
        }
        assert!(ends[0] > 0, "{ends:?}");
        assert!(ends[1] + ends[2] + ends[3] >= 12, "{ends:?}");
    }

    #[test]
    fn old_soldiers_are_let_go_and_places_filled_by_the_best() {
        let (mut w, _) = kingdom(4);
        raise(&mut w);
        month(&mut w);
        let old = w.armies[0].soldiers[0].id;
        w.sim_mut(old).age = ages::SENESCENCE;
        month(&mut w);
        assert!(w.armies[0].of(old).is_none() && !specialists::is_fighter(w.sim(old)) && w.stats.armies.retired == 1);
        let commander = w.armies[0].commander().unwrap();
        w.sim_mut(commander).alive = false;
        month(&mut w);
        assert!(w.armies[0].commander().is_some_and(|c| c != commander));
    }

    #[test]
    fn csv_rows_are_as_long_as_the_header() {
        for on in [true, false] {
            let (mut w, _) = kingdom(1);
            (w.cfg.standing_armies, w.cfg.arms) = (on, true);
            w.record_year();
            let mut out = Vec::new();
            crate::report::write_csv(std::slice::from_ref(&w), &mut out).unwrap();
            let text = String::from_utf8(out).unwrap();
            let mut lines = text.lines();
            let head = lines.next().unwrap();
            assert_eq!(head.contains(",armies,"), on);
            assert!(lines.all(|l| l.split(',').count() == head.split(',').count()), "{on}");
        }
    }

    #[test]
    fn csv_columns_match_header() {
        let (w, _) = kingdom(1);
        assert_eq!(CSV_HEAD.split(',').count(), year(&w).csv().split(',').count());
    }
}
