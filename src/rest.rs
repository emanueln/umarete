//! Stopping when there is enough: those who share food forage until this
//! month's needs and dues are covered and a few months are put by, then rest.
//! Ground that isn't worked keeps its stocks.

use crate::sieges;
use crate::arms;
use crate::civic;
use crate::ships;
use crate::cloth;
use crate::better_farming;
use crate::earthworks;
use crate::homes;
use crate::disasters;
use crate::bondage;
use crate::skills;
use crate::belief;
use crate::camp;
use crate::culture;
use crate::food;
use crate::genes::Trait;
use crate::guilds;
use crate::herds;
use crate::mining;
use crate::ores::{self, Order};
use crate::nobility;
use crate::physique;
use crate::politics::{self, Policy};
use crate::sim::{Project, Sim, SimId};
use crate::social::Clients;
use crate::specialists;
use crate::steel;
use crate::tech::{self, Artifact, Knowledge};
use crate::tools;
use crate::urban;
use crate::warbands;
use crate::world::World;
use crate::worth;
use rand::Rng;

/// Gathered beyond this month's needs, against bad luck.
const MARGIN: f32 = 0.2;
/// Months of need people like to have put by, for the lean season, and the
/// months over which they make up what is missing.
const RESERVE: f32 = 4.0;
const FILL: f32 = 3.0;
/// Nobody stays in camp all month.
pub(crate) const LEAST: f32 = 0.2;

/// Combat power gained at full martial training (+80%).
pub const TRAIN_BONUS: f32 = 0.8;
/// Duel roll bonus at full martial training.
pub const TRAIN_DUEL_BONUS: f32 = 3.0;
/// Share of the way to 1.0 gained per full month of training.
pub(crate) const TRAIN_GAIN: f32 = 0.15;
/// Monthly decay of martial training when not practiced.
const TRAIN_DECAY: f32 = 0.015;
/// Food cost of a full month of training exertion, drawn from reserves.
pub const TRAIN_FOOD: f32 = 0.12;
/// Minimum reserves (starvation at or below this) needed to spend calories training
/// or building heavy war gear.
pub const TRAIN_RESERVE: f32 = -0.15;
/// Monthly decay of an idle heavy crafting project.
const PROJECT_DECAY: f32 = 0.02;
/// Monthly chance a patron commissions heavy war gear for themself or a client.
const HEAVY_COMMISSION_RATE: f64 = 0.15;
/// Food a craftsman earns per work-month of commissioned heavy gear.
const HEAVY_WAGE_PER_MONTH: f32 = 0.1;
/// Share of free time left after gear that a knower gives to their camp's palisade.
const FORT_SHARE: f32 = 0.5;

#[derive(Default)]
struct Share {
    need: f32,
    have: f32,
    /// What a full month's foraging by all of them would bring.
    reach: f32,
    /// The part of it that those they hold would bring.
    held: f32,
    hungry: bool,
}

/// Who shares what each of `members` brings home (see `sharers`).
pub fn sharing(world: &World, members: &[SimId]) -> Vec<SimId> {
    if world.cfg.household_stores {
        return members.iter().map(|&id| crate::household::hearth(world, id)).collect();
    }
    let mut sorted = members.to_vec();
    sorted.sort_unstable();
    let followed = |&m: &SimId| world.sim(m).patron.filter(|&p| p != m && world.sim(m).is_adult());
    let mut leaders: Vec<SimId> = members.iter().filter_map(followed).collect();
    leaders.sort_unstable();
    leaders.dedup();
    members.iter().map(|&id| sharers(world, &sorted, &leaders, id)).collect()
}

/// The different ones among some people in order, and which of them each is.
pub(crate) fn places(keys: &[SimId]) -> (Vec<SimId>, Vec<usize>) {
    let mut sorted = keys.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let places = keys.iter().map(|k| sorted.binary_search(k).unwrap_or(0)).collect();
    (sorted, places)
}

/// Who shares what `id` brings home: their network if it pools, else their
/// household. `leaders` are those whom any grown-up of the `members` follows.
fn sharers(world: &World, members: &[SimId], leaders: &[SimId], id: SimId) -> SimId {
    let here = |p: SimId| world.sim(p).alive && members.binary_search(&p).is_ok();
    // The bound live by their holder's household.
    let id = world.sim(id).bond.map(|b| b.holder).filter(|&h| here(h) && camp::within_reach(world, id, h)).unwrap_or(id);
    let s = world.sim(id);
    let id = if s.is_adult() { id } else { [s.mother, s.father].into_iter().flatten().find(|&p| here(p)).unwrap_or(id) };
    let head = camp::leader_of(world, id);
    let pooling = head != id || leaders.binary_search(&id).is_ok();
    if pooling && here(head) && politics::policy_of(world, head) != Policy::Merit {
        return head;
    }
    let s = world.sim(id);
    s.partner.filter(|&p| s.is_female() && here(p)).unwrap_or(id)
}

