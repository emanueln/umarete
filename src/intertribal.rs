//! Relations between tribes of hunter-gatherers: expanding into open land and
//! shifting range, raids for food and captives, rare wars of conquest,
//! marriages across tribal lines, and households fleeing hunger to a neighbour.
//!
//! Each pair of tribes has a relation from -1 (hostile) to +1 (friendly).
//! Raids sour it; marriages warm it; it drifts back towards neutral.

use crate::genes::Trait;
use crate::land::NO_OWNER;
use crate::{culture, exchange, life, marriage};
use crate::sim::{DeathCause, SimId, ages};
use crate::social::{self, Factions};
use crate::world::World;
use rand::Rng;
use rand::seq::SliceRandom;

/// Monthly chance a crowded tribe claims an open parcel next to it.
const EXPAND_RATE: f64 = 0.2;
/// Population per unit of capacity above which a tribe wants more land.
const CROWDED: f32 = 0.8;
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
/// Defenders fighting on home ground count for this much more.
const HOME_ADVANTAGE: f32 = 1.25;
/// Chance each fighter on the losing side dies; and on the winning side.
const LOSER_CASUALTIES: f64 = 0.12;
const WINNER_CASUALTIES: f64 = 0.04;
/// Share of the victims' stores a successful raid carries off, and the most each raider can carry.
const LOOT_SHARE: f32 = 0.5;
const LOOT_PER_RAIDER: f32 = 3.0;
/// Raiders per captive taken, and the most captives per raid.
const RAIDERS_PER_CAPTIVE: usize = 4;
const MAX_CAPTIVES: usize = 3;
/// Captives are taken young (under 25) and bound to their captor for 10 years.
const CAPTIVE_MAX_AGE: u32 = 300;
/// Captives are at least old enough to forage: raiders don't carry off infants.
const CAPTIVE_MIN_AGE: u32 = ages::FORAGING;
/// Chance each captive taken is a girl or young woman, if there is one to take.
const FEMALE_CAPTIVES: f64 = 0.8;
const BOND_MONTHS: u32 = 120;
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
/// A refuge must be at most this crowded relative to home.
const REFUGE_DENSITY: f32 = 0.8;
/// Newcomers stay at least this long before moving on.
const SETTLE_MONTHS: u32 = 60;

pub fn intertribal_stage(world: &mut World) {
    expand_and_shift(world);
    let mut order: Vec<usize> = (0..world.tribes.len()).collect();
    order.shuffle(&mut world.rng);
    for a in order {
        if !world.tribes[a].members.is_empty() {
            war_stage(world, a);
        }
    }
    intermarriage(world);
    emigration(world);
    for r in world.relations.values_mut() {
        *r *= RELATION_DECAY;
    }
}

fn born_count(world: &World, t: usize) -> usize {
    world.tribes[t].members.iter().filter(|&&id| world.sim(id).alive && world.sim(id).is_born()).count()
}

/// Crowded tribes claim open land next to them. Once a year, a band may also
/// abandon its poorest parcel for better open land beside its range.
fn expand_and_shift(world: &mut World) {
    for t in 0..world.tribes.len() {
        let territory = world.land.capacity_of(&world.tribes[t].cells);
        let crowded = born_count(world, t) as f32 > CROWDED * territory;
        let frontier = world.land.open_frontier(&world.tribes[t].cells);
        if crowded && !frontier.is_empty() && world.rng.gen_bool(EXPAND_RATE) {
            let mut tribe = std::mem::replace(&mut world.tribes[t], crate::world::Tribe::new(u32::MAX, world.cfg.election));
            world.claim(&mut tribe, frontier[0]);
            world.tribes[t] = tribe;
            world.stats.expansions += 1;
            continue;
        }
        if world.month.is_multiple_of(12) && world.tribes[t].cells.len() > 1 {
            let land = &world.land;
            let cells = &world.tribes[t].cells;
            let worst = (0..cells.len()).min_by(|&a, &b| land.fertility[cells[a]].total_cmp(&land.fertility[cells[b]]));
            if let (Some(w), Some(&best)) = (worst, frontier.first())
                && land.fertility[best] > land.fertility[cells[w]] * 1.2
            {
                let old = world.tribes[t].cells.swap_remove(w);
                world.land.owner[old] = NO_OWNER;
                world.land.owner[best] = world.tribes[t].id;
                world.tribes[t].cells.push(best);
            }
        }
    }
}

