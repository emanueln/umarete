//! Crime and judgement: theft here, violence in `violence`, and one bench for both.
//!
//! Nobody is born a thief, and most never steal. Real hunger, their own or their children's, drives people
//! to take food from someone's store, granary or ripening field; greed (more ambition than generosity) to
//! take a tool or garment they could use, or a few animals for a herd of their own. Loyalty, kinship and the fear of
//! being caught hold them back.
//!
//! A theft may be seen, more likely in a close-knit tribe, but a witness may
//! keep quiet for a relative or a patron. If nobody speaks up, the victim may
//! accuse whoever they suspect, rightly or not. The nearest boss above the
//! accused whom the victim also answers to judges, and favours their own. How
//! hard they punish is the tribe's custom (`culture::HARSHNESS`). Where there
//! is no such boss, a stronger victim takes back what they lost. Whoever is
//! denied justice, or punished for nothing, bears a grudge (see `violence`).
//! Where there are courts, the elders, the temple or the ruler's judges may
//! hear the case instead, and the loser may appeal (see `courts`).

use crate::breakaway::Way;
use crate::reputation;
use crate::statecraft;
use crate::civic;
use crate::courts;
use crate::pits;
use crate::procedure;
use crate::bosses;
use crate::camp;
use crate::crackdown;
use crate::crews;
use crate::politics;
pub(crate) mod hearing;
use crate::culture;
use crate::farm;
use crate::genes::Trait;
use crate::guards;
use crate::guilds;
use crate::herds;
use crate::kidnap;
use crate::sim::{DeathCause, Sim, SimId};
use crate::social;
use crate::tech::{self, Artifact};
use crate::tools;
use crate::violence::{self, Cause};
use crate::warbands;
use crate::world::{World, person};
use crate::wrongs::{self, Sentence, Wrong};
use crate::writing;
use rand::Rng;
use rand::seq::SliceRandom;

/// Monthly chance that someone with the strongest motive and nothing to hold
/// them back steals.
const THEFT_RATE: f32 = 0.10;
/// Months of food someone can go short before they would steal over it.
const ENDURED: f32 = 0.8;
/// How strong greed is as a motive, next to starvation.
pub(crate) const GREED: f32 = 0.4;
/// Ambition times the lack of generosity, each 0 to 1, that is no more than
/// anyone's. Someone middling in both, at 0.25, is not greedy.
const ORDINARY: f32 = 0.3;
/// People whose belongings a would-be thief knows about.
const MARKS: usize = 4;
/// Most food one thief carries off, in months of food.
const CARRY: f32 = 2.0;
/// Less food than this in a store is not worth stealing.
const WORTHWHILE: f32 = 0.1;
/// Chance a theft is seen in a tribe with no cohesion, and what full cohesion adds.
pub(crate) const SEEN_BASE: f32 = 0.15;
pub(crate) const SEEN_COHESION: f32 = 0.45;
/// How convincing a witness is, and a victim's mere suspicion.
const TESTIMONY: f32 = 0.9;
/// And how convincing it is that the records say so, or just their word against
/// the other's, in a quarrel over land.
pub(crate) const DOCUMENT: f32 = 0.95;
pub(crate) const WORD: f32 = 0.5;
const SUSPICION: f32 = 0.3;
/// How much a full record of offences adds to the doubt about the accused.
const RECORD: f32 = 0.5;
/// Chance that a victim of middling generosity who missed something accuses someone.
const ACCUSE_RATE: f32 = 0.5;
/// Suspicion that falls on anyone, before hunger and reputation add to it.
const SUSPECT_BASE: f32 = 0.1;
/// Grievance of a victim denied justice, and of someone punished for nothing.
const INJUSTICE: f32 = 0.5;
/// Infamy a conviction adds, out of what is left to lose, and monthly retention.
const DISGRACE: f32 = 0.4;
const INFAMY_DECAY: f32 = 0.98;
/// Infamy below which nobody remembers.
const FORGOTTEN: f32 = 0.01;
/// How readily a camp head sets aside a judgment from another camp.
const DEFY: f32 = 0.15;
/// Severity of judgments set aside that makes a camp a tribe of its own, and
/// the share of it still remembered each following month.
const BREAKING: f32 = 1.5;
const DEFIED_DECAY: f32 = 0.98;
/// Fewest adults who can leave, or be left.
const MIN_BAND: usize = 4;
/// How far judgement strays from custom, and how much a record hardens it.
const LEEWAY: f32 = 0.2;
const RECORD_SEVERITY: f32 = 0.2;
/// Severity from which a sentence is a beating, exile, or death. Below, the
/// convict only pays back what was taken.
const BEATING: f32 = 0.35;
const EXILE: f32 = 0.65;
const DEATH: f32 = 0.9;
/// Most severe sentence in a quarrel over land.
const CIVIL: f32 = 0.6;
/// A theft can draw the full punishment of custom once it costs half a year's food.
const GRAVE_THEFT: f32 = 6.0;
/// Most severe sentence for a beating or adultery: exile, never death.
const PETTY: f32 = 0.85;
/// How long a beating slows someone's work, in months, and how much work they manage.
pub const BEATEN_MONTHS: u32 = 3;
pub const BEATEN_LABOUR: f32 = 0.7;
/// Chance of dying of a beating.
const BEATING_DEATH: f64 = 0.02;
/// Food owed for a stolen artifact that can't be given back.
const ARTIFACT_PRICE: f32 = 1.0;
/// Food owed for a beating, and for a life.
const BEATING_PRICE: f32 = 1.0;
pub const BLOOD_PRICE: f32 = 6.0;
/// How much harder than custom a killing is punished than a theft.
const KILLING_SEVERITY: f32 = 0.25;
/// The same for robbing a chief whose bread one eats.
const TREACHERY: f32 = 0.1;
/// Extra chance of being seen robbing a field right by its owner's camp. It
/// falls with every step between the two.
const FIELD_WATCH: f32 = 0.4;
/// Extra chance of being seen with someone else's animals: they are watched,
/// and hard to hide.
const HERD_WATCH: f32 = 0.3;
/// Share of a herd that has to be gone for its owner to be sure of it.
const MISSED: f32 = 0.2;
/// How noisy a fight is: what it adds to the chance that someone sees it.
const NOISE: f32 = 0.3;
/// Grudges against someone who got away with it, the judge who let them, and
/// whoever had the innocent punished.
const UNPUNISHED: f32 = 0.5;
const UNFAIR: f32 = 0.3;
/// Share of a grudge left once the offender has been punished.
const SATISFIED: f32 = 0.25;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Deed {
    /// Food from the store a network head keeps.
    Food(f32),
    /// Grain from a farming household's own granary.
    Grain(f32),
    /// A ripening crop, cut before the household that sowed it could.
    Crops { food: f32, cell: usize },
    /// Animals of a kind, to eat or to keep.
    Animals { kind: usize, n: f32, eat: bool },
    Goods(Artifact),
    Beating,
    Killing,
    /// Taking up with the victim's husband or wife (see `affairs`).
    Adultery,
    /// Trying to murder someone who lived.
    Attempt,
    /// Carrying someone off, or trying to.
    Abduction,
    /// So much food's worth out of a chief's store, a little at a time (see `court`).
    Skimmed(f32),
    /// So much food from the granary of the camp on this parcel, missed by its keeper.
    Common { food: f32, cell: usize },
    /// These very plots of another household's, claimed as their own (see `writing`).
    Land(farm::Field),
    /// Not paying back a loan long overdue (see `interest`, `wrongs`).
    Debt,
    /// Breaking a marriage by going with another, which the one left behind asks to be made good (see `wrongs`).
    Marriage,
    /// Speaking against the people's gods (see `wrongs`).
    Blasphemy,
    /// Plotting against the ruler (see `wrongs`).
    Treason,
}

impl Deed {
    /// What was taken, in months of food. Robbing the chief is judged as treachery.
    fn theft_value(self) -> Option<f32> {
        match self {
            Deed::Food(food) | Deed::Grain(food) | Deed::Crops { food, .. } | Deed::Common { food, .. } => Some(food),
            Deed::Goods(_) => Some(ARTIFACT_PRICE),
            Deed::Animals { kind, n, .. } => {
                let mut herd = [0.0; herds::SPECIES];
                herd[kind] = n;
                Some(herds::meat(&herd))
            }
            _ => None,
        }
    }

    /// What it is called in the chronicle.
    fn name(self) -> &'static str {
        match self {
            Deed::Food(_) | Deed::Common { .. } | Deed::Goods(_) => "theft",
            Deed::Grain(_) => "stealing grain",
            Deed::Crops { .. } => "robbing a field",
            Deed::Animals { .. } => "stealing animals",
            Deed::Beating => "beating someone",
            Deed::Killing => "murder",
            Deed::Adultery => "adultery",
            Deed::Attempt => "trying to murder someone",
            Deed::Abduction => "carrying someone off",
            Deed::Skimmed(_) => "robbing the chief",
            Deed::Land(_) => "taking another's field",
            Deed::Debt => "not paying what they owed",
            Deed::Marriage => "breaking a marriage",
            Deed::Blasphemy => "speaking against the gods",
            Deed::Treason => "plotting against the ruler",
        }
    }
}

impl Deed {
    /// Whether it is a theft or violence that a court may hear (see `courts`), or, with more kinds of
    /// wrong, anything but robbing the chief (see `wrongs`).
    fn goes_to_court(self, world: &World) -> bool {
        !matches!(self, Deed::Adultery | Deed::Skimmed(_) | Deed::Land(_)) || wrongs::on(world) && !matches!(self, Deed::Skimmed(_))
    }

    /// Why someone robbed like this would bear a grudge.
    fn cause(self) -> Cause {
        match self {
            Deed::Animals { .. } => Cause::Rustled,
            Deed::Marriage => Cause::Betrayed,
            _ => Cause::Robbed,
        }
    }

    /// Whether the altar shelters whoever is accused of it (see `procedure`). Nobody runs there from a
    /// quarrel over a field, a debt or a broken marriage, and it doesn't shelter those who spoke against its gods.
    fn sheltered(self) -> bool {
        !matches!(self, Deed::Land(_) | Deed::Debt | Deed::Marriage | Deed::Blasphemy)
    }

    /// One of the kinds of wrong that only come before a judge with more of them (see `wrongs`).
    fn newer(self) -> bool {
        matches!(self, Deed::Debt | Deed::Marriage | Deed::Blasphemy | Deed::Treason)
    }

    /// What kind of wrong it is.
    fn wrong(self) -> Wrong {
        match self {
            Deed::Beating | Deed::Killing | Deed::Attempt | Deed::Abduction => Wrong::Violence,
            Deed::Land(_) => Wrong::Land,
            Deed::Debt => Wrong::Debt,
            Deed::Adultery => Wrong::Adultery,
            Deed::Marriage => Wrong::Marriage,
            Deed::Blasphemy => Wrong::Blasphemy,
            Deed::Treason => Wrong::Treason,
            Deed::Food(_) | Deed::Grain(_) | Deed::Crops { .. } | Deed::Animals { .. } | Deed::Goods(_) | Deed::Skimmed(_) | Deed::Common { .. } => Wrong::Theft,
        }
    }

