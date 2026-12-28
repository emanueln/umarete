//! Murder: killing in secret for what there is to gain.
//!
//! `violence` is about people who hate each other. Here nobody needs to. The
//! grasping (see `crime::greed`) look at someone whose food, coin or place would
//! come to them and see what is in the way: an old parent, the head of their
//! network, a chief, a rich neighbour with a purse, or whoever they owe from a
//! game. Others leave it to someone else: whoever hates a person they couldn't
//! beat, or has a rival for a seat, a trade or a turf, goes to a crime boss, who
//! takes the pay and sends one of the gang, or to anyone else hard enough. Kinship,
//! loyalty and the fear of being caught hold back nearly everyone, nearly always.
//!
//! A murderer comes by night, or with poison if they know what heals and what
//! doesn't. It may go wrong, and then the victim knows who it was. When it
//! doesn't, whoever finds the body asks who gained by it, and may well ask the
//! wrong person (see `crime::inquire`). A hired killer who is caught may say who
//! sent them, and a boss who is may say who paid.
//!
//! Everything here draws from `World::vice_rng`, but for trials and duels.

use crate::banking::{self, Holder};
use crate::bosses;
use crate::camp;
use crate::combat;
use crate::crews;
use crate::crime::{self, Deed, Verdict};
use crate::culture;
use crate::dunning;
use crate::genes::Trait;
use crate::guards;
use crate::guilds::{self, GuildKind};
use crate::life;
use crate::money;
use crate::sim::{DeathCause, SimId};
use crate::skills;
use crate::social;
use crate::specialists;
use crate::tabs;
use crate::tech::{self, Tech};
use crate::vice;
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, World, person};
use crate::worth;
use rand::Rng;
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;

/// Monthly chance that the most ruthless, with everything to gain and nothing to
/// hold them back, try it.
const RATE: f32 = 0.03;
/// How much readier people are to pay for it than to do it, and how much less often
/// family is thought of than strangers.
const AT_ARMS_LENGTH: f32 = 5.0;
const OWN_FAMILY: f32 = 0.3;
/// How ruthless someone has to be taken for who has a debt, or a grudge, to drive
/// them instead of greed.
const DRIVEN: f32 = 0.3;
/// Worldly goods, in months of food, that would tempt someone half as much as
/// any amount could: an estate, a purse, and a debt to be rid of.
const ESTATE: f32 = 12.0;
const PURSE: f32 = 8.0;
const DEBT: f32 = 4.0;
/// Less than this is not worth a life.
const LEAST_ESTATE: f32 = 4.0;
const LEAST_PURSE: f32 = 2.0;
const LEAST_DEBT: f32 = 1.0;
/// Ambition from which someone thinks of the chief's seat, and what it is worth.
const CLIMBER: f32 = 65.0;
const SEAT: f32 = 0.6;
/// What it is worth to be rid of a rival, and followers it takes to be one.
const RIVAL: f32 = 0.3;
const FOLLOWING: usize = 2;
/// Neighbours whose purse someone knows about.
const MARKS: usize = 4;
/// What it costs to have it done, a boss's share of that, the grudge it takes to pay for it, and how much
/// weaker than the victim someone must be to leave it to another.
pub(crate) const PRICE: f32 = 2.0;
const BOSS_SHARE: f32 = 0.6;
const BITTER: f32 = 0.45;
const OUTMATCHED: f32 = 0.8;
/// Chance that it works, what poison adds, and what a guard of the victim's takes
/// away, up to a limit.
const BY_NIGHT: f32 = 0.65;
const POISON: f32 = 0.15;
/// Skill at healing from which someone knows which herbs kill.
const VERSED: f32 = 0.35;
const GUARD: f32 = 0.08;
const MOST_GUARD: f32 = 0.32;
/// How much a stabbing gives itself away next to a fight, and poison.
const QUIET: f32 = 0.0;
const SILENT: f32 = -0.15;
/// Chance that someone who wakes and wins kills whoever came for them.
const IN_DEFENCE: f64 = 0.4;
/// Suspicion that falls on someone for what they gain by a death.
const GAINS: f32 = 0.35;
/// How close to the victim someone has to be to have no part in it.
const TIED: f32 = 0.3;
/// Grudge against whoever tried.
const TRIED: f32 = 0.8;

/// Why someone is murdered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motive {
    /// Their goods would come to the murderer.
    Estate,
    /// They are chief, and the murderer would be.
    Seat,
    /// They have coin.
    Purse,
    /// They are owed from a game.
    Debt,
    /// Someone who couldn't beat them hates them.
    Grudge,
    /// They are after the same thing.
    Rival,
}

pub const MOTIVES: usize = 6;
pub const MOTIVE_NAMES: [&str; MOTIVES] = ["for an inheritance", "for the chief's seat", "for a purse", "over a gambling debt", "over a grudge", "to be rid of a rival"];

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub tried: u32,
    /// Murders by motive.
    pub done: [u32; MOTIVES],
    pub poisoned: u32,
    /// Those someone was paid or sent for, and those of them a crime boss saw to.
    pub hired: u32,
    pub by_gangs: u32,
    pub chiefs: u32,
    /// Attempts that the victim lived through, and murderers killed by them.
    pub failed: u32,
    pub killed_in_defence: u32,
    /// Murders for which the right one was convicted, or someone else was, and
    /// those nobody was ever blamed for.
    pub solved: u32,
    pub wrong: u32,
    pub unsolved: u32,
    /// Those who paid for one, or sent someone, and were given away.
    pub given_away: u32,
}

