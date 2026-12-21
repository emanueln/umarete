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
    /// The previous chief's eldest living adult child, otherwise their heir.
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
/// Baseline chance another faction leader resists a claim.
const RESIST_BASE: f32 = 0.2;
/// Share of the tribe's strength a deposed challenger needs to rule.
const DEPOSITION_MIN_SHARE: f32 = 0.3;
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
/// Prestige a patron earns each month for each free client.
const PATRON_PRESTIGE: f32 = 0.02;
/// Free clients worth honour to a patron: roughly a household.
const PATRON_PRESTIGE_CAP: usize = 6;

pub fn politics_stage(world: &mut World) {
    let factions = Factions::build(world);
    world.tribe.cohesion = social::cohesion(world, &factions);
    // Customs: clients take after their patrons' views, and the ruling network
    // (or, without a chief, the consensus) pulls the tribe's customs its way.
    culture::conform(world);
    let prefs = culture::network_preferences(world, &factions);
    culture::update_customs(world, &factions, &prefs);
    grant_patron_prestige(world, &factions);
    let lieutenants = lieutenants::update_unrest(world, &factions, &prefs);
    let mut exiled = false;
    let mut ties_changed = false;
    if world.tribe.chief.is_none() {
        if world.tribe.seat_heir.is_some() {
            ties_changed = succession(world, &factions);
        }
        if world.tribe.chief.is_none() {
            ties_changed |= claim_stage(world, &factions);
            if world.tribe.chief.is_none() {
                world.stats.chiefless_months += 1;
            }
        }
    } else if world.cfg.challenges {
        exiled = challenge_stage(world, &factions);
    }
    let split = exiled || ties_changed || faction_stage(world, &factions, &prefs);
    if !split {
        if world.cfg.challenges {
            takeover_stage(world, &factions, &lieutenants, &prefs);
        }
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

/// A patron's following is their standing: every free client adds a little
/// prestige each month, up to a household's worth.
fn grant_patron_prestige(world: &mut World, f: &Factions) {
    for i in 0..f.len() {
        let free = f
            .clients(i)
            .iter()
            .map(|&c| f.adults[c as usize])
            .filter(|&id| !world.sim(id).is_bound(world.month))
            .count();
        let gain = PATRON_PRESTIGE * free.min(PATRON_PRESTIGE_CAP) as f32;
        let patron = world.sim_mut(f.adults[i]);
        patron.prestige += gain;
        world.stats.patron_prestige += gain;
    }
}

fn candidates(world: &World, f: &Factions) -> Vec<SimId> {
    f.adults
        .iter()
        .copied()
        .filter(|&id| world.sim(id).t(Trait::Ambition) > AMBITION_THRESHOLD && !world.sim(id).is_bound(world.month))
        .collect()
}

fn install_chief(world: &mut World, id: SimId) -> bool {
    let changed = world.sim(id).patron.is_some();
    world.tribe.chief = Some(id);
    world.tribe.last_chief = Some(id);
    world.tribe.chief_since = world.month;
    world.tribe.concession_until = 0;
    world.sim_mut(id).patron = None;
    changed
}

/// Called whenever a reign ends, by death or by losing a challenge.
pub fn end_reign(world: &mut World) {
    if world.tribe.chief.take().is_some() {
        let length = world.month - world.tribe.chief_since;
        world.stats.reigns.push(length);
    }
}

/// The chief died. Their estate heir awaits the tribe's confirmation.
pub fn chief_died(world: &mut World) {
    world.tribe.seat_heir = None;
    end_reign(world);
}

/// Total expected strength of every faction in the tribe.
fn total_strength(f: &Factions) -> f32 {
    (0..f.len()).filter(|&i| f.root[i] as usize == i).map(|i| f.expected[i]).sum::<f32>().max(1.0)
}

/// The estate heir is confirmed by custom. The heir always stands; other
/// candidates are the ambitious, unbound members of their network.
fn succession(world: &mut World, f: &Factions) -> bool {
    let Some(heir_id) = world.tribe.seat_heir.take() else { return false };
    let Some(heir_pos) = f.pos_of(heir_id) else {
        world.stats.lapses += 1;
        return false;
    };
    let h = world.sim(heir_id);
    if !h.alive || !h.is_adult() || h.is_bound(world.month) || !world.tribe.members.contains(&heir_id) {
        world.stats.lapses += 1;
        return false;
    }
    let mut network = f.following(heir_pos);
    network.sort_unstable();
    let mut choices = vec![heir_id];
    for &i in &network {
        let id = f.adults[i];
        let s = world.sim(id);
        if id != heir_id && s.t(Trait::Ambition) > AMBITION_THRESHOLD && !s.is_bound(world.month) && !choices.contains(&id) {
            choices.push(id);
        }
    }
    let successor = match world.tribe.election {
        ElectionMethod::Tournament => tournament(world, choices),
        ElectionMethod::Elder => choices
            .into_iter()
            .reduce(|a, b| if world.sim(b).age > world.sim(a).age { b } else { a }),
        ElectionMethod::Vote => vote(world, f, &network, choices),
        ElectionMethod::Hereditary => Some(
            heir(world)
                .filter(|&id| !world.sim(id).is_bound(world.month))
                .unwrap_or(heir_id),
        ),
    };
    let Some(successor) = successor else { return false };
    let mut changed = false;
    if successor != heir_id {
        replace_network_head(world, heir_id, successor);
        changed = true;
    }
    changed |= install_chief(world, successor);
    world.stats.successions += 1;
    changed
}

/// In a chiefless tribe, the strongest network with at least one client claims
/// the seat. Whether it changes patron ties is returned.
fn claim_stage(world: &mut World, f: &Factions) -> bool {
    let mut strongest = None;
    for i in 0..f.len() {
        if f.root[i] as usize != i || f.clients(i).is_empty() || world.sim(f.adults[i]).is_bound(world.month) {
            continue;
        }
        if strongest.is_none_or(|(_, power)| f.expected[i] > power) {
            strongest = Some((i, f.expected[i]));
        }
    }
    let Some((r, _)) = strongest else { return false };
    resolve_claim(world, f, r)
}

/// The other faction leaders decide whether to accept the claimant. Prestige
/// wins acceptance; ambition and grievance breed resistance. If nobody
/// resists, the claimant leads by consent. Otherwise they first compare sides,
/// and only a stronger claimant fights the counter-coalition.
fn resolve_claim(world: &mut World, f: &Factions, r: usize) -> bool {
    world.stats.claims += 1;
    let claimant = f.adults[r];
    let others: Vec<usize> = (0..f.len()).filter(|&i| f.root[i] as usize == i && i != r).collect();
    let top_prestige = others.iter().chain([&r]).map(|&i| world.sim(f.adults[i]).prestige).fold(0.0f32, f32::max);
    let renown = if top_prestige > 0.0 { world.sim(claimant).prestige / top_prestige } else { 0.0 };

    // Allies by marriage back the claimant. A cohesive tribe resists less.
    let allies: Vec<SimId> = social::allies_of(world, claimant);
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
        world.stats.claims_accepted += 1;
        return install_chief(world, claimant);
    }

    let own = side_strength(world, f, r, r);
    let opposition = resisters.iter().map(|&l| side_strength(world, f, l, l)).sum::<f32>();
    if own <= opposition {
        world.stats.claims_backed_down += 1;
        return false;
    }

    let mut claimant_side = f.rally(world, r, &[]);
    for ally in allies {
        if let Some(a) = f.pos_of(ally) {
            claimant_side.push(ally);
            claimant_side.extend(f.rally(world, a, &[]));
        }
    }
    let mut counter: Vec<SimId> = Vec::new();
    for &l in &resisters {
        counter.push(f.adults[l]);
        counter.extend(f.rally(world, l, &[]));
    }
    let counter_set: HashSet<SimId> = counter.iter().copied().collect();
    for k in kin_of(world, claimant) {
        if !counter_set.contains(&k)
            && !claimant_side.contains(&k)
            && world.tribe.members.contains(&k)
            && world.rng.gen_bool(kin_join_chance(world, world.sim(k)) as f64)
        {
            claimant_side.push(k);
        }
    }
    // The strongest resister fights the claimant, backed by everyone else who resisted.
    let champion = *counter
        .iter()
        .max_by(|&&a, &&b| world.sim(a).combat_power().total_cmp(&world.sim(b).combat_power()))
        .expect("at least one resister");
    let division = world.tribe.customs[culture::DIVISION];
    let bonus = |side: &[SimId], except: SimId| {
        side.iter().filter(|&&a| a != except).map(|&a| social::fighting_power(world.sim(a), division)).sum::<f32>()
            / POWER_PER_ROLL_BONUS
    };
    let (counter_bonus, claimant_bonus) = (bonus(&counter, champion), bonus(&claimant_side, claimant));
    let resisted = combat::duel_with_backing(
        &world.sims[champion as usize],
        counter_bonus,
        &world.sims[claimant as usize],
        claimant_bonus,
        &mut world.rng,
    );
    let (loser, losers) = if resisted { (claimant, claimant_side) } else { (champion, counter) };
    if world.rng.gen_bool(LOSER_DEATH_CHANCE) {
        world.kill(loser, DeathCause::Challenge);
    }
    for ally in losers {
        if ally != loser && world.rng.gen_bool(ALLY_DEATH_CHANCE) {
            world.kill(ally, DeathCause::Challenge);
        }
    }
    if !resisted && world.sim(claimant).alive {
        world.stats.claims_won += 1;
        return install_chief(world, claimant);
    }
    false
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

/// Expected strength of a leader's side: their following, plus relatives outside
/// the group led by `group` (neither `group` itself nor anyone below them).
fn side_strength(world: &World, f: &Factions, i: usize, group: usize) -> f32 {
    let id = f.adults[i];
    let kin_extra: f32 = kin_of(world, id)
        .into_iter()
        .filter(|&k| f.pos_of(k).is_none_or(|kp| kp != group && !f.is_below(kp, group)))
        .map(|k| kin_join_chance(world, world.sim(k)) * social::fighting_power(world.sim(k), world.tribe.customs[culture::DIVISION]))
        .sum();
    f.expected[i] + kin_extra
}

/// The outcome of a contest between two leaders, after the rally and the fight.
pub struct Contest {
    /// Whether the challenger beat the boss.
    pub won: bool,
    /// Whether nobody rallied behind the challenger.
    pub lone: bool,
    /// Allies who joined either side.
    pub allies: u32,
    /// Positions in `Factions` of the co-clients who sided with the challenger.
    pub rebels: Vec<usize>,
}

/// Run a fight between a boss and a challenger, both positions in `f`: rally
/// followers, co-clients through brotherhood, marriage allies and relatives,
/// then duel and roll for deaths.
pub fn contest(world: &mut World, f: &Factions, boss: usize, challenger: usize) -> Contest {
    let boss_id = f.adults[boss];
    let challenger_id = f.adults[challenger];
    // Both sides rally: followers through their patron chains, then relatives.
    // Anyone related to both leaders stays out of it.
    // Kept as sorted lists: walking a HashSet would draw random numbers in a
    // different order on every run of the same seed.
    let boss_kin: Vec<SimId> = kin_of(world, boss_id);
    let challenger_kin: Vec<SimId> = kin_of(world, challenger_id);
    // Brotherhood: the challenger's co-clients may side with them over their
    // patron, bringing their own followings.
    let mut rebels = vec![challenger];
    if f.patron[challenger] != social::NONE {
        for &b in f.clients(f.patron[challenger] as usize) {
            let b = b as usize;
            let chance = world.sim(f.adults[b]).t(Trait::Loyalty) / 100.0 * BROTHERHOOD;
            if b != challenger && world.rng.gen_bool(chance as f64) {
                rebels.push(b);
            }
        }
    }
    let mut boss_allies: Vec<SimId> = f.rally(world, boss, &rebels);
    let mut challenger_allies: Vec<SimId> = Vec::new();
    for &b in &rebels {
        if b != challenger {
            challenger_allies.push(f.adults[b]);
        }
        challenger_allies.extend(f.rally(world, b, &[]));
    }
    // Factions allied by marriage come to their ally's aid. For a chief
    // challenge the chief and the challenger's network leader are the two
    // sides, as they always have been. Inside a network only a side whose
    // leader is a network root may call on marriage allies; the challenger
    // follows their boss, so they are not a root, and the allies of the whole
    // network's root must not come for them.
    let chief_level = Some(boss_id) == world.tribe.chief;
    let mut side_leaders: Vec<(SimId, bool)> = Vec::new();
    if chief_level {
        side_leaders.push((boss_id, true));
        side_leaders.push((f.adults[f.root[challenger] as usize], false));
    } else {
        if f.root[boss] as usize == boss {
            side_leaders.push((boss_id, true));
        }
        if f.root[challenger] as usize == challenger {
            side_leaders.push((challenger_id, false));
        }
    }
    let mut taken: HashSet<SimId> = boss_allies.iter().chain(&challenger_allies).copied().collect();
    taken.insert(boss_id);
    taken.insert(challenger_id);
    for (leader, side_is_boss) in side_leaders {
        for ally in social::allies_of(world, leader) {
            let Some(a) = f.pos_of(ally) else { continue };
            if taken.contains(&ally) || !world.rng.gen_bool(ALLIANCE_TURNOUT) {
                continue;
            }
            let mut joined = vec![ally];
            joined.extend(f.rally(world, a, &[]).into_iter().filter(|x| !taken.contains(x)));
            taken.extend(joined.iter().copied());
            if side_is_boss { boss_allies.extend(joined) } else { challenger_allies.extend(joined) }
        }
    }
    let taken: HashSet<SimId> = boss_allies.iter().chain(&challenger_allies).copied().collect();
    for &k in &boss_kin {
        if k != challenger_id && !challenger_kin.contains(&k) && !taken.contains(&k) && world.tribe.members.contains(&k)
            && world.rng.gen_bool(kin_join_chance(world, world.sim(k)) as f64) {
                boss_allies.push(k);
            }
    }
    let taken: HashSet<SimId> = boss_allies.iter().chain(&challenger_allies).copied().collect();
    for &k in &challenger_kin {
        if k != boss_id && !boss_kin.contains(&k) && !taken.contains(&k) && world.tribe.members.contains(&k)
            && world.rng.gen_bool(kin_join_chance(world, world.sim(k)) as f64) {
                challenger_allies.push(k);
            }
    }
    let division = world.tribe.customs[culture::DIVISION];
    let bonus = |allies: &[SimId]| {
        allies.iter().map(|&a| social::fighting_power(world.sim(a), division)).sum::<f32>() / POWER_PER_ROLL_BONUS
    };
    let (boss_bonus, challenger_bonus) = (bonus(&boss_allies) + INCUMBENCY, bonus(&challenger_allies));

    let lone = challenger_allies.is_empty();
    let allies = (boss_allies.len() + challenger_allies.len()) as u32;
    let boss_holds = combat::duel_with_backing(
        &world.sims[boss_id as usize],
        boss_bonus,
        &world.sims[challenger_id as usize],
        challenger_bonus,
        &mut world.rng,
    );
    let (loser, losing_allies) = if boss_holds { (challenger_id, challenger_allies) } else { (boss_id, boss_allies) };
    if world.rng.gen_bool(LOSER_DEATH_CHANCE) {
        world.kill(loser, DeathCause::Challenge);
    }
    for ally in losing_allies {
        if world.rng.gen_bool(ALLY_DEATH_CHANCE) {
            world.kill(ally, DeathCause::Challenge);
        }
    }
    Contest {
        won: !boss_holds,
        lone,
        allies,
        rebels: rebels.into_iter().filter(|&r| r != challenger).collect(),
    }
}

fn ambition_drive(ambition: f32) -> f64 {
    ((ambition - AMBITION_THRESHOLD) / (100.0 - AMBITION_THRESHOLD)) as f64
}

fn challenge_probability(drive: f64, confidence: f64) -> f64 {
    (CHALLENGE_RATE * drive * confidence * confidence).clamp(0.0, 1.0)
}

/// Each month a few ambitious rivals size up the chief and their coalition. A
/// challenger needs a coalition of their own: alone against a well-backed chief
/// they rarely dare, and almost never win. Returns whether a failed challenger
/// was thrown out and founded a new tribe, so the rest of the month is skipped.
fn challenge_stage(world: &mut World, f: &Factions) -> bool {
    let Some(chief) = world.tribe.chief else { return false };
    let Some(cp) = f.pos_of(chief) else { return false };
    let chief_side = side_strength(world, f, cp, f.root[cp] as usize);
    let contenders: Vec<SimId> = candidates(world, f).into_iter().filter(|&id| id != chief).collect();
    let contenders = social::sample(&contenders, RIVALS, &mut world.rng);

    let mut challenger = None;
    for id in contenders {
        let i = f.pos_of(id).expect("candidates are adults in the tribe");
        let sim = world.sim(id);
        let inside = f.is_below(i, cp);
        // A rebel inside the chief's following takes their own followers with them.
        let opposition = if inside { chief_side - f.expected[i] } else { chief_side };
        let own = side_strength(world, f, i, f.root[i] as usize);
        let confidence = (own / opposition.max(1.0)).clamp(0.0, 2.0) as f64;
        let grievance = world.sim(f.adults[f.root[i] as usize]).grievance.max(sim.grievance);
        let mut drive = ambition_drive(sim.t(Trait::Ambition));
        drive *= 1.0 + grievance as f64;
        if inside {
            drive *= 1.0 - sim.t(Trait::Loyalty) as f64 / 100.0;
        }
        if world.rng.gen_bool(challenge_probability(drive, confidence)) {
            challenger = Some((id, i));
            break;
        }
    }
    let Some((challenger, ci)) = challenger else { return false };

    let result = contest(world, f, cp, ci);
    world.stats.challenges += 1;
    world.stats.allies_in_challenges += result.allies;
    if result.lone {
        world.stats.lone_challenges += 1;
    }
    if !result.won {
        return resolve_failed_challenge(world, f, cp, ci, &result.rebels, true);
    }
    // Winning the fight deposes the chief. Taking their place needs a following:
    // a challenger whose side is too small to rule leaves the tribe leaderless.
    world.stats.successful_challenges += 1;
    if result.lone {
        world.stats.lone_successes += 1;
    }
    end_reign(world);
    let share = side_strength(world, f, ci, f.root[ci] as usize) / total_strength(f);
    if world.sim(challenger).alive && share >= DEPOSITION_MIN_SHARE {
        install_chief(world, challenger);
    } else {
        world.stats.depositions += 1;
    }
    false
}

/// Mean hunger of the boss's following outside the challenger's, capped at 1.
fn discontent_with_boss(world: &World, f: &Factions, boss: usize, challenger: usize) -> f32 {
    let below: HashSet<usize> = f.following(challenger).into_iter().collect();
    let mut sum = 0.0f32;
    let mut n = 0u32;
    for p in f.following(boss) {
        if below.contains(&p) {
            continue;
        }
        sum += world.sim(f.adults[p]).starvation.max(0.0);
        n += 1;
    }
    if n > 0 { (sum / n as f32).min(1.0) } else { 0.0 }
}

/// A lieutenant may try to take over their patron by the same rules as a
/// challenge to the chief. At most one attempt is made per tribe per month,
/// because the snapshot `f` is out of date after it.
fn takeover_stage(
    world: &mut World,
    f: &Factions,
    list: &[lieutenants::Lieutenant],
    _prefs: &[culture::Customs],
) {
    let mut order: Vec<usize> = (0..list.len()).collect();
    order.shuffle(&mut world.rng);
    for idx in order {
        let l = &list[idx];
        let (boss, challenger) = (l.boss, l.pos);
        let Some(&boss_id) = f.adults.get(boss) else { continue };
        let Some(&challenger_id) = f.adults.get(challenger) else { continue };
        let (boss_alive, challenger_alive) = (world.sim(boss_id).alive, world.sim(challenger_id).alive);
        if !boss_alive || !challenger_alive || Some(boss_id) == world.tribe.chief {
            continue;
        }
        let (patron, bound, ambition, unrest, loyalty) = {
            let s = world.sim(challenger_id);
            (
                s.patron,
                s.is_bound(world.month),
                s.t(Trait::Ambition),
                s.unrest,
                s.t(Trait::Loyalty),
            )
        };
        if patron != Some(boss_id) || bound || ambition <= AMBITION_THRESHOLD {
            continue;
        }
        let own = side_strength(world, f, challenger, boss);
        let opposition = (side_strength(world, f, boss, boss) - f.expected[challenger]).max(1.0);
        let confidence = (own / opposition).clamp(0.0, 2.0) as f64;
        let drive = ambition_drive(ambition) * (1.0 + unrest as f64) * (1.0 - loyalty as f64 / 100.0);
        if !world.rng.gen_bool(challenge_probability(drive, confidence)) {
            continue;
        }
        world.stats.takeovers += 1;

        // The boss's people, tired of their hunger, may accept the challenger
        // without a fight if the challenger is held in greater prestige.
        let challenger_prestige = world.sim(challenger_id).prestige;
        let boss_prestige = world.sim(boss_id).prestige;
        let total_prestige = challenger_prestige + boss_prestige;
        let prestige_share = if total_prestige > 0.0 { challenger_prestige / total_prestige } else { 0.0 };
        let discontent = discontent_with_boss(world, f, boss, challenger);
        let accept_chance = (prestige_share * discontent).clamp(0.0, 1.0) as f64;
        if world.rng.gen_bool(accept_chance) {
            world.stats.takeovers_accepted += 1;
            install_takeover(world, f, boss, challenger);
        } else {
            let result = contest(world, f, boss, challenger);
            if result.won {
                world.stats.takeovers_won += 1;
                install_takeover(world, f, boss, challenger);
            } else {
                resolve_failed_challenge(world, f, boss, challenger, &result.rebels, false);
            }
        }
        return;
    }
}

/// A challenger takes the boss's place. It is the same network, so patron ties
/// move directly rather than through `change_patron`: nobody defaults on debts.
fn install_takeover(world: &mut World, f: &Factions, boss: usize, challenger: usize) {
    replace_network_head(world, f.adults[boss], f.adults[challenger]);
}

/// Move a network's place to another person. A challenger already inside it
/// takes the old head's patron. Someone from outside becomes a root instead,
/// so an outside patron can never close a cycle. Their own clients stay put.
fn replace_network_head(world: &mut World, old_head: SimId, new_head: SimId) {
    if old_head == new_head {
        return;
    }
    let old_patron = world.sim(old_head).patron;
    let boss_was_root = old_patron.is_none();
    let mut below = new_head;
    let mut seen = HashSet::new();
    let inside = loop {
        if !seen.insert(below) {
            break false;
        }
        let Some(patron) = world.sim(below).patron else { break false };
        if patron == old_head {
            break true;
        }
        below = patron;
    };
    // Other direct clients of the old head still alive and following them,
    // captives included, move with the network.
    let clients: Vec<SimId> = world
        .tribe
        .members
        .iter()
        .copied()
        .filter(|&m| {
            let s = world.sim(m);
            s.alive && m != new_head && s.patron == Some(old_head)
        })
        .collect();
    if boss_was_root {
        let store = std::mem::take(&mut world.sim_mut(old_head).store);
        world.sim_mut(new_head).store += store;
        social::transfer_alliances(world, old_head, new_head);
    }
    let s = world.sim_mut(new_head);
    s.patron = if inside { old_patron } else { None };
    s.unrest = 0.0;
    for c in clients {
        if world.sim(c).alive && world.sim(c).patron == Some(old_head) {
            world.sim_mut(c).patron = Some(new_head);
        }
    }
    if world.sim(old_head).alive {
        world.sim_mut(old_head).patron = Some(new_head);
    }
}

/// A forgiven challenger stays where they are, loses half their prestige and calms down.
fn forgive_challenger(world: &mut World, challenger_id: SimId) {
    let s = world.sim_mut(challenger_id);
    s.prestige *= 0.5;
    s.unrest = 0.0;
}

/// Chance a losing challenger is forgiven by the boss: generosity, or even
/// more for close kin, and certain if the boss somehow died in the fight.
fn forgiveness_chance(world: &World, boss_id: SimId, challenger_id: SimId) -> f64 {
    if !world.sim(boss_id).alive {
        return 1.0;
    }
    social::generosity_chance(world.sim(boss_id), world.sim(challenger_id))
}

/// Rebel co-clients still alive and not bound, as positions and ids.
fn live_rebels(world: &World, f: &Factions, challenger_id: SimId, rebels: &[usize]) -> Vec<(usize, SimId)> {
    let mut out = Vec::new();
    for &pos in rebels {
        let Some(&id) = f.adults.get(pos) else { continue };
        if id == challenger_id {
            continue;
        }
        let s = world.sim(id);
        if s.alive && !s.is_bound(world.month) {
            out.push((pos, id));
        }
    }
    out
}

fn rebels_follow_challenger(world: &mut World, rebels: &[(usize, SimId)], challenger_id: SimId) {
    for &(_, id) in rebels {
        if world.sim(id).patron != Some(challenger_id) {
            social::change_patron(world, id, Some(challenger_id));
        }
    }
}

/// Throw a failed challenger out of their network: they become independent,
/// defaulting on debts, and surviving unbound rebels follow them.
fn throw_out_from_network(world: &mut World, f: &Factions, challenger: usize, rebels: &[usize]) {
    let challenger_id = f.adults[challenger];
    let live = live_rebels(world, f, challenger_id, rebels);
    social::change_patron(world, challenger_id, None);
    rebels_follow_challenger(world, &live, challenger_id);
}

/// Throw a failed chief challenger out of the tribe: they and their rebels
/// found a new tribe if that leaves enough adults on both sides, otherwise
/// (if they were in the chief's network) they become independents in the tribe.
/// Returns whether a new tribe was founded.
fn throw_out_from_tribe(world: &mut World, f: &Factions, challenger: usize, rebels: &[usize]) -> bool {
    let challenger_id = f.adults[challenger];
    let live = live_rebels(world, f, challenger_id, rebels);
    let chief = world.tribe.chief;
    let in_chief_network = chief.is_some_and(|c| social::leader_of(world, challenger_id) == c);
    let mut leaders = vec![challenger];
    leaders.extend(live.iter().map(|&(pos, _)| pos));
    let (leave, stay) = social::split_adult_counts(world, f, &leaders);
    if leave >= MIN_SPLIT_ADULTS && stay >= MIN_SPLIT_ADULTS {
        rebels_follow_challenger(world, &live, challenger_id);
        social::split(world, f, &leaders);
        return true;
    }
    if in_chief_network {
        social::change_patron(world, challenger_id, None);
        rebels_follow_challenger(world, &live, challenger_id);
    }
    false
}

/// Resolve what happens to a challenger who lost, at either level. Returns
/// whether a new tribe was founded by exiles.
fn resolve_failed_challenge(
    world: &mut World,
    f: &Factions,
    boss: usize,
    challenger: usize,
    rebels: &[usize],
    chief_level: bool,
) -> bool {
    let boss_id = f.adults[boss];
    let challenger_id = f.adults[challenger];
    if !world.sim(challenger_id).alive {
        return false;
    }
    let forgiven = !world.sim(boss_id).alive
        || world.rng.gen_bool(forgiveness_chance(world, boss_id, challenger_id).clamp(0.0, 1.0));
    if forgiven {
        forgive_challenger(world, challenger_id);
        if chief_level {
            world.stats.challenges_forgiven += 1;
        } else {
            world.stats.takeovers_forgiven += 1;
        }
        return false;
    }
    if chief_level {
        world.stats.challenges_thrown_out += 1;
        let founded = throw_out_from_tribe(world, f, challenger, rebels);
        if founded {
            world.stats.exile_tribes += 1;
        }
        founded
    } else {
        world.stats.takeovers_thrown_out += 1;
        throw_out_from_network(world, f, challenger, rebels);
        false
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

    let chief_side = cp.map(|c| side_strength(world, f, c, f.root[c] as usize).max(1.0));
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
        let pressure = side_strength(world, f, r, f.root[r] as usize) / rival;
        if grievance > SPLIT_THRESHOLD
            && size[r] >= MIN_SPLIT_ADULTS
            && n - size[r] >= MIN_SPLIT_ADULTS
            && world.rng.gen_bool(
                (SPLIT_RATE * ((1.0 - pressure.min(1.0)) * (1.5 - world.tribe.cohesion)) as f64).clamp(0.0, 1.0),
            )
        {
            social::split(world, f, &[r]);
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
    use crate::sim::ages;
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

    fn strength(w: &mut World, id: SimId, power: f32) {
        w.sim_mut(id).traits.set(Trait::Strength, power);
        w.sim_mut(id).traits.set(Trait::Dexterity, power);
        w.sim_mut(id).traits.set(Trait::Constitution, power);
    }

    fn assert_no_patron_cycles(w: &World) {
        for &id in &w.tribe.members {
            let mut seen = HashSet::new();
            let mut at = id;
            while let Some(patron) = w.sim(at).patron {
                assert!(seen.insert(patron), "patron cycle from {id}");
                at = patron;
            }
        }
    }

    #[test]
    fn tournament_confirms_the_heir_when_they_are_the_only_candidate() {
        let mut w = world(ElectionMethod::Tournament, 4);
        let m = w.tribe.members.clone();
        for &id in &m {
            w.sim_mut(id).traits.set(Trait::Ambition, 0.0);
        }
        w.sim_mut(m[1]).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(m[1]).bound_until = w.month + 12;
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.tribe.seat_heir = Some(m[0]);
        let f = Factions::build(&mut w);
        succession(&mut w, &f);
        f.release(&mut w);
        assert_eq!(w.tribe.chief, Some(m[0]));
        assert_eq!(w.stats.successions, 1);
    }

    #[test]
    fn elder_chooses_two_levels_below_the_heir_and_takes_the_whole_network() {
        let mut w = world(ElectionMethod::Elder, 6);
        let m = w.tribe.members.clone();
        for &id in &m {
            w.sim_mut(id).traits.set(Trait::Ambition, 0.0);
            w.sim_mut(id).age = ages::ADULT;
        }
        w.sim_mut(m[2]).traits.set(Trait::Ambition, 80.0);
        w.sim_mut(m[2]).age = ages::ADULT + 100;
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[1]);
        w.sim_mut(m[3]).patron = Some(m[2]);
        w.sim_mut(m[4]).patron = Some(m[0]);
        w.sim_mut(m[0]).store = 5.0;
        w.sim_mut(m[2]).store = 2.0;
        let pair = |a: SimId, b: SimId| (a.min(b), a.max(b));
        w.tribe.alliances = vec![pair(m[0], m[5])];
        w.tribe.seat_heir = Some(m[0]);
        let f = Factions::build(&mut w);
        assert!(succession(&mut w, &f));
        f.release(&mut w);

        assert_eq!(w.tribe.chief, Some(m[2]));
        assert_eq!(w.sim(m[2]).patron, None);
        assert_eq!(w.sim(m[0]).patron, Some(m[2]));
        assert_eq!(w.sim(m[1]).patron, Some(m[2]));
        assert_eq!(w.sim(m[3]).patron, Some(m[2]));
        assert_eq!(w.sim(m[4]).patron, Some(m[2]));
        assert_eq!(w.sim(m[2]).store, 7.0);
        assert_eq!(w.tribe.alliances, vec![pair(m[2], m[5])]);
        assert_eq!(w.stats.successions, 1);
        assert_no_patron_cycles(&w);
    }

    #[test]
    fn vote_backs_the_standing_heir_over_an_ambitious_client() {
        let mut w = world(ElectionMethod::Vote, 3);
        let m = w.tribe.members.clone();
        for &id in &m {
            w.sim_mut(id).traits.set(Trait::Ambition, 0.0);
        }
        w.sim_mut(m[1]).traits.set(Trait::Ambition, 80.0);
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.tribe.seat_heir = Some(m[0]);
        let f = Factions::build(&mut w);
        succession(&mut w, &f);
        f.release(&mut w);
        assert_eq!(w.tribe.chief, Some(m[0]), "the two votes tie and the heir is earlier");
        assert_eq!(w.stats.successions, 1);
    }

    #[test]
    fn hereditary_child_from_another_network_keeps_their_own_clients_without_a_cycle() {
        let mut w = world(ElectionMethod::Hereditary, 5);
        let m = w.tribe.members.clone();
        w.tribe.last_chief = Some(m[0]);
        w.sim_mut(m[0]).children = vec![m[2]];
        w.sim_mut(m[2]).mother = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[3]);
        w.sim_mut(m[4]).patron = Some(m[2]);
        w.tribe.seat_heir = Some(m[1]);
        w.sim_mut(m[1]).store = 6.0;
        let f = Factions::build(&mut w);
        assert!(succession(&mut w, &f));
        f.release(&mut w);

        assert_eq!(w.tribe.chief, Some(m[2]));
        assert_eq!(w.sim(m[2]).patron, None);
        assert_eq!(w.sim(m[4]).patron, Some(m[2]), "their own clients stay with them");
        assert_eq!(w.sim(m[1]).patron, Some(m[2]));
        assert_eq!(w.sim(m[2]).store, 6.0);
        let mut seen = HashSet::new();
        let mut at = m[4];
        while let Some(patron) = w.sim(at).patron {
            assert!(seen.insert(patron), "patron cycle");
            at = patron;
        }
        assert_eq!(at, m[2]);
    }

    #[test]
    fn patron_prestige_counts_only_free_clients() {
        let mut w = world(ElectionMethod::Tournament, 6);
        let m = w.tribe.members.clone();
        follow(&mut w, &m[1..4], m[0]);
        follow(&mut w, &m[4..6], m[0]);
        for &id in &m[4..6] {
            w.sim_mut(id).bound_until = w.month + 12;
        }
        w.sim_mut(m[0]).prestige = 1.0;
        let f = Factions::build(&mut w);
        grant_patron_prestige(&mut w, &f);
        f.release(&mut w);
        assert_eq!(w.sim(m[0]).prestige, 1.0 + PATRON_PRESTIGE * 3.0);
        assert_eq!(w.stats.patron_prestige, PATRON_PRESTIGE * 3.0);
    }

    #[test]
    fn patron_prestige_is_capped_at_a_household_of_clients() {
        let mut w = world(ElectionMethod::Tournament, 9);
        let m = w.tribe.members.clone();
        follow(&mut w, &m[1..], m[0]);
        let f = Factions::build(&mut w);
        grant_patron_prestige(&mut w, &f);
        f.release(&mut w);
        assert_eq!(w.sim(m[0]).prestige, PATRON_PRESTIGE * PATRON_PRESTIGE_CAP as f32);
        assert_eq!(w.stats.patron_prestige, PATRON_PRESTIGE * PATRON_PRESTIGE_CAP as f32);
    }

    #[test]
    fn unopposed_claim_is_accepted() {
        let mut w = world(ElectionMethod::Tournament, 4);
        let m = w.tribe.members.clone();
        for &id in &m {
            w.sim_mut(id).traits.set(Trait::Ambition, 0.0);
        }
        w.tribe.cohesion = 1.5;
        follow(&mut w, &[m[1]], m[0]);
        let f = Factions::build(&mut w);
        assert!(!claim_stage(&mut w, &f));
        f.release(&mut w);
        assert_eq!(w.tribe.chief, Some(m[0]));
        assert_eq!(w.stats.claims, 1);
        assert_eq!(w.stats.claims_accepted, 1);
        assert_eq!(w.stats.claims_won, 0);
        assert_eq!(w.stats.claims_backed_down, 0);
    }

    #[test]
    fn outmatched_claimant_backs_down_without_a_fight() {
        let mut w = world(ElectionMethod::Tournament, 6);
        let m = w.tribe.members.clone();
        for &id in &m {
            strength(&mut w, id, 0.0);
            w.sim_mut(id).traits.set(Trait::Ambition, 0.0);
        }
        for &id in &m[2..5] {
            strength(&mut w, id, 100.0);
        }
        w.sim_mut(m[2]).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(m[2]).grievance = 100.0;
        w.sim_mut(m[1]).patron = Some(m[0]);
        for &id in &m[3..5] {
            w.sim_mut(id).patron = Some(m[2]);
        }
        let deaths = w.stats.deaths.iter().sum::<u32>();
        let f = Factions::build(&mut w);
        assert!(!resolve_claim(&mut w, &f, f.pos_of(m[0]).unwrap()));
        f.release(&mut w);
        assert_eq!(w.tribe.chief, None);
        assert_eq!(w.stats.claims, 1);
        assert_eq!(w.stats.claims_accepted, 0);
        assert_eq!(w.stats.claims_won, 0);
        assert_eq!(w.stats.claims_backed_down, 1);
        assert_eq!(w.stats.deaths.iter().sum::<u32>(), deaths);
    }

    #[test]
    fn nobody_with_clients_means_no_chief() {
        let mut w = world(ElectionMethod::Tournament, 4);
        politics_stage(&mut w);
        assert_eq!(w.tribe.chief, None);
        assert_eq!(w.stats.claims, 0);
        assert_eq!(w.stats.chiefless_months, 1);
    }

    #[test]
    fn succession_confirms_the_heir_without_an_ambition_or_strength_bar() {
        let mut w = world(ElectionMethod::Elder, 8);
        let m = w.tribe.members.clone();
        for &id in &m {
            w.sim_mut(id).traits.set(Trait::Ambition, 0.0);
        }
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[1]).age = ages::ADULT + 100;
        w.tribe.seat_heir = Some(m[0]);
        let f = Factions::build(&mut w);
        assert!(!succession(&mut w, &f));
        f.release(&mut w);
        assert_eq!(w.tribe.chief, Some(m[0]));
        assert_eq!(w.tribe.seat_heir, None);
        assert_eq!(w.stats.successions, 1);
        assert_eq!(w.stats.lapses, 0);
    }

    #[test]
    fn seat_heir_who_left_the_tribe_lapses() {
        let mut w = world(ElectionMethod::Elder, 3);
        let m = w.tribe.members.clone();
        w.tribe.members.retain(|&id| id != m[0]);
        w.tribe.seat_heir = Some(m[0]);
        let f = Factions::build(&mut w);
        assert!(!succession(&mut w, &f));
        f.release(&mut w);
        assert_eq!(w.tribe.chief, None);
        assert_eq!(w.tribe.seat_heir, None);
        assert_eq!(w.stats.lapses, 1);
        assert_eq!(w.stats.successions, 0);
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

    #[test]
    fn takeover_halfway_down_a_chain_leaves_grandboss_in_charge() {
        let mut w = world(ElectionMethod::Tournament, 5);
        let m = w.tribe.members.clone();
        // m0 grandboss -> m1 boss -> m2 challenger, with m3 another client of m1.
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[1]);
        w.sim_mut(m[3]).patron = Some(m[1]);
        w.sim_mut(m[2]).unrest = 1.0;
        let f = Factions::build(&mut w);
        let boss = f.pos_of(m[1]).unwrap();
        let challenger = f.pos_of(m[2]).unwrap();
        install_takeover(&mut w, &f, boss, challenger);
        f.release(&mut w);

        assert_eq!(w.sim(m[0]).patron, None, "the grandboss stays at the top");
        assert_eq!(w.sim(m[2]).patron, Some(m[0]), "the challenger takes the boss's old patron");
        assert_eq!(w.sim(m[1]).patron, Some(m[2]), "the old boss follows the challenger");
        assert_eq!(w.sim(m[3]).patron, Some(m[2]), "the other client follows the challenger");
        assert_eq!(social::leader_of(&w, m[2]), m[0]);
        assert_eq!(social::leader_of(&w, m[1]), m[0]);
        assert_eq!(w.sim(m[2]).unrest, 0.0);
    }

    #[test]
    fn takeover_at_a_root_moves_the_store_and_alliances() {
        let mut w = world(ElectionMethod::Tournament, 6);
        let m = w.tribe.members.clone();
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[0]);
        w.sim_mut(m[0]).store = 7.5;
        w.sim_mut(m[1]).store = 1.0;
        let pair = |a: SimId, b: SimId| (a.min(b), a.max(b));
        w.tribe.alliances = vec![
            pair(m[0], m[3]),
            pair(m[0], m[4]),
            pair(m[3], m[5]),
            pair(m[0], m[1]),
            pair(m[1], m[3]),
        ];
        let f = Factions::build(&mut w);
        let boss = f.pos_of(m[0]).unwrap();
        let challenger = f.pos_of(m[1]).unwrap();
        install_takeover(&mut w, &f, boss, challenger);
        f.release(&mut w);

        assert_eq!(w.sim(m[1]).patron, None, "the challenger becomes the root");
        assert_eq!(w.sim(m[0]).patron, Some(m[1]));
        assert_eq!(w.sim(m[2]).patron, Some(m[1]));
        assert_eq!(w.sim(m[0]).store, 0.0);
        assert_eq!(w.sim(m[1]).store, 8.5);
        let expected = [pair(m[1], m[3]), pair(m[1], m[4]), pair(m[3], m[5])];
        assert_eq!(w.tribe.alliances.len(), expected.len(), "duplicates and self-alliances dropped");
        for p in expected {
            assert!(w.tribe.alliances.contains(&p), "missing alliance {p:?}");
            assert_eq!(p, (p.0.min(p.1), p.0.max(p.1)));
        }
    }

    #[test]
    fn takeover_keeps_debts_with_the_network() {
        let mut w = world(ElectionMethod::Tournament, 5);
        let m = w.tribe.members.clone();
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[1]);
        w.sim_mut(m[3]).patron = Some(m[1]);
        for (id, debt, credit) in [(m[0], 1.0, 0.3), (m[1], 4.0, 0.6), (m[2], 3.0, 0.4), (m[3], 2.0, 0.7)] {
            w.sim_mut(id).debt = debt;
            w.sim_mut(id).credit = credit;
        }
        let f = Factions::build(&mut w);
        let boss = f.pos_of(m[1]).unwrap();
        let challenger = f.pos_of(m[2]).unwrap();
        install_takeover(&mut w, &f, boss, challenger);
        f.release(&mut w);

        for (id, debt, credit) in [(m[0], 1.0, 0.3), (m[1], 4.0, 0.6), (m[2], 3.0, 0.4), (m[3], 2.0, 0.7)] {
            assert_eq!(w.sim(id).debt, debt, "debt kept for {id}");
            assert_eq!(w.sim(id).credit, credit, "credit kept for {id}");
        }
        assert_eq!(w.stats.defaulted, 0.0);
    }

    #[test]
    fn bound_client_follows_the_new_boss_and_stays_bound() {
        let mut w = world(ElectionMethod::Tournament, 4);
        let m = w.tribe.members.clone();
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[0]);
        w.sim_mut(m[2]).bound_until = w.month + 12;
        let f = Factions::build(&mut w);
        let boss = f.pos_of(m[0]).unwrap();
        let challenger = f.pos_of(m[1]).unwrap();
        install_takeover(&mut w, &f, boss, challenger);
        f.release(&mut w);

        assert_eq!(w.sim(m[2]).patron, Some(m[1]));
        assert!(w.sim(m[2]).is_bound(w.month));
        assert_eq!(w.sim(m[2]).bound_until, 12);
    }

    #[test]
    fn failed_takeover_is_forgiven_or_thrown_out_by_generosity() {
        // Generosity 0: thrown out of the network with followers and rebels.
        let mut w = world(ElectionMethod::Tournament, 5);
        let m = w.tribe.members.clone();
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[1]);
        w.sim_mut(m[3]).patron = Some(m[0]);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 0.0);
        w.sim_mut(m[1]).prestige = 10.0;
        w.sim_mut(m[1]).unrest = 0.5;
        let f = Factions::build(&mut w);
        let boss = f.pos_of(m[0]).unwrap();
        let challenger = f.pos_of(m[1]).unwrap();
        let rebel = f.pos_of(m[3]).unwrap();
        assert!(!resolve_failed_challenge(&mut w, &f, boss, challenger, &[rebel], false));
        f.release(&mut w);
        assert_eq!(w.sim(m[1]).patron, None, "the challenger becomes independent");
        assert_eq!(w.sim(m[2]).patron, Some(m[1]), "their followers stay with them");
        assert_eq!(w.sim(m[3]).patron, Some(m[1]), "the rebel follows the challenger");
        assert_eq!(w.sim(m[1]).prestige, 10.0);
        assert_eq!(w.stats.takeovers_thrown_out, 1);
        assert_eq!(w.stats.takeovers_forgiven, 0);

        // Generosity 100: forgiven, half their prestige, calmer, everyone stays put.
        let mut w = world(ElectionMethod::Tournament, 5);
        let m = w.tribe.members.clone();
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[1]);
        w.sim_mut(m[3]).patron = Some(m[0]);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 100.0);
        w.sim_mut(m[1]).prestige = 10.0;
        w.sim_mut(m[1]).unrest = 0.5;
        let f = Factions::build(&mut w);
        let boss = f.pos_of(m[0]).unwrap();
        let challenger = f.pos_of(m[1]).unwrap();
        let rebel = f.pos_of(m[3]).unwrap();
        assert!(!resolve_failed_challenge(&mut w, &f, boss, challenger, &[rebel], false));
        f.release(&mut w);
        assert_eq!(w.sim(m[1]).patron, Some(m[0]), "forgiven challenger stays");
        assert_eq!(w.sim(m[1]).prestige, 5.0, "lost half their prestige");
        assert_eq!(w.sim(m[1]).unrest, 0.0);
        assert_eq!(w.sim(m[3]).patron, Some(m[0]), "rebels stay when forgiven");
        assert_eq!(w.stats.takeovers_forgiven, 1);
        assert_eq!(w.stats.takeovers_thrown_out, 0);
    }

    #[test]
    fn exiled_lieutenants_new_tribe_gets_the_customs_its_people_want() {
        let mut w = world(ElectionMethod::Tournament, 10);
        let m = w.tribe.members.clone();
        w.tribe.chief = Some(m[0]);
        // Chief m0; lieutenant m1 follows m0, m2..m4 follow m1; m5 is a rebel co-client of m0.
        w.sim_mut(m[1]).patron = Some(m[0]);
        for &id in &[m[2], m[3], m[4]] {
            w.sim_mut(id).patron = Some(m[1]);
        }
        w.sim_mut(m[5]).patron = Some(m[0]);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 0.0);
        w.sim_mut(m[0]).traits.set(Trait::KinPreference, 0.0);
        let leaving = [m[1], m[2], m[3], m[4], m[5]];
        for (i, &id) in leaving.iter().enumerate() {
            w.sim_mut(id).norms = std::array::from_fn(|k| 0.55 + 0.05 * i as f32 + 0.02 * k as f32);
        }
        let mut expected = [0.0f32; culture::COUNT];
        for &id in &leaving {
            let p = culture::preference(w.sim(id), w.tribe.standing.get(&id).copied());
            for k in 0..culture::COUNT {
                expected[k] += p[k];
            }
        }
        for v in &mut expected {
            *v /= leaving.len() as f32;
        }
        let f = Factions::build(&mut w);
        let prefs = culture::network_preferences(&w, &f);
        let boss = f.pos_of(m[0]).unwrap();
        let challenger = f.pos_of(m[1]).unwrap();
        let rebel = f.pos_of(m[5]).unwrap();
        assert!(prefs[challenger].iter().all(|&v| v == 0.0), "a non-root has no network preference entry");
        assert!(resolve_failed_challenge(&mut w, &f, boss, challenger, &[rebel], true));
        f.release(&mut w);

        assert_eq!(w.stats.exile_tribes, 1);
        assert_eq!(w.stats.splits, 1);
        assert_eq!(w.stats.challenges_thrown_out, 1);
        let new = &w.new_tribes[0];
        for &id in &leaving {
            assert!(new.members.contains(&id), "{id} should have left");
        }
        for k in 0..culture::COUNT {
            assert!((new.customs[k] - expected[k]).abs() < 1e-5, "custom {k}: {} vs {}", new.customs[k], expected[k]);
        }
        assert!(new.customs.iter().any(|&v| v > 0.1), "customs are not all zeros");
    }

    #[test]
    fn too_few_exiles_stay_in_the_tribe_as_independents() {
        let mut w = world(ElectionMethod::Tournament, 8);
        let m = w.tribe.members.clone();
        w.tribe.chief = Some(m[0]);
        // Only m1 and follower m2 leave: too few to found a new tribe.
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[1]);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 0.0);
        w.sim_mut(m[0]).traits.set(Trait::KinPreference, 0.0);
        let f = Factions::build(&mut w);
        let boss = f.pos_of(m[0]).unwrap();
        let challenger = f.pos_of(m[1]).unwrap();
        assert!(!resolve_failed_challenge(&mut w, &f, boss, challenger, &[], true));
        f.release(&mut w);

        assert!(w.new_tribes.is_empty());
        assert_eq!(w.stats.exile_tribes, 0);
        assert_eq!(w.stats.challenges_thrown_out, 1);
        assert_eq!(w.sim(m[1]).patron, None, "thrown out of the chief's network");
        assert_eq!(w.sim(m[2]).patron, Some(m[1]));
        assert!(w.tribe.members.contains(&m[1]));
        assert!(w.tribe.members.contains(&m[2]));

        // Enough leave, but too few would stay behind.
        let mut w = world(ElectionMethod::Tournament, 6);
        let m = w.tribe.members.clone();
        w.tribe.chief = Some(m[0]);
        w.sim_mut(m[1]).patron = Some(m[0]);
        for &id in &[m[2], m[3], m[4]] {
            w.sim_mut(id).patron = Some(m[1]);
        }
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 0.0);
        w.sim_mut(m[0]).traits.set(Trait::KinPreference, 0.0);
        let f = Factions::build(&mut w);
        let boss = f.pos_of(m[0]).unwrap();
        let challenger = f.pos_of(m[1]).unwrap();
        assert!(!resolve_failed_challenge(&mut w, &f, boss, challenger, &[], true));
        f.release(&mut w);
        assert!(w.new_tribes.is_empty());
        assert_eq!(w.sim(m[1]).patron, None);
        assert!(w.tribe.members.contains(&m[1]));
    }

    fn takeover_world(challenges: bool) -> World {
        let mut w = world(ElectionMethod::Tournament, 5);
        w.cfg.challenges = challenges;
        let m = w.tribe.members.clone();
        // m0 -> m1 (boss) -> m2 (lieutenant) -> m3, m4.
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[1]);
        w.sim_mut(m[3]).patron = Some(m[2]);
        w.sim_mut(m[4]).patron = Some(m[2]);
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 0.0);
        w.sim_mut(m[1]).traits.set(Trait::Ambition, 0.0);
        w.sim_mut(m[2]).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(m[2]).traits.set(Trait::Loyalty, 0.0);
        for &id in &[m[2], m[3], m[4]] {
            w.sim_mut(id).starvation = 100.0;
        }
        w
    }

    #[test]
    fn challenges_disabled_means_no_takeovers() {
        let mut w = takeover_world(false);
        politics_stage(&mut w);
        assert_eq!(w.stats.takeovers, 0);
        assert_eq!(w.stats.takeovers_accepted, 0);
        assert_eq!(w.stats.takeovers_won, 0);

        // With challenges on, the same setup makes an attempt at once.
        let mut w = takeover_world(true);
        politics_stage(&mut w);
        assert_eq!(w.stats.takeovers, 1);
    }

    #[test]
    fn hereditary_falls_back_to_the_seat_when_the_eldest_child_is_bound() {
        let mut w = world(ElectionMethod::Hereditary, 4);
        let m = w.tribe.members.clone();
        w.tribe.last_chief = Some(m[0]);
        w.sim_mut(m[0]).children = vec![m[2], m[1]];
        w.sim_mut(m[1]).age = ages::ADULT + 100;
        w.sim_mut(m[2]).age = ages::ADULT + 50;
        w.sim_mut(m[1]).bound_until = w.month + 12;
        w.tribe.seat_heir = Some(m[3]);
        assert_eq!(heir(&w), Some(m[1]));
        let f = Factions::build(&mut w);
        succession(&mut w, &f);
        f.release(&mut w);
        assert_eq!(w.tribe.chief, Some(m[3]));
    }

    #[test]
    fn whole_world_keeps_patron_ties_acyclic_and_chiefs_valid() {
        let mut w = world(ElectionMethod::Tournament, 24);
        for _ in 0..15 * 12 {
            w.step_month();
            for t in 0..w.tribes.len() {
                w.activate(t);
                assert_no_patron_cycles(&w);
                if let Some(chief) = w.tribe.chief {
                    assert!(w.sim(chief).alive, "chief {chief} is dead");
                    assert!(w.tribe.members.contains(&chief), "chief {chief} is not a member");
                    assert_eq!(w.sim(chief).patron, None, "chief {chief} has a patron");
                }
                w.activate(t);
            }
            if w.is_extinct() {
                break;
            }
        }
    }
}