    /// What was taken, for weighing a theft, robbing the chief among them.
    fn taken(self) -> Option<f32> {
        match self {
            Deed::Skimmed(food) => Some(food),
            _ => self.theft_value(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Offence {
    culprit: SimId,
    victim: SimId,
    deed: Deed,
    /// Chance the victim notices, if nobody tells them.
    noticed: f32,
    /// Chance of being seen on top of the usual.
    exposed: f32,
}

/// How an accusation ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Waiting(u32),
    NoJudge,
    Acquitted,
    Convicted,
}

/// Those who are driven to it steal, and whoever is accused is judged.
pub fn crime_stage(world: &mut World) {
    if !world.cfg.crime {
        return;
    }
    let mut members: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive).collect();
    members.sort_unstable();
    for &id in &members {
        let s = world.sim_mut(id);
        s.infamy *= INFAMY_DECAY;
        s.defied *= DEFIED_DECAY;
    }
    let mut adults: Vec<SimId> = members.iter().copied().filter(|&id| world.sim(id).is_adult()).collect();
    adults.shuffle(&mut world.rng);
    let harshness = harshness_band(world);
    world.stats.adult_months[harshness] += adults.len() as u32;
    let mut about = About::default();
    for &id in &adults {
        if !world.sim(id).alive || kidnap::held(world, id) || crate::living::is(world, id) {
            continue;
        }
        let Some((offence, chance)) = temptation(world, &adults, &members, id, &mut about) else { continue };
        // Fear of what comes after holds some back (see `afterlife`).
        let chance = crate::afterlife::tempted(world, id, chance);
        if world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            about = About::default();
            world.stats.thefts[harshness] += 1;
            if let Some((offence, party)) = with_crew(world, &adults, &offence) {
                crew_job(world, &adults, &members, &offence, &party);
                continue;
            }
            steal(world, &members, &offence);
            aftermath(world, &adults, &offence);
        }
    }
    bosses::orders(world, &adults, &members);
    crackdown::month(world, &adults);
    writing::disputes(world, &adults);
    break_away(world);
}

/// What someone could carry off from this person by night: whether it is grain, how much, and the chance
/// of being seen at it.
pub(crate) fn pickings(world: &World, thief: SimId, victim: SimId) -> Option<(Deed, f32, f32)> {
    let keeper = crate::household::anytime(world, victim);
    let farmer = farm::grain_keeper(world, victim).unwrap_or(victim);
    let open = |x: SimId| world.sim(x).alive && x != thief && crate::household::anytime(world, x) != crate::household::anytime(world, thief) && !farm::same_household(world, x, thief) && camp::within_reach(world, thief, x);
    let store = if open(keeper) { world.sim(keeper).store } else { 0.0 };
    let grain = if open(farmer) { world.sim(farmer).grain } else { 0.0 };
    let (deed, food) = if store >= grain { (Deed::Food(store.min(CARRY)), store.min(CARRY)) } else { (Deed::Grain(grain.min(CARRY)), grain.min(CARRY)) };
    let cohesion = world.tribe_around(thief).cohesion;
    (food >= WORTHWHILE).then_some((deed, food, SEEN_BASE + SEEN_COHESION * cohesion))
}

/// Someone of the active tribe robs this person because they chose to (see `living`). Returns the food,
/// and who was accused and how it ended, if it came to that.
pub(crate) fn rob_alone(world: &mut World, thief: SimId, victim: SimId) -> Option<(f32, Option<(SimId, Verdict)>)> {
    let (deed, food, _) = pickings(world, thief, victim)?;
    let whose = match deed {
        Deed::Grain(_) => farm::grain_keeper(world, victim).unwrap_or(victim),
        _ => crate::household::anytime(world, victim),
    };
    let share = pits::sees(world, thief, whose);
    let grain = matches!(deed, Deed::Grain(_));
    let food = food.min(share * if grain { world.sim(whose).grain } else { world.sim(whose).store });
    if food < WORTHWHILE {
        return None;
    }
    let deed = if grain { Deed::Grain(food) } else { Deed::Food(food) };
    let there = bosses::hoard(world, whose).max(0.01);
    let offence = Offence { culprit: thief, victim: whose, deed, noticed: (2.0 * food / there).min(1.0), exposed: 0.0 };
    let mut members: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive).collect();
    members.sort_unstable();
    let adults: Vec<SimId> = members.iter().copied().filter(|&id| world.sim(id).is_adult()).collect();
    world.stats.thefts[harshness_band(world)] += 1;
    world.holdings_mut(thief).thefts += 1;
    let food = take(world, &offence);
    let left = eat(world, &members, thief, food);
    crate::household::put(world, thief, left);
    Some((food, aftermath(world, &adults, &offence)))
}

/// Those a thief gets to come along, if anyone, and the bigger job it makes.
fn with_crew(world: &mut World, adults: &[SimId], offence: &Offence) -> Option<(Offence, Vec<SimId>)> {
    // A tool or an animal to keep is one person's gain.
    if !world.cfg.crews || matches!(offence.deed, Deed::Goods(_) | Deed::Animals { eat: false, .. }) {
        return None;
    }
    let party = crews::gather(world, adults, offence.culprit, offence.victim);
    if party.len() < 2 {
        return None;
    }
    let most = CARRY * party.len() as f32;
    let mut job = *offence;
    let (food, there) = match offence.deed {
        Deed::Food(_) => (world.sim(offence.victim).store.min(most), world.sim(offence.victim).store),
        Deed::Grain(_) => (world.sim(offence.victim).grain.min(most), world.sim(offence.victim).grain),
        Deed::Common { cell, .. } => {
            let there = world.tribe.granaries.get(&cell).map_or(0.0, |g| g.food);
            (there.min(most), there)
        }
        Deed::Crops { food: own, cell } => {
            let there = farm::ripe_field(world, offence.victim).filter(|f| f.0 == offence.victim && f.1 == cell).map_or(own, |f| f.2);
            (there.min(most), there)
        }
        _ => (0.0, 1.0),
    };
    job.deed = match offence.deed {
        Deed::Food(_) => Deed::Food(food),
        Deed::Grain(_) => Deed::Grain(food),
        Deed::Crops { cell, .. } => Deed::Crops { food, cell },
        Deed::Common { cell, .. } => Deed::Common { food, cell },
        other => {
            let more = herds::prey(&world.sim(offence.victim).herd, most);
            more.map_or(other, |(kind, n, _)| Deed::Animals { kind, n, eat: true })
        }
    };
    job.noticed = offence.noticed.max((2.0 * food / there.max(0.01)).min(1.0));
    job.exposed += crews::exposure(party.len());
    Some((job, party))
}

/// Several people rob someone together, share it out, and stand by each other
/// afterwards or don't.
fn crew_job(world: &mut World, adults: &[SimId], members: &[SimId], job: &Offence, party: &[SimId]) {
    let food = take(world, job);
    world.stats.crew_jobs += 1;
    world.stats.crew_hands += party.len() as u32;
    world.stats.crew_food += food;
    let mut left = food;
    for &id in party {
        world.holdings_mut(id).thefts += 1;
        left = eat(world, members, id, left);
    }
    let leader = crews::bond_by_job(world, party, food);
    let keeper = crate::household::larder(world, if world.sim(leader).alive && members.binary_search(&leader).is_ok() { leader } else { party[0] });
    world.holdings_mut(keeper).store += left;
    crews::boast(world, leader, party.len(), job.victim, world.tribe.id, food);
    answer_for_job(world, adults, job, party, None);
}

/// People sent by a boss rob someone's store or granary. Returns the offence
/// and the food.
pub(crate) fn rob_on_orders(world: &mut World, party: &[SimId], victim: SimId, exposed: f32) -> (Offence, f32) {
    let v = world.sim(victim);
    let (there, grain) = (v.store.max(v.grain), v.grain > v.store);
    let food = there.min(CARRY * party.len() as f32);
    let deed = if grain { Deed::Grain(food) } else { Deed::Food(food) };
    let noticed = (2.0 * food / there.max(0.01)).min(1.0);
    let job = Offence { culprit: party[0], victim, deed, noticed, exposed: exposed + crews::exposure(party.len()) };
    world.stats.thefts[harshness_band(world)] += 1;
    (job, take(world, &job))
}

/// Someone takes a piece of a field from whoever works it and says it is
/// theirs. Returns how it is judged and whether the holder has it back. With a
/// `document` to show, the holder is believed, and who the judge is close to
/// counts for less the closer that is to 1.
pub(crate) fn dispute(world: &mut World, claimant: SimId, holder: SimId, piece: farm::Field, document: Option<f32>) -> (Verdict, bool) {
    let offence = Offence { culprit: claimant, victim: holder, deed: Deed::Land(piece), noticed: 1.0, exposed: 0.0 };
    let held = |world: &World| world.sim(holder).fields.iter().filter(|f| f.cell == piece.cell).map(|f| f.plots).sum::<u32>();
    let before = held(world);
    take(world, &offence);
    let evidence = if document.is_some() { DOCUMENT } else { WORD };
    let verdict = accuse_with(world, &offence, claimant, evidence, 1.0 - document.unwrap_or(0.0), None);
    (verdict, held(world) == before)
}

/// Someone brings a case of one of the newer kinds of wrong against `accused`, with this much to
/// show, whether they did it (`really`) or the accuser only believes so (see `wrongs`).
pub(crate) fn bring(world: &mut World, accused: SimId, victim: SimId, deed: Deed, evidence: f32, really: bool) -> Verdict {
    // Where nobody did it, there is no one but the accuser to put down for it.
    let culprit = if really { accused } else { victim };
    accuse(world, &Offence { culprit, victim, deed, noticed: 1.0, exposed: 0.0 }, accused, evidence)
}

/// Whether whoever sent the thieves is convicted for it.
pub(crate) fn charge(world: &mut World, job: &Offence, boss: SimId) -> Verdict {
    accuse(world, &Offence { culprit: boss, deed: Deed::Food(0.0), ..*job }, boss, TESTIMONY)
}

/// One of a party may be caught and give away the rest.
pub(crate) fn answer_for_job(world: &mut World, adults: &[SimId], job: &Offence, party: &[SimId], sent: Option<(usize, SimId)>) {
    let seen = *party.choose(&mut world.rng).expect("a thief");
    let Some((accused, v)) = aftermath(world, adults, &Offence { culprit: seen, ..*job }) else { return };
    if !party.contains(&accused) { return; }
    if let Verdict::Waiting(_) = v {
        let (job, party) = (*job, party.to_vec());
        v.then(world, move |world, v| {
            if v == Verdict::Convicted { caught(world, accused, &job, &party, sent); }
        });
    } else if v == Verdict::Convicted {
        caught(world, accused, job, party, sent);
    }
}

fn caught(world: &mut World, accused: SimId, job: &Offence, party: &[SimId], sent: Option<(usize, SimId)>) {
    // The first convict has paid it back; the others answer for their part.
    for other in crews::questioned(world, accused, party) {
        if world.sim(other).alive && world.sim(job.victim).alive {
            accuse(world, &Offence { culprit: other, deed: Deed::Food(0.0), ..*job }, other, TESTIMONY);
        }
    }
    if let Some((c, boss)) = sent { bosses::caught(world, c, boss, accused, job.victim, job); }
}

/// Greed: ambition without generosity, beyond what is ordinary. Most people
/// have none, and the worst have `GREED`.
pub fn greed(s: &Sim) -> f32 {
    let grasping = s.t(Trait::Ambition) / 100.0 * (1.0 - s.t(Trait::Generosity) / 100.0);
    if grasping > ORDINARY { GREED * grasping } else { 0.0 }
}

/// The part of someone's hunger that would drive them to steal.
pub fn desperation(hunger: f32) -> f32 {
    (hunger - ENDURED).max(0.0)
}

/// The active tribe's place among mild (0), middling (1) and harsh (2) tribes.
pub fn harshness_band(world: &World) -> usize {
    ((world.tribe.customs[culture::HARSHNESS] * 3.0) as usize).min(2)
}

/// Whether people who know someone's record turn them away this time. Close
/// kin don't.
pub fn shuns(world: &mut World, who: SimId, offender: SimId) -> bool {
    let infamy = world.sim(offender).infamy;
    infamy > FORGOTTEN
        && !social::close_kin(world.sim(who), world.sim(offender))
        && world.rng.gen_bool(infamy.min(1.0) as f64)
}

/// A sim's dependent children in the tribe. `members` is sorted.
fn children<'a>(world: &'a World, members: &'a [SimId], id: SimId) -> impl Iterator<Item = SimId> + 'a {
    let kids = world.sim(id).children.iter().copied();
    kids.filter(|&c| world.sim(c).alive && world.sim(c).is_born() && !world.sim(c).is_adult())
        .filter(|c| members.binary_search(c).is_ok())
}

/// Food someone misses: for themself, and for their children as far as they
/// invest in them.
fn hunger(world: &World, members: &[SimId], id: SimId) -> f32 {
    let s = world.sim(id);
    let kids: f32 = children(world, members, id).map(|c| world.sim(c).starvation.max(0.0)).sum();
    s.starvation.max(0.0) + kids * s.t(Trait::ParentalInvestment) / 100.0
}

/// What ties someone to a victim: loyalty within one network, worn down by
/// grievance, or kinship.
pub fn bond(world: &World, who: SimId, victim: SimId) -> f32 {
    let (t, v) = (world.sim(who), world.sim(victim));
    let kin = if social::close_kin(t, v) { social::kin_bias(t) } else { 0.0 };
    let same_network = camp::leader_of(world, who) == camp::leader_of(world, victim);
    let loyalty = if same_network { t.t(Trait::Loyalty) / 100.0 / (1.0 + t.grievance) } else { 0.0 };
    kin.max(loyalty)
}

/// What every would-be thief sees around them, which stays as it is until one of them does something.
#[derive(Default)]
struct About {
    /// Which things any of the adults have: those that are not 0.
    goods: Option<[u8; Artifact::COUNT]>,
    /// The adults within reach of each camp.
    near: Vec<(usize, Vec<SimId>)>,
}