/// Whether there is any such thing.
pub fn on(world: &World) -> bool {
    world.cfg.murder && world.cfg.crime
}

struct Plan {
    victim: SimId,
    motive: Motive,
    pull: f32,
    /// Whether they would leave it to someone else.
    hired: bool,
}

/// The eldest grown child someone has in the active tribe.
fn eldest(world: &World, id: SimId) -> Option<SimId> {
    let here = |&c: &SimId| world.sim(c).alive && world.sim(c).is_adult() && world.sim(c).tribe == world.tribe.id;
    world.sim(id).children.iter().copied().filter(here).max_by_key(|&c| (world.sim(c).age, std::cmp::Reverse(c)))
}

/// Those who would have something of someone's if they died, and so are the first
/// to be suspected.
fn gainers(world: &World, victim: SimId) -> Vec<SimId> {
    let s = world.sim(victim);
    let mut all: Vec<SimId> = eldest(world, victim).into_iter().chain(s.partner).chain(life::network_heir(world, victim)).collect();
    all.retain(|&x| x != victim && world.sim(x).alive && world.tribe.members.contains(&x));
    all.sort_unstable();
    all.dedup();
    all
}

/// What anyone who thinks of murder knows of the others, which stays as it is until somebody
/// goes through with it.
struct Known {
    /// How many adults follow each of those whom any do.
    following: HashMap<SimId, usize>,
    /// Those with a purse worth killing for.
    rich: Vec<SimId>,
    /// Everyone below each head, and who would come after those heads anyone has asked about.
    ranks: OnceCell<social::Ranks>,
    heirs: RefCell<HashMap<SimId, Option<SimId>>>,
    /// What there is to fear from going for the ruler.
    watch: guards::Watch,
}

impl Known {
    fn new(world: &World, adults: &[SimId]) -> Self {
        let mut following = HashMap::new();
        for p in adults.iter().filter_map(|&m| world.sim(m).patron) {
            *following.entry(p).or_default() += 1;
        }
        Known { following, rich: adults.iter().copied().filter(|&x| world.sim(x).coin >= LEAST_PURSE).collect(), ranks: OnceCell::new(), heirs: Default::default(), watch: Default::default() }
    }

    /// Who would come after a head (see `life::network_heir`).
    fn heir(&self, world: &World, head: SimId) -> Option<SimId> {
        *self.heirs.borrow_mut().entry(head).or_insert_with(|| {
            let living = world.tribe.members.iter().copied().filter(|&m| world.sim(m).alive);
            let ranks = self.ranks.get_or_init(|| social::Ranks::new(world, living));
            life::heir_among(world, ranks.under(head).iter().copied())
        })
    }
}

/// Whether someone could have `victim` seen to: a boss sends their own people, and anyone else has
/// to pay, more for a guarded ruler than for others.
fn affords(world: &World, id: SimId, victim: SimId) -> bool {
    let has = if guards::rules(world, victim) { crime::means(world, id) } else { crime::wealth(world, id) };
    bosses::gang_of(world, id).is_some() || has >= 2.0 * PRICE * guards::price(world, victim)
}

