//! Spies and informants: those who sell what they hear, and those who buy it.
//!
//! A chief who does not trust a neighbour wants to know what is said there, and
//! someone there will tell, for a price: whoever is deep in debt over a game,
//! sore at their own chief, poor and grasping, or of the chief's own speech among
//! foreigners. A go-between finds them where strangers come, in a tavern or at
//! a market, or among their own kind. A gang boss wants ears close to the chief, and the chief
//! wants a mouth inside the gang: a member with a grudge against the boss.
//!
//! What they hear changes what happens. A people warned of a raid or a war turns
//! out to meet it; a spy inside a besieged town may open its gate at night; a boss
//! told that people are coming has the whole gang waiting, and a chief who knows
//! when the boss will be alone goes then. Now and then a spy carries off a
//! learned craft that the masters there keep to themselves.
//!
//! Every month an informant may be found out: sooner where they meet a go-between
//! who speaks otherwise, where the chief is well watched over, or in a crowded
//! tavern, and later if they are clever. Whoever is caught is punished as custom
//! has it, or, by a shrewd chief, bought instead, and then tells the old master
//! nothing true and the new one everything. An informant who is not paid, or
//! cares more for gain than for anyone, may sell out of their own accord. Those a
//! gang finds out seldom live.
//!
//! Everything here draws from `World::spies_rng`. `--no-spies` turns it all off.

use crate::bosses;
use crate::camp::NO_CAMP;
use crate::crews;
use crate::crime;
use crate::culture;
use crate::eras;
use crate::genes::Trait;
use crate::guards;
use crate::intertribal;
use crate::sim::{DeathCause, Sim, SimId};
use crate::social;
use crate::tech::{self, Tech};
use crate::trade;
use crate::vice::{self, Trade};
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;

/// Relation below which a chief wants eyes among a neighbour.
const WARY: f32 = -0.05;
/// Monthly chance that a chief with every reason to finds someone willing, and the
/// same for a boss or a chief at home.
const SEEK: f32 = 0.1;
const SEEK_AT_HOME: f32 = 0.04;
/// What a master must have before they start paying anyone, and what they pay a month.
const MEANS: f32 = 2.0;
const WAGE: f32 = 0.1;
/// Months an informant goes on unpaid before they give it up.
const UNPAID: u32 = 6;
/// What draws someone to it: each month of food owed over a game, up to the most
/// that counts, grievance, wanting more than they owe anyone, and speaking as the
/// master does among those who don't.
const DEBT: f32 = 0.3;
const MOST_DEBT: f32 = 3.0;
const SORE: f32 = 0.5;
const GREED: f32 = 0.5;
const KINDRED: f32 = 0.3;
/// Chance that an informant hears of what is planned, what being close to the
/// leader or going along does for it, and what a tavern where they live does.
const HEARS: f32 = 0.4;
const CLOSE: f32 = 2.5;
const TAVERN_EARS: f32 = 1.6;
/// How much more of a people turns out when they knew it was coming.
const WARNED: f32 = 1.35;
/// Monthly chance that a spy inside a besieged town opens a gate, and what hunger
/// there adds.
const GATE: f64 = 0.15;
/// Chance that a boss's informant gets word to the boss in time.
const TIP: f32 = 0.5;
/// Share of a gang that turns out when the chief knew when to come.
const CAUGHT_ALONE: f64 = 0.5;
/// Monthly chance that an informant is found out, and what makes it likelier:
/// living among those who speak otherwise, a go-between who does, a well
/// watched ruler, a crowded tavern; and what a clever head is worth against it.
const FOUND_OUT: f32 = 0.008;
const FOREIGN: f32 = 2.0;
const ACCENT: f32 = 1.5;
const WATCHED: f32 = 2.0;
const CROWDED: f32 = 1.3;
const CLEVER: f32 = 0.6;
/// Monthly chance that someone who cares nothing for anyone sells out their master,
/// and how much likelier when unpaid.
const SELLS_OUT: f32 = 0.004;
const UNPAID_SELLS: f32 = 4.0;
/// Chance that a chief who has caught a spy buys them instead, for a clever chief.
const BOUGHT: f32 = 0.5;
/// Severity from which a spy who is caught is put to death, or driven out, and how
/// far a sentence goes either way.
const DEATH: f32 = 0.7;
const EXILE: f32 = 0.4;
const LEEWAY: f32 = 0.2;
/// What a spy found out does between their people and those they spied on, and
/// more if they were put to death.
const CRISIS: f32 = 0.12;
const BLOOD: f32 = 0.12;
/// Chance that a gang kills someone who sold it out.
const GANG_KILLS: f64 = 0.6;
/// Monthly chance that a spy who knows a learned craft their master's people lack
/// passes it on, for the cleverest.
const STEALS: f32 = 0.01;