impl About {
    fn goods(&mut self, world: &World, adults: &[SimId]) -> &[u8; Artifact::COUNT] {
        self.goods.get_or_insert_with(|| {
            let mut all = [0; Artifact::COUNT];
            for &x in adults {
                all.iter_mut().zip(&world.sim(x).goods).for_each(|(all, n)| *all |= n);
            }
            all
        })
    }

    fn near(&mut self, world: &World, adults: &[SimId], id: SimId) -> &[SimId] {
        let camp = world.sim(id).camp;
        let i = self.near.iter().position(|x| x.0 == camp).unwrap_or_else(|| {
            self.near.push((camp, adults.iter().copied().filter(|&x| camp::within_reach(world, id, x)).collect()));
            self.near.len() - 1
        });
        &self.near[i].1
    }
}

/// The best theft open to someone among people they know, and the chance they
/// go through with it.
fn temptation(world: &mut World, adults: &[SimId], members: &[SimId], id: SimId, about: &mut About) -> Option<(Offence, f32)> {
    let hunger = hunger(world, members, id);
    let s = world.sim(id);
    let greed = greed(s);
    // Those with a crew steal food for gain too.
    let gain = if s.crew.is_some() { greed } else { 0.0 };
    let desperate = desperation(hunger);
    // The desperate take all they lack.
    let (truly, hunger) = (hunger, if desperate > 0.0 { hunger.max(gain) } else { gain });
    let want = desperate.max(gain);
    if hunger <= 0.0 && greed <= 0.0 {
        return None;
    }
    // Metal cuts for anyone, but nobody dreams of a blade that nobody has.
    let mut heard_of = |a: Artifact| tech::knows(s.knows, a.tech()) || tech::has(about.goods(world, adults), a);
    let coveted: Vec<Artifact> =
        Artifact::ALL.into_iter().filter(|&a| tech::can_use(s.knows, a) && tech::lacks(world, &s.goods, a) && heard_of(a) && tools::wanted(world, s, a)).collect();
    let herd_wanted = if greed > 0.0 { herds::covets(world, id) } else { Default::default() };
    if hunger <= 0.0 && coveted.is_empty() && !herds::has_any(&herd_wanted) {
        return None;
    }
    let known = social::sample(about.near(world, adults, id), MARKS, &mut world.rng);
    let mut best: Option<(Offence, f32, f32)> = None;
    if hunger > 0.0 {
        // Food is in the keeping of network heads, the thief's own included,
        // and grain in that of the households that grew it.
        for x in std::iter::once(id).chain(known.iter().copied()) {
            let keeper = crate::household::larder(world, x);
            let k = world.sim(keeper);
            if keeper == crate::household::owner(world, id) || !k.alive || !camp::within_reach(world, id, keeper) || members.binary_search(&keeper).is_err() || k.store < WORTHWHILE {
                continue;
            }
            let there = k.store * pits::sees(world, id, keeper);
            if there < WORTHWHILE {
                continue;
            }
            let food = there.min(hunger).min(CARRY);
            let freedom = (1.0 - bond(world, id, keeper)) * bosses::daring(world, id, keeper);
            let appeal = food * freedom;
            if best.as_ref().is_none_or(|b| appeal > b.1) {
                let noticed = (2.0 * food / world.sim(keeper).store).min(1.0);
                best = Some((Offence { culprit: id, victim: keeper, deed: Deed::Food(food), noticed, exposed: 0.0 }, appeal, freedom));
            }
        }
        // The common food is by the camp, whoever keeps the food at the keeper's own hearth.
        if !world.tribe.granaries.is_empty() {
            let sites: std::collections::BTreeSet<usize> = std::iter::once(id).chain(known.iter().copied()).filter(|&x| world.sim(x).alive).map(|x| crate::granary::site(world, x)).collect();
            for cell in sites {
                let Some(g) = world.tribe.granaries.get(&cell) else { continue };
                let keeper = g.keeper;
                if g.food < WORTHWHILE || !world.sim(keeper).alive || members.binary_search(&keeper).is_err() || !camp::near_parcel(world, id, cell)
                    || crate::household::hearth(world, keeper) == crate::household::hearth(world, id) {
                    continue;
                }
                let food = g.food.min(hunger).min(CARRY);
                let freedom = (1.0 - bond(world, id, keeper)) * bosses::daring(world, id, keeper);
                let appeal = food * freedom;
                if best.as_ref().is_none_or(|b| appeal > b.1) {
                    let noticed = (2.0 * food / g.food).min(1.0);
                    best = Some((Offence { culprit: id, victim: keeper, deed: Deed::Common { food, cell }, noticed, exposed: 0.0 }, appeal, freedom));
                }
            }
        }
        for &x in &known {
            let Some(farmer) = farm::grain_keeper(world, x).filter(|_| world.sim(x).alive) else { continue };
            let grain = world.sim(farmer).grain;
            if farm::same_household(world, farmer, id) || !camp::within_reach(world, id, farmer) || members.binary_search(&farmer).is_err() || grain < WORTHWHILE {
                continue;
            }
            let there = grain * pits::sees(world, id, farmer);
            if there < WORTHWHILE {
                continue;
            }
            let food = there.min(hunger).min(CARRY);
            let freedom = (1.0 - bond(world, id, farmer)) * bosses::daring(world, id, farmer);
            let appeal = food * freedom;
            if best.as_ref().is_none_or(|b| appeal > b.1) {
                let noticed = (2.0 * food / grain).min(1.0);
                best = Some((Offence { culprit: id, victim: farmer, deed: Deed::Grain(food), noticed, exposed: 0.0 }, appeal, freedom));
            }
        }
    }
    if hunger > 0.0 {
        for &x in known.iter().filter(|&&x| world.sim(x).alive) {
            let Some((farmer, cell, standing)) = farm::ripe_field(world, x) else { continue };
            if farm::same_household(world, farmer, id) || !camp::near_parcel(world, id, cell) || members.binary_search(&farmer).is_err() || standing < WORTHWHILE {
                continue;
            }
            let food = standing.min(hunger).min(CARRY);
            let freedom = (1.0 - bond(world, id, farmer)) * bosses::daring(world, id, farmer);
            let exposed = FIELD_WATCH / (1.0 + camp::steps_to(world, farmer, cell) as f32);
            let appeal = food * freedom * (1.0 - exposed);
            if best.as_ref().is_none_or(|b| appeal > b.1) {
                let noticed = (2.0 * food / standing).min(1.0);
                best = Some((Offence { culprit: id, victim: farmer, deed: Deed::Crops { food, cell }, noticed, exposed }, appeal, freedom));
            }
        }
    }
    if hunger > 0.0 {
        for &x in known.iter().filter(|&&x| world.sim(x).alive) {
            let Some(herder) = herder_within_reach(world, members, id, x) else { continue };
            let Some((kind, n, food)) = herds::prey(&world.sim(herder).herd, hunger.min(CARRY)) else { continue };
            let freedom = (1.0 - bond(world, id, herder)) * bosses::daring(world, id, herder);
            let appeal = food * freedom * (1.0 - HERD_WATCH);
            if food >= WORTHWHILE && best.as_ref().is_none_or(|b| appeal > b.1) {
                best = Some((animal_theft(world, id, herder, kind, n, true), appeal, freedom));
            }
        }
    }
    let mut drive = want / (1.0 + want);
    if best.is_none() {
        drive = greed;
        for &x in known.iter().filter(|&&x| x != id && world.sim(x).alive) {
            let Some(&a) = coveted.iter().find(|&&a| tech::has(&world.sim(x).goods, a)) else { continue };
            let freedom = (1.0 - bond(world, id, x)) * bosses::daring(world, id, x);
            if best.as_ref().is_none_or(|b| freedom > b.1) {
                best = Some((Offence { culprit: id, victim: x, deed: Deed::Goods(a), noticed: 1.0, exposed: 0.0 }, freedom, freedom));
            }
        }
    }
    if best.as_ref().is_none_or(|b| matches!(b.0.deed, Deed::Goods(_))) && herds::has_any(&herd_wanted) {
        for &x in known.iter().filter(|&&x| world.sim(x).alive) {
            let Some(herder) = herder_within_reach(world, members, id, x) else { continue };
            let herd = world.sim(herder).herd;
            let Some(kind) = (0..herds::SPECIES).find(|&k| herd_wanted[k] > 0.0 && herd[k] >= herd_wanted[k]) else { continue };
            let freedom = (1.0 - bond(world, id, herder)) * bosses::daring(world, id, herder);
            let appeal = freedom * (1.0 - HERD_WATCH);
            if best.as_ref().is_none_or(|b| appeal > b.1) {
                best = Some((animal_theft(world, id, herder, kind, herd_wanted[kind], false), appeal, freedom));
            }
        }
    }
    let (offence, _, freedom) = best?;
    // The starving care less about what may happen to them.
    let fear = (seen_chance(world) + offence.exposed) * world.tribe.customs[culture::HARSHNESS] / (1.0 + truly);
    Some((offence, THEFT_RATE * drive * freedom * (1.0 - fear)))
}

/// Who holds the animals of someone a thief knows, if the thief could get at them.
fn herder_within_reach(world: &World, members: &[SimId], thief: SimId, known: SimId) -> Option<SimId> {
    let herder = herds::keeper(world, known)?;
    let open = !farm::same_household(world, herder, thief) && camp::within_reach(world, thief, herder) && members.binary_search(&herder).is_ok();
    open.then_some(herder)
}

fn animal_theft(world: &World, culprit: SimId, victim: SimId, kind: usize, n: f32, eat: bool) -> Offence {
    let noticed = (n / world.sim(victim).herd[kind] / MISSED).min(1.0);
    Offence { culprit, victim, deed: Deed::Animals { kind, n, eat }, noticed, exposed: HERD_WATCH }
}

pub fn seen_chance(world: &World) -> f32 {
    SEEN_BASE + SEEN_COHESION * world.tribe.cohesion
}

/// Stolen food is eaten at once, by the thief and then their children. What is
/// left of a slaughtered animal goes into their network's store.
fn steal(world: &mut World, members: &[SimId], offence: &Offence) {
    world.holdings_mut(offence.culprit).thefts += 1;
    let food = take(world, offence);
    let left = eat(world, members, offence.culprit, food);
    if matches!(offence.deed, Deed::Animals { .. }) {
        let keeper = crate::household::larder(world, offence.culprit);
        world.holdings_mut(keeper).store += left;
    }
}

/// What is stolen leaves its owner. Returns the food to be eaten.
fn take(world: &mut World, offence: &Offence) -> f32 {
    if world.living.is_some() { crate::living::robbed(world, offence.victim); }
    match offence.deed {
        Deed::Animals { kind, n, eat } => {
            let meat = herds::drive_off(world, offence.victim, kind, n, (!eat).then_some(offence.culprit));
            world.stats.food_thefts += 1;
            world.stats.food_stolen += meat;
            world.stats.animal_thefts += 1;
            world.stats.animals_stolen += n;
            if eat { meat } else { 0.0 }
        }
        Deed::Food(food) | Deed::Grain(food) | Deed::Crops { food, .. } | Deed::Common { food, .. } => {
            let mut food = food;
            match offence.deed {
                Deed::Common { cell, .. } => food = world.tribe.granaries.get_mut(&cell).map_or(0.0, |g| g.take(food)),
                Deed::Grain(_) => {
                    world.holdings_mut(offence.victim).grain -= food;
                    world.stats.grain_thefts += 1;
                    world.stats.grain_stolen += food;
                }
                Deed::Crops { cell, .. } => {
                    farm::cut_crop(world, offence.victim, cell, food);
                    world.stats.crop_thefts += 1;
                    world.stats.crops_stolen += food;
                }
                _ => world.holdings_mut(offence.victim).store -= food,
            }
            world.stats.food_thefts += 1;
            match offence.deed {
                Deed::Food(_) => crate::living::spent_food(world, offence.victim, food, 0.0, "was stolen"),
                Deed::Grain(_) => crate::living::spent_food(world, offence.victim, 0.0, food, "was stolen"),
                _ => {}
            }
            world.stats.food_stolen += food;
            food
        }
        Deed::Goods(a) => {
            world.holdings_mut(offence.victim).goods[a as usize] -= 1;
            world.holdings_mut(offence.culprit).goods[a as usize] += 1;
            world.stats.goods_thefts += 1;
            0.0
        }
        Deed::Land(piece) => {
            farm::pass_on(world, offence.victim, offence.culprit, piece);
            0.0
        }
        Deed::Beating | Deed::Killing | Deed::Attempt | Deed::Abduction | Deed::Adultery | Deed::Skimmed(_) | Deed::Debt | Deed::Marriage | Deed::Blasphemy | Deed::Treason => unreachable!("not a theft"),
    }
}

