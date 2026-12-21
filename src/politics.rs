//! Tribal politics: choosing a chief, challenges to the chief's rule backed by
//! coalitions, factions pressing the chief or splitting off, and the chief's
//! choice of how food is distributed.

use crate::combat;
use crate::genes::Trait;
use crate::sim::{DeathCause, Sim, SimId};
use crate::culture;
use crate::lieutenants;
use crate::social::{self, Factions, kin_join_chance, kin_of};
use crate::world::World;
use clap::ValueEnum;
use rand::Rng;
use rand::seq::SliceRandom;
use std::collections::{HashMap, HashSet};

/// How a tribe picks a new chief when the seat is empty. A cultural trait of the tribe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, ValueEnum)]
pub enum ElectionMethod {
    /// Ambitious adults fight a single-elimination bracket.
    Tournament,
    /// The oldest ambitious adult leads.
    Elder,
    /// Every adult votes. Clients vote for their patron if they stand; others weigh
    /// attractiveness, generosity and kinship.
    Vote,
    /// The previous chief's eldest living adult child inherits; otherwise a tournament.
    Hereditary,
}

impl ElectionMethod {
    pub const ALL: [ElectionMethod; 4] =
        [ElectionMethod::Tournament, ElectionMethod::Elder, ElectionMethod::Vote, ElectionMethod::Hereditary];

    pub fn name(self) -> &'static str {
        match self {
            ElectionMethod::Tournament => "tournament",
            ElectionMethod::Elder => "elder",
            ElectionMethod::Vote => "vote",
            ElectionMethod::Hereditary => "hereditary",
        }
    }
}

/// How the chief shares out food. See `food.rs` for the mechanics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, ValueEnum)]
pub enum Policy {
    /// Keep what you gather; family and the store cover shortfalls. Also used with no chief.
    Merit,
    /// Pool everything and share it in proportion to need.
    Equal,
    /// Pool everything; feed children, pregnant women and the starving first.
    Need,
    /// The chief's family and direct clients eat first and the chief takes a tribute.
    KinFirst,
}

impl Policy {
    pub const COUNT: usize = 4;
    pub const ALL: [Policy; Policy::COUNT] = [Policy::Merit, Policy::Equal, Policy::Need, Policy::KinFirst];

    pub fn name(self) -> &'static str {
        match self {
            Policy::Merit => "merit",
            Policy::Equal => "equal",
            Policy::Need => "need",
            Policy::KinFirst => "kin-first",
        }
    }

    /// A chief's genes decide their policy: generous chiefs share; selfish ones
    /// who favour kin, or are very ambitious, look after their own.
    pub fn chosen_by(chief: &Sim) -> Policy {
        let generosity = chief.t(Trait::Generosity);
        let ambition = chief.t(Trait::Ambition);
        let kin_preference = chief.t(Trait::KinPreference);
        if generosity >= 60.0 {
            Policy::Need
        } else if generosity < 50.0 && (kin_preference >= 55.0 || ambition >= 60.0) {
            Policy::KinFirst
        } else if generosity >= 50.0 {
            Policy::Equal
        } else {
            Policy::Merit
        }
    }
}