/// The share of a month each member needs to work this month. Those who are held
/// do what they can first, and their holders the rest.
pub fn work(world: &World, members: &[SimId]) -> Vec<f32> {
    if !world.cfg.restraint {
        if world.living.is_some() {
            return members.iter().map(|&id| crate::living::works(world, id).unwrap_or(1.0)).collect();
        }
        return vec![1.0; members.len()];
    }
    let season = world.kept.season(world);
    let keys = sharing(world, members);
    let reserve = RESERVE * disasters::caution(world);
    let (sharers, places) = places(&keys);
    let mut shares: Vec<Share> = sharers.iter().map(|_| Share::default()).collect();
    for (&id, &at) in members.iter().zip(&places) {
        let s = world.sim(id);
        let share = &mut shares[at];
        // Those who live on another's food are counted with whoever feeds them.
        share.need += food::need(world, id) * (1.0 - s.service);
        share.have += s.store + s.grain + (-s.starvation).max(0.0);
        share.reach += s.foraged * (1.0 - s.away()) * season;
        if bondage::toils(s) {
            share.held += s.foraged * (1.0 - s.away()) * season;
        }
        // Someone held who goes hungry works for it themself.
        share.hungry |= s.starvation > 0.0 && !bondage::toils(s);
    }
    // A sack in the common pit saves one household's worth of work,
    // however many houses draw on it. Count it only where it lies.
    if world.cfg.household_stores && !world.tribe.granaries.is_empty() {
        let mut mouths = std::collections::BTreeMap::<usize, f32>::new();
        for (&id, share) in sharers.iter().zip(&shares) {
            *mouths.entry(crate::granary::site(world, id)).or_default() += share.need;
        }
        for (&id, share) in sharers.iter().zip(&mut shares) {
            let cell = crate::granary::site(world, id);
            if let Some(g) = world.tribe.granaries.get(&cell) && mouths[&cell] > 0.0 {
                share.have += g.food * share.need / mouths[&cell];
            }
        }
    }
    if world.cfg.specialists {
        let mut employers: Vec<SimId> = members.iter().filter_map(|&id| world.sim(id).retainer_of).collect();
        employers.sort_unstable();
        employers.dedup();
        for e in employers {
            if let Some(i) = members.iter().position(|&m| m == e) {
                shares[places[i]].need += specialists::wage_bill(world, e);
            }
        }
    }
    let chief = world.tribe.chief.filter(|&c| world.sim(c).alive && specialists::chiefdom_active(world));
    places
        .iter()
        .zip(members)
        .map(|(&at, &id)| {
            if let Some(share) = crate::living::works(world, id) {
                return share;
            }
            let (key, share) = (sharers[at], &shares[at]);
            let toils = bondage::toils(world.sim(id));
            if share.hungry || share.reach <= 0.0 || toils && world.sim(id).starvation > 0.0 {
                return 1.0;
            }
            let dues = chief.filter(|&c| crate::household::owes_tribute(world, c, key)).map_or(0.0, |c| politics::tribute_rate(world, c) * nobility::tribute_asked(world) * world.sim(key).pays);
            let wanted = share.need * (1.0 + MARGIN) + (share.need * reserve - share.have) / FILL;
            let all = wanted / (1.0 - dues).max(0.5) / share.reach;
            if share.held <= 0.0 {
                return all.clamp(LEAST, 1.0);
            }
            let (asked, free) = (all * share.reach, share.reach - share.held);
            let part = if toils { asked / share.held } else { (asked - share.held) / free.max(1e-6) };
            part.clamp(LEAST, 1.0)
        })
        .collect()
}

/// Food a patron pays from their store for a commissioned heavy artifact:
/// materials and upkeep, plus a wage for the craftsman.
pub fn heavy_commission_price(world: &World, artifact: Artifact) -> f32 {
    artifact.food_cost(world) + HEAVY_WAGE_PER_MONTH * artifact.work_cost(world)
}

/// Everyone in the active tribe whom someone might have gear made for, by whom they follow or work for.
fn served(world: &World) -> Clients {
    let could = |c: &&Sim| c.alive && c.is_adult() && !c.is_bound(world.month) && !specialists::is_priest(c);
    let people = world.tribe.members.iter().map(|&id| world.sim(id)).filter(|c| c.patron.or(c.retainer_of).is_some()).filter(could);
    Clients::new(people.flat_map(|c| [c.patron, c.retainer_of.filter(|&p| c.patron != Some(p))].into_iter().flatten().map(|p| (p, c.id))))
}

/// Heavy war gear, or metal tools, a patron wants built for themself, then a client: something
/// the recipient can use, lacks, and isn't already having made, and that there
/// is someone to make for them. Others get iron where it is cheaper than bronze
/// (see `steel`).
fn heavy_commission_want(
    world: &World,
    payer: SimId,
    clients: &Clients,
    made_for: impl Fn(SimId, Artifact) -> bool,
    pending: &[(SimId, Artifact)],
) -> Option<(SimId, Artifact)> {
    let s = world.sim(payer);
    let too_dear = |who: SimId, a: Artifact| who != payer && steel::too_dear(world, a, || made_for(who, Artifact::IronWeapon)) || arms::too_dear(world, payer, who, a);
    let missing = |who: &crate::sim::Sim, a: Artifact| {
        a.is_heavy()
            && tech::can_use(who.knows, a)
            && has_team(world, who.id, a)
            && !tech::has(&who.goods, a)
            && !pending.contains(&(who.id, a))
            && made_for(who.id, a)
            && !too_dear(who.id, a)
            && !tech::superseded(world, &who.goods, a, |better| made_for(who.id, better) && !too_dear(who.id, better))
            && tools::wanted(world, who, a)
            && (world.cfg.war_prep || a.is_tool())
    };
    if let Some(a) = tools::first().find(|&a| missing(s, a)) {
        return Some((payer, a));
    }
    clients.of(payer).find_map(|client| {
        let c = world.sim(client);
        tools::first().find(|&a| missing(c, a)).map(|a| (client, a))
    })
}

/// A craftsman in the payer's household or network available to take a heavy
/// commission this month. Searching never draws, so a failed search cannot
/// change the run's randomness.
fn heavy_commission_builder(
    world: &World,
    payer: SimId,
    recipient: SimId,
    artifact: Artifact,
    available: &[SimId],
    followers: &Clients,
) -> Option<SimId> {
    let qualifies = |id: SimId| {
        let c = world.sim(id);
        available.contains(&id)
            && id != payer
            && id != recipient
            && c.alive
            && c.is_adult()
            && tech::knows(c.knows, artifact.tech())
            && !guilds::on_strike(world, id)
    };
    tech::craftsman(world, world.sim(payer), followers, qualifies)
}