/// A thief and their children eat until they are no longer hungry. Returns what is left.
fn eat(world: &mut World, members: &[SimId], thief: SimId, food: f32) -> f32 {
    let mut left = food;
    let mouths: Vec<SimId> = std::iter::once(thief).chain(children(world, members, thief)).collect();
    for id in mouths {
        left = eat_one(world, id, left);
    }
    left
}

/// Someone eats until they are no longer hungry. Returns what is left.
pub fn eat_one(world: &mut World, id: SimId, food: f32) -> f32 {
    let sim = world.sim_mut(id);
    let eaten = sim.starvation.max(0.0).min(food);
    sim.starvation -= eaten;
    food - eaten
}

/// Someone was beaten or killed in the active tribe. In the `open`, as in a
/// feud, everyone knows who did it. A survivor knows too. Otherwise a witness
/// may speak up, or the dead's kin accuse whoever bore them a grudge, rightly
/// or not. Returns who is held to have done it, if anyone, and the verdict.
pub fn answer_for(world: &mut World, adults: &[SimId], culprit: SimId, victim: SimId, open: bool) -> (Option<SimId>, Option<Verdict>) {
    inquire(world, adults, culprit, victim, open, NOISE, &[])
}

/// The same for something done with this much `noise`, where these people are
/// suspected as well, so much each, for what they had to gain. Someone's own
/// family is above suspicion only as long as they gain nothing.
pub(crate) fn inquire(world: &mut World, adults: &[SimId], culprit: SimId, victim: SimId, open: bool, noise: f32, gainers: &[(SimId, f32)]) -> (Option<SimId>, Option<Verdict>) {
    let killed = !world.sim(victim).alive;
    let deed = if killed { Deed::Killing } else { Deed::Beating };
    let offence = Offence { culprit, victim, deed, noticed: 1.0, exposed: noise };
    let near: Vec<SimId> =
        adults.iter().copied().filter(|&x| x != culprit && x != victim && world.sim(x).alive && camp::within_reach(world, culprit, x)).collect();
    let mut saw = None;
    let seen = open || {
        let looked = world.rng.gen_bool((seen_chance(world) + noise).clamp(0.0, 1.0) as f64);
        let witness = near.choose(&mut world.rng).copied().filter(|_| looked);
        saw = witness;
        witness.is_some_and(|w| !world.rng.gen_bool(hush_chance(world, w, culprit).clamp(0.0, 1.0) as f64))
    };
    if seen {
        // In the open, the victim saw it as well as anyone.
        return (Some(culprit), Some(accuse_seen(world, &offence, culprit, TESTIMONY, saw.unwrap_or(victim))));
    }
    if !killed {
        // Their word against the other's.
        return (Some(culprit), Some(accuse_seen(world, &offence, culprit, 0.5, victim)));
    }
    let suspects: Vec<(SimId, f32)> = near
        .into_iter()
        .chain([culprit])
        .filter(|&x| !social::close_kin(world.sim(x), world.sim(victim)))
        .map(|x| (x, world.sim(x).grudges.iter().filter(|g| g.against == victim).map(|g| g.weight).sum::<f32>()))
        .filter(|s| s.1 > 0.0)
        .chain(gainers.iter().copied().filter(|g| g.0 != victim && world.sim(g.0).alive))
        .collect();
    match suspects.choose_weighted(&mut world.rng, |s| s.1).ok().map(|s| s.0) {
        Some(suspect) => (Some(suspect), Some(accuse(world, &offence, suspect, SUSPICION))),
        None => (None, None),
    }
}

/// What someone has that others could get at, in months of food.
pub(crate) fn wealth(world: &World, id: SimId) -> f32 {
    wealth_at(world, id, id)
}

/// Where the ruler and those who answer to them find the food: the hearth's
/// store for a free person, and only their own goods if they are bound.
pub(crate) fn liable(world: &World, id: SimId) -> SimId {
    let s = world.sim(id);
    if s.bond.is_some() || s.is_bound(world.month) { id } else { crate::household::owner(world, id) }
}

/// The grain and the purse are still the person's own.
pub(crate) fn means(world: &World, id: SimId) -> f32 {
    wealth_at(world, id, liable(world, id))
}

fn wealth_at(world: &World, id: SimId, store: SimId) -> f32 {
    world.sim(store).store.max(0.0) + world.sim(id).grain + world.sim(id).coin
}

/// Someone hands over a sum: coin as far as it is good, then food, which `to` eats
/// if they are hungry and otherwise puts by.
pub(crate) fn pay(world: &mut World, from: SimId, to: SimId, sum: f32) -> f32 {
    pay_from(world, from, from, to, sum)
}

pub(crate) fn pay_at_home(world: &mut World, from: SimId, to: SimId, sum: f32) -> f32 {
    let store = liable(world, from);
    if store == liable(world, to) { return 0.0 }
    pay_from(world, from, store, to, sum)
}

pub(crate) fn pay_from(world: &mut World, from: SimId, store: SimId, to: SimId, sum: f32) -> f32 {
    let coin = guilds::settle(world, from, to, sum);
    coin + pay_food(world, from, store, to, sum - coin)
}

/// The same in nothing but food.
pub(crate) fn pay_food(world: &mut World, from: SimId, store: SimId, to: SimId, sum: f32) -> f32 {
    let kept = &mut world.holdings_mut(store).store;
    let part = kept.max(0.0).min(sum);
    *kept -= part;
    let mut left = sum - part;
    let grain = &mut world.holdings_mut(from).grain;
    let part = grain.max(0.0).min(left);
    *grain -= part;
    left -= part;
    let food = (sum - left).max(0.0);
    receive(world, to, food);
    food
}

/// Someone eats what they are given if they are hungry, and puts the rest by.
pub(crate) fn receive(world: &mut World, to: SimId, food: f32) {
    let spare = eat_one(world, to, food);
    let keeper = crate::household::owner(world, to);
    let keeps = crate::household::keeps(world, keeper);
    let s = world.sim_mut(keeper);
    if keeps {
        s.store += spare;
    } else {
        // What followers put in a store is their patron's.
        farm::add_grain(s, spare, farm::WILD_SEED);
    }
}

/// Someone who was caught at it, or given away, answers for what they did.
pub(crate) fn denounce(world: &mut World, culprit: SimId, victim: SimId, deed: Deed) -> Verdict {
    accuse_seen(world, &Offence { culprit, victim, deed, noticed: 1.0, exposed: 0.0 }, culprit, TESTIMONY, victim)
}

/// Someone is accused of what `culprit` did, on no more than suspicion.
pub(crate) fn suspected(world: &mut World, culprit: SimId, accused: SimId, victim: SimId, deed: Deed) -> Verdict {
    accuse(world, &Offence { culprit, victim, deed, noticed: 1.0, exposed: 0.0 }, accused, SUSPICION)
}

/// A witness may name the thief. Otherwise a victim who misses something may
/// accuse whoever they suspect. Returns who was accused, and how it ended.
fn aftermath(world: &mut World, adults: &[SimId], offence: &Offence) -> Option<(SimId, Verdict)> {
    if world.rng.gen_bool((seen_chance(world) + offence.exposed).clamp(0.0, 1.0) as f64) {
        let others: Vec<SimId> =
            adults.iter().copied().filter(|&x| x != offence.culprit && x != offence.victim && world.sim(x).alive && camp::within_reach(world, offence.culprit, x)).collect();
        if let Some(&witness) = others.choose(&mut world.rng) {
            world.stats.thefts_seen += 1;
            if world.rng.gen_bool(hush_chance(world, witness, offence.culprit).clamp(0.0, 1.0) as f64) {
                world.stats.thefts_hushed_up += 1;
            } else {
                return Some((offence.culprit, accuse_seen(world, offence, offence.culprit, TESTIMONY, witness)));
            }
        }
    }
    let victim = world.sim(offence.victim);
    let accuses = offence.noticed * ACCUSE_RATE * (1.5 - victim.t(Trait::Generosity) / 100.0);
    if world.rng.gen_bool(accuses.clamp(0.0, 1.0) as f64)
        && let Some(suspect) = suspect(world, adults, offence.victim)
    {
        return Some((suspect, accuse(world, offence, suspect, SUSPICION)));
    }
    None
}

/// Chance a witness keeps quiet: for a relative by kin preference, for a
/// patron by loyalty.
pub(crate) fn hush_chance(world: &World, witness: SimId, thief: SimId) -> f32 {
    let (w, t) = (world.sim(witness), world.sim(thief));
    let kin = if social::close_kin(w, t) { social::kin_bias(w) } else { 0.0 };
    let below = social::patrons_of(world, witness).any(|p| p == thief);
    let mate = if crews::mates(world, witness, thief) { 1.0 } else { 0.0 };
    kin.max(if below { w.t(Trait::Loyalty) / 100.0 } else { 0.0 }).max(mate)
}

/// Whom a victim suspects: the hungry and the infamous, and less readily
/// their own kin and people.
fn suspect(world: &mut World, adults: &[SimId], victim: SimId) -> Option<SimId> {
    let suspects: Vec<(SimId, f32)> = adults
        .iter()
        .copied()
        .filter(|&x| x != victim && world.sim(x).alive && camp::within_reach(world, victim, x))
        .map(|x| {
            let s = world.sim(x);
            (x, (SUSPECT_BASE + s.starvation.max(0.0) + s.infamy) * (1.0 - bond(world, victim, x)) * reputation::suspicion(world, x))
        })
        .collect();
    suspects.choose_weighted(&mut world.rng, |s| s.1).ok().map(|s| s.0)
}

/// Someone's boss, their boss's boss and so on, ending with the chief.
fn above(world: &World, id: SimId) -> Vec<SimId> {
    let mut chain: Vec<SimId> = social::patrons_of(world, id).take(world.tribe.members.len()).collect();
    if let Some(chief) = world.tribe.chief.filter(|&c| c != id && !chain.contains(&c)) {
        chain.push(chief);
    }
    chain
}

/// Who judges the accused: the nearest boss above them whom the victim answers
/// to as well, which may be the victim. Nobody judges a chief.
pub fn judge(world: &World, accused: SimId, victim: SimId) -> Option<SimId> {
    if world.tribe.chief == Some(accused) {
        return None;
    }
    let victims = above(world, victim);
    above(world, accused).into_iter().find(|&b| world.sim(b).alive && b != accused && (b == victim || victims.contains(&b)))
}

/// Chance a judge finds the accused guilty. A bad name counts against them.
/// Judges go easy on their kin and believe their kin's accusations; one who is
/// the victim is less fair the less generous they are. How far they can favour
/// the accused is `partial`.
fn conviction_chance(judge: &Sim, accused: &Sim, victim: &Sim, evidence: f32, partial: f32) -> f32 {
    let mut p = evidence + (1.0 - evidence) * RECORD * accused.infamy;
    if judge.id == victim.id {
        p += (1.0 - p) * (1.0 - judge.t(Trait::Generosity) / 100.0) * 0.5;
    } else if social::close_kin(judge, victim) {
        p += (1.0 - p) * social::kin_bias(judge) * 0.5;
    }
    if social::close_kin(judge, accused) {
        p *= swayed(1.0 - social::kin_bias(judge), partial);
    }
    p.clamp(0.0, 1.0)
}

/// What is left of a chance once someone has a hold on the judge that would
/// leave `share` of it, if that counts only in part.
fn swayed(share: f32, partial: f32) -> f32 {
    if partial >= 1.0 { share } else { 1.0 - (1.0 - share) * partial }
}

fn accuse(world: &mut World, offence: &Offence, accused: SimId, evidence: f32) -> Verdict {
    accuse_with(world, offence, accused, evidence, 1.0, None)
}

/// The same where `witness` saw it, or caught them at it (see `procedure`).
fn accuse_seen(world: &mut World, offence: &Offence, accused: SimId, evidence: f32, witness: SimId) -> Verdict {
    accuse_with(world, offence, accused, evidence, 1.0, Some(witness))
}