/// Who an informant works for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Work {
    /// The chief of another people.
    Abroad,
    /// A gang boss, among those close to the chief.
    ForBoss,
    /// The chief, inside this gang.
    InGang(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Agent {
    pub who: SimId,
    pub master: SimId,
    pub work: Work,
    /// The tribe they live in, and tell of, and the one whose chief they tell abroad.
    pub host: u32,
    pub from: u32,
    pub since: u32,
    pub unpaid: u32,
    /// Whether the chief there has bought them, so that they tell their master nothing true.
    pub turned: bool,
}

#[derive(Clone, Debug, Default)]
pub struct State {
    pub(crate) agents: Vec<Agent>,
}

/// What came of it, over a run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// Informants taken on by chiefs of other peoples, by bosses and by chiefs at home.
    pub abroad: u32,
    pub for_bosses: u32,
    pub in_gangs: u32,
    /// Peoples warned of an attack, gates opened, bosses told in time, and gangs
    /// caught short.
    pub warned: u32,
    pub gates: u32,
    pub tipped: u32,
    pub caught_short: u32,
    /// Learned crafts carried off.
    pub stolen: u32,
    /// Informants found out, and what became of them.
    pub exposed: u32,
    pub executed: u32,
    pub driven_out: u32,
    pub bought: u32,
    /// Those who sold out of their own accord, and those who gave it up unpaid.
    pub sold_out: u32,
    pub quit: u32,
    pub wages: f32,
}

/// What there is at the end of a year.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Year {
    pub tally: Tally,
    pub working: u32,
    pub abroad: u32,
    pub turned: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.spies
}

fn lives(world: &World, id: SimId) -> bool {
    world.sim(id).alive
}

fn chief_of(world: &World, t: usize) -> Option<SimId> {
    world.tribes[t].chief.filter(|&c| lives(world, c))
}

/// Whether someone is free to take it on, and isn't already.
fn could(world: &World, s: &Sim) -> bool {
    s.alive && s.is_adult() && !s.is_bound(world.month) && vice::of_age(s) && !world.spies.agents.iter().any(|a| a.who == s.id)
}

fn tavern_at(world: &World, tribe: u32, cell: usize) -> bool {
    world.houses.iter().any(|h| h.closed.is_none() && h.trade == Trade::Tavern && h.cell == cell && h.tribe == tribe)
}

fn grudge(s: &Sim, against: SimId) -> f32 {
    s.grudges.iter().filter(|g| g.against == against).map(|g| g.weight).fold(0.0, f32::max)
}

/// Whether someone speaks as the master does, where those around them don't.
fn kindred(world: &World, s: &Sim, master: SimId, ruler: Option<SimId>) -> bool {
    world.cfg.tongues && s.tongue == world.sim(master).tongue && ruler.is_none_or(|r| world.sim(r).tongue != s.tongue)
}

/// How ready someone is to sell what they hear to `master`, 0 to 1: debt, grievance,
/// a grudge against whoever they would tell on, greed and speech, the more the
/// poorer they are.
fn willing(world: &World, s: &Sim, master: SimId, against: Option<SimId>, ruler: Option<SimId>) -> f32 {
    let debt = s.marker.as_ref().map_or(0.0, |m| m.owed * if m.to == master { 2.0 } else { 1.0 });
    let greed = ((s.t(Trait::Ambition) - s.t(Trait::Loyalty)) / 100.0).max(0.0);
    let sore = against.map_or(0.0, |x| grudge(s, x));
    let speech = if kindred(world, s, master, ruler) { KINDRED } else { 0.0 };
    let poor = 1.0 / (1.0 + crime::wealth(world, s.id).max(0.0));
    ((DEBT * debt.min(MOST_DEBT) + SORE * s.grievance.clamp(0.0, 1.0) + sore + GREED * greed + speech) * (0.5 + 0.5 * poor)).min(1.0)
}

/// The most willing of some people, who has to be worth asking.
fn likeliest(world: &World, among: impl Iterator<Item = SimId>, master: SimId, against: Option<SimId>, ruler: Option<SimId>) -> Option<(SimId, f32)> {
    if crate::living::is(world, master) { return None; }
    among
        .filter(|&id| !crate::living::is(world, id))
        .map(|id| (id, willing(world, world.sim(id), master, against, ruler)))
        .filter(|x| x.1 > 0.0)
        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
}

fn take_on(world: &mut World, who: SimId, master: SimId, work: Work, host: u32) {
    let from = world.sim(master).tribe;
    world.spies.agents.push(Agent { who, master, work, host, from, since: world.month, unpaid: 0, turned: false });
    let t = &mut world.stats.spies;
    match work {
        Work::Abroad => t.abroad += 1,
        Work::ForBoss => t.for_bosses += 1,
        Work::InGang(_) => t.in_gangs += 1,
    }
    if work == Work::Abroad && t.abroad == 1 {
        let home = world.sim(master).tribe;
        let text = format!("{} of the {} began to sell what was said there to {}, chief of the {}, the first spy anyone kept", person(who), people(host), person(master), people(home));
        world.chronicle(ChronicleKind::War, 2, host, text);
    }
}

/// A month of it. All tribes must be in their places.
pub(crate) fn month(world: &mut World) {
    upkeep(world);
    for i in (0..world.spies.agents.len()).rev() {
        found_out(world, i);
    }
    steal(world);
    abroad(world);
    if world.cfg.bosses {
        underworld(world);
    }
}