/// Whether tribe `a` has reason to fight `b` for land, and for which parcel:
/// `b`'s most fertile parcel on their shared border. The want grows with how
/// crowded `a` is and how much better the parcel is than `a`'s own land. With
/// open land still to claim, only a clearly better parcel is worth a fight.
/// A tribe's last parcel can only be taken by conquest.
fn land_motive(world: &World, a: usize, b: usize) -> Option<(usize, f32)> {
    let (mine, theirs) = (&world.tribes[a], &world.tribes[b]);
    if theirs.cells.len() < 2 || mine.cells.is_empty() {
        return None;
    }
    let land = &world.land;
    let cell = theirs
        .cells
        .iter()
        .copied()
        .filter(|&c| land.neighbours(c).iter().any(|&n| land.owner[n] == mine.id))
        .max_by(|&x, &y| land.fertility[x].total_cmp(&land.fertility[y]))?;
    let own_fertility = mine.cells.iter().map(|&c| land.fertility[c]).sum::<f32>() / mine.cells.len() as f32;
    let gain = (land.fertility[cell] / own_fertility - 1.0).max(0.0);
    let crowding = (born_count(world, a) as f32 / land.capacity_of(&mine.cells).max(0.01) - CROWDED).max(0.0);
    if gain < LAND_GAIN && !land.open_frontier(&mine.cells).is_empty() {
        return None;
    }
    let want = crowding + gain;
    (want > 0.0).then_some((cell, want))
}

/// Food a raid could carry off: the tribe store plus its networks' stores.
fn stores(world: &World, t: usize) -> f32 {
    world.tribes[t].food_store + world.tribes[t].members.iter().map(|&id| world.sim(id).store).sum::<f32>()
}

/// Strength a tribe can expect to field in its own defence.
fn defence(world: &World, t: usize) -> f32 {
    let turnout = defence_turnout(world.tribes[t].cohesion);
    let power: f32 = world.tribes[t]
        .members
        .iter()
        .map(|&id| world.sim(id))
        .filter(|s| s.alive && s.is_adult())
        .map(|s| social::fighting_power(s, world.tribes[t].division))
        .sum();
    power * turnout * HOME_ADVANTAGE
}

/// Everyone defends their home; cohesion decides how many turn out.
fn defence_turnout(cohesion: f32) -> f32 {
    (0.3 + 0.5 * cohesion).min(1.0)
}

/// The leader who could take a tribe to war: the chief, or failing that the
/// leader of the strongest ambitious faction.
fn war_leader(world: &World, f: &Factions) -> Option<usize> {
    if let Some(c) = world.tribe.chief.and_then(|c| f.pos_of(c)) {
        return Some(c);
    }
    (0..f.len())
        .filter(|&i| f.root[i] as usize == i && world.sim(f.adults[i]).t(Trait::Ambition) > 50.0)
        .max_by(|&a, &b| f.expected[a].total_cmp(&f.expected[b]))
}

#[derive(Clone, Copy)]
enum Attack {
    Raid,
    /// A fight over one border parcel.
    Land(usize),
    Conquest,
}