fn accuse_with(world: &mut World, offence: &Offence, accused: SimId, evidence: f32, partial: f32, witness: Option<SimId>) -> Verdict {
    let partial = partial * civic::partial(world);
    world.stats.accusations += 1;
    world.stats.false_accusations += (accused != offence.culprit) as u32;
    if !matches!(offence.deed, Deed::Beating | Deed::Killing | Deed::Attempt | Deed::Abduction | Deed::Adultery | Deed::Land(_)) && !offence.deed.newer() {
        bosses::avenge(world, offence.victim, accused);
    }
    // Those a ruler leaves behind judge whoever killed them.
    let lord = judge(world, accused, offence.victim);
    let Some(judge) = lord.or_else(|| guards::avenger(world, offence.victim, accused)) else {
        world.stats.without_judge += 1;
        if matches!(offence.deed, Deed::Beating | Deed::Killing | Deed::Attempt | Deed::Abduction | Deed::Adultery) || offence.deed.newer() {
            return Verdict::NoJudge;
        }
        // Nobody to judge: the victim takes back what they lost if they can.
        if following_strength(world, offence.victim) > following_strength(world, accused) {
            world.stats.taken_back += 1;
            repay(world, accused, offence);
            wronged(world, accused, offence);
        } else {
            world.holdings_mut(offence.victim).grievance += INJUSTICE;
            violence::resent(world, offence.victim, accused, UNPUNISHED, offence.deed.cause());
        }
        return Verdict::NoJudge;
    };
    if world.tribe.chief == Some(judge) {
        world.stats.judged_by_chief += 1;
    } else {
        world.stats.judged_by_patron += 1;
    }
    // Someone who fears what is coming may run to the altar, and be sheltered there.
    if judge != offence.victim && offence.deed.sheltered() && procedure::sanctuary(world, accused, offence.victim, offence.culprit, dread(world, offence, accused), offence.deed.name()) {
        repay(world, accused, offence);
        if world.sim(offence.victim).alive && !matches!(offence.deed, Deed::Beating | Deed::Killing | Deed::Attempt | Deed::Abduction | Deed::Adultery | Deed::Treason) {
            violence::resent(world, offence.victim, accused, UNPUNISHED, offence.deed.cause());
        }
        return Verdict::Acquitted;
    }
    // Where there are courts, a theft or violence the boss would judge may go before another bench.
    let seat = if lord.is_some() && judge != offence.victim && offence.deed.goes_to_court(world) {
        courts::seat(world, judge, accused, offence.victim)
    } else {
        None
    };
    let judge = seat.map_or(judge, |s| s.judge);
    let p = chance(world, judge, seat.as_ref(), offence, accused, evidence, partial);
    world.stats.civic.heard += world.tribe.arts.law.is_some() as u32;
    // Oaths, helpers, witnesses and ordeals, where custom has them.
    let case = procedure::Case { judge, seat: seat.as_ref(), accused, victim: offence.victim, culprit: offence.culprit, witness };
    let heard = procedure::hear(world, &case, p);
    hearing::Trial { judge, accused, offence: *offence, evidence, seat, heard, partial, appeal: None }.hear(world)
}

fn verdict(world: &mut World, offence: &Offence, judge: SimId, accused: SimId, seat: Option<&courts::Seat>, guilty: bool, repay_only: bool) -> Verdict {
    if !guilty {
        if judge != offence.victim && world.sim(offence.victim).alive {
            world.holdings_mut(offence.victim).grievance += INJUSTICE * civic::rancour(world);
            if !matches!(offence.deed, Deed::Beating | Deed::Attempt | Deed::Abduction | Deed::Adultery | Deed::Blasphemy | Deed::Treason) {
                violence::resent(world, offence.victim, accused, UNPUNISHED, offence.deed.cause());
            }
            if social::close_kin(world.sim(judge), world.sim(accused)) {
                violence::resent(world, offence.victim, judge, UNFAIR, Cause::Judged);
            }
        }
        return Verdict::Acquitted;
    }
    punish_by(world, offence, judge, accused, seat, repay_only);
    Verdict::Convicted
}

/// How hard a sentence the accused may expect, and whether it is for blood.
fn dread(world: &World, offence: &Offence, accused: SimId) -> (f32, bool) {
    let blood = matches!(offence.deed, Deed::Killing | Deed::Attempt | Deed::Abduction);
    let deed = match offence.deed {
        Deed::Treason => wrongs::TREASON,
        _ if blood => KILLING_SEVERITY,
        _ => 0.0,
    };
    (world.tribe.customs[culture::HARSHNESS] + deed + RECORD_SEVERITY * world.sim(accused).infamy, blood)
}

/// Chance that `judge`, on a court's `seat` if there is one, finds the accused guilty.
fn chance(world: &mut World, judge: SimId, seat: Option<&courts::Seat>, offence: &Offence, accused: SimId, evidence: f32, partial: f32) -> f32 {
    let partial = match seat {
        Some(s) => partial * courts::partial(s),
        None => partial,
    };
    let mut p = conviction_chance(world.sim(judge), world.sim(accused), world.sim(offence.victim), evidence, partial) * civic::proof(world, evidence);
    if judge != offence.victim && crews::mates(world, judge, accused) {
        world.stats.looked_away += 1;
        p *= swayed(crews::LOOK_AWAY, partial);
    }
    if judge != offence.victim {
        p *= swayed(bosses::lean(world, judge, accused), partial);
    }
    match seat {
        Some(s) => courts::sway(world, s, accused, offence.victim, evidence, p),
        None => p,
    }
}

/// Those with a grudge against a convict have seen some justice done.
pub fn satisfied(world: &mut World, who: SimId, convict: SimId) {
    for g in world.holdings_mut(who).grudges.iter_mut().filter(|g| g.against == convict) {
        g.weight *= SATISFIED;
    }
}

/// Whether the head of the accused's camp sets aside a punishment ordered from
/// another camp and makes it stick. The judge may confront them, and a head who is
/// beaten submits; a judge who gives way or loses has been defied. A camp that
/// has set aside enough of the chief's word leaves the tribe.
fn set_aside(world: &mut World, judge: SimId, accused: SimId, severity: f32) -> bool {
    if !world.cfg.camps || !world.cfg.challenges || camp::same(world, judge, accused) {
        return false;
    }
    let theirs = camp_of(world, accused);
    let Some(head) = camp::head_of(world, &theirs).filter(|&h| h != judge) else { return false };
    let strength = |world: &World, camp: &[SimId]| {
        let adults = camp.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult());
        adults.map(|s| social::fighting_power(world, s, world.tribe.customs[culture::DIVISION])).sum::<f32>()
    };
    let (own, other) = (strength(world, &theirs), strength(world, &camp_of(world, judge)));
    let h = world.sim(head);
    let defies = DEFY
        * (1.0 - 0.5 * h.t(Trait::Loyalty) / 100.0)
        // Word of what was written down carries further.
        * (1.0 + 0.25 * (1.0 - writing::ORDER * writing::strength(world)) * camp::apart(world, judge, accused) as f32)
        * (own / other.max(1.0)).min(1.5)
        * (0.5 + h.grievance.min(1.0))
        * statecraft::defiance(world, accused);
    if !world.rng.gen_bool(defies.clamp(0.0, 1.0) as f64) {
        return false;
    }
    world.stats.judgments_defied += 1;
    let nerve = world.sim(judge).t(Trait::Ambition) as f64 / 100.0;
    if world.rng.gen_bool(nerve) && politics::confront(world, judge, head) {
        world.stats.defiance_crushed += 1;
        return false;
    }
    if !world.sim(head).alive {
        return false;
    }
    world.holdings_mut(head).defied += severity.max(0.1);
    if world.tribe.chief == Some(judge) && world.sim(head).defied >= BREAKING {
        world.tribe.breakaway.push(head);
    }
    true
}

/// The living members who camp with someone.
fn camp_of(world: &World, id: SimId) -> Vec<SimId> {
    let members = world.tribe.members.iter().copied();
    members.filter(|&m| world.sim(m).alive && world.sim(m).is_born() && camp::same(world, id, m)).collect()
}

/// Whether someone who shares a camp with `head` would sooner leave with them than stay with the chief, by the same
/// lights as those asked to walk out over a new chief (see `heirs`).
fn sides_with(world: &World, id: SimId, head: SimId, chief: SimId) -> bool {
    let v = world.sim(id);
    let like = |c: SimId| crate::heirs::liking(world, v, world.sim(c));
    !crate::marriage::married(v, chief) && like(head) + 0.2 * v.grievance.min(2.0) > like(chief)
}

/// Camps the chief could not make obey go their own way, as new tribes. Those there who follow neither the head nor
/// each other go or stay as they please.
fn break_away(world: &mut World) {
    for head in std::mem::take(&mut world.tribe.breakaway) {
        let camp = camp_of(world, head);
        if !world.sim(head).alive || world.tribe.chief.is_none_or(|c| camp.contains(&c)) {
            continue;
        }
        // The head first, and whoever else there answers to nobody in the camp.
        let mut leaders: Vec<SimId> = camp.iter().copied().filter(|&id| world.sim(id).is_adult() && camp::leader_of(world, id) == id).collect();
        leaders.sort_by_key(|&id| (id != head, id));
        if world.cfg.own_minds {
            let chief = world.tribe.chief.unwrap();
            leaders.retain(|&id| id == head || sides_with(world, id, head, chief));
        }
        let f = social::Factions::build(world);
        let leaders: Vec<usize> = leaders.iter().filter_map(|&id| f.pos_of(id)).collect();
        let (leave, stay) = social::split_adult_counts(world, &f, &leaders);
        if leave >= MIN_BAND && stay >= MIN_BAND && crate::realms::would_leave(world, &f, &leaders) && crate::breakaway::way_out(world, &f, &leaders) == Way::Open {
            social::split(world, &f, &leaders);
            world.stats.camps_left += 1;
            world.holdings_mut(head).defied = 0.0;
        }
        f.release(world);
    }
}

/// Someone punished for what they didn't do holds it against their boss, and
/// against whoever accused them.
fn wronged(world: &mut World, accused: SimId, offence: &Offence) {
    if accused != offence.culprit {
        world.holdings_mut(accused).grievance += INJUSTICE * civic::rancour(world);
        if world.sim(offence.victim).alive {
            violence::resent(world, accused, offence.victim, UNPUNISHED, Cause::Judged);
        }
    }
}

/// Carry out a sentence, as a boss with no court would.
#[cfg(test)]
fn punish(world: &mut World, offence: &Offence, judge: SimId, accused: SimId) {
    punish_by(world, offence, judge, accused, None, false);
}

/// Carry out a sentence. It follows the tribe's custom, harder on people with
/// a record and softer on the judge's kin, and a court's bench leans its own way.
fn severity(world: &World, offence: &Offence, judge: SimId, accused: SimId, seat: Option<&courts::Seat>, leeway: f32) -> (f32, bool, bool) {
    let (j, a) = (world.sim(judge), world.sim(accused));
    let kin = if social::close_kin(j, a) { social::kin_bias(j) } else { 0.0 };
    let deed = if matches!(offence.deed, Deed::Killing | Deed::Attempt | Deed::Abduction) {
        KILLING_SEVERITY
    } else if matches!(offence.deed, Deed::Skimmed(_)) {
        TREACHERY
    } else {
        0.0
    };
    let royal = matches!(offence.deed, Deed::Killing | Deed::Attempt) && guards::rules(world, offence.victim);
    let deed = deed + if royal { guards::severity(world, offence.victim) } else { 0.0 };
    let custom = (world.tribe.customs[culture::HARSHNESS] + deed) * (1.0 - 0.5 * kin) + RECORD_SEVERITY * a.infamy;
    let custom = match seat {
        Some(s) => custom + courts::harsh(world, s, matches!(offence.deed, Deed::Killing | Deed::Attempt | Deed::Beating | Deed::Abduction)),
        None => custom,
    };
    let severity = custom + leeway * civic::leeway(world);
    // A small theft can cost someone their home. Only a heavy loss can cost them their life.
    let severity = if world.cfg.proportional_punishment
        && let Some(value) = offence.deed.theft_value().filter(|&value| value < GRAVE_THEFT)
    {
        severity.min(EXILE + (DEATH - 0.01 - EXILE) * value / GRAVE_THEFT)
    } else if world.cfg.proportional_punishment && matches!(offence.deed, Deed::Beating | Deed::Adultery) {
        severity.min(PETTY)
    } else {
        severity
    };
    // Nobody is driven out or put to death over a boundary.
    let civil = matches!(offence.deed, Deed::Land(_));
    let severity = if civil { severity.min(CIVIL) } else { severity };
    (severity, royal, civil)
}

/// The likely bench and sentence, before luck, appeals or a shortfall in repayment.
pub(crate) fn warning(world: &World, culprit: SimId, victim: SimId, deed: Deed) -> &'static str {
    let Some(lord) = judge(world, culprit, victim) else { return "no judge, but their kin may retaliate" };
    let seat = courts::likely(world, lord, culprit, victim);
    let judge = seat.as_ref().map_or(lord, |s| s.judge);
    let offence = Offence { culprit, victim, deed, noticed: 0.0, exposed: 0.0 };
    usual(world, &offence, judge, culprit, seat.as_ref())
}