/// Masters pay; informants who have nothing more to tell, or no master to tell it to, stop.
fn upkeep(world: &mut World) {
    let agents = std::mem::take(&mut world.spies.agents);
    let mut kept = Vec::with_capacity(agents.len());
    for mut a in agents {
        let host = world.tribe_index(a.host);
        // A new chief takes over the old one's informants, if they will go on with it.
        let heir = match a.work {
            Work::Abroad => world.tribe_index(a.from).and_then(|m| chief_of(world, m)),
            Work::ForBoss => Some(a.master),
            Work::InGang(_) => host.and_then(|t| chief_of(world, t)),
        };
        let Some(master) = heir.filter(|&m| lives(world, m) && m != a.who) else { continue };
        if master != a.master && a.turned {
            continue;
        }
        a.master = master;
        let still = lives(world, a.who) && host.is_some_and(|t| world.tribes[t].members.contains(&a.who)) && match a.work {
            Work::Abroad => world.sim(master).tribe == a.from && a.from != a.host,
            Work::ForBoss => bosses::gang_of(world, master).is_some() && world.sim(master).tribe == a.host,
            Work::InGang(c) => {
                let gang = &world.crews[c as usize];
                gang.ended.is_none() && gang.run && gang.leader != a.who && gang.leader != master && gang.members.contains(&a.who)
            }
        };
        if !still {
            continue;
        }
        let store = crime::liable(world, a.master);
        let paid = if crime::wealth(world, store).max(world.sim(a.master).grain) > 0.0 { crime::pay_food(world, a.master, store, a.who, WAGE) } else { 0.0 };
        world.stats.spies.wages += paid;
        a.unpaid = if paid >= 0.5 * WAGE { 0 } else { a.unpaid + 1 };
        if a.unpaid > UNPAID {
            world.stats.spies.quit += 1;
            continue;
        }
        kept.push(a);
    }
    world.spies.agents = kept;
}

/// Chiefs who don't trust a neighbour look for someone there to tell them what is said.
fn abroad(world: &mut World) {
    for m in 0..world.tribes.len() {
        let Some(chief) = chief_of(world, m).filter(|_| world.tribes[m].outcast.is_none()) else { continue };
        if crime::means(world, chief) < MEANS {
            continue;
        }
        let id = world.tribes[m].id;
        let c = world.sim(chief);
        let shrewd = (0.5 + c.t(Trait::Ambition) / 100.0) * (0.5 + c.t(Trait::Intelligence) / 100.0);
        for t in intertribal::neighbours_of(world, m) {
            let host = world.tribes[t].id;
            let fear = (WARY - world.relation(id, host)).min(1.0);
            if fear <= 0.0 || world.tribes[t].outcast.is_some() || world.spies.agents.iter().any(|a| a.master == chief && a.host == host) {
                continue;
            }
            let ruler = chief_of(world, t);
            // A go-between finds them where strangers come, or among their own kind.
            let met = |x: &SimId| {
                let s = world.sim(*x);
                let crossroads = tavern_at(world, host, s.camp) || trade::on(world) && s.camp != NO_CAMP && trade::is_market(world, s.camp);
                Some(*x) != ruler && could(world, s) && (crossroads || kindred(world, s, chief, ruler))
            };
            let Some((who, ready)) = likeliest(world, world.tribes[t].members.iter().copied().filter(met), chief, ruler, ruler) else { continue };
            if world.spies_rng.gen_bool((SEEK * fear * shrewd * ready).clamp(0.0, 1.0) as f64) {
                take_on(world, who, chief, Work::Abroad, host);
            }
        }
    }
}

/// A boss wants ears close to the chief, and the chief a mouth inside the gang.
fn underworld(world: &mut World) {
    for c in 0..world.crews.len() {
        let (boss, run, ended) = (world.crews[c].leader, world.crews[c].run, world.crews[c].ended);
        if !run || ended.is_some() || !lives(world, boss) {
            continue;
        }
        let Some(t) = world.tribe_index(world.sim(boss).tribe) else { continue };
        let Some(chief) = chief_of(world, t).filter(|&x| x != boss) else { continue };
        let host = world.tribes[t].id;
        let has = |world: &World, master: SimId, work: Work| world.spies.agents.iter().any(|a| a.master == master && a.work == work);
        if !has(world, boss, Work::ForBoss) && crime::means(world, boss) >= MEANS {
            let ch = world.sim(chief);
            let near = |x: &SimId| {
                let s = world.sim(*x);
                *x != chief && crews::of(world, *x) != Some(c) && could(world, s) && s.camp == ch.camp
                    && (social::close_kin(s, ch) || s.patron == Some(chief) || s.retainer_of == Some(chief))
            };
            if let Some((who, ready)) = likeliest(world, world.tribes[t].members.iter().copied().filter(near), boss, Some(chief), None) {
                let sly = 0.5 + world.sim(boss).t(Trait::Intelligence) / 100.0;
                if world.spies_rng.gen_bool((SEEK_AT_HOME * sly * ready).clamp(0.0, 1.0) as f64) {
                    take_on(world, who, boss, Work::ForBoss, host);
                }
            }
        }
        let work = Work::InGang(c as u32);
        if !has(world, chief, work) && crime::means(world, chief) >= MEANS {
            let inside = |x: &SimId| *x != boss && *x != chief && could(world, world.sim(*x));
            let gang = world.crews[c].members.clone();
            if let Some((who, ready)) = likeliest(world, gang.into_iter().filter(inside), chief, Some(boss), None) {
                let shrewd = 0.5 + world.sim(chief).t(Trait::Intelligence) / 100.0;
                if world.spies_rng.gen_bool((SEEK_AT_HOME * shrewd * ready).clamp(0.0, 1.0) as f64) {
                    take_on(world, who, chief, work, host);
                }
            }
        }
    }
}

/// Whoever an informant would be found out by: the chief there, or the boss they tell on.
// A fight or a move can come between payday and the news.
fn in_place(world: &World, a: &Agent) -> bool {
    lives(world, a.who) && world.sim(a.who).tribe == a.host && lives(world, a.master) && world.sim(a.master).tribe == a.from
}