const AMBITION_THRESHOLD: f32 = 50.0;
/// Monthly chance that a maximally ambitious, evenly matched sim challenges the chief.
const CHALLENGE_RATE: f64 = 0.01;
/// Chance that the loser of a challenge dies of their wounds.
const LOSER_DEATH_CHANCE: f64 = 0.2;
/// Chance that each ally on the losing side dies.
const ALLY_DEATH_CHANCE: f64 = 0.05;
/// Most a voter's kin preference can add to a relative's appeal.
const KIN_VOTE_BONUS: f32 = 60.0;
/// Allies' combined combat power worth +1 on every attack roll (~1 average ally).
const POWER_PER_ROLL_BONUS: f32 = 150.0;
/// The sitting chief's edge on every attack roll: authority, position, a guard.
const INCUMBENCY: f32 = 2.0;
/// Ambitious adults who size up the chief each month.
const RIVALS: usize = 12;
/// Share of the tribe's strength a network needs before its leader bids for leadership.
const BID_MIN_SHARE: f32 = 0.3;
/// Monthly chance a maximally ambitious leader of an overwhelming network bids.
const BID_RATE: f64 = 0.05;
/// Baseline chance another faction leader resists a bid.
const RESIST_BASE: f32 = 0.2;
/// Share of the tribe's strength a dead chief's network needs to hold together.
const LAPSE_SHARE: f32 = 0.3;
/// Chance a faction allied by marriage turns out for its ally.
const ALLIANCE_TURNOUT: f64 = 0.7;
/// Co-clients' chance (relative to loyalty) of backing a brother who rebels.
const BROTHERHOOD: f32 = 0.5;
/// Monthly decay of a faction's grievance.
const GRIEVANCE_DECAY: f32 = 0.9;
/// Grievance added each month for being shut out under a kin-first chief.
const EXCLUSION_GRIEVANCE: f32 = 0.2;
/// Grievance above which a faction presses the chief to share.
const ADVOCACY_THRESHOLD: f32 = 0.5;
/// Monthly chance a faction as strong as the chief's wins a concession.
const ADVOCACY_RATE: f64 = 0.2;
/// How long a concession (equal sharing) lasts, in months.
const CONCESSION_MONTHS: u32 = 24;
/// Grievance above which a faction considers leaving.
const SPLIT_THRESHOLD: f32 = 1.0;
/// Monthly chance a hopelessly outmatched, aggrieved faction leaves.
const SPLIT_RATE: f64 = 0.05;
/// Adults a faction needs to leave, and that must stay behind.
const MIN_SPLIT_ADULTS: usize = 4;

pub fn politics_stage(world: &mut World) {
    let factions = Factions::build(world);
    world.tribe.cohesion = social::cohesion(world, &factions);
    // Customs: clients take after their patrons' views, and the ruling network
    // (or, without a chief, the consensus) pulls the tribe's customs its way.
    culture::conform(world);
    let prefs = culture::network_preferences(world, &factions);
    culture::update_customs(world, &factions, &prefs);
    let lieutenants = lieutenants::update_unrest(world, &factions, &prefs);
    if world.tribe.chief.is_none() {
        if !world.tribe.vacated_network.is_empty() {
            succession(world, &factions);
        }
        if world.tribe.chief.is_none() {
            world.stats.chiefless_months += 1;
            bid_stage(world, &factions, &prefs);
        }
    } else if world.cfg.challenges {
        challenge_stage(world, &factions);
    }
    let split = faction_stage(world, &factions, &prefs);
    if !split {
        lieutenants::act(world, &factions, &lieutenants, &prefs);
        social::update_patrons(world, &factions);
    }
    factions.release(world);

    let conceded = world.month < world.tribe.concession_until;
    world.tribe.policy = match (world.cfg.forced_policy, world.tribe.chief) {
        (Some(p), _) => p,
        (None, Some(_)) if conceded => Policy::Equal,
        (None, Some(chief)) => Policy::chosen_by(world.sim(chief)),
        (None, None) => Policy::Merit,
    };
}

fn candidates(world: &World, f: &Factions) -> Vec<SimId> {
    f.adults
        .iter()
        .copied()
        .filter(|&id| world.sim(id).t(Trait::Ambition) > AMBITION_THRESHOLD && !world.sim(id).is_bound(world.month))
        .collect()
}

fn install_chief(world: &mut World, id: SimId) {
    world.tribe.chief = Some(id);
    world.tribe.last_chief = Some(id);
    world.tribe.chief_since = world.month;
    world.tribe.concession_until = 0;
    world.sim_mut(id).patron = None;
}

/// Called whenever a reign ends, by death or by losing a challenge.
pub fn end_reign(world: &mut World) {
    if world.tribe.chief.take().is_some() {
        let length = world.month - world.tribe.chief_since;
        world.stats.reigns.push(length);
    }
}

/// The chief died. Remember who followed them directly: next month the tribe
/// checks whether that network still holds together.
pub fn chief_died(world: &mut World) {
    let Some(chief) = world.tribe.chief else { return };
    world.tribe.vacated_network =
        world.tribe.members.iter().copied().filter(|&m| world.sim(m).patron == Some(chief)).collect();
    end_reign(world);
}

/// Total expected strength of every faction in the tribe.
fn total_strength(f: &Factions) -> f32 {
    (0..f.len()).filter(|&i| f.root[i] as usize == i).map(|i| f.expected[i]).sum::<f32>().max(1.0)
}