/// Every smith with nothing heavy on hand starts on something for someone they
/// serve, who pays only for materials. Tools they make between other jobs (see
/// `tools::smith_stage`).
fn assign_smiths(world: &mut World, members: &[SimId], clients: &Clients) {
    if !world.cfg.specialists {
        return;
    }
    let mut pending: Vec<(SimId, Artifact)> = members.iter().filter_map(|&id| world.sim(id).project.map(|p| (p.recipient, p.artifact))).collect();
    let month = world.month;
    for &smith in members {
        if crate::living::is(world, smith) { continue; }
        let s = world.sim(smith);
        let Some(employer) = s.retainer_of.filter(|_| specialists::is_smith(s) && s.alive && !s.is_bound(month) && s.project.is_none() && !guilds::on_strike(world, smith)) else {
            continue;
        };
        let orders = |payer: SimId| {
            let p = world.sim(payer);
            if payer == smith || !p.alive || !p.is_adult() || p.is_bound(month) || p.store <= 0.0 || !specialists::serves(world, smith, payer) {
                return None;
            }
            let (recipient, artifact) = heavy_commission_want(world, payer, clients, |user, a| !a.is_tool() && tech::knows(s.knows, a.tech()) && steel::affords(world, a, a.food_cost(world), p.store) && mining::can_forge(world, None, s.camp, &[a]) && ores::could_have_made(world, Order { user, payer, maker: Some(smith), camp: s.camp }, a), &pending)?;
            (p.store >= artifact.food_cost(world)).then_some((payer, recipient, artifact))
        };
        let (camp, others) = (s.camp, members.iter().copied().filter(|&p| p != employer));
        let Some((payer, recipient, artifact)) = std::iter::once(employer).chain(others).find_map(orders) else { continue };
        let Some(metal) = ores::gathers(world, Order { user: recipient, payer, maker: Some(smith), camp }, artifact) else { continue };
        world.holdings_mut(payer).store -= artifact.food_cost(world);
        guilds::dues(world, smith, artifact.food_cost(world));
        world.stats.heavy_commission_food += artifact.food_cost(world);
        world.holdings_mut(smith).project = Some(Project { artifact, progress: 0.0, recipient, payer: Some(payer) });
        ores::pays_for(world, payer, metal);
        mining::smelt(world, None, camp, artifact);
        pending.push((recipient, artifact));
    }
}

/// Patrons with food to spare pay a craftsman to make heavy war gear for
/// themselves or a client. The work is done in free time afterwards.
fn assign_heavy_commissions(world: &mut World, members: &[SimId], work: &[f32]) {
    let month = world.month;
    let (clients, followers) = (served(world), Clients::of_tribe(world));
    assign_smiths(world, members, &clients);
    let mut available: Vec<SimId> = Vec::new();
    let mut pending: Vec<(SimId, Artifact)> = Vec::new();
    for (&id, &w) in members.iter().zip(work) {
        let s = world.sim(id);
        if !s.alive || !s.is_adult() {
            continue;
        }
        if let Some(p) = s.project {
            pending.push((p.recipient, p.artifact));
            continue;
        }
        if crate::living::is(world, id) || s.is_bound(month) || s.starvation > TRAIN_RESERVE || s.role.is_some() {
            continue;
        }
        let free = ((1.0 - w) * s.working_month()).max(0.0);
        if free <= 0.0 {
            continue;
        }
        let self_target = Artifact::ALL.into_iter().any(|a| {
            a.is_heavy() && !tech::has(&s.goods, a) && can_make(world, id, a) && !tech::superseded(world, &s.goods, a, |better| can_make(world, id, better))
        });
        if !self_target {
            available.push(id);
        }
    }
    if available.is_empty() {
        return;
    }
    let able = available.iter().fold(0, |k: Knowledge, &id| k | world.sim(id).knows);
    for &payer in members {
        if available.is_empty() {
            break;
        }
        let p = world.sim(payer);
        if !p.alive || !p.is_adult() || p.is_bound(month) {
            continue;
        }
        // Those who know a craft count on someone being free for it, but a blade
        // is only worth asking for where there is a smith to turn to.
        let smith_for = |recipient: SimId, a: Artifact| {
            !a.takes_master() || tech::knows(able, a.tech()) && steel::affords(world, a, heavy_commission_price(world, a), p.store) && mining::can_forge(world, None, p.camp, &[a]) && ores::could_have_made(world, Order { user: recipient, payer, maker: None, camp: p.camp }, a) && heavy_commission_builder(world, payer, recipient, a, &available, &followers).is_some()
        };
        let Some((recipient, artifact)) = heavy_commission_want(world, payer, &clients, smith_for, &pending) else { continue };
        let price = heavy_commission_price(world, artifact);
        if world.sim(payer).store < price {
            continue;
        }
        let Some(builder) = heavy_commission_builder(world, payer, recipient, artifact, &available, &followers) else { continue };
        let rng = if artifact.is_tool() { &mut world.tools_rng } else { &mut world.rng };
        if !rng.gen_bool(HEAVY_COMMISSION_RATE) {
            continue;
        }
        let wage = HEAVY_WAGE_PER_MONTH * artifact.work_cost(world) * skills::effect(world.sim(builder), skills::CRAFTING);
        // What isn't wages goes into what it is made of.
        let most = world.sim(payer).store - (price - wage);
        if !worth::hires(world, payer, builder, wage, most) {
            continue;
        }
        let camp = world.sim(payer).camp;
        let Some(metal) = ores::gathers(world, Order { user: recipient, payer, maker: None, camp }, artifact) else { continue };
        let (eaten, coin) = guilds::wage(world, payer, builder, wage, most);
        world.holdings_mut(payer).store -= price - coin;
        let b = world.sim_mut(builder);
        b.starvation = (b.starvation - eaten).max(-1.0);
        b.project = Some(Project { artifact, progress: 0.0, recipient, payer: Some(payer) });
        world.stats.heavy_commission_food += price;
        ores::pays_for(world, payer, metal);
        mining::smelt(world, None, camp, artifact);
        available.retain(|&id| id != builder);
        pending.push((recipient, artifact));
    }
}

