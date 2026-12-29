//! Relations between tribes of hunter-gatherers: expanding into open land and
//! shifting range, raids for food and captives, rare wars of conquest,
//! marriages across tribal lines, and households fleeing hunger to a neighbour.
//!
//! Each pair of tribes has a relation from -1 (hostile) to +1 (friendly).
//! Raids sour it; marriages warm it; it drifts back towards neutral.

use crate::kept::Fighter;
use crate::publicworks;
use crate::reputation;
use crate::statecraft;
use crate::companies;
use crate::piracy;
use crate::sieges;
use crate::hosts;
use crate::arms;
use crate::letters;
use crate::ships::{self, Hull};
use crate::nomads;
use crate::pantheon;
use crate::homes;
use crate::pits;
use crate::bondage;
use crate::maths::Maths;
use crate::camp;
use crate::granary;
use crate::guilds;
use crate::genes::Trait;
use crate::herds::Mount;
use crate::land::{NO_OWNER, Outfit, Terrain};
use crate::ancestors;
use crate::belief;
use crate::culture::{self, Customs};
use crate::{bandits, bosses, crews, outcasts, specialists, tribute, turf, warbands, writing};
use crate::{exchange, farm, herds, life, marriage, mining, missions, physique, politics};
use crate::mercenaries;
use crate::nobility;
use crate::sim::{DeathCause, Sim, SimId, ages};
use crate::social::{self, Factions};
use crate::tech::{self, Artifact};
use crate::tongue;
use crate::urban;
use crate::world::{Aim, Battle, Branch, ChronicleKind, Ending, Tribe, World, people, person};
use crate::worth;
use rand::Rng;
use rand::seq::SliceRandom;
use std::borrow::Cow;
use std::collections::{BTreeSet, HashSet};

/// Monthly chance a crowded tribe claims an open parcel next to it.
const EXPAND_RATE: f64 = 0.2;
/// Population per unit of capacity above which a tribe wants more land.
const CROWDED: f32 = 0.8;
/// How much sooner the most restrained tribe feels crowded.
const SPARE_LAND: f32 = 0.5;
/// Monthly chance that a maximally ambitious, motivated leader with 2:1 odds raids.
const RAID_RATE: f64 = 0.02;
/// Added raid drive when every man in the tribe is without a wife.
const BACHELOR_DRIVE: f32 = 0.5;
/// Monthly chance a chief with overwhelming odds against an enemy goes to war.
const CONQUEST_RATE: f64 = 0.01;
/// Monthly chance scale of a fight over a border parcel.
const LAND_RATE: f64 = 0.03;
/// A neighbour's parcel must beat the attacker's average by this much to be worth
/// fighting for while there is still open land to take.
const LAND_GAIN: f32 = 0.2;
/// Odds an aggressor needs before considering conquest.
const CONQUEST_ODDS: f32 = 2.0;
/// The same for a chief who leads a warband, who needs less of a reason: worse
/// odds, less ambition, and no more than cool relations.
const WARLORD_ODDS: f32 = 1.5;
const WARLORD_AMBITION: f32 = 45.0;
const WARLORD_RELATION: f32 = 0.1;
const WARLORD_RATE: f32 = 0.002;
/// Drive a warband at full cohesion adds to a chief's own.
const WARBAND_DRIVE: f64 = 0.25;
/// Share of the food in the nearest camp that a warband takes along from a
/// victory in the field, and the most each fighter carries. The camp must be
/// within `camp::FIELD_REACH`.
const FIELD_SHARE: f32 = 0.2;
const FIELD_CARRY: f32 = 1.0;
/// Defenders fighting on home ground count for this much more.
const HOME_ADVANTAGE: f32 = 1.25;
/// Extra defending combat power at a fully palisaded camp: +30%.
const FORT_DEFENCE: f32 = 0.3;
/// Claim to a parcel from which it counts as ancestral ground, for the record.
const ROOTED: f32 = 0.25;
/// Chance each beaten fighter dies: at least this, more the fiercer the winners
/// (who hunt them down; cubed, so only the fiercest do) and the fiercer they are
/// themselves (they won't break off).
const LOSER_CASUALTIES: f32 = 0.04;
const PURSUIT_CASUALTIES: f32 = 0.36;
const STAND_CASUALTIES: f32 = 0.08;
/// Chance each fighter on the winning side dies, and the most fierce fighting adds.
const WINNER_CASUALTIES: f32 = 0.02;
const FIERCE_CASUALTIES: f32 = 0.04;
/// Ferocity above which raiders turn on the whole camp, the chance that each
/// person there is caught at ferocity 1, and the most each raider can kill.
const MASSACRE_FEROCITY: f32 = 0.5;
const MASSACRE_CATCH: f32 = 0.6;
const KILLS_PER_RAIDER: usize = 2;
/// Share of the victims' stores a successful raid carries off, and the most each raider can carry.
const LOOT_SHARE: f32 = 0.5;
const LOOT_PER_RAIDER: f32 = 3.0;
/// Chance each tool or garment is stripped from a beaten tribe: about a third of what they hold.
const LOOT_CHANCE: f64 = 0.3;
/// Raiders per captive taken, and the most captives per raid.
const RAIDERS_PER_CAPTIVE: usize = 4;
const MAX_CAPTIVES: usize = 3;
/// Captives are taken young (under 25) and bound to their captor for 10 years.
pub(crate) const CAPTIVE_MAX_AGE: u32 = 300;
/// Captives are at least old enough to forage: raiders don't carry off infants.
const CAPTIVE_MIN_AGE: u32 = ages::FORAGING;
/// Chance each captive taken is a girl or young woman, if there is one to take.
const FEMALE_CAPTIVES: f64 = 0.8;
const BOND_MONTHS: u32 = 120;
/// Food paid per month of bondage left: a fresh captive costs up to 6 food.
const RANSOM_PER_MONTH: f32 = 0.05;
/// Share of a slave's ransom that they owe their own network for it.
const RANSOM_OWED: f32 = 0.3;
/// Monthly chance an affordable ransom is offered, weighted by kinship or loyalty.
const RANSOM_OFFER: f64 = 0.15;
/// Relation gained when a captive is bought back from another tribe.
const RANSOM_WARMTH: f32 = 0.01;
/// Relation damage from a raid or war, and the warmth a marriage brings.
const RAID_HOSTILITY: f32 = 0.5;
const MARRIAGE_WARMTH: f32 = 0.1;
/// Monthly drift of relations back towards neutral.
const RELATION_DECAY: f32 = 0.99;
/// Monthly chance that two neighbouring tribes on speaking terms arrange a match.
const EXOGAMY_RATE: f64 = 0.2;
/// Relation below which tribes won't marry across.
const EXOGAMY_MIN_RELATION: f32 = -0.3;
/// Food debt above which a household considers leaving, and the monthly chance it does.
const EMIGRATION_HUNGER: f32 = 1.0;
const EMIGRATION_RATE: f64 = 0.05;
/// Adults a band needs to get by on its own: about 20 people.
const VIABLE: usize = 8;
/// People that a tribe had at its height for its end to be news to everybody.
const GREAT: usize = 200;
/// Adults a band of outcasts needs to take land and hold it: about 30 people.
pub const WHOLE_BAND: usize = 12;
/// Monthly chance a band asks to join a neighbour, when hardly anyone is left.
const JOIN_RATE: f64 = 0.1;
/// A refuge must be at most this crowded relative to home.
const REFUGE_DENSITY: f32 = 0.8;
/// Newcomers stay at least this long before moving on.
pub(crate) const SETTLE_MONTHS: u32 = 60;
/// How far a kin-centred tribe bends its war customs towards (or against) an
/// enemy, and the relatedness at which it feels no bend.
const KIN_SWAY: f32 = 0.8;
const KIN_NEUTRAL: f32 = 0.3;
/// Relatedness above which an attack counts as one on close kin.
const CLOSE_KIN_RELATEDNESS: f32 = 0.5;

/// The lineage branch for a tribe id, if it is recorded.
fn branch(world: &World, id: u32) -> Option<&Branch> {
    world.lineage.binary_search_by_key(&id, |b| b.id).ok().map(|i| &world.lineage[i])
}

/// Relatedness of the tribes at two places in `world.tribes`.
fn relatedness(world: &World, a: usize, b: usize) -> f32 {
    relatedness_of(world, &world.tribes[a], &world.tribes[b])
}

/// Relatedness of two tribes by id, also while one of them is the active
/// tribe and so not in its place. Tribes that are gone are strangers.
pub(crate) fn relatedness_by_id(world: &World, a: u32, b: u32) -> f32 {
    let find = |id: u32| world.tribes.iter().chain([&*world.tribe]).find(|t| t.id == id);
    find(a).zip(find(b)).map_or(0.0, |(a, b)| relatedness_of(world, a, b))
}

/// Relatedness of two tribes, 0 (strangers) to 1: mostly how recently their
/// lines split, and partly how much founding ancestry they share.
fn relatedness_of(world: &World, a: &Tribe, b: &Tribe) -> f32 {
    world.kept.related(world, (a.id, b.id), || work_out_relatedness(world, a, b))
}

fn work_out_relatedness(world: &World, a: &Tribe, b: &Tribe) -> f32 {
    let (id_a, id_b) = (a.id, b.id);
    let shared: f32 = a.mean_ancestry.iter().zip(b.mean_ancestry).map(|(&x, y)| x.min(y)).sum();
    let descent = if branch(world, id_a).is_none() || branch(world, id_b).is_none() {
        0.0
    } else {
        let path = |mut cur: u32| {
            let mut path = vec![cur];
            while let Some(parent) = branch(world, cur).and_then(|b| b.parent) {
                path.push(parent);
                cur = parent;
            }
            path
        };
        let (pa, pb) = (path(id_a), path(id_b));
        let mut separated = None;
        let mut common = false;
        for (i, &node) in pa.iter().enumerate() {
            if let Some(j) = pb.iter().position(|&x| x == node) {
                common = true;
                let child_a = (i > 0).then(|| pa[i - 1]);
                let child_b = (j > 0).then(|| pb[j - 1]);
                separated = [child_a, child_b]
                    .into_iter()
                    .flatten()
                    .filter_map(|c| branch(world, c).map(|b| b.founded))
                    .min();
                break;
            }
        }
        if !common {
            0.0
        } else {
            let years_apart = separated.map_or(0.0, |m| world.month.saturating_sub(m) as f32 / 12.0);
            (-years_apart / 50.0).e_to()
        }
    };
    (0.7 * descent + 0.3 * shared).clamp(0.0, 1.0)
}

/// What is left of a tribe's will to attack another: a wholly kin-centred
/// tribe won't attack its closest relatives. Strangers get no such protection.
fn will_to_attack(kin_preference: f32, relatedness: f32) -> f64 {
    (1.0 - kin_preference * relatedness).clamp(0.0, 1.0) as f64
}

/// How readily tribe `a` goes to war with `b`, for kinship, tribute, faith and the way it is ruled. What it has sworn
/// and what its citizens think of it are left out.
pub(crate) fn leanings(world: &World, a: usize, b: usize) -> f64 {
    let (x, y) = (world.tribes[a].id, world.tribes[b].id);
    will_to_attack(world.tribes[a].mean_kin_preference, relatedness(world, a, b)) * tribute::peace(world, x, y) * belief::war_drive(world, a, b) * statecraft::war(world, a, b)
}

/// Tribe `a`'s customs as applied to tribe `b`: a kin-centred tribe is
/// fiercer and less merciful towards strangers, and gentler towards kin, than
/// its stored customs say. The stored customs are left alone.
pub(crate) fn war_customs(world: &World, a: usize, b: usize) -> Customs {
    let mut customs = world.tribes[a].customs;
    let shift = KIN_SWAY * world.tribes[a].mean_kin_preference * (KIN_NEUTRAL - relatedness(world, a, b));
    customs[culture::FEROCITY] = (customs[culture::FEROCITY] + shift).clamp(0.0, 1.0);
    for k in [culture::SPARE_MEN, culture::SPARE_WOMEN, culture::SPARE_CHILDREN] {
        customs[k] = (customs[k] - shift).clamp(0.0, 1.0);
    }
    customs
}

pub fn intertribal_stage(world: &mut World) {
    crate::realms::seats(world);
    expand_and_shift(world);
    let mut order: Vec<usize> = (0..world.tribes.len()).collect();
    order.shuffle(&mut world.rng);
    for a in order {
        if !world.tribes[a].members.is_empty() {
            war_stage(world, a);
        }
    }
    warbands::raid_stage(world);
    warlord_stage(world);
    crate::submission::month(world);
    crate::adventurers::month(world);
    sieges::month(world);
    companies::month(world);
    tribute::month(world);
    statecraft::month(world);
    reputation::month(world);
    ransoms(world);
    bondage::abroad(world);
    intermarriage(world);
    exile(world);
    specialists::seek_service(world);
    emigration(world);
    join_neighbours(world);
    outcasts::month(world);
    crews::month(world);
    bosses::month(world);
    turf::month(world);
    belief::spread_abroad(world);
    belief::mediate(world);
    for r in world.relations.values_mut() {
        *r *= RELATION_DECAY;
    }
    letters::hold_warm(world);
}

fn born_count(world: &World, t: usize) -> usize {
    world.tribes[t].members.iter().filter(|&&id| world.sim(id).alive && world.sim(id).is_born()).count()
}

/// People per unit of capacity from which a tribe wants more land.
pub(crate) fn crowded_at(tribe: &crate::world::Tribe) -> f32 {
    CROWDED * (1.0 - SPARE_LAND * tribe.customs[culture::RESTRAINT])
}

/// Share of a tribe's living adults in a household with fields.
fn farming_share(world: &World, t: usize) -> f32 {
    let adults: Vec<SimId> = world.tribes[t].members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
    if adults.is_empty() {
        return 0.0;
    }
    let farmers = adults.iter().filter(|&&id| {
        let s = world.sim(id);
        !s.fields.is_empty() || s.partner.is_some_and(|p| !world.sim(p).fields.is_empty())
    }).count();
    farmers as f32 / adults.len() as f32
}

/// Record a battle between two tribes that differ markedly in farming (>= 20%),
/// including each side's average per-fighter combat power.
fn record_farm_battle(world: &mut World, a: usize, b: usize, att_power: f32, def_power: f32, a_won: bool) {
    let (af, bf) = (farming_share(world, a), farming_share(world, b));
    if (af - bf).abs() < 0.2 {
        return;
    }
    let (more_won, mp, lp) = if af > bf {
        (a_won, att_power, def_power)
    } else {
        (!a_won, def_power, att_power)
    };
    world.stats.farm_battles[usize::from(!more_won)] += 1;
    world.stats.farm_power[0] += mp as f64;
    world.stats.farm_power[1] += lp as f64;
}

/// A tribe losing land to another, for the record.
pub(crate) fn record_loss(world: &mut World, winner: usize, loser: usize) {
    let restraint = |t: usize| world.tribes[t].customs[culture::RESTRAINT];
    if restraint(loser) > restraint(winner) {
        world.stats.from_restrained += 1;
    } else if restraint(loser) < restraint(winner) {
        world.stats.from_unrestrained += 1;
    }
    let (wf, lf) = (farming_share(world, winner), farming_share(world, loser));
    if wf > lf {
        world.stats.farm_war[0] += 1;
    } else if wf < lf {
        world.stats.farm_war[1] += 1;
    }
    crate::legitimacy::lost(world, winner, loser);
}

/// Someone who claims a parcel that nobody could have walked to has crossed the sea.
fn note_claim(world: &mut World, t: usize, cell: usize) {
    ships::note_landing(world, t, cell);
    world.stats.terrain.sea_crossings += !world.land.joined(&world.tribes[t].cells, &[cell]) as u32;
}

/// Crowded tribes claim open land next to them. Once a year, a band may also
/// abandon its poorest parcel, if nobody farms it, for better open land beside its range.
pub(crate) fn expand_and_shift(world: &mut World) {
    for t in 0..world.tribes.len() {
        if world.tribes[t].outcast.is_some() {
            continue;
        }
        let territory = world.land.capacity_of(&world.tribes[t].cells);
        let crowded = born_count(world, t) as f32 > crowded_at(&world.tribes[t]) * territory;
        let outfit = tech::outfit(world, &world.tribes[t]);
        let mut frontier = world.land.open_frontier(&world.tribes[t].cells, outfit);
        ships::landings(world, t, outfit, &mut frontier);
        let expand = crowded && !frontier.is_empty() && world.rng.gen_bool(EXPAND_RATE);
        let appeal = |c: usize| world.land.appeal(c, outfit) * crate::realms::hold(world, &world.tribes[t], c);
        if world.cfg.realms && (crowded || world.month.is_multiple_of(12)) {
            frontier.sort_by(|&a, &b| appeal(b).total_cmp(&appeal(a)));
        }
        if expand {
            note_claim(world, t, frontier[0]);
            let mut tribe = std::mem::replace(&mut world.tribes[t], crate::world::Tribe::new(u32::MAX, world.cfg.election));
            world.claim(&mut tribe, frontier[0]);
            world.tribes[t] = tribe;
            world.stats.expansions += 1;
            continue;
        }
        if world.month.is_multiple_of(12) && world.tribes[t].cells.len() > 1 {
            let land = &world.land;
            let cells = &world.tribes[t].cells;
            // People hang on to the ground their dead lie in, and never leave
            // their holy places.
            let dear = |c: usize| appeal(c) * ancestors::dearness(ancestors::hold(world, &world.tribes[t], c));
            let camped = |c: usize| world.cfg.keep_camp && world.tribe_population(&world.tribes[t]).any(|s| s.camp == c);
            let worst = (0..cells.len()).filter(|&i| land.plots[cells[i]] == 0 && !belief::holds(world, &world.tribes[t], cells[i]) && !camped(cells[i])).min_by(|&a, &b| dear(cells[a]).total_cmp(&dear(cells[b])));
            if let (Some(w), Some(&best)) = (worst, frontier.first())
                && appeal(best) > dear(cells[w]) * 1.2
                && (!world.cfg.realms || crate::realms::can_shift(world, t, cells[w], best))
            {
                note_claim(world, t, best);
                let old = world.tribes[t].cells.swap_remove(w);
                world.land.owner[old] = NO_OWNER;
                world.land.owner[best] = world.tribes[t].id;
                world.tribes[t].cells.push(best);
            }
        }
    }
}

/// Whether tribe `a` has reason to fight `b` for land, and for which parcel:
/// `b`'s most fertile parcel on their shared border, or one where `a`'s dead lie. The want grows with how
/// crowded `a` is and how much better the parcel is than `a`'s own land. With
/// open land still to claim, only a clearly better parcel is worth a fight.
/// A tribe's last parcel can only be taken by conquest.
fn land_motive(world: &World, a: usize, b: usize) -> Option<(usize, f32)> {
    let (mine, theirs) = (&world.tribes[a], &world.tribes[b]);
    if theirs.cells.len() < 2 || mine.cells.is_empty() {
        return None;
    }
    let land = &world.land;
    if mine.outcast.is_some() {
        if !bandits::would_settle(world, a) {
            return None;
        }
        // Enough outcasts fight for the ground they already live on.
        let grown = world.tribe_population(mine).filter(|s| s.is_adult()).count();
        let here = theirs.cells.iter().copied().filter(|c| grown >= WHOLE_BAND && mine.cells.contains(c));
        return here.max_by(|&x, &y| land.worth(x).total_cmp(&land.worth(y))).map(|c| (c, 1.0));
    }
    // Ground their own dead lie in is worth more to them than its yield.
    let worth = |c: usize| land.worth(c) * ancestors::dearness(ancestors::claim(world, mine, c)) * crate::realms::hold(world, mine, c);
    let boats = tech::has_boats(world, a);
    let borders = |c: usize| {
        land.neighbours(c).iter().any(|&n| land.owner[n] == mine.id) || boats && land.sea_links[c].iter().any(|&(n, _)| land.owner[n] == mine.id)
    };
    let cell = theirs
        .cells
        .iter()
        .copied()
        .filter(|&c| borders(c))
        .max_by(|&x, &y| worth(x).total_cmp(&worth(y)))?;
    let own_fertility = mine.cells.iter().map(|&c| land.worth(c)).sum::<f32>() / mine.cells.len() as f32;
    let gain = (worth(cell) / own_fertility - 1.0).max(0.0);
    let crowding = (born_count(world, a) as f32 / land.capacity_of(&mine.cells).max(0.01) - crowded_at(mine)).max(0.0);
    if gain < LAND_GAIN && !land.open_frontier(&mine.cells, Outfit { boats, warm: true, farms: false, grazes: false, comfort: None }).is_empty() {
        return None;
    }
    let want = crowding + gain;
    (want > 0.0).then_some((cell, want))
}

/// Food a raid could carry off: everything its networks and farmers have stored,
/// and the animals it keeps.
fn stores(world: &World, t: usize) -> f32 {
    world.kept.tribe(world, t, |k| &mut k.stores, || world.tribes[t].members.iter().map(|&id| riches(world.sim(id))).sum::<f32>())
}

fn riches(s: &Sim) -> f32 {
    s.store + s.grain + herds::meat(&s.herd)
}

/// How much a camp's palisade, or the walls of a town, multiplies its defenders' combat power.
fn fort_multiplier(fort: f32) -> f32 {
    1.0 + FORT_DEFENCE * fort.clamp(0.0, urban::TOWN_WALL + sieges::STONE)
}

/// What is left of the strength of a tribe's walls when tribe `a` comes to conquer it, with
/// engines if it has any (see `arms`), or time to sit down before them (see `sieges`).
fn breach(world: &World, a: usize, b: usize) -> f32 {
    walls_left(world, b, arms::walls_against(world, a, world.tribes[a].members.len() / 2) * sieges::patience(world, b))
}

/// What tribe `b` would set against `a` if that came for all its land. Where there are walls to sit down before, that
/// is those who could come out against the camp.
fn against(world: &World, a: usize, b: usize, river: f32) -> f32 {
    if sieges::would_sit(world, a, b) { sieges::open(world, b) } else { defence(world, b) * river * breach(world, a, b) }
}

/// What is left of the strength of a tribe's defence with this much of its walls.
pub(crate) fn walls_left(world: &World, b: usize, left: f32) -> f32 {
    if left == 1.0 {
        return 1.0;
    }
    let fort = tribe_fort(world, b);
    fort_multiplier(fort * left) / fort_multiplier(fort)
}

/// Average palisade strength where a tribe's fighting adults are camped,
/// weighted by their combat power.
pub(crate) fn tribe_fort(world: &World, t: usize) -> f32 {
    militia(world, t).1
}

/// Strength of those in a tribe who would fight but don't live by it, and how
/// strong the palisades are where all its fighting adults camp (see `tribe_fort`).
fn militia(world: &World, t: usize) -> (f32, f32) {
    let walls = world.cfg.camps && world.cfg.war_prep;
    world.kept.tribe(world, t, |k| &mut k.militia, || {
        let (mut strength, mut sum, mut weight) = (0.0f32, 0.0f32, 0.0f32);
        for f in fighters(world, t).iter().filter(|f| f.alive) {
            let power = f.power * f.fights;
            if !f.paid {
                strength += power * f.bonus;
            }
            if walls {
                sum += camp::fort(world, f.camp) * power;
                weight += power;
            }
        }
        (strength, if weight > 0.0 { sum / weight } else { 0.0 })
    })
}

/// The adults of a tribe who go to war, in member order, and what each brings. Those who
/// died this month are still among them.
pub(crate) fn fighters(world: &World, t: usize) -> std::sync::Arc<[Fighter]> {
    world.kept.tribe(world, t, |k| &mut k.fighters, || {
        let division = world.tribes[t].customs[culture::DIVISION];
        let people = world.tribes[t].members.iter().map(|&id| world.sim(id)).filter(|s| s.is_adult() && specialists::goes_to_war(s));
        let brings = |s: &Sim| Fighter {
            alive: s.alive,
            camp: s.camp,
            paid: specialists::is_fighter(s),
            fights: culture::fights(s, division),
            power: s.combat_power(world),
            bonus: warbands::expected_bonus(world, s),
        };
        people.map(brings).collect()
    })
}

/// Strength a tribe can expect to field in its own defence.
pub(crate) fn defence(world: &World, t: usize) -> f32 {
    let turnout = defence_turnout(world, &world.tribes[t], |turnout| turnout * ancestors::stand(hold_of_camps(world, t)));
    let (power, fort) = militia(world, t);
    (power * turnout + standing_fighters(world, t)) * HOME_ADVANTAGE * fort_multiplier(fort) * home_ground(world, t)
}

/// How strongly a tribe is held by where its dead lie.
pub(crate) fn hold_of_camps(world: &World, t: usize) -> f32 {
    world.kept.tribe(world, t, |k| &mut k.hold, || ancestors::hold_of_camps(world, &world.tribes[t]))
}

/// How much the lie of the land around its main camp helps a tribe defend itself.
fn home_ground(world: &World, t: usize) -> f32 {
    if !world.cfg.terrain {
        return 1.0;
    }
    main_camp(world, t).map_or(1.0, |c| world.land.high_ground(c))
}

/// How much a river that tribe `a` has to wade helps those it attacks on a parcel
/// (see `Land::river_line`). They set out from their land, or from their main camp
/// if they hold none. The tribe has to be in its place.
pub(crate) fn river_line(world: &World, a: usize, target: Option<usize>) -> f32 {
    let Some(target) = target.filter(|&c| world.land.has_river(c)) else { return 1.0 };
    let cells = &world.tribes[a].cells;
    if cells.is_empty() {
        let from: Vec<usize> = main_camp(world, a).into_iter().collect();
        return world.land.river_line(&from, target);
    }
    world.land.river_line(cells, target)
}