fn watcher(world: &World, a: &Agent) -> Option<SimId> {
    match a.work {
        Work::Abroad | Work::ForBoss => world.tribe_index(a.host).and_then(|t| chief_of(world, t)).filter(|&c| c != a.who && c != a.master),
        Work::InGang(c) => Some(world.crews[c as usize].leader).filter(|&b| lives(world, b)),
    }
}

/// Monthly chance that an informant is found out.
fn exposure(world: &World, a: &Agent, by: SimId) -> f32 {
    let s = world.sim(a.who);
    let mut risk = FOUND_OUT * (1.0 - CLEVER * s.t(Trait::Intelligence) / 100.0);
    if a.work == Work::Abroad && world.cfg.tongues {
        if s.tongue != world.sim(by).tongue {
            risk *= FOREIGN;
        }
        if world.sim(a.master).tongue != world.sim(by).tongue {
            risk *= ACCENT;
        }
    }
    if !matches!(a.work, Work::InGang(_)) && guards::on(world) {
        risk *= 1.0 + WATCHED * guards::ward(world, by, &[a.who]).kept_off;
    }
    if tavern_at(world, a.host, s.camp) {
        risk *= CROWDED;
    }
    risk
}

/// An informant may sell out their master, or be found out.
fn found_out(world: &mut World, i: usize) {
    let a = world.spies.agents[i];
    if !in_place(world, &a) { return; }
    let Some(by) = watcher(world, &a) else { return };
    // Someone who cares for nobody goes to the other side for more.
    let s = world.sim(a.who);
    let greed = ((s.t(Trait::Ambition) - s.t(Trait::Loyalty)) / 100.0).max(0.0);
    let need = if a.unpaid > 0 { UNPAID_SELLS } else { 1.0 };
    if a.work == Work::Abroad && !a.turned && world.spies_rng.gen_bool((SELLS_OUT * greed * need).clamp(0.0, 1.0) as f64) {
        world.spies.agents[i].turned = true;
        world.stats.spies.sold_out += 1;
        let home = world.sim(a.master).tribe;
        let text = format!("{} of the {} went to {} and told everything of {} of the {}, who had paid them to spy", person(a.who), people(a.host), person(by), person(a.master), people(home));
        world.chronicle(ChronicleKind::War, 1, a.host, text);
        return;
    }
    if a.turned || !world.spies_rng.gen_bool(exposure(world, &a, by).clamp(0.0, 1.0) as f64) {
        return;
    }
    world.stats.spies.exposed += 1;
    match a.work {
        Work::InGang(_) => sold_out_gang(world, i, by),
        Work::Abroad | Work::ForBoss => caught(world, i, by),
    }
}

/// A gang deals with someone who told the chief about it.
fn sold_out_gang(world: &mut World, i: usize, boss: SimId) {
    let a = world.spies.agents.remove(i);
    if world.spies_rng.gen_bool(GANG_KILLS) {
        world.stats.spies.executed += 1;
        world.kill_by(a.who, DeathCause::Violence, Some(boss), Some("by their own gang, for telling the chief about it".into()));
    } else {
        world.sim_mut(a.who).beaten_until = world.month + 1 + crime::BEATEN_MONTHS;
        crate::violence::resent(world, a.who, boss, 0.4, crate::violence::Cause::Beaten);
        // Out of the gang, and lucky to be.
        crews::leave(world, a.who);
    }
}

/// The chief deals with someone found selling word, to a boss or to another people.
fn caught(world: &mut World, i: usize, chief: SimId) {
    let a = world.spies.agents[i];
    let Some(t) = world.tribe_index(a.host) else { return };
    let s = world.sim(a.who);
    let (greed, infamy) = (((s.t(Trait::Ambition) - s.t(Trait::Loyalty)) / 100.0).max(0.0), s.infamy);
    let shrewd = world.sim(chief).t(Trait::Intelligence) / 100.0;
    let home = world.sim(a.master).tribe;
    if a.work == Work::Abroad && world.spies_rng.gen_bool((BOUGHT * shrewd * (0.3 + greed)).clamp(0.0, 1.0) as f64) {
        world.spies.agents[i].turned = true;
        world.stats.spies.bought += 1;
        let text = format!("{}, chief of the {}, found out {} spying for the {} and paid them to tell their master lies", person(chief), people(a.host), person(a.who), people(home));
        world.chronicle(ChronicleKind::War, 1, a.host, text);
        return;
    }
    world.spies.agents.remove(i);
    let severity = world.tribes[t].customs[culture::HARSHNESS] + 0.3 * infamy + world.spies_rng.gen_range(-LEEWAY..=LEEWAY);
    let whom = if a.work == Work::Abroad { format!("the {}", people(home)) } else { person(a.master) };
    let s = world.sim_mut(a.who);
    s.convictions += 1;
    s.infamy = s.infamy.max(0.3);
    let done = if severity >= DEATH {
        world.stats.spies.executed += 1;
        world.kill_by(a.who, DeathCause::Punishment, Some(chief), Some(format!("for spying for {whom}")));
        "was put to death"
    } else if severity >= EXILE {
        world.stats.spies.driven_out += 1;
        if !world.exiles.iter().any(|x| x.0 == a.who) {
            world.exiles.push((a.who, a.host));
        }
        "was driven out"
    } else {
        world.sim_mut(a.who).beaten_until = world.month + 1 + crime::BEATEN_MONTHS;
        "was beaten"
    };
    if a.work == Work::Abroad {
        let killed = severity >= DEATH;
        world.shift_relation(a.host, home, -(CRISIS + if killed { BLOOD } else { 0.0 }));
        let text = format!("{} of the {} was found to be spying for {}, chief of the {}, and {done}", person(a.who), people(a.host), person(a.master), people(home));
        world.chronicle(ChronicleKind::War, 2, a.host, text);
    } else {
        crate::violence::resent(world, chief, a.master, 0.3, crate::violence::Cause::Judged);
    }
}