/// Whether someone knows how to make a heavy thing, and has what it takes: for
/// metal, the ore and the charcoal (see `mining`); and for tools, a use for them.
fn can_make(world: &World, id: SimId, artifact: Artifact) -> bool {
    let s = world.sim(id);
    tech::knows(s.knows, artifact.tech())
        && has_team(world, id, artifact)
        && (world.cfg.war_prep || artifact.is_tool())
        && tools::wanted(world, s, artifact)
        && mining::can_forge(world, None, s.camp, &[artifact])
        && ores::could_have_made(world, Order { user: id, payer: id, maker: None, camp: s.camp }, artifact)
}

type Finished = (Artifact, SimId, Option<SimId>);

fn hammer(world: &mut World, id: SimId, project: Option<Project>, free: f32) -> (f32, Option<Finished>) {
    let s = world.sim(id);
    let camp = s.camp;
    let month = world.month;
    let smith = specialists::is_smith(s);
    let reserve = if smith || specialists::is_fighter(s) || specialists::is_priest(s) || specialists::is_scribe(s) { 0.0 } else { TRAIN_RESERVE };
    let workshop = urban::workshop(world, camp);
    let iron = tech::iron_tools(world, id);
    let guild = guilds::pace(world, id);
    // Metal for something of their own is smelted when they first set to work on it.
    let mut project = project;
    if let Some(p) = project.filter(|p| p.payer.is_none() && p.progress <= 0.0)
        && free > 0.0
        && !world.sim(id).is_bound(month)
        && world.sim(id).starvation < reserve
    {
        if ores::melt_for(world, Order { user: id, payer: id, maker: None, camp }, p.artifact) {
            mining::smelt(world, None, camp, p.artifact);
        } else {
            project = None;
        }
    }
    let costs = project.map_or((0.0, 0.0), |p| (p.artifact.work_cost(world), p.artifact.food_cost(world)));
    let s = world.sim_mut(id);
    let mut crafted = 0.0f32;
    let mut finished: Option<(Artifact, SimId, Option<SimId>)> = None;
    if let Some(mut project) = project {
        let artifact = project.artifact;
        let mut progress = project.progress;
        if free > 0.0 && !s.is_bound(month) && s.starvation <= reserve {
            // The better the smith, the less time it takes.
            let (cost, food_cost) = costs;
            let good = skills::effect(s, skills::CRAFTING) * if smith { workshop } else { 1.0 } * iron * guild;
            let food_per_work = food_cost / cost;
            let remaining = (cost - progress).max(0.0) / good;
            let affordable = if project.payer.is_some() {
                remaining
            } else {
                ((TRAIN_RESERVE - s.starvation) / food_per_work).max(0.0)
            };
            crafted = free.min(remaining).min(affordable);
            progress += crafted * good;
            if smith {
                s.crafted = crafted;
            }
            if project.payer.is_none() {
                s.starvation += food_per_work * crafted;
            }
            if progress + 1e-5 >= cost {
                let payer = project.payer;
                s.project = None;
                s.made = s.made.saturating_add(1);
                if project.recipient == id {
                    s.goods[artifact as usize] += 1;
                }
                finished = Some((artifact, project.recipient, payer));
            } else {
                project.progress = progress;
                s.project = Some(project);
            }
        } else if progress > 0.0 {
            progress *= 1.0 - PROJECT_DECAY;
            project.progress = progress;
            s.project = (progress >= 0.01).then_some(project);
        } else {
            s.project = if project.payer.is_some() { Some(project) } else { None };
        }
    } else {
        s.project = None;
    }
    (crafted, finished)
}

fn deliver(world: &mut World, id: SimId, (artifact, recipient, payer): Finished) {
    let smith = specialists::is_smith(world.sim(id));
    if recipient != id {
        let deliver = if world.sim(recipient).alive && world.tribe.members.contains(&recipient) {
            Some(recipient)
        } else {
            payer.filter(|&p| world.sim(p).alive && world.tribe.members.contains(&p))
        };
        if let Some(to) = deliver {
            world.holdings_mut(to).goods[artifact as usize] += 1;
        }
    }
    world.stats.goods_built += 1;
    world.stats.specialists.heavy_made += smith as u32;
    mining::forged(world, artifact);
    tools::forged(world, id, artifact);
    arms::made(world, artifact);
    world.stats.nobility.chariots_built += (artifact == Artifact::Chariot) as u32;
    let k = match artifact {
        Artifact::Shield => Some(0),
        Artifact::Armor => Some(1),
        Artifact::BronzeWeapon => Some(2),
        Artifact::IronWeapon => Some(3),
        // Copper and steel are counted with the other metals (see `mining::Tally`).
        _ => None,
    };
    if let Some(k) = k {
        world.stats.heavy_built[k] += 1;
    }
    if let Some(payer) = payer {
        let index = usize::from(recipient != payer);
        world.stats.heavy_commissions[index] += 1;
    }

}

pub(crate) fn own_project(world: &World, id: SimId, a: Artifact) -> bool {
    let s = world.sim(id);
    if specialists::is_priest(s) || specialists::is_scribe(s) || !tech::knows(s.knows, a.tech()) { return false; }
    if let Some(p) = s.project { return p.payer.is_none() && p.artifact == a && p.recipient == id; }
    (world.cfg.war_prep || tools::on(world)) && !tech::has(&s.goods, a) && can_make(world, id, a)
        && !tech::superseded(world, &s.goods, a, |better| can_make(world, id, better))
}

pub(crate) fn make(world: &mut World, id: SimId, artifact: Artifact, time: f32) -> String {
    let project = world.sim(id).project.unwrap_or(Project { artifact, progress: 0.0, recipient: id, payer: None });
    let (worked, finished) = hammer(world, id, Some(project), time);
    skills::practise(world, id, skills::CRAFTING, worked);
    world.stats.craft_time += worked as f64;
    if let Some(done) = finished {
        deliver(world, id, done);
        format!("You finished making {}", artifact.name())
    } else if let Some(p) = world.sim(id).project {
        format!("You worked on {}. {:.0}% done", artifact.name(), 100.0 * p.progress / artifact.work_cost(world))
    } else { "You could not get the metal".into() }
}

/// Whether someone has the horses to draw something, if it takes any.
fn has_team(world: &World, id: SimId, artifact: Artifact) -> bool {
    artifact != Artifact::Chariot || arms::drives(world, id) && herds::stable(world, id).is_some()
}