/// The murder someone could be tempted to most.
fn scheme(world: &mut World, adults: &[SimId], id: SimId, known: &Known) -> Option<Plan> {
    let s = world.sim(id);
    if crate::living::is(world, id) || !s.alive || s.sits_out || s.is_bound(world.month) {
        return None;
    }
    let cold = crime::greed(s) / crime::GREED;
    let within = |x: SimId| x != id && world.sim(x).alive && adults.binary_search(&x).is_ok() && camp::within_reach(world, id, x);
    let mut plans: Vec<Plan> = Vec::new();
    let mut weigh = |victim: SimId, motive: Motive, worth: f32, cold: f32, hired: bool| {
        plans.push(Plan { victim, motive, pull: worth * cold * (1.0 - crime::bond(world, id, victim)) * known.watch.dares(world, id, victim, motive == Motive::Seat), hired });
    };
    // A boss sends their own people, and anyone else has to pay.
    let boss = bosses::gang_of(world, id).is_some();
    let could_pay = boss || crime::wealth(world, id) >= 2.0 * PRICE;
    // Nobody goes near a guarded ruler for the usual price.
    let afford = |x: SimId| affords(world, id, x);
    let outmatched = |x: SimId| s.combat_power(world) < OUTMATCHED * world.sim(x).combat_power(world);
    if cold > 0.0 {
        for x in [s.mother, s.father, s.partner, s.patron].into_iter().flatten().filter(|&x| within(x)) {
            let worth = crime::wealth(world, x);
            if worth < LEAST_ESTATE {
                continue;
            }
            // Followers have a store, families a granary and a purse.
            let heir = if s.patron == Some(x) && known.heir(world, x) == Some(id) { Some(id) } else { eldest(world, x).or(world.sim(x).partner) };
            if heir == Some(id) {
                weigh(x, Motive::Estate, OWN_FAMILY * worth / (worth + ESTATE), cold, false);
            }
        }
        let climbs = s.t(Trait::Ambition) >= CLIMBER;
        let follow = |x: SimId| known.following.get(&x).copied().unwrap_or(0);
        let leads = climbs && follow(id) >= FOLLOWING;
        if let Some(chief) = world.tribe.chief.filter(|&c| climbs && within(c)) {
            // Nobody follows someone who leads nobody, unless they are next in line.
            let next = known.heir(world, chief) == Some(id);
            if next || leads {
                let worth = SEAT * (0.5 + 0.5 * s.grievance.min(1.0)) * if next { 1.5 } else { 1.0 };
                weigh(chief, Motive::Seat, worth, cold, afford(chief) && (boss || outmatched(chief)));
            }
        }
        if could_pay {
            // Another master in the same trade, another boss, or another head as strong.
            let trade = |x: SimId| guilds::led_by(world, x).map(|g| world.guilds[g].kind).filter(|&k| k != GuildKind::Scribal);
            let ours = trade(id);
            let rival = |&x: &SimId| {
                world.tribe.chief != Some(x)
                    && (ours.is_some() && trade(x) == ours || boss && bosses::gang_of(world, x).is_some() || leads && world.sim(x).patron.is_none() && follow(x) >= follow(id))
                    && within(x)
            };
            let known = |x: SimId| s.grudges.iter().filter(|g| g.against == x).map(|g| g.weight).fold(0.0, f32::max);
            let all = if ours.is_some() || boss || leads { adults } else { &[] };
            let rival = all.iter().copied().filter(rival).max_by(|&a, &b| known(a).total_cmp(&known(b)).then(follow(a).cmp(&follow(b))).then(b.cmp(&a)));
            if let Some(x) = rival {
                weigh(x, Motive::Rival, RIVAL * (1.0 + known(x)), cold, true);
            }
        }
    }
    if let Some(m) = s.marker.filter(|m| m.owed >= LEAST_DEBT && within(m.to)) {
        weigh(m.to, Motive::Debt, m.owed / (m.owed + DEBT), cold.max(DRIVEN), false);
    }
    if let Some((keeper, owed)) = tabs::owes(world, id).filter(|t| t.1 >= LEAST_DEBT && within(t.0)) {
        let dares = if dunning::behind(world, keeper).is_some() { dunning::DARES } else { 1.0 };
        weigh(keeper, Motive::Debt, dares * owed / (owed + DEBT), cold.max(DRIVEN), false);
    }
    // Whoever thinks they can win goes for them openly (see `violence`).
    let foe = s.grudges.iter().filter(|g| g.weight >= BITTER && within(g.against)).max_by(|a, b| a.weight.total_cmp(&b.weight));
    if let Some(g) = foe.filter(|g| outmatched(g.against) && afford(g.against)) {
        weigh(g.against, Motive::Grudge, g.weight, cold.max(DRIVEN), true);
    }
    if cold > 0.0 && guilds::on(world) {
        let rich: Vec<SimId> = known.rich.iter().copied().filter(|&x| within(x) && !social::close_kin(s, world.sim(x))).collect();
        for x in social::sample(&rich, MARKS, &mut world.vice_rng) {
            let coin = world.sim(x).coin;
            let pull = coin / (coin + PURSE) * cold * (1.0 - crime::bond(world, id, x)) * known.watch.dares(world, id, x, false);
            plans.push(Plan { victim: x, motive: Motive::Purse, pull, hired: false });
        }
    }
    plans.into_iter().reduce(|a, b| if b.pull > a.pull { b } else { a }).filter(|p| p.pull > 0.0)
}

/// A month in the active tribe: some who could gain by a death see to it.
pub fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let mut adults: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
    adults.sort_unstable();
    let fear = crime::seen_chance(world) * world.tribe.customs[culture::HARSHNESS];
    let mut known = Known::new(world, &adults);
    for &id in &adults {
        let Some(plan) = scheme(world, &adults, id, &known) else { continue };
        let ready = if plan.hired { AT_ARMS_LENGTH } else { 1.0 };
        if world.vice_rng.gen_bool((RATE * ready * plan.pull * (1.0 - 0.5 * fear)).clamp(0.0, 1.0) as f64) {
            attempt(world, &adults, id, &plan);
            known = Known::new(world, &adults);
        }
    }
}