/// Strength of those in a tribe who live by fighting, who all turn out.
fn standing_fighters(world: &World, t: usize) -> f32 {
    world.kept.tribe(world, t, |k| &mut k.standing, || {
        let members = world.tribes[t].members.iter().map(|&id| world.sim(id));
        members.filter(|s| s.alive && !s.sits_out && specialists::is_fighter(s)).map(|s| s.combat_power(world) * warbands::expected_bonus(world, s)).sum()
    })
}

/// Strength a whole band can expect to attack with, given its own `defence`:
/// without its home advantage, high ground, camp walls or zeal for its own graves.
pub(crate) fn band(world: &World, t: usize, defence: f32) -> f32 {
    // Fighters come for their keep, not for the graves.
    let fighters = standing_fighters(world, t);
    if hosts::on(world) {
        let turnout = defence_turnout(world, &world.tribes[t], |turnout| turnout);
        return militia(world, t).0 * turnout + fighters;
    }
    let turned_out = defence / (HOME_ADVANTAGE * fort_multiplier(tribe_fort(world, t)) * home_ground(world, t)) - fighters;
    turned_out / ancestors::stand(hold_of_camps(world, t)) + fighters
}

/// Strength of a leader's following and the whole `band` together. The
/// fighters are in both, but come once.
pub(crate) fn together(world: &World, f: &Factions, leader: usize, band: f32) -> f32 {
    f.at_war(world, leader) + (band - f.standing(world, leader))
}

/// Everyone defends their home; cohesion decides how many turn out.
pub(crate) fn defence_turnout(world: &World, tribe: &Tribe, here: impl FnOnce(f32) -> f32) -> f32 {
    let usual = (0.3 + 0.5 * tribe.cohesion).min(1.0);
    let levy = hosts::mobilization(world, tribe);
    if levy > 0.0 { here((usual + levy).min(0.92)).min(0.92) } else { here(usual) }
}

/// How much harder (or less) people defend themselves, knowing what the
/// attackers do to those they beat: 0.8 to 1.2. A raid threatens as much as
/// the raiders are fierce; a conquest also as much as they spare few.
fn resolve(attackers: &Customs, conquest: bool) -> f32 {
    let fierce = attackers[culture::FEROCITY];
    let menace = if conquest {
        let spared = attackers[culture::SPARE_MEN] + attackers[culture::SPARE_WOMEN] + attackers[culture::SPARE_CHILDREN];
        (fierce + 1.0 - spared / 3.0) / 2.0
    } else {
        fierce
    };
    0.8 + 0.4 * menace
}

/// The leader who could take a tribe to war: the chief, or failing that the
/// leader of the strongest ambitious faction. A chief who sits out of fights
/// leads no war for now, and a priest never does.
fn war_leader(world: &World, f: &Factions) -> Option<usize> {
    if let Some(c) = world.tribe.chief.and_then(|c| f.pos_of(c)) {
        return Some(c).filter(|&c| specialists::goes_to_war(world.sim(f.adults[c])));
    }
    (0..f.len())
        .filter(|&i| specialists::goes_to_war(world.sim(f.adults[i])))
        .filter(|&i| f.root[i] as usize == i && world.sim(f.adults[i]).t(Trait::Ambition) > 50.0)
        .max_by(|&a, &b| f.expected[a].total_cmp(&f.expected[b]))
}

#[derive(Clone, Copy)]
pub(crate) enum Attack {
    Raid,
    /// A fight over one border parcel.
    Land(usize),
    Conquest,
}

/// Where a whole band marches to, and where tributaries would join it. Nobody
/// is called on a raid.
fn marches_on(world: &World, attack: Attack, b: usize) -> Option<usize> {
    match attack {
        Attack::Raid => None,
        Attack::Land(cell) => Some(cell),
        Attack::Conquest => main_camp(world, b),
    }
}

/// Where a tribe's war parties set out from when their leader has no camp: its
/// main one, or else its land. The tribe has to be in its place.
pub(crate) fn muster_ground(world: &World, t: usize) -> Vec<usize> {
    main_camp(world, t).map_or_else(|| world.tribes[t].cells.clone(), |c| vec![c])
}

/// Whether there is sea between where `leader` sets out from (`home` if they have
/// no camp) and where the attack would fall on tribe `b`. Only those with boats
/// can attack then.
pub(crate) fn over_sea(world: &World, leader: SimId, home: &[usize], b: usize, attack: Attack) -> bool {
    let camp = world.sim(leader).camp;
    let from = if camp == camp::NO_CAMP { home } else { std::slice::from_ref(&camp) };
    let struck = match attack {
        Attack::Raid => camp_raided(world, b).or_else(|| main_camp(world, b)),
        _ => marches_on(world, attack, b),
    };
    !world.land.joined(from, struck.as_ref().map_or(&world.tribes[b].cells[..], std::slice::from_ref))
}

/// Strength tribe `b` can expect to field over a parcel: as at home, but on that
/// parcel's ground.
fn defence_at(world: &World, b: usize, cell: usize) -> f32 {
    let ground = if world.cfg.terrain { world.land.high_ground(cell) } else { 1.0 };
    defence(world, b) * ground / home_ground(world, b)
}

/// Strength tribe `b` can muster quickly at a border parcel `cell`, scaling militia
/// turnout down by distance from each camp to match `camp_guard`.
pub(crate) fn local_defence(world: &World, a: usize, b: usize, cell: usize) -> f32 {
    let turnout = defence_turnout(world, &world.tribes[b], |turnout| turnout);
    let mut sum = 0.0f32;
    for f in fighters(world, b).iter().filter(|f| f.alive) {
        let steps = if world.cfg.camps && f.camp != camp::NO_CAMP { camp::distance(world, cell, f.camp) } else { 0 };
        let comes = if f.paid { 1.0 } else { turnout * f.fights / (1.0 + steps as f32) };
        sum += comes * f.power * f.bonus;
    }
    let fort = if world.cfg.camps { camp::fort(world, cell) } else { 0.0 };
    let ground = if world.cfg.terrain { world.land.high_ground(cell) } else { 1.0 };
    sum * HOME_ADVANTAGE * fort_multiplier(fort) * ground * river_line(world, a, Some(cell))
}

/// A tribe's leader weighs raiding or attacking each neighbour. Hunger, rich
/// stores next door, hostility and good odds all push towards a raid; friendly
/// relations hold it back. Conquest takes a chief, enmity and crushing odds.
fn war_stage(world: &mut World, a: usize) {
    let my_id = world.tribes[a].id;
    let mut neighbours: Vec<usize> = world
        .neighbouring_tribes(&world.tribes[a].cells, my_id)
        .into_iter()
        .filter_map(|id| world.tribe_index(id))
        .filter(|&b| !world.tribes[b].members.is_empty() && world.can_reach(a, b))
        .collect();
    let near = neighbours.len();
    if world.cfg.horses {
        let fighters: Vec<SimId> = world.tribes[a].members.iter().copied().filter(|&id| world.sim(id).is_adult() && specialists::goes_to_war(world.sim(id))).collect();
        if herds::riding(world, &fighters) >= herds::RIDERS {
            neighbours.extend(ridden_to(world, a, &neighbours));
        }
    }
    // Those from here on are over the sea.
    let ashore = neighbours.len();
    neighbours.extend(rowed_to(world, a, &neighbours));
    if neighbours.is_empty() {
        return;
    }

    // Measured before `activate` swaps this tribe out of `world.tribes`.
    // Those too far to walk to are only good for a raid.
    let motives: Vec<Option<(usize, f32)>> = neighbours.iter().enumerate().map(|(i, &b)| if i < near { land_motive(world, a, b) } else { None }).collect();
    let own_defence = defence(world, a);
    let own_band = band(world, a, own_defence);
    // How much a river in the way helps each at home, and on the land wanted of it.
    let rivers: Vec<(f32, f32)> =
        neighbours.iter().zip(&motives).map(|(&b, m)| (river_line(world, a, main_camp(world, b)), river_line(world, a, m.map(|m| m.0)))).collect();
    let related: Vec<f32> = neighbours.iter().map(|&b| relatedness(world, a, b)).collect();
    let breached: Vec<f32> = neighbours.iter().map(|&b| breach(world, a, b)).collect();
    // What those who would have a siege to face could send out against it.
    let sallies: Vec<Option<f32>> = neighbours.iter().map(|&b| sieges::would_sit(world, a, b).then(|| sieges::open(world, b))).collect();
    let (boats, home) = (tech::has_boats(world, a), muster_ground(world, a));
    let driven = nomads::driven(world, &world.tribes[a]);
    let (swarm, adrift) = (piracy::swarm(world, a), piracy::adrift(world, &world.tribes[a]));
    let ready = crate::levies::season(world, a);
    let will: Vec<f64> = related
        .iter()
        .zip(&neighbours)
        .map(|(&r, &b)| will_to_attack(world.tribes[a].mean_kin_preference, r) * belief::war_drive(world, a, b) * statecraft::war(world, a, b) * crate::citizens::war(world, a) * ready)
        .collect();
    let attacker_customs: Vec<Customs> = neighbours.iter().map(|&b| war_customs(world, a, b)).collect();
    let defender_customs: Vec<Customs> = neighbours.iter().map(|&b| war_customs(world, b, a)).collect();

    // Those who are at a siege, outside or in, have their hands full.
    if sieges::busy(world, my_id) {
        return;
    }
    world.activate(a);
    let f = Factions::build(world);
    let Some(leader_pos) = war_leader(world, &f) else {
        f.release(world);
        world.activate(a);
        return;
    };
    let leader = f.adults[leader_pos];
    let is_chief = world.tribe.chief == Some(leader);
    // Whoever is played goes to war when they say so (see `living`).
    if crate::living::is(world, leader) {
        f.release(world);
        world.activate(a);
        return;
    }
    let own_hunger = {
        let m = &world.tribe.members;
        m.iter().map(|&id| world.sim(id).starvation.max(0.0)).sum::<f32>() / m.len().max(1) as f32
    };
    let mut drive = ((world.sim(leader).t(Trait::Ambition) - 50.0) / 50.0).max(0.0) as f64;
    let mut attack_strength = f.at_war(world, leader_pos);
    // A leader's warband comes too, and is keen to.
    if let Some(band) = warbands::war_party(world, leader) {
        attack_strength += warbands::sworn_strength(world, &f, leader_pos, &[]);
        drive += WARBAND_DRIVE * world.warbands[band].cohesion as f64;
    }
    let raid_levy = raid_levy(world, leader);
    let raid_strength = if raid_levy > 0.0 {
        let division = world.tribe.customs[culture::DIVISION];
        let outside = (0..f.len()).filter(|&i| raid_candidate(world, &f, i, leader_pos));
        attack_strength + raid_levy * outside.map(|i| social::fighting_power(world, world.sim(f.adults[i]), division)).sum::<f32>()
    } else {
        attack_strength
    };
    // Young men without wives push for raids: captive women are wives.
    let bachelors = {
        let men: Vec<_> = f.adults.iter().map(|&id| world.sim(id)).filter(|s| !s.is_female()).collect();
        men.iter().filter(|s| s.partner.is_none()).count() as f32 / men.len().max(1) as f32
    };

    // What tributaries would add, if the chief leads the whole band.
    let levy = |world: &World, attack: Attack, b: usize| match marches_on(world, attack, b) {
        Some(at) if is_chief => tribute::levy_help(world, my_id, own_defence, world.tribes[b].id, at),
        _ => 0.0,
    };

    // Each motive against each neighbour is its own monthly chance; a weak
    // motive is not crowded out by a stronger one against someone else.
    let mut options: Vec<(usize, Attack, f64)> = Vec::new();
    for (i, (&b, &motive)) in neighbours.iter().zip(&motives).enumerate() {
        let customs = attacker_customs[i];
        let resisted = resolve(&customs, false);
        let mut will = will[i] * tribute::peace(world, my_id, world.tribes[b].id) * letters::peace(world, my_id, world.tribes[b].id);
        let resisted_conquest = resolve(&customs, true);
        let (held, help) = (defence(world, b), tribute::help(world, my_id, b));
        let guard = held * rivers[i].0 + help;
        let relation = world.relation(my_id, world.tribes[b].id);
        let odds = raid_strength / (guard * resisted).max(1.0);
        let wealth = (stores(world, b) / (world.tribes[b].members.len() as f32 + 1.0)).min(2.0);
        let hostility = (-relation).max(0.0);
        let raid = RAID_RATE
            * drive
            * (0.3 + own_hunger + 0.5 * wealth + hostility + BACHELOR_DRIVE * bachelors) as f64
            * ((odds / 2.0).clamp(0.0, 1.0) as f64).powi(2)
            * (1.0 - relation.max(0.0)) as f64;
        let mut raid_will = will;
        if crate::ravages::on(world) {
            let desperation = own_hunger + (driven - 1.0).max(0.0);
            raid_will *= crate::ravages::war_weariness(world, my_id, own_hunger, desperation);
            will *= crate::ravages::war_weariness(world, my_id, own_hunger, 0.0);
        }
        options.push((i, Attack::Raid, raid * raid_will * driven as f64 * if i >= ashore { swarm } else { 1.0 }));
        if let Some((cell, want)) = motive {
            // Hunting grounds are taken and held by the whole band.
            let guard = defence_at(world, b, cell) * rivers[i].1 + help;
            let odds = (together(world, &f, leader_pos, own_band) + levy(world, Attack::Land(cell), b)) / (guard * resisted).max(1.0);
            let fight = LAND_RATE
                * (0.5 + drive)
                * want.min(1.5) as f64
                * ((odds / 2.0).clamp(0.0, 1.0) as f64).powi(2)
                * (1.0 - relation.max(0.0)) as f64;
            options.push((i, Attack::Land(cell), fight * will));
        }
        // A war of conquest is fought by the whole band, like a fight for land.
        let band_odds = (attack_strength.max(own_band) + levy(world, Attack::Conquest, b)) / sallies[i].map_or(guard * breached[i] * resisted_conquest, |out| out + help).max(1.0);
        let ambition = world.sim(leader).t(Trait::Ambition);
        if world.cfg.realms && i < near && is_chief && relation <= 0.0 && band_odds > 1.0 {
            let prospect = crate::realms::prize(world, &world.tribe, b);
            let appetite = (ambition / 100.0).powi(2) * (0.35 + hostility + own_hunger);
            let chance = CONQUEST_RATE * drive * (band_odds - 1.0).min(2.0) as f64;
            options.push((i, Attack::Conquest, chance * will * (appetite * prospect) as f64));
        } else if (i < near || adrift && i >= ashore) && is_chief && relation < 0.0 && band_odds >= CONQUEST_ODDS && ambition >= 60.0 {
            let conquest = CONQUEST_RATE * drive * (band_odds / CONQUEST_ODDS).min(2.0) as f64 * hostility as f64;
            options.push((i, Attack::Conquest, conquest * will));
        }
    }
    options.retain(|&(i, attack, _)| boats || !over_sea(world, leader, &home, neighbours[i], attack));
    options.retain(|&(_, _, p)| world.rng.gen_bool(p.clamp(0.0, 1.0)));
    let Some((k, attack, _)) = options.choose(&mut world.rng).copied() else {
        f.release(world);
        world.activate(a);
        return;
    };
    // The gods may say no.
    if crate::omens::before_war(world, leader) {
        f.release(world);
        world.activate(a);
        return;
    }
    let b = neighbours[k];
    let plan = Plan {
        a,
        b,
        attack,
        leader,
        customs: attacker_customs[k],
        their_ferocity: defender_customs[k][culture::FEROCITY],
        related: related[k],
        ours: if raid_levy > 0.0 && matches!(attack, Attack::Raid) { raid_strength } else { attack_strength.max(own_band) },
        theirs: match attack {
            Attack::Land(cell) => defence_at(world, b, cell) * rivers[k].1,
            Attack::Conquest => sallies[k].unwrap_or_else(|| defence(world, b) * rivers[k].0 * breached[k]),
            Attack::Raid => defence(world, b) * rivers[k].0,
        },
        resisted: resolve(&attacker_customs[k], false),
        storm: None,
    };
    let levied = levy(world, attack, b);
    campaign(world, f, leader_pos, plan, levied, own_hunger);
}


/// What `leader` of tribe `a` could field against tribe `b`, and what stands against it. A chief
/// calls on their people, and a captain on the warband.
pub(crate) fn sides(world: &World, a: usize, b: usize, leader: SimId, aim: Aim, own: f32) -> (f32, f32) {
    let chief = world.tribes[a].chief == Some(leader);
    let river = river_line(world, a, main_camp(world, b));
    if !chief {
        let men = warbands::led_by(world, leader).map_or_else(Vec::new, |b| warbands::warriors(world, b));
        let ours = men.iter().map(|&m| world.sim(m).combat_power(world) * warbands::formation_bonus(world, m, &men)).sum();
        return (ours, camp_guard(world, a, b, &war_customs(world, a, b)));
    }
    let all = defence(world, a);
    let own_band = band(world, a, all);
    let theirs = if aim == Aim::Conquest { against(world, a, b, river) } else { defence(world, b) * river };
    (if aim == Aim::Raid { own } else { own.max(own_band) }, theirs)
}

/// Whether `leader` of tribe `a` could go against tribe `b` for this at all, and why not.
pub(crate) fn could_go(world: &World, a: usize, b: usize, leader: SimId, aim: Aim) -> Result<Attack, String> {
    let chief = world.tribes[a].chief == Some(leader);
    if !chief && (aim != Aim::Raid || warbands::war_party(world, leader).is_none()) {
        return Err(if aim == Aim::Raid { "it takes a chief, or a captain with a few of the sworn at their back" } else { "only a chief can call a people to that" }.into());
    }
    if !specialists::goes_to_war(world.sim(leader)) {
        return Err("you are in no state to fight".into());
    }
    if !neighbours_of(world, a).contains(&b) {
        return Err("they are too far away".into());
    }
    if sieges::busy(world, world.tribes[a].id) {
        return Err("your people have their hands full with a siege".into());
    }
    let attack = match aim {
        Aim::Raid => Attack::Raid,
        Aim::Land => Attack::Land(land_motive(world, a, b).ok_or("none of their land by yours is worth it to your people")?.0),
        Aim::Conquest => Attack::Conquest,
    };
    if !tech::has_boats(world, a) && over_sea(world, leader, &muster_ground(world, a), b, attack) {
        return Err("there is water between, and your people have no boats".into());
    }
    Ok(attack)
}

fn plan_for(world: &World, a: usize, b: usize, leader: SimId, aim: Aim, strength: f32) -> Result<Plan, String> {
    let attack = could_go(world, a, b, leader, aim)?;
    let (ours, theirs) = sides(world, a, b, leader, aim, strength);
    let customs = war_customs(world, a, b);
    Ok(Plan {
        a,
        b,
        attack,
        leader,
        customs,
        their_ferocity: war_customs(world, b, a)[culture::FEROCITY],
        related: relatedness(world, a, b),
        ours,
        theirs,
        resisted: resolve(&customs, aim == Aim::Conquest),
        storm: None,
    })
}

fn levy_for(world: &World, plan: &Plan) -> f32 {
    let Plan { a, b, attack, .. } = *plan;
    let own_defence = defence(world, a);
    marches_on(world, attack, b).map_or(0.0, |at| tribute::levy_help(world, world.tribes[a].id, own_defence, world.tribes[b].id, at))
}

/// Strength on either side and the odds before anyone has answered the call.
pub(crate) fn estimate(world: &World, a: usize, b: usize, leader: SimId, aim: Aim, strength: f32) -> Result<(f32, f32, f32), String> {
    let plan = plan_for(world, a, b, leader, aim, strength)?;
    let (extra, help) = if world.tribes[a].chief == Some(leader) {
        let hired = mercenaries::expected(world, a, leader);
        (levy_for(world, &plan) + tribute::power(world, hired.as_slice()), tribute::help(world, world.tribes[a].id, b))
    } else { (0.0, 0.0) };
    Ok((plan.ours + extra, (plan.theirs + help) * plan.resisted, plan.odds(extra, help)))
}

/// `leader` of tribe `a` takes people to war against tribe `b` because they chose to. Who comes, how it
/// goes and what follows are as in any other war.
pub(crate) fn lead(world: &mut World, a: usize, b: usize, leader: SimId, aim: Aim, strength: f32) -> Result<(), String> {
    let plan = plan_for(world, a, b, leader, aim, strength)?;
    if world.tribes[a].chief != Some(leader) {
        let party = warbands::raiders(world, a, leader);
        march(world, plan, party);
        return Ok(());
    }
    let levied = levy_for(world, &plan);
    let members = &world.tribes[a].members;
    let hunger = members.iter().map(|&m| world.sim(m).starvation.max(0.0)).sum::<f32>() / members.len().max(1) as f32;
    world.activate(a);
    let f = Factions::build(world);
    match f.pos_of(leader) {
        Some(l) => campaign(world, f, l, plan, levied, hunger),
        None => {
            f.release(world);
            world.activate(a);
        }
    }
    Ok(())
}

/// An attack a leader of tribe `a` has settled on.
struct Plan {
    a: usize,
    b: usize,
    attack: Attack,
    leader: SimId,
    /// How they mean to fight, and how fiercely the others will.
    customs: Customs,
    their_ferocity: f32,
    related: f32,
    /// What each side is reckoned to field, before anyone comes to help it.
    ours: f32,
    theirs: f32,
    /// How much harder the others fight than `theirs` allows for.
    resisted: f32,
    /// If this is the end of a siege, how they get in.
    storm: Option<Storm>,
}

/// The walls of a town that has been shut in, and who opened a gate in them, if someone did.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Storm {
    pub(crate) cell: usize,
    pub(crate) open: Option<SimId>,
    pub(crate) war: Option<u32>,
}

impl Plan {
    /// The attackers' odds, with the strength of whoever comes to help each side.
    fn odds(&self, levied: f32, helpers: f32) -> f32 {
        (self.ours + levied) / ((self.theirs + helpers) * self.resisted).max(1.0)
    }
}

/// The leader at `leader_pos` of the active tribe goes to war, unless the
/// others pay to be left alone. `levied` is what tributaries should add. Puts
/// the tribe back in its place.
fn campaign(world: &mut World, f: Factions, leader_pos: usize, plan: Plan, levied: f32, hunger: f32) {
    let (a, b) = (plan.a, plan.b);
    let expected_odds = plan.odds(levied, tribute::help(world, world.tribe.id, b));
    world.activate(a);
    let hunger = if crate::ravages::on(world) {
        let hurry = hunger.min(1.0);
        hurry - 0.8 * crate::ravages::for_peace(world, plan.leader, hurry)
    } else {
        hunger.min(1.0)
    };
    let paid_off = tribute::demanded(world, a, b, plan.leader, expected_odds, hunger);
    world.activate(a);
    if paid_off {
        f.release(world);
        world.activate(a);
        return;
    }
    let mut party = muster(world, &f, leader_pos, plan.attack);
    f.release(world);
    world.activate(a);
    if !crate::living::is(world, plan.leader) { crate::living::fall_out(world, a, &mut party); }
    march(world, plan, party);
}

/// A chief who can send an order beyond their own following calls a few more.
fn raid_levy(world: &World, leader: SimId) -> f32 {
    if !hosts::on(world) || world.tribe.chief != Some(leader) {
        return 0.0;
    }
    let levy = hosts::mobilization(world, &world.tribe);
    if levy >= 0.10 { 0.25 * levy } else { 0.0 }
}

fn raid_candidate(world: &World, f: &Factions, i: usize, leader: usize) -> bool {
    let s = world.sim(f.adults[i]);
    i != leader && specialists::goes_to_war(s) && !specialists::is_fighter(s)
        && !s.is_bound(world.month) && !f.is_below(i, leader)
        && !warbands::comrades(world, s.id, f.adults[leader])
}

/// The war party of the active tribe: the leader and their following; for land
/// or conquest, every adult who turns out as well.
fn muster(world: &mut World, f: &Factions, leader_pos: usize, attack: Attack) -> Vec<SimId> {
    let leader = f.adults[leader_pos];
    // Where fighting is men's work, most women stay behind (the leader still leads).
    let division = world.tribe.customs[culture::DIVISION];
    let mut party = vec![leader];
    party.extend(f.rally(world, leader_pos, &[]));
    warbands::rally(world, f, leader_pos, &mut party, &mut Vec::new(), &[]);
    // A soldier may already have answered a patron's call, even for a raid.
    let rival = world.cfg.rulers_army && world.tribe.chief != Some(leader) && !world.armies.is_empty();
    if rival {
        party.retain(|&id| id == leader || !crate::armies::soldier(world, world.tribe.id, id));
    }
    if matches!(attack, Attack::Conquest | Attack::Land(_)) {
        let turnout = crate::armies::call_up(world, defence_turnout(world, &world.tribe, |turnout| turnout) as f64, &f.adults, &party);
        for &id in &f.adults {
            if rival && crate::armies::soldier(world, world.tribe.id, id) {
                continue;
            }
            if !party.contains(&id) && (specialists::is_fighter(world.sim(id)) || world.rng.gen_bool(turnout)) {
                party.push(id);
            }
        }
    }
    if matches!(attack, Attack::Conquest | Attack::Land(_)) {
        crate::citizens::muster(world, &mut party);
    }
    let rallied = std::mem::take(&mut party);
    for id in rallied {
        let s = world.sim(id);
        let goes = specialists::goes_to_war(s);
        let certain = id == leader || goes && (specialists::is_fighter(s) || warbands::comrades(world, id, leader));
        if certain || goes && world.rng.gen_bool(culture::fights(world.sim(id), division) as f64) {
            party.push(id);
        }
    }
    if matches!(attack, Attack::Raid) {
        let levy = raid_levy(world, leader);
        if levy > 0.0 {
            for (i, &id) in f.adults.iter().enumerate() {
                if raid_candidate(world, f, i, leader_pos) && !party.contains(&id) {
                    let chance = levy * culture::fights(world.sim(id), division);
                    if world.hosts_rng.gen_bool(chance as f64) {
                        party.push(id);
                    }
                }
            }
        }
    }
    party
}