fn usual(world: &World, offence: &Offence, judge: SimId, culprit: SimId, seat: Option<&courts::Seat>) -> &'static str {
    let (deed, victim) = (offence.deed, offence.victim);
    let (n, _, _) = severity(world, offence, judge, culprit, seat, 0.0);
    let sentence = if wrongs::on(world) {
        let n = wrongs::weight(world, deed.wrong(), deed.taken(), (culprit, victim), n).0;
        wrongs::likely(world, deed.wrong(), n)
    } else if n >= DEATH { Sentence::Death }
    else if n >= EXILE { Sentence::Exile }
    else if n >= BEATING { Sentence::Beating }
    else { Sentence::Restitution };
    match sentence {
        Sentence::Death => "death", Sentence::Exile => "exile", Sentence::Beating => "a beating",
        Sentence::Enslaved => "bondage", Sentence::Maiming => "maiming", Sentence::Fine => "a fine",
        Sentence::Restitution => "repayment",
    }
}

fn punish_by(world: &mut World, offence: &Offence, judge: SimId, accused: SimId, seat: Option<&courts::Seat>, repay_only: bool) {
    world.stats.convictions += 1;
    world.stats.wrongful_convictions += (accused != offence.culprit) as u32;
    let leeway = world.rng.gen_range(-LEEWAY..=LEEWAY);
    let (severity, royal, civil) = severity(world, offence, judge, accused, seat, leeway);
    // A people's law weighs what was taken, and who did it to whom (see `wrongs`).
    let severity = if wrongs::on(world) { wrongs::weigh(world, offence.deed.wrong(), offence.deed.taken(), (accused, offence.victim), severity) } else { severity };
    let shortfall = repay(world, accused, offence);
    let month = world.month;
    let s = world.sim_mut(accused);
    s.convictions += 1;
    s.infamy += DISGRACE * (1.0 - s.infamy);
    reputation::convicted(world, accused);
    wronged(world, accused, offence);
    // What was taken goes back either way; a punishment can be set aside.
    if !repay_only && severity >= BEATING && set_aside(world, judge, accused, severity) {
        return;
    }
    if royal {
        guards::forfeit(world, accused, judge, offence.victim);
    }
    if wrongs::on(world) {
        let form = if repay_only { Sentence::Restitution } else { wrongs::form(world, offence.deed.wrong(), severity) };
        sentence_by_custom(world, offence, (judge, accused), seat, form, (severity, shortfall, royal, civil));
        return;
    }
    if severity >= DEATH {
        execute(world, offence, judge, accused);
    } else if !royal && crate::bondage::hold_for_fine(world, accused, offence.victim, judge, shortfall) {
        // They work off what they couldn't pay, and that is their punishment.
    } else if severity >= EXILE && !world.sim(accused).is_bound(month) {
        send_away(world, judge, accused, seat, royal);
    } else if severity >= BEATING {
        beat(world, offence, judge, accused, civil);
    }
}

/// Carry out the sentence a people's custom has for it (see `wrongs`).
fn sentence_by_custom(world: &mut World, offence: &Offence, (judge, accused): (SimId, SimId), seat: Option<&courts::Seat>, form: Sentence, (severity, shortfall, royal, civil): (f32, f32, bool, bool)) {
    let month = world.month;
    let wrong = offence.deed.wrong();
    let payee = if world.sim(offence.victim).alive { offence.victim } else { judge };
    let mut owed = shortfall;
    let done = match form {
        Sentence::Death => {
            execute(world, offence, judge, accused);
            return wrongs::sentenced(world, wrong, Sentence::Death);
        }
        Sentence::Exile if !world.sim(accused).is_bound(month) => {
            send_away(world, judge, accused, seat, royal);
            return wrongs::sentenced(world, wrong, Sentence::Exile);
        }
        Sentence::Enslaved if !royal && crate::bondage::hold_for_fine(world, accused, offence.victim, judge, wrongs::SOLD.max(shortfall)) => {
            return wrongs::sentenced(world, wrong, Sentence::Enslaved);
        }
        Sentence::Maiming => {
            let s = world.sim_mut(accused);
            s.beaten_until = s.beaten_until.max(month + 1 + wrongs::MAIMED);
            s.infamy += wrongs::BRANDED * (1.0 - s.infamy);
            if wrongs::dies_of_it(world) {
                world.kill_by(accused, DeathCause::Punishment, Some(judge), None);
                let (j, a) = (person(judge), person(accused));
                if let Some(e) = world.chronicle.last_mut() {
                    e.text = format!("{j} had {a} maimed for {}, and {a} died of it", offence.deed.name());
                }
            }
            Sentence::Maiming
        }
        Sentence::Fine => {
            let fine = wrongs::fine(severity, offence.deed.taken());
            let paid = pay_from(world, accused, liable(world, accused), payee, fine);
            wrongs::fined(world, paid);
            owed += fine - paid;
            Sentence::Fine
        }
        Sentence::Restitution => Sentence::Restitution,
        // Whoever can't be sent away or bound is beaten instead.
        Sentence::Beating | Sentence::Exile | Sentence::Enslaved => {
            beat(world, offence, judge, accused, civil);
            Sentence::Beating
        }
    };
    // What they couldn't pay they work off.
    if !royal && world.sim(accused).alive {
        crate::bondage::hold_for_fine(world, accused, offence.victim, judge, owed);
    }
    wrongs::sentenced(world, wrong, done);
}

/// Put a convict to death.
fn execute(world: &mut World, offence: &Offence, judge: SimId, accused: SimId) {
    world.stats.executions += 1;
    world.stats.wrongful_executions += (accused != offence.culprit) as u32;
    for k in social::kin_of(world, accused).into_iter().filter(|k| world.tribe.members.contains(k)).collect::<Vec<_>>() {
        let s = world.sim_mut(k);
        s.grievance += INJUSTICE * social::kin_bias(s);
    }
    let context = if accused != offence.culprit {
        format!("for {}, wrongly", offence.deed.name())
    } else {
        format!("for {}", offence.deed.name())
    };
    world.kill_by(accused, DeathCause::Punishment, Some(judge), Some(context));
}

/// Send a convict from the people, or out of the judge's following.
fn send_away(world: &mut World, judge: SimId, accused: SimId, seat: Option<&courts::Seat>, royal: bool) {
    if royal || world.tribe.chief == Some(judge) || seat.is_some_and(courts::royal) {
        world.stats.exiled += 1;
        world.exiles.push((accused, world.tribe.id));
    } else {
        world.stats.cast_out += 1;
        social::change_patron(world, accused, None);
    }
}

/// Have a convict beaten.
fn beat(world: &mut World, offence: &Offence, judge: SimId, accused: SimId, civil: bool) {
    world.stats.beatings += 1;
    world.holdings_mut(accused).beaten_until = world.month + 1 + BEATEN_MONTHS;
    if !civil && world.rng.gen_bool(BEATING_DEATH) {
        world.kill_by(accused, DeathCause::Punishment, Some(judge), None);
        let (j, a) = (person(judge), person(accused));
        let innocent = if accused != offence.culprit { ", which they hadn't done" } else { "" };
        if let Some(e) = world.chronicle.last_mut() {
            e.text = format!("{j} had {a} beaten for {}{innocent}, and {a} died of it", offence.deed.name());
        }
    }
}

/// `judge` sentences someone who did this to `victim` and was found out.
#[cfg(test)]
pub(crate) fn sentence(world: &mut World, thief: SimId, victim: SimId, deed: Deed, judge: SimId) {
    punish(world, &Offence { culprit: thief, victim, deed, noticed: 1.0, exposed: 1.0 }, judge, thief);
}

/// Give back a stolen artifact or animals, or their worth in food. The convict's network
/// pays from its store and they owe it, then they pay from their own grain and
/// reserves. What they can't pay is lost, unless they are held for it: returns
/// how much that is. Food goes back where it came from:
/// the store of the victim's network, or for grain, their own granary, even
/// when both belong to the same network, or for common food, the camp's. Where each
/// household keeps its own store, one that robbed its own owes nobody else for it.
fn repay(world: &mut World, accused: SimId, offence: &Offence) -> f32 {
    let mut owed = match offence.deed {
        Deed::Food(food) | Deed::Grain(food) | Deed::Crops { food, .. } | Deed::Common { food, .. } | Deed::Skimmed(food) => food,
        Deed::Beating | Deed::Attempt | Deed::Abduction | Deed::Adultery => BEATING_PRICE,
        Deed::Killing => BLOOD_PRICE,
        Deed::Marriage => wrongs::MARRIAGE_PRICE,
        // What is owed is seen to by whoever lent it (see `interest`), and nothing was taken from the gods or the ruler.
        Deed::Debt | Deed::Blasphemy | Deed::Treason => return 0.0,
        Deed::Land(piece) => {
            farm::pass_on(world, accused, offence.victim, piece);
            return 0.0;
        }
        Deed::Goods(a) if tech::has(&world.sim(accused).goods, a) => {
            world.holdings_mut(accused).goods[a as usize] -= 1;
            world.holdings_mut(offence.victim).goods[a as usize] += 1;
            return 0.0;
        }
        Deed::Goods(_) => ARTIFACT_PRICE,
        Deed::Animals { kind, n, .. } => herds::give_back(world, accused, offence.victim, kind, n),
    };
    let to_granary = matches!(offence.deed, Deed::Grain(_) | Deed::Crops { .. });
    let payer = crate::household::larder(world, accused);
    let payee = if to_granary { offence.victim } else { crate::household::larder(world, offence.victim) };
    let common = if let Deed::Common { cell, .. } = offence.deed { Some(cell).filter(|c| world.tribe.granaries.contains_key(c)) } else { None };
    let pay = |world: &mut World, paid: f32| {
        if let Some(g) = common.and_then(|c| world.tribe.granaries.get_mut(&c)) {
            g.food += paid;
        } else {
            let s = world.sim_mut(payee);
            *if to_granary { &mut s.grain } else { &mut s.store } += paid;
        }
        world.stats.restitution += paid;
    };
    if payer != payee || common.is_some() {
        let paid = owed.min(world.sim(payer).store);
        world.holdings_mut(payer).store -= paid;
        pay(world, paid);
        owed -= paid;
        if !world.cfg.household_stores && payer != accused {
            world.holdings_mut(accused).debt += paid;
        }
        return owed - repay_oneself(world, accused, owed, pay);
    } else if to_granary && accused != payee {
        // The network's store is the victim's own: it can't pay them back, so
        // the convict owes it what they can't pay themselves.
        owed -= repay_oneself(world, accused, owed, pay);
        if !world.cfg.household_stores {
            world.holdings_mut(accused).debt += owed;
        }
    } else if accused != payee && !world.cfg.household_stores {
        world.holdings_mut(accused).debt += owed;
    }
    0.0
}

/// Pay from someone's household's grain, then from their own reserves. Returns
/// how much they managed.
fn repay_oneself(world: &mut World, accused: SimId, owed: f32, pay: impl Fn(&mut World, f32)) -> f32 {
    let mut left = owed;
    if let Some(farmer) = farm::grain_keeper(world, accused) {
        let s = world.sim_mut(farmer);
        let paid = left.min(s.grain);
        s.grain -= paid;
        left -= paid;
        pay(world, paid);
    }
    let s = world.sim_mut(accused);
    let paid = left.min((-s.starvation).max(0.0));
    s.starvation += paid;
    pay(world, paid);
    owed - left + paid
}