/// Who would do it for pay, and the boss who sends them: one in reach whose gang has
/// nothing to do with the victim, or a head with followers who would be a boss for
/// it, or else anyone grasping enough. The strongest goes.
fn hireling(world: &World, adults: &[SimId], payer: SimId, victim: SimId) -> Option<(SimId, Option<SimId>)> {
    let could = |x: SimId| {
        let s = world.sim(x);
        x != payer
            && x != victim
            && !crate::living::is(world, x)
            && s.alive
            && !s.sits_out
            && !s.is_bound(world.month)
            && world.tribe.chief != Some(x)
            && !social::close_kin(s, world.sim(victim))
            && camp::within_reach(world, x, victim)
            && crime::bond(world, x, victim) < TIED
    };
    let strongest = |of: &mut dyn Iterator<Item = SimId>| {
        of.max_by(|&a, &b| world.sim(a).combat_power(world).total_cmp(&world.sim(b).combat_power(world)).then(b.cmp(&a)))
    };
    let guarded = guards::rules(world, victim);
    let same_home = |x: SimId| guarded && crime::liable(world, x) == crime::liable(world, payer);
    let own = bosses::gang_of(world, payer);
    for c in own.into_iter().chain(bosses::gangs(world, adults).into_iter().filter(|_| own.is_none())) {
        let boss = world.crews[c].leader;
        let pays = world.sim(victim).protector == Some(c as u32) || crews::of(world, victim) == Some(c);
        let deals = boss == payer || boss != victim && !pays && !same_home(boss) && camp::within_reach(world, payer, boss) && crime::bond(world, boss, victim) < TIED;
        if !deals || crate::living::is(world, boss) {
            continue;
        }
        let mut men = world.crews[c].members.iter().copied().filter(|&m| m != boss && adults.binary_search(&m).is_ok() && could(m) && (boss == payer || !same_home(m)));
        if let Some(man) = strongest(&mut men) {
            return Some((man, Some(boss)));
        }
    }
    let mut heads: Vec<SimId> = adults.iter().filter_map(|&x| world.sim(x).patron).filter(|&h| h != victim && adults.binary_search(&h).is_ok()).collect();
    heads.sort_unstable();
    heads.dedup();
    // Whoever leads people of that kind sees to it themselves.
    heads.sort_by_key(|&h| h != payer);
    for boss in heads {
        if boss != payer && (same_home(boss) || !camp::within_reach(world, payer, boss) || crime::bond(world, boss, victim) >= TIED) {
            continue;
        }
        if let Some(man) = strongest(&mut bosses::could_gather(world, adults, boss).into_iter().filter(|&m| could(m) && (boss == payer || !same_home(m)))) {
            return Some((man, Some(boss)));
        }
    }
    let mut loose = adults.iter().copied().filter(|&x| could(x) && !same_home(x) && crime::greed(world.sim(x)) > 0.0 && camp::within_reach(world, payer, x));
    strongest(&mut loose).map(|k| (k, None))
}

/// Someone who hates `victim` and can't get at them has them seen to, if they can pay for it and
/// there is anybody who would. Whether it was tried. They have thought of any guards already (see
/// `violence::violence_stage`).
pub(crate) fn have_done(world: &mut World, adults: &[SimId], id: SimId, victim: SimId) -> bool {
    if !on(world) || !affords(world, id, victim) || hireling(world, adults, id, victim).is_none() {
        return false;
    }
    attempt(world, adults, id, &Plan { victim, motive: Motive::Grudge, pull: 1.0, hired: true });
    true
}

/// Someone tries to murder `victim`, or has it tried.
fn attempt(world: &mut World, adults: &[SimId], id: SimId, plan: &Plan) {
    let Plan { victim, motive, hired, .. } = *plan;
    let (mut killer, mut behind) = (id, Vec::new());
    let price = PRICE * guards::price(world, victim);
    if hired {
        let Some((k, boss)) = hireling(world, adults, id, victim) else { return };
        killer = k;
        if let Some(b) = boss {
            let c = bosses::gang_of(world, b).unwrap_or_else(|| {
                let men = bosses::could_gather(world, adults, b);
                bosses::gather(world, b, &men, "to kill for pay")
            });
            bosses::busy(world, c);
            world.crews[c].jobs += 1;
        }
        let guarded = guards::rules(world, victim);
        let store = |w: &World, x| if guarded { crime::liable(w, x) } else { x };
        if let Some(b) = boss.filter(|&b| b != id) {
            let Some(paid) = worth::pay_from(world, id, store(world, id), b, price) else { return };
            worth::pay_off_from(world, b, store(world, b), k, (1.0 - BOSS_SHARE) * paid, None);
            behind.push(b);
        } else if boss.is_none() && worth::pay_from(world, id, store(world, id), k, price).is_none() {
            return;
        }
        behind.push(id);
        world.stats.murder.hired += 1;
        world.stats.murder.by_gangs += boss.is_some() as u32;
    }
    world.stats.murder.tried += 1;
    let k = world.sim(killer);
    let versed = tech::knows(k.knows, Tech::Physic) || tech::knows(k.knows, Tech::Herbalism) && k.skills[skills::HEALING] >= VERSED;
    let poison = versed && camp::same(world, killer, victim);
    let ruler = guards::rules(world, victim);
    // A ruler's fighters are among those who watch over them.
    let kept = |x: SimId| !ruler && x != killer && world.sim(x).retainer_of == Some(victim) && specialists::is_fighter(world.sim(x));
    let men = adults.iter().filter(|&&x| kept(x)).count();
    // A keeper of a house has a gang's people at the door, if there is one behind them.
    let keeps = vice::keeps_a_house(world, victim) && dunning::behind(world, victim).is_some_and(|c| world.sim(killer).crew != Some(c as u32));
    let men = men + if keeps { dunning::AT_THE_DOOR } else { 0 };
    let chance = BY_NIGHT + if poison { POISON } else { 0.0 } - (GUARD * men as f32).min(MOST_GUARD);
    let chance = if ruler {
        world.stats.guards.tried += 1;
        // Not those who are in on it.
        let mut apart = behind.clone();
        apart.push(killer);
        chance * guards::ward(world, victim, &apart).lets_by(poison)
    } else {
        chance
    };
    if !world.vice_rng.gen_bool(chance as f64) {
        world.stats.guards.stopped += ruler as u32;
        return foiled(world, killer, &behind, victim);
    }
    let mut suspected: Vec<(SimId, f32)> = gainers(world, victim).into_iter().map(|x| (x, GAINS)).collect();
    // So would those who owed them something.
    suspected.extend(world.tabs.iter().filter(|t| t.keeper == victim && adults.binary_search(&t.debtor).is_ok()).map(|t| (t.debtor, GAINS * t.owed / (t.owed + DEBT))));
    let was_chief = world.tribe.chief == Some(victim);
    let mark = world.chronicle.len();
    // Nobody knows yet who it was, but the chronicle does.
    world.kill_by(victim, DeathCause::Murder, None, None);
    crate::epithets::slain(world, victim, DeathCause::Murder, killer);
    world.sim_mut(killer).kills += 1;
    let tally = &mut world.stats.murder;
    tally.done[motive as usize] += 1;
    tally.poisoned += poison as u32;
    tally.chiefs += was_chief as u32;
    let how = if poison { "poisoned" } else { "murdered" };
    let (k, v) = (person(killer), person(victim));
    let text = match motive {
        Motive::Estate => {
            let whose = violence::relation(world, killer, victim).map_or(v.clone(), |r| format!("{r} {v}"));
            format!("{k} {how} {whose} for what would come to them")
        }
        Motive::Seat => format!("{k} {how} the chief, {v}, who stood in their way"),
        Motive::Purse => {
            let coin = std::mem::take(&mut world.sim_mut(victim).coin);
            money::take(world, victim, 1.0, killer);
            banking::move_marks(world, Holder::Person(victim), Holder::Person(killer), coin, Some(1.0));
            world.sim_mut(killer).coin += coin;
            world.stats.guilds.coin_looted += coin;
            format!("{k} {how} {v} for their purse")
        }
        Motive::Debt => {
            match world.sim(killer).marker.filter(|m| m.to == victim) {
                Some(m) => {
                    world.sim_mut(killer).marker = None;
                    format!("{k} {how} {v}, to whom they owed {:.1} months of food from a game", m.owed)
                }
                None => {
                    let owed = tabs::owes(world, killer).map_or(0.0, |t| t.1);
                    tabs::wipe(world, killer, victim);
                    format!("{k} {how} {v}, who kept the tavern where they owed {owed:.1} months of food")
                }
            }
        }
        Motive::Grudge => format!("{k} {how} {v}, whom {} hated and couldn't beat", person(id)),
        Motive::Rival => format!("{k} {how} {v}, a rival of {}", person(id)),
    };
    let text = match behind[..] {
        [boss, payer] => format!("{text}. {} had paid {} to see to it", person(payer), person(boss)),
        [payer] if world.sim(killer).crew.is_some() && world.sim(killer).crew == world.sim(payer).crew => format!("{text}, on the orders of {}", person(payer)),
        [payer] => format!("{text}, paid by {}", person(payer)),
        _ => text,
    };
    for g in world.sim_mut(id).grudges.iter_mut().filter(|g| g.against == victim) {
        g.weight = 0.0;
    }
    if let Some(e) = world.chronicle.get_mut(mark) {
        (e.text, e.rank) = (text, if was_chief { 3 } else { 2 });
    }
    let noise = if poison { SILENT } else { QUIET };
    inquest(world, adults, (killer, &behind), victim, (&suspected, noise), mark);
}