/// A neighbour as a captain who thinks of raiding it sees it.
pub(crate) struct Prospect {
    /// Its place in `World::tribes`.
    pub(crate) tribe: usize,
    /// Strength expected in defence of the camp a raid would fall on.
    pub(crate) guard: f32,
    pub(crate) wealth: f32,
    pub(crate) relation: f32,
    /// What kinship and tribute leave of the will to attack it.
    pub(crate) will: f32,
}

/// Steps over land beyond the next parcel that riders go to raid.
const RIDE: usize = 2;

/// The tribes beyond `near` that people of tribe `a` can only raid on horseback.
pub(crate) fn ridden_to(world: &World, a: usize, near: &[usize]) -> Vec<usize> {
    let ours = &world.tribes[a].cells;
    let close = |b: usize| world.tribes[b].cells.iter().any(|&c| ours.iter().any(|&o| world.land.distance(o, c) <= 1 + RIDE + nomads::rides(&world.tribes[a])));
    (0..world.tribes.len()).filter(|&b| b != a && !near.contains(&b) && world.tribes[b].outcast.is_none() && !world.tribes[b].members.is_empty() && close(b)).collect()
}

/// The tribes beyond `near` that people of tribe `a` can only raid in a galley.
pub(crate) fn rowed_to(world: &World, a: usize, near: &[usize]) -> Vec<usize> {
    if ships::of(world, Some(world.tribes[a].id))[Hull::Galley as usize] == 0 {
        return Vec::new();
    }
    let ashore = |b: usize| camp_raided(world, b).or_else(|| main_camp(world, b)).is_some_and(|c| ships::by_galley(world, a, c));
    (0..world.tribes.len()).filter(|&b| b != a && !near.contains(&b) && world.tribes[b].outcast.is_none() && !world.tribes[b].members.is_empty() && ashore(b)).collect()
}

/// What raiders from tribe `a` could expect of each neighbour, and with `riders` of
/// those a little further off.
pub(crate) fn raid_prospects(world: &World, a: usize, riders: bool) -> Vec<Prospect> {
    let id = world.tribes[a].id;
    let mut within = neighbours_of(world, a);
    if riders {
        within.extend(ridden_to(world, a, &within));
    }
    within.extend(rowed_to(world, a, &within));
    within
        .into_iter()
        .map(|b| {
            let related = relatedness(world, a, b);
            let their_id = world.tribes[b].id;
            Prospect {
                tribe: b,
                guard: camp_guard(world, a, b, &war_customs(world, a, b)) + tribute::help(world, id, b),
                wealth: (stores(world, b) / (world.tribes[b].members.len() as f32 + 1.0)).min(2.0),
                relation: world.relation(id, their_id),
                will: (will_to_attack(world.tribes[a].mean_kin_preference, related) * tribute::peace(world, id, their_id) * letters::peace(world, id, their_id) * belief::war_drive(world, a, b) * statecraft::war(world, a, b) * crate::citizens::war(world, a)) as f32,
            }
        })
        .collect()
}

/// Strength tribe `b` can be expected to field where a raid by tribe `a` would fall.
fn camp_guard(world: &World, a: usize, b: usize, attackers: &Customs) -> f32 {
    let target = camp_raided(world, b);
    let turnout = raid_turnout(world, b, target, attackers);
    let near = target.filter(|_| !gathered(world, b));
    // People camp together, so the last way is mostly the next one's too.
    let mut last = (camp::NO_CAMP, 0);
    let brings = |f: &Fighter| {
        if f.camp != last.0 {
            last = (f.camp, near.filter(|_| f.camp != camp::NO_CAMP).map_or(0, |at| camp::distance(world, at, f.camp)));
        }
        let comes = if f.paid { 1.0 } else { turnout * f.fights / (1.0 + last.1 as f32) };
        comes * f.power * f.bonus
    };
    fighters(world, b).iter().map(brings).sum::<f32>() * HOME_ADVANTAGE * fort_multiplier(target.map_or(0.0, |c| camp::fort(world, c))) * target.map_or(1.0, |c| world.land.high_ground(c)) * river_line(world, a, target)
}

/// Share of a tribe who turn out against raiders, at the camp they fall on.
fn raid_turnout(world: &World, b: usize, target: Option<usize>, attackers: &Customs) -> f32 {
    let hold = target.map_or_else(|| hold_of_camps(world, b), |at| ancestors::hold(world, &world.tribes[b], at));
    defence_turnout(world, &world.tribes[b], |turnout| (turnout * resolve(attackers, false) * ancestors::stand(hold)).min(1.0))
}

/// Whether a tribe's camps are close enough together this month for all to come running.
fn gathered(world: &World, t: usize) -> bool {
    world.land.season_of(&world.tribes[t].cells, world.month) > camp::FAT_SEASON
}

/// The neighbours whom people of tribe `a` can get to, over the sea if they have boats.
pub(crate) fn neighbours_of(world: &World, a: usize) -> Vec<usize> {
    let near = world.neighbouring_tribes(&world.tribes[a].cells, world.tribes[a].id);
    near.into_iter().filter_map(|id| world.tribe_index(id)).filter(|&b| !world.tribes[b].members.is_empty() && world.can_reach(a, b)).collect()
}

/// A captain of tribe `a` leads `party` in a raid on tribe `b`, whatever the
/// chief thinks of it. The captain comes first in it.
pub(crate) fn warband_raid(world: &mut World, a: usize, b: usize, captain: SimId, mut party: Vec<SimId>) -> Option<SimId> {
    let customs = war_customs(world, a, b);
    let plan = Plan {
        a,
        b,
        attack: Attack::Raid,
        leader: captain,
        customs,
        their_ferocity: war_customs(world, b, a)[culture::FEROCITY],
        related: relatedness(world, a, b),
        ours: party.iter().map(|&id| world.sim(id).combat_power(world) * warbands::formation_bonus(world, id, &party)).sum(),
        // This reckons with how hard they resist already.
        theirs: camp_guard(world, a, b, &customs),
        resisted: 1.0,
        storm: None,
    };
    if !tech::has_boats(world, a) && over_sea(world, captain, &muster_ground(world, a), b, Attack::Raid) {
        return None;
    }
    // A captain asks the gods like a chief does, and may stay at home for it.
    world.activate(a);
    let called_off = crate::omens::before_war(world, captain);
    world.activate(a);
    if called_off {
        return None;
    }
    let stayed = crate::living::fall_out(world, a, &mut party);
    march(world, plan, party);
    stayed
}

/// Chiefs who lead a warband go to war for the whole of a neighbour's land
/// more readily than others do.
fn warlord_stage(world: &mut World) {
    if !world.cfg.warbands {
        return;
    }
    for a in 0..world.tribes.len() {
        // The tribe may have been conquered, or its chief killed, this month.
        let chief = world.tribes[a].chief.filter(|&c| world.sim(c).alive && specialists::goes_to_war(world.sim(c)));
        let Some(leader) = chief.filter(|_| !world.tribes[a].members.is_empty() && world.tribes[a].outcast.is_none()) else { continue };
        let ambition = world.sim(leader).t(Trait::Ambition);
        if ambition < WARLORD_AMBITION || crate::living::is(world, leader) {
            continue;
        }
        let Some(band) = warbands::war_party(world, leader) else { continue };
        let id = world.tribes[a].id;
        if sieges::busy(world, id) {
            continue;
        }
        let own_defence = defence(world, a);
        let own_band = self::band(world, a, own_defence);
        let ready = crate::levies::season(world, a);
        let hunger = world.tribes[a].members.iter().map(|&m| world.sim(m).starvation.max(0.0)).sum::<f32>() / world.tribes[a].members.len() as f32;
        world.activate(a);
        let f = Factions::build(world);
        let leader_pos = f.pos_of(leader);
        let ours = leader_pos.map_or(0.0, |l| f.at_war(world, l) + warbands::sworn_strength(world, &f, l, &[])).max(own_band);
        world.activate(a);
        let mut choice: Option<(Plan, f32)> = None;
        // The first they settle on is the one, so none may always come first.
        let mut neighbours = neighbours_of(world, a);
        let rivers: std::collections::BTreeMap<usize, f32> = neighbours.iter().map(|&b| (b, river_line(world, a, main_camp(world, b)))).collect();
        neighbours.shuffle(&mut world.warband_rng);
        let (boats, home) = (tech::has_boats(world, a), muster_ground(world, a));
        for b in neighbours.into_iter().filter(|_| leader_pos.is_some()) {
            let their_id = world.tribes[b].id;
            let relation = world.relation(id, their_id);
            if relation > WARLORD_RELATION || world.tribes[b].outcast.is_some() || !boats && over_sea(world, leader, &home, b, Attack::Conquest) {
                continue;
            }
            let customs = war_customs(world, a, b);
            let (theirs, related) = (against(world, a, b, rivers[&b]), relatedness(world, a, b));
            let levied = main_camp(world, b).map_or(0.0, |at| tribute::levy_help(world, id, own_defence, their_id, at));
            let odds = (ours + levied) / ((theirs + tribute::help(world, id, b)) * resolve(&customs, true)).max(1.0);
            if odds < WARLORD_ODDS {
                continue;
            }
            let will = will_to_attack(world.tribes[a].mean_kin_preference, related) * tribute::peace(world, id, their_id) * letters::peace(world, id, their_id) * belief::war_drive(world, a, b) * statecraft::war(world, a, b) * crate::citizens::war(world, a);
            let will = if crate::ravages::on(world) {
                will * crate::ravages::war_weariness(world, id, hunger, 0.0)
            } else {
                will
            };
            let chance = WARLORD_RATE * (0.5 + ambition / 100.0) * (0.5 + world.warbands[band].cohesion) * (odds / WARLORD_ODDS).min(2.0) * (0.3 + (-relation).max(0.0));
            let chance = chance * crate::realms::prize(world, &world.tribes[a], b) * ready as f32;
            if choice.is_none() && world.warband_rng.gen_bool((chance as f64 * will).clamp(0.0, 1.0)) {
                let their_ferocity = war_customs(world, b, a)[culture::FEROCITY];
                let resisted = resolve(&customs, false);
                choice = Some((Plan { a, b, attack: Attack::Conquest, leader, customs, their_ferocity, related, ours, theirs, resisted, storm: None }, levied));
            }
        }
        world.activate(a);
        // The gods may say no.
        let choice = choice.filter(|_| leader_pos.is_none() || !crate::omens::before_war(world, leader));
        match choice.zip(leader_pos) {
            Some(((plan, levied), l)) => campaign(world, f, l, plan, levied, hunger),
            None => {
                f.release(world);
                world.activate(a);
            }
        }
    }
}

/// Everyone of tribe `a` who would go along if `leader` took them all to war.
pub(crate) fn host(world: &mut World, a: usize, leader: SimId) -> Vec<SimId> {
    world.activate(a);
    let f = Factions::build(world);
    let party = f.pos_of(leader).map_or_else(Vec::new, |l| muster(world, &f, l, Attack::Conquest));
    f.release(world);
    world.activate(a);
    party
}

/// Those who sat down in front of the town of tribe `b` go for its walls. Returns whether they got in.
pub(crate) fn storm(world: &mut World, a: usize, b: usize, leader: SimId, party: Vec<SimId>, storm: Storm, for_land: bool) -> bool {
    let customs = war_customs(world, a, b);
    let plan = Plan {
        a,
        b,
        attack: if for_land { Attack::Conquest } else { Attack::Raid },
        leader,
        customs,
        their_ferocity: war_customs(world, b, a)[culture::FEROCITY],
        related: relatedness(world, a, b),
        ours: party.iter().map(|&id| world.sim(id).combat_power(world)).sum(),
        theirs: if storm.open.is_some() { band(world, b, defence(world, b)) } else { defence(world, b) },
        resisted: resolve(&customs, false),
        storm: Some(storm),
    };
    march(world, plan, party)
}

/// People of a town that tribe `a` has shut in come out against its camp, with whoever
/// comes to help them. Returns whether that was the end of the siege.
pub(crate) fn sally(world: &mut World, a: usize, b: usize, cell: usize, party: &[SimId], war: Option<u32>) -> bool {
    let (by, on) = (world.tribes[a].id, world.tribes[b].id);
    let helpers = tribute::defenders_against(world, by, b, Some(cell), party);
    let division = world.tribes[b].customs[culture::DIVISION];
    let turnout = defence_turnout(world, &world.tribes[b], |turnout| turnout);
    let mut out: Vec<SimId> = Vec::new();
    for id in world.tribes[b].members.clone() {
        let s = world.sim(id);
        if !s.alive || !s.is_adult() || !specialists::goes_to_war(s) {
            continue;
        }
        let comes = turnout * culture::fights(s, division);
        if specialists::is_fighter(s) || world.sieges_rng.gen_bool(comes.clamp(0.0, 1.0) as f64) {
            out.push(id);
        }
    }
    out.extend(helpers.iter().flat_map(|x| &x.fighters));
    if out.is_empty() {
        return false;
    }
    let mark = world.chronicle.len();
    let ferocity = (war_customs(world, b, a)[culture::FEROCITY], war_customs(world, a, b)[culture::FEROCITY]);
    let zeal = (belief::zeal(world, b, a), belief::zeal(world, a, b));
    let won = battle(world, &out, party, ferocity, zeal, (0.0, 1.0, Some(cell)), ("outside the walls", war.map(crate::ravages::Battle::Sally)));
    let beside = match helpers.iter().map(|x| people(x.tribe)).collect::<Vec<_>>() {
        x if x.is_empty() => String::new(),
        x => format!(", with help from the {},", x.join(" and the ")),
    };
    tribute::served(world, on, &helpers);
    let came = format!("The {}{beside} came out against those who had shut them in", people(on));
    let text = if won { format!("{came}, and drove the {} from their walls", people(by)) } else { format!("{came}, and the {} threw them back", people(by)) };
    world.chronicle_battle(mark, ChronicleKind::War, if won { 3 } else { 2 }, on, text, None);
    won
}

/// A town that is starved opens its gates to tribe `a`. Nobody is cut down in the streets, but it is
/// robbed all the same, or its whole people taken in.
#[allow(clippy::too_many_arguments)]
pub(crate) fn surrender(world: &mut World, a: usize, b: usize, leader: SimId, party: &[SimId], cell: usize, for_land: bool, months: u32) {
    let (by, on) = (world.tribes[a].id, world.tribes[b].id);
    let mark = world.chronicle.len();
    let after = format!("The {}, starved for {months} month{}, opened their gates to {} of the {}", people(on), if months == 1 { "" } else { "s" }, person(leader), people(by));
    if for_land {
        let mut customs = war_customs(world, a, b);
        for spare in [culture::SPARE_MEN, culture::SPARE_WOMEN, culture::SPARE_CHILDREN] {
            customs[spare] = 1.0 - 0.3 * (1.0 - customs[spare]);
        }
        world.stats.conquests += 1;
        record_loss(world, a, b);
        tribute::inherit(world, on, by);
        // Nobody else comes now, but those who sat before the walls have served.
        let is_chief = world.tribes[a].chief == Some(leader);
        let sent = if is_chief { crate::socii::muster(world, a, &mut party.to_vec(), false) } else { Vec::new() };
        absorb(world, a, b, leader, party, &customs);
        crate::socii::returned(world, a, sent);
        world.chronicle_battle(mark, ChronicleKind::War, 3, by, after + ", and are one people with them now", None);
        outcasts::settle(world, a);
        return;
    }
    let (loot, taken) = (world.stats.loot, world.stats.captives);
    plunder(world, a, b, Some(cell), leader, party);
    let scrolls = letters::sacked(world, a, b, cell, party) + &publicworks::sacked(world, a, b, cell, party);
    let (loot, taken) = (world.stats.loot - loot, world.stats.captives - taken);
    let text = format!("{after}, who took {loot:.0} months of food and {taken} captive{} from them{scrolls}", if taken == 1 { "" } else { "s" });
    world.chronicle_battle(mark, ChronicleKind::War, 3, by, text, None);
    tribute::beaten(world, a, b, 3.0);
}

/// A war party sets out and fights, and both tribes live with what comes of
/// it. All tribes must be in their places. Returns whether they won and their leader lived.
fn march(world: &mut World, plan: Plan, mut party: Vec<SimId>) -> bool {
    let Plan { a, b, attack, leader, customs, their_ferocity, related, storm, .. } = plan;
    let is_chief = world.tribes[a].chief == Some(leader);
    let for_land = is_chief && !matches!(attack, Attack::Raid);
    if for_land && world.living.is_some() {
        crate::socii::stay_home(world, a, leader, &mut party);
    }
    // Governors send theirs along whether it comes to a battle or a siege. A siege is counted when it ends.
    let sent = if for_land {
        crate::socii::muster(world, a, &mut party, storm.is_none())
    } else {
        Vec::new()
    };
    if storm.is_none() && matches!(attack, Attack::Conquest) && sieges::sits_down(world, a, b, leader, &party) {
        return false;
    }
    let my_id = world.tribes[a].id;
    let (resisted, resisted_conquest) = (resolve(&customs, false), resolve(&customs, true));
    world.stats.attacks += 1;
    world.stats.terrain.sea_crossings += over_sea(world, leader, &muster_ground(world, a), b, attack) as u32;
    world.stats.attack_relatedness += related;
    if related > CLOSE_KIN_RELATEDNESS {
        world.stats.attacks_on_kin += 1;
    }
    let warband = warbands::marches(world, leader, &party);
    let their_id = world.tribes[b].id;
    let levied = match marches_on(world, attack, b) {
        Some(at) if is_chief => tribute::call_attackers(world, a, their_id, at),
        _ => Vec::new(),
    };
    party.extend(levied.iter().flat_map(|x| &x.fighters));
    // Those who fight for pay have no part in what is carried off.
    let own = party.clone();
    let hired = mercenaries::hire(world, a, leader, their_id, Some(plan.odds(tribute::power(world, &levied), 0.0)), &party);
    party.extend(hired.iter().flat_map(|x| &x.fighters));
    if hosts::on(world) {
        let mut seen = BTreeSet::new();
        party.retain(|&id| seen.insert(id));
    }

    // A raid falls on one camp, the best stocked. Those camped elsewhere may
    // hear of it too late.
    let target = if matches!(attack, Attack::Raid) { storm.map(|s| s.cell).or_else(|| camp_raided(world, b)) } else { None };
    let together = target.is_some() && gathered(world, b);
    // People stand their ground where their dead lie.
    let hold = match (attack, target) {
        (Attack::Land(at), _) | (_, Some(at)) => ancestors::hold(world, &world.tribes[b], at),
        _ => hold_of_camps(world, b),
    };
    // Those who had word of it from a spy are ready (see `spies`).
    let warned = if storm.is_none() { crate::spies::forewarned(world, a, b, leader, &party) } else { 1.0 };
    let mut defenders: Vec<SimId> = {
        let harder = if matches!(attack, Attack::Conquest) { resisted_conquest } else { resisted };
        let turnout = defence_turnout(world, &world.tribes[b], |turnout| (turnout * harder * ancestors::stand(hold) * warned).min(1.0)) as f64;
        let division = world.tribes[b].customs[culture::DIVISION];
        let adults: Vec<SimId> =
            world.tribes[b].members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult() && specialists::goes_to_war(world.sim(id))).collect();
        // Those who keep herds drive them off out of the raiders' way.
        let adults: Vec<SimId> = adults.into_iter().filter(|&id| target.is_none_or(|at| world.sim(id).camp != at || !with_the_herds(world, id))).collect();
        adults
            .into_iter()
            .filter(|&id| {
                let steps = match (target, world.sim(id).camp) {
                    (Some(at), from) if !together && from != camp::NO_CAMP => camp::distance(world, at, from),
                    _ => 0,
                };
                specialists::is_fighter(world.sim(id)) || world.rng.gen_bool(turnout * culture::fights(world.sim(id), division) as f64 / (1.0 + steps as f64))
            })
            .collect()
    };
    let battlefield = match attack {
        Attack::Raid => target.or_else(|| main_camp(world, b)),
        Attack::Land(_) | Attack::Conquest => marches_on(world, attack, b),
    };
    let war = if crate::ravages::on(world) {
        let war = storm.and_then(|s| s.war).unwrap_or_else(|| crate::ravages::begin(world, a, b, leader, false));
        if storm.is_none() {
            let load = match attack {
                Attack::Raid => 0.055,
                Attack::Land(_) => 0.085,
                Attack::Conquest => 0.135,
            };
            crate::ravages::provision(world, (a, b), leader, &party, battlefield, load, false);
        }
        Some(war)
    } else {
        None
    };
    let helpers = tribute::defenders_against(world, my_id, b, battlefield, &party);
    // Whoever refused to come, on either side, frightens nobody.
    let actual_odds = plan.odds(tribute::power(world, &levied) + tribute::power(world, hired.as_slice()), tribute::power(world, &helpers));
    defenders.extend(helpers.iter().flat_map(|x| &x.fighters));
    // A raid is over before anyone could be sent for.
    let paid_to_defend = match world.tribes[b].chief {
        Some(chief) if !matches!(attack, Attack::Raid) => {
            let taken: Vec<SimId> = party.iter().chain(&defenders).copied().collect();
            mercenaries::hire(world, b, chief, my_id, None, &taken)
        }
        _ => None,
    };
    defenders.extend(paid_to_defend.iter().flat_map(|x| &x.fighters));
    if hosts::on(world) {
        let mut seen: BTreeSet<_> = party.iter().copied().collect();
        defenders.retain(|&id| seen.insert(id));
    }
    let avg_power = |side: &[SimId]| {
        if side.is_empty() { 0.0 } else { side.iter().map(|&id| world.sim(id).combat_power(world)).sum::<f32>() / side.len() as f32 }
    };
    let (ap, dp) = (avg_power(&party), avg_power(&defenders));
    let def_fort = match attack {
        Attack::Raid => target.map_or(0.0, |c| camp::fort(world, c)),
        Attack::Land(_) => tribe_fort(world, b),
        Attack::Conquest => tribe_fort(world, b),
    };
    let def_fort = if storm.is_some_and(|s| s.open.is_some()) { 0.0 } else { def_fort };
    let engines = if (matches!(attack, Attack::Conquest) || storm.is_some()) && def_fort > 0.0 { arms::walls_against(world, a, party.len()) } else { 1.0 };
    // The attacker was swapped back into `tribes[a]` above, so the active tribe is the placeholder.
    let (attackers, attacked, led) = (people(world.tribes[a].id), people(world.tribes[b].id), person(leader));
    let beside = tribute::beside(world, my_id, &levied, their_id, &helpers) + &letters::breach(world, a, b) + &statecraft::breach(world, a, b);
    // Everything chronicled from here on is folded into the battle.
    let mark = world.chronicle.len();
    let zeal = (belief::zeal(world, a, b) * crate::omens::heart(world, leader), belief::zeal(world, b, a));
    let holy = belief::zealous(world, a, b);
    world.stats.pantheon.holy_wars += holy as u32;
    let sectarian = if holy && crate::heresies::on(world) { crate::heresies::war(world, a, b) } else { None };
    let sworn = if let Some(text) = sectarian { text } else if holy { format!(". It was a holy war to the {attackers}, for {}", pantheon::told_by(world, &world.tribes[a], world.tribes[a].faith)) } else { String::new() };
    let [ours, theirs] = rode_down(world, (&party, &defenders), herds::ground(world, battlefield));
    let far = !world.neighbouring_tribes(&world.tribes[a].cells, my_id).contains(&their_id);
    world.stats.nobility.far_raids += (world.cfg.horses && far) as u32;
    let head = defenders.first().map(|&first| world.tribes[b].chief.unwrap_or(first));
    let asked = (pantheon::before_battle(world, leader), head.and_then(|head| pantheon::before_battle(world, head)));
    let won = battle(world, &party, &defenders, (customs[culture::FEROCITY], their_ferocity), zeal, (def_fort * engines, battlefield.map_or(1.0, |c| world.land.high_ground(c)) * river_line(world, a, battlefield), battlefield), ("in battle", war.map(crate::ravages::Battle::March)));
    let mut wasted = 0;
    if let Some(war) = war
        && won && let Some(at) = storm.map(|s| s.cell).or(battlefield)
    {
        wasted = crate::ravages::waste(world, war, b, at, customs[culture::FEROCITY], !matches!(attack, Attack::Raid), false);
    }
    if world.cfg.realms {
        world.tribes[if won { b } else { a }].realm.beaten_until = world.month + 24;
    }
    let beside = beside + if won { &ours } else { &theirs };
    pantheon::fought(world, asked.0, &own, won);
    pantheon::fought(world, asked.1, &defenders, !won);
    let beside = if engines < 1.0 { arms::at_the_wall(world, won).to_string() + &beside } else { beside } + &sworn;
    mercenaries::served(world, &hired, won);
    mercenaries::served(world, &paid_to_defend, !won);
    let party = own;
    let how = match attack {
        Attack::Raid => crate::levies::March::Raid,
        Attack::Land(_) => crate::levies::March::Land,
        Attack::Conquest => crate::levies::March::Conquest,
    };
    crate::levies::marched(world, a, &party, how);
    tribute::served(world, my_id, &levied);
    tribute::served(world, their_id, &helpers);
    if def_fort >= 0.5 {
        world.stats.fort_battles += 1;
        if !won {
            world.stats.fort_defender_wins += 1;
        }
    }
    record_farm_battle(world, a, b, ap, dp, won);
    let rowed = matches!(attack, Attack::Raid) && target.is_some_and(|c| ships::by_galley(world, a, c)) && !neighbours_of(world, a).contains(&b);
    world.stats.ships.raids += rowed as u32;
    world.stats.piracy.landings += (rowed && piracy::adrift(world, &world.tribes[a])) as u32;
    let opened = storm.and_then(|s| s.open).map(|t| format!("{} opened a gate at night, and ", person(t))).unwrap_or_default();
    let led_raid = if storm.is_some() {
        format!("{opened}{led} and the {attackers} stormed the town of the {attacked}")
    } else if warband.is_some() {
        format!("{led} led a warband of the {attackers} in a raid on the {attacked}")
    } else if rowed {
        format!("{led} led the galleys of the {attackers} over the sea in a raid on the {attacked}")
    } else if world.tribes[a].nomads && herds::riding(world, &party) >= herds::RIDERS {
        format!("{led} led the riders of the {attackers} out of the steppe on a raid on the {attacked}")
    } else {
        format!("{led} led the {attackers} in a raid on the {attacked}")
    };
    let fought = {
        let (aim, at) = match attack {
            Attack::Raid => (Aim::Raid, target),
            Attack::Land(cell) => (Aim::Land, Some(cell)),
            Attack::Conquest => (Aim::Conquest, main_camp(world, b)),
        };
        let from = Some(world.sim(leader).camp).filter(|&c| c != camp::NO_CAMP);
        from.zip(at).map(|(from, at)| Battle { aim, from, at, against: their_id, won })
    };
    // A tribe that comes to kill makes worse enemies than one that hits and runs.
    world.shift_relation(my_id, their_id, -RAID_HOSTILITY * (0.5 + customs[culture::FEROCITY]));
    let led_home = won && world.sim(leader).alive;
    match attack {
        Attack::Raid => {
            if storm.is_none() || led_home {
                crate::ravages::resolved(world, war, led_home);
            }
            world.stats.raids += 1;
            nomads::raided(world, a, won);
            if let Some(band) = warband {
                world.stats.warbands.warband_raids += 1;
                world.warbands[band].raids += 1;
            }
            if led_home {
                world.stats.raids_won += 1;
                let hold = rowed.then(|| target.map_or(1, |at| ships::galleys_for(world, a, at).max(1)) as f32 * ships::Hull::Galley.hold());
                // Compute rider carry allowance before plunder so stolen horses cannot inflate chest room.
                let (alive_len, fast_before) = {
                    let alive: Vec<SimId> = party.iter().copied().filter(|&id| world.sim(id).alive).collect();
                    (alive.len(), herds::riding(world, &alive))
                };
                let hold = if wasted > 0 {
                    let room = alive_len as f32 * LOOT_PER_RAIDER * (1.0 + 0.5 * fast_before);
                    Some(0.90 * hold.map_or(room, |h| h.min(room)))
                } else {
                    hold
                };
                let (loot_before, captives_before) = (world.stats.loot, world.stats.captives);
                let (driven, mut food_taken) = plunder_capped(world, a, b, target, leader, &party, hold);
                if let Some(s) = storm {
                    // They have all day.
                    let storm_cap = hold.map(|h| (h - food_taken).max(0.0));
                    food_taken += carry_off(world, &in_camp(world, b, Some(s.cell)), leader, &party, LOOT_SHARE, LOOT_PER_RAIDER, storm_cap);
                }
                let gone = massacre(world, a, b, target, &party, &customs);
                let mut text = led_raid;
                let (food, taken) = (world.stats.loot - loot_before, world.stats.captives - captives_before);
                let robbed = food >= 0.5;
                let food = if food < 1.5 { "a month of food".to_string() } else { format!("{food:.0} months of food") };
                match (robbed, taken) {
                    (true, 0) => text += &format!(" and carried off {food}"),
                    (true, n) => text += &format!(" and carried off {food} and {n} captive{}", if n == 1 { "" } else { "s" }),
                    (false, 0) => {}
                    (false, n) => text += &format!(" and carried off {n} captive{}", if n == 1 { "" } else { "s" }),
                }
                if let Some(animals) = herds::count(&driven) {
                    let and = if robbed || taken > 0 { ", and" } else { " and" };
                    text += &format!("{and} drove off {animals}");
                }
                text += &beside;
                if let Some(at) = target {
                    text += &letters::sacked(world, a, b, at, &party);
                    let chest_cap = match hold {
                        Some(h) => Some((h - food_taken).max(0.0)),
                        None => {
                            let each = LOOT_PER_RAIDER * (1.0 + 0.5 * fast_before);
                            Some((alive_len as f32 * each - food_taken).max(0.0))
                        }
                    };
                    text += &publicworks::sacked_with(world, a, b, at, &party, chest_cap).0;
                }
                if gone {
                    text += &format!(". Nobody was left of the {attacked}");
                }
                world.chronicle_battle(mark, ChronicleKind::War, if gone || storm.is_some() { 3 } else { 2 }, my_id, text, fought);
            } else {
                world.chronicle_battle(mark, ChronicleKind::War, 2, my_id, led_raid + " and was beaten off" + &beside, fought);
            }
        }
        Attack::Land(cell) => {
            world.stats.land_fights += 1;
            if won && world.land.owner[cell] == their_id {
                crate::ravages::resolved(world, war, true);
                world.stats.land_fights_won += 1;
                record_loss(world, a, b);
                world.tribes[b].cells.retain(|&c| c != cell);
                let back = ancestors::claim(world, &world.tribes[a], cell) >= ROOTED;
                world.land.owner[cell] = my_id;
                world.tribes[a].cells.push(cell);
                let graves = ancestors::claim(world, &world.tribes[b], cell) >= ROOTED;
                ancestors::taken(world, a, b, cell);
                belief::taken(world, a, b, cell);
                tribute::share_spoils(world, b, &levied, party.len());
                if warband.is_some() && world.sim(leader).alive {
                    field_plunder(world, (a, b), cell, leader, &party);
                }
                let taken = if world.cfg.bondage && world.sim(leader).alive {
                    bondage::field_captives(world, a, b, &defenders, leader, &party, warband.is_some())
                } else {
                    0
                };
                world.stats.homeland_won += back as u32;
                world.stats.homeland_lost += graves as u32;
                let text = if back {
                    format!("{led} won back the {attackers}' ancestral ground from the {attacked}")
                } else if graves {
                    format!("{led} took ground from the {attacked} where their ancestors lie, for the {attackers}")
                } else {
                    format!("{led} won land for the {attackers} from the {attacked}")
                };
                let text = match taken {
                    0 => text,
                    1 => text + ", and took a captive",
                    n => text + &format!(", and took {n} captives"),
                };
                world.chronicle_battle(mark, ChronicleKind::War, 1 + holy as u8, my_id, text + &beside, fought);
                outcasts::settle(world, a);
            } else if !won {
                crate::ravages::resolved(world, war, false);
                let text = format!("{led} led the {attackers} against the {attacked} for land and lost");
                world.chronicle_battle(mark, ChronicleKind::War, 1 + holy as u8, my_id, text + &beside, fought);
            }
        }
        Attack::Conquest => {
            if storm.is_none() || led_home {
                crate::ravages::resolved(world, war, led_home);
            }
            if led_home {
                world.stats.conquests += 1;
                let over = far && piracy::adrift(world, &world.tribes[a]);
                world.stats.piracy.conquests += over as u32;
                record_loss(world, a, b);
                tribute::inherit(world, their_id, my_id);
                tribute::share_spoils(world, b, &levied, party.len());
                let name = world.tribes[b].name.clone();
                crate::honors::conquered(world, my_id, &name);
                absorb(world, a, b, leader, &party, &customs);
                let text = match storm {
                    Some(_) => format!("{opened}{led} of the {attackers} stormed the town of the {attacked} and conquered them"),
                    None if over => format!("{led} and the {attackers} came over the sea and conquered the {attacked}"),
                    None => format!("{led} of the {attackers} conquered the {attacked}"),
                };
                world.chronicle_battle(mark, ChronicleKind::War, 3, my_id, text + &beside, fought);
                outcasts::settle(world, a);
            } else {
                world.stats.conquests_failed += 1;
                let text = match storm {
                    Some(_) => format!("{opened}{led} of the {attackers} stormed the town of the {attacked} and was thrown back"),
                    None => format!("{led} of the {attackers} tried to conquer the {attacked} and failed"),
                };
                world.chronicle_battle(mark, ChronicleKind::War, 3, my_id, text + &beside, fought);
            }
        }
    }
    crate::socii::returned(world, a, sent);
    if won && !matches!(attack, Attack::Conquest) && world.sim(leader).alive {
        tribute::beaten(world, a, b, actual_odds);
    }
    won && world.sim(leader).alive
}