/// Spies who know a learned craft their master's people lack may carry it home.
fn steal(world: &mut World) {
    if !world.cfg.castes {
        return;
    }
    for i in 0..world.spies.agents.len() {
        let a = world.spies.agents[i];
        if a.work != Work::Abroad || a.turned || !in_place(world, &a) {
            continue;
        }
        let Some(m) = world.tribe_index(world.sim(a.master).tribe) else { continue };
        let beyond = eras::beyond(world, &world.tribes[m]);
        let theirs = world.sim(a.master).knows;
        let lacking = |t: &Tech| t.is_learned() && tech::knows(world.sim(a.who).knows, *t) && tech::can_learn(theirs, *t) && !tech::knows(beyond, *t);
        let Some(craft) = Tech::ALL.into_iter().find(lacking) else { continue };
        let clever = world.sim(a.who).t(Trait::Intelligence) / 100.0;
        if !world.spies_rng.gen_bool((STEALS * clever).clamp(0.0, 1.0) as f64) {
            continue;
        }
        world.learn(a.master, tech::with(&[craft]));
        world.stats.spies.stolen += 1;
        let home = world.tribes[m].id;
        let text = format!("{} of the {} showed {}, chief of the {}, the secret of {}", person(a.who), people(a.host), person(a.master), people(home), craft.name());
        world.chronicle(ChronicleKind::Discovery, 2, home, text);
    }
}

// ---- What they tell ----

/// Whether an informant hears of something `leader` plans with `party`.
fn hears(world: &mut World, a: &Agent, leader: SimId, party: &[SimId]) -> bool {
    let s = world.sim(a.who);
    let close = party.contains(&a.who) || social::close_kin(s, world.sim(leader)) || s.patron == Some(leader) || s.retainer_of == Some(leader);
    let ears = if tavern_at(world, a.host, s.camp) { TAVERN_EARS } else { 1.0 };
    let chance = HEARS * ears * if close { CLOSE } else { 1.0 };
    world.spies_rng.gen_bool(chance.clamp(0.0, 0.95) as f64)
}

/// How much more of tribe `b` turns out against an attack from tribe `a` led by
/// `leader`: more if someone among the attackers told them, or someone they had
/// bought, whom the attackers' chief had sent to them, told them what was asked.
/// All tribes must be in their places.
pub(crate) fn forewarned(world: &mut World, a: usize, b: usize, leader: SimId, party: &[SimId]) -> f32 {
    if !on(world) {
        return 1.0;
    }
    let (ours, theirs) = (world.tribes[a].id, world.tribes[b].id);
    let Some(chief) = chief_of(world, b) else { return 1.0 };
    let attacker = chief_of(world, a);
    let tells = |x: &Agent| x.work == Work::Abroad && in_place(world, x) && (x.master == chief && x.host == ours && !x.turned || x.turned && x.host == theirs && Some(x.master) == attacker);
    let who: Vec<Agent> = world.spies.agents.iter().copied().filter(tells).collect();
    for x in who {
        if x.turned || hears(world, &x, leader, party) {
            world.stats.spies.warned += 1;
            if world.stats.spies.warned == 1 || world.spies_rng.gen_bool(0.2) {
                let text = format!("{} had word from {} that the {} were coming", person(chief), person(x.who), people(ours));
                world.chronicle(ChronicleKind::War, 1, theirs, text);
            }
            return WARNED;
        }
    }
    1.0
}

/// A spy whom the besiegers' chief keeps among those inside a town. All tribes must be in their places.
pub(crate) fn inside_the_walls(world: &World, by: u32, there: &[SimId]) -> Option<SimId> {
    if !on(world) {
        return None;
    }
    let t = world.tribe_index(by)?;
    let chief = chief_of(world, t)?;
    world.spies.agents.iter().find(|x| x.work == Work::Abroad && !x.turned && x.master == chief && in_place(world, x) && there.contains(&x.who)).map(|x| x.who)
}

/// Whether a spy inside opens a gate tonight, the readier the hungrier the town is.
pub(crate) fn opens(world: &mut World, hungry: f32) -> bool {
    if world.spies_rng.gen_bool((GATE * (1.0 + 2.0 * hungry as f64)).clamp(0.0, 1.0)) {
        world.stats.spies.gates += 1;
        return true;
    }
    false
}

/// Whether a boss hears in time that `caller` is coming for the gang. The active tribe's month.
pub(crate) fn tipped(world: &mut World, boss: SimId, caller: SimId, party: &[(SimId, f32)]) -> bool {
    if !on(world) {
        return false;
    }
    let near: Vec<SimId> = party.iter().map(|x| x.0).collect();
    let who: Vec<Agent> = world.spies.agents.iter().copied().filter(|x| x.work == Work::ForBoss && x.master == boss && in_place(world, x)).collect();
    for x in who {
        if hears(world, &x, caller, &near) && world.spies_rng.gen_bool(TIP as f64) {
            world.stats.spies.tipped += 1;
            let text = format!("{} had word from {} that {} was coming, and the whole gang was waiting", person(boss), person(x.who), person(caller));
            world.chronicle(ChronicleKind::Blood, 1, world.tribe.id, text);
            return true;
        }
    }
    false
}