/// A tribe's leader weighs raiding or attacking each neighbour. Hunger, rich
/// stores next door, hostility and good odds all push towards a raid; friendly
/// relations hold it back. Conquest takes a chief, enmity and crushing odds.
fn war_stage(world: &mut World, a: usize) {
    let my_id = world.tribes[a].id;
    let neighbours: Vec<usize> = world
        .land
        .neighbouring_tribes(&world.tribes[a].cells, my_id)
        .into_iter()
        .filter_map(|id| world.tribe_index(id))
        .filter(|&b| !world.tribes[b].members.is_empty())
        .collect();
    if neighbours.is_empty() {
        return;
    }

    // Measured before `activate` swaps this tribe out of `world.tribes`.
    let motives: Vec<Option<(usize, f32)>> = neighbours.iter().map(|&b| land_motive(world, a, b)).collect();
    let own_defence = defence(world, a);

    world.activate(a);
    let f = Factions::build(world);
    let Some(leader_pos) = war_leader(world, &f) else {
        f.release(world);
        world.activate(a);
        return;
    };
    let leader = f.adults[leader_pos];
    let is_chief = world.tribe.chief == Some(leader);
    let own_hunger = {
        let m = &world.tribe.members;
        m.iter().map(|&id| world.sim(id).starvation.max(0.0)).sum::<f32>() / m.len().max(1) as f32
    };
    let drive = ((world.sim(leader).t(Trait::Ambition) - 50.0) / 50.0).max(0.0) as f64;
    let attack_strength = f.expected[leader_pos];
    // Young men without wives push for raids: captive women are wives.
    let bachelors = {
        let men: Vec<_> = f.adults.iter().map(|&id| world.sim(id)).filter(|s| !s.is_female()).collect();
        men.iter().filter(|s| s.partner.is_none()).count() as f32 / men.len().max(1) as f32
    };

    // Each motive against each neighbour is its own monthly chance; a weak
    // motive is not crowded out by a stronger one against someone else.
    let mut options: Vec<(usize, Attack, f64)> = Vec::new();
    for (&b, &motive) in neighbours.iter().zip(&motives) {
        let relation = world.relation(my_id, world.tribes[b].id);
        let odds = attack_strength / defence(world, b).max(1.0);
        let wealth = (stores(world, b) / (world.tribes[b].members.len() as f32 + 1.0)).min(2.0);
        let hostility = (-relation).max(0.0);
        let raid = RAID_RATE
            * drive
            * (0.3 + own_hunger + 0.5 * wealth + hostility + BACHELOR_DRIVE * bachelors) as f64
            * ((odds / 2.0).clamp(0.0, 1.0) as f64).powi(2)
            * (1.0 - relation.max(0.0)) as f64;
        options.push((b, Attack::Raid, raid));
        if let Some((cell, want)) = motive {
            // Hunting grounds are taken and held by the whole band.
            let odds = (attack_strength + own_defence / HOME_ADVANTAGE) / defence(world, b).max(1.0);
            let fight = LAND_RATE
                * (0.5 + drive)
                * want.min(1.5) as f64
                * ((odds / 2.0).clamp(0.0, 1.0) as f64).powi(2)
                * (1.0 - relation.max(0.0)) as f64;
            options.push((b, Attack::Land(cell), fight));
        }
        // A war of conquest is fought by the whole band, like a fight for land.
        let band_odds = attack_strength.max(own_defence / HOME_ADVANTAGE) / defence(world, b).max(1.0);
        if is_chief && relation < 0.0 && band_odds >= CONQUEST_ODDS && world.sim(leader).t(Trait::Ambition) >= 60.0 {
            let conquest = CONQUEST_RATE * drive * (band_odds / CONQUEST_ODDS).min(2.0) as f64 * hostility as f64;
            options.push((b, Attack::Conquest, conquest));
        }
    }
    options.retain(|&(_, _, p)| world.rng.gen_bool(p.clamp(0.0, 1.0)));
    let Some((b, attack, _)) = options.choose(&mut world.rng).cloned() else {
        f.release(world);
        world.activate(a);
        return;
    };

    // The war party: the leader and their following; for land or conquest,
    // every adult who turns out as well.
    // Where fighting is men's work, most women stay behind (the leader still leads).
    let division = world.tribe.division;
    let mut party = vec![leader];
    party.extend(f.rally(world, leader_pos, &[]));
    if matches!(attack, Attack::Conquest | Attack::Land(_)) {
        let turnout = defence_turnout(world.tribe.cohesion) as f64;
        for &id in &f.adults {
            if !party.contains(&id) && world.rng.gen_bool(turnout) {
                party.push(id);
            }
        }
    }
    let rallied = std::mem::take(&mut party);
    for id in rallied {
        if id == leader || world.rng.gen_bool(culture::fights(world.sim(id), division) as f64) {
            party.push(id);
        }
    }
    f.release(world);
    world.activate(a);

    let defenders: Vec<SimId> = {
        let turnout = defence_turnout(world.tribes[b].cohesion) as f64;
        let division = world.tribes[b].division;
        let adults: Vec<SimId> =
            world.tribes[b].members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
        adults
            .into_iter()
            .filter(|&id| world.rng.gen_bool(turnout * culture::fights(world.sim(id), division) as f64))
            .collect()
    };
    let won = battle(world, &party, &defenders);
    let their_id = world.tribes[b].id;
    world.shift_relation(my_id, their_id, -RAID_HOSTILITY);
    match attack {
        Attack::Raid => {
            world.stats.raids += 1;
            if won && world.sim(leader).alive {
                world.stats.raids_won += 1;
                plunder(world, a, b, leader, &party);
            }
        }
        Attack::Land(cell) => {
            world.stats.land_fights += 1;
            if won && world.land.owner[cell] == their_id {
                world.stats.land_fights_won += 1;
                world.tribes[b].cells.retain(|&c| c != cell);
                world.land.owner[cell] = my_id;
                world.tribes[a].cells.push(cell);
            }
        }
        Attack::Conquest => {
            if won && world.sim(leader).alive {
                world.stats.conquests += 1;
                absorb(world, a, b, leader);
            } else {
                world.stats.conquests_failed += 1;
            }
        }
    }
}