/// Keep the first place someone was called to, even when two allies sent them.
fn battle_roster<'a>(side: &'a [SimId], seen: &mut BTreeSet<SimId>) -> Cow<'a, [SimId]> {
    let Some(repeated) = side.iter().position(|&id| !seen.insert(id)) else { return Cow::Borrowed(side) };
    let mut roster = side[..repeated].to_vec();
    roster.extend(side[repeated + 1..].iter().copied().filter(|&id| seen.insert(id)));
    Cow::Owned(roster)
}

/// Attackers against defenders, both sides as a body. The chance of winning
/// follows each side's combat power (defenders get a home advantage), and
/// both sides take casualties, the losers far more. How bloody it gets depends
/// on how fiercely custom has each side fight (`ferocity`), and `zeal` is how many
/// times as hard each does for its faith. Defenders also fight better behind a
/// palisade and on good `ground`: high up, or over a river (see `Land::high_ground`
/// and `Land::river_line`). Whoever marched a long way there arrives tired.
pub(crate) fn battle(world: &mut World, attackers: &[SimId], defenders: &[SimId], ferocity: (f32, f32), zeal: (f32, f32), (def_fort, ground, at): (f32, f32, Option<usize>), (context, war): (&str, Option<crate::ravages::Battle>)) -> bool {
    let (attackers, defenders) = if hosts::on(world) {
        let mut seen = BTreeSet::new();
        (battle_roster(attackers, &mut seen), battle_roster(defenders, &mut seen))
    } else {
        (Cow::Borrowed(attackers), Cow::Borrowed(defenders))
    };
    let (attackers, defenders) = (attackers.as_ref(), defenders.as_ref());
    let (att_ferocity, def_ferocity) = ferocity;
    let field = herds::ground(world, at);
    let (ridden, ridden_by) = (herds::mounts(world, attackers), herds::mounts(world, defenders));
    // Who leads each side, and how well (see `generals`).
    let led = if crate::generals::on(world) { Some(crate::generals::take_field(world, [attackers, defenders])) } else { None };
    let lead = |k: usize| led.map_or(1.0, |c| crate::generals::lead(world, c[k]));
    let power = |side: &[SimId], mounts: &[Mount]| {
        let each = |(&id, &mount): (&SimId, &Mount)| world.sim(id).combat_power(world) * warbands::formation_bonus(world, id, side) * herds::charge(mount, field) * arms::mounted_archer(world, id, mount) * physique::after_march(world, id, at);
        side.iter().zip(mounts).map(each).sum::<f32>()
    };
    let def_bonus = HOME_ADVANTAGE * fort_multiplier(def_fort) * ground;
    // Those who look for the hall of the brave fight the harder (see `afterlife`).
    let brave = [crate::afterlife::brave(world, attackers), crate::afterlife::brave(world, defenders)];
    let (att, def) = ((power(attackers, &ridden) * zeal.0 * lead(0) * brave[0]).to_the(1.5), (power(defenders, &ridden_by) * def_bonus * zeal.1 * lead(1) * brave[1]).to_the(1.5));
    let won = def <= 0.0 || world.rng.gen_bool((att / (att + def)) as f64);
    crate::afterlife::fought(world, brave, won);
    let any = |mount: Mount| ridden.contains(&mount) || ridden_by.contains(&mount);
    world.stats.nobility.mounted_battles += (any(Mount::Horse) || any(Mount::Chariot) || any(Mount::Cavalry)) as u32;
    if any(Mount::Cavalry) {
        world.stats.arms.charges += 1;
        world.stats.arms.charges_won += (if won { &ridden } else { &ridden_by }).contains(&Mount::Cavalry) as u32;
    }
    world.stats.nobility.chariot_battles += any(Mount::Chariot) as u32;
    // What the beaten fell to, if it was that.
    let charge = vanguard(if won { &ridden } else { &ridden_by }, field);
    let fell = match charge {
        Some(Mount::Chariot) => format!("{context}, run down by chariots"),
        Some(Mount::Cavalry) => format!("{context}, cut down by cavalry"),
        Some(_) => format!("{context}, ridden down by horsemen"),
        None => context.to_string(),
    };
    let (losers, winners) = if won { (defenders, attackers) } else { (attackers, defenders) };
    let (lose_f, win_f) = if won { (def_ferocity, att_ferocity) } else { (att_ferocity, def_ferocity) };
    let (loser_deaths, winner_deaths) = casualties(win_f, lose_f);
    // A good leader gets the beaten away in order.
    let loser_deaths = led.map_or(loser_deaths, |c| loser_deaths * crate::generals::retreat(world, c[won as usize]));
    let mortal = crate::lifetimes::mortal(world);
    if let Some(war) = war {
        war.register(world, attackers, defenders);
    }
    let (losing_side, winning_side) = (war.map(|w| w.casualty(!won)), war.map(|w| w.casualty(won)));
    if hosts::on(world) && !winners.is_empty() && !losers.is_empty() {
        let fighters = losers.len() + winners.len();
        let (winner_weapons, loser_weapons) = (hosts::weapons(world, winners), hosts::weapons(world, losers));
        let tally = &mut world.stats.hosts;
        tally.battles += 1;
        tally.fighters += fighters as u64;
        tally.largest = tally.largest.max(losers.len().max(winners.len()) as u32);
        for (side, deaths, weapons, pursuit, how, campaign) in [
            (losers, loser_deaths, winner_weapons, charge, fell.as_str(), losing_side),
            (winners, winner_deaths, loser_weapons, None, context, winning_side),
        ] {
            for &id in side {
                let more = hosts::battle_lethality(world.sim(id), weapons, pursuit, fighters);
                let chance = (deaths * mortal * warbands::cover(world, id, side) * more).min(0.45);
                world.stats.hosts.lethality += more;
                if world.rng.gen_bool(chance) {
                    world.stats.hosts.deaths += world.sim(id).alive as u32;
                    world.kill_in_battle(id, how.to_string(), campaign);
                }
            }
        }
    } else {
        for &id in losers {
            if world.rng.gen_bool(loser_deaths * mortal * warbands::cover(world, id, losers)) {
                world.kill_in_battle(id, fell.clone(), losing_side);
            }
        }
        for &id in winners {
            if world.rng.gen_bool(winner_deaths * mortal * warbands::cover(world, id, winners)) {
                world.kill_in_battle(id, context.to_string(), winning_side);
            }
        }
    }
    if let Some(led) = led {
        crate::generals::fought(world, led, [attackers, defenders], won);
    }
    warbands::after_battle(world, attackers, defenders, won);
    crate::epithets::fought(world, attackers, defenders, won, context);
    if let Some(war) = war {
        crate::ravages::battle_contact(world, war, attackers, defenders, at);
    }
    won
}

/// What a side makes its charge with, if enough of it is mounted and the ground lets
/// it: chariots where there is any number of them.
fn vanguard(mounts: &[Mount], field: Terrain) -> Option<Mount> {
    let share = |m: Mount| mounts.iter().filter(|&&x| x == m).count() as f32 / mounts.len().max(1) as f32;
    let (horse, chariot, cavalry) = (share(Mount::Horse), share(Mount::Chariot), share(Mount::Cavalry));
    if horse + chariot + cavalry < herds::RIDERS {
        return None;
    }
    if cavalry > horse + chariot {
        return Some(Mount::Cavalry);
    }
    let most = if 3.0 * chariot >= horse { Mount::Chariot } else { Mount::Horse };
    (herds::charge(most, field) > 1.0).then_some(most)
}

/// How a mounted charge settled a battle, to end its story with.
fn rode_down(world: &World, (party, defenders): (&[SimId], &[SimId]), field: Terrain) -> [String; 2] {
    [party, defenders].map(|side| match vanguard(&herds::mounts(world, side), field) {
        Some(Mount::Chariot) => ", as chariots broke the line".to_string(),
        Some(Mount::Cavalry) => ", as cavalry broke the line".to_string(),
        Some(_) => ", as horsemen rode down those who ran".to_string(),
        None => String::new(),
    })
}

/// Chance of death for each fighter on the losing and on the winning side.
fn casualties(winners_ferocity: f32, losers_ferocity: f32) -> (f64, f64) {
    let lost = LOSER_CASUALTIES + PURSUIT_CASUALTIES * winners_ferocity.powi(3) + STAND_CASUALTIES * losers_ferocity;
    let won = WINNER_CASUALTIES + FIERCE_CASUALTIES * (winners_ferocity + losers_ferocity) / 2.0;
    (lost as f64, won as f64)
}

/// Index into the men/women/children counts in the stats.
fn category(sim: &Sim) -> usize {
    if !sim.is_adult() { 2 } else { sim.is_female() as usize }
}

/// The best chance that one of a victim's living adult close relatives in the
/// attacking tribe saves them: the highest kin preference among those
/// relatives. None when the victim has no relative among the attackers.
fn kin_save_chance(world: &World, victim: SimId, attackers: &HashSet<SimId>) -> Option<f64> {
    let mut best: Option<f32> = None;
    for k in social::kin_of(world, victim) {
        if attackers.contains(&k) {
            let care = world.sim(k).t(Trait::KinPreference) / 100.0;
            best = Some(best.map_or(care, |b| b.max(care)));
        }
    }
    best.map(|c| c as f64)
}

/// Fierce raiders don't leave with the loot: they turn on whoever is still in
/// the camp, except those their customs spare or a relative among the raiders
/// saves. The rest get away. Returns whether that was the end of the tribe.
fn massacre(world: &mut World, a: usize, b: usize, target: Option<usize>, party: &[SimId], customs: &Customs) -> bool {
    let excess = ((customs[culture::FEROCITY] - MASSACRE_FEROCITY) / (1.0 - MASSACRE_FEROCITY)).max(0.0);
    let catch = MASSACRE_CATCH * excess * excess;
    if catch <= 0.0 {
        return false;
    }
    let attackers: HashSet<SimId> = world.tribes[a].members.iter().copied().collect();
    let mut left = party.iter().filter(|&&id| world.sim(id).alive).count() * KILLS_PER_RAIDER;
    let mut caught: Vec<SimId> = in_camp(world, b, target).into_iter().filter(|&id| world.sim(id).is_born()).collect();
    caught.shuffle(&mut world.rng);
    for id in caught {
        if left == 0 {
            break;
        }
        let killed = catch * (1.0 - culture::mercy(world.sim(id), customs));
        if world.sim(id).alive && world.rng.gen_bool(killed.clamp(0.0, 1.0) as f64) {
            let saved = match kin_save_chance(world, id, &attackers) {
                Some(chance) => world.rng.gen_bool(chance.clamp(0.0, 1.0)),
                None => false,
            };
            if saved {
                world.stats.saved_by_kin += 1;
            } else {
                let leader = party.first().copied();
                let context = "in a massacre".to_string();
                world.kill_by(id, DeathCause::Massacre, leader, Some(context));
                world.stats.massacred[category(world.sim(id))] += 1;
                left -= 1;
            }
        }
    }
    if world.tribes[b].members.iter().all(|&id| !world.sim(id).alive || !world.sim(id).is_born()) {
        world.stats.tribes_wiped_out += 1;
        let (loser_id, winner_id, month) = (world.tribes[b].id, world.tribes[a].id, world.month);
        if let Some(branch) = world.branch_mut(loser_id) {
            branch.ended = Some((month, Ending::WipedOut(winner_id)));
        }
        return true;
    }
    false
}

/// A successful raid carries off food, tools and garments, and young captives.
/// Food goes into the raid leader's network store and grain into their own
/// granary, where it can serve as seed; goods are
/// shared among the surviving raiders, and captives become the leader's bound clients.
/// Returns the animals driven off.
pub(crate) fn plunder(world: &mut World, a: usize, b: usize, target: Option<usize>, leader: SimId, party: &[SimId]) -> herds::Herd {
    plunder_capped(world, a, b, target, leader, party, None).0
}

/// Same as `plunder`, capped at `food_cap` months of bulky food (when given).
/// Returns the animals driven off and the bulky food carried away.
pub(crate) fn plunder_capped(world: &mut World, a: usize, b: usize, target: Option<usize>, leader: SimId, party: &[SimId], food_cap: Option<f32>) -> (herds::Herd, f32) {
    let raiders = party.iter().filter(|&&id| world.sim(id).alive).count();
    let victims = in_camp(world, b, target);
    // Horses carry it home, and catch up with those who run.
    let fast = herds::riding(world, &party.iter().copied().filter(|&id| world.sim(id).alive).collect::<Vec<_>>());
    let food_taken = carry_off(world, &victims, leader, party, LOOT_SHARE + 0.15 * fast, LOOT_PER_RAIDER * (1.0 + 0.5 * fast), food_cap);
    mining::loot(world, (b, a), raiders, LOOT_SHARE);

    let driven = herds::plunder(world, &victims, party, leader, LOOT_SHARE);
    let goods = strip_goods(world, &victims);
    let goods = warbands::first_pick(world, leader, party, goods);
    hand_out_goods(world, party, goods);

    // Captives: children old enough to walk the distance and young adults,
    // mostly girls and young women.
    let chief = world.tribes[b].chief;
    let max_age = if world.cfg.bondage { crate::unfree::raid_age(world, a, CAPTIVE_MAX_AGE) } else { CAPTIVE_MAX_AGE };
    let (mut women, mut men): (Vec<SimId>, Vec<SimId>) = victims
        .iter()
        .copied()
        .filter(|&id| {
            let s = world.sim(id);
            s.alive && (CAPTIVE_MIN_AGE..max_age).contains(&s.age) && Some(id) != chief
        })
        .partition(|&id| world.sim(id).is_female());
    women.shuffle(&mut world.rng);
    men.shuffle(&mut world.rng);
    let month = world.month;
    let usual = (raiders / RAIDERS_PER_CAPTIVE).min(MAX_CAPTIVES);
    let most = if world.cfg.bondage {
        bondage::most_captives(world, a, raiders, warbands::marches(world, leader, party).is_some(), usual)
    } else {
        usual
    };
    let most = if world.cfg.bondage { crate::unfree::driven_home(world, a, raiders, most) } else { most };
    let female_chance = if world.cfg.bondage { crate::unfree::raid_women(world, a, FEMALE_CAPTIVES) } else { FEMALE_CAPTIVES };
    for _ in 0..most + (fast >= herds::RIDERS && raiders >= RAIDERS_PER_CAPTIVE) as usize {
        let first_women = world.rng.gen_bool(female_chance);
        let captive = match (first_women, women.is_empty(), men.is_empty()) {
            (_, true, true) => break,
            (true, false, _) | (false, false, true) => women.pop(),
            _ => men.pop(),
        }
        .expect("one list is non-empty");
        if world.cfg.bondage {
            // Their own people are always glad to have someone back.
            let theirs = world.sim(captive).captured_from.is_some_and(|(_, t)| t == world.tribes[a].id);
            if !theirs && belief::spares_captive(world, leader, captive) {
                continue;
            }
            if bondage::carry_off(world, b, a, captive, leader) {
                bondage::claim_captive(world, a, captive, leader, party);
            }
            continue;
        }
        let respondent = respondent(world, b, captive);
        let captured_from = respondent.map(|id| (id, world.tribes[b].id));
        herds::leave_behind(world, b, captive);
        crate::household::torn_away(world, a, captive);
        move_sim(world, b, a, captive);
        let s = world.sim_mut(captive);
        s.patron = Some(leader);
        s.bound_until = month + BOND_MONTHS;
        s.captured_from = captured_from;
        warbands::leave(world, captive);
        guilds::leave(world, captive);
        world.stats.captives += 1;
        if world.sim(captive).is_female() {
            world.stats.female_captives += 1;
            if marry_captive(world, a, captive, leader, party) {
                world.stats.captive_wives += 1;
            }
        }
    }
    (driven, food_taken)
}

/// Who answers for someone at home in tribe `b`: their patron, or a parent.
pub(crate) fn respondent(world: &World, b: usize, captive: SimId) -> Option<SimId> {
    let c = world.sim(captive);
    c.patron.into_iter().chain([c.mother, c.father].into_iter().flatten()).find(|&id| {
        let s = world.sim(id);
        s.alive && s.is_adult() && world.tribes[b].members.contains(&id)
    })
}