/// Of the gang that would turn out, those who do when `caller` knows from someone
/// inside when to come. The active tribe's month.
pub(crate) fn caught_short(world: &mut World, c: usize, caller: SimId, against: Vec<SimId>) -> Vec<SimId> {
    if !on(world) {
        return against;
    }
    let Some(x) = world.spies.agents.iter().find(|x| x.work == Work::InGang(c as u32) && x.master == caller && in_place(world, x) && crews::of(world, x.who) == Some(c) && world.crews[c].leader != x.who).copied() else { return against };
    world.stats.spies.caught_short += 1;
    against.into_iter().filter(|&m| m != x.who && world.spies_rng.gen_bool(CAUGHT_ALONE)).collect()
}

// ---- Telling of it ----

pub(crate) fn year(world: &World) -> Year {
    if !on(world) {
        return Year::default();
    }
    let live = world.spies.agents.iter().filter(|a| in_place(world, a));
    Year {
        tally: world.stats.spies,
        working: live.clone().count() as u32,
        abroad: live.clone().filter(|a| a.work == Work::Abroad).count() as u32,
        turned: live.filter(|a| a.turned).count() as u32,
    }
}

/// Informants living in a tribe, and those it keeps abroad.
pub(crate) fn of_tribe(world: &World, tribe: u32) -> (usize, usize) {
    let here = world.spies.agents.iter().filter(|a| a.host == tribe && in_place(world, a)).count();
    let kept = world.spies.agents.iter().filter(|a| a.work == Work::Abroad && a.from == tribe && in_place(world, a)).count();
    (here, kept)
}

pub(crate) const CSV_HEAD: &str = ",informants,spies_abroad,double_agents,spies_hired_abroad,informants_for_bosses,informants_in_gangs,peoples_forewarned,gates_opened_by_spies,bosses_tipped_off,gangs_caught_short,crafts_stolen,spies_exposed,spies_executed,spies_driven_out,spies_bought,spies_sold_out,spies_quit,spy_wages";

impl Year {
    pub(crate) fn csv(&self) -> String {
        let t = &self.tally;
        format!(
            ",{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.1}",
            self.working, self.abroad, self.turned, t.abroad, t.for_bosses, t.in_gangs, t.warned, t.gates, t.tipped, t.caught_short, t.stolen, t.exposed, t.executed, t.driven_out, t.bought, t.sold_out, t.quit, t.wages
        )
    }
}