/// After a chief's death: if their former network is still a real force in the
/// tribe, its members pick a successor by the tribe's custom, and the network
/// passes to them. If it has fallen apart, leadership lapses.
fn succession(world: &mut World, f: &Factions) {
    let heads: Vec<usize> =
        std::mem::take(&mut world.tribe.vacated_network).into_iter().filter_map(|id| f.pos_of(id)).collect();
    let share = heads.iter().map(|&h| f.expected[h]).sum::<f32>() / total_strength(f);
    if share < LAPSE_SHARE {
        world.stats.lapses += 1;
        return;
    }
    let network: Vec<usize> = heads.iter().flat_map(|&h| f.following(h)).collect();
    let ambitious: Vec<SimId> = network
        .iter()
        .map(|&i| f.adults[i])
        .filter(|&id| world.sim(id).t(Trait::Ambition) > AMBITION_THRESHOLD)
        .collect();
    let successor = match world.tribe.election {
        ElectionMethod::Tournament => tournament(world, ambitious),
        ElectionMethod::Elder => ambitious.into_iter().max_by_key(|&id| world.sim(id).age),
        ElectionMethod::Vote => vote(world, f, &network, ambitious),
        ElectionMethod::Hereditary => heir(world).or_else(|| tournament(world, ambitious)),
    };
    let Some(successor) = successor else {
        world.stats.lapses += 1;
        return;
    };
    world.stats.successions += 1;
    install_chief(world, successor);
    for h in heads {
        let head = f.adults[h];
        if head != successor {
            world.sim_mut(head).patron = Some(successor);
        }
    }
}

/// In a chiefless tribe, the leader of a network that has grown strong enough
/// may bid for general leadership.
fn bid_stage(world: &mut World, f: &Factions, prefs: &[culture::Customs]) {
    let total = total_strength(f);
    let mut leaders: Vec<usize> = (0..f.len())
        .filter(|&i| f.root[i] as usize == i && world.sim(f.adults[i]).t(Trait::Ambition) > AMBITION_THRESHOLD)
        .collect();
    leaders.shuffle(&mut world.rng);
    for r in leaders {
        let share = f.expected[r] / total;
        if share < BID_MIN_SHARE {
            continue;
        }
        let sim = world.sim(f.adults[r]);
        let drive = ((sim.t(Trait::Ambition) - AMBITION_THRESHOLD) / (100.0 - AMBITION_THRESHOLD)) as f64;
        let strength = ((share - BID_MIN_SHARE) / (1.0 - BID_MIN_SHARE)) as f64;
        // A network at odds with the tribe's customs has a cause to lead for.
        let cause = 1.0 + culture::gap(prefs[r], culture::of(&world.tribe)) as f64;
        if world.rng.gen_bool((BID_RATE * drive * strength * cause).clamp(0.0, 1.0)) {
            resolve_bid(world, f, r);
            return;
        }
    }
}