/// Attackers against defenders, both sides as a body. The chance of winning
/// follows each side's combat power (defenders get a home advantage), and
/// both sides take casualties, the losers far more.
fn battle(world: &mut World, attackers: &[SimId], defenders: &[SimId]) -> bool {
    let power = |side: &[SimId]| side.iter().map(|&id| world.sim(id).combat_power()).sum::<f32>();
    let (att, def) = (power(attackers).powf(1.5), (power(defenders) * HOME_ADVANTAGE).powf(1.5));
    let won = def <= 0.0 || world.rng.gen_bool((att / (att + def)) as f64);
    let (losers, winners) = if won { (defenders, attackers) } else { (attackers, defenders) };
    for &id in losers {
        if world.rng.gen_bool(LOSER_CASUALTIES) {
            world.kill(id, DeathCause::Raid);
        }
    }
    for &id in winners {
        if world.rng.gen_bool(WINNER_CASUALTIES) {
            world.kill(id, DeathCause::Raid);
        }
    }
    won
}

/// A successful raid carries off food and young captives. The loot goes into
/// the raid leader's network store (or the tribe's), and the captives become
/// the leader's bound clients.
fn plunder(world: &mut World, a: usize, b: usize, leader: SimId, party: &[SimId]) {
    let raiders = party.iter().filter(|&&id| world.sim(id).alive).count();
    let available = stores(world, b);
    let take = (available * LOOT_SHARE).min(raiders as f32 * LOOT_PER_RAIDER);
    if available > 0.0 && take > 0.0 {
        let fraction = take / available;
        world.tribes[b].food_store *= 1.0 - fraction;
        for &id in &world.tribes[b].members.clone() {
            world.sim_mut(id).store *= 1.0 - fraction;
        }
        let keeper = social::leader_of(world, leader);
        world.sim_mut(keeper).store += take;
        world.sim_mut(leader).prestige += take * 0.25;
        world.stats.loot += take;
    }

    // Captives: children old enough to walk the distance and young adults,
    // mostly girls and young women.
    let chief = world.tribes[b].chief;
    let (mut women, mut men): (Vec<SimId>, Vec<SimId>) = world.tribes[b]
        .members
        .iter()
        .copied()
        .filter(|&id| {
            let s = world.sim(id);
            s.alive && (CAPTIVE_MIN_AGE..CAPTIVE_MAX_AGE).contains(&s.age) && Some(id) != chief
        })
        .partition(|&id| world.sim(id).is_female());
    women.shuffle(&mut world.rng);
    men.shuffle(&mut world.rng);
    let month = world.month;
    for _ in 0..(raiders / RAIDERS_PER_CAPTIVE).min(MAX_CAPTIVES) {
        let first_women = world.rng.gen_bool(FEMALE_CAPTIVES);
        let captive = match (first_women, women.is_empty(), men.is_empty()) {
            (_, true, true) => break,
            (true, false, _) | (false, false, true) => women.pop(),
            _ => men.pop(),
        }
        .expect("one list is non-empty");
        move_sim(world, b, a, captive);
        let s = world.sim_mut(captive);
        s.patron = Some(leader);
        s.bound_until = month + BOND_MONTHS;
        world.stats.captives += 1;
        if world.sim(captive).is_female() {
            world.stats.female_captives += 1;
            marry_captive(world, a, captive, leader, party);
        }
    }
}