/// Raiders carry off a share of the victims' food, as much as they can (and within `cap`, if given),
/// and of their coin, which weighs nothing. Returns total bulky food carried away.
pub(crate) fn carry_off(world: &mut World, victims: &[SimId], leader: SimId, party: &[SimId], share: f32, each: f32, cap: Option<f32>) -> f32 {
    let raiders = party.iter().filter(|&&id| world.sim(id).alive).count();
    let limit = cap.map_or(raiders as f32 * each, |c| c.min(raiders as f32 * each)).max(0.0);
    // What is in the ground is safe if they don't find it.
    let open: Vec<f32> = victims.iter().map(|&id| pits::raided(world, id)).collect();
    let available: f32 = victims.iter().zip(&open).map(|(&id, open)| (world.sim(id).store + world.sim(id).grain) * open).sum();
    let take = (available * share).min(limit);
    if available > 0.0 && take > 0.0 {
        let fraction = take / available;
        let mut food = take;
        for (&id, open) in victims.iter().zip(&open) {
            let fraction = fraction * open;
            let s = world.sim_mut(id);
            let (grain, seed) = (s.grain * fraction, s.seed);
            food -= grain;
            s.store *= 1.0 - fraction;
            s.grain -= grain;
            farm::add_grain(world.sim_mut(leader), grain, seed);
        }
        let keeper = crate::household::across_camps(world, leader);
        world.sim_mut(keeper).store += food;
        world.sim_mut(leader).prestige += take * 0.25;
        world.stats.loot += take;
        warbands::give_rings(world, leader, keeper, party, food.max(0.0), take - food.max(0.0));
    }
    let mut total = take;
    let mut rem = (limit - take).max(0.0);
    if world.cfg.household_stores {
        let loot = crate::granary::sack(world, victims, share, rem);
        crate::household::put(world, leader, loot);
        world.stats.loot += loot;
        total += loot;
        rem = (rem - loot).max(0.0);
    }
    guilds::loot(world, victims, leader, party, share);
    // Only share the remaining cap with speculation hoards when an explicit cap was given (preserving land parity).
    total += crate::speculation::plundered(world, victims, crate::household::across_camps(world, leader), raiders, share, cap.map(|_| rem));
    homes::torched(world, victims, world.sim(leader).tribe);
    total
}

/// A warband that won ground takes what it can from the camp nearest to it.
fn field_plunder(world: &mut World, (a, b): (usize, usize), cell: usize, leader: SimId, party: &[SimId]) {
    let camps = world.tribe_population(&world.tribes[b]).map(|s| s.camp).filter(|&c| c != camp::NO_CAMP);
    let nearest = camps.map(|c| (camp::distance(world, cell, c), c)).min().filter(|x| x.0 <= camp::FIELD_REACH);
    if let Some((_, at)) = nearest {
        let victims = in_camp(world, b, Some(at));
        carry_off(world, &victims, leader, party, FIELD_SHARE, FIELD_CARRY, None);
        let raiders = party.iter().filter(|&&id| world.sim(id).alive).count();
        mining::loot(world, (b, a), raiders, FIELD_SHARE);
    }
}

/// The camp a raid falls on: the one with most put by, or on the hoof.
fn camp_raided(world: &World, t: usize) -> Option<usize> {
    if !world.cfg.camps {
        return None;
    }
    world.kept.tribe(world, t, |k| &mut k.raided, || {
        let mut stored: std::collections::BTreeMap<usize, f32> = Default::default();
        for &id in &world.tribes[t].members {
            let s = world.sim(id);
            if s.alive && s.is_born() && s.camp != camp::NO_CAMP {
                *stored.entry(s.camp).or_default() += riches(s);
            }
        }
        stored.into_iter().max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).map(|x| x.0)
    })
}

/// The camp where most of a tribe lives.
pub(crate) fn main_camp(world: &World, t: usize) -> Option<usize> {
    world.kept.tribe(world, t, |k| &mut k.main_camp, || {
        let mut people: Vec<(usize, usize)> = Vec::new();
        for s in world.tribe_population(&world.tribes[t]).filter(|s| s.camp != camp::NO_CAMP) {
            match people.iter_mut().find(|x| x.0 == s.camp) {
                Some(camp) => camp.1 += 1,
                None => people.push((s.camp, 1)),
            }
        }
        people.into_iter().max_by_key(|&(cell, n)| (n, std::cmp::Reverse(cell))).map(|x| x.0)
    })
}

/// Members of a tribe in one camp, or all of them.
fn in_camp(world: &World, t: usize, camp: Option<usize>) -> Vec<SimId> {
    world.tribes[t].members.iter().copied().filter(|&id| camp.is_none_or(|c| world.sim(id).camp == c && !with_the_herds(world, id))).collect()
}

/// Whether someone lives by their animals and drives them off when raiders fall on their camp:
/// herds walk, and those who keep them see riders coming from far off.
fn with_the_herds(world: &World, id: SimId) -> bool {
    world.cfg.herds_flee && world.sim(id).way == HERDERS
}

/// Way of life of those who get the most of their food from their animals (see `diet`).
const HERDERS: u8 = 3;

/// Strip the beaten tribe's goods, one roll per unit in member and artifact order.
/// Captives are still members here, so they lose their share before they move.
fn strip_goods(world: &mut World, victims: &[SimId]) -> Vec<(Artifact, u8)> {
    let mut goods = Vec::new();
    for &id in victims {
        for artifact in Artifact::ALL {
            for _ in 0..world.sim(id).goods[artifact as usize] {
                let rng = if artifact.is_tool() { &mut world.tools_rng } else { &mut world.rng };
                if rng.gen_bool(LOOT_CHANCE) {
                    world.sim_mut(id).goods[artifact as usize] -= 1;
                    goods.push((artifact, 1));
                    world.stats.goods_looted += 1;
                }
            }
        }
    }
    goods
}

/// Share the loot one unit at a time, the leader's people first in party order.
/// Only raiders who survived the battle receive anything.
fn hand_out_goods(world: &mut World, party: &[SimId], goods: Vec<(Artifact, u8)>) {
    let raiders: Vec<SimId> = party.iter().copied().filter(|&id| world.sim(id).alive).collect();
    if raiders.is_empty() {
        return;
    }
    for (next, artifact) in goods.into_iter().flat_map(|(a, n)| std::iter::repeat_n(a, n as usize)).enumerate() {
        let raider = raiders[next % raiders.len()];
        world.sim_mut(raider).goods[artifact as usize] += 1;
    }
}

/// Marriage by capture: a captive woman of age is taken as a wife by a man of
/// the war party who is single or whom custom allows another wife, the leader
/// first. She answers to her husband. Returns whether she was married.
fn marry_captive(world: &mut World, a: usize, captive: SimId, leader: SimId, party: &[SimId]) -> bool {
    let month = world.month;
    if crate::living::is(world, captive) || !world.sim(captive).is_adult() || world.sim(captive).partner.is_some() {
        return false;
    }
    let polygyny = world.tribes[a].customs[culture::POLYGYNY];
    let standing = world.tribes[a].standing.clone();
    let can_marry = |world: &World, id: SimId| {
        let s = world.sim(id);
        s.alive
            && !s.is_female()
            && s.is_adult()
            && !s.is_grieving(month)
            && !crate::living::is(world, id)
            && !social::close_kin(s, world.sim(captive))
            && world.tribes[a].members.contains(&id)
            && (s.partner.is_none() || marriage::may_take_wife(s, polygyny, standing.get(&id).copied().unwrap_or(0.0)))
    };
    let husband = if can_marry(world, leader) {
        Some(leader)
    } else {
        let eligible: Vec<SimId> = party.iter().copied().filter(|&id| can_marry(world, id)).collect();
        eligible.choose(&mut world.rng).copied()
    };
    let Some(husband) = husband else { return false };
    if world.sim(husband).partner.is_some() {
        world.stats.co_wives += 1;
    }
    marriage::marry(world, husband, captive);
    world.stats.most_wives = world.stats.most_wives.max(marriage::wife_count(world.sim(husband)) as u32);
    world.sim_mut(captive).patron = Some(husband);
    true
}

/// The price of freedom falls as a captive's bondage runs out. For a slave, whose
/// bondage doesn't, it is what they would fetch.
fn ransom_price(world: &World, captive: SimId) -> f32 {
    if bondage::is_slave(world.sim(captive)) {
        let holder = world.sim(captive).bond.map_or(captive, |b| b.holder);
        return bondage::fetches(world, captive, holder);
    }
    RANSOM_PER_MONTH * world.sim(captive).bound_until.saturating_sub(world.month) as f32
}