pub(crate) fn line(world: &World) -> String {
    let (t, y) = (&world.stats.spies, year(world));
    format!(
        "Spies: {} taken on by chiefs abroad, {} by bosses and {} inside gangs, {} still at it ({} of them bought by those they spied on); {} peoples warned of an attack, {} gates opened, {} bosses tipped off and {} gangs caught short; {} learned crafts carried off; {} found out ({} put to death, {} driven out, {} bought), {} sold out their masters and {} gave it up unpaid; {:.0} months of food paid to them",
        t.abroad, t.for_bosses, t.in_gangs, y.working, y.turned, t.warned, t.gates, t.tipped, t.caught_short, t.stolen, t.exposed, t.executed, t.driven_out, t.bought, t.sold_out, t.quit, t.wages
    )
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    let t = &world.stats.spies;
    if *t == Tally::default() && world.spies.agents.is_empty() {
        return;
    }
    [t.abroad, t.for_bosses, t.in_gangs, t.warned, t.gates, t.tipped, t.caught_short, t.stolen, t.exposed, t.executed, t.driven_out, t.bought, t.sold_out, t.quit, t.wages.to_bits()].into_iter().for_each(&mut mix);
    for a in &world.spies.agents {
        let work = match a.work {
            Work::Abroad => u32::MAX,
            Work::ForBoss => u32::MAX - 1,
            Work::InGang(c) => c,
        };
        [a.who, a.master, work, a.host, a.from, a.since, a.unpaid, a.turned as u32].into_iter().for_each(&mut mix);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::ages;
    use crate::vice::{House, Marker};
    use crate::world::Config;

    /// Two peoples of twenty side by side who don't trust each other, each with a
    /// chief and all in one camp.
    fn two(seed: u64) -> (World, Vec<SimId>, Vec<SimId>) {
        let cfg = Config { founding_tribes: 2, starting_population: 20, across_km: 32.0, spies: true, ..Config::bare() };
        let mut w = World::new(cfg, 17);
        w.spies_rng = rand::SeedableRng::seed_from_u64(seed);
        for i in 0..2 {
            let home = i * 8;
            w.tribes[i].cells = (home..home + 8).collect();
            w.land.owner[home..home + 8].fill(w.tribes[i].id);
            let mut m = w.tribes[i].members.clone();
            m.sort_unstable();
            w.tribes[i].chief = Some(m[0]);
            for &id in &m {
                let s = w.sim_mut(id);
                (s.age, s.camp, s.store, s.grain, s.coin, s.grievance, s.marker) = (30 * 12 + ages::BIRTH, home, 3.0, 0.0, 0.0, 0.0, None);
                for t in Trait::ALL {
                    s.traits.set(t, 50.0);
                }
                s.traits.set(Trait::Loyalty, 100.0);
            }
            w.sim_mut(m[0]).store = 30.0;
        }
        let (a, b) = (w.tribes[0].id, w.tribes[1].id);
        w.shift_relation(a, b, -0.8);
        let (mut x, mut y) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        x.sort_unstable();
        y.sort_unstable();
        (w, x, y)
    }

    fn tavern(w: &mut World, t: usize, keeper: SimId) {
        let (tribe, cell, month) = (w.tribes[t].id, w.sim(keeper).camp, w.month);
        w.houses.push(House { trade: Trade::Tavern, keeper, tribe, cell, opened: month, closed: None, takings: 0.0, last: month });
    }

    fn plant(w: &mut World, who: SimId, master: SimId, work: Work, turned: bool) {
        let (host, from) = (w.sim(who).tribe, w.sim(master).tribe);
        w.spies.agents.push(Agent { who, master, work, host, from, since: 0, unpaid: 0, turned });
    }

    #[test]
    fn whoever_is_played_neither_buys_nor_sells_secrets() {
        let (mut w, a, b) = two(1);
        w.sim_mut(b[7]).marker = Some(Marker { to: b[3], owed: 3.0, since: 0 });
        let spy = |w: &World| likeliest(w, std::iter::once(b[7]), a[0], None, Some(b[0]));
        assert!(spy(&w).is_some());
        for id in [a[0], b[7]] {
            crate::living::act(&mut w, crate::god::Act::Live(Some(id))).unwrap();
            assert!(spy(&w).is_none());
        }
    }

    #[test]
    fn a_wary_chief_buys_word_from_someone_deep_in_debt_where_strangers_drink() {
        let mut found = 0;
        for seed in 0..20 {
            let (mut w, a, b) = two(seed);
            assert!(intertribal::neighbours_of(&w, 0).contains(&1));
            w.sim_mut(b[7]).marker = Some(Marker { to: b[3], owed: 3.0, since: 0 });
            w.sim_mut(b[7]).traits.set(Trait::Loyalty, 20.0);
            (0..120).for_each(|_| abroad(&mut w));
            assert!(w.spies.agents.is_empty(), "nowhere to meet them");
            tavern(&mut w, 1, b[2]);
            (0..120).for_each(|_| abroad(&mut w));
            let spy = w.spies.agents.iter().find(|x| x.master == a[0]);
            found += spy.is_some_and(|x| x.who == b[7] && x.work == Work::Abroad && x.host == w.tribes[1].id) as u32;
        }
        assert!(found >= 15, "{found}");
        let (mut w, _, b) = two(1);
        tavern(&mut w, 1, b[2]);
        let (x, y) = (w.tribes[0].id, w.tribes[1].id);
        w.shift_relation(x, y, 1.6);
        (0..240).for_each(|_| abroad(&mut w));
        assert!(w.spies.agents.is_empty(), "friends have nothing to find out");
    }

    #[test]
    fn a_people_with_a_spy_among_the_attackers_turns_out_for_them() {
        let (mut warned, mut tries) = (0, 0);
        for seed in 0..40 {
            let (mut w, a, b) = two(seed);
            plant(&mut w, a[5], b[0], Work::Abroad, false);
            tries += 1;
            warned += (forewarned(&mut w, 0, 1, a[0], &[a[0], a[5]]) == WARNED) as u32;
            let far = forewarned(&mut w, 0, 1, a[0], &[a[0], a[1]]);
            assert!(far == 1.0 || far == WARNED);
        }
        assert!(warned > tries * 3 / 4, "one who goes along knows of it: {warned}");
        // Bought by those it was sent to, a spy tells them what the attackers' chief asks about.
        let (mut w, a, b) = two(1);
        plant(&mut w, b[5], a[0], Work::Abroad, true);
        assert_eq!(forewarned(&mut w, 0, 1, a[1], &[a[1]]), WARNED);
        assert_eq!(forewarned(&mut w, 1, 0, b[0], &[b[0]]), 1.0, "and its master hears nothing");
        w.cfg.spies = false;
        let before = w.spies_rng.get_word_pos();
        assert_eq!(forewarned(&mut w, 0, 1, a[1], &[a[1]]), 1.0);
        assert_eq!(w.spies_rng.get_word_pos(), before);
    }

    #[test]
    fn a_spy_inside_the_walls_is_the_besiegers_and_may_open_a_gate() {
        let (mut w, a, b) = two(3);
        plant(&mut w, b[4], a[0], Work::Abroad, false);
        let by = w.tribes[0].id;
        assert_eq!(inside_the_walls(&w, by, &b), Some(b[4]));
        assert_eq!(inside_the_walls(&w, w.tribes[1].id, &a), None);
        let opened = (0..200).filter(|_| opens(&mut w, 0.5)).count();
        assert!((40..=80).contains(&opened), "{opened}");
        w.spies.agents[0].turned = true;
        assert_eq!(inside_the_walls(&w, by, &b), None, "not once they are bought");
    }

    #[test]
    fn a_spy_who_is_caught_pays_for_it_as_custom_has_it() {
        let ends = |harsh: f32| {
            let mut t = Tally::default();
            for seed in 0..30 {
                let (mut w, a, b) = two(seed);
                w.tribes[1].customs[culture::HARSHNESS] = harsh;
                w.sim_mut(b[0]).traits.set(Trait::Intelligence, 0.0);
                plant(&mut w, b[6], a[0], Work::Abroad, false);
                let before = w.relation(w.tribes[0].id, w.tribes[1].id);
                caught(&mut w, 0, b[0]);
                assert!(w.spies.agents.is_empty() && w.relation(w.tribes[0].id, w.tribes[1].id) < before);
                t.executed += w.stats.spies.executed;
                t.driven_out += w.stats.spies.driven_out;
            }
            t
        };
        let (mild, harsh) = (ends(0.0), ends(1.0));
        assert_eq!((mild.executed, mild.driven_out), (0, 0), "only beaten");
        assert_eq!(harsh.executed, 30);
        // A clever chief may buy them instead.
        let bought = (0..40).filter(|&seed| {
            let (mut w, a, b) = two(seed);
            w.sim_mut(b[0]).traits.set(Trait::Intelligence, 100.0);
            w.sim_mut(b[6]).traits.set(Trait::Loyalty, 0.0);
            plant(&mut w, b[6], a[0], Work::Abroad, false);
            caught(&mut w, 0, b[0]);
            w.spies.agents.first().is_some_and(|x| x.turned)
        });
        assert!(bought.count() > 10);
    }

    #[test]
    fn those_who_speak_otherwise_are_found_out_sooner() {
        let (mut w, a, b) = two(1);
        plant(&mut w, b[6], a[0], Work::Abroad, false);
        let same = exposure(&w, &w.spies.agents[0], b[0]);
        w.cfg.tongues = true;
        let (theirs, ours) = (w.sim(b[0]).tongue, (w.sim(b[0]).tongue + 1) % crate::names::FAMILY_COUNT as u8);
        w.sim_mut(a[0]).tongue = ours;
        assert!((exposure(&w, &w.spies.agents[0], b[0]) - ACCENT * same).abs() < 1e-6, "a go-between who speaks otherwise");
        w.sim_mut(b[6]).tongue = ours;
        assert!(exposure(&w, &w.spies.agents[0], b[0]) > 2.9 * same && w.sim(b[0]).tongue == theirs);
        w.sim_mut(b[6]).traits.set(Trait::Intelligence, 100.0);
        assert!(exposure(&w, &w.spies.agents[0], b[0]) < 0.6 * FOREIGN * ACCENT * same, "a clever one blends in");
    }

    #[test]
    fn nobody_tells_for_nothing_for_long() {
        let (mut w, a, b) = two(1);
        plant(&mut w, b[6], a[0], Work::Abroad, false);
        upkeep(&mut w);
        assert!(w.sim(b[6]).store > 3.0 && w.stats.spies.wages > 0.0);
        for id in a.clone() {
            w.sim_mut(id).store = 0.0;
        }
        (0..=UNPAID + 1).for_each(|_| upkeep(&mut w));
        assert!(w.spies.agents.is_empty() && w.stats.spies.quit == 1);
        // A new chief takes over the old one's spies.
        let (mut w, a, b) = two(1);
        plant(&mut w, b[6], a[0], Work::Abroad, false);
        w.tribes[0].chief = Some(a[1]);
        w.sim_mut(a[1]).store = 10.0;
        upkeep(&mut w);
        assert_eq!(w.spies.agents[0].master, a[1]);
    }

    #[test]
    fn a_boss_with_ears_close_to_the_chief_is_ready_for_a_crackdown() {
        let (mut w, a, _) = two(1);
        w.activate(0);
        plant(&mut w, a[8], a[3], Work::ForBoss, false);
        let tipped = (0..200).filter(|_| tipped(&mut w, a[3], a[0], &[(a[8], 0.5)])).count();
        assert!(tipped > 60, "{tipped}");
        let c = bosses::enlist(&mut w, a[3], &a[4..8], 0.0);
        plant(&mut w, a[5], a[0], Work::InGang(c as u32), false);
        let gang = a[4..8].to_vec();
        let came: usize = (0..50).map(|_| caught_short(&mut w, c, a[0], gang.clone()).len()).sum();
        assert!((50..=110).contains(&came), "about half of the other three come: {came}");
        assert_eq!(caught_short(&mut w, c, a[1], gang.clone()), gang, "only for whoever they tell");
        w.activate(0);
    }

    #[test]
    fn a_dead_spy_cannot_warn_the_town() {
        let (mut w, a, b) = two(1);
        plant(&mut w, b[5], a[0], Work::Abroad, true);
        w.kill(b[5], DeathCause::Violence);
        assert_eq!(forewarned(&mut w, 0, 1, a[1], &[a[1]]), 1.0);
        assert_eq!(year(&w).working, 0);
    }

    #[test]
    fn an_informant_who_takes_over_the_gang_cannot_catch_themselves() {
        let (mut w, a, _) = two(1);
        w.activate(0);
        let c = bosses::enlist(&mut w, a[3], &a[4..8], 0.0);
        plant(&mut w, a[5], a[0], Work::InGang(c as u32), false);
        w.crews[c].leader = a[5];
        w.activate(0);
        upkeep(&mut w);
        assert!(w.spies.agents.is_empty());
    }

    #[test]
    fn a_spy_may_carry_off_a_learned_craft() {
        let (mut w, a, b) = two(1);
        w.cfg.castes = true;
        let craft = Tech::Writing;
        let all = tech::with(&Tech::ALL);
        w.sim_mut(b[6]).knows = all;
        w.sim_mut(a[0]).knows = all & !tech::with(&[craft]);
        w.sim_mut(b[6]).traits.set(Trait::Intelligence, 100.0);
        plant(&mut w, b[6], a[0], Work::Abroad, false);
        (0..1000).for_each(|_| steal(&mut w));
        assert!(tech::knows(w.sim(a[0]).knows, craft) && w.stats.spies.stolen == 1);
    }
}