/// The other faction leaders decide whether to accept the bidder. Prestige
/// wins acceptance; ambition and grievance breed resistance. If nobody
/// resists, the bidder leads by consent. Otherwise the bidder's coalition must
/// beat a counter-coalition of every resisting faction.
fn resolve_bid(world: &mut World, f: &Factions, r: usize) {
    world.stats.bids += 1;
    let bidder = f.adults[r];
    let others: Vec<usize> = (0..f.len()).filter(|&i| f.root[i] as usize == i && i != r).collect();
    let top_prestige = others.iter().chain([&r]).map(|&i| world.sim(f.adults[i]).prestige).fold(0.0f32, f32::max);
    let renown = if top_prestige > 0.0 { world.sim(bidder).prestige / top_prestige } else { 0.0 };

    // Allies by marriage back the bidder. A cohesive tribe resists less.
    let allies: Vec<SimId> = social::allies_of(world, bidder);
    let cohesion = world.tribe.cohesion;
    let mut resisters = Vec::new();
    for &l in &others {
        let leader = world.sim(f.adults[l]);
        if allies.contains(&leader.id) {
            continue;
        }
        let resist = (RESIST_BASE + 0.5 * leader.t(Trait::Ambition) / 100.0 + 0.2 * leader.grievance - 0.6 * renown)
            * (1.5 - cohesion);
        if world.rng.gen_bool(resist.clamp(0.0, 1.0) as f64) {
            resisters.push(l);
        }
    }
    if resisters.is_empty() {
        world.stats.bids_accepted += 1;
        install_chief(world, bidder);
        return;
    }

    let mut bidder_side = f.rally(world, r, &[]);
    for ally in allies {
        if let Some(a) = f.pos_of(ally) {
            bidder_side.push(ally);
            bidder_side.extend(f.rally(world, a, &[]));
        }
    }
    let mut counter: Vec<SimId> = Vec::new();
    for &l in &resisters {
        counter.push(f.adults[l]);
        counter.extend(f.rally(world, l, &[]));
    }
    let counter_set: HashSet<SimId> = counter.iter().copied().collect();
    for k in kin_of(world, bidder) {
        if !counter_set.contains(&k)
            && !bidder_side.contains(&k)
            && world.tribe.members.contains(&k)
            && world.rng.gen_bool(kin_join_chance(world, world.sim(k)) as f64)
        {
            bidder_side.push(k);
        }
    }
    // The strongest resister fights the bidder, backed by everyone else who resisted.
    let champion = *counter
        .iter()
        .max_by(|&&a, &&b| world.sim(a).combat_power().total_cmp(&world.sim(b).combat_power()))
        .expect("at least one resister");
    let division = world.tribe.customs[culture::DIVISION];
    let bonus = |side: &[SimId], except: SimId| {
        side.iter().filter(|&&a| a != except).map(|&a| social::fighting_power(world.sim(a), division)).sum::<f32>()
            / POWER_PER_ROLL_BONUS
    };
    let (counter_bonus, bidder_bonus) = (bonus(&counter, champion), bonus(&bidder_side, bidder));
    let resisted = combat::duel_with_backing(
        &world.sims[champion as usize],
        counter_bonus,
        &world.sims[bidder as usize],
        bidder_bonus,
        &mut world.rng,
    );
    let (loser, losers) = if resisted { (bidder, bidder_side) } else { (champion, counter) };
    if world.rng.gen_bool(LOSER_DEATH_CHANCE) {
        world.kill(loser, DeathCause::Challenge);
    }
    for ally in losers {
        if ally != loser && world.rng.gen_bool(ALLY_DEATH_CHANCE) {
            world.kill(ally, DeathCause::Challenge);
        }
    }
    if !resisted && world.sim(bidder).alive {
        world.stats.bids_won += 1;
        install_chief(world, bidder);
    }
}

/// Single-elimination bracket in random order; an odd one out gets a bye.
fn tournament(world: &mut World, mut contenders: Vec<SimId>) -> Option<SimId> {
    contenders.shuffle(&mut world.rng);
    while contenders.len() > 1 {
        let mut next = Vec::with_capacity(contenders.len() / 2 + 1);
        for pair in contenders.chunks(2) {
            match *pair {
                [a, b] => {
                    let a_wins = combat::duel(&world.sims[a as usize], &world.sims[b as usize], &mut world.rng);
                    next.push(if a_wins { a } else { b });
                }
                [bye] => next.push(bye),
                _ => unreachable!(),
            }
        }
        contenders = next;
    }
    contenders.first().copied()
}

/// `voters` (positions in `f`) choose among `candidates`.
fn vote(world: &mut World, f: &Factions, voters: &[usize], candidates: Vec<SimId>) -> Option<SimId> {
    if candidates.is_empty() {
        return None;
    }
    let standing: HashSet<SimId> = candidates.iter().copied().collect();
    let mut tally: HashMap<SimId, u32> = HashMap::new();
    for &i in voters {
        let voter = f.adults[i];
        let choice = if standing.contains(&voter) {
            voter
        } else if let Some(patron) = first_standing_patron(f, i, &standing) {
            patron
        } else {
            let mut best = (candidates[0], f32::MIN);
            for &c in &candidates {
                let (v, cand) = (&world.sims[voter as usize], &world.sims[c as usize]);
                let mut appeal =
                    0.4 * cand.t(Trait::Attractiveness) + 0.4 * cand.t(Trait::Generosity) + 20.0 * social::renown(cand);
                if social::close_kin(v, cand) {
                    appeal += KIN_VOTE_BONUS * social::kin_bias(v);
                }
                appeal += world.rng.gen_range(0.0..20.0f32);
                if appeal > best.1 {
                    best = (c, appeal);
                }
            }
            best.0
        };
        *tally.entry(choice).or_default() += 1;
    }
    // Ties go to the earlier candidate, so the result stays deterministic for a seed.
    candidates.into_iter().max_by_key(|c| (tally.get(c).copied().unwrap_or(0), std::cmp::Reverse(*c)))
}