/// Allocate each living adult's unallocated free time after foraging, farming
/// and tinkering. Adults put free time into building labor-intensive war gear
/// they know how to make (their own, or a patron's commission), then into
/// their camp's palisade, then into training for war (driven by threat,
/// ferocity, ambition and loyalty, and by comrades to drill with), and rest the remainder. Before any of that,
/// a devout people give some of it to a monument (see `belief`), and their
/// priest all of theirs: priests make no gear or walls and never train. Nor do
/// scribes, who have the records to keep (see `writing`). Then those who know how
/// give some to the drains of their settlement, and those who live by a river to its
/// water mill (see `urban`), and people see to their
/// ditches (see `earthworks`), build their houses (see `homes`) and plant trees (see
/// `better_farming`).
pub fn spend_free_time(world: &mut World, members: &[SimId], work: &[f32]) {
    let my_id = world.tribe.id;
    let threat = world
        .neighbouring_tribes(&world.tribe.cells, my_id)
        .into_iter()
        .map(|other| (-world.relation(my_id, other)).max(0.0))
        .fold(0.0f32, f32::max);
    let ferocity = world.tribe.customs[culture::FEROCITY];
    let division = world.tribe.customs[culture::DIVISION];
    let month = world.month;
    // Tools are for peace as well.
    let forges = world.cfg.war_prep || tools::on(world);
    if forges {
        assign_heavy_commissions(world, members, work);
    }
    let pending: Vec<(SimId, Artifact)> = if forges {
        members.iter().filter_map(|&id| world.sim(id).project.map(|p| (p.recipient, p.artifact))).collect()
    } else {
        Vec::new()
    };
    let site = belief::site(world);
    for (&id, &w) in members.iter().zip(work) {
        let s0 = world.sim(id);
        if !s0.alive || !s0.is_adult() {
            continue;
        }
        let (smith, fighter) = (specialists::is_smith(s0), specialists::is_fighter(s0));
        // Priests and scribes work with neither tools nor arms.
        let clerk = specialists::is_priest(s0) || specialists::is_scribe(s0);
        // Specialists give their trade the time others spend finding food.
        // Those who have the chores done for them have the more time.
        let free = ((1.0 - w) * s0.working_month()).max(0.0) + specialists::trade_time(s0) + crate::servants::spared(world, id);
        // Those who are fed for it need nothing extra put by to work or train.
        let reserve = if smith || fighter || clerk { 0.0 } else { TRAIN_RESERVE };
        let is_farmer = !s0.fields.is_empty() || s0.partner.is_some_and(|p| !world.sim(p).fields.is_empty());
        let project = s0
            .project
            .filter(|p| {
                tech::knows(s0.knows, p.artifact.tech())
                    // Bronze already begun is dropped only once they hold iron.
                    && (p.payer.is_some() || !tech::has(&s0.goods, p.artifact) && !tech::superseded(world, &s0.goods, p.artifact, |_| false))
                    && (p.payer.is_none() || (world.sim(p.recipient).alive && world.tribe.members.contains(&p.recipient)))
            })
            .or_else(|| {
                if smith || fighter || clerk {
                    return None;
                }
                tools::first()
                    .find(|&a| {
                        a.is_heavy()
                            && !tech::has(&s0.goods, a)
                            && can_make(world, id, a)
                            && !tech::superseded(world, &s0.goods, a, |better| can_make(world, id, better))
                            && !pending.contains(&(id, a))
                    })
                    .map(|artifact| Project { artifact, progress: 0.0, recipient: id, payer: None })
            });
        let camp = s0.camp;
        // Only a town has the people for real walls.
        let fort_cap = urban::fort_cap(world, camp);
        let fort_now = if world.cfg.camps && camp != camp::NO_CAMP {
            world.land.fort.get(camp).copied().unwrap_or(0.0).clamp(0.0, fort_cap)
        } else {
            0.0
        };
        let knows_fort = tech::knows(s0.knows, tech::Tech::Fortification);
        // Outcasts wall nothing in: the ground is not theirs.
        let walls = world.cfg.war_prep && world.cfg.camps && world.tribe.outcast.is_none() && knows_fort && fort_now < fort_cap;
        let masonry = if walls { tech::mason_pace(world, id) } else { 1.0 };
        world.holdings_mut(id).free_time = free;
        world.stats.free_time += free as f64;
        if is_farmer {
            world.stats.farmer_turns += 1;
            world.stats.farmer_free += free as f64;
        } else {
            world.stats.forager_turns += 1;
            world.stats.forager_free += free as f64;
        }
        let free = free - bondage::toil(world, id, free, site);
        let free = site.map_or(free, |site| free - belief::build(world, id, free, site));
        let free = free - urban::build(world, id, free);
        let free = free - urban::build_mill(world, id, free);
        let free = free - earthworks::build(world, id, free);
        let free = free - homes::build(world, id, free);
        let free = free - better_farming::build(world, id, free);
        let free = free - cloth::build(world, id, free);
        let free = free - crate::luxury::build(world, id, free);
        let free = free - ships::build(world, id, free);
        let free = free - civic::build(world, id, free);
        let free = free - crate::publicworks::build(world, id, free);
        let free = free - crate::afterlife::build(world, id, free);
        let free = free - crate::naval::build(world, id, free);
        let free = free - sieges::build(world, id, free);
        // The sworn drill together, if there is anyone to drill with.
        let sworn = warbands::of(world, id).filter(|&b| warbands::warriors_of(world, b).count() >= 2);
        if !forges {
            continue;
        }
        let war = world.cfg.war_prep;
        let s = world.sim_mut(id);
        s.skills[crate::skills::FIGHTING] *= if war { 1.0 - TRAIN_DECAY } else { 1.0 };
        s.crafted = 0.0;
        let manual = crate::living::is(world, id) && project.is_none_or(|p| p.payer.is_none());
        let (crafted, finished) = if manual { (0.0, None) } else { hammer(world, id, project, free) };
        let mut free_left = free - crafted;
        let s = world.sim_mut(id);
        // Camp palisades: knowers give part of what is left to their camp's wall.
        let mut fort_built = 0.0f32;
        if free_left > 0.0
            && !s.is_bound(month)
            && s.starvation <= reserve
            && !fighter
            && !clerk
            && walls
            && camp != camp::NO_CAMP
        {
            let needed = urban::wall_needs(fort_now, fort_cap);
            fort_built = (free_left * FORT_SHARE).min(needed / masonry);
            free_left -= fort_built;
        }
        let mut trained = 0.0f32;
        let drill_gain = if sworn.is_some() { warbands::DRILL_GAIN } else { 1.0 };
        if war && free_left > 0.0 && !clerk && !s.is_bound(month) && !s.sits_out && s.starvation <= reserve {
            let fights = culture::fights(s, division);
            let edge = (s.t(Trait::Ambition).max(s.t(Trait::Loyalty)) / 100.0).clamp(0.0, 1.0);
            let drive = if fighter { 1.0 } else { ((0.25 + 0.5 * ferocity + 0.5 * threat) * (0.4 + 0.6 * edge) * fights).clamp(0.0, 1.0) };
            let drive = if sworn.is_some() { (drive + warbands::DRILL_DRIVE).min(1.0) } else { drive };
            let affordable = if fighter { free_left } else { ((TRAIN_RESERVE - s.starvation) / TRAIN_FOOD).max(0.0) };
            trained = (free_left * drive).min(affordable);
            if trained > 0.0 {
                s.skills[crate::skills::FIGHTING] = (s.skills[crate::skills::FIGHTING] + TRAIN_GAIN * drill_gain * trained * (1.0 - s.skills[crate::skills::FIGHTING])).min(1.0);
                s.starvation += TRAIN_FOOD * trained;
            }
        }
        if let Some(band) = sworn.filter(|_| trained > 0.0) {
            let band = &mut world.warbands[band];
            band.drilled = band.drilled.saturating_add(1);
        }
        let s = world.sim(id);
        let heavy = [Artifact::Shield, Artifact::Armor, Artifact::CopperWeapon, Artifact::BronzeWeapon, Artifact::IronWeapon, Artifact::SteelWeapon]
            .into_iter()
            .filter(|&a| tech::has(&s.goods, a))
            .count() as u64;
        if let Some(done) = finished { deliver(world, id, done); }
        if fort_built > 0.0 {
            world.land.fort[camp] = urban::raise_wall(fort_now, fort_built * masonry, fort_cap);
            world.stats.fort_time += fort_built as f64;
        }
        // A smith's whole month at the craft is counted in `skills::month`.
        if !smith {
            skills::practise(world, id, skills::CRAFTING, crafted);
        }
        if world.cfg.physique && fort_built > 0.0 {
            physique::built(world, id, fort_built);
        }
        world.stats.craft_time += crafted as f64;
        world.stats.train_time += trained as f64;
        if is_farmer {
            world.stats.farmer_craft += crafted as f64;
            world.stats.farmer_train += trained as f64;
            world.stats.farmer_fort += fort_built as f64;
            world.stats.farmer_heavy += heavy;
        } else {
            world.stats.forager_craft += crafted as f64;
            world.stats.forager_train += trained as f64;
            world.stats.forager_fort += fort_built as f64;
            world.stats.forager_heavy += heavy;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    fn world() -> (World, Vec<SimId>) {
        let cfg = Config { starting_population: 6, depletion: true, restraint: true, war_prep: true, ..Config::bare() };
        let mut w = World::new(cfg, 4);
        w.activate(0);
        let m = w.tribe.members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            (s.partner, s.patron, s.age, s.foraged, s.starvation) = (None, None, 300, 3.0, 0.0);
        }
        (w, m)
    }

    #[test]
    fn those_who_follow_the_chief_do_not_work_for_the_tribute() {
        let (mut w, m) = world();
        w.cfg.household_stores = true;
        w.tribe.chief = Some(m[0]);
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 100.0);
        for &id in &m {
            let s = w.sim_mut(id);
            (s.patron, s.partner, s.pays) = (None, None, 1.0);
        }
        let before = work(&w, &m)[1];
        w.sim_mut(m[1]).patron = Some(m[0]);
        assert!(work(&w, &m)[1] < before);
    }

    #[test]
    fn the_common_pit_saves_work_only_in_its_own_camp() {
        let (mut w, m) = world();
        w.cfg.household_stores = true;
        w.cfg.camps = true;
        for &id in &m {
            w.sim_mut(id).camp = 1;
        }
        w.sim_mut(m[0]).camp = 0;
        let before = work(&w, &m);
        assert!(crate::granary::open(&mut w, 0, &m[..1], true, false));
        w.tribe.granaries.get_mut(&0).unwrap().food = 2.0;
        let after = work(&w, &m);
        assert!(after[0] < before[0]);
        assert_eq!(before[1..], after[1..]);
        assert_eq!(w.sim(m[0]).store, 0.0);
    }

    #[test]
    fn people_stop_when_they_have_enough() {
        let (mut w, m) = world();
        let easy = work(&w, &m)[0];
        assert!(easy < 1.0, "a good forager doesn't need the whole month: {easy}");
        w.sim_mut(m[0]).store = 100.0;
        assert_eq!(work(&w, &m)[0], LEAST, "with plenty put by");
        w.sim_mut(m[0]).store = 0.0;
        w.sim_mut(m[0]).foraged = 0.5;
        assert_eq!(work(&w, &m)[0], 1.0, "a poor one does");
        w.sim_mut(m[0]).foraged = 3.0;
        w.sim_mut(m[0]).starvation = 0.5;
        assert_eq!(work(&w, &m)[0], 1.0, "and the hungry");
        w.cfg.restraint = false;
        assert!(work(&w, &m).iter().all(|&x| x == 1.0));
    }

    #[test]
    fn resting_leaves_more_on_the_land_and_is_not_mistaken_for_want() {
        let take = |store: f32| {
            let (mut w, m) = world();
            for &id in &m {
                w.sim_mut(id).store = store;
            }
            let worked = work(&w, &m);
            let food: f32 = crate::wild::harvest(&mut w, &m, &worked, &mut vec![[0.0; crate::diet::SOURCES]; m.len()]).iter().sum();
            (food, w.sim(m[0]).foraged)
        };
        let (busy, idle) = (take(0.0), take(100.0));
        assert!(idle.0 < 0.5 * busy.0, "{idle:?} {busy:?}");
        assert!(idle.1 > 0.9 * busy.1, "what they could gather is not forgotten");
    }

    #[test]
    fn adults_train_for_war_in_free_time_when_fed() {
        let (mut w, m) = world();
        let (trained, busy, hungry) = (m[0], m[1], m[2]);
        for &id in &m {
            w.sim_mut(id).starvation = -1.0;
            w.sim_mut(id).traits.set(Trait::Ambition, 90.0);
        }
        w.tribe.customs[culture::FEROCITY] = 0.8;
        w.tribe.customs[culture::DIVISION] = 0.0;
        let power_before = w.sim(trained).combat_power(&w);
        w.sim_mut(hungry).starvation = 0.5;
        let work = vec![0.2, 1.0, 0.2, 0.5, 0.5, 0.5];
        for _ in 0..12 {
            w.sim_mut(trained).starvation = -1.0;
            spend_free_time(&mut w, &m, &work);
        }
        assert!(w.sim(trained).skills[crate::skills::FIGHTING] > 0.2, "got {}", w.sim(trained).skills[crate::skills::FIGHTING]);
        assert!(w.sim(trained).combat_power(&w) > power_before);
        assert_eq!(w.sim(busy).skills[crate::skills::FIGHTING], 0.0, "no free time means no training");
        assert_eq!(w.sim(hungry).skills[crate::skills::FIGHTING], 0.0, "hungry adults do not train");
        // Training decays when not practiced.
        let peak = w.sim(trained).skills[crate::skills::FIGHTING];
        spend_free_time(&mut w, &m, &vec![1.0; m.len()]);
        assert!(w.sim(trained).skills[crate::skills::FIGHTING] < peak);
    }

    #[test]
    fn war_prep_off_leaves_training_at_zero() {
        let (mut w, m) = world();
        w.cfg.war_prep = false;
        for &id in &m {
            w.sim_mut(id).starvation = -1.0;
        }
        spend_free_time(&mut w, &m, &vec![0.2; m.len()]);
        assert!(m.iter().all(|&id| w.sim(id).skills[crate::skills::FIGHTING] == 0.0));
        assert!(w.sim(m[0]).free_time > 0.0, "free time is still measured");
    }

    #[test]
    fn heavy_war_gear_requires_sustained_free_time_and_surplus() {
        let (mut w, m) = world();
        let (farmer, forager, hungry) = (m[0], m[1], m[2]);
        for &id in &[farmer, forager, hungry] {
            w.sim_mut(id).knows = tech::with(&[tech::Tech::BronzeWeapon]);
            w.sim_mut(id).starvation = -1.0;
        }
        w.sim_mut(hungry).starvation = 0.0;
        // farmer has 0.8 free/month; forager has 0.08 free/month; hungry has 0.8 free but no surplus.
        let work = vec![0.2, 0.92, 0.2, 1.0, 1.0, 1.0];
        for _ in 0..6 {
            w.sim_mut(farmer).starvation = -1.0;
            w.sim_mut(forager).starvation = -1.0;
            spend_free_time(&mut w, &m, &work);
        }
        assert!(tech::has(&w.sim(farmer).goods, Artifact::BronzeWeapon), "6 off-season months finish a bronze weapon");
        assert!(!tech::has(&w.sim(forager).goods, Artifact::BronzeWeapon), "little free time cannot finish in 6 months");
        assert!(w.sim(forager).project.is_some_and(|p| p.artifact == Artifact::BronzeWeapon && p.progress > 0.4 && p.progress < 0.6));
        assert!(!tech::has(&w.sim(hungry).goods, Artifact::BronzeWeapon));
        assert_eq!(w.sim(hungry).project, None);
        assert_eq!(w.stats.heavy_built[2], 1);
    }

    #[test]
    fn a_patron_commissions_heavy_gear_for_themself() {
        let (mut w, m) = world();
        let (payer, builder) = (m[0], m[2]);
        for &id in &m {
            w.sim_mut(id).starvation = -1.0;
        }
        w.sim_mut(payer).knows = tech::with(&[tech::Tech::Shield]);
        w.sim_mut(payer).store = 5.0;
        w.sim_mut(builder).knows = tech::with(&[tech::Tech::Shield]);
        w.sim_mut(builder).goods[Artifact::Shield as usize] = 1;
        w.sim_mut(builder).patron = Some(payer);
        let work = vec![1.0, 1.0, 0.2, 1.0, 1.0, 1.0];
        for _ in 0..300 {
            if tech::has(&w.sim(payer).goods, Artifact::Shield) {
                break;
            }
            spend_free_time(&mut w, &m, &work);
        }
        assert!(tech::has(&w.sim(payer).goods, Artifact::Shield), "the patron got the commissioned shield");
        assert_eq!(w.sim(builder).goods[Artifact::Shield as usize], 1, "the craftsman does not keep a second one");
        assert_eq!(w.stats.heavy_commissions, [1, 0]);
        let paid = 5.0 - w.sim(payer).store;
        assert!((paid - heavy_commission_price(&w, Artifact::Shield)).abs() < 1e-4, "paid {paid}");
    }

    #[test]
    fn a_patron_can_commission_heavy_gear_for_a_client() {
        let (mut w, m) = world();
        let (payer, client, builder) = (m[0], m[1], m[2]);
        for &id in &m {
            w.sim_mut(id).starvation = -1.0;
        }
        w.sim_mut(payer).store = 5.0;
        w.sim_mut(client).patron = Some(payer);
        w.sim_mut(client).knows = tech::with(&[tech::Tech::Shield]);
        w.sim_mut(builder).knows = tech::with(&[tech::Tech::Shield]);
        w.sim_mut(builder).goods[Artifact::Shield as usize] = 1;
        w.sim_mut(builder).patron = Some(payer);
        let work = vec![1.0, 1.0, 0.2, 1.0, 1.0, 1.0];
        for _ in 0..300 {
            if tech::has(&w.sim(client).goods, Artifact::Shield) {
                break;
            }
            spend_free_time(&mut w, &m, &work);
        }
        assert!(tech::has(&w.sim(client).goods, Artifact::Shield), "the client got the commissioned shield");
        assert!(!tech::has(&w.sim(payer).goods, Artifact::Shield), "the patron does not keep it");
        assert_eq!(w.stats.heavy_commissions, [0, 1]);
        assert!((w.sim(payer).store - (5.0 - heavy_commission_price(&w, Artifact::Shield))).abs() < 1e-4);
    }

    #[test]
    fn a_patron_without_the_price_cannot_order_heavy_gear() {
        let (mut w, m) = world();
        let (payer, builder) = (m[0], m[2]);
        for &id in &m {
            w.sim_mut(id).starvation = -1.0;
        }
        w.sim_mut(payer).knows = tech::with(&[tech::Tech::Shield]);
        w.sim_mut(payer).store = heavy_commission_price(&w, Artifact::Shield) - 0.01;
        w.sim_mut(builder).knows = tech::with(&[tech::Tech::Shield]);
        w.sim_mut(builder).goods[Artifact::Shield as usize] = 1;
        w.sim_mut(builder).patron = Some(payer);
        let store = w.sim(payer).store;
        let work = vec![1.0, 1.0, 0.2, 1.0, 1.0, 1.0];
        for _ in 0..50 {
            spend_free_time(&mut w, &m, &work);
        }
        assert_eq!(w.stats.heavy_commissions, [0, 0]);
        assert_eq!(w.stats.heavy_commission_food, 0.0);
        assert_eq!(w.sim(payer).store, store);
        assert_eq!(w.sim(builder).project, None);
    }

    #[test]
    fn knowers_build_a_palisade_at_their_camp_from_free_time() {
        let (mut w, m) = world();
        w.cfg.camps = true;
        let camp = 0usize;
        w.tribe.cells = vec![camp];
        let builder = m[0];
        for &id in &m {
            (w.sim_mut(id).camp, w.sim_mut(id).starvation) = (camp, -1.0);
        }
        w.sim_mut(builder).knows = tech::with(&[tech::Tech::Fortification]);
        let work = vec![0.2, 1.0, 1.0, 1.0, 1.0, 1.0];
        spend_free_time(&mut w, &m, &work);
        let built = w.stats.fort_time as f32;
        assert!(built > 0.0);
        assert!((w.land.fort[camp] - built / camp::FORT_WORK).abs() < 1e-5);

        // Without a knower nobody builds walls.
        let (mut w, m) = world();
        w.cfg.camps = true;
        w.tribe.cells = vec![camp];
        for &id in &m {
            (w.sim_mut(id).camp, w.sim_mut(id).starvation) = (camp, -1.0);
        }
        spend_free_time(&mut w, &m, &vec![0.2; m.len()]);
        assert_eq!(w.land.fort[camp], 0.0);
        assert_eq!(w.stats.fort_time, 0.0);
    }

    #[test]
    fn chariots_take_the_craft_a_horse_and_metal() {
        let built = |crafty: bool, horse: bool, copper: Option<f32>| {
            let (mut w, m) = world();
            (w.cfg.horses, w.cfg.advanced_tech, w.cfg.mining) = (true, true, copper.is_some());
            (w.cfg.terrain, w.cfg.fire) = (true, true);
            w.tribe.resources[crate::mining::Deposit::Copper as usize] = copper.unwrap_or(0.0);
            w.sim_mut(m[0]).knows = tech::with(&[tech::Tech::Horsemanship]) | if crafty { tech::with(&[tech::Tech::Chariotry]) } else { 0 };
            w.sim_mut(m[0]).herd[herds::HORSES] = if horse { 2.0 } else { 0.0 };
            for _ in 0..40 {
                m.iter().for_each(|&id| w.sim_mut(id).starvation = -1.0);
                spend_free_time(&mut w, &m, &[0.2; 6]);
            }
            let goods = w.sim(m[0]).goods[Artifact::Chariot as usize];
            assert_eq!(w.stats.nobility.chariots_built, goods as u32);
            (goods, w.tribe.resources[crate::mining::Deposit::Copper as usize])
        };
        assert_eq!(built(true, true, None).0, 1);
        assert_eq!((built(false, true, None).0, built(true, false, None).0), (0, 0));
        assert_eq!(built(true, true, Some(0.5)), (0, 0.5), "too little copper");
        let (made, left) = built(true, true, Some(1.0));
        assert!(made == 1 && (left - 0.4).abs() < 1e-5, "{left} left");
    }

    #[test]
    fn heavy_commissions_are_off_without_war_prep() {
        let (mut w, m) = world();
        w.cfg.war_prep = false;
        let (payer, builder) = (m[0], m[2]);
        for &id in &m {
            w.sim_mut(id).starvation = -1.0;
        }
        w.sim_mut(payer).knows = tech::with(&[tech::Tech::Shield]);
        w.sim_mut(payer).store = 100.0;
        w.sim_mut(builder).knows = tech::with(&[tech::Tech::Shield]);
        w.sim_mut(builder).goods[Artifact::Shield as usize] = 1;
        w.sim_mut(builder).patron = Some(payer);
        let work = vec![1.0, 1.0, 0.2, 1.0, 1.0, 1.0];
        for _ in 0..50 {
            spend_free_time(&mut w, &m, &work);
        }
        assert_eq!(w.stats.heavy_commissions, [0, 0]);
        assert_eq!(w.stats.heavy_commission_food, 0.0);
        assert_eq!(w.sim(payer).store, 100.0);
    }
}