/// Marriage by capture: a captive woman of age is taken as a wife by a man of
/// the war party who is single or whom custom allows another wife, the leader
/// first. She is bound to her husband.
fn marry_captive(world: &mut World, a: usize, captive: SimId, leader: SimId, party: &[SimId]) {
    let month = world.month;
    if !world.sim(captive).is_adult() || world.sim(captive).partner.is_some() {
        return;
    }
    let polygyny = world.tribes[a].polygyny;
    let standing = world.tribes[a].standing.clone();
    let can_marry = |world: &World, id: SimId| {
        let s = world.sim(id);
        s.alive
            && !s.is_female()
            && s.is_adult()
            && !s.is_grieving(month)
            && world.tribes[a].members.contains(&id)
            && (s.partner.is_none() || marriage::may_take_wife(s, polygyny, standing.get(&id).copied().unwrap_or(0.0)))
    };
    let husband = if can_marry(world, leader) {
        Some(leader)
    } else {
        let eligible: Vec<SimId> = party.iter().copied().filter(|&id| can_marry(world, id)).collect();
        eligible.choose(&mut world.rng).copied()
    };
    let Some(husband) = husband else { return };
    if world.sim(husband).partner.is_some() {
        world.stats.co_wives += 1;
    }
    marriage::marry(world, husband, captive);
    world.stats.most_wives = world.stats.most_wives.max(marriage::wife_count(world.sim(husband)) as u32);
    world.sim_mut(captive).patron = Some(husband);
    world.stats.captive_wives += 1;
}

/// Conquest: the defeated tribe and its land are absorbed. Its chief and
/// faction leaders become the conqueror's clients (vassals), nursing a grievance.
fn absorb(world: &mut World, a: usize, b: usize, conqueror: SimId) {
    let loser_chief = world.tribes[b].chief;
    if loser_chief.is_some() {
        let since = world.tribes[b].chief_since;
        world.stats.reigns.push(world.month - since);
    }
    let all = std::mem::take(&mut world.tribes[b].members);
    let (loser_id, winner_id, month) = (world.tribes[b].id, world.tribes[a].id, world.month);
    if let Some(branch) = world.branch_mut(loser_id) {
        branch.ended = Some((month, Some(winner_id)));
    }
    // The battle's dead are left behind, and an unborn child dies with its mother.
    for &id in &all {
        if !world.sim(id).alive
            && let Some(fetus) = world.sim(id).carrying
        {
            world.kill(fetus, DeathCause::MotherDied);
        }
    }
    let members: Vec<SimId> = all.into_iter().filter(|&id| world.sim(id).alive).collect();
    for &id in &members {
        let s = world.sim(id);
        if s.is_adult() && (s.patron.is_none() || Some(id) == loser_chief) {
            let s = world.sim_mut(id);
            s.patron = Some(conqueror);
            s.grievance = 1.0;
        }
    }
    world.tribes[a].members.extend(members);
    let cells = std::mem::take(&mut world.tribes[b].cells);
    let id = world.tribes[a].id;
    for &c in &cells {
        world.land.owner[c] = id;
    }
    world.tribes[a].cells.extend(cells);
    let store = std::mem::take(&mut world.tribes[b].food_store);
    world.tribes[a].food_store += store;
    world.tribes[b].chief = None;
}