/// Fighting strength of everyone in someone's network, and in the warband they lead.
pub fn following_strength(world: &World, id: SimId) -> f32 {
    let leader = camp::leader_of(world, id);
    let division = world.tribe.customs[culture::DIVISION];
    let members = world.tribe.members.iter().copied();
    // A captain's warband stands by them, whoever its people follow.
    let captain = warbands::led_by(world, id).is_some();
    let sworn = |m: SimId| captain && warbands::comrades(world, m, id) && !world.sim(m).sits_out;
    members
        .filter(|&m| world.sim(m).alive && world.sim(m).is_adult() && (camp::leader_of(world, m) == leader || sworn(m)))
        .map(|m| social::fighting_power(world, world.sim(m), division) * if captain { warbands::expected_bonus(world, world.sim(m)) } else { 1.0 })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Sex;
    use crate::world::Config;

    /// Six unrelated, content adults, each their own head, with an average
    /// person's middling traits.
    fn world() -> (World, Vec<SimId>) {
        world_of(6)
    }

    fn world_of(people: u32) -> (World, Vec<SimId>) {
        let cfg = Config { capacity: 300.0, starting_population: people, crime: true, spoilage: 0.0, ..Config::bare() };
        let mut w = World::new(cfg, 3);
        w.activate(0);
        // Men and women fight alike, so everyone is as strong as the next.
        w.tribe.customs[culture::DIVISION] = 0.0;
        let m = w.tribe.members.clone();
        for &id in &m {
            for t in Trait::ALL {
                w.sim_mut(id).traits.set(t, 50.0);
            }
        }
        (w, m)
    }

    #[test]
    fn a_thief_can_empty_the_common_store() {
        let (mut w, m) = world();
        w.cfg.household_stores = true;
        let cell = crate::granary::site(&w, m[1]);
        w.tribe.granaries.insert(cell, crate::granary::Granary { keeper: m[1], food: 2.0, by_need: true });
        let own = w.sim(m[1]).store;
        assert_eq!(take(&mut w, &Offence { deed: Deed::Common { food: 2.0, cell }, ..food_theft(m[0], m[1], 2.0) }), 2.0);
        assert_eq!((w.sim(m[1]).store, w.tribe.granaries[&cell].food), (own, 0.0));
    }

    fn food_theft(thief: SimId, victim: SimId, food: f32) -> Offence {
        Offence { culprit: thief, victim, deed: Deed::Food(food), noticed: 1.0, exposed: 0.0 }
    }

    /// Share of 2,000 months in which `m[0]` would steal, on average.
    fn chance(w: &mut World, m: &[SimId]) -> f32 {
        (0..2000).map(|_| temptation(w, m, m, m[0], &mut About::default()).map_or(0.0, |t| t.1)).sum::<f32>() / 2000.0
    }

    #[test]
    fn a_camp_that_sets_aside_enough_of_the_chiefs_word_leaves() {
        let (mut w, m) = world_of(12);
        (w.cfg.camps, w.cfg.challenges) = (true, true);
        let (near, far) = m.split_at(m.len() / 2);
        let (chief, head) = (near[0], far[0]);
        for &id in &m {
            let s = w.sim_mut(id);
            (s.partner, s.patron, s.age, s.camp) = (None, Some(chief), 300, 0);
        }
        w.sim_mut(chief).patron = None;
        w.tribe.chief = Some(chief);
        for &id in far {
            (w.sim_mut(id).camp, w.sim_mut(id).patron) = (1, Some(head));
        }
        w.sim_mut(head).patron = Some(chief);
        // A chief with no stomach for a fight, and a head with a long memory.
        w.sim_mut(chief).traits.set(crate::genes::Trait::Ambition, 0.0);
        w.sim_mut(head).traits.set(crate::genes::Trait::Loyalty, 0.0);
        w.sim_mut(head).grievance = 1.0;
        let small = |w: &mut World| {
            while !set_aside(w, chief, far[1], 0.2) {}
        };
        small(&mut w);
        break_away(&mut w);
        assert!(w.new_tribes.is_empty(), "one small matter is not enough");
        assert!(!set_aside(&mut w, chief, near[1], 1.0), "nobody defies the chief to their face");
        for _ in 0..9 {
            small(&mut w);
        }
        break_away(&mut w);
        assert_eq!(w.stats.camps_left, 1);
        let gone = &w.new_tribes[0].members;
        assert!(far.iter().all(|id| gone.contains(id)) && !gone.contains(&chief));
    }

    #[test]
    fn others_in_a_defiant_camp_make_up_their_own_minds() {
        for own_minds in [false, true] {
            let (mut w, m) = world_of(16);
            (w.cfg.camps, w.cfg.challenges, w.cfg.own_minds) = (true, true, own_minds);
            let (near, far) = m.split_at(m.len() / 2);
            let (chief, head, fond, sore) = (near[0], far[0], far[1], far[2]);
            for &id in &m {
                let camp = far.contains(&id) as usize;
                let s = w.sim_mut(id);
                (s.partner, s.mother, s.father, s.age, s.camp, s.grievance) = (None, None, None, 300, camp, 0.0);
                s.patron = Some(if camp == 1 { head } else { chief });
                s.grudges.clear();
            }
            for id in [chief, head, fond, sore] {
                w.sim_mut(id).patron = None;
            }
            w.tribe.chief = Some(chief);
            let grudge = |against| crate::violence::Grudge { against, weight: 2.0, cause: Cause::Judged, feud: None };
            w.sim_mut(fond).grudges.push(grudge(head));
            w.sim_mut(sore).grudges.push(grudge(chief));
            w.tribe.breakaway.push(head);
            break_away(&mut w);
            let gone = &w.new_tribes[0].members;
            assert!(gone.contains(&head) && gone.contains(&sore) && gone.contains(&far[3]));
            assert_eq!(gone.contains(&fond), !own_minds, "whoever would rather have the chief stays");
        }
    }

    #[test]
    fn hunger_drives_theft_and_loyalty_and_fear_hold_it_back() {
        let (mut w, m) = world();
        w.sim_mut(m[1]).store = 10.0;
        w.tribe.customs[culture::HARSHNESS] = 0.0;
        assert_eq!(chance(&mut w, &m), 0.0, "the fed don't steal food");
        w.sim_mut(m[0]).starvation = 1.0;
        let free = chance(&mut w, &m);
        assert!(free > 0.0);
        w.tribe.customs[culture::HARSHNESS] = 1.0;
        let afraid = chance(&mut w, &m);
        assert!(afraid < free);
        w.sim_mut(m[0]).starvation = 2.0;
        assert!(chance(&mut w, &m) > afraid);
        // A loyal client doesn't rob their patron, unless aggrieved.
        w.sim_mut(m[0]).patron = Some(m[1]);
        w.sim_mut(m[0]).traits.set(Trait::Loyalty, 100.0);
        assert_eq!(chance(&mut w, &m), 0.0);
        w.sim_mut(m[0]).grievance = 1.0;
        assert!(chance(&mut w, &m) > 0.0);
    }

    #[test]
    fn only_the_greedy_or_desperate_steal() {
        let (mut w, m) = world();
        w.sim_mut(m[1]).store = 10.0;
        w.sim_mut(m[1]).goods = [1; Artifact::COUNT];
        w.sim_mut(m[0]).knows = !0;
        let nature = |w: &mut World, ambition, generosity| {
            w.sim_mut(m[0]).traits.set(Trait::Ambition, ambition);
            w.sim_mut(m[0]).traits.set(Trait::Generosity, generosity);
            greed(w.sim(m[0]))
        };
        assert_eq!(nature(&mut w, 50.0, 50.0), 0.0);
        assert_eq!(chance(&mut w, &m), 0.0, "someone ordinary and well fed");
        w.sim_mut(m[0]).starvation = ENDURED;
        assert_eq!(chance(&mut w, &m), 0.0, "or only a little hungry");
        w.sim_mut(m[0]).starvation = 0.0;
        assert!(nature(&mut w, 70.0, 30.0) > 0.1);
        assert!(chance(&mut w, &m) > 0.0, "the greedy want what others have");
        assert!(nature(&mut w, 100.0, 0.0) <= GREED);
    }

    #[test]
    fn stolen_food_feeds_the_thief_then_their_children() {
        let (mut w, m) = world();
        let genome = w.sim(m[0]).genome.clone();
        let child = w.add_sim(genome, Some(m[0]), None, 60);
        w.tribe.members.push(child);
        w.sim_mut(m[0]).children.push(child);
        w.sim_mut(m[0]).starvation = 0.5;
        w.sim_mut(child).starvation = 1.0;
        w.sim_mut(m[1]).store = 5.0;
        let mut members = w.tribe.members.clone();
        members.sort_unstable();
        assert!((hunger(&w, &members, m[0]) - 1.0).abs() < 1e-6, "half the child's hunger, by parental investment");
        steal(&mut w, &members, &food_theft(m[0], m[1], 1.0));
        assert!((w.sim(m[1]).store - 4.0).abs() < 1e-6);
        assert!(w.sim(m[0]).starvation.abs() < 1e-6);
        assert!((w.sim(child).starvation - 0.5).abs() < 1e-6);
    }

    #[test]
    fn the_nearest_shared_boss_judges() {
        let (mut w, m) = world();
        assert_eq!(judge(&w, m[2], m[3]), None, "nobody above them");
        w.sim_mut(m[2]).patron = Some(m[1]);
        w.sim_mut(m[3]).patron = Some(m[1]);
        assert_eq!(judge(&w, m[2], m[3]), Some(m[1]));
        assert_eq!(judge(&w, m[2], m[1]), Some(m[1]), "a robbed patron judges their client");
        assert_eq!(judge(&w, m[1], m[2]), None, "a patron who robs a client answers to no one");
        w.tribe.chief = Some(m[0]);
        assert_eq!(judge(&w, m[1], m[2]), Some(m[0]), "until there is a chief");
        assert_eq!(judge(&w, m[2], m[4]), Some(m[0]));
        assert_eq!(judge(&w, m[0], m[4]), None, "who answers to no one");
    }

    #[test]
    fn a_judge_favours_kin() {
        let (mut w, m) = world();
        let fair = conviction_chance(w.sim(m[0]), w.sim(m[1]), w.sim(m[2]), TESTIMONY, 1.0);
        assert!((fair - TESTIMONY).abs() < 1e-6);
        w.sim_mut(m[1]).mother = Some(m[0]);
        assert!(conviction_chance(w.sim(m[0]), w.sim(m[1]), w.sim(m[2]), TESTIMONY, 1.0) < fair);
        assert!(conviction_chance(w.sim(m[0]), w.sim(m[2]), w.sim(m[1]), TESTIMONY, 1.0) > fair);
    }

    #[test]
    fn harshness_decides_the_sentence() {
        for (harshness, beaten, dead) in [(0.0, false, false), (0.6 - 0.05, true, false), (1.2, false, true)] {
            let (mut w, m) = world();
            w.tribe.chief = Some(m[0]);
            w.tribe.customs[culture::HARSHNESS] = harshness;
            w.sim_mut(m[1]).starvation = -1.0;
            let mut seen = (false, false);
            for _ in 0..40 {
                let s = w.sim_mut(m[1]);
                (s.infamy, s.beaten_until) = (0.0, 0);
                punish(&mut w, &food_theft(m[1], m[2], 0.5), m[0], m[1]);
                seen.0 |= w.sim(m[1]).beaten_until > 0;
                seen.1 |= !w.sim(m[1]).alive;
                if seen.1 {
                    break;
                }
            }
            assert_eq!(seen.1 && !seen.0, dead, "harshness {harshness}");
            assert_eq!(seen.0, beaten, "harshness {harshness}");
            assert!(w.sim(m[2]).store > 0.0, "the victim is paid back from the thief's reserves");
        }
    }

    #[test]
    fn harsh_written_law_reserves_execution_for_grave_crimes() {
        for (deed, executions) in [
            (Deed::Food(0.5), 0),
            (Deed::Goods(Artifact::Clothing), 0),
            (Deed::Beating, 0),
            (Deed::Adultery, 0),
            (Deed::Grain(GRAVE_THEFT), 1),
            (Deed::Killing, 1),
            (Deed::Attempt, 1),
        ] {
            let (mut w, m) = world();
            w.cfg.proportional_punishment = true;
            w.tribe.chief = Some(m[0]);
            w.tribe.customs[culture::HARSHNESS] = 0.93;
            w.tribe.arts.law = Some(civic::Law { since: 0, by: m[0], harsh: 0.93 });
            w.sim_mut(m[1]).infamy = 0.9;
            sentence(&mut w, m[1], m[2], deed, m[0]);
            assert_eq!(w.stats.executions, executions, "{}", deed.name());
            assert_eq!(w.stats.exiled, 1 - executions, "{}", deed.name());
        }
    }

    #[test]
    fn the_innocent_are_sometimes_accused_and_resent_it() {
        let (mut w, m) = world();
        w.tribe.chief = Some(m[0]);
        w.tribe.customs[culture::HARSHNESS] = 0.0;
        w.tribe.cohesion = 0.0;
        // The hungry thief has a hungrier neighbour.
        w.sim_mut(m[2]).starvation = 2.0;
        for _ in 0..200 {
            aftermath(&mut w, &m, &food_theft(m[1], m[3], 1.0));
        }
        let s = &w.stats;
        assert!(s.wrongful_convictions > 0 && s.convictions > s.wrongful_convictions);
        assert!(w.sim(m[2]).convictions > 0 && w.sim(m[2]).infamy > 0.0);
        assert!(w.sim(m[2]).grievance > 0.0);
        assert_eq!(w.sim(m[1]).grievance, 0.0, "the guilty have nothing to resent");
    }

    #[test]
    fn without_a_judge_the_stronger_side_takes_it_back() {
        let (mut w, m) = world();
        w.sim_mut(m[1]).store = 3.0;
        accuse(&mut w, &food_theft(m[1], m[2], 1.0), m[1], TESTIMONY);
        let evenly_matched = w.stats.taken_back;
        assert_eq!(evenly_matched, 0);
        assert!(w.sim(m[2]).grievance > 0.0);
        w.sim_mut(m[3]).patron = Some(m[2]);
        accuse(&mut w, &food_theft(m[1], m[2], 1.0), m[1], TESTIMONY);
        assert_eq!(w.stats.taken_back, 1);
        assert!((w.sim(m[1]).store - 2.0).abs() < 1e-6);
        assert!((w.sim(m[2]).store - 1.0).abs() < 1e-6);
    }

    #[test]
    fn hungry_thieves_take_grain_from_the_farmer_who_grew_it() {
        let (mut w, m) = world();
        // m1 farms under m2, whose store holds less.
        w.sim_mut(m[1]).patron = Some(m[2]);
        w.sim_mut(m[1]).grain = 10.0;
        w.sim_mut(m[2]).store = 0.5;
        w.sim_mut(m[0]).starvation = 3.0;
        let mut members = m.clone();
        members.sort_unstable();
        let offence = (0..50).find_map(|_| temptation(&mut w, &[m[1], m[2]], &members, m[0], &mut About::default())).expect("tempted").0;
        assert!(matches!(offence.deed, Deed::Grain(food) if food == CARRY), "the fuller granary, as much as they can carry");
        assert_eq!(offence.victim, m[1], "the farmer loses it, not their patron");
        steal(&mut w, &members, &offence);
        assert!((w.sim(m[1]).grain - (10.0 - CARRY)).abs() < 1e-5);
        assert_eq!((w.sim(m[2]).store, w.stats.grain_thefts), (0.5, 1));
        assert_eq!(judge(&w, m[0], m[1]), None);
        w.sim_mut(m[0]).patron = Some(m[2]);
        assert_eq!(judge(&w, m[0], m[1]), Some(m[2]), "their shared patron judges");
        // A household doesn't rob itself.
        w.sim_mut(m[1]).sex = Sex::Male;
        w.sim_mut(m[3]).sex = Sex::Female;
        crate::marriage::marry(&mut w, m[1], m[3]);
        w.sim_mut(m[2]).store = 0.0;
        w.sim_mut(m[3]).starvation = 3.0;
        assert!((0..50).all(|_| temptation(&mut w, &[m[1], m[2]], &members, m[3], &mut About::default()).is_none()));
    }

    #[test]
    fn a_ripening_crop_can_be_robbed_and_is_paid_back() {
        let (mut w, m) = world();
        let cell = w.tribe.cells[0];
        let field = |sown| farm::Field { cell, plots: 4, sown: Some(sown), growth: 0.8, seed: 1.0, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() };
        w.sim_mut(m[0]).starvation = 3.0;
        let mut members = m.clone();
        members.sort_unstable();
        w.sim_mut(m[1]).fields = vec![field(2)];
        assert!(temptation(&mut w, &[m[1]], &members, m[0], &mut About::default()).is_none(), "nothing to eat in a young field");
        w.sim_mut(m[1]).fields = vec![field(7)];
        let standing = farm::ripe_field(&w, m[1]).expect("ripe").2;
        let (offence, _) = temptation(&mut w, &[m[1]], &members, m[0], &mut About::default()).expect("tempted");
        assert!(matches!(offence.deed, Deed::Crops { food, .. } if food == CARRY));
        steal(&mut w, &members, &offence);
        let left = farm::ripe_field(&w, m[1]).expect("some left").2;
        assert!((standing - left - CARRY).abs() < 1e-3, "the harvest is that much smaller");
        assert_eq!((w.stats.crop_thefts, w.sim(m[0]).starvation), (1, 1.0));
        w.sim_mut(m[0]).grain = 5.0;
        repay(&mut w, m[0], &offence);
        assert_eq!((w.sim(m[1]).grain, w.sim(m[0]).grain), (CARRY, 5.0 - CARRY), "the household gets it back");
    }

    #[test]
    fn the_hungry_steal_animals_to_eat_and_herders_to_keep() {
        let (mut w, m) = world();
        w.cfg.husbandry = true;
        w.sim_mut(m[1]).herd = [40.0, 0.0, 0.0];
        w.sim_mut(m[0]).starvation = 1.2;
        let mut members = m.clone();
        members.sort_unstable();
        let (offence, _) = temptation(&mut w, &[m[1]], &members, m[0], &mut About::default()).expect("tempted");
        assert!(matches!(offence.deed, Deed::Animals { kind: 0, n: 3.0, eat: true }), "{:?}", offence.deed);
        steal(&mut w, &members, &offence);
        assert_eq!((w.sim(m[1]).herd[0], w.sim(m[0]).starvation), (37.0, 0.0));
        assert!((w.sim(m[0]).store - 0.3).abs() < 1e-5, "the rest is kept");
        // One who eats well steals only out of greed, to have a herd, and knowing how to keep it.
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 70.0);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 30.0);
        w.sim_mut(m[0]).brought = 0.5;
        assert!(temptation(&mut w, &[m[1]], &members, m[0], &mut About::default()).is_none());
        w.sim_mut(m[0]).knows |= tech::with(&[tech::Tech::Husbandry]);
        w.sim_mut(m[0]).labour = 1.0;
        let (offence, _) = temptation(&mut w, &[m[1]], &members, m[0], &mut About::default()).expect("tempted");
        assert!(matches!(offence.deed, Deed::Animals { eat: false, .. }));
        steal(&mut w, &members, &offence);
        assert_eq!((w.sim(m[1]).herd[0], w.sim(m[0]).herd[0]), (33.0, 4.0));
        // Whoever is found out gives them back; one they've lost, they pay for.
        w.sim_mut(m[0]).herd[0] = 3.0;
        repay(&mut w, m[0], &offence);
        assert_eq!((w.sim(m[1]).herd[0], w.sim(m[0]).herd[0]), (36.0, 0.0));
        assert!((w.stats.restitution - 0.3).abs() < 1e-5, "all the food they had: {}", w.stats.restitution);
        // Someone who can do nothing about it bears a grudge.
        w.sim_mut(m[0]).traits.set(Trait::Strength, 100.0);
        w.sim_mut(m[1]).traits.set(Trait::Strength, 1.0);
        assert_eq!(accuse(&mut w, &offence, m[0], TESTIMONY), Verdict::NoJudge);
        assert!(w.sim(m[1]).grudges.iter().any(|g| g.against == m[0] && g.cause == Cause::Rustled));
    }

    #[test]
    fn a_field_by_its_owners_camp_is_harder_to_rob() {
        let (mut w, m) = world();
        w.cfg.camps = true;
        w.tribe.customs[culture::HARSHNESS] = 0.5;
        let field = farm::Field { cell: 0, plots: 4, sown: Some(7), growth: 0.8, seed: 1.0, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() };
        w.sim_mut(m[0]).starvation = 3.0;
        w.sim_mut(m[0]).camp = 0;
        w.sim_mut(m[1]).fields = vec![field];
        let members = m.clone();
        let mut chance = |camp| {
            w.sim_mut(m[1]).camp = camp;
            temptation(&mut w, &[m[1]], &members, m[0], &mut About::default()).expect("tempted")
        };
        let (near, far) = (chance(0), chance(2));
        assert!(near.0.exposed > far.0.exposed && near.1 < far.1);
    }

    #[test]
    fn stolen_grain_is_paid_back_into_the_granary() {
        let offence = |m: &[SimId]| Offence { culprit: m[1], victim: m[2], deed: Deed::Grain(2.0), noticed: 1.0, exposed: 0.0 };
        // Thief and farmer share a patron, whose store pays; the thief owes it.
        let (mut w, m) = world();
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[0]);
        w.sim_mut(m[0]).store = 5.0;
        repay(&mut w, m[1], &offence(&m));
        assert_eq!((w.sim(m[2]).grain, w.sim(m[0]).store, w.sim(m[1]).debt), (2.0, 3.0, 2.0));
        // The farmer is the thief's patron: their own store can't repay them.
        let (mut w, m) = world();
        w.sim_mut(m[1]).patron = Some(m[2]);
        w.sim_mut(m[2]).store = 5.0;
        w.sim_mut(m[1]).grain = 0.5;
        w.sim_mut(m[1]).starvation = -0.5;
        repay(&mut w, m[1], &offence(&m));
        assert_eq!((w.sim(m[2]).grain, w.sim(m[2]).store, w.sim(m[1]).debt), (1.0, 5.0, 1.0));
        assert_eq!((w.sim(m[1]).grain, w.sim(m[1]).starvation), (0.0, 0.0));
        // A head pays another network's farmer from their store, then their grain.
        let (mut w, m) = world();
        w.sim_mut(m[1]).store = 1.5;
        w.sim_mut(m[1]).grain = 5.0;
        repay(&mut w, m[1], &offence(&m));
        assert_eq!((w.sim(m[2]).grain, w.sim(m[1]).store, w.sim(m[1]).grain), (2.0, 0.0, 4.5));
    }

    #[test]
    fn being_thrown_out_of_a_network_costs_no_fields_or_grain() {
        let (mut w, m) = world();
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[0]);
        w.tribe.customs[culture::HARSHNESS] = 0.77;
        let cell = w.tribe.cells[0];
        w.sim_mut(m[1]).fields = vec![farm::Field { cell, plots: 2, sown: None, growth: 0.0, seed: 1.0, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() }];
        w.sim_mut(m[1]).grain = 3.0;
        while w.stats.cast_out == 0 {
            w.sim_mut(m[1]).infamy = 0.0;
            punish(&mut w, &food_theft(m[1], m[2], 0.0), m[0], m[1]);
        }
        let s = w.sim(m[1]);
        assert_eq!((s.patron, s.fields.len(), s.grain), (None, 1, 3.0));
    }

    #[test]
    fn a_granary_kept_by_a_wife_is_robbed_and_paid_back() {
        let (mut w, m) = world();
        w.cfg.household_stores = true;
        let (thief, husband, wife) = (m[0], m[1], m[2]);
        (w.sim_mut(husband).sex, w.sim_mut(wife).sex) = (Sex::Male, Sex::Female);
        crate::marriage::marry(&mut w, husband, wife);
        for &id in &m {
            (w.sim_mut(id).store, w.sim_mut(id).grain) = (0.0, 0.0);
        }
        let cell = crate::granary::site(&w, wife);
        w.tribe.granaries.insert(cell, crate::granary::Granary { keeper: wife, food: 9.0, by_need: true });
        w.sim_mut(thief).starvation = 3.0;
        let mut members = m.clone();
        members.sort_unstable();
        let (offence, _) = temptation(&mut w, &[husband], &members, thief, &mut About::default()).expect("tempted");
        assert!(matches!(offence.deed, Deed::Common { food, .. } if food == CARRY) && offence.victim == wife, "{offence:?}");
        steal(&mut w, &members, &offence);
        assert_eq!((w.tribe.granaries[&cell].food, w.sim(thief).starvation), (9.0 - CARRY, 3.0 - CARRY));
        w.sim_mut(thief).store = 5.0;
        assert_eq!(repay(&mut w, thief, &offence), 0.0);
        assert_eq!((w.tribe.granaries[&cell].food, w.sim(thief).store), (9.0, 5.0 - CARRY));
        assert_eq!((w.sim(husband).store, w.sim(wife).store), (0.0, 0.0), "none of it is the keeper's");
        // Nor do the keeper's own family rob it.
        w.sim_mut(husband).starvation = 3.0;
        assert!(temptation(&mut w, &[wife], &members, husband, &mut About::default()).is_none());
    }

    #[test]
    fn nobody_owes_a_leader_for_what_they_took_at_their_own_hearth() {
        for (stores, owed) in [(false, 2.0), (true, 0.0)] {
            let (mut w, m) = world();
            w.cfg.household_stores = stores;
            let (husband, wife) = (m[1], m[2]);
            (w.sim_mut(husband).sex, w.sim_mut(wife).sex) = (Sex::Male, Sex::Female);
            crate::marriage::marry(&mut w, husband, wife);
            w.sim_mut(wife).patron = Some(husband);
            w.sim_mut(husband).store = 5.0;
            repay(&mut w, wife, &food_theft(wife, husband, 2.0));
            assert_eq!((w.sim(wife).debt, w.sim(husband).store), (owed, 5.0));
        }
    }
}