/// Someone is found dead, and their kin want to know who did it.
fn inquest(world: &mut World, adults: &[SimId], (killer, behind): (SimId, &[SimId]), victim: SimId, (suspected, noise): (&[(SimId, f32)], f32), mark: usize) {
    let found = guards::rules(world, victim) && guards::finds_out(world, victim, killer, behind, noise == SILENT);
    let (blamed, verdict) = crime::inquire(world, adults, killer, victim, found, noise, suspected);
    let Some(blamed) = blamed else {
        world.stats.murder.unsolved += 1;
        if let Some(e) = world.chronicle.get_mut(mark) {
            e.text += ". Nobody ever learned who did it";
        }
        return;
    };
    violence::mourn(world, victim, blamed, DeathCause::Murder);
    if blamed != killer
        && let Some(e) = world.chronicle.get_mut(mark)
    {
        e.text += &format!(". The blame fell on {}", person(blamed));
    }
    if let Some(v @ Verdict::Waiting(_)) = verdict {
        let others = behind.to_vec();
        v.then(world, move |world, verdict| {
            if verdict == Verdict::Convicted { solved(world, blamed, killer, victim, &others); }
        });
        return;
    }
    if verdict == Some(Verdict::Convicted) { solved(world, blamed, killer, victim, behind); }
}

fn solved(world: &mut World, blamed: SimId, killer: SimId, victim: SimId, behind: &[SimId]) {
    if blamed == killer {
        world.stats.murder.solved += 1;
    } else {
        world.stats.murder.wrong += 1;
    }
    for k in social::kin_of(world, victim) {
        crime::satisfied(world, k, blamed);
    }
    if blamed == killer {
        let mut caught = killer;
        for &x in behind {
            if !tells(world, caught, x, victim) {
                break;
            }
            violence::mourn(world, victim, x, DeathCause::Murder);
            crime::denounce(world, x, victim, Deed::Killing);
            caught = x;
        }
    }
}

/// Whether someone who was caught says who sent or paid them. They may have been
/// put to death for it, but not before they were asked.
fn tells(world: &mut World, caught: SimId, by: SimId, victim: SimId) -> bool {
    if !world.sim(by).alive {
        return false;
    }
    let harsh = world.tribe.customs[culture::HARSHNESS];
    let chance = (0.3 + 0.5 * harsh + guards::pressed(world, victim)) * (1.0 - 0.5 * world.sim(caught).t(Trait::Loyalty) / 100.0);
    let told = world.vice_rng.gen_bool(chance.clamp(0.0, 1.0) as f64);
    if told {
        world.stats.murder.given_away += 1;
        let text = format!("{}, caught for a murder, said {} was behind it", person(caught), person(by));
        world.chronicle(ChronicleKind::Blood, 1, world.tribe.id, text);
    }
    told
}