/// Who at home would ask for a captive back: whoever answered for them, then
/// their parents.
fn askers(world: &World, home: usize, captive: SimId) -> Vec<SimId> {
    let c = world.sim(captive);
    let mut out: Vec<SimId> = Vec::new();
    for id in c.captured_from.map(|(id, _)| id).into_iter().chain(c.mother).chain(c.father) {
        let s = world.sim(id);
        if s.alive && s.is_adult() && !s.is_bound(world.month) && world.tribes[home].members.contains(&id) && !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// `asker` buys a captive's freedom from their holder with coin, or food from the
/// store, of the asker's network. The caller has settled that everyone agrees.
fn ransom(world: &mut World, from: usize, home: usize, captive: SimId, asker: SimId) -> bool {
    let payer = crate::household::across_camps(world, asker);
    let Some(holder) = world.sim(captive).patron else { return false };
    let price = ransom_price(world, captive);
    let food = world.sim(payer).store;
    if food + guilds::purse(world, payer) < price {
        return false;
    }
    if worth::on(world) {
        if worth::pay(world, payer, holder, price).is_none() {
            return false;
        }
    } else {
        let coin = guilds::pay_coin(world, payer, holder, price, food);
        world.sim_mut(payer).store -= price - coin;
        crate::household::put(world, holder, price - coin);
    }
    let slave = bondage::is_slave(world.sim(captive));
    if slave {
        bondage::free(world, captive);
    }
    move_sim(world, from, home, captive);
    let s = world.sim_mut(captive);
    s.patron = Some(asker);
    s.bound_until = 0;
    // Moving defaults an old debt; freedom is a new debt to the network, though
    // nobody is bought back only to be held for all of it.
    s.debt += if slave { price * RANSOM_OWED } else { price };
    s.captured_from = None;
    world.stats.ransoms += 1;
    world.stats.ransom_food += price;
    world.shift_relation(world.tribes[from].id, world.tribes[home].id, RANSOM_WARMTH);
    true
}

/// Bound, unmarried captives may be ransomed by whoever answered for them at
/// home or by a parent. The food is their network's, so its head must agree
/// too. Candidates are fixed before any of them move.
pub(crate) fn ransoms(world: &mut World) {
    let month = world.month;
    let candidates: Vec<(usize, SimId)> = world
        .tribes
        .iter()
        .enumerate()
        .flat_map(|(t, tribe)| {
            let bound: Vec<SimId> = tribe
                .members
                .iter()
                .copied()
                .filter(|&id| {
                    let s = &world.sims[id as usize];
                    let kept = s.concubine_of.is_some() || s.bond.is_some_and(|b| b.kind != bondage::Kind::Slave);
                    s.alive && s.is_bound(month) && s.captured_from.is_some() && s.partner.is_none() && !kept
                })
                .collect();
            bound.into_iter().map(move |id| (t, id))
        })
        .collect();
    for (from, captive) in candidates {
        let Some((_, home_id)) = world.sim(captive).captured_from else { continue };
        let Some(home) = world.tribe_index(home_id) else { continue };
        let Some(holder) = world.sim(captive).patron else { continue };
        for asker in askers(world, home, captive) {
            let head = crate::household::across_camps(world, asker);
            if world.sim(head).store + guilds::purse(world, head) < ransom_price(world, captive) {
                continue;
            }
            let weight = if social::close_kin(world.sim(asker), world.sim(captive)) {
                1.0
            } else {
                world.sim(captive).t(Trait::Loyalty) / 100.0
            };
            if world.rng.gen_bool(RANSOM_OFFER * weight as f64)
                && (head == asker || world.rng.gen_bool(social::generosity_chance(world.sim(head), world.sim(asker))))
                && world.rng.gen_bool(social::generosity_chance(world.sim(holder), world.sim(captive)) * bondage::takes_ransom(world, from))
                && ransom(world, from, home, captive, asker)
            {
                break;
            }
        }
    }
}

/// Conquest: the victors take the land and decide by custom which of the
/// defeated men, women and children live. The survivors are absorbed: their
/// chief and faction leaders become the conqueror's clients (vassals), nursing
/// a grievance, and women without a husband may be taken as wives.
pub(crate) fn absorb(world: &mut World, a: usize, b: usize, conqueror: SimId, party: &[SimId], customs: &Customs) {
    // Count the fallen seat's heap before it goes in with the victors' food.
    let mut granary = 0.0;
    if world.cfg.household_stores {
        let lost = &world.tribes[b];
        if crate::privy::on(world) && let Some(chief) = lost.chief.or_else(|| world.vaults.get(&lost.id).map(|v| v.by)) {
            granary = lost.granaries.get(&granary::site(world, chief)).map_or(0.0, |g| g.food);
        }
        world.tribes[b].granaries.values_mut().for_each(|g| g.keeper = conqueror);
        granary::hand_over(world, b, a, |_| true);
    }
    crate::realms::province(world, a, b, true);
    // Tributaries in the party can save relatives too, if they lived.
    let attackers: HashSet<SimId> = world.tribes[a].members.iter().chain(party).copied().collect();
    for id in world.tribes[b].members.clone() {
        let s = world.sim(id);
        if !s.alive || !s.is_born() {
            continue;
        }
        let (who, mercy) = (category(s), culture::mercy(s, customs));
        if world.rng.gen_bool(mercy.clamp(0.0, 1.0) as f64) {
            world.stats.conquest_spared[who] += 1;
        } else {
            let saved = match kin_save_chance(world, id, &attackers) {
                Some(chance) => world.rng.gen_bool(chance.clamp(0.0, 1.0)),
                None => false,
            };
            if saved {
                world.stats.saved_by_kin += 1;
                world.stats.conquest_spared[who] += 1;
            } else {
                let context = "after the conquest".to_string();
                world.kill_by(id, DeathCause::Massacre, Some(conqueror), Some(context));
                world.stats.conquest_killed[who] += 1;
            }
        }
    }
    // Bury the dead (of battle too) before the survivors move: widows, heirs,
    // the unborn, and a dead chief's seat.
    world.activate(b);
    life::handle_deaths(world);
    let loser_chief = world.tribe.chief;
    politics::end_reign(world);
    let seat = world.tribe.id;
    crate::privy::fell(world, seat, conqueror, granary);
    world.activate(b);

    let spoken = world.tribes[b].language.clone();
    tongue::remember(world, &spoken);
    mining::take_all(world, b, a, true);
    let members = std::mem::take(&mut world.tribes[b].members);
    warbands::conquered(world, &members);
    guilds::conquered(world, &members);
    let (loser_id, winner_id, month) = (world.tribes[b].id, world.tribes[a].id, world.month);
    if let Some(branch) = world.branch_mut(loser_id) {
        branch.ended = Some((month, Ending::Conquered(winner_id)));
    }
    crate::epithets::conquered(world, world.tribes[a].chief);
    for &id in &members {
        let s = world.sim(id);
        if s.is_adult() && (s.patron.is_none() || Some(id) == loser_chief) {
            let s = world.sim_mut(id);
            s.patron = Some(conqueror);
            s.grievance = 1.0;
        }
    }
    world.tribes[a].members.extend(&members);
    let cells = std::mem::take(&mut world.tribes[b].cells);
    let id = world.tribes[a].id;
    for &c in &cells {
        world.land.owner[c] = id;
    }
    world.tribes[a].cells.extend(&cells);
    writing::void_titles(world, &members);
    for c in cells {
        belief::taken(world, a, b, c);
    }
    if world.cfg.bondage {
        bondage::conquered(world, a, &members, loser_chief, conqueror, party, customs);
    }
    for id in members {
        if world.sim(id).bond.is_some() {
            let holder = world.sim(id).patron.unwrap_or(conqueror);
            bondage::claim_captive(world, a, id, holder, party);
        } else if world.sim(id).is_female() && marry_captive(world, a, id, conqueror, party) {
            world.stats.conquest_wives += 1;
        }
    }
}

/// Move one sim (and an unborn child) from tribe `from` to tribe `to`.
/// Ties to those left behind lapse; debts left behind are defaults. Whoever goes
/// of their own accord settles up first (`writing::settle_up`); captives can't.
pub(crate) fn move_sim(world: &mut World, from: usize, to: usize, id: SimId) {
    let mut moving = vec![id];
    moving.extend(world.sim(id).carrying);
    world.tribes[from].members.retain(|m| !moving.contains(m));
    world.tribes[to].members.extend(&moving);
    specialists::release(world, id);
    for p in marriage::spouses(world.sim(id)) {
        if !world.tribes[to].members.contains(&p) {
            marriage::unpair(world, id, p);
        }
    }
    let month = world.month;
    let s = world.sim_mut(id);
    s.patron = None;
    s.grievance = 0.0;
    s.settled_until = month + SETTLE_MONTHS;
    let debt = std::mem::take(&mut s.debt);
    world.stats.defaulted += debt;
    if world.cfg.household_stores {
        return;
    }
    // A head leaving their network leaves its store with their strongest
    // follower. Someone nobody follows takes their own food along.
    let successor = world.tribes[from]
        .members
        .iter()
        .copied()
        .filter(|&m| world.sim(m).alive && world.sim(m).is_adult() && world.sim(m).patron == Some(id))
        .max_by(|&x, &y| world.sim(x).combat_power(world).total_cmp(&world.sim(y).combat_power(world)));
    if let Some(successor) = successor {
        let store = std::mem::take(&mut world.sim_mut(id).store);
        world.sim_mut(successor).store += store;
    }
}

fn single_adults(world: &World, t: usize, female: bool) -> Vec<SimId> {
    let month = world.month;
    world.tribes[t]
        .members
        .iter()
        .copied()
        .filter(|&id| {
            let s = world.sim(id);
            s.alive
                && s.is_adult()
                && s.is_female() == female
                && !crate::living::is(world, id)
                && s.partner.is_none()
                && !s.is_grieving(month)
                && !s.is_bound(month)
                && world.tribes[t].chief != Some(id)
        })
        .collect()
}

/// Neighbouring tribes on speaking terms sometimes arrange a match across the
/// border. One spouse moves to the other's tribe, and the tribes grow closer.
fn intermarriage(world: &mut World) {
    for a in 0..world.tribes.len() {
        let my_id = world.tribes[a].id;
        for their_id in world.neighbouring_tribes(&world.tribes[a].cells, my_id) {
            if their_id < my_id || world.relation(my_id, their_id) < EXOGAMY_MIN_RELATION {
                continue;
            }
            let Some(b) = world.tribe_index(their_id) else { continue };
            if !world.rng.gen_bool(EXOGAMY_RATE) {
                continue;
            }
            let (men_from, women_from) = if world.rng.gen_bool(0.5) { (a, b) } else { (b, a) };
            let (Some(&man), Some(&woman)) = (
                single_adults(world, men_from, false).choose(&mut world.rng),
                single_adults(world, women_from, true).choose(&mut world.rng),
            ) else {
                continue;
            };
            if !life::wants_to_approach(world.sim(man), world.sim(woman)) || !life::accepts(world.sim(woman), world.sim(man)) || !belief::would_wed(world, man, woman) {
                continue;
            }
            // Either spouse may be the one to move.
            if world.rng.gen_bool(0.5) {
                writing::settle_up(world, women_from, woman);
                move_sim(world, women_from, men_from, woman);
                exchange::keep_ties(world, woman, women_from);
            } else {
                writing::settle_up(world, men_from, man);
                move_sim(world, men_from, women_from, man);
                exchange::keep_ties(world, man, men_from);
            }
            marriage::marry(world, man, woman);
            world.shift_relation(my_id, their_id, MARRIAGE_WARMTH);
            world.stats.intermarriages += 1;
        }
    }
}

/// Hungry households may leave for a friendly neighbour with more food to go round.
fn emigration(world: &mut World) {
    for a in 0..world.tribes.len() {
        let my_id = world.tribes[a].id;
        let density = |world: &World, t: usize| {
            born_count(world, t) as f32 / world.land.capacity_of(&world.tribes[t].cells).max(0.01)
        };
        let here = density(world, a);
        let refuges: Vec<usize> = world
            .neighbouring_tribes(&world.tribes[a].cells, my_id)
            .into_iter()
            .filter(|&id| world.relation(my_id, id) >= 0.0)
            .filter_map(|id| world.tribe_index(id))
            .filter(|&b| density(world, b) < here * REFUGE_DENSITY)
            .collect();
        if refuges.is_empty() {
            continue;
        }
        let month = world.month;
        let chief = world.tribes[a].chief;
        let hungry: Vec<SimId> = world.tribes[a]
            .members
            .iter()
            .copied()
            .filter(|&id| {
                let s = world.sim(id);
                s.alive
                    && s.is_adult()
                    && s.starvation > EMIGRATION_HUNGER
                    && !s.is_bound(month)
                    && month >= s.settled_until
                    && Some(id) != chief
                    && !crate::living::is(world, id)
            })
            .collect();
        for adult in hungry {
            if !world.tribes[a].members.contains(&adult) || !world.rng.gen_bool(EMIGRATION_RATE) {
                continue;
            }
            let b = *refuges.choose(&mut world.rng).expect("non-empty");
            let b = nobility::haven_among(world, a, &refuges).unwrap_or(b);
            let Some(sponsor) = find_sponsor(world, b) else {
                world.stats.refused += 1;
                continue;
            };
            let household = household(world, a, adult);
            world.stats.emigrants += household.len() as u32;
            nobility::arrived(world, a, b, household.len());
            resettle_household(world, a, b, &household, sponsor);
        }
    }
}

/// A household moves to another tribe together, its adults as clients of
/// whoever sponsors them there.
pub(crate) fn move_household(world: &mut World, a: usize, b: usize, household: &[SimId], sponsor: SimId) {
    let couples = marriage::couples_among(world, household);
    // While they still all answer to whoever they owe.
    for &id in household {
        writing::settle_up(world, a, id);
    }
    for &id in household {
        move_sim(world, a, b, id);
    }
    // The last to leave a camp take over what is in its granary.
    if world.cfg.household_stores && !world.tribes[a].granaries.is_empty() {
        let theirs = granary::whole_camps(world, household, &world.tribes[a].members);
        granary::hand_over(world, a, b, |c| theirs.contains(&c));
    }
    // Moving one by one parts couples for a moment; they are together again.
    for (man, wife) in couples {
        marriage::marry(world, man, wife);
    }
    for &id in household {
        if world.sims[id as usize].is_adult() {
            exchange::keep_ties(world, id, a);
        }
    }
    for &id in household {
        if id != sponsor && world.sims[id as usize].is_adult() {
            social::change_patron(world, id, Some(sponsor));
        }
    }
}

/// A household seeking shelter after hunger, exile or displacement.
pub(crate) fn resettle_household(world: &mut World, a: usize, b: usize, household: &[SimId], sponsor: SimId) {
    move_household(world, a, b, household, sponsor);
    if crate::ravages::on(world) {
        crate::ravages::arrived(world, household, b, sponsor);
    }
}

/// A band too small to go on asks its neighbours to take it in, closest
/// relatives and best friends first. It brings its land and its dead along.
/// Outcasts ask too, though not those who drove them out while the chief who
/// did still leads.
fn join_neighbours(world: &mut World) {
    for a in 0..world.tribes.len() {
        let adults = world.tribe_population(&world.tribes[a]).filter(|s| s.is_adult()).count();
        let outcast = world.tribes[a].outcast.is_some();
        if world.tribes[a].members.is_empty() || adults >= VIABLE || !(world.cfg.joining || outcast) || bandits::thriving(world, a) {
            continue;
        }
        if !world.rng.gen_bool(JOIN_RATE * (1.0 - adults as f64 / VIABLE as f64)) {
            continue;
        }
        let id = world.tribes[a].id;
        let mut hosts: Vec<(usize, f32)> = world
            .neighbouring_tribes(&world.tribes[a].cells, id)
            .into_iter()
            .filter(|&o| world.relation(id, o) >= 0.0)
            .filter_map(|o| world.tribe_index(o).map(|b| (b, relatedness(world, a, b), world.relation(id, o))))
            .filter(|&(b, ..)| !world.tribes[b].members.is_empty())
            .map(|(b, kin, friends)| (b, kin + friends))
            .collect();
        hosts.sort_by(|x, y| y.1.total_cmp(&x.1));
        for (b, _) in hosts {
            if let Some(sponsor) = welcome(world, a, b) {
                take_in(world, a, b, sponsor, false);
                break;
            }
        }
    }
}

/// Whether tribe `b` takes in band `a`: someone must speak for them and the
/// chief agree. Strangers get no more of a welcome than any refugee; relatives
/// do, the more so among people who care for kin.
fn welcome(world: &mut World, a: usize, b: usize) -> Option<SimId> {
    let kin = relatedness(world, a, b);
    let open = |world: &World, id: SimId| {
        let s = world.sim(id);
        let fond = kin * (0.5 + 0.5 * s.t(Trait::KinPreference) / 100.0);
        (openness(world, id) + fond as f64).clamp(0.0, 1.0)
    };
    let hosts: Vec<SimId> =
        world.tribe_population(&world.tribes[b]).filter(|s| s.is_adult() && !s.is_bound(world.month)).map(|s| s.id).collect();
    let sponsor = *hosts.choose(&mut world.rng)?;
    let chief = world.tribes[b].chief.filter(|&c| c != sponsor);
    for id in [Some(sponsor), chief].into_iter().flatten() {
        let chance = open(world, id);
        if !world.rng.gen_bool(chance) {
            return None;
        }
    }
    Some(sponsor)
}

/// The whole of band `a` moves in with tribe `b`, its leaders as clients of
/// whoever spoke for them. What was theirs stays behind, except the food in
/// their granaries: that is the hosts' now. If they brought their land, it stands where it
/// did. Outcasts have none to bring, and on their way to the hosts' ground they carry
/// what they can and leave the rest (see `granary::fetch`).
pub(crate) fn move_in(world: &mut World, a: usize, b: usize, sponsor: SimId) {
    let (from, month) = (world.tribes[a].id, world.month);
    let chief = world.tribes[a].chief.take();
    if chief.is_some() {
        let since = world.tribes[a].chief_since;
        let regime = world.tribes[a].state.regime as usize;
        world.stats.guards.ends[regime][crate::guards::End::Left as usize] += 1;
        world.stats.guards.months[regime] += (month - since) as u64;
        world.stats.reigns.push(month - since);
        if let Some(r) = world.reigns.iter_mut().rev().find(|r| r.0 == from) {
            r.3 = r.3.or(Some(month));
        }
    }
    mining::take_all(world, a, b, false);
    granary::hand_over(world, a, b, |_| true);
    let members = std::mem::take(&mut world.tribes[a].members);
    // Before they are anybody's clients.
    if let Some(chief) = chief {
        crate::privy::leaves_to(world, from, &members, chief);
    }
    crate::privy::share_out(world, from, &members);
    for &id in &members {
        let s = world.sim(id);
        if s.alive && s.is_adult() && s.patron.is_none() {
            social::change_patron(world, id, Some(sponsor));
        }
        world.sim_mut(id).settled_until = month + SETTLE_MONTHS;
    }
    world.tribes[b].members.extend(members);
}

/// Tribe `b` takes in band `a`, with its land and its dead if it had any.
pub(crate) fn take_in(world: &mut World, a: usize, b: usize, sponsor: SimId, province: bool) {
    let (from, to, month) = (world.tribes[a].id, world.tribes[b].id, world.month);
    let n = world.tribe_population(&world.tribes[a]).count();
    let outcast = world.tribes[a].outcast;
    let newcomers = (!province && crate::ravages::on(world)).then(|| world.tribes[a].members.clone());
    crate::realms::inherit(world, b, a);
    move_in(world, a, b, sponsor);
    if let Some(newcomers) = newcomers {
        crate::ravages::arrived(world, &newcomers, b, sponsor);
    }
    if let Some(outcast) = outcast {
        world.stats.outcasts_let_in += n as u32;
        let who = if n == 1 { "An outcast".to_string() } else { format!("{n} outcasts") };
        let text = if outcast.from == to {
            world.stats.outcasts_home += n as u32;
            format!("{who} came home to the {}", people(to))
        } else {
            format!("{who}, driven out by the {}, found a home among the {}", people(outcast.from), people(to))
        };
        world.chronicle(ChronicleKind::Tribe, 1, to, text);
        return;
    }
    let spoken = world.tribes[a].language.clone();
    tongue::remember(world, &spoken);
    let cells = std::mem::take(&mut world.tribes[a].cells);
    for &c in &cells {
        world.land.owner[c] = to;
    }
    // What the joiners had written down means nothing here.
    let holders: Vec<SimId> = world.tribes[b].members.iter().copied().filter(|&m| world.sim(m).fields.iter().any(|f| cells.contains(&f.cell))).collect();
    writing::void_titles(world, &holders);
    world.tribes[b].cells.extend(cells);
    ancestors::merge(world, from, to);
    if let Some(branch) = world.branch_mut(from) {
        branch.ended = Some((month, Ending::Joined(to)));
    }
    if province {
        return;
    }
    world.stats.bands_joined += 1;
    world.stats.joiners += n as u32;
    let text = format!("The {}, only {n} left, joined the {}", people(from), people(to));
    // The end of a people that never came to much is a matter for the two.
    let great = world.branch_mut(from).is_some_and(|b| b.peak >= GREAT);
    world.chronicle(ChronicleKind::Tribe, 2 + great as u8, to, text);
}

/// People driven out by their chief look for a neighbouring tribe that will
/// take in their household. If none will, they go into the wild (see
/// `outcasts`); without that, the family stays and the exile dies alone.
pub(crate) fn exile(world: &mut World) {
    for (id, tribe) in std::mem::take(&mut world.exiles) {
        let home = if crate::heresies::on(world) { crate::heresies::exile_home(world, id) } else { None };
        // They may have died, been carried off or left since.
        let Some(a) = world.tribe_index(tribe) else { continue };
        if !world.sim(id).alive || !world.tribes[a].members.contains(&id) || world.tribes[a].chief == Some(id) {
            continue;
        }
        missions::driven_out(world, a, id);
        let mut hosts = world.neighbouring_tribes(&world.tribes[a].cells, tribe);
        hosts.shuffle(&mut world.rng);
        let near: Vec<usize> = hosts.iter().filter_map(|&h| world.tribe_index(h)).collect();
        // They have had enough of being told what to do.
        if let Some(haven) = nobility::haven_among(world, a, &near).map(|b| world.tribes[b].id) {
            hosts.sort_by_key(|&h| h != haven);
        }
        let mut home = home.and_then(|b| crate::heresies::return_home(world, a, b, id));
        for host in hosts {
            if home.is_some() {
                break;
            }
            let Some(b) = world.tribe_index(host) else { continue };
            if let Some(sponsor) = find_sponsor(world, b) {
                home = Some((b, sponsor));
                break;
            }
        }
        if let Some((b, sponsor)) = home {
            let household = household(world, a, id);
            farm::leave_behind(world, a, &household);
            nobility::arrived(world, a, b, household.len());
            resettle_household(world, a, b, &household, sponsor);
            world.stats.exiles_taken_in += 1;
        } else if world.cfg.outcasts {
            outcasts::cast_out(world, a, id);
        } else {
            let possessive = if world.sim(id).is_female() { "her" } else { "his" };
            world.kill_by(id, DeathCause::Punishment, None, Some(format!("alone in exile, driven out by {possessive} own people")));
            world.stats.exiles_lost += 1;
        }
    }
}

/// Whether a sim would take in strangers: generous, and not partial to kin.
pub(crate) fn openness(world: &World, id: SimId) -> f64 {
    let s = world.sim(id);
    (s.t(Trait::Generosity) / 100.0 * (1.0 - s.t(Trait::KinPreference) / 100.0)) as f64
}

/// Refugees are let in only if someone in the host tribe agrees to sponsor them,
/// and its chief, if it has one, doesn't turn them away. Both choices come from
/// the hosts' genes: an open, generous band takes most comers, a clannish one few.
pub(crate) fn find_sponsor(world: &mut World, b: usize) -> Option<SimId> {
    let month = world.month;
    let tribe = &world.tribes[b];
    let candidates: Vec<SimId> = tribe
        .members
        .iter()
        .copied()
        .filter(|&id| {
            let s = world.sim(id);
            s.alive && s.is_adult() && !s.is_bound(month)
        })
        .collect();
    let chief = tribe.chief;
    let sponsor = *candidates.choose(&mut world.rng)?;
    if !world.rng.gen_bool(openness(world, sponsor).clamp(0.0, 1.0)) {
        return None;
    }
    if let Some(c) = chief
        && c != sponsor
        && !world.rng.gen_bool(openness(world, c).clamp(0.0, 1.0))
    {
        return None;
    }
    Some(sponsor)
}

/// An adult, their spouses (a whole polygynous household), and the children
/// who go with them. A chief stays behind.
pub(crate) fn household(world: &World, t: usize, adult: SimId) -> Vec<SimId> {
    let members = &world.tribes[t].members;
    let mut out = vec![adult];
    let mut waiting = Vec::new();
    let mut i = 0;
    while i < out.len() {
        for p in marriage::spouses(world.sim(out[i])) {
            if !members.contains(&p) || world.tribes[t].chief == Some(p) || out.contains(&p) {
                continue;
            }
            // A later wife may hold an earlier one for debt.
            if world.cfg.bonds_hold && let Some(b) = world.sim(p).bond && !out.contains(&b.holder) {
                waiting.push((p, b.holder));
            } else {
                out.push(p);
            }
        }
        // A man takes his concubines along.
        for &c in &world.sim(out[i]).concubines {
            if members.contains(&c) && !out.contains(&c) {
                out.push(c);
            }
        }
        waiting.retain(|&(p, holder)| {
            if !out.contains(&holder) {
                return true;
            }
            if !out.contains(&p) {
                out.push(p);
            }
            false
        });
        i += 1;
    }
    for &m in members {
        let s = world.sim(m);
        // A child who is owned goes only with whoever holds them.
        let theirs = s.bond.is_none_or(|b| out.contains(&b.holder));
        if theirs && s.alive && s.is_born() && !s.is_adult() && (s.mother.is_some_and(|x| out.contains(&x)) || s.father.is_some_and(|x| out.contains(&x))) {
            out.push(m);
        }
    }
    out
}



#[cfg(test)]
mod tests {
    use super::*;
    use crate::food;
    use crate::politics::ElectionMethod;
    use crate::world::Config;

    /// Two tribes of 10: tribe 0 crammed onto the best parcel, tribe 1 holding all the rest.
    fn two_tribes() -> World {
        let cfg = Config { challenges: true, ..Config::bare() };
        let mut w = World::new(cfg, 7);
        let home = w.tribes[0].cells[0];
        let mut other = Tribe::new(1, ElectionMethod::Tournament);
        other.members = w.tribes[0].members.split_off(10);
        w.tribes[0].cells = vec![home];
        for c in 0..w.land.len() {
            w.land.owner[c] = if c == home { 0 } else { 1 };
            if c != home {
                other.cells.push(c);
            }
        }
        w.tribes.push(other);
        w
    }

    #[test]
    fn a_held_spouse_stays_with_their_holder() {
        for holds in [false, true] {
            let mut w = two_tribes();
            w.cfg.bonds_hold = holds;
            let m = w.tribes[0].members.clone();
            for &id in &m {
                let s = w.sim_mut(id);
                s.age = 400;
                s.partner = None;
                s.wives.clear();
            }
            let man = *m.iter().find(|&&id| !w.sim(id).is_female()).unwrap();
            let woman = *m.iter().find(|&&id| w.sim(id).is_female()).unwrap();
            let holder = *m.iter().find(|&&id| id != woman && w.sim(id).is_female()).unwrap();
            marriage::marry(&mut w, man, woman);
            assert!(crate::bondage::bind(&mut w, woman, holder, crate::bondage::Kind::Debt, 5.0));
            assert_eq!(household(&w, 0, man).contains(&woman), !holds);
            marriage::marry(&mut w, man, holder);
            assert!(household(&w, 0, man).contains(&woman));
        }
    }

    #[test]
    fn a_people_keeps_the_parcel_it_camps_on() {
        let dropped = |keep: bool| {
            (0..40).filter(|&seed| {
                let cfg = Config { grid: 8, starting_population: 10, ..Config::bare() };
                let mut w = World::new(cfg, seed);
                w.cfg.keep_camp = keep;
                w.month = 12;
                let outfit = tech::outfit(&w, &w.tribes[0]);
                let mut cells = w.tribes[0].cells.clone();
                if cells.len() < 2 {
                    return false;
                }
                cells.sort_by(|&a, &b| w.land.appeal(a, outfit).total_cmp(&w.land.appeal(b, outfit)));
                let poor = cells[0];
                for id in w.tribes[0].members.clone() {
                    w.sim_mut(id).camp = poor;
                }
                expand_and_shift(&mut w);
                !w.tribes[0].cells.contains(&poor)
            }).count()
        };
        assert_eq!(dropped(true), 0);
        assert!(dropped(false) > 0, "the test never shifts land");
    }

    fn campaign_fixture(camps: bool) -> (Box<World>, Vec<SimId>, Vec<SimId>) {
        let cfg = Config { war_ravages: true, disease: true, camps, grid: 6, founding_tribes: if camps { 2 } else { 3 },
            starting_population: 32, ..Config::bare() };
        let mut w = Box::new(World::new(cfg, 11));
        let a = w.tribes[0].members.clone();
        let b = w.tribes[1].members.clone();
        for (t, members) in [&a, &b].into_iter().enumerate() {
            let cell = if camps { w.tribes[t].cells[0] } else { camp::NO_CAMP };
            for &id in members {
                let s = w.sim_mut(id);
                s.age = 600;
                s.camp = cell;
                s.partner = None;
                s.children.clear();
                s.store = 0.0;
                s.grain = 0.0;
                s.starvation = 0.0;
                s.role = Some(specialists::Role::Fighter);
                s.patron = (t == 0 && id != a[0]).then_some(a[0]);
                for trait_ in [Trait::Strength, Trait::Dexterity, Trait::Constitution] {
                    s.traits.set(trait_, if t == 0 { 95.0 } else { 25.0 });
                }
            }
        }
        (w, a, b)
    }

    fn muster_for_raid(world: &mut World, leader: SimId, ferocity: f32) -> (Plan, Vec<SimId>) {
        // As in a normal month, illness has already kept people from work and war.
        for t in 0..2 {
            world.activate(t);
            life::set_labour(world);
            world.activate(t);
        }
        let mut customs = world.tribes[0].customs;
        customs[culture::FEROCITY] = ferocity;
        for spare in [culture::SPARE_MEN, culture::SPARE_WOMEN, culture::SPARE_CHILDREN] {
            customs[spare] = 1.0;
        }
        let plan = Plan {
            a: 0, b: 1, attack: Attack::Raid, leader, customs, their_ferocity: 0.0,
            related: 0.0, ours: defence(world, 0), theirs: defence(world, 1),
            resisted: resolve(&customs, false), storm: None,
        };
        world.activate(0);
        let factions = Factions::build(world);
        let pos = factions.adults.iter().position(|&id| id == leader).unwrap();
        let party = muster(world, &factions, pos, plan.attack);
        factions.release(world);
        world.activate(0);
        (plan, party)
    }

    #[test]
    fn graves_strengthen_defence_without_weakening_the_marching_levy() {
        let mut w = two_tribes();
        w.cfg.ancestors = true;
        w.cfg.advanced_tech = true;
        let home = w.tribes[0].cells[0];
        let members = w.tribes[0].members.clone();
        for &id in &members {
            let s = w.sim_mut(id);
            s.age = ages::ADULT;
            s.camp = home;
        }
        w.learn(members[0], tech::with(&[tech::Tech::Writing, tech::Tech::Bureaucracy]));
        w.tribes[0].records = 1.0;
        w.tribes[0].state.regime = statecraft::Regime::Council;
        w.tribes[0].cohesion = 1.0;
        w.tribes[0].customs[culture::ANCESTORS] = 1.0;
        w.land.roots[home] = vec![ancestors::Roots { tribe: w.tribes[0].id, dead: 1_000.0 }];
        assert!(ancestors::stand(hold_of_camps(&w, 0)) > 1.4);
        let militia = militia(&w, 0).0;
        let before = band(&w, 0, defence(&w, 0)) / militia;
        w.cfg.war_scale = true;
        let after = band(&w, 0, defence(&w, 0)) / militia;
        assert!((before - 0.80).abs() < 1e-5 && (after - 0.92).abs() < 1e-5, "{before} to {after}");
    }

    #[test]
    fn a_soldier_stays_home_when_a_rival_patron_calls() {
        use crate::armies::{Army, Post, Soldier};
        let mut w = World::new(Config::bare(), 5);
        w.activate(0);
        let [chief, rival, soldier] = w.tribe.members[..3].try_into().unwrap();
        w.tribe.chief = Some(chief);
        for id in [chief, rival, soldier] {
            let s = w.sim_mut(id);
            (s.age, s.patron, s.sits_out) = (ages::ADULT, None, false);
        }
        w.tribe.cohesion = 1.0;
        w.sim_mut(soldier).traits.set(Trait::Loyalty, 100.0);
        w.sim_mut(soldier).patron = Some(rival);
        w.sim_mut(soldier).role = Some(specialists::Role::Fighter);
        w.armies.push(Army { serves: w.tribe.id, since: 0, unpaid: 0,
            soldiers: vec![Soldier { id: soldier, since: 0, post: Post::Soldier }] });
        let f = Factions::build(&mut w);
        let leader = f.pos_of(rival).unwrap();
        assert!(muster(&mut w, &f, leader, Attack::Raid).contains(&soldier));
        w.cfg.rulers_army = true;
        for attack in [Attack::Raid, Attack::Conquest] {
            assert!(!muster(&mut w, &f, leader, attack).contains(&soldier));
        }
    }

    #[test]
    fn an_organized_chief_can_muster_raiders_outside_their_following() {
        let mut w = World::new(Config { starting_population: 128, advanced_tech: true, ..Config::bare() }, 5);
        w.activate(0);
        let adults = w.tribe.members.clone();
        let chief = adults[0];
        w.tribe.chief = Some(chief);
        w.tribe.records = 1.0;
        w.tribe.state.regime = statecraft::Regime::Council;
        w.tribe.customs[culture::DIVISION] = 0.0;
        for &id in &adults {
            let s = w.sim_mut(id);
            (s.age, s.patron, s.sits_out) = (ages::ADULT, None, false);
        }
        w.sim_mut(adults[1]).role = Some(specialists::Role::Priest);
        w.sim_mut(adults[2]).sits_out = true;
        w.learn(chief, tech::with(&[tech::Tech::Writing, tech::Tech::Bureaucracy, tech::Tech::Coinage]));
        let f = Factions::build(&mut w);
        let leader = f.pos_of(chief).unwrap();
        let stream = w.hosts_rng.clone();
        assert_eq!(muster(&mut w, &f, leader, Attack::Raid), [chief]);
        assert!(w.hosts_rng == stream);
        w.cfg.war_scale = true;
        let party = muster(&mut w, &f, leader, Attack::Raid);
        assert_eq!(party[0], chief);
        assert!(party.len() > 1 && party[1..].iter().all(|id| adults[3..].contains(id)), "{party:?}");
    }

    #[test]
    fn a_normally_mustered_army_carries_existing_strains_between_camps() {
        use crate::disease::{self, Source, Strain};

        for from_home in [true, false] {
            let (mut w, a, b) = campaign_fixture(true);
            w.strains.push(Strain { catching: 1.0, deadly: 0.0 });
            let (sources, origin) = if from_home { (&a[1..9], w.tribes[0].id) } else { (&b[..12], w.tribes[1].id) };
            let civilians = &a[9..15];
            for &id in civilians {
                w.sim_mut(id).role = Some(specialists::Role::Priest);
            }
            for &id in sources {
                disease::begin(&mut w, id, origin, 0, Source::Game);
            }
            let (plan, party) = muster_for_raid(&mut w, a[0], 0.0);
            assert!(party.len() >= 10);
            assert!(sources.iter().all(|id| !party.contains(id) && w.sim(*id).sits_out));
            assert!(party.iter().all(|&id| w.sim(id).sick.is_none()));
            march(&mut w, plan, party.clone());

            assert!(party.iter().any(|&id| w.sim(id).sick == Some(0)), "healthy marchers caught an existing strain");
            assert!(w.ravages.tally.war_infections > 0);
            if from_home {
                assert!(b.iter().any(|&id| w.sim(id).sick == Some(0)), "home strain reached the enemy camp");
            } else {
                assert!(civilians.iter().all(|&id| w.sim(id).sick.is_none()));
                disease::disease_stage(&mut w);
                assert!(civilians.iter().any(|&id| w.sim(id).sick == Some(0)), "returning marchers exposed people left at home");
            }
        }
    }

    #[test]
    fn marchers_without_camps_catch_strains_of_the_peoples_they_actually_meet() {
        use crate::disease::{self, Source, Strain};

        let (mut w, a, b) = campaign_fixture(false);
        let third = w.tribes[2].members.clone();
        let home = w.tribes[0].id;
        let strangers = w.tribes[2].id;
        w.strains.extend([Strain { catching: 0.8, deadly: 0.0 }; 2]);
        for &id in &third[..12] {
            w.sim_mut(id).camp = camp::NO_CAMP;
            disease::begin(&mut w, id, strangers, 0, Source::Game);
        }
        for &id in &a[1..10] {
            disease::begin(&mut w, id, home, 1, Source::Game);
        }
        let (plan, party) = muster_for_raid(&mut w, a[0], 0.0);
        assert!(party.iter().all(|&id| w.sim(id).sick.is_none() && w.sim(id).camp == camp::NO_CAMP));
        march(&mut w, plan, party.clone());

        assert!(party.iter().any(|&id| w.sim(id).sick == Some(1)));
        assert!(b.iter().any(|&id| w.sim(id).sick == Some(1)));
        assert!(a.iter().chain(&b).all(|&id| w.sim(id).sick != Some(0)));
        assert!(third.iter().all(|&id| w.sim(id).sick != Some(1)));
    }

    #[test]
    fn battle_without_its_leader_can_lose_a_raid_but_still_take_land() {
        use rand::SeedableRng;

        for (attack, takes_land) in [(Attack::Raid, false), (Attack::Conquest, false), (Attack::Land(0), true)] {
            // Repeat the same situation with different casualty rolls until the undefended
            // battlefield is won at the cost of the leader.
            let found = (0..128).any(|seed| {
                let (mut w, a, b) = campaign_fixture(true);
                let cell = w.tribes[1].cells[0];
                let (mut plan, _) = muster_for_raid(&mut w, a[0], 0.0);
                plan.attack = if takes_land { Attack::Land(cell) } else { attack };
                w.tribes[1].chief = Some(b[0]);
                for &id in &b {
                    w.sim_mut(id).sits_out = true;
                }
                w.rng = SeedableRng::seed_from_u64(seed);
                assert_eq!(w.ravages.tally.losses[0].battle, 0);
                march(&mut w, plan, vec![a[0]]);
                if w.sim(a[0]).alive {
                    return false;
                }
                assert_eq!(w.ravages.tally.losses[0].battle, 1);
                assert_eq!(w.stats.raids_won, 0);
                assert_eq!(w.stats.conquests, 0);
                assert_eq!(w.stats.land_fights_won, u32::from(takes_land));

                w.sim_mut(b[1]).starvation = 1.0;
                let grievance = w.sim(b[1]).grievance;
                w.month += 1;
                crate::ravages::month(&mut w);
                assert_eq!(w.sim(b[1]).grievance > grievance, takes_land);
                true
            });
            assert!(found, "one winning battle should cost the leader");
        }
    }

    #[test]
    fn a_lean_people_loses_more_to_the_same_epidemic() {
        use crate::disease::{self, Source, Strain};
        use crate::ravages;

        let deaths = |hunger| {
            let cfg = Config { disease: true, war_ravages: true, starting_population: 200, ..Config::bare() };
            let mut w = Box::new(World::new(cfg, 11));
            let t = w.tribes[0].id;
            let people = w.tribes[0].members.clone();
            for &id in &people {
                let s = w.sim_mut(id);
                s.age = ages::ADULT + 60;
                s.starvation = hunger;
            }
            for _ in 0..4 {
                ravages::hunger(&mut w);
            }
            w.strains.push(Strain { deadly: 0.07, catching: 0.25 });
            // Give both groups the same exposure to isolate the effect of hunger on deaths.
            for id in people {
                disease::begin(&mut w, id, t, 0, Source::Game);
            }
            (w.outbreaks[0].cases, w.outbreaks[0].deaths)
        };
        let (well_cases, well_dead) = deaths(0.0);
        let (lean_cases, lean_dead) = deaths(0.95);
        assert_eq!((well_cases, lean_cases), (200, 200));
        assert!(lean_dead > well_dead && well_dead > 0);
    }

    #[test]
    fn a_raid_ruins_the_harvest_and_the_chronicle_tells_the_aftermath_once() {
        use crate::crops::Crop;
        use crate::disease::{self, Source, Strain};
        use crate::ravages;

        let (mut w, a, b) = campaign_fixture(true);
        let (a_id, b_id) = (w.tribes[0].id, w.tribes[1].id);
        w.shift_relation(a_id, b_id, -1.0);
        let cell = w.sim(b[0]).camp;
        let farmers = &b[16..];
        for &id in farmers {
            let need = food::need(&w, id);
            let s = w.sim_mut(id);
            s.role = Some(specialists::Role::Priest);
            s.moving = 1.0; // The households have only their harvest to eat.
            s.starvation = s.starvation_limit() - 0.26;
            s.fields.push(farm::Field { cell, kind: Crop::Grain, plots: 1, sown: Some(Crop::Grain.grows() - 1),
                growth: 1.0, seed: 1.15 * need / farm::harvest_per_plot(1.0), density: 1.0, manure: 0.0,
                soil: None, titled: false, fallow: 0, sow_again: None });
        }
        let (plan, party) = muster_for_raid(&mut w, a[0], 1.0);
        assert!(march(&mut w, plan, party));
        assert!(w.ravages.tally.losses[1].battle > 0);
        assert_eq!(w.ravages.tally.plots_wasted, farmers.len() as u32);
        assert!(farmers.iter().all(|&id| w.sim(id).fields[0].density < 0.75));
        ravages::month(&mut w);

        w.month += 1;
        w.activate(1);
        life::handle_deaths(&mut w);
        life::set_labour(&mut w);
        farm::farm_stage(&mut w);
        food::food_stage(&mut w);
        life::handle_deaths(&mut w);
        w.activate(1);
        assert!(w.ravages.tally.losses[1].hunger >= 2);
        assert!(farmers.iter().filter(|&&id| w.sim(id).death == Some(DeathCause::Starvation)).count() >= 2);

        w.month += 1;
        ravages::hunger(&mut w);
        let living = w.tribes[1].members.clone();
        assert!(living.len() >= 6);
        assert!(living.iter().any(|&id| ravages::vulnerability(&w, id) > 1.0));
        w.strains.push(Strain { deadly: 0.0, catching: 1.0 });
        for &id in &living[..3] {
            disease::begin(&mut w, id, b_id, 0, Source::Game);
        }
        w.strains[0].deadly = 3.0;
        disease::disease_stage(&mut w);
        assert!(w.ravages.tally.losses[1].sickness >= 2);
        for _ in 0..3 {
            ravages::month(&mut w);
            w.month += 1;
        }

        let tales: Vec<_> = w.chronicle.iter().filter(|event| event.text.starts_with("The war with")).collect();
        assert_eq!(tales.len(), 1);
        assert!(tales[0].text.contains("laid their fields waste"));
        assert!(tales[0].text.contains("Hunger took"));
        assert!(tales[0].text.contains("and sickness took"));
    }

    /// A child captive at home in tribe 0, with her mother ready to pay and a
    /// generous holder in tribe 1.
    fn ransom_world() -> (World, SimId, SimId, SimId) {
        let mut w = two_tribes();
        let (payer, captive) = (w.tribes[0].members[0], w.tribes[0].members[1]);
        let holder = w.tribes[1].members[0];
        w.sim_mut(captive).age = 60;
        w.sim_mut(captive).mother = None;
        w.sim_mut(captive).father = None;
        w.sim_mut(captive).partner = None;
        w.sim_mut(captive).mother = Some(payer);
        w.sim_mut(captive).captured_from = Some((payer, w.tribes[0].id));
        w.sim_mut(captive).bound_until = w.month + BOND_MONTHS;
        w.sim_mut(payer).store = 100.0;
        w.sim_mut(holder).store = 2.0;
        w.sim_mut(holder).traits.set(Trait::Generosity, 100.0);
        w.sim_mut(holder).traits.set(Trait::KinPreference, 0.0);
        move_sim(&mut w, 0, 1, captive);
        w.sim_mut(captive).patron = Some(holder);
        w.sim_mut(captive).bound_until = w.month + BOND_MONTHS;
        (w, captive, payer, holder)
    }

    #[test]
    fn a_restrained_tribe_wants_land_sooner() {
        let mut w = two_tribes();
        let before = crowded_at(&w.tribes[1]);
        w.tribes[1].customs[culture::RESTRAINT] = 1.0;
        assert!(crowded_at(&w.tribes[1]) < 0.6 * before);
        record_loss(&mut w, 0, 1);
        record_loss(&mut w, 1, 0);
        assert_eq!((w.stats.from_restrained, w.stats.from_unrestrained), (1, 1));
    }

    #[test]
    fn a_raid_falls_on_the_best_stocked_camp() {
        let mut w = two_tribes();
        let m = w.tribes[0].members.clone();
        assert_eq!(camp_raided(&w, 0), None, "without camps, on all alike");
        w.cfg.camps = true;
        for (i, &id) in m.iter().enumerate() {
            (w.sim_mut(id).camp, w.sim_mut(id).store) = ((i % 2), 1.0 + (i % 2) as f32);
        }
        assert_eq!(camp_raided(&w, 0), Some(1));
        assert!(in_camp(&w, 0, Some(1)).iter().all(|&id| w.sim(id).camp == 1));
        assert_eq!(in_camp(&w, 0, None), m);
    }

    #[test]
    fn a_palisaded_camp_defends_better() {
        let mut w = two_tribes();
        w.cfg.camps = true;
        w.cfg.war_prep = true;
        let home = w.tribes[0].cells[0];
        for id in w.tribes[0].members.clone() {
            w.sim_mut(id).camp = home;
        }
        let bare = defence(&w, 0);
        w.land.fort[home] = 1.0;
        let walled = defence(&w, 0);
        assert!((walled / bare - (1.0 + FORT_DEFENCE)).abs() < 1e-4, "walled {walled}, bare {bare}");
        assert!(fort_multiplier(0.0) < fort_multiplier(0.5) && fort_multiplier(0.5) < fort_multiplier(1.0));
        w.cfg.war_prep = false;
        assert!((defence(&w, 0) - bare).abs() < 1e-4, "without war prep walls do nothing");
    }

    #[test]
    fn a_kin_rescuer_buys_a_captive_from_a_generous_holder() {
        let (mut w, captive, payer, holder) = ransom_world();
        let price = ransom_price(&w, captive);
        assert!(ransom(&mut w, 1, 0, captive, payer));
        assert!((w.sim(payer).store - (100.0 - price)).abs() < 1e-5);
        assert!((w.sim(holder).store - (2.0 + price)).abs() < 1e-5);
        assert!(w.tribes[0].members.contains(&captive));
        assert!(!w.tribes[1].members.contains(&captive));
        assert!(!w.sim(captive).is_bound(w.month));
        assert_eq!(w.sim(captive).patron, Some(payer));
        assert_eq!(w.sim(captive).debt, price);
        assert_eq!(w.sim(captive).captured_from, None);
        assert_eq!(w.stats.ransoms, 1);
        assert_eq!(w.stats.ransom_food, price);
        assert!((w.relation(w.tribes[0].id, w.tribes[1].id) - RANSOM_WARMTH).abs() < 1e-5);
    }

    #[test]
    fn a_stingy_holder_refuses_to_let_a_captive_go() {
        let (mut w, captive, payer, holder) = ransom_world();
        w.sim_mut(holder).traits.set(Trait::Generosity, 0.0);
        for _ in 0..500 {
            ransoms(&mut w);
        }
        assert_eq!(w.sim(payer).store, 100.0);
        assert_eq!(w.sim(holder).store, 2.0);
        assert!(w.tribes[1].members.contains(&captive));
        assert!(w.sim(captive).is_bound(w.month));
        assert_eq!(w.stats.ransoms, 0);
        assert_eq!(w.stats.ransom_food, 0.0);
    }

    #[test]
    fn a_rescuer_without_the_food_never_offers() {
        let (mut w, captive, payer, holder) = ransom_world();
        w.sim_mut(payer).store = 0.0;
        let rng = w.rng.clone();
        ransoms(&mut w);
        assert_eq!(w.rng, rng, "an unaffordable ransom consumes no draws");
        assert_eq!(w.sim(payer).store, 0.0);
        assert_eq!(w.sim(holder).store, 2.0);
        assert!(w.tribes[1].members.contains(&captive));
        assert!(w.sim(captive).is_bound(w.month));
        assert_eq!(w.stats.ransoms, 0);
    }

    #[test]
    fn a_captive_with_a_partner_is_not_a_ransom_candidate() {
        let (mut w, captive, payer, holder) = ransom_world();
        w.sim_mut(captive).partner = Some(holder);
        let rng = w.rng.clone();
        ransoms(&mut w);
        assert_eq!(w.rng, rng, "a married captive consumes no draws");
        assert_eq!(w.sim(payer).store, 100.0);
        assert_eq!(w.sim(holder).store, 2.0);
        assert!(w.sim(captive).is_bound(w.month));
        assert_eq!(w.stats.ransoms, 0);
    }

    #[test]
    fn a_ransom_costs_more_for_each_month_of_bondage_left() {
        let (mut w, captive, payer, holder) = ransom_world();
        w.sim_mut(captive).bound_until = w.month + 3;
        let price = ransom_price(&w, captive);
        assert_eq!(price, 3.0 * RANSOM_PER_MONTH);
        assert!(ransom(&mut w, 1, 0, captive, payer));
        assert_eq!(w.stats.ransom_food, price);
        assert!((w.sim(payer).store - (100.0 - price)).abs() < 1e-5);
        assert!((w.sim(holder).store - (2.0 + price)).abs() < 1e-5);
    }

    #[test]
    fn a_client_mother_needs_her_network_head_to_agree() {
        for generosity in [0.0, 100.0] {
            let (mut w, captive, mother, _) = ransom_world();
            // Someone else answered for the child, and is gone.
            let gone = w.tribes[0].members[5];
            w.sim_mut(gone).alive = false;
            w.sim_mut(captive).captured_from = Some((gone, w.tribes[0].id));
            let head = w.tribes[0].members[4];
            w.sim_mut(mother).patron = Some(head);
            w.sim_mut(mother).store = 0.0;
            w.sim_mut(head).store = 100.0;
            w.sim_mut(head).traits.set(Trait::Generosity, generosity);
            w.sim_mut(head).traits.set(Trait::KinPreference, 0.0);
            let price = ransom_price(&w, captive);
            for _ in 0..500 {
                ransoms(&mut w);
            }
            if generosity == 0.0 {
                assert_eq!(w.stats.ransoms, 0);
                assert_eq!(w.sim(head).store, 100.0);
            } else {
                assert_eq!(w.stats.ransoms, 1);
                assert!((w.sim(head).store - (100.0 - price)).abs() < 1e-5, "the network pays");
                assert_eq!(w.sim(captive).patron, Some(mother));
                assert_eq!(w.sim(captive).debt, price);
            }
        }
    }

    #[test]
    fn a_mother_can_eventually_buy_her_child_home() {
        let (mut w, captive, payer, holder) = ransom_world();
        for _ in 0..5000 {
            if w.stats.ransoms > 0 {
                break;
            }
            ransoms(&mut w);
        }
        assert_eq!(w.stats.ransoms, 1, "the seeded world eventually offers and accepts");
        assert!(w.tribes[0].members.contains(&captive));
        assert_eq!(w.sim(captive).patron, Some(payer));
        assert!(!w.sim(captive).is_bound(w.month));
        assert!(w.sim(captive).debt > 0.0);
        assert_eq!(w.sim(captive).captured_from, None);
        assert!(w.sim(holder).store > 2.0);
    }

    #[test]
    fn a_captive_remembers_their_patron_or_parent_at_home() {
        for use_patron in [false, true] {
            let mut w = two_tribes();
            let victims = w.tribes[0].members.clone();
            let raiders = w.tribes[1].members.clone();
            for &id in &victims {
                w.sim_mut(id).age = 600;
                w.sim_mut(id).patron = None;
            }
            w.tribes[0].chief = None;
            let (captive, mother, father, patron) = (victims[0], victims[1], victims[2], victims[3]);
            w.sim_mut(captive).age = 80;
            w.sim_mut(captive).mother = Some(mother);
            w.sim_mut(captive).father = Some(father);
            if use_patron {
                w.sim_mut(captive).patron = Some(patron);
            }
            plunder(&mut w, 1, 0, None, raiders[0], &raiders);
            let expected = if use_patron { patron } else { mother };
            assert_eq!(w.sim(captive).captured_from, Some((expected, w.tribes[0].id)));
        }
    }

    #[test]
    fn only_open_generous_hosts_take_in_refugees() {
        let mut w = two_tribes();
        let hosts = w.tribes[1].members.clone();
        let set = |w: &mut World, generosity: f32, kin: f32| {
            for &id in &hosts {
                w.sim_mut(id).traits.set(Trait::Generosity, generosity);
                w.sim_mut(id).traits.set(Trait::KinPreference, kin);
            }
        };
        set(&mut w, 1.0, 100.0);
        assert!((0..200).all(|_| find_sponsor(&mut w, 1).is_none()), "a closed tribe turns everyone away");
        set(&mut w, 100.0, 1.0);
        assert!((0..200).filter(|_| find_sponsor(&mut w, 1).is_some()).count() > 180, "an open tribe takes nearly all");
        set(&mut w, 50.0, 50.0);
        let let_in = (0..1000).filter(|_| find_sponsor(&mut w, 1).is_some()).count();
        assert!((150..350).contains(&let_in), "an average tribe takes about a quarter, got {let_in}");
    }

    #[test]
    fn raiders_take_young_women_as_wives_but_not_infants() {
        use crate::sim::Sex;
        let mut w = two_tribes();
        let victims = w.tribes[0].members.clone();
        let raiders = w.tribes[1].members.clone();
        for &id in &victims {
            w.sim_mut(id).age = 600; // too old to be taken
            w.sim_mut(id).partner = None;
        }
        let (infant, woman) = (victims[0], victims[1]);
        w.sim_mut(infant).age = 20;
        w.sim_mut(woman).age = ages::ADULT + 24;
        w.sim_mut(woman).sex = Sex::Female;
        let leader = raiders[0];
        w.sim_mut(leader).sex = Sex::Male;
        w.sim_mut(leader).partner = None;
        w.sim_mut(leader).grieving_until = 0;
        plunder(&mut w, 1, 0, None, leader, &raiders);
        assert!(w.tribes[0].members.contains(&infant), "infants are not carried off");
        assert!(w.tribes[1].members.contains(&woman));
        assert_eq!(w.sim(woman).partner, Some(leader), "the single leader takes her as a wife");
        assert_eq!(w.sim(woman).patron, Some(leader));
        assert!(w.sim(woman).is_bound(w.month));
    }

    #[test]
    fn herds_draw_raiders_and_change_hands() {
        let mut w = two_tribes();
        let (victims, raiders) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        let poor = stores(&w, 0);
        w.sim_mut(victims[0]).herd = [40.0, 0.0, 0.0];
        assert!((stores(&w, 0) - poor - 20.0).abs() < 1e-3);
        let driven = plunder(&mut w, 1, 0, None, raiders[0], &raiders);
        assert_eq!((driven[0], w.sim(victims[0]).herd[0], w.sim(raiders[0]).herd[0]), (20.0, 20.0, 20.0));
        assert_eq!(w.stats.herd_raids, 1);
    }

    #[test]
    fn loot_is_shared_one_unit_at_a_time_in_party_order() {
        let mut w = two_tribes();
        let raiders = w.tribes[1].members.clone();
        let party = [raiders[2], raiders[0], raiders[1]];
        let goods = vec![(Artifact::Bow, 1), (Artifact::Bow, 1), (Artifact::Nets, 1)];

        hand_out_goods(&mut w, &party, goods);

        assert_eq!(w.sim(party[0]).goods[Artifact::Bow as usize], 1);
        assert_eq!(w.sim(party[1]).goods[Artifact::Bow as usize], 1);
        assert_eq!(w.sim(party[2]).goods[Artifact::Nets as usize], 1);
        assert_eq!(w.stats.goods_looted, 0, "handing out already-counted loot does not count it again");
    }

    #[test]
    fn a_raid_strips_goods_but_losers_keep_what_the_rolls_leave() {
        let mut w = two_tribes();
        let victim = w.tribes[0].members[0];
        let raiders = w.tribes[1].members.clone();
        w.sim_mut(victim).goods[Artifact::Bow as usize] = 1;
        let mut stripped = false;
        for _ in 0..100 {
            let before = w.stats.goods_looted;
            let victims = w.tribes[0].members.clone();
            let goods = strip_goods(&mut w, &victims);
            hand_out_goods(&mut w, &raiders, goods);
            if w.stats.goods_looted > before {
                stripped = true;
                break;
            }
        }
        assert!(stripped, "the seeded rolls eventually strip the bow");
        assert_eq!(w.sim(victim).goods[Artifact::Bow as usize], 0);
        assert_eq!(w.sim(raiders[0]).goods[Artifact::Bow as usize], 1);
        assert_eq!(w.stats.goods_looted, 1);

        w.sim_mut(victim).goods[Artifact::Bow as usize] = 1;
        let mut kept = false;
        for _ in 0..100 {
            if w.sim(victim).goods[Artifact::Bow as usize] == 0 {
                w.sim_mut(victim).goods[Artifact::Bow as usize] = 1;
            }
            let victims = w.tribes[0].members.clone();
            let goods = strip_goods(&mut w, &victims);
            hand_out_goods(&mut w, &raiders, goods);
            if w.sim(victim).goods[Artifact::Bow as usize] == 1 {
                kept = true;
                break;
            }
        }
        assert!(kept, "the seeded rolls eventually leave the bow with its holder");
        assert_eq!(w.sim(victim).goods[Artifact::Bow as usize], 1);
    }

    #[test]
    fn fiercer_war_is_bloodier_for_both_sides() {
        let (mild, fierce, average) = (casualties(0.0, 0.0), casualties(1.0, 1.0), casualties(0.5, 0.5));
        assert!(mild.0 < average.0 && average.0 < fierce.0);
        assert!(mild.1 < average.1 && average.1 < fierce.1);
        assert!(resolve(&[0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], true) < resolve(&[0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], true));
    }

    #[test]
    fn only_fierce_raiders_massacre_and_they_spare_whom_custom_spares() {
        let mut w = two_tribes();
        let raiders = w.tribes[1].members.clone();
        let camp = w.tribes[0].members.clone();
        w.tribes[1].customs[culture::FEROCITY] = 0.4;
        let customs = w.tribes[1].customs;
        massacre(&mut w, 1, 0, None, &raiders, &customs);
        assert!(camp.iter().all(|&id| w.sim(id).alive), "hit and run: nobody in the camp is hunted down");
        w.tribes[1].customs = [0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let customs = w.tribes[1].customs;
        for _ in 0..30 {
            massacre(&mut w, 1, 0, None, &raiders, &customs);
        }
        for id in camp {
            assert_eq!(w.sim(id).alive, w.sim(id).is_female(), "men are killed, women are spared");
        }
    }

    #[test]
    fn conquerors_keep_whom_their_customs_spare() {
        let mut w = two_tribes();
        let victors = w.tribes[1].members.clone();
        let beaten = w.tribes[0].members.clone();
        let child = beaten[0];
        w.sim_mut(child).age = 60;
        w.tribes[1].customs = [0.0, 0.0, 0.5, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let customs = w.tribes[1].customs;
        absorb(&mut w, 1, 0, victors[0], &victors, &customs);
        assert!(!w.sim(child).alive, "children are not spared");
        for id in beaten.into_iter().filter(|&id| id != child) {
            assert_eq!(w.sim(id).alive, w.sim(id).is_female());
            assert_eq!(w.tribes[1].members.contains(&id), w.sim(id).is_female());
        }
        assert!(w.tribes[0].members.is_empty() && w.tribes[0].cells.is_empty(), "the land changes hands");
    }

    #[test]
    fn a_dead_captors_captives_pass_to_an_heir_or_go_free() {
        let mut w = two_tribes();
        let m = w.tribes[1].members.clone();
        let (captor, son, captive, other_captor, other_captive) = (m[0], m[1], m[2], m[3], m[4]);
        for &id in &m {
            w.sim_mut(id).mother = None;
            w.sim_mut(id).father = None;
            w.sim_mut(id).children.clear();
            w.sim_mut(id).partner = None;
        }
        w.sim_mut(captor).children.push(son);
        w.sim_mut(son).father = Some(captor);
        for (c, by) in [(captive, captor), (other_captive, other_captor)] {
            w.sim_mut(c).patron = Some(by);
            w.sim_mut(c).bound_until = w.month + 100;
        }
        w.activate(1);
        w.kill(captor, DeathCause::Raid);
        w.kill(other_captor, DeathCause::Raid);
        life::handle_deaths(&mut w);
        assert_eq!(w.sim(captive).patron, Some(son), "the son inherits");
        assert!(w.sim(captive).is_bound(w.month));
        assert_eq!(w.sim(other_captive).patron, None, "no heir: free");
        assert!(!w.sim(other_captive).is_bound(w.month));
    }

    fn lineage_world(month: u32) -> World {
        let cfg = Config { starting_population: 2, challenges: true, ..Config::bare() };
        let mut w = World::new(cfg, 11);
        w.tribes.clear();
        w.lineage.clear();
        w.month = month;
        w
    }

    fn add_lineage_tribe(w: &mut World, id: u32, parent: Option<u32>, founded: u32, ancestry: [f32; 4]) -> usize {
        let root = parent
            .and_then(|p| w.lineage.iter().find(|b| b.id == p).map(|b| b.root))
            .unwrap_or(id as usize);
        w.lineage.push(Branch {
            id,
            name: format!("tribe {id}"),
            parent,
            root,
            founded,
            founders: 0,
            peak: 0,
            ended: None,
            history: Vec::new(),
        });
        let mut tribe = Tribe::new(id, ElectionMethod::Tournament);
        tribe.mean_ancestry[..4].copy_from_slice(&ancestry);
        w.tribes.push(tribe);
        w.tribes.len() - 1
    }

    #[test]
    fn a_failing_band_joins_its_relatives_with_its_land_and_dead() {
        let mut w = lineage_world(600);
        w.cfg.joining = true;
        let host = add_lineage_tribe(&mut w, 0, None, 0, [1.0, 0.0, 0.0, 0.0]);
        let band = add_lineage_tribe(&mut w, 1, Some(0), 600, [1.0, 0.0, 0.0, 0.0]);
        let g = w.sims[0].genome.clone();
        for (t, n) in [(host, 10), (band, 3)] {
            for _ in 0..n {
                let id = w.add_sim(g.clone(), None, None, ages::ADULT + 50);
                w.sims[id as usize].traits.set(crate::genes::Trait::KinPreference, 100.0);
                w.tribes[t].members.push(id);
            }
        }
        for (t, c) in [(host, 5), (band, 6)] {
            w.tribes[t].cells = vec![c];
            w.land.owner[c] = w.tribes[t].id;
        }
        let (chief, follower) = (w.tribes[band].members[0], w.tribes[band].members[1]);
        w.tribes[band].chief = Some(chief);
        w.sim_mut(follower).patron = Some(chief);
        for _ in 0..200 {
            join_neighbours(&mut w);
        }
        assert_eq!(w.stats.bands_joined, 1);
        assert_eq!(w.stats.joiners, 3);
        assert!(w.tribes[band].members.is_empty() && w.tribes[band].cells.is_empty());
        assert_eq!(w.tribes[host].members.len(), 13, "bigger bands stay as they are");
        assert_eq!(w.land.owner[6], 0);
        assert!(w.sim(chief).patron.is_some_and(|p| w.tribes[host].members.contains(&p)));
        assert_eq!(w.sim(follower).patron, Some(chief), "they still follow their own leader");
        assert!(matches!(w.lineage[band].ended, Some((600, Ending::Joined(0)))));
    }

    #[test]
    fn a_fresh_daughter_tribe_is_far_more_related_than_a_stranger() {
        let mut w = lineage_world(600);
        let root = add_lineage_tribe(&mut w, 0, None, 0, [0.663, 0.0, 0.0, 0.337]);
        let daughter = add_lineage_tribe(&mut w, 1, Some(0), 600, [0.663, 0.0, 0.0, 0.337]);
        let stranger = add_lineage_tribe(&mut w, 2, None, 0, [0.0, 1.0, 0.0, 0.0]);
        let kin = relatedness(&w, root, daughter);
        let foreign = relatedness(&w, root, stranger);
        assert!(kin > 0.99, "a daughter just split off is almost the same people, got {kin}");
        assert!(foreign < 0.01, "unrelated founding tribes are strangers, got {foreign}");
        assert!((kin - relatedness(&w, daughter, root)).abs() < 1e-6);
        assert!((foreign - relatedness(&w, stranger, root)).abs() < 1e-6);
    }

    #[test]
    fn relatedness_falls_with_time_and_uses_the_earlier_split() {
        let mut w = lineage_world(600);
        add_lineage_tribe(&mut w, 0, None, 0, [1.0, 0.0, 0.0, 0.0]);
        let sister_a = add_lineage_tribe(&mut w, 1, Some(0), 300, [1.0, 0.0, 0.0, 0.0]);
        let sister_b = add_lineage_tribe(&mut w, 2, Some(0), 420, [1.0, 0.0, 0.0, 0.0]);
        let expected_sisters = 0.7 * (-(600.0f32 - 300.0) / 12.0 / 50.0).e_to() + 0.3;
        let sisters = relatedness(&w, sister_a, sister_b);
        assert!((sisters - expected_sisters).abs() < 1e-5, "separation is the earlier sister's founding");
        assert!((sisters - relatedness(&w, sister_b, sister_a)).abs() < 1e-6);
        w.month = 1800;
        assert!(relatedness(&w, sister_a, sister_b) < sisters, "older splits are less related");

        let mut w = lineage_world(600);
        add_lineage_tribe(&mut w, 0, None, 0, [1.0, 0.0, 0.0, 0.0]);
        let aunt = add_lineage_tribe(&mut w, 1, Some(0), 100, [1.0, 0.0, 0.0, 0.0]);
        add_lineage_tribe(&mut w, 2, Some(0), 360, [1.0, 0.0, 0.0, 0.0]);
        let niece = add_lineage_tribe(&mut w, 3, Some(2), 480, [1.0, 0.0, 0.0, 0.0]);
        let expected_aunt = 0.7 * (-(600.0f32 - 100.0) / 12.0 / 50.0).e_to() + 0.3;
        let aunt_niece = relatedness(&w, aunt, niece);
        assert!((aunt_niece - expected_aunt).abs() < 1e-5, "separation is the aunt's founding");
        assert!((aunt_niece - relatedness(&w, niece, aunt)).abs() < 1e-6);
        w.month = 1200;
        assert!(relatedness(&w, aunt, niece) < aunt_niece, "older splits are less related");
    }

    #[test]
    fn kin_preference_bends_war_customs_towards_kin_and_against_strangers() {
        let mut w = lineage_world(600);
        let attacker = add_lineage_tribe(&mut w, 0, None, 0, [1.0, 0.0, 0.0, 0.0]);
        let daughter = add_lineage_tribe(&mut w, 1, Some(0), 600, [1.0, 0.0, 0.0, 0.0]);
        let stranger = add_lineage_tribe(&mut w, 2, None, 0, [0.0, 1.0, 0.0, 0.0]);
        let base: Customs = [0.4, 0.6, 0.5, 0.5, 0.5, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        w.tribes[attacker].customs = base;
        w.tribes[attacker].mean_kin_preference = 0.0;
        assert_eq!(war_customs(&w, attacker, daughter), base);
        assert_eq!(war_customs(&w, attacker, stranger), base);

        w.tribes[attacker].mean_kin_preference = 1.0;
        let to_daughter = war_customs(&w, attacker, daughter);
        let to_stranger = war_customs(&w, attacker, stranger);
        assert!(to_daughter[culture::FEROCITY] < base[culture::FEROCITY]);
        assert!(to_stranger[culture::FEROCITY] > base[culture::FEROCITY]);
        for k in [culture::SPARE_MEN, culture::SPARE_WOMEN, culture::SPARE_CHILDREN] {
            assert!(to_daughter[k] > base[k], "spares kin more");
            assert!(to_stranger[k] < base[k], "spares strangers less");
        }
        assert_eq!(w.tribes[attacker].customs, base, "stored customs are unchanged");
    }

    #[test]
    fn a_relative_among_the_conquerors_can_save_a_defeated_person() {
        let mut w = two_tribes();
        let victors = w.tribes[1].members.clone();
        let beaten = w.tribes[0].members.clone();
        for &id in victors.iter().chain(&beaten) {
            let s = w.sim_mut(id);
            s.mother = None;
            s.father = None;
            s.children.clear();
            s.partner = None;
            s.wives.clear();
        }
        let relative = victors[0];
        let saved = beaten[0];
        w.sim_mut(relative).traits.set(Trait::KinPreference, 100.0);
        w.sim_mut(saved).mother = Some(relative);
        w.sim_mut(relative).children.push(saved);
        let customs = [0.0; culture::COUNT];
        absorb(&mut w, 1, 0, relative, &victors, &customs);
        assert!(w.sim(saved).alive, "their relative among the attackers spares them");
        for &id in beaten.iter().filter(|&&id| id != saved) {
            assert!(!w.sim(id).alive, "everyone else is killed");
        }
        assert_eq!(w.stats.saved_by_kin, 1);
    }

    #[test]
    fn kin_centred_tribes_shrink_from_attacking_relatives() {
        assert_eq!(will_to_attack(0.0, 1.0), 1.0, "without kin feeling, relatives are fair game");
        assert_eq!(will_to_attack(1.0, 0.0), 1.0, "strangers get no protection");
        assert_eq!(will_to_attack(1.0, 1.0), 0.0);
        assert!(will_to_attack(0.6, 0.8) < will_to_attack(0.6, 0.3));
    }

    #[test]
    fn a_split_tribe_has_its_cached_means_set() {
        let mut w = two_tribes();
        w.activate(1);
        let members = w.tribe.members.clone();
        for &id in &members {
            w.sim_mut(id).traits.set(Trait::KinPreference, 60.0);
        }
        let f = Factions::build(&mut w);
        let leader = f.pos_of(members[0]).expect("member is adult");
        social::split(&mut w, &f, &[leader]);
        f.release(&mut w);
        let new = &w.new_tribes[0];
        assert!((new.mean_ancestry[0] - 1.0).abs() < 1e-5, "all came from founder 0");
        assert!(new.mean_ancestry[1..].iter().all(|&a| a == 0.0));
        assert!((new.mean_kin_preference - 0.6).abs() < 1e-5);
    }

    #[test]
    fn a_crowded_tribe_wants_its_neighbours_border_land() {
        let w = two_tribes();
        let (cell, want) = land_motive(&w, 0, 1).expect("tribe 0 is crowded with nowhere to expand");
        assert!(want > 0.0);
        assert!(w.land.neighbours(cell).contains(&w.tribes[0].cells[0]), "the parcel is on the shared border");
        assert_eq!(w.land.owner[cell], 1);
        assert!(land_motive(&w, 1, 0).is_none(), "a tribe's last parcel is taken only by conquest");
    }

    /// Tribe 0's dead lie deep in one parcel.
    fn bury_many(w: &mut World, cell: usize) {
        w.cfg.ancestors = true;
        w.tribes[0].customs[culture::ANCESTORS] = 1.0;
        w.land.roots[cell].push(ancestors::Roots { tribe: 0, dead: 60.0 });
    }

    #[test]
    fn people_turn_out_more_to_defend_their_ancestors_ground() {
        let mut w = two_tribes();
        let home = w.tribes[0].cells[0];
        for id in w.tribes[0].members.clone() {
            w.sim_mut(id).camp = home;
        }
        let before = defence(&w, 0);
        bury_many(&mut w, home);
        let rooted = defence(&w, 0);
        assert!((rooted / before - ancestors::stand(0.75)).abs() < 1e-3, "{rooted} next to {before}");
        w.tribes[0].customs[culture::ANCESTORS] = 0.0;
        assert_eq!(defence(&w, 0), before, "only as far as they honour them");
    }

    #[test]
    fn a_tribe_wants_its_ancestors_ground_back() {
        let mut w = two_tribes();
        let (usual, want) = land_motive(&w, 0, 1).unwrap();
        let home = w.tribes[0].cells[0];
        let lost = w.land.neighbours(home).into_iter().filter(|&c| c != usual).min_by(|&a, &b| w.land.worth(a).total_cmp(&w.land.worth(b))).unwrap();
        let poor = w.land.fertility[usual] * 0.8;
        w.land.fertility.set(lost, poor);
        bury_many(&mut w, lost);
        let (cell, more) = land_motive(&w, 0, 1).unwrap();
        assert_eq!(cell, lost, "though it is poorer");
        assert!(more >= want);
        let before = w.relation(0, 1);
        ancestors::taken(&mut w, 1, 0, lost);
        assert!(w.relation(0, 1) < before, "losing it makes enemies");
    }

    /// An overlord crammed onto one parcel, its tributary on the next, and an
    /// enemy holding the rest. Every chief is ambitious and leads a war.
    fn overlord_and_tributary(seed: u64, tributaries: bool) -> World {
        let cfg = Config { grid: 4, founding_tribes: 3, starting_population: 90, tributaries, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        w.rng = rand::SeedableRng::seed_from_u64(seed);
        (w.tribes[0].cells, w.tribes[1].cells) = (vec![0], vec![1]);
        w.tribes[2].cells = (2..w.land.len()).collect();
        for t in 0..3 {
            for c in w.tribes[t].cells.clone() {
                w.land.owner[c] = w.tribes[t].id;
            }
            let home = w.tribes[t].cells[0];
            for id in w.tribes[t].members.clone() {
                let s = w.sim_mut(id);
                (s.camp, s.store, s.grain, s.sits_out) = (home, 3.0, 1.0, false);
            }
            let chief = w.tribe_population(&w.tribes[t]).find(|s| s.is_adult()).map(|s| s.id).unwrap();
            w.tribes[t].chief = Some(chief);
            w.sim_mut(chief).traits.set(Trait::Ambition, 100.0);
        }
        // The enemy is weak enough to be conquered.
        let enemy = w.tribes[2].chief.unwrap();
        let few: Vec<SimId> = w.tribes[2].members.iter().copied().take(8).collect();
        w.tribes[2].members.retain(|m| *m == enemy || few.contains(m));
        w.tribes[1].pays_to = Some(tribute::Bond { to: w.tribes[0].id, since: 0, paid: 0.0 });
        let (a, c) = (w.tribes[0].id, w.tribes[2].id);
        w.shift_relation(a, c, -1.0);
        w
    }

    /// The third tribe is still few, but strong and united, against people who
    /// hardly fight or turn out.
    fn strengthen_the_enemy(w: &mut World) {
        let chief = w.tribes[2].chief.unwrap();
        w.tribes[2].cohesion = 1.0;
        for t in 0..3 {
            for id in w.tribes[t].members.clone() {
                let s = w.sim_mut(id);
                for k in [Trait::Strength, Trait::Dexterity, Trait::Constitution] {
                    s.traits.set(k, if t == 2 { 100.0 } else { 15.0 });
                }
                if t == 2 {
                    s.patron = Some(chief).filter(|&c| c != id);
                }
            }
        }
    }

    #[test]
    fn tributaries_join_wars_but_not_raids_and_the_chronicle_tells_of_it() {
        // Raids, fights for land and conquests with levied fighters, and wins with spoils.
        let (mut raids, mut land, mut conquests) = (0, 0, 0);
        let (mut land_spoils, mut conquest_spoils, mut lost, mut refused) = (0, 0, 0, 0);
        for seed in 0..500 {
            let mut w = overlord_and_tributary(seed, true);
            for _ in 0..40 {
                war_stage(&mut w, 0);
                if w.stats.attacks > 0 || w.tribes[2].pays_to.is_some() {
                    break;
                }
            }
            let s = &w.stats;
            let (t, conquered) = (&s.tribute, s.conquests + s.conquests_failed);
            let told = |what: &str| w.chronicle.iter().filter(|e| e.text.contains(what)).count() as u32;
            assert_eq!(told("refused to fight"), t.refused, "the battle doesn't swallow it");
            assert_eq!(w.tribes[1].pays_to.is_none(), t.refused > 0);
            assert_eq!(told("fought for the"), (t.levied_attack > 0) as u32);
            refused += t.refused;
            if s.raids > 0 {
                raids += 1;
                assert_eq!((t.answered, t.refused, t.levied_attack), (0, 0, 0), "nobody is called on a raid");
            }
            let won = s.land_fights_won + s.conquests > 0;
            if t.levied_attack > 0 {
                land += s.land_fights;
                conquests += conquered;
                lost += !won as u32;
            }
            assert!(won || t.spoils == 0.0, "the beaten bring nothing home");
            if t.spoils > 0.0 {
                land_spoils += s.land_fights;
                conquest_spoils += conquered;
            }
        }
        let seen = [raids, land, conquests, land_spoils, conquest_spoils, refused];
        assert!(seen.iter().all(|&n| n > 0), "{seen:?}, {lost} lost");
    }

    #[test]
    fn no_priest_falls_in_battle() {
        // Whoever goes to a battle may die there, on either side.
        let mut fell = [0; 2];
        for seed in 0..200 {
            let mut w = overlord_and_tributary(seed, true);
            // The chiefs lead, and every other one of the rest serves a faith.
            for t in 0..3 {
                let chief = w.tribes[t].chief;
                for (i, id) in w.tribes[t].members.clone().into_iter().enumerate() {
                    w.sim_mut(id).role = (i % 2 == 0 && Some(id) != chief).then_some(specialists::Role::Priest);
                }
            }
            let priests: HashSet<SimId> = w.sims.iter().filter(|s| specialists::is_priest(s)).map(|s| s.id).collect();
            for _ in 0..40 {
                war_stage(&mut w, 0);
                if w.stats.attacks > 0 {
                    break;
                }
            }
            for s in w.sims.iter().filter(|s| s.death == Some(DeathCause::Raid)) {
                fell[priests.contains(&s.id) as usize] += 1;
            }
        }
        assert!(fell[0] > 100 && fell[1] == 0, "{fell:?}");
    }

    #[test]
    fn a_defensive_call_shows_in_the_chronicle_of_the_battle() {
        let (mut helped, mut refused) = (0, 0);
        for seed in 0..200 {
            let mut w = overlord_and_tributary(seed, true);
            // Now the third tribe comes for the overlord.
            strengthen_the_enemy(&mut w);
            w.tribes[1].members.truncate(6);
            if seed % 2 == 0 {
                // An overlord no stronger than its tributary gets refused.
                let lord = w.tribes[0].chief.unwrap();
                let few: Vec<SimId> = w.tribes[0].members.iter().copied().take(6).collect();
                w.tribes[0].members.retain(|m| *m == lord || few.contains(m));
            }
            w.tribes[1].chief = None;
            for _ in 0..40 {
                war_stage(&mut w, 2);
                // The tributary may give in to them instead, and then fights for them.
                if w.stats.attacks > 0 || w.tribes[1].pays_to.is_none_or(|b| b.to != w.tribes[0].id) {
                    break;
                }
            }
            let t = &w.stats.tribute;
            let told = |what: &str| w.chronicle.iter().filter(|e| e.text.contains(what)).count() as u32;
            assert_eq!(told("refused to help"), t.refused);
            // The overlord comes too, if it was the tributary they attacked.
            assert_eq!(told("helped to defend"), (t.levied_defence + t.helpers > 0) as u32);
            assert_eq!((t.levied_attack, t.spoils), (0, 0.0));
            helped += t.levied_defence;
            refused += t.refused;
        }
        assert!(helped > 0 && refused > 0, "{helped} {refused}");
    }

    /// Food held by everyone, the dead included.
    fn food(w: &World) -> f32 {
        w.sims.iter().map(|s| s.store + s.grain).sum()
    }

    #[test]
    fn tributaries_get_their_share_of_land_won_even_if_the_leader_falls() {
        let mut seen = 0;
        for seed in 0..1500 {
            let mut w = overlord_and_tributary(seed, true);
            let leader = w.tribes[0].chief.unwrap();
            // Whoever comes carries their own share home.
            w.tribes[1].chief = None;
            let before = food(&w);
            for _ in 0..40 {
                war_stage(&mut w, 0);
                if w.stats.attacks > 0 || w.tribes[2].pays_to.is_some() {
                    break;
                }
            }
            let t = &w.stats.tribute;
            if w.stats.land_fights_won == 0 || t.levied_attack == 0 || w.sim(leader).alive {
                continue;
            }
            let theirs: f32 = w.tribes[1].members.iter().map(|&id| w.sim(id).store + w.sim(id).grain).sum();
            if w.tribes[1].members.iter().all(|&id| w.sim(id).alive) {
                seen += 1;
                assert!(t.spoils > 0.0 && theirs > 4.0 * w.tribes[1].members.len() as f32);
                assert!((before - food(&w) - 0.1 * t.spoils).abs() < 0.01);
                assert!(w.tribes[2].pays_to.is_none(), "nobody is left to demand anything");
            }
            if seen >= 3 {
                return;
            }
        }
        panic!("{seen} cases");
    }

    #[test]
    fn a_conquest_with_tributaries_loses_only_the_food_dropped_on_the_way() {
        let mut seen = 0;
        for seed in 0..1500 {
            let mut w = overlord_and_tributary(seed, true);
            w.tribes[0].customs = [1.0; culture::COUNT];
            w.tribes[0].customs[culture::FEROCITY] = 0.0;
            // Burials cost food, and what nobody inherits is lost too, so
            // everyone has the chief for an heir.
            w.cfg.ancestors = false;
            let chief = w.tribes[2].chief.unwrap();
            for id in w.tribes[2].members.clone() {
                w.sim_mut(id).patron = Some(chief).filter(|&c| c != id);
            }
            let before = food(&w);
            for _ in 0..40 {
                war_stage(&mut w, 0);
                if w.stats.attacks > 0 || w.tribes[2].pays_to.is_some() {
                    break;
                }
            }
            let spoils = w.stats.tribute.spoils;
            if w.stats.conquests > 0 && spoils > 0.0 && w.sim(chief).alive {
                seen += 1;
                let lost = before - food(&w);
                assert!((lost - 0.1 * spoils).abs() < 0.01, "{lost} lost of {spoils} carried off");
            }
            if seen >= 5 {
                return;
            }
        }
        panic!("{seen} cases");
    }

    #[test]
    fn tributaries_defend_the_camp_that_is_raided() {
        // Most of the overlord's people live far from its best stocked camp,
        // and its tributary next to one or the other.
        for (tributary_camp, comes) in [(1, true), (11, false)] {
            let mut raids = 0;
            for seed in 0..200 {
                let mut w = overlord_and_tributary(seed, true);
                strengthen_the_enemy(&mut w);
                w.tribes[1].chief = None;
                // Only the overlord can be attacked.
                w.tribes[1].cells.clear();
                w.land.owner[1] = w.tribes[2].id;
                let lord = w.tribes[0].chief.unwrap();
                let (theirs, vassals) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
                for (i, id) in theirs.into_iter().enumerate() {
                    (w.sim_mut(id).camp, w.sim_mut(id).store) = if i < 3 { (0, 200.0) } else { (15, 0.0) };
                }
                for id in vassals {
                    w.sim_mut(id).camp = tributary_camp;
                }
                assert!(w.sim(lord).alive && camp_raided(&w, 0) == Some(0) && main_camp(&w, 0) == Some(15));
                for _ in 0..40 {
                    war_stage(&mut w, 2);
                    if w.stats.attacks > 0 || w.tribes[0].pays_to.is_some() {
                        break;
                    }
                }
                if w.stats.raids > 0 {
                    raids += 1;
                    let t = &w.stats.tribute;
                    assert_eq!(t.answered + t.refused, comes as u32);
                    assert_eq!(t.levied_defence > 0, t.answered > 0);
                }
            }
            assert!(raids > 0, "none for {tributary_camp}");
        }
    }

    #[test]
    fn without_tributaries_nobody_is_called() {
        for seed in 0..60 {
            let mut w = overlord_and_tributary(seed, false);
            for _ in 0..40 {
                war_stage(&mut w, 0);
            }
            let t = &w.stats.tribute;
            assert_eq!((t.answered, t.refused, t.levied_attack, t.levied_defence, t.spoils), (0, 0, 0, 0, 0.0));
        }
    }

    #[test]
    fn a_tributary_among_the_conquerors_can_save_a_relative() {
        let mut w = overlord_and_tributary(1, true);
        for s in &mut w.sims {
            (s.mother, s.father, s.partner) = (None, None, None);
            s.children.clear();
            s.wives.clear();
        }
        let (levied, leader) = (w.tribes[1].members[0], w.tribes[0].chief.unwrap());
        let saved = w.tribes[2].members[0];
        w.sim_mut(levied).age = 400;
        w.sim_mut(levied).traits.set(Trait::KinPreference, 100.0);
        w.sim_mut(saved).mother = Some(levied);
        absorb(&mut w, 0, 2, leader, &[leader, levied], &[0.0; culture::COUNT]);
        assert!(w.sim(saved).alive);
        assert_eq!(w.stats.saved_by_kin, 1);
        assert!(w.tribes[1].members.contains(&levied), "they stay in their own tribe");
    }

    #[test]
    fn a_conquered_chief_no_longer_reigns() {
        let mut w = two_tribes();
        let (victors, beaten) = (w.tribes[1].members.clone(), w.tribes[0].members.clone());
        let (theirs, ours) = (w.tribes[0].id, w.tribes[1].id);
        let chief = *beaten.iter().find(|&&id| w.sim(id).is_female()).expect("one who is spared");
        w.month = 100;
        (w.tribes[0].chief, w.tribes[0].chief_since) = (Some(chief), 40);
        w.reigns = vec![(theirs, chief, 40, None), (ours, victors[0], 0, None)];
        w.tribes[1].customs = [0.0, 0.0, 0.5, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let customs = w.tribes[1].customs;
        absorb(&mut w, 1, 0, victors[0], &victors, &customs);
        assert!(w.sim(chief).alive && w.tribes[0].chief.is_none());
        assert_eq!(w.reigns, [(theirs, chief, 40, Some(100)), (ours, victors[0], 0, None)]);
        assert_eq!(w.stats.reigns, [60]);
        assert!(w.sim(chief).patron.is_some(), "and answers to someone now");
    }

    fn granary(w: &mut World, t: usize, cell: usize, food: f32) {
        let keeper = w.tribes[t].members[0];
        w.tribes[t].granaries.insert(cell, granary::Granary { keeper, food, by_need: true });
    }

    fn food_in(w: &World, t: usize) -> Vec<(usize, f32)> {
        w.tribes[t].granaries.iter().map(|(&c, g)| (c, g.food)).collect()
    }

    #[test]
    fn granaries_go_to_whoever_takes_the_people_in_or_beats_them() {
        let stocked = || {
            let mut w = two_tribes();
            w.cfg.household_stores = true;
            granary(&mut w, 0, 2, 3.0);
            granary(&mut w, 0, 5, 1.0);
            granary(&mut w, 1, 5, 4.0);
            w
        };
        let mut w = stocked();
        let sponsor = w.tribes[1].members[0];
        move_in(&mut w, 0, 1, sponsor);
        assert_eq!((food_in(&w, 0), food_in(&w, 1)), (vec![], vec![(2, 3.0), (5, 5.0)]));
        let mut w = stocked();
        let victors = w.tribes[1].members.clone();
        absorb(&mut w, 1, 0, victors[3], &victors, &[0.0; culture::COUNT]);
        assert_eq!((food_in(&w, 0), food_in(&w, 1)), (vec![], vec![(2, 3.0), (5, 5.0)]));
        assert_eq!((w.tribes[1].granaries[&2].keeper, w.tribes[1].granaries[&5].keeper), (victors[3], victors[0]));
    }

    #[test]
    fn the_last_household_to_leave_a_camp_takes_over_its_granary() {
        let mut w = two_tribes();
        (w.cfg.household_stores, w.cfg.camps) = (true, true);
        let m = w.tribes[0].members.clone();
        for &id in &m {
            w.sim_mut(id).camp = 2;
        }
        granary(&mut w, 0, 2, 3.0);
        let sponsor = w.tribes[1].members[0];
        move_household(&mut w, 0, 1, &m[..1], sponsor);
        assert_eq!(food_in(&w, 0), [(2, 3.0)], "others still eat there");
        move_household(&mut w, 0, 1, &m[1..], sponsor);
        assert_eq!((food_in(&w, 0), food_in(&w, 1)), (vec![], vec![(2, 3.0)]));
    }

    #[test]
    fn captors_do_not_get_the_food_of_a_captives_hearth() {
        for bondage in [false, true] {
            // The wife, then her husband, then a man who lives alone.
            for taken in 0..3 {
                let mut w = two_tribes();
                (w.cfg.household_stores, w.cfg.bondage) = (true, bondage);
                for t in 0..2 {
                    for id in w.tribes[t].members.clone() {
                        let s = w.sim_mut(id);
                        (s.age, s.sex, s.tribe, s.store, s.mother, s.father, s.partner) = (300, crate::sim::Sex::Male, t as u32, 0.0, None, None, None);
                        (s.wives, s.children) = (Vec::new(), Vec::new());
                    }
                }
                let (husband, wife, kin, captor) = (w.tribes[0].members[0], w.tribes[0].members[1], w.tribes[0].members[2], w.tribes[1].members[0]);
                w.sim_mut(wife).sex = crate::sim::Sex::Female;
                marriage::marry(&mut w, husband, wife);
                (w.sim_mut(husband).store, w.sim_mut(kin).store) = (9.0, 4.0);
                let captive = [wife, husband, kin][taken];
                if taken == 2 {
                    w.sim_mut(kin).mother = Some(wife);
                }
                if bondage {
                    bondage::capture(&mut w, 0, 1, captive, captor);
                } else {
                    crate::household::torn_away(&mut w, 1, captive);
                    move_sim(&mut w, 0, 1, captive);
                }
                assert!(w.tribes[1].members.contains(&captive));
                let theirs: f32 = w.tribes[1].members.iter().map(|&id| w.sim(id).store).sum();
                assert_eq!(theirs, 0.0, "bondage {bondage}, {taken}");
                let expected = [(9.0, 0.0, 4.0), (0.0, 9.0, 4.0), (13.0, 0.0, 0.0)][taken];
                assert_eq!((w.sim(husband).store, w.sim(wife).store, w.sim(kin).store), expected, "bondage {bondage}, {taken}");
                assert_eq!(marriage::married(w.sim(husband), wife), taken == 2);
            }
        }
    }

    #[test]
    fn carry_off_shares_explicit_cap_across_stores_granary_and_hoard() {
        let mut w = two_tribes();
        w.cfg.household_stores = true;
        let victim = w.tribes[0].members[0];
        let leader = w.tribes[1].members[0];
        let party = w.tribes[1].members.clone();
        w.sim_mut(victim).store = 5.0;
        w.sim_mut(victim).grain = 0.0;
        let cell = w.sim(victim).camp;
        w.hoards.push(crate::speculation::Hoard {
            owner: crate::speculation::Owner::Person(victim),
            cell,
            tribe: w.tribes[0].id,
            food: 20.0,
            paid: 10.0,
            made: 0.0,
            hunch: 0.0,
            windfall: 0.0,
            told: 0,
        });
        let took_capped = carry_off(&mut w, &[victim], leader, &party, 1.0, 100.0, Some(10.0));
        assert!((took_capped - 10.0).abs() < 1e-3, "explicit cap binds across stores + hoard: {took_capped}");
        assert!((w.hoards[0].food - 15.0).abs() < 1e-3, "surplus hoard food remains");

        // With `cap: None`, speculation hoard uses its own carry room (B1 land parity).
        w.sim_mut(victim).store = 100.0;
        w.hoards[0].food = 10.0;
        let took_uncapped = carry_off(&mut w, &[victim], leader, &party, 1.0, 1.0, None);
        assert!(took_uncapped > party.len() as f32, "uncapped carry_off lets speculation use its own room: {took_uncapped}");
    }

    #[test]
    fn rowed_raid_galley_count_sets_hold_and_surrender_stays_uncapped() {
        let mut w = ships::tests::world();
        let (here, there) = (ships::tests::HERE, ships::tests::THERE);
        ships::tests::moor(&mut w, 0, here, ships::Hull::Galley);
        assert_eq!(ships::galleys_for(&w, 0, there), 1);
        ships::tests::moor(&mut w, 0, here, ships::Hull::Galley);
        assert_eq!(ships::galleys_for(&w, 0, there), 2);

        w.cfg.public_works = true;
        let victims = w.tribes[1].members.clone();
        let party = w.tribes[0].members.clone();
        let leader = party[0];
        let t = publicworks::temple(&mut w, 1, there, victims[0]);
        w.public_works.all[t].tribe = w.tribes[1].id;
        w.public_works.all[t].food = 500.0;
        let before = w.public_works.all[t].food;
        surrender(&mut w, 0, 1, leader, &party, there, false, 3);
        let taken = before - w.public_works.all[t].food;
        assert!(taken > 2.0 * ships::Hull::Galley.hold(), "surrender opens the gates and stays uncapped: {taken}");
    }
}
