//! Tribal politics: choosing a chief, challenges to the chief's rule backed by
//! coalitions, factions pressing the chief or splitting off, and the chief's
//! choice of how food is distributed.

use crate::breakaway::Way;
use crate::statecraft;
use crate::civic;
use crate::lessons;
use crate::imitation;
use crate::belief;
use crate::camp;
use crate::combat;
use crate::genes::Trait;
use crate::guards;
use crate::guilds;
use crate::missions;
use crate::nobility;
use crate::sim::{DeathCause, Sim, SimId};
use crate::culture;
use crate::heirs;
use crate::network::{self, Network};
use crate::social::{self, Factions, kin_join_chance, kin_of};
use crate::specialists;
use crate::tongue;
use crate::warbands;
use crate::world::{ChronicleKind, World, people, person};
use clap::ValueEnum;
use rand::Rng;
use rand::seq::SliceRandom;
use std::collections::{BTreeMap, HashMap, HashSet};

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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, ValueEnum)]
pub enum Policy {
    /// Keep what you gather; family and the store cover shortfalls. Also used with no chief.
    #[default]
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
/// Share of other networks' harvest the greediest chief asks for.
pub(crate) const MAX_TRIBUTE: f32 = 0.3;
/// A head who pays less than this share of what is asked defies the chief.
const DEFIANCE: f32 = 0.5;
/// Monthly chance a maximally ambitious chief takes up one head's defiance.
const CONFRONT_RATE: f64 = 0.2;
/// Monthly chance that a maximally ambitious, evenly matched sim challenges the chief.
const CHALLENGE_RATE: f64 = 0.01;
/// Chance that the loser of a challenge dies of their wounds.
const LOSER_DEATH_CHANCE: f64 = 0.2;
/// Chance that each ally on the losing side dies.
const ALLY_DEATH_CHANCE: f64 = 0.05;
/// Most a voter's kin preference can add to a relative's appeal.
const KIN_VOTE_BONUS: f32 = 60.0;
/// Allies' combined combat power worth +1 on every attack roll (~1 average ally).
pub const POWER_PER_ROLL_BONUS: f32 = 150.0;
/// The sitting chief's edge on every attack roll: authority, position, a guard.
const INCUMBENCY: f32 = 2.0;
/// Ambitious adults who size up their boss each month.
const RIVALS: usize = 12;
/// How far a claimant with a stronger warband cows the others, and what a
/// captain's renown counts for in place of prestige, where war matters most.
const COWED: f32 = 0.7;
const MARTIAL_RENOWN: f32 = 0.5;
/// Baseline chance another faction leader resists a claim.
const RESIST_BASE: f32 = 0.2;
/// Chance a faction allied by marriage turns out for its ally.
const ALLIANCE_TURNOUT: f64 = 0.7;
/// Co-clients' chance (relative to loyalty) of backing a brother who rebels.
const BROTHERHOOD: f32 = 0.5;
/// Grievance above which a faction presses the chief to share.
const ADVOCACY_THRESHOLD: f32 = 0.5;
/// Monthly chance a faction as strong as the chief's wins a concession.
const ADVOCACY_RATE: f64 = 0.2;
/// How long a concession (equal sharing) lasts, in months.
const CONCESSION_MONTHS: u32 = 24;
/// Months a chief must have ruled before their way of sharing can become custom, and
/// the monthly chance from then on that it does: once in thirty years.
const SWAY_AFTER: u32 = 24;
const SWAY: f64 = 1.0 / 360.0;
/// Grievance above which a faction considers leaving.
const SPLIT_THRESHOLD: f32 = 1.0;
/// Monthly chance a hopelessly outmatched, aggrieved faction leaves.
const SPLIT_RATE: f64 = 0.05;
/// Adults a faction needs to leave, and that must stay behind.
pub(crate) const MIN_SPLIT_ADULTS: usize = 4;
/// Prestige a patron earns each month for each free client.
const PATRON_PRESTIGE: f32 = 0.02;
/// Free clients worth honour to a patron: roughly a household.
const PATRON_PRESTIGE_CAP: usize = 6;

pub fn politics_stage(world: &mut World) {
    specialists::update_chiefdom(world);
    crate::polities::custom_month(world);
    crate::civil::month(world);
    crate::crowns::risings(world);
    crate::generals::rising(world);
    // Nobody stands down in the middle of a war for their seat.
    if world.tribe.civil_war.is_none() {
        guards::month(world);
    }
    crate::polities::houses_rise(world);
    statecraft::tribe_month(world);
    crate::citizens::month(world);
    crate::honors::tribe_month(world);
    crate::polities::record(world);
    let factions = Factions::build(world);
    world.tribe.cohesion = social::cohesion(world, &factions);
    // Customs: clients take after their patrons' views, and the ruling network
    // (or, without a chief, the consensus) pulls the tribe's customs its way.
    culture::conform(world);
    imitation::month(world);
    let networks = network::networks(world, &factions);
    culture::update_customs(world, &factions, &networks);
    grant_patron_prestige(world, &factions);
    network::update_grievance(world, &factions, &networks);
    network::record(world, &factions, &networks);
    // Once anyone's place changes, the snapshot is out of date and the rest of
    // the tribe's political month is skipped.
    let mut moved = world.tribe.civil_war.is_some() || world.tribe.replaced.take().is_some_and(|last| heirs::walk_out(world, &factions, last));
    if !moved && world.tribe.chief.is_none() && !specialists::chiefdom_active(world) {
        // Too little put by to live under a chief: every network minds itself.
        world.tribe.seat_heir = None;
        world.stats.chiefless_months += 1;
    } else if !moved && world.tribe.chief.is_none() && let Some(changed) = crate::breakdown::holds(world, &factions, &networks) {
        // Nobody's word carries, and the seat stays empty (see `breakdown`).
        moved = changed;
        if world.tribe.chief.is_none() {
            world.stats.chiefless_months += 1;
        }
    } else if !moved && world.tribe.chief.is_none() {
        if let Some(changed) = statecraft::fill(world, &factions, world.tribe.seat_heir) {
            (moved, world.tribe.seat_heir) = (changed, None);
            world.stats.successions += 1;
        } else if world.tribe.seat_heir.is_some() {
            moved = succession(world, &factions);
        }
        if world.tribe.chief.is_none() {
            moved |= claim_stage(world, &factions);
            if world.tribe.chief.is_none() {
                world.stats.chiefless_months += 1;
            }
        }
    }
    if !moved && world.cfg.challenges {
        moved = tongue::independence_stage(world, &factions) || coup_stage(world, &factions) || challenge_stage(world, &factions);
    }
    if !moved {
        moved = tribute_stage(world, &factions);
    }
    if !moved && !faction_stage(world, &factions, &networks) {
        network::act(world, &factions, &networks);
        social::update_patrons(world, &factions);
    }
    factions.release(world);

    lessons::month(world);
    sharing_policy(world);
    specialists::update_strata(world);
}

pub(crate) fn sharing_policy(world: &mut World) {
    let conceded = world.month < world.tribe.concession_until;
    world.tribe.policy = match (world.cfg.forced_policy, world.tribe.chief) {
        (Some(p), _) => p,
        (None, Some(_)) if conceded => Policy::Equal,
        (None, Some(chief)) => crate::living::orders(world, chief).and_then(|o| o.sharing).unwrap_or_else(|| lessons::choice(world, chief)),
        (None, None) if world.cfg.household_stores => world.tribe.sharing,
        (None, None) => Policy::Merit,
    };
    // A chief gives relief as they see fit, but how houses share is custom.
    // After some years in the seat their example may catch on, and then it outlasts
    // them. A forced rule lasts only as long as it is imposed.
    if world.cfg.household_stores && world.cfg.forced_policy.is_none() && !conceded && world.tribe.chief.is_some()
        && world.tribe.policy != world.tribe.sharing && world.month >= world.tribe.chief_since + SWAY_AFTER && world.household_rng.gen_bool(SWAY) {
            world.tribe.sharing = world.tribe.policy;
    }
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
        .filter(|&id| !world.sim(id).sits_out && !missions::bystander(world, id) && !crate::living::is(world, id))
        .collect()
}

pub(crate) fn install_chief(world: &mut World, id: SimId) -> bool {
    let changed = world.sim(id).patron.is_some();
    let (previous, before) = (world.tribe.chief, world.tribe.last_chief);
    // A chiefdom that fell apart remembers no last chief, but had one.
    let again = before.is_none() && world.reigns.iter().any(|r| r.0 == world.tribe.id);
    world.tribe.chief = Some(id);
    world.tribe.last_chief = Some(id);
    world.tribe.chief_since = world.month;
    world.tribe.concession_until = 0;
    world.sim_mut(id).patron = None;
    // A chief swears to nobody, though a chief may be a captain.
    if world.cfg.warbands && warbands::led_by(world, id).is_none() {
        warbands::leave(world, id);
    }
    if previous != Some(id) {
        world.tribe.wish = None;
        world.tribe.lean_months = 0;
        world.tribe.replaced = before.filter(|&p| world.cfg.breakups && p != id);
        close_reign(world);
        if let Some(p) = previous {
            crate::privy::leaves(world, p);
        }
        world.reigns.push((world.tribe.id, id, world.month, None));
        let tribe = world.tribe.id;
        let led = warbands::led_by(world, id).is_some();
        world.stats.warbands.warband_chiefs += led as u32;
        let took = || format!("{}, leading a warband, took the chief's seat of the {}", person(id), people(tribe));
        let text = match before.filter(|&p| p != id) {
            Some(p) if led && world.sim(p).alive => format!("{} from {}", took(), person(p)),
            Some(p) if led => format!("{} after {}", took(), person(p)),
            None if led => took(),
            Some(p) if world.sim(p).alive => format!("{} took the chief's seat of the {} from {}", person(id), people(tribe), person(p)),
            Some(p) => format!("{} became chief of the {} after {}", person(id), people(tribe), person(p)),
            None if again => format!("{} became chief of the {}, who had been without one", person(id), people(tribe)),
            None => format!("{} became the first chief of the {}", person(id), people(tribe)),
        };
        let text = statecraft::seated(world, id, before).unwrap_or(text);
        world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
        crate::epithets::seated(world, id, before);
        guilds::took_seat(world, id);
        nobility::took_seat(world, id);
        crate::privy::seated(world, id);
        crate::civil::seated(world, id, before);
        crate::legitimacy::seated(world, id, before);
        crate::omens::seated(world, id);
        crate::oaths::seated(world, id);
        crate::descent::seated(world, id);
    }
    changed
}

/// Called whenever a reign ends, by death or by losing a challenge.
pub fn end_reign(world: &mut World) {
    if let Some(chief) = world.tribe.chief.take() {
        crate::privy::leaves(world, chief);
        let length = world.month - world.tribe.chief_since;
        guards::ended(world, chief, length);
        world.stats.reigns.push(length);
        close_reign(world);
    }
}

fn close_reign(world: &mut World) {
    let (tribe, month) = (world.tribe.id, world.month);
    if let Some(r) = world.reigns.iter_mut().rev().find(|r| r.0 == tribe) {
        r.3 = r.3.or(Some(month));
    }
}

/// The chief died. Their estate heir awaits the tribe's confirmation.
pub fn chief_died(world: &mut World) {
    if let Some(chief) = world.tribe.chief {
        let tribe = world.tribe.id;
        let years = world.month.saturating_sub(world.tribe.chief_since) / 12;
        let reign = match years {
            0 => "less than a year".to_string(),
            1 => "a year".to_string(),
            n => format!("{n} years"),
        };
        let cause = match world.sim(chief).death {
            Some(DeathCause::Challenge) => "was killed in a fight for the seat",
            Some(DeathCause::Raid) => "fell in battle",
            Some(DeathCause::Massacre) => "was massacred",
            Some(DeathCause::Punishment) => "was put to death",
            Some(DeathCause::Violence) => "was murdered",
            Some(DeathCause::Childbirth) => "died in childbirth",
            Some(DeathCause::Starvation) | Some(DeathCause::ChildhoodStarvation) => "starved",
            Some(DeathCause::Sickness) => "died of a sickness",
            Some(DeathCause::Epidemic) => "died in an epidemic",
            Some(DeathCause::PoorFood) => "died small, of poor food",
            Some(DeathCause::MotherDied) => "died with her mother",
            Some(DeathCause::OldAge) => "died of old age",
            Some(DeathCause::MineAccident) => "was killed in a mine",
            Some(DeathCause::Murder) => "was murdered",
            Some(DeathCause::Disaster) => "was killed in a disaster",
            Some(DeathCause::Drowned) => "drowned at sea",
            Some(DeathCause::Departed) => "sailed over the horizon",
            Some(DeathCause::Struck) => "was struck down by a god",
            Some(DeathCause::Exposed) => "was not raised",
            Some(DeathCause::Sacrificed) => "was killed to follow another into death",
            Some(DeathCause::Witch) => "was killed as a witch",
            None => "died",
        };
        let text = format!("{}, chief of the {}, {cause} after {reign} in power", person(chief), people(tribe));
        world.chronicle(ChronicleKind::Leadership, if years >= 20 { 3 } else { 2 }, tribe, text);
    }
    world.tribe.seat_heir = None;
    end_reign(world);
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
    if world.cfg.breakups {
        let successor = heirs::succeed(world, f, heir_id);
        let mut changed = heirs::seat(world, f, heir_id, successor);
        changed |= install_chief(world, successor);
        world.stats.successions += 1;
        return changed;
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
        ElectionMethod::Tournament => {
            choices.retain(|&id| !world.sim(id).sits_out);
            tournament(world, choices).or(Some(heir_id))
        }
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

/// In a chiefless tribe, the strongest network with at least one client, or a
/// captain whose warband is stronger still, claims the seat, or the head of a rich
/// merchant house (see `guilds`). Whether it changes patron ties is returned.
fn claim_stage(world: &mut World, f: &Factions) -> bool {
    let mut strongest = None;
    for i in 0..f.len() {
        // A captain needs no clients to claim it, nor anyone's leave.
        let armed = warbands::war_party(world, f.adults[i]).is_some();
        let heads = f.root[i] as usize == i && !f.clients(i).is_empty();
        let rich = guilds::patrician(world, f.adults[i]);
        if !(heads || armed || rich) || world.sim(f.adults[i]).is_bound(world.month) || crate::living::is(world, f.adults[i]) {
            continue;
        }
        let power = if armed { f.expected[i] + warbands::sworn_strength(world, f, i, &[]) } else { f.expected[i] };
        // Money finds people to stand behind it.
        let power = if rich { power * guilds::HIRED_HANDS } else { power };
        if strongest.is_none_or(|(_, most)| power > most) {
            strongest = Some((i, power));
        }
    }
    let Some((r, _)) = strongest else { return false };
    resolve_claim(world, f, r)
}

/// Someone of the active tribe goes for the chief's seat of their own accord (see `living`): against
/// whoever sits in it, or before the other heads if it is empty.
pub(crate) fn go_for_seat(world: &mut World, id: SimId) -> Result<(), String> {
    if let Some(c) = world.tribe.chief {
        if !(camp::same(world, id, c) || camp::gathered(world)) {
            return Err("the chief lives in another camp, and people only gather in one now and then".into());
        }
    } else if !specialists::chiefdom_active(world) {
        return Err("your people put too little by to live under a chief".into());
    }
    let f = Factions::build(world);
    let i = f.pos_of(id);
    let boss = world.tribe.chief.and_then(|c| f.pos_of(c));
    let done = match (i, boss) {
        (None, _) => Err("you are nobody's equal here yet".into()),
        (Some(i), Some(b)) => {
            challenge(world, &f, b, i);
            Ok(())
        }
        (Some(i), None) if f.clients(i).is_empty() && warbands::war_party(world, id).is_none() => Err(format!("nobody follows {}", person(f.adults[i]))),
        (Some(i), None) if f.root[i] as usize != i && warbands::war_party(world, id).is_none() => Err("you follow somebody else yourself".into()),
        (Some(i), None) => {
            resolve_claim(world, &f, i);
            Ok(())
        }
    };
    f.release(world);
    done
}

fn acceptance(world: &World, f: &Factions, boss: usize, challenger: usize) -> f64 {
    let (boss_id, challenger_id) = (f.adults[boss], f.adults[challenger]);
    let (theirs, mine) = (world.sim(boss_id).prestige, world.sim(challenger_id).prestige);
    let prestige_share = if theirs + mine > 0.0 { mine / (theirs + mine) } else { 0.0 };
    let discontent = discontent_with_boss(world, f, boss, challenger);
    (prestige_share * discontent).clamp(0.0, 1.0) as f64
}

#[derive(Default, Debug)]
pub(crate) struct Backing {
    fights: u32,
    strength: f32,
    came: BTreeMap<SimId, u32>,
}

impl Backing {
    fn count(&mut self, world: &World, allies: &[SimId]) {
        self.fights += 1;
        for &id in allies {
            *self.came.entry(id).or_default() += 1;
            self.strength += social::fighting_power(world, world.sim(id), world.tribe.customs[culture::DIVISION]);
        }
    }

    pub(crate) fn likely(&self) -> (f32, f32, Vec<SimId>) {
        let mut people: Vec<_> = self.came.keys().copied().collect();
        people.sort_by_key(|x| std::cmp::Reverse(self.came[x]));
        people.truncate(2);
        let n = self.fights.max(1) as f32;
        (self.came.values().sum::<u32>() as f32 / n, self.strength / n, people)
    }
}

#[derive(Debug)]
pub(crate) struct SeatOdds {
    pub chance: f64,
    pub strength: f32,
    pub sides: Option<[Backing; 2]>,
}

/// A trial stops before anyone is hurt or takes office. A lone victor can
/// unseat a chief and still have nobody to lead.
pub(crate) fn odds_of_seat(world: &mut World, id: SimId) -> Option<SeatOdds> {
    use rand::SeedableRng;
    let f = Factions::build(world);
    let mut dice = rand_chacha::ChaCha8Rng::seed_from_u64(0x5345_4154);
    let odds = f.pos_of(id).and_then(|i| {
        if let Some(head) = world.tribe.chief {
            let c = f.pos_of(head)?;
            let (ours, theirs) = captains_odds(world, &f, i, c);
            let accepts = acceptance(world, &f, c, i);
            let yields = guards::surrender(world, head, (ours, theirs)) as f64;
            let leads = f.patron[i] != social::NONE || !f.clients(i).is_empty() || warbands::led_by(world, id).is_some();
            let mut sides = [Backing::default(), Backing::default()];
            let wins = (0..200).filter(|_| dice.gen_bool(accepts) || dice.gen_bool(yields)
                || contest_with(world, &f, c, i, Some(&mut dice), Some(&mut sides), false).won).count();
            let chance = if leads { wins as f64 / 200.0 } else { 0.0 };
            Some(SeatOdds { chance, strength: ours, sides: (sides[0].fights > 0).then_some(sides) })
        } else {
            if (f.clients(i).is_empty() || f.root[i] as usize != i) && warbands::war_party(world, id).is_none() { return None; }
            let wins = (0..200).filter(|_| resolve_claim_with(world, &f, i, Some(&mut dice))).count();
            Some(SeatOdds { chance: wins as f64 / 200.0, strength: side_strength(world, &f, i, i), sides: None })
        }
    });
    f.release(world);
    odds
}

/// The other faction leaders decide whether to accept the claimant. Prestige
/// wins acceptance; ambition and grievance breed resistance. If nobody
/// resists, the claimant leads by consent. Otherwise they first compare sides,
/// and only a stronger claimant fights the counter-coalition.
fn resolve_claim(world: &mut World, f: &Factions, r: usize) -> bool {
    resolve_claim_with(world, f, r, None)
}

fn resolve_claim_with(world: &mut World, f: &Factions, r: usize, mut trial: Option<&mut rand_chacha::ChaCha8Rng>) -> bool {
    if trial.is_none() { world.stats.claims += 1; }
    let claimant = f.adults[r];
    let others: Vec<usize> = (0..f.len()).filter(|&i| f.root[i] as usize == i && i != r && !missions::bystander(world, f.adults[i])).collect();
    let top_prestige = others.iter().chain([&r]).map(|&i| world.sim(f.adults[i]).prestige).fold(0.0f32, f32::max);
    let renown = if top_prestige > 0.0 { world.sim(claimant).prestige / top_prestige } else { 0.0 };

    // Allies by marriage back the claimant. A cohesive tribe resists less.
    let allies: Vec<SimId> = social::allies_of(world, claimant);
    let cohesion = world.tribe.cohesion;
    // Few care to stand in the way of armed people, whose captain is known for war.
    let band = warbands::war_party(world, claimant);
    let renown = if band.is_some() {
        let martial = warbands::renown(world.sim(claimant)) * (0.5 + world.tribe.customs[culture::FEROCITY]);
        (renown + MARTIAL_RENOWN * martial).min(1.0)
    } else {
        renown
    };
    let own = side_strength(world, f, r, r);
    let mut resisters = Vec::new();
    for &l in &others {
        let leader = world.sim(f.adults[l]);
        if crate::living::is(world, leader.id) || allies.contains(&leader.id) || band.is_some() && warbands::comrades(world, claimant, leader.id) {
            continue;
        }
        let cowed = if band.is_some() { COWED * warbands::intimidation(own, side_strength(world, f, l, l)) } else { 0.0 };
        let resist = (RESIST_BASE + 0.5 * leader.t(Trait::Ambition) / 100.0 + 0.2 * leader.grievance - 0.6 * renown + belief::resistance(world, world.sim(claimant), leader) + tongue::resistance(world, world.sim(claimant), leader) + guilds::resistance(world, world.sim(claimant), leader) + nobility::resistance(world, world.sim(claimant), leader))
            * (1.5 - cohesion)
            * (1.0 - cowed);
        if trial.as_deref_mut().unwrap_or(&mut world.rng).gen_bool(resist.clamp(0.0, 1.0) as f64) {
            resisters.push(l);
        }
    }
    if resisters.is_empty() {
        if trial.is_some() { return true; }
        world.stats.claims_accepted += 1;
        return install_chief(world, claimant);
    }

    let opposition = resisters.iter().map(|&l| side_strength(world, f, l, l) - warbands::drawn_away(world, f, r, l)).sum::<f32>();
    if own <= opposition || world.sim(claimant).sits_out {
        if trial.is_none() { world.stats.claims_backed_down += 1; }
        return false;
    }

    let mut claimant_side = f.rally_with(world, r, &[], trial.as_deref_mut());
    for ally in allies {
        if let Some(a) = f.pos_of(ally).filter(|_| !crate::living::is(world, ally)) {
            claimant_side.push(ally);
            claimant_side.extend(f.rally_with(world, a, &[], trial.as_deref_mut()));
        }
    }
    let mut counter: Vec<SimId> = Vec::new();
    for &l in &resisters {
        counter.push(f.adults[l]);
        // (The claimant may be a client of one of them, and brings their own people.)
        counter.extend(f.rally_with(world, l, if f.root[r] as usize == r { &[] } else { std::slice::from_ref(&r) }, trial.as_deref_mut()));
    }
    // Someone's own fighter may be the one they are up against.
    claimant_side.retain(|&id| !world.sim(id).sits_out && f.pos_of(id).is_none_or(|p| !resisters.contains(&p)));
    counter.retain(|&id| !world.sim(id).sits_out && id != claimant);
    if world.cfg.warbands {
        let heads: Vec<SimId> = resisters.iter().map(|&l| f.adults[l]).collect();
        warbands::rally_with(world, f, r, &mut claimant_side, &mut counter, &heads, trial.as_deref_mut());
        for &l in &resisters {
            warbands::rally_with(world, f, l, &mut counter, &mut claimant_side, &[claimant], trial.as_deref_mut());
        }
    }
    if counter.is_empty() {
        // Those who object have nobody fit to fight.
        if trial.is_some() { return true; }
        world.stats.claims_accepted += 1;
        return install_chief(world, claimant);
    }
    let counter_set: HashSet<SimId> = counter.iter().copied().collect();
    for k in kin_of(world, claimant) {
        if !counter_set.contains(&k)
            && !claimant_side.contains(&k)
            && !world.sim(k).sits_out
            && world.tribe.members.contains(&k)
            && { let p = kin_join_chance(world, world.sim(k)); trial.as_deref_mut().unwrap_or(&mut world.rng).gen_bool(p as f64) }
        {
            claimant_side.push(k);
        }
    }
    // The strongest resister fights the claimant, backed by everyone else who resisted.
    let champion = *counter
        .iter()
        .max_by(|&&a, &&b| world.sim(a).combat_power(world).total_cmp(&world.sim(b).combat_power(world)))
        .expect("at least one resister");
    let division = world.tribe.customs[culture::DIVISION];
    let bonus = |side: &[SimId], except: SimId| {
        let power = |a: SimId| social::fighting_power(world, world.sim(a), division) * warbands::formation_among(world, a, side, Some(except));
        side.iter().filter(|&&a| a != except).map(|&a| power(a)).sum::<f32>() / POWER_PER_ROLL_BONUS
    };
    let (counter_bonus, claimant_bonus) = (bonus(&counter, champion), bonus(&claimant_side, claimant));
    let resisted = combat::duel_with_backing(
        &world.sims[champion as usize],
        counter_bonus,
        &world.sims[claimant as usize],
        claimant_bonus,
        trial.as_deref_mut().unwrap_or(&mut world.rng),
    );
    if trial.is_some() { return !resisted; }
    let (loser, losers) = if resisted { (claimant, claimant_side) } else { (champion, counter) };
    let winner = if resisted { champion } else { claimant };
    warbands::won_duel(world, winner);
    if world.rng.gen_bool(LOSER_DEATH_CHANCE) {
        world.kill_by(loser, DeathCause::Challenge, Some(winner), None);
    }
    for ally in losers {
        if ally != loser && world.rng.gen_bool(ALLY_DEATH_CHANCE) {
            world.kill_by(ally, DeathCause::Challenge, Some(winner), None);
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
                if crate::latifundia::on(world) {
                    appeal += crate::latifundia::appeal(world, voter, c);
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
        .max_by_key(|&c| (crate::descent::first(world, world.sim(c)), world.sim(c).age))
}

/// Expected strength of a leader's side: their following, plus relatives outside
/// the group led by `group` (neither `group` itself nor anyone below them), and
/// the warband they lead.
fn side_strength(world: &World, f: &Factions, i: usize, group: usize) -> f32 {
    let id = f.adults[i];
    let kin: Vec<SimId> =
        kin_of(world, id).into_iter().filter(|&k| f.pos_of(k).is_none_or(|kp| kp != group && !f.is_below(kp, group))).collect();
    let kin_extra: f32 = kin
        .iter()
        .map(|&k| kin_join_chance(world, world.sim(k)) * social::fighting_power(world, world.sim(k), world.tribe.customs[culture::DIVISION]))
        .sum();
    let expected = f.expected[i] + kin_extra;
    if world.cfg.warbands { expected + warbands::sworn_strength(world, f, i, &kin) } else { expected }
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
/// followers, co-clients through brotherhood, warbands, marriage allies and
/// relatives, then duel and roll for deaths.
pub fn contest(world: &mut World, f: &Factions, boss: usize, challenger: usize) -> Contest {
    contest_with(world, f, boss, challenger, None, None, true)
}

fn contest_with(world: &mut World, f: &Factions, boss: usize, challenger: usize, mut dice: Option<&mut rand_chacha::ChaCha8Rng>, sides: Option<&mut [Backing; 2]>, settle: bool) -> Contest {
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
            // The boss may be a co-client too, when a judge takes on a head.
            if world.cfg.warbands && b == boss {
                continue;
            }
            let chance = world.sim(f.adults[b]).t(Trait::Loyalty) / 100.0 * BROTHERHOOD;
            if b != challenger && !crate::living::is(world, f.adults[b]) && !f.fights_for(b, boss) && dice.as_deref_mut().unwrap_or(&mut world.rng).gen_bool(chance as f64) {
                rebels.push(b);
            }
        }
    }
    // Those sworn to the ruler may keep their word and stay out, with their following.
    let against_ruler = crate::oaths::on(world) && world.tribe.chief == Some(boss_id);
    let mut forsworn = std::collections::BTreeSet::new();
    if against_ruler {
        let mut kept = Vec::new();
        for &b in &rebels {
            if b != challenger && crate::oaths::keeps_with(world, f.adults[b], dice.as_deref_mut(), settle, &mut forsworn) {
                kept.push(b);
            }
        }
        rebels.retain(|b| !kept.contains(b));
    }
    let mut boss_allies: Vec<SimId> = f.rally_with(world, boss, &rebels, dice.as_deref_mut());
    let mut challenger_allies: Vec<SimId> = Vec::new();
    for &b in &rebels {
        if b != challenger && !world.sim(f.adults[b]).sits_out {
            challenger_allies.push(f.adults[b]);
        }
        challenger_allies.extend(f.rally_with(world, b, &[], dice.as_deref_mut()));
    }
    // Someone who keeps fighters may be up against one of them.
    challenger_allies.retain(|&a| a != boss_id);
    if world.cfg.warbands {
        // A rebel fed by another rebel is called on twice. Everyone fights once, on one side.
        let mut counted: HashSet<SimId> = boss_allies.iter().copied().chain([boss_id, challenger_id]).collect();
        challenger_allies.retain(|&a| counted.insert(a));
        // A captain's warband comes, even those who follow someone on the other side.
        warbands::rally_with(world, f, boss, &mut boss_allies, &mut challenger_allies, &[challenger_id], dice.as_deref_mut());
        warbands::rally_with(world, f, challenger, &mut challenger_allies, &mut boss_allies, &[boss_id], dice.as_deref_mut());
        rebels.retain(|&b| !boss_allies.contains(&f.adults[b]));
    }
    // Factions allied by marriage come to their ally's aid. Alliances are
    // between network heads, so only a side led by one can call on them.
    let side_leaders = [(boss, true), (challenger, false)]
        .into_iter()
        .filter(|&(i, _)| f.root[i] as usize == i)
        .map(|(i, is_boss)| (f.adults[i], is_boss));
    let mut taken: HashSet<SimId> = boss_allies.iter().chain(&challenger_allies).copied().collect();
    taken.insert(boss_id);
    taken.insert(challenger_id);
    for (leader, side_is_boss) in side_leaders {
        for ally in social::allies_of(world, leader) {
            let Some(a) = f.pos_of(ally) else { continue };
            if taken.contains(&ally) || crate::living::is(world, ally) || !dice.as_deref_mut().unwrap_or(&mut world.rng).gen_bool(ALLIANCE_TURNOUT) {
                continue;
            }
            let mut joined: Vec<SimId> = std::iter::once(ally).filter(|&a| !world.sim(a).sits_out).collect();
            joined.extend(f.rally_with(world, a, &[], dice.as_deref_mut()).into_iter().filter(|x| !taken.contains(x)));
            taken.extend(joined.iter().copied());
            if side_is_boss { boss_allies.extend(joined) } else { challenger_allies.extend(joined) }
        }
    }
    let taken: HashSet<SimId> = boss_allies.iter().chain(&challenger_allies).copied().collect();
    for &k in &boss_kin {
        if k != challenger_id && !world.sim(k).sits_out && !challenger_kin.contains(&k) && !taken.contains(&k) && world.tribe.members.contains(&k)
            && { let p = kin_join_chance(world, world.sim(k)); dice.as_deref_mut().unwrap_or(&mut world.rng).gen_bool(p as f64) } {
                boss_allies.push(k);
            }
    }
    let taken: HashSet<SimId> = boss_allies.iter().chain(&challenger_allies).copied().collect();
    for &k in &challenger_kin {
        if k != boss_id && !world.sim(k).sits_out && !boss_kin.contains(&k) && !taken.contains(&k) && world.tribe.members.contains(&k)
            && { let p = kin_join_chance(world, world.sim(k)); dice.as_deref_mut().unwrap_or(&mut world.rng).gen_bool(p as f64) } {
                challenger_allies.push(k);
            }
    }
    // Where power goes through fathers, some won't fight for a woman (see `descent`).
    crate::descent::hold_back(world, boss_id, &mut boss_allies, dice.as_deref_mut(), settle);
    crate::descent::hold_back(world, challenger_id, &mut challenger_allies, dice.as_deref_mut(), settle);
    if against_ruler {
        let mut stay = Vec::new();
        for &a in &challenger_allies {
            if crate::oaths::keeps_with(world, a, dice.as_deref_mut(), settle, &mut forsworn) {
                stay.push(a);
            }
        }
        challenger_allies.retain(|a| !stay.contains(a));
    }
    if let Some([ours, theirs]) = sides {
        ours.count(world, &challenger_allies);
        theirs.count(world, &boss_allies);
    }
    // A boss who can't fight for now is defended by their strongest ally, or
    // gives way if nobody came.
    let defender = if world.sim(boss_id).sits_out {
        let strongest = |&(_, &a): &(usize, &SimId), &(_, &b): &(usize, &SimId)| {
            world.sim(a).combat_power(world).total_cmp(&world.sim(b).combat_power(world))
        };
        boss_allies.iter().enumerate().max_by(strongest).map(|(i, _)| i).map(|i| boss_allies.swap_remove(i))
    } else {
        Some(boss_id)
    };
    let division = world.tribe.customs[culture::DIVISION];
    let bonus = |allies: &[SimId], leader: SimId| {
        let power = |a: SimId| social::fighting_power(world, world.sim(a), division) * warbands::formation_among(world, a, allies, Some(leader));
        allies.iter().map(|&a| power(a)).sum::<f32>() / POWER_PER_ROLL_BONUS
    };
    let (boss_bonus, challenger_bonus) =
        (bonus(&boss_allies, defender.unwrap_or(boss_id)) + INCUMBENCY, bonus(&challenger_allies, challenger_id));

    let lone = challenger_allies.is_empty();
    let allies = (boss_allies.len() + challenger_allies.len()) as u32;
    let rebels: Vec<usize> = rebels.into_iter().filter(|&r| r != challenger).collect();
    let Some(defender) = defender else {
        return Contest { won: true, lone, allies, rebels };
    };
    let boss_holds = combat::duel_with_backing(
        &world.sims[defender as usize],
        boss_bonus,
        &world.sims[challenger_id as usize],
        challenger_bonus,
        dice.as_deref_mut().unwrap_or(&mut world.rng),
    );
    if !settle { return Contest { won: !boss_holds, lone, allies, rebels }; }
    let (loser, losing_allies) = if boss_holds { (challenger_id, challenger_allies) } else { (defender, boss_allies) };
    let duel_winner = if boss_holds { defender } else { challenger_id };
    let side_winner = if boss_holds { boss_id } else { challenger_id };
    warbands::won_duel(world, duel_winner);
    let deadly = crate::civil::deadly(world, world.tribe.chief == Some(boss_id), LOSER_DEATH_CHANCE);
    if dice.as_deref_mut().unwrap_or(&mut world.rng).gen_bool(deadly) {
        world.kill_by(loser, DeathCause::Challenge, Some(duel_winner), None);
    }
    for ally in losing_allies {
        if dice.as_deref_mut().unwrap_or(&mut world.rng).gen_bool(ALLY_DEATH_CHANCE) {
            world.kill_by(ally, DeathCause::Challenge, Some(side_winner), None);
        }
    }
    // Whoever was beaten in the open doesn't forget it.
    let pride = 0.5 * world.sim(loser).t(Trait::Ambition) / 100.0;
    crate::violence::resent(world, loser, duel_winner, pride, crate::violence::Cause::Beaten);
    Contest {
        won: !boss_holds,
        lone,
        allies,
        rebels,
    }
}

/// Where households keep their stores, custom decides whether they
/// share. Elsewhere each head decides, unless obliged to give way.
pub fn policy_of(world: &World, head: SimId) -> Policy {
    if let Some(policy) = world.cfg.forced_policy {
        policy
    } else if world.cfg.household_stores {
        if world.tribe.chief.is_some() && world.month < world.tribe.concession_until { Policy::Equal } else { world.tribe.sharing }
    } else if world.tribe.chief == Some(head) {
        world.tribe.policy
    } else {
        Policy::chosen_by(world.sim(head))
    }
}

/// Share of the other networks' harvest a chief asks for: the more ambitious
/// and the less generous, the more.
pub fn tribute_rate(world: &World, id: SimId) -> f32 {
    if let Some(n) = crate::living::orders(world, id).and_then(|o| o.dues) { return n as f32 / 100.0; }
    let chief = world.sim(id);
    MAX_TRIBUTE * (chief.t(Trait::Ambition) + 100.0 - chief.t(Trait::Generosity)) / 200.0
}

/// Share of the tribute asked that a head is ready to pay. Fear of a stronger
/// chief and loyalty (or kinship) make them pay, grievance makes them hold back.
fn readiness_to_pay(chief: &Sim, head: &Sim, chief_side: f32, own_side: f32) -> f32 {
    let fear = chief_side / (chief_side + own_side).max(1.0);
    let mut bond = head.t(Trait::Loyalty) / 100.0;
    if social::close_kin(chief, head) {
        bond = bond.max(social::kin_bias(head));
    }
    (fear * (1.0 + bond) / (1.0 + head.grievance)).clamp(0.0, 1.0)
}

fn heads(world: &World, f: &Factions, chief: usize) -> Vec<usize> {
    let chief_id = f.adults[chief];
    let heads = |i: usize| {
        if world.cfg.household_stores {
            crate::household::hearth(world, f.adults[i]) == f.adults[i] && crate::household::owes_tribute(world, chief_id, f.adults[i])
        } else {
            f.root[i] as usize == i || world.cfg.camps && camp::leader_of(world, f.adults[i]) == f.adults[i]
        }
    };
    (0..f.len()).filter(|&i| i != chief && heads(i)).collect()
}

/// A change in the amount asked doesn't enter into willingness to pay.
pub(crate) fn likely_to_hold_back(world: &World, f: &Factions, chief: usize) -> (usize, usize) {
    if !specialists::chiefdom_active(world) { return (0, 0); }
    let all = heads(world, f, chief);
    let side = side_strength(world, f, chief, chief);
    let holds = all.iter().filter(|&&i| {
        readiness_to_pay(world.sim(f.adults[chief]), world.sim(f.adults[i]), side, side_strength(world, f, i, i)) < DEFIANCE
    }).count();
    (holds, all.len())
}

/// Each independent head decides how much of the chief's tribute to pay. The
/// chief may take up one head's defiance: a generous chief buys them off, one
/// who is stronger fights them, and a weak one lets it go. Returns whether
/// anyone's place changed.
pub(crate) fn tribute_stage(world: &mut World, f: &Factions) -> bool {
    let Some(chief) = world.tribe.chief.filter(|_| specialists::chiefdom_active(world)).and_then(|c| f.pos_of(c)) else { return false };
    let chief_id = f.adults[chief];
    if !world.sim(chief_id).alive {
        return false;
    }
    let chief_side = side_strength(world, f, chief, chief);
    let (mut defiant, mut defied) = (Vec::new(), 0);
    let heads = heads(world, f, chief);
    for &i in &heads {
        let id = f.adults[i];
        if !world.sim(id).alive {
            continue;
        }
        let own_side = side_strength(world, f, i, i);
        let pays = readiness_to_pay(world.sim(chief_id), world.sim(id), chief_side, own_side);
        world.holdings_mut(id).pays = pays;
        world.stats.tribute_months += 1;
        if pays < DEFIANCE {
            world.stats.tribute_defied += 1;
            defied += 1;
            // Nobody picks a fight with a woman about to give birth, or with a stranger who has nobody.
            if !world.sim(id).sits_out && !missions::bystander(world, id) {
                defiant.push((i, own_side));
            }
        }
    }
    lessons::defied(world, heads.len(), defied);
    if crate::living::is(world, chief_id) {
        if world.cfg.challenges && tribute_rate(world, chief_id) > 0.0 {
            crate::living::defied(world, defiant.iter().map(|&(i, _)| f.adults[i]).collect());
        }
        return false;
    }
    let Some(&(head, own_side)) = defiant.choose(&mut world.rng) else { return false };
    let nerve = world.sim(chief_id).t(Trait::Ambition) as f64 / 100.0;
    if !world.cfg.challenges || !world.rng.gen_bool(CONFRONT_RATE * nerve) {
        return false;
    }
    let head_id = f.adults[head];
    if world.rng.gen_bool(social::generosity_chance(world.sim(chief_id), world.sim(head_id))) {
        network::buy_off(world, chief_id, head_id);
        world.stats.defiant_bought_off += 1;
        return false;
    }
    if chief_side <= own_side {
        return false;
    }
    let won = contest(world, f, chief, head).won;
    settle_defiance(world, f, chief, head, won);
    true
}

fn settle_defiance(world: &mut World, f: &Factions, chief: usize, head: usize, won: bool) {
    let (chief_id, head_id) = (f.adults[chief], f.adults[head]);
    if won {
        world.stats.defiant_won += 1;
        take_seat(world, f, head);
    } else {
        // Beaten, the head submits: their network becomes part of the chief's.
        world.stats.defiant_beaten += 1;
        if world.sim(head_id).alive {
            social::change_patron(world, head_id, Some(chief_id));
        }
    }
}

pub(crate) fn face_odds(world: &mut World, f: &Factions, chief: usize, head: usize) -> Option<f64> {
    use rand::SeedableRng;
    if side_strength(world, f, chief, chief) <= side_strength(world, f, head, head) { return None; }
    let mut dice = rand_chacha::ChaCha8Rng::seed_from_u64(0x4445_4659);
    let wins = (0..200).filter(|_| !contest_with(world, f, chief, head, Some(&mut dice), None, false).won).count();
    Some(wins as f64 / 200.0)
}

pub(crate) fn face(world: &mut World, chief: SimId, head: SimId) -> bool {
    let f = Factions::build(world);
    let (c, h) = (f.pos_of(chief).unwrap(), f.pos_of(head).unwrap());
    let mut dice = world.living_rng.clone();
    let won = contest_with(world, &f, c, h, Some(&mut dice), None, true).won;
    world.living_rng = dice;
    settle_defiance(world, &f, c, h, won);
    f.release(world);
    !won
}

/// A judge takes on a camp head who set their judgment aside, if they have the
/// stronger side. Returns whether the head was beaten.
pub fn confront(world: &mut World, judge: SimId, head: SimId) -> bool {
    let f = Factions::build(world);
    let beaten = match (f.pos_of(judge), f.pos_of(head)) {
        (Some(j), Some(h)) if side_strength(world, &f, j, j) > side_strength(world, &f, h, h) => !contest(world, &f, j, h).won,
        _ => false,
    };
    f.release(world);
    beaten
}

/// Whoever beat the chief takes the seat, if anyone follows them or is sworn to
/// them. Someone nobody follows can bring a chief down but not lead: the strongest network claims the empty seat.
pub(crate) fn take_seat(world: &mut World, f: &Factions, winner: usize) {
    let old_chief = world.tribe.chief;
    end_reign(world);
    let captain = warbands::led_by(world, f.adults[winner]).is_some();
    if f.patron[winner] != social::NONE || !f.clients(winner).is_empty() || captain {
        world.stats.warbands.warband_coups += (captain && old_chief.is_some()) as u32;
        install_chief(world, f.adults[winner]);
    } else {
        world.stats.depositions += 1;
        if let Some(old) = old_chief {
            let tribe = world.tribe.id;
            let text = format!("{} brought down {}, chief of the {}, but nobody followed them", person(f.adults[winner]), person(old), people(tribe));
            world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
        }
    }
}

/// Someone who beat the chief outside a challenge takes the seat, if anyone
/// follows them. Where there is no chief, the tribe must put enough by to live
/// under one. Returns whether they are the chief now.
pub(crate) fn seat_winner(world: &mut World, winner: SimId) -> bool {
    if world.tribe.chief.is_none() && !specialists::chiefdom_active(world) {
        return false;
    }
    let f = Factions::build(world);
    if let Some(w) = f.pos_of(winner) {
        take_seat(world, &f, w);
    }
    f.release(world);
    world.tribe.chief == Some(winner)
}

fn ambition_drive(ambition: f32) -> f64 {
    ((ambition - AMBITION_THRESHOLD) / (100.0 - AMBITION_THRESHOLD)) as f64
}

fn challenge_probability(drive: f64, confidence: f64) -> f64 {
    (CHALLENGE_RATE * drive * confidence * confidence).clamp(0.0, 1.0)
}

/// Everyone has one boss: a client's is their patron, and an independent
/// head's is the chief. Each month a few ambitious adults size up their boss,
/// and the first who dares tries to take their place. At most one tries per
/// tribe and month, because the snapshot `f` is out of date after it. Returns
/// whether anyone's place changed.
fn challenge_stage(world: &mut World, f: &Factions) -> bool {
    let chief = world.tribe.chief.and_then(|c| f.pos_of(c));
    let rivals = social::sample(&candidates(world, f), RIVALS, &mut world.rng);
    for id in rivals {
        let i = f.pos_of(id).expect("candidates are adults in the tribe");
        let inside = f.patron[i] != social::NONE;
        let boss = if inside { Some(f.patron[i] as usize) } else { chief };
        let Some(boss) = boss.filter(|&b| b != i) else { continue };
        if !world.sim(id).alive || !world.sim(f.adults[boss]).alive || !(camp::same(world, id, f.adults[boss]) || camp::gathered(world)) {
            continue;
        }
        // A rebel takes their own followers out of the boss's side, and loyalty
        // holds them back.
        let own = side_strength(world, f, i, if inside { boss } else { i });
        let boss_side = side_strength(world, f, boss, boss);
        let opposition = if inside { boss_side - f.expected[i] } else { boss_side };
        let confidence = (own / opposition.max(1.0)).clamp(0.0, 2.0) as f64;
        let sim = world.sim(id);
        let freedom = if inside { 1.0 - sim.t(Trait::Loyalty) / 100.0 } else { 1.0 };
        let drive = ambition_drive(sim.t(Trait::Ambition)) * (1.0 + sim.grievance as f64) * freedom as f64;
        if world.rng.gen_bool(challenge_probability(drive * nobility::quiet(world, &world.tribe) as f64 * if boss_of_all(world, f, boss) { statecraft::awe(world) * crate::oaths::restraint(world, id) } else { 1.0 }, confidence)) {
            return challenge(world, f, boss, i);
        }
    }
    false
}

fn boss_of_all(world: &World, f: &Factions, boss: usize) -> bool {
    world.tribe.chief == Some(f.adults[boss])
}

/// What captain `i` could expect to bring against the chief, and the chief against them.
pub(crate) fn captains_odds(world: &World, f: &Factions, i: usize, chief: usize) -> (f32, f32) {
    let below = f.is_below(i, chief);
    let own = side_strength(world, f, i, if below { chief } else { i });
    // Those the captain brings along are lost to the chief.
    let gone = if below { f.comes(world, i, chief) * f.expected[i] } else { 0.0 } + warbands::drawn_away(world, f, i, chief);
    (own, side_strength(world, f, chief, chief) - gone)
}

/// Captains with a warband at their back weigh taking the seat, whoever they
/// follow. The first who dares tries. Returns whether anyone's place changed.
fn coup_stage(world: &mut World, f: &Factions) -> bool {
    if !world.cfg.warbands {
        return false;
    }
    let Some(chief) = world.tribe.chief.and_then(|c| f.pos_of(c)) else { return false };
    let chief_id = f.adults[chief];
    for i in (0..f.len()).filter(|&i| i != chief) {
        let id = f.adults[i];
        if world.sim(id).sits_out || crate::living::is(world, id) || warbands::war_party(world, id).is_none() || !world.sim(chief_id).alive || !(camp::same(world, id, chief_id) || camp::gathered(world)) {
            continue;
        }
        let (own, opposition) = captains_odds(world, f, i, chief);
        let chance = (warbands::coup_chance(world, id, chief_id, own, opposition) * statecraft::awe(world) * crate::oaths::restraint(world, id)).min(1.0);
        if world.warband_rng.gen_bool(chance) {
            return challenge(world, f, chief, i);
        }
    }
    false
}

/// `challenger` tries to take the place of their boss, by consent or in a
/// fight. Returns whether anyone's place changed.
fn challenge(world: &mut World, f: &Factions, boss: usize, challenger: usize) -> bool {
    let (boss_id, challenger_id) = (f.adults[boss], f.adults[challenger]);
    let for_seat = world.tribe.chief == Some(boss_id);
    if for_seat {
        world.stats.challenges += 1;
        lessons::challenged(world);
        crate::oaths::claims(world, challenger_id);
    } else {
        world.stats.takeovers += 1;
    }

    // The boss's people, tired of their hunger, may accept the challenger
    // without a fight if the challenger is held in greater prestige.
    let mut yielded = true;
    let chance = acceptance(world, f, boss, challenger);
    if world.rng.gen_bool(chance) {
        if for_seat {
            world.stats.challenges_accepted += 1;
        } else {
            world.stats.takeovers_accepted += 1;
        }
    } else if !(for_seat && guards::on(world) && guards::gives_way(world, boss_id, challenger_id, captains_odds(world, f, challenger, boss))) {
        let result = contest(world, f, boss, challenger);
        if for_seat {
            world.stats.allies_in_challenges += result.allies;
            world.stats.lone_challenges += result.lone as u32;
            world.stats.lone_successes += (result.lone && result.won) as u32;
        }
        if !result.won {
            return resolve_failed_challenge(world, f, boss, challenger, &result.rebels);
        }
        if !for_seat {
            world.stats.takeovers_won += 1;
        }
        yielded = false;
    }

    // A client takes over the boss's network. A rival from outside, or one who
    // follows someone else, takes only the seat: the old chief keeps their own people.
    let inside = f.patron[challenger] == boss as u32;
    if inside {
        replace_network_head(world, boss_id, challenger_id);
    }
    if for_seat {
        world.stats.successful_challenges += 1;
        crate::civil::puts_to_death(world, challenger_id, boss_id, yielded);
        take_seat(world, f, challenger);
        guards::after_the_fall(world, boss_id, challenger_id);
    }
    true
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

/// Move a network's place to another person. A challenger already inside it
/// takes the old head's patron. Someone from outside becomes a root instead,
/// so an outside patron can never close a cycle. Their own clients stay put.
pub(crate) fn replace_network_head(world: &mut World, old_head: SimId, new_head: SimId) {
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
        if !world.cfg.household_stores {
            let store = std::mem::take(&mut world.holdings_mut(old_head).store);
            world.holdings_mut(new_head).store += store;
        }
        social::transfer_alliances(world, old_head, new_head);
    }
    let s = world.sim_mut(new_head);
    s.patron = if inside { old_patron } else { None };
    s.grievance = 0.0;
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
pub(crate) fn forgive_challenger(world: &mut World, challenger_id: SimId) {
    let s = world.sim_mut(challenger_id);
    s.prestige *= 0.5;
    s.grievance = 0.0;
}

/// Chance a losing challenger is forgiven by the boss: generosity, or even
/// more for close kin, and certain if the boss somehow died in the fight.
pub(crate) fn forgiveness_chance(world: &World, boss_id: SimId, challenger_id: SimId) -> f64 {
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

/// Resolve what happens to a challenger who lost: forgiven, or thrown out with
/// the rebels who sided with them. From a network they go independent, and
/// default on their debts. A chief drives them out of the tribe if that leaves
/// enough adults on both sides; otherwise only out of the chief's own network.
/// Returns whether anyone's place changed.
fn resolve_failed_challenge(world: &mut World, f: &Factions, boss: usize, challenger: usize, rebels: &[usize]) -> bool {
    let (boss_id, challenger_id) = (f.adults[boss], f.adults[challenger]);
    let for_seat = world.tribe.chief == Some(boss_id);
    if !world.sim(challenger_id).alive || for_seat && crate::civil::puts_to_death(world, boss_id, challenger_id, false) {
        return false;
    }
    if world.rng.gen_bool(forgiveness_chance(world, boss_id, challenger_id).clamp(0.0, 1.0)) {
        forgive_challenger(world, challenger_id);
        if for_seat {
            world.stats.challenges_forgiven += 1;
        } else {
            world.stats.takeovers_forgiven += 1;
        }
        return false;
    }
    let live = live_rebels(world, f, challenger_id, rebels);
    if for_seat {
        world.stats.challenges_thrown_out += 1;
        let leaders: Vec<usize> = std::iter::once(challenger).chain(live.iter().map(|&(pos, _)| pos)).collect();
        let (leave, stay) = social::split_adult_counts(world, f, &leaders);
        if leave >= MIN_SPLIT_ADULTS && stay >= MIN_SPLIT_ADULTS && crate::realms::would_leave(world, f, &leaders) && {
            let way = crate::breakaway::way_out(world, f, &leaders);
            if way == Way::War {
                return true;
            }
            way == Way::Open
        } {
            rebels_follow_challenger(world, &live, challenger_id);
            social::split(world, f, &leaders);
            world.stats.exile_tribes += 1;
            return true;
        }
    } else {
        world.stats.takeovers_thrown_out += 1;
    }
    if world.sim(challenger_id).patron.is_none() {
        return false;
    }
    social::change_patron(world, challenger_id, None);
    rebels_follow_challenger(world, &live, challenger_id);
    true
}

/// Monthly chance that an aggrieved faction leaves, by how it measures up to its rival.
fn split_chance(world: &World, pressure: f32) -> f64 {
    (SPLIT_RATE * ((1.0 - pressure.min(1.0)) * (1.5 - world.tribe.cohesion) * civic::held_together(world) * statecraft::held(world)) as f64).clamp(0.0, 1.0)
}

/// An aggrieved faction outside the ruling one presses the chief to share,
/// and wins a concession if it is strong enough; one too weak to press or to
/// fight may leave to found its own tribe. Without a chief, factions measure
/// themselves against the strongest other network. Returns whether a faction made its bid to leave.
fn faction_stage(world: &mut World, f: &Factions, networks: &[Network]) -> bool {
    let n = f.len();
    if n == 0 {
        return false;
    }
    let chief = world.tribe.chief;
    let cp = chief.and_then(|c| f.pos_of(c));
    let ruling = cp.map(|c| f.root[c] as usize);
    let customs = culture::of(&world.tribe);
    let mut leaders: Vec<usize> = (0..n).filter(|&i| f.root[i] as usize == i).collect();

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
        if Some(r) == ruling || networks[r].size < 2 || crate::living::is(world, f.adults[r]) {
            continue;
        }
        let rival = chief_side.unwrap_or_else(|| {
            strongest.iter().find(|(i, _)| *i != r).map(|&(_, s)| s).unwrap_or(1.0).max(1.0)
        });
        let grievance = world.sim(f.adults[r]).grievance;
        let pressure = side_strength(world, f, r, f.root[r] as usize) / rival;
        // People under foreign rule leave sooner, and with others who speak as they
        // do. If those are too many or too few, the network may still leave by itself.
        let together = tongue::separatists(world, f, r).map(|others| [vec![r], others].concat()).filter(|going| {
            let (leave, stay) = social::split_adult_counts(world, f, going);
            leave >= MIN_SPLIT_ADULTS && stay >= MIN_SPLIT_ADULTS
        });
        if let Some(going) = together {
            if world.rng.gen_bool(split_chance(world, pressure)) && crate::realms::would_leave(world, f, &going) {
                crate::secession::depart(world, f, &going, true);
                return true;
            }
        } else if grievance > SPLIT_THRESHOLD
            && networks[r].size >= MIN_SPLIT_ADULTS
            && n - networks[r].size >= MIN_SPLIT_ADULTS
            && world.rng.gen_bool(split_chance(world, pressure))
            && crate::realms::would_leave(world, f, &[r])
        {
            crate::secession::depart(world, f, &[r], false);
            return true;
        }
        // A network presses for what it is aggrieved about: customs, or food.
        let about_customs = network::customs_grievance(networks[r].customs, customs) > networks[r].hunger;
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
                    culture::concede(world, networks[r].customs);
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
        let cfg = Config { grid: 8, starting_population: population, election, challenges: true, ..Config::bare() };
        let mut w = World::new(cfg, 42);
        w.activate(0);
        w.tribe.customs[culture::DIVISION] = 0.0;
        w
    }

    #[test]
    fn whoever_is_played_does_not_choose_sides_in_a_contest() {
        let mut w = world(ElectionMethod::Tournament, 6);
        let m = w.tribe.members.clone();
        for &id in &m {
            w.sim_mut(id).age = 300;
            w.sim_mut(id).patron = None;
        }
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[0]);
        w.sim_mut(m[2]).traits.set(Trait::Loyalty, 100.0);
        w.tribe.alliances.push((m[0], m[3]));
        let mut dice: rand_chacha::ChaCha8Rng = rand::SeedableRng::seed_from_u64(1);
        for &id in &m[2..4] {
            crate::living::play_here(&mut w, id);
            let f = Factions::build(&mut w);
            let mut sides = [Backing::default(), Backing::default()];
            for _ in 0..100 {
                contest_with(&mut w, &f, f.pos_of(m[0]).unwrap(), f.pos_of(m[1]).unwrap(), Some(&mut dice), Some(&mut sides), false);
            }
            assert!(sides.iter().all(|s| !s.came.contains_key(&id)));
            f.release(&mut w);
        }
    }

    #[test]
    fn whoever_is_played_does_not_oppose_a_claim_to_an_empty_seat() {
        let mut w = world(ElectionMethod::Tournament, 4);
        let m = w.tribe.members.clone();
        for &id in &m {
            w.sim_mut(id).age = 300;
            w.sim_mut(id).patron = Some(m[1]);
        }
        for &id in &m[..2] { w.sim_mut(id).patron = None; }
        w.sim_mut(m[1]).grievance = 10.0;
        crate::living::play_here(&mut w, m[1]);
        let f = Factions::build(&mut w);
        let mut dice: rand_chacha::ChaCha8Rng = rand::SeedableRng::seed_from_u64(1);
        assert!(resolve_claim_with(&mut w, &f, f.pos_of(m[0]).unwrap(), Some(&mut dice)));
        f.release(&mut w);
    }

    #[test]
    fn whoever_is_played_does_not_press_the_chief_or_break_away() {
        let mut w = world(ElectionMethod::Tournament, 60);
        let m = w.tribe.members.clone();
        w.tribe.chief = Some(m[0]);
        w.tribe.policy = Policy::KinFirst;
        for (i, &id) in m.iter().enumerate() {
            w.sim_mut(id).age = 300;
            w.sim_mut(id).patron = (i >= 2).then_some(m[i % 2]);
        }
        w.sim_mut(m[1]).grievance = 1.0;
        crate::living::play_here(&mut w, m[1]);
        let f = Factions::build(&mut w);
        let networks = network::networks(&w, &f);
        for _ in 0..500 { assert!(!faction_stage(&mut w, &f, &networks)); }
        assert_eq!(w.stats.concessions + w.stats.custom_concessions, 0);
        f.release(&mut w);
    }

    #[test]
    fn a_chiefs_example_catches_on_slowly_and_outlasts_the_reign() {
        // Months until the people share the way their chief would.
        let mut took = Vec::new();
        for seed in 0..40 {
            let mut w = world(ElectionMethod::Tournament, 6);
            w.cfg.household_stores = true;
            w.household_rng = rand::SeedableRng::seed_from_u64(seed);
            let chief = w.tribe.members[0];
            (w.tribe.chief, w.tribe.sharing) = (Some(chief), Policy::KinFirst);
            w.sim_mut(chief).traits.set(Trait::Generosity, 90.0);
            w.month = 0;
            while w.tribe.sharing == Policy::KinFirst && w.month < 6000 {
                sharing_policy(&mut w);
                assert_eq!((w.tribe.policy, policy_of(&w, chief)), (Policy::Need, w.tribe.sharing));
                w.month += 1;
            }
            took.push(w.month);
            if seed == 0 {
                w.tribe.concession_until = w.month + 2;
                sharing_policy(&mut w);
                assert_eq!((policy_of(&w, chief), w.tribe.sharing), (Policy::Equal, Policy::Need), "a concession is not custom");
                w.month += 3;
                w.tribe.chief = None;
                sharing_policy(&mut w);
                assert_eq!(policy_of(&w, chief), Policy::Need);
            }
        }
        assert!(took.iter().all(|&t| t > SWAY_AFTER), "never at once");
        let mean = took.iter().sum::<u32>() / 40;
        assert!((200..700).contains(&mean), "{mean} months");
    }

    #[test]
    fn a_forced_rule_leaves_the_custom_alone() {
        let mut w = world(ElectionMethod::Tournament, 6);
        w.cfg.household_stores = true;
        w.cfg.forced_policy = Some(Policy::Equal);
        (w.tribe.chief, w.tribe.sharing) = (Some(w.tribe.members[0]), Policy::KinFirst);
        for month in 0..5000 {
            w.month = month;
            sharing_policy(&mut w);
        }
        assert_eq!((policy_of(&w, w.tribe.members[0]), w.tribe.sharing), (Policy::Equal, Policy::KinFirst));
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
        let strongest = *contenders.iter().max_by(|&&a, &&b| w.sim(a).combat_power(&w).total_cmp(&w.sim(b).combat_power(&w))).unwrap();
        let weakest = *contenders.iter().min_by(|&&a, &&b| w.sim(a).combat_power(&w).total_cmp(&w.sim(b).combat_power(&w))).unwrap();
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
        w.sim_mut(m[2]).grievance = 1.0;
        let f = Factions::build(&mut w);
        let boss = f.pos_of(m[1]).unwrap();
        let challenger = f.pos_of(m[2]).unwrap();
        replace_network_head(&mut w, f.adults[boss], f.adults[challenger]);
        f.release(&mut w);

        assert_eq!(w.sim(m[0]).patron, None, "the grandboss stays at the top");
        assert_eq!(w.sim(m[2]).patron, Some(m[0]), "the challenger takes the boss's old patron");
        assert_eq!(w.sim(m[1]).patron, Some(m[2]), "the old boss follows the challenger");
        assert_eq!(w.sim(m[3]).patron, Some(m[2]), "the other client follows the challenger");
        assert_eq!(social::leader_of(&w, m[2]), m[0]);
        assert_eq!(social::leader_of(&w, m[1]), m[0]);
        assert_eq!(w.sim(m[2]).grievance, 0.0);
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
        replace_network_head(&mut w, f.adults[boss], f.adults[challenger]);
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
        replace_network_head(&mut w, f.adults[boss], f.adults[challenger]);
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
        replace_network_head(&mut w, f.adults[boss], f.adults[challenger]);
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
        w.sim_mut(m[1]).grievance = 0.5;
        let f = Factions::build(&mut w);
        let boss = f.pos_of(m[0]).unwrap();
        let challenger = f.pos_of(m[1]).unwrap();
        let rebel = f.pos_of(m[3]).unwrap();
        assert!(resolve_failed_challenge(&mut w, &f, boss, challenger, &[rebel]));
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
        w.sim_mut(m[1]).grievance = 0.5;
        let f = Factions::build(&mut w);
        let boss = f.pos_of(m[0]).unwrap();
        let challenger = f.pos_of(m[1]).unwrap();
        let rebel = f.pos_of(m[3]).unwrap();
        assert!(!resolve_failed_challenge(&mut w, &f, boss, challenger, &[rebel]));
        f.release(&mut w);
        assert_eq!(w.sim(m[1]).patron, Some(m[0]), "forgiven challenger stays");
        assert_eq!(w.sim(m[1]).prestige, 5.0, "lost half their prestige");
        assert_eq!(w.sim(m[1]).grievance, 0.0);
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
        let boss = f.pos_of(m[0]).unwrap();
        let challenger = f.pos_of(m[1]).unwrap();
        let rebel = f.pos_of(m[5]).unwrap();
        assert!(resolve_failed_challenge(&mut w, &f, boss, challenger, &[rebel]));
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
    fn big_tribes_hold_together_less_well() {
        let at = |n: u32, breakups: bool| {
            let mut w = world(ElectionMethod::Tournament, n);
            w.cfg.breakups = breakups;
            let f = Factions::build(&mut w);
            let c = social::cohesion(&w, &f);
            f.release(&mut w);
            c
        };
        assert_eq!(at(40, true), at(40, false), "everyone knows everyone");
        assert!((at(240, true) - at(240, false) / 2.0).abs() < 0.02, "four times as many: half the unity");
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
        assert!(resolve_failed_challenge(&mut w, &f, boss, challenger, &[]));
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
        assert!(resolve_failed_challenge(&mut w, &f, boss, challenger, &[]));
        f.release(&mut w);
        assert!(w.new_tribes.is_empty());
        assert_eq!(w.sim(m[1]).patron, None);
        assert!(w.tribe.members.contains(&m[1]));
    }

    /// Fight `challenger` against the chief m0, from the same start each
    /// time, until the challenger wins and nobody died.
    fn win_the_seat(challenger: usize, setup: impl Fn(&mut World, &[SimId])) -> (World, Vec<SimId>) {
        let mut w = world(ElectionMethod::Tournament, 8);
        let m = w.tribe.members.clone();
        for attempt in 0..200 {
            w.tribe.chief = Some(m[0]);
            for &id in &m {
                w.sim_mut(id).alive = true;
                w.sim_mut(id).patron = None;
                w.sim_mut(id).store = 0.0;
                strength(&mut w, id, 10.0);
            }
            strength(&mut w, m[challenger], 100.0);
            setup(&mut w, &m);
            w.sim_mut(m[0]).traits.set(Trait::Generosity, 100.0);
            let before = w.stats.successful_challenges;
            let f = Factions::build(&mut w);
            let (boss, pos) = (f.pos_of(m[0]).unwrap(), f.pos_of(m[challenger]).unwrap());
            challenge(&mut w, &f, boss, pos);
            f.release(&mut w);
            if w.stats.successful_challenges > before && m.iter().all(|&id| w.sim(id).alive) {
                return (w, m);
            }
            assert!(attempt < 199, "never won");
        }
        unreachable!()
    }

    #[test]
    fn client_who_beats_the_chief_takes_the_network_and_the_seat() {
        let (w, m) = win_the_seat(1, |w, m| {
            follow(w, &m[1..4], m[0]);
            w.sim_mut(m[0]).store = 6.0;
        });
        assert_eq!(w.tribe.chief, Some(m[1]));
        assert_eq!(w.sim(m[1]).patron, None);
        for &id in &[m[0], m[2], m[3]] {
            assert_eq!(w.sim(id).patron, Some(m[1]));
        }
        assert_eq!(w.sim(m[1]).store, 6.0);
        assert_eq!(w.stats.depositions, 0);
    }

    #[test]
    fn rival_head_who_beats_the_chief_takes_only_the_seat() {
        let (w, m) = win_the_seat(1, |w, m| {
            follow(w, &m[2..4], m[1]);
            follow(w, &m[4..6], m[0]);
        });
        assert_eq!(w.tribe.chief, Some(m[1]));
        assert_eq!(w.sim(m[0]).patron, None, "the old chief stays independent");
        assert_eq!(w.sim(m[4]).patron, Some(m[0]), "and keeps their own people");
    }

    #[test]
    fn challenger_nobody_follows_leaves_the_seat_empty() {
        let (w, _) = win_the_seat(1, |w, m| follow(w, &m[4..6], m[0]));
        assert_eq!(w.tribe.chief, None);
        assert_eq!(w.stats.depositions, 1);
    }

    #[test]
    fn heads_pay_out_of_fear_and_loyalty_and_hold_back_when_aggrieved() {
        let mut w = world(ElectionMethod::Tournament, 2);
        let (c, h) = (w.tribe.members[0], w.tribe.members[1]);
        w.sim_mut(h).traits.set(Trait::Loyalty, 50.0);
        let pays = |w: &World, chief: f32, own: f32| readiness_to_pay(w.sim(c), w.sim(h), chief, own);
        let weak = pays(&w, 100.0, 100.0);
        assert!(pays(&w, 300.0, 100.0) > weak, "a stronger chief gets more");
        w.sim_mut(h).traits.set(Trait::Loyalty, 90.0);
        assert!(pays(&w, 100.0, 100.0) > weak, "so does a chief they are loyal to");
        w.sim_mut(h).grievance = 2.0;
        assert!(pays(&w, 100.0, 100.0) < DEFIANCE, "an aggrieved head defies");
    }

    /// Chief m0 with followers faces m5, a head with a grudge, month after
    /// month until the chief acts.
    fn defied(generosity: f32, followers: &[usize], theirs: &[usize]) -> (World, Vec<SimId>) {
        let mut w = world(ElectionMethod::Tournament, 12);
        let m = w.tribe.members.clone();
        w.tribe.chief = Some(m[0]);
        for &id in &m {
            strength(&mut w, id, 50.0);
            w.sim_mut(id).traits.set(Trait::Loyalty, 100.0);
            w.sim_mut(id).traits.set(Trait::KinPreference, 0.0);
        }
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, generosity);
        for &i in followers {
            w.sim_mut(m[i]).patron = Some(m[0]);
        }
        for &i in theirs {
            w.sim_mut(m[i]).patron = Some(m[5]);
        }
        for _ in 0..100 {
            w.sim_mut(m[5]).grievance = 10.0;
            let f = Factions::build(&mut w);
            let moved = tribute_stage(&mut w, &f);
            f.release(&mut w);
            if moved || w.stats.defiant_bought_off > 0 {
                break;
            }
        }
        (w, m)
    }

    #[test]
    fn a_chief_answers_defiance_by_strength_and_generosity() {
        let (w, m) = defied(100.0, &[1, 2, 3], &[]);
        assert_eq!(w.stats.defiant_bought_off, 1, "a generous chief buys them off");
        assert!(w.sim(m[5]).grievance < 10.0);

        let (w, m) = defied(0.0, &[1, 2, 3, 4, 6, 7], &[]);
        assert_eq!(w.stats.defiant_bought_off, 0);
        assert_eq!(w.stats.defiant_beaten + w.stats.defiant_won, 1, "a strong one fights");
        if w.stats.defiant_beaten == 1 && w.sim(m[5]).alive {
            assert_eq!(w.sim(m[5]).patron, Some(m[0]), "the beaten head becomes a client");
        }

        let (w, _) = defied(0.0, &[], &[6, 7, 8, 9]);
        assert_eq!(w.stats.defiant_beaten + w.stats.defiant_won, 0, "a weak one lets it go");
        assert!(w.stats.tribute_defied > 0);
    }

    #[test]
    fn a_boss_who_sits_out_is_defended_by_an_ally_or_gives_way() {
        for defended in [true, false] {
            let mut wins = 0;
            for seed in 0..30 {
                let mut w = world(ElectionMethod::Tournament, 6);
                let m = w.tribe.members.clone();
                w.rng = rand::SeedableRng::seed_from_u64(seed);
                w.tribe.chief = Some(m[0]);
                for &id in &m {
                    strength(&mut w, id, 1.0);
                    w.sim_mut(id).mother = None;
                    w.sim_mut(id).father = None;
                    w.sim_mut(id).partner = None;
                }
                w.sim_mut(m[0]).sits_out = true;
                if defended {
                    w.sim_mut(m[1]).patron = Some(m[0]);
                    w.sim_mut(m[1]).traits.set(Trait::Loyalty, 100.0);
                    w.tribe.cohesion = 1.0;
                    strength(&mut w, m[1], 100.0);
                }
                let f = Factions::build(&mut w);
                let (boss, rival) = (f.pos_of(m[0]).unwrap(), f.pos_of(m[2]).unwrap());
                wins += contest(&mut w, &f, boss, rival).won as u32;
                f.release(&mut w);
                assert!(w.sim(m[0]).alive, "she was never in the fight");
            }
            if defended {
                assert!(wins < 15, "her champion usually holds: lost {wins} of 30");
            } else {
                assert_eq!(wins, 30, "with nobody to fight for her she gives way");
            }
        }
    }

    #[test]
    fn everyone_challenges_only_their_own_boss() {
        // m0 is chief of a separate network; m1 leads m2, the only ambitious one.
        let mut w = world(ElectionMethod::Tournament, 6);
        let m = w.tribe.members.clone();
        for _ in 0..400 {
            w.tribe.chief = Some(m[0]);
            for &id in &m {
                w.sim_mut(id).alive = true;
                w.sim_mut(id).patron = None;
                w.sim_mut(id).traits.set(Trait::Ambition, 0.0);
            }
            w.sim_mut(m[2]).patron = Some(m[1]);
            w.sim_mut(m[2]).traits.set(Trait::Ambition, 100.0);
            w.sim_mut(m[2]).traits.set(Trait::Loyalty, 0.0);
            let f = Factions::build(&mut w);
            challenge_stage(&mut w, &f);
            f.release(&mut w);
        }
        assert!(w.stats.takeovers > 0, "the client tries their patron");
        assert_eq!(w.stats.challenges, 0, "and never the chief over their patron's head");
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