/// The victim woke up, or tasted something. They fight, and know who it was.
fn foiled(world: &mut World, killer: SimId, behind: &[SimId], victim: SimId) {
    world.stats.murder.failed += 1;
    let held = combat::duel_with_backing(&world.sims[victim as usize], 0.0, &world.sims[killer as usize], 0.0, &mut world.vice_rng);
    let (k, v, tribe) = (person(killer), person(victim), world.tribe.id);
    if held && world.vice_rng.gen_bool(IN_DEFENCE) {
        world.stats.murder.killed_in_defence += 1;
        guards::fell(world, killer, guards::End::Attacking);
        world.kill_by(killer, DeathCause::Violence, Some(victim), None);
        if let Some(e) = world.chronicle.last_mut() {
            (e.text, e.rank) = (format!("{v} killed {k}, who had come to murder them"), 1);
        }
        return;
    }
    let hurt = if held { killer } else { victim };
    let until = world.month + 1 + crime::BEATEN_MONTHS;
    world.sim_mut(hurt).beaten_until = until;
    world.chronicle(ChronicleKind::Blood, 1, tribe, format!("{k} tried to murder {v}, who lived"));
    violence::resent(world, victim, killer, TRIED, Cause::Attempt);
    let verdict = crime::denounce(world, killer, victim, Deed::Attempt);
    if let Verdict::Waiting(_) = verdict {
        let others = behind.to_vec();
        verdict.then(world, move |world, v| {
            if v == Verdict::Convicted { caught_trying(world, victim, killer, &others); }
        });
    } else if verdict == Verdict::Convicted {
        caught_trying(world, victim, killer, behind);
    }
}