/// Move one sim (and an unborn child) from tribe `from` to tribe `to`.
/// Ties to those left behind lapse; debts left behind are defaults.
fn move_sim(world: &mut World, from: usize, to: usize, id: SimId) {
    let mut moving = vec![id];
    moving.extend(world.sim(id).carrying);
    world.tribes[from].members.retain(|m| !moving.contains(m));
    world.tribes[to].members.extend(&moving);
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
    // A leader leaving takes nothing: their network's store stays behind.
    let store = std::mem::take(&mut world.sim_mut(id).store);
    world.tribes[from].food_store += store;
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
        for their_id in world.land.neighbouring_tribes(&world.tribes[a].cells, my_id) {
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
            if !life::wants_to_approach(world.sim(man), world.sim(woman)) || !life::accepts(world.sim(woman), world.sim(man)) {
                continue;
            }
            // Either spouse may be the one to move.
            if world.rng.gen_bool(0.5) {
                move_sim(world, women_from, men_from, woman);
                exchange::keep_ties(world, woman, women_from);
            } else {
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
            .land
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
            })
            .collect();
        for adult in hungry {
            if !world.tribes[a].members.contains(&adult) || !world.rng.gen_bool(EMIGRATION_RATE) {
                continue;
            }
            let b = *refuges.choose(&mut world.rng).expect("non-empty");
            let Some(sponsor) = find_sponsor(world, b) else {
                world.stats.refused += 1;
                continue;
            };
            let household = household(world, a, adult);
            let couples = marriage::couples_among(world, &household);
            world.stats.emigrants += household.len() as u32;
            for &id in &household {
                move_sim(world, a, b, id);
            }
            // Moving one by one parts couples for a moment; they are together again.
            for (man, wife) in couples {
                marriage::marry(world, man, wife);
            }
            for &id in &household {
                if world.sims[id as usize].is_adult() {
                    exchange::keep_ties(world, id, a);
                }
            }
            // The sponsor takes the newcomers' adults in as clients.
            for &id in &household {
                if world.sims[id as usize].is_adult() {
                    social::change_patron(world, id, Some(sponsor));
                }
            }
        }
    }
}

/// Whether a sim would take in strangers: generous, and not partial to kin.
fn openness(world: &World, id: SimId) -> f64 {
    let s = world.sim(id);
    (s.t(Trait::Generosity) / 100.0 * (1.0 - s.t(Trait::KinPreference) / 100.0)) as f64
}

/// Refugees are let in only if someone in the host tribe agrees to sponsor them,
/// and its chief, if it has one, doesn't turn them away. Both choices come from
/// the hosts' genes: an open, generous band takes most comers, a clannish one few.
fn find_sponsor(world: &mut World, b: usize) -> Option<SimId> {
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
fn household(world: &World, t: usize, adult: SimId) -> Vec<SimId> {
    let members = &world.tribes[t].members;
    let mut out = vec![adult];
    let mut i = 0;
    while i < out.len() {
        for p in marriage::spouses(world.sim(out[i])) {
            if members.contains(&p) && world.tribes[t].chief != Some(p) && !out.contains(&p) {
                out.push(p);
            }
        }
        i += 1;
    }
    for &m in members {
        let s = world.sim(m);
        if s.alive && s.is_born() && !s.is_adult() && (s.mother.is_some_and(|x| out.contains(&x)) || s.father.is_some_and(|x| out.contains(&x))) {
            out.push(m);
        }
    }
    out
}



#[cfg(test)]
mod tests {
    use super::*;
    use crate::politics::ElectionMethod;
    use crate::world::{Config, Tribe};

    /// Two tribes of 10: tribe 0 crammed onto the best parcel, tribe 1 holding all the rest.
    fn two_tribes() -> World {
        let cfg = Config {
            capacity: 100.0,
            grid: 4,
            starting_population: 20,
            years: 0,
            election: ElectionMethod::Tournament,
            forced_policy: None,
            challenges: true,
            mutation_rate: 0.01,
            spoilage: 0.05,
        };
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
        plunder(&mut w, 1, 0, leader, &raiders);
        assert!(w.tribes[0].members.contains(&infant), "infants are not carried off");
        assert!(w.tribes[1].members.contains(&woman));
        assert_eq!(w.sim(woman).partner, Some(leader), "the single leader takes her as a wife");
        assert_eq!(w.sim(woman).patron, Some(leader));
        assert!(w.sim(woman).is_bound(w.month));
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

    #[test]
    fn a_crowded_tribe_wants_its_neighbours_border_land() {
        let w = two_tribes();
        let (cell, want) = land_motive(&w, 0, 1).expect("tribe 0 is crowded with nowhere to expand");
        assert!(want > 0.0);
        assert!(w.land.neighbours(cell).contains(&w.tribes[0].cells[0]), "the parcel is on the shared border");
        assert_eq!(w.land.owner[cell], 1);
        assert!(land_motive(&w, 1, 0).is_none(), "a tribe's last parcel is taken only by conquest");
    }
}