/// Clients vote for the nearest patron up their chain who is standing.
fn first_standing_patron(f: &Factions, i: usize, standing: &HashSet<SimId>) -> Option<SimId> {
    let mut j = i;
    while f.patron[j] != social::NONE {
        j = f.patron[j] as usize;
        if standing.contains(&f.adults[j]) {
            return Some(f.adults[j]);
        }
    }
    None
}

/// The previous chief's eldest living adult child in this tribe, ambitious or not.
fn heir(world: &World) -> Option<SimId> {
    let last = world.sim(world.tribe.last_chief?);
    last.children
        .iter()
        .copied()
        .filter(|&c| {
            let s = world.sim(c);
            s.alive && s.is_adult() && world.tribe.members.contains(&c)
        })
        .max_by_key(|&c| world.sim(c).age)
}

/// Expected strength of a leader's side: their following, plus relatives outside it.
fn side_strength(world: &World, f: &Factions, i: usize) -> f32 {
    let id = f.adults[i];
    let kin_extra: f32 = kin_of(world, id)
        .into_iter()
        .filter(|&k| f.pos_of(k).is_none_or(|kp| f.root[kp] != f.root[i]))
        .map(|k| kin_join_chance(world, world.sim(k)) * social::fighting_power(world.sim(k), world.tribe.customs[culture::DIVISION]))
        .sum();
    f.expected[i] + kin_extra
}