fn caught_trying(world: &mut World, victim: SimId, killer: SimId, behind: &[SimId]) {
    crime::satisfied(world, victim, killer);
    let mut caught = killer;
    for &x in behind {
        if !tells(world, caught, x, victim) {
            break;
        }
        violence::resent(world, victim, x, TRIED, Cause::Attempt);
        crime::denounce(world, x, victim, Deed::Attempt);
        caught = x;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bosses::tests::world;
    use crate::vice::Marker;

    /// Does `check` hold for this many of some tries, each in a world of its own?
    fn times(n: u64, mut tried: impl FnMut(u64) -> bool) -> usize {
        (0..n).filter(|&seed| tried(seed)).count()
    }

    fn plan(victim: SimId, motive: Motive, hired: bool) -> Plan {
        Plan { victim, motive, pull: 1.0, hired }
    }

    fn scheme_of(w: &mut World, adults: &[SimId], id: SimId) -> Option<Plan> {
        let known = Known::new(w, adults);
        scheme(w, adults, id, &known)
    }

    #[test]
    fn whoever_is_played_neither_plots_nor_takes_a_price_for_a_life() {
        let (mut w, m) = world(12, 1);
        bosses::enlist(&mut w, m[0], &m[1..5], 0.0);
        let (payer, foe) = (m[6], m[7]);
        w.sim_mut(payer).store = 10.0;
        w.sim_mut(payer).traits.set(Trait::Strength, 10.0);
        violence::resent(&mut w, payer, foe, 0.9, Cause::Beaten);
        assert!(scheme_of(&mut w, &m, payer).is_some());
        crate::living::play_here(&mut w, payer);
        assert!(scheme_of(&mut w, &m, payer).is_none());
        let (man, boss) = hireling(&w, &m, payer, foe).unwrap();
        assert_eq!(boss, Some(m[0]));
        crate::living::play_here(&mut w, man);
        assert!(hireling(&w, &m, payer, foe).is_none_or(|h| h.0 != man));
        crate::living::play_here(&mut w, m[0]);
        assert!(hireling(&w, &m, payer, foe).is_none_or(|h| h.1 != boss));
    }

    #[test]
    fn only_the_grasping_think_of_an_inheritance() {
        let (mut w, m) = world(8, 1);
        let (heir, rich) = (m[5], m[6]);
        w.sim_mut(heir).mother = Some(rich);
        w.sim_mut(rich).children = vec![heir];
        w.sim_mut(heir).traits.set(Trait::KinPreference, 10.0);
        w.sim_mut(rich).grain = 30.0;
        assert!(scheme_of(&mut w, &m, heir).is_none(), "someone ordinary has no such thoughts");
        w.sim_mut(heir).traits.set(Trait::Ambition, 95.0);
        w.sim_mut(heir).traits.set(Trait::Generosity, 5.0);
        let p = scheme_of(&mut w, &m, heir).expect("a scheme");
        assert_eq!((p.victim, p.motive), (rich, Motive::Estate));
        let cold = p.pull;
        w.sim_mut(heir).traits.set(Trait::KinPreference, 100.0);
        assert!(scheme_of(&mut w, &m, heir).is_none_or(|p| p.pull < 0.2 * cold), "nor does someone who loves their mother");
    }

    #[test]
    fn a_hit_goes_through_a_crime_boss_who_sends_one_of_the_gang() {
        let (mut w, m) = world(12, 1);
        let c = bosses::enlist(&mut w, m[0], &m[1..5], 0.0);
        let (payer, foe) = (m[6], m[7]);
        w.sim_mut(payer).store = 10.0;
        w.sim_mut(payer).traits.set(Trait::Strength, 10.0);
        violence::resent(&mut w, payer, foe, 0.9, Cause::Beaten);
        let p = scheme_of(&mut w, &m, payer).expect("a scheme");
        assert_eq!((p.victim, p.motive, p.hired), (foe, Motive::Grudge, true));
        let (killer, gang) = hireling(&w, &m, payer, foe).expect("someone to do it");
        assert!(gang == Some(m[0]) && bosses::gang_of(&w, m[0]) == Some(c) && m[1..5].contains(&killer), "the boss stays home");
        let had = w.sim(m[0]).store;
        attempt(&mut w, &m, payer, &p);
        assert!(w.sim(payer).store <= 10.0 - PRICE + 1e-4 && w.sim(m[0]).store > had, "the boss was paid");
        assert_eq!((w.stats.murder.tried, w.stats.murder.hired, w.stats.murder.by_gangs), (1, 1, 1));
        // Nobody harms those who pay them.
        w.sim_mut(foe).protector = Some(c as u32);
        assert!(hireling(&w, &m, payer, foe).is_none_or(|h| h.1.is_none()));
    }

    #[test]
    fn a_grasping_head_becomes_a_crime_boss_for_the_pay() {
        let (mut w, m) = world(12, 1);
        let (payer, foe) = (m[6], m[7]);
        w.sim_mut(payer).store = 10.0;
        assert_eq!(hireling(&w, &m, payer, foe).map(|h| h.1), Some(Some(m[0])));
        attempt(&mut w, &m, payer, &plan(foe, Motive::Grudge, true));
        let c = bosses::gang_of(&w, m[0]).expect("a gang");
        assert!(w.crews[c].members.len() == 5 && w.crews[c].jobs == 1 && w.stats.murder.by_gangs == 1);
        // Not without anyone to send.
        let (mut w, m) = world(12, 1);
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 50.0);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 50.0);
        assert!(hireling(&w, &m, payer, foe).is_none_or(|h| h.1.is_none()));
    }

    #[test]
    fn nobody_is_sent_for_a_guarded_ruler_at_the_usual_price() {
        let (mut w, m) = world(12, 1);
        (w.cfg.guards, w.tribe.chief) = (true, Some(m[9]));
        let (payer, ruler) = (m[6], m[9]);
        w.sim_mut(ruler).store = 40.0;
        w.sim_mut(ruler).children = vec![m[7], m[8]];
        w.month = 120;
        for x in [m[7], m[8]] {
            w.sim_mut(x).father = Some(ruler);
        }
        let asks = PRICE * guards::price(&w, ruler);
        assert!(asks > 1.4 * PRICE && hireling(&w, &m, payer, ruler).is_some(), "{asks}");
        w.sim_mut(payer).store = 2.0 * PRICE + 0.5;
        let (vice, luck) = (w.vice_rng.clone(), w.guards_rng.clone());
        assert!(!have_done(&mut w, &m, payer, ruler));
        assert_eq!((w.stats.murder.tried, w.stats.murder.hired, w.stats.guards.tried), (0, 0, 0));
        assert!(w.vice_rng == vice && w.guards_rng == luck && w.sim(payer).store == 2.0 * PRICE + 0.5 && w.crews.is_empty(), "nothing came of it");
        assert!(affords(&w, payer, m[10]), "anyone else they could pay for");
        w.sim_mut(payer).store = 2.0 * asks + 0.1;
        assert!(have_done(&mut w, &m, payer, ruler));
        assert_eq!((w.stats.murder.tried, w.stats.murder.hired, w.stats.guards.tried), (1, 1, 1));
    }

    #[test]
    fn whoever_hires_against_a_ruler_can_pay_from_home_but_not_their_own_spouse() {
        let (mut w, m) = world(12, 1);
        (w.cfg.household_stores, w.cfg.guards, w.cfg.recourse) = (true, true, false);
        let (payer, husband, ruler) = (m[6], m[7], m[9]);
        w.tribe.chief = Some(ruler);
        w.sim_mut(payer).sex = crate::sim::Sex::Female;
        w.sim_mut(husband).sex = crate::sim::Sex::Male;
        crate::marriage::marry(&mut w, husband, payer);
        let price = PRICE * guards::price(&w, ruler);
        w.sim_mut(husband).store = 2.0 * price;
        for &id in &m {
            w.sim_mut(id).traits.set(Trait::Generosity, if id == husband { 0.0 } else { 100.0 });
        }
        assert!(!have_done(&mut w, &m, payer, ruler), "cannot hire their own spouse for free");
        assert_eq!((w.stats.murder.hired, w.sim(husband).store), (0, 2.0 * price));
        let outsider = m[8];
        w.sim_mut(outsider).traits.set(Trait::Generosity, 0.0);
        assert!(have_done(&mut w, &m, payer, ruler));
        assert_eq!(w.stats.murder.hired, 1);
        assert_eq!((w.sim(payer).store, w.sim(husband).store, w.sim(outsider).store), (0.0, price, price));
    }

    #[test]
    fn a_boss_and_whoever_paid_them_may_be_given_away() {
        let mut named = 0;
        let mut dead = 0;
        for seed in 0..60 {
            let (mut w, m) = world(12, seed);
            w.vice_rng = rand::SeedableRng::seed_from_u64(seed);
            bosses::enlist(&mut w, m[0], &m[1..5], 0.0);
            w.tribe.chief = Some(m[9]);
            w.tribe.customs[culture::HARSHNESS] = 0.9;
            w.tribe.cohesion = 1.0;
            for &x in &m[..11] {
                w.sim_mut(x).patron = w.sim(x).patron.or(Some(m[9])).filter(|&p| p != x);
                w.sim_mut(x).traits.set(Trait::Loyalty, 0.0);
            }
            w.sim_mut(m[6]).grain = 10.0;
            attempt(&mut w, &m, m[6], &plan(m[7], Motive::Grudge, true));
            named += w.stats.murder.given_away;
            dead += w.stats.murder.done[Motive::Grudge as usize];
            assert_eq!(w.stats.murder.done.iter().sum::<u32>() + w.stats.murder.failed, 1);
        }
        assert!(named > 3 && dead > 20, "{named} named, {dead} dead");
    }

    #[test]
    fn a_murder_for_a_purse_takes_the_purse() {
        let took = times(40, |seed| {
            let (mut w, m) = world(8, seed);
            w.vice_rng = rand::SeedableRng::seed_from_u64(seed);
            w.sim_mut(m[6]).coin = 5.0;
            attempt(&mut w, &m, m[5], &plan(m[6], Motive::Purse, false));
            let all: f32 = w.sims.iter().map(|s| s.coin).sum();
            assert!((all - 5.0).abs() < 1e-4, "coin goes nowhere else");
            w.sim(m[5]).coin == 5.0 && !w.sim(m[6]).alive && w.sim(m[6]).death == Some(DeathCause::Murder)
        });
        assert!((15..=35).contains(&took), "{took}");
    }

    #[test]
    fn a_debt_dies_with_whoever_it_was_owed_to() {
        let (mut w, m) = world(8, 1);
        w.sim_mut(m[5]).marker = Some(Marker { to: m[6], owed: 6.0, since: 0 });
        let p = scheme_of(&mut w, &m, m[5]).expect("a scheme");
        assert_eq!((p.victim, p.motive), (m[6], Motive::Debt));
        while w.sim(m[6]).alive && w.sim(m[5]).alive {
            attempt(&mut w, &m, m[5], &p);
        }
        assert!(w.sim(m[6]).alive || w.sim(m[5]).marker.is_none());
    }

    #[test]
    fn an_innkeeper_with_a_gang_or_a_judge_behind_them_is_harder_to_be_rid_of() {
        let new = |seed| {
            let (mut w, m) = world(12, seed);
            w.vice_rng = rand::SeedableRng::seed_from_u64(seed);
            let c = bosses::enlist(&mut w, m[0], &m[1..5], 0.0);
            w.tabs.push(tabs::Tab { debtor: m[7], keeper: m[6], owed: 4.0, since: 0, word: None });
            w.houses.push(vice::House { trade: vice::Trade::Tavern, keeper: m[6], tribe: w.tribe.id, cell: 0, opened: 0, closed: None, takings: 0.0, last: 0 });
            (w, m, c)
        };
        let (mut w, m, c) = new(1);
        let p = scheme_of(&mut w, &m, m[7]).expect("a scheme");
        assert_eq!((p.victim, p.motive), (m[6], Motive::Debt));
        w.tabs[0].owed = 0.5;
        assert!(scheme_of(&mut w, &m, m[7]).is_none(), "nobody kills for the price of a few beers");
        w.tabs[0].owed = 4.0;
        w.sim_mut(m[6]).protector = Some(c as u32);
        let guarded = scheme_of(&mut w, &m, m[7]).expect("a scheme").pull;
        assert!((guarded - dunning::DARES * p.pull).abs() < 1e-5);
        w.tabs[0].word = Some(true);
        assert!(scheme_of(&mut w, &m, m[7]).is_none(), "everybody knows, so it would be owed all the same");
        // The men at the door stop some of those who try, and debtors are suspected.
        let killed = |paid: bool| {
            times(200, |seed| {
                let (mut w, m, c) = new(seed);
                w.sim_mut(m[6]).protector = paid.then_some(c as u32);
                attempt(&mut w, &m, m[7], &plan(m[6], Motive::Debt, false));
                !w.sim(m[6]).alive && w.stats.murder.done[Motive::Debt as usize] == 1
            })
        };
        let (open, guarded) = (killed(false), killed(true));
        assert!(guarded + 12 < open, "{open} {guarded}");
    }

    #[test]
    fn whoever_gains_by_a_death_is_suspected() {
        let mut blamed = 0;
        for seed in 0..60 {
            let (mut w, m) = world(8, seed);
            w.tribe.cohesion = 0.0;
            // The husband didn't do it.
            w.sim_mut(m[6]).partner = Some(m[7]);
            w.sim_mut(m[7]).partner = Some(m[6]);
            assert_eq!(gainers(&w, m[6]), [m[7]]);
            w.kill_by(m[6], DeathCause::Murder, None, None);
            let (who, _) = crime::inquire(&mut w, &m, m[5], m[6], false, SILENT, &[(m[7], GAINS)]);
            blamed += (who == Some(m[7])) as u32;
        }
        assert!(blamed > 20, "{blamed}");
    }
}