/// Each month a few ambitious rivals size up the chief and their coalition. A
/// challenger needs a coalition of their own: alone against a well-backed chief
/// they rarely dare, and almost never win.
fn challenge_stage(world: &mut World, f: &Factions) {
    let Some(chief) = world.tribe.chief else { return };
    let Some(cp) = f.pos_of(chief) else { return };
    let chief_side = side_strength(world, f, cp);
    let contenders: Vec<SimId> = candidates(world, f).into_iter().filter(|&id| id != chief).collect();
    let contenders = social::sample(&contenders, RIVALS, &mut world.rng);

    let mut challenger = None;
    for id in contenders {
        let i = f.pos_of(id).expect("candidates are adults in the tribe");
        let sim = world.sim(id);
        let inside = f.is_below(i, cp);
        // A rebel inside the chief's following takes their own followers with them.
        let opposition = if inside { chief_side - f.expected[i] } else { chief_side };
        let own = side_strength(world, f, i);
        let confidence = (own / opposition.max(1.0)).clamp(0.0, 2.0) as f64;
        let grievance = world.sim(f.adults[f.root[i] as usize]).grievance.max(sim.grievance);
        let mut drive = ((sim.t(Trait::Ambition) - AMBITION_THRESHOLD) / (100.0 - AMBITION_THRESHOLD)) as f64;
        drive *= 1.0 + grievance as f64;
        if inside {
            drive *= 1.0 - sim.t(Trait::Loyalty) as f64 / 100.0;
        }
        if world.rng.gen_bool((CHALLENGE_RATE * drive * confidence * confidence).clamp(0.0, 1.0)) {
            challenger = Some((id, i));
            break;
        }
    }
    let Some((challenger, ci)) = challenger else { return };

    // Both sides rally: followers through their patron chains, then relatives.
    // Anyone related to both leaders stays out of it.
    // Kept as sorted lists: walking a HashSet would draw random numbers in a
    // different order on every run of the same seed.
    let chief_kin: Vec<SimId> = kin_of(world, chief);
    let challenger_kin: Vec<SimId> = kin_of(world, challenger);
    // Brotherhood: the rebel's co-clients may side with them over their patron,
    // bringing their own followings.
    let mut rebels = vec![ci];
    if f.patron[ci] != social::NONE {
        for &b in f.clients(f.patron[ci] as usize) {
            let b = b as usize;
            let chance = world.sim(f.adults[b]).t(Trait::Loyalty) / 100.0 * BROTHERHOOD;
            if b != ci && world.rng.gen_bool(chance as f64) {
                rebels.push(b);
            }
        }
    }
    let mut chief_allies: Vec<SimId> = f.rally(world, cp, &rebels);
    let mut challenger_allies: Vec<SimId> = Vec::new();
    for &b in &rebels {
        if b != ci {
            challenger_allies.push(f.adults[b]);
        }
        challenger_allies.extend(f.rally(world, b, &[]));
    }
    // Factions allied by marriage come to their ally's aid.
    let mut taken: HashSet<SimId> = chief_allies.iter().chain(&challenger_allies).copied().collect();
    taken.insert(chief);
    taken.insert(challenger);
    let challenger_leader = f.adults[f.root[ci] as usize];
    for (leader, side_is_chief) in [(chief, true), (challenger_leader, false)] {
        for ally in social::allies_of(world, leader) {
            let Some(a) = f.pos_of(ally) else { continue };
            if taken.contains(&ally) || !world.rng.gen_bool(ALLIANCE_TURNOUT) {
                continue;
            }
            let mut joined = vec![ally];
            joined.extend(f.rally(world, a, &[]).into_iter().filter(|x| !taken.contains(x)));
            taken.extend(joined.iter().copied());
            if side_is_chief { chief_allies.extend(joined) } else { challenger_allies.extend(joined) }
        }
    }
    let taken: HashSet<SimId> = chief_allies.iter().chain(&challenger_allies).copied().collect();
    for &k in &chief_kin {
        if k != challenger && !challenger_kin.contains(&k) && !taken.contains(&k) && world.tribe.members.contains(&k)
            && world.rng.gen_bool(kin_join_chance(world, world.sim(k)) as f64) {
                chief_allies.push(k);
            }
    }
    let taken: HashSet<SimId> = chief_allies.iter().chain(&challenger_allies).copied().collect();
    for &k in &challenger_kin {
        if k != chief && !chief_kin.contains(&k) && !taken.contains(&k) && world.tribe.members.contains(&k)
            && world.rng.gen_bool(kin_join_chance(world, world.sim(k)) as f64) {
                challenger_allies.push(k);
            }
    }
    let division = world.tribe.customs[culture::DIVISION];
    let bonus = |allies: &[SimId]| {
        allies.iter().map(|&a| social::fighting_power(world.sim(a), division)).sum::<f32>() / POWER_PER_ROLL_BONUS
    };
    let (chief_bonus, challenger_bonus) = (bonus(&chief_allies) + INCUMBENCY, bonus(&challenger_allies));

    world.stats.challenges += 1;
    world.stats.allies_in_challenges += (chief_allies.len() + challenger_allies.len()) as u32;
    let lone = challenger_allies.is_empty();
    if lone {
        world.stats.lone_challenges += 1;
    }
    let chief_holds = combat::duel_with_backing(
        &world.sims[chief as usize],
        chief_bonus,
        &world.sims[challenger as usize],
        challenger_bonus,
        &mut world.rng,
    );
    let (loser, losing_allies) = if chief_holds { (challenger, challenger_allies) } else { (chief, chief_allies) };
    if world.rng.gen_bool(LOSER_DEATH_CHANCE) {
        world.kill(loser, DeathCause::Challenge);
    }
    for ally in losing_allies {
        if world.rng.gen_bool(ALLY_DEATH_CHANCE) {
            world.kill(ally, DeathCause::Challenge);
        }
    }
    if chief_holds {
        return;
    }
    // Winning the fight deposes the chief. Taking their place needs a following:
    // a challenger whose side is too small to rule leaves the tribe leaderless.
    world.stats.successful_challenges += 1;
    if lone {
        world.stats.lone_successes += 1;
    }
    end_reign(world);
    let share = side_strength(world, f, ci) / total_strength(f);
    if world.sim(challenger).alive && share >= LAPSE_SHARE {
        install_chief(world, challenger);
    } else {
        world.stats.depositions += 1;
    }
}

/// Factions outside the ruling one accumulate grievance when their members go
/// hungry or are shut out. An aggrieved faction presses the chief to share,
/// and wins a concession if it is strong enough; one too weak to press or to
/// fight may leave to found its own tribe. Without a chief, factions measure
/// themselves against the strongest other network. Returns whether a faction left.
fn faction_stage(world: &mut World, f: &Factions, prefs: &[culture::Customs]) -> bool {
    let n = f.len();
    if n == 0 {
        return false;
    }
    let chief = world.tribe.chief;
    let cp = chief.and_then(|c| f.pos_of(c));
    let ruling = cp.map(|c| f.root[c] as usize);
    let mut hunger = vec![0.0f32; n];
    let mut size = vec![0usize; n];
    for i in 0..n {
        let r = f.root[i] as usize;
        hunger[r] += world.sim(f.adults[i]).starvation.max(0.0);
        size[r] += 1;
    }
    let shut_out = chief.is_some() && world.tribe.policy == Policy::KinFirst;
    let chief_kin: HashSet<SimId> = chief.map(|c| kin_of(world, c).into_iter().collect()).unwrap_or_default();
    let customs = culture::of(&world.tribe);
    // How much of each network's discontent is about customs rather than food.
    let mut over_customs = vec![0.0f32; n];
    let mut leaders: Vec<usize> = (0..n).filter(|&i| f.root[i] as usize == i).collect();
    for &r in &leaders {
        let leader = f.adults[r];
        over_customs[r] = culture::GAP_GRIEVANCE * (culture::gap(prefs[r], customs) - culture::TOLERANCE).max(0.0);
        let sim = world.sim_mut(leader);
        if Some(r) == ruling {
            sim.grievance = 0.0;
            continue;
        }
        let excluded = if shut_out && !chief_kin.contains(&leader) { EXCLUSION_GRIEVANCE } else { 0.0 };
        sim.grievance = sim.grievance * GRIEVANCE_DECAY + hunger[r] / size[r] as f32 + excluded + over_customs[r];
    }

    let chief_side = cp.map(|c| side_strength(world, f, c).max(1.0));
    let strongest: Vec<(usize, f32)> = {
        let mut top: Vec<(usize, f32)> = leaders.iter().map(|&r| (r, f.expected[r])).collect();
        top.sort_by(|a, b| b.1.total_cmp(&a.1));
        top.truncate(2);
        top
    };
    leaders.shuffle(&mut world.rng);
    let mut pressed = false;
    for r in leaders {
        if Some(r) == ruling || size[r] < 2 {
            continue;
        }
        let rival = chief_side.unwrap_or_else(|| {
            strongest.iter().find(|(i, _)| *i != r).map(|&(_, s)| s).unwrap_or(1.0).max(1.0)
        });
        let grievance = world.sim(f.adults[r]).grievance;
        let pressure = side_strength(world, f, r) / rival;
        if grievance > SPLIT_THRESHOLD
            && size[r] >= MIN_SPLIT_ADULTS
            && n - size[r] >= MIN_SPLIT_ADULTS
            && world.rng.gen_bool(
                (SPLIT_RATE * ((1.0 - pressure.min(1.0)) * (1.5 - world.tribe.cohesion)) as f64).clamp(0.0, 1.0),
            )
        {
            social::split(world, f, r);
            return true;
        }
        // A network presses for what it is aggrieved about: customs, or food.
        let about_customs = over_customs[r] > hunger[r] / size[r] as f32;
        let sharing = matches!(world.tribe.policy, Policy::Need | Policy::Equal);
        if chief.is_some()
            && !pressed
            && grievance > ADVOCACY_THRESHOLD
            && (about_customs || !sharing)
            && world.month >= world.tribe.concession_until
        {
            pressed = true;
            if world.rng.gen_bool((ADVOCACY_RATE * pressure as f64).clamp(0.0, 1.0)) {
                if about_customs {
                    culture::concede(world, prefs[r]);
                    world.tribe.concession_until = world.month + CONCESSION_MONTHS;
                    world.stats.custom_concessions += 1;
                } else {
                    world.tribe.concession_until = world.month + CONCESSION_MONTHS;
                    world.stats.concessions += 1;
                }
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    fn world(election: ElectionMethod, population: u32) -> World {
        let cfg = Config {
            capacity: 100.0,
            grid: 8,
            founding_tribes: 1,
            starting_population: population,
            years: 0,
            election,
            forced_policy: None,
            challenges: true,
            mutation_rate: 0.01,
            spoilage: 0.05,
        };
        let mut w = World::new(cfg, 42);
        w.activate(0);
        w.tribe.customs[culture::DIVISION] = 0.0;
        w
    }

    #[test]
    fn tournament_picks_one_contender_and_does_not_grow() {
        // The Python bracket appended winners to the list it was iterating,
        // and duelled candidate 0 against themselves.
        let mut w = world(ElectionMethod::Tournament, 13);
        let contenders = w.tribe.members.clone();
        let winner = tournament(&mut w, contenders.clone()).unwrap();
        assert!(contenders.contains(&winner));
    }

    #[test]
    fn strongest_usually_wins_tournament() {
        let mut w = world(ElectionMethod::Tournament, 16);
        let contenders = w.tribe.members.clone();
        let strongest = *contenders.iter().max_by(|&&a, &&b| w.sim(a).combat_power().total_cmp(&w.sim(b).combat_power())).unwrap();
        let weakest = *contenders.iter().min_by(|&&a, &&b| w.sim(a).combat_power().total_cmp(&w.sim(b).combat_power())).unwrap();
        let (mut strong_wins, mut weak_wins) = (0, 0);
        for _ in 0..500 {
            let winner = tournament(&mut w, contenders.clone()).unwrap();
            strong_wins += (winner == strongest) as u32;
            weak_wins += (winner == weakest) as u32;
        }
        assert!(strong_wins > weak_wins, "strongest {strong_wins} vs weakest {weak_wins}");
    }

    fn follow(w: &mut World, clients: &[SimId], patron: SimId) {
        for &c in clients {
            w.sim_mut(c).patron = Some(patron);
        }
    }

    #[test]
    fn unopposed_bid_is_accepted() {
        let mut w = world(ElectionMethod::Tournament, 4);
        let m = w.tribe.members.clone();
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 90.0);
        follow(&mut w, &m[1..], m[0]);
        let f = Factions::build(&mut w);
        resolve_bid(&mut w, &f, f.pos_of(m[0]).unwrap());
        f.release(&mut w);
        assert_eq!(w.tribe.chief, Some(m[0]));
        assert_eq!(w.stats.bids_accepted, 1);
    }

    #[test]
    fn succession_needs_the_network_to_hold() {
        // A strong network: the dead chief's clients lead most of the tribe.
        let mut w = world(ElectionMethod::Elder, 8);
        let m = w.tribe.members.clone();
        for &id in &m {
            w.sim_mut(id).traits.set(Trait::Ambition, 80.0);
        }
        follow(&mut w, &m[3..7], m[1]);
        w.tribe.vacated_network = vec![m[1], m[2]];
        let f = Factions::build(&mut w);
        succession(&mut w, &f);
        f.release(&mut w);
        let successor = w.tribe.chief.expect("network held, so someone succeeds");
        assert!(m[1..7].contains(&successor));
        assert_eq!(w.stats.successions, 1);

        // A network reduced to one isolated member lapses.
        let mut w = world(ElectionMethod::Elder, 8);
        let m = w.tribe.members.clone();
        follow(&mut w, &m[1..7], m[0]);
        w.tribe.vacated_network = vec![m[7]];
        let f = Factions::build(&mut w);
        succession(&mut w, &f);
        f.release(&mut w);
        assert_eq!(w.tribe.chief, None);
        assert_eq!(w.stats.lapses, 1);
    }

    #[test]
    fn heir_is_eldest_living_adult_child() {
        let mut w = world(ElectionMethod::Hereditary, 2);
        let chief = w.tribe.members[0];
        let other = w.tribe.members[1];
        let g = w.sim(chief).genome.clone();
        let older = w.add_sim(g.clone(), Some(other), Some(chief), crate::sim::ages::ADULT + 50);
        let younger = w.add_sim(g.clone(), Some(other), Some(chief), crate::sim::ages::ADULT + 10);
        let child = w.add_sim(g, Some(other), Some(chief), 30);
        w.sim_mut(chief).children = vec![younger, older, child];
        w.tribe.members.extend([older, younger, child]);
        w.tribe.last_chief = Some(chief);
        assert_eq!(heir(&w), Some(older));
        w.sim_mut(older).alive = false;
        assert_eq!(heir(&w), Some(younger));
    }
}
