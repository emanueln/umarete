//! What kind of rule grows out of how people live.
//!
//! Nothing here asks what age it is. A band that moves about stays among equals. Settled people
//! under a chief, who come to look up to their betters and see a chief's child follow them, come to
//! hold that it should be so; where a few camps or houses stand about level, the oldest speaks; where
//! many camps of equals live side by side, everybody has a say. How the seat is filled when it is
//! empty (`Tribe::election`) is thus something a people comes to, and may leave again.
//!
//! What speaks for each way of ruling (see `statecraft`) also needs something to stand on:
//!
//! - **priests rule** only where there is a great temple or written records. A mound and a few
//!   shamans make a devout ruler sacred, not a priesthood;
//! - **a council** can sit as soon as there are two houses, or two camps with someone to speak for
//!   them, among people settled under a chief;
//! - **kings** are helped by scribes, a blessed and devout ruler, those who pay tribute, and a
//!   hostile neighbour. A dynasty, records or far lands leave the nobles less to say against it;
//! - **a league** suits camps that think little of rank, or that fear a bigger neighbour;
//! - **law, coin and forums** keep houses at the head of things beside kings.
//!
//! And rule turns into other rule. Someone who won't go when their term is up, among people used to
//! bowing, is king from then on. A king turned out, or a rule ended by force, where there are houses
//! enough to share it, gives way to them and not to nobody.
//!
//! With `--no-polities` none of this happens. Rolls are on `World::polities_rng`.

use crate::camp::{self, NO_CAMP};
use crate::culture;
use crate::guilds;
use crate::politics::ElectionMethod;
use crate::publicworks;
use crate::sim::SimId;
use crate::specialists;
use crate::statecraft::{self, Regime};
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;

/// Monthly chance that a people whose life asks for another way of filling the seat comes to it.
const DRIFTS: f64 = 1.0 / 120.0;
/// How much people hold with rank before a chief's child follows as of right, and before a dynasty
/// is not needed for that; below which the oldest speaks, and below which everybody does.
const BORN_TO_IT: f32 = 0.45;
const BOWED: f32 = 0.6;
const LEVEL: f32 = 0.25;
/// Grown people in a camp for it to count.
const SUBSTANTIAL: usize = 10;
/// How far records have to be kept for priests to rule by them, or a king to lean on them.
const RECORDS: f32 = 0.25;
/// What having none of what a crown rests on says against one.
const BARE: f32 = 0.1;
/// What people need to hold with rank for someone who won't go to be king.
const BOWS: f32 = 0.4;
/// Relation at which a neighbour is a threat, and how much bigger one that is feared is.
const HOSTILE: f32 = -0.05;
const FEARED: f32 = 1.15;

/// The ways of living and ruling that are kept count of: `(band, chiefs, hereditary chiefs)` and
/// then each `Regime` after `Chiefs`.
pub const KINDS: usize = 8;
pub const KIND_NAMES: [&str; KINDS] = ["band", "chiefdom", "hereditary chiefdom", "kingship", "council", "merchants", "temple", "league"];

/// What came of it, over a run. Kept whether or not this is switched on, to compare the two.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Tribe-months of each way, by the age the people lived in.
    pub months: [[u32; KINDS]; crate::eras::ERAS],
    /// Times a people went from one way of ruling to another, `[from][to]` by `Regime`.
    pub turns: [[u32; 6]; 6],
    /// Times a people came to fill its seat in a new way, by `ElectionMethod::ALL`.
    pub customs: [u32; 4],
    /// Kings made by someone who would not go, and councils and merchants who took over from a
    /// rule that was ended.
    pub kept_on: u32,
    pub houses_after: u32,
}

pub fn on(world: &World) -> bool {
    world.cfg.polities
}

// ---- How the seat is filled ----

/// Grown people in each substantial camp, the largest first.
fn camps(world: &World) -> Vec<usize> {
    let grown = |m: &[SimId]| m.iter().filter(|&&id| world.sim(id).is_adult()).count();
    let mut n: Vec<usize> = camp::camps(world).into_iter().filter(|(c, _)| *c != NO_CAMP).map(|(_, m)| grown(&m)).filter(|&n| n >= SUBSTANTIAL).collect();
    n.sort_unstable_by(|a, b| b.cmp(a));
    n
}

/// Noble houses of the active tribe with more than one in them.
fn standing_houses(world: &World) -> usize {
    world.noble_houses.iter().filter(|h| h.ended.is_none() && h.tribe == world.tribe.id && h.members.len() > 1).count()
}

/// Whether the chief is the child of someone who had the seat.
fn dynasty(world: &World) -> bool {
    let Some(c) = world.tribe.chief else { return false };
    let s = world.sim(c);
    let id = world.tribe.id;
    world.reigns.iter().any(|r| r.0 == id && (s.mother == Some(r.1) || s.father == Some(r.1)))
}

/// The way of filling the seat that how the active tribe lives asks for, if it asks for any.
fn asks_for(world: &World) -> Option<ElectionMethod> {
    let rank = world.tribe.customs[culture::HIERARCHY];
    let camps = camps(world);
    if rank >= BOWED || rank >= BORN_TO_IT && dynasty(world) {
        return Some(ElectionMethod::Hereditary);
    }
    if (LEVEL..BORN_TO_IT).contains(&rank) {
        // Houses, or the two biggest camps, about level.
        let level = standing_houses(world) >= 2 || camps.len() >= 2 && camps[1] * 2 >= camps[0];
        return level.then_some(ElectionMethod::Elder);
    }
    (rank < LEVEL && camps.len() >= 2).then_some(ElectionMethod::Vote)
}

/// Once a month: settled people under a chief come to fill the seat as suits them.
pub(crate) fn custom_month(world: &mut World) {
    if !on(world) || !world.tribe.chiefdom || world.tribe.nomads || world.tribe.outcast.is_some() {
        return;
    }
    if !world.tribe.chief.is_some_and(|c| world.sim(c).alive) || !specialists::settled(world) {
        return;
    }
    let Some(new) = asks_for(world) else { return };
    if new == world.tribe.election || !world.polities_rng.gen_bool(DRIFTS) {
        return;
    }
    world.tribe.election = new;
    world.stats.polities.customs[ElectionMethod::ALL.iter().position(|&m| m == new).unwrap_or(0)] += 1;
    let id = world.tribe.id;
    let text = match new {
        ElectionMethod::Hereditary => format!("Among the {} it came to be held that a chief's child should follow them", people(id)),
        ElectionMethod::Elder => format!("The {} came to hold that the oldest of those who stand out should speak for them all", people(id)),
        ElectionMethod::Vote => format!("The camps of the {} came to hold that everyone has a say in who leads", people(id)),
        ElectionMethod::Tournament => return,
    };
    world.chronicle(ChronicleKind::Leadership, 2, id, text);
}

// ---- What stands under each way of ruling ----

/// Whether priests have something to rule by: a great temple or records.
pub(crate) fn founded(world: &World) -> bool {
    !on(world) || publicworks::holy(world, world.tribe.id) > 0.0 || crate::writing::strength(world) >= RECORDS
}

/// Peoples that pay the active tribe tribute.
fn tributaries(world: &World) -> usize {
    let id = world.tribe.id;
    world.tribes.iter().filter(|t| t.pays_to.is_some_and(|p| p.to == id)).count()
}

/// The size of the biggest hostile neighbour, next to the active tribe.
fn threat(world: &World) -> f32 {
    let id = world.tribe.id;
    let ours = world.tribe.members.len().max(1) as f32;
    let hostile = world.tribes.iter().filter(|t| t.id != id && t.id != u32::MAX && t.outcast.is_none() && !t.members.is_empty() && world.relation(id, t.id) <= HOSTILE);
    hostile.map(|t| t.members.len() as f32 / ours).fold(0.0, f32::max)
}

/// Whether there are provinces or governors to hold together.
fn far_lands(world: &World) -> bool {
    !world.tribe.realm.provinces.is_empty() || !world.tribe.state.governors.is_empty()
}

/// What else speaks for one ruler: scribes, a blessing, tribute and an enemy. `devout` is whether
/// the chief is called and of the people's faith.
pub(crate) fn crown(world: &World, devout: bool) -> f32 {
    if !on(world) {
        return 0.0;
    }
    let records = crate::writing::strength(world);
    let holy = publicworks::holy(world, world.tribe.id) > 0.0;
    // A devout ruler with a great temple to show for it is sacred; one without, hardly.
    let sacred = match devout {
        true if holy => 0.1,
        true if !founded(world) && world.tribe.customs[culture::FAITH] >= 0.5 => 0.04,
        _ => 0.0,
    };
    let paid = tributaries(world).min(3);
    let paid = if paid > 0 { 0.07 + 0.03 * paid as f32 } else { 0.0 };
    let war = if threat(world) > 0.0 { 0.03 } else { 0.0 };
    // With nothing written, built, paid in or held far off, a crown has nothing to stand on.
    let bare = if records < RECORDS && !holy && paid == 0.0 && !far_lands(world) { BARE } else { 0.0 };
    0.14 * records + sacred + paid + war - bare
}

/// What each noble house, up to three, says against a king. Less once there is a dynasty, records
/// or far lands, unless the law is written, which the houses can hold a ruler to.
pub(crate) fn against_crown(world: &World) -> f32 {
    let t = &world.tribe;
    let stands = on(world) && t.arts.law.is_none() && (t.state.line >= 1 || crate::writing::strength(world) >= RECORDS || far_lands(world));
    if stands { 0.015 } else { 0.04 }
}

/// Whether a camp's head counts among those who may sit in a council: among people settled under a chief.
pub(crate) fn camp_heads_sit(world: &World) -> bool {
    on(world) && world.tribe.chiefdom && specialists::settled(world)
}

/// What written law and coin add to the case for houses at the head of things.
pub(crate) fn law_and_coin(world: &World) -> f32 {
    if !on(world) {
        return 0.0;
    }
    let law = if world.tribe.arts.law.is_some() { 0.1 } else { 0.0 };
    law + if guilds::tribe_has_coinage(world, &world.tribe) { 0.06 } else { 0.0 }
}

/// What else speaks for a league: camps that don't bow much, or an enemy too big for any of them.
pub(crate) fn banded(world: &World) -> f32 {
    if !on(world) {
        return 0.0;
    }
    let low = if world.tribe.customs[culture::HIERARCHY] < BORN_TO_IT { 0.08 } else { 0.0 };
    low + if threat(world) >= FEARED { 0.12 } else { 0.0 }
}

// ---- One rule into another ----

/// Whether someone who won't go when their term is up makes themself king.
pub(crate) fn crowns_themself(world: &World) -> bool {
    on(world) && world.tribe.chiefdom && world.tribe.customs[culture::HIERARCHY] >= BOWS
}

/// Which of the houses take over from a rule of this kind that is ended, if there are any to.
fn houses_instead(world: &World, was: Regime) -> Option<Regime> {
    if !on(world) || !world.tribe.chiefdom {
        return None;
    }
    let nobles = standing_houses(world);
    let merchants = guilds::houses(world).into_iter().filter(|&g| world.guilds[g as usize].tribe == world.tribe.id).count();
    let trade = merchants >= 1 && world.tribe.arts.law.is_some();
    if trade && was != Regime::Merchants && (merchants >= 2 && merchants >= nobles || nobles < 2 || was == Regime::Council) {
        return Some(Regime::Merchants);
    }
    (nobles >= 2 && was != Regime::Council).then_some(Regime::Council)
}

/// The rule of the active tribe has been ended by someone who had no claim to it, or its king turned
/// out. Where there are houses to share it, they do. Returns whether they did.
pub(crate) fn ended(world: &mut World, was: Regime) -> bool {
    let Some(new) = houses_instead(world, was) else { return false };
    let id = world.tribe.id;
    statecraft::install(world, new);
    world.stats.polities.houses_after += 1;
    let text = match new {
        Regime::Council => format!("The heads of the noble houses of the {} would have no more of that, and took the rule among themselves", people(id)),
        _ => format!("The merchant houses of the {} would have no more of that, and took the rule among themselves", people(id)),
    };
    world.chronicle(ChronicleKind::Leadership, 3, id, text);
    true
}

/// Someone who would not go is king from now on.
pub(crate) fn kept_on(world: &mut World, chief: SimId, won: SimId, was: Regime) {
    let id = world.tribe.id;
    let title = statecraft::title(world, Regime::Kingship, chief);
    let before = statecraft::title(world, was, chief);
    statecraft::install(world, Regime::Kingship);
    world.stats.polities.kept_on += 1;
    let text = format!("{} would not go when their years as {before} of the {} were up and {} was to follow. They had themself made {title}, and there was no more talk of choosing", person(chief), people(id), person(won));
    world.chronicle(ChronicleKind::Leadership, 3, id, text);
}

// ---- Counting ----

/// Keep count of how the active tribe lives this month. This reads the age, only to report it.
pub(crate) fn record(world: &mut World) {
    let t = &world.tribe;
    let kind = match t.state.regime {
        Regime::Chiefs if !t.chiefdom => 0,
        Regime::Chiefs if t.election != ElectionMethod::Hereditary => 1,
        Regime::Chiefs => 2,
        r => r as usize + 2,
    };
    let (era, now, seen) = (t.era as usize, t.state.regime, t.ruled_as);
    world.stats.polities.months[era][kind] += 1;
    if now != seen {
        world.stats.polities.turns[seen as usize][now as usize] += 1;
        world.tribe.ruled_as = now;
    }
}

pub(crate) fn line(worlds: &[World]) -> String {
    let sum = |f: &dyn Fn(&Tally) -> u32| worlds.iter().map(|w| f(&w.stats.polities)).sum::<u32>();
    let customs: Vec<String> = ElectionMethod::ALL.iter().enumerate().skip(1).map(|(k, m)| format!("{} {}", m.name(), sum(&|t| t.customs[k]))).collect();
    format!(
        "Polities: peoples came to fill the seat anew ({}); {} kings were made by someone who would not go, and houses took over {} times from a rule that was ended",
        customs.join(", "),
        sum(&|t| t.kept_on),
        sum(&|t| t.houses_after)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::politics;
        use crate::sim::ages;
    use crate::genes::Trait;
    use crate::world::Config;

    /// A settled people of grown, unrelated people under a chief, in one camp.
    fn world(n: u32, seed: u64) -> (World, Vec<SimId>) {
        let cfg = Config { statecraft: true, polities: true, camps: true, challenges: true, founding_tribes: 1, starting_population: n, grid: 12, ..Config::bare() };
        let mut w = World::new(cfg, seed);
        let (m, home) = (w.tribes[0].members.clone(), w.tribes[0].cells[0]);
        for (k, &id) in m.iter().enumerate() {
            let s = w.sim_mut(id);
            (s.age, s.partner, s.wives, s.camp, s.patron, s.store, s.mother, s.father) = (ages::ADULT + 80 + k as u32, None, Vec::new(), home, None, 10.0, None, None);
            for x in Trait::ALL {
                s.traits.set(x, 50.0);
            }
        }
        (w.tribes[0].chief, w.tribes[0].last_chief, w.tribes[0].chiefdom, w.tribes[0].surplus) = (Some(m[0]), Some(m[0]), true, 10.0);
        // Someone's field makes them settled.
        w.land.owner[home] = w.tribes[0].id;
        let field = crate::farm::Field { cell: home, plots: 2, sown: None, growth: 0.0, seed: 1.0, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, kind: Default::default() };
        w.sim_mut(m[1]).fields.push(field);
        w.activate(0);
        (w, m)
    }

    fn two_camps(w: &mut World, m: &[SimId]) {
        let far = w.tribe.cells.last().copied().unwrap();
        let far = if far == w.sim(m[0]).camp { far + 1 } else { far };
        m[m.len() / 2..].iter().for_each(|&id| w.sim_mut(id).camp = far);
    }

    fn drift(w: &mut World) {
        (0..3000).for_each(|_| custom_month(w));
    }

    #[test]
    fn how_the_seat_is_filled_follows_how_people_live() {
        let (mut w, m) = world(60, 1);
        two_camps(&mut w, &m);
        w.tribe.customs[culture::HIERARCHY] = 0.8;
        drift(&mut w);
        assert_eq!(w.tribe.election, ElectionMethod::Hereditary);
        w.tribe.customs[culture::HIERARCHY] = 0.35;
        drift(&mut w);
        assert_eq!(w.tribe.election, ElectionMethod::Elder);
        w.tribe.customs[culture::HIERARCHY] = 0.1;
        drift(&mut w);
        assert_eq!(w.tribe.election, ElectionMethod::Vote);
        assert_eq!(w.stats.polities.customs, [0, 1, 1, 1]);
        // Those who move about, or have no chief, keep what they have.
        w.tribe.customs[culture::HIERARCHY] = 0.8;
        w.tribe.nomads = true;
        drift(&mut w);
        (w.tribe.nomads, w.tribe.chiefdom) = (false, false);
        drift(&mut w);
        assert_eq!(w.tribe.election, ElectionMethod::Vote);
        (w.tribe.chiefdom, w.cfg.polities) = (true, false);
        drift(&mut w);
        assert_eq!(w.tribe.election, ElectionMethod::Vote);
    }

    #[test]
    fn priests_need_a_temple_or_records_to_rule() {
        let (mut w, _) = world(60, 2);
        w.cfg.writing = true;
        assert!(!founded(&w) && crown(&w, false) == -BARE);
        w.tribe.records = 1.0;
        assert!(founded(&w) && crown(&w, false) > 0.0);
        w.tribe.records = 0.0;
        let (cell, by) = (w.tribe.cells[0], w.tribe.members[0]);
        w.tribe.faith = 1;
        publicworks::temple(&mut w, 1, cell, by);
        assert!(founded(&w) && crown(&w, true) > crown(&w, false));
        w.cfg.polities = false;
        w.public_works = Default::default();
        assert!(founded(&w) && crown(&w, true) == 0.0 && against_crown(&w) == 0.04 && law_and_coin(&w) == 0.0 && banded(&w) == 0.0);
    }

    #[test]
    fn two_camps_of_settled_people_make_a_council_early() {
        let (mut w, m) = world(60, 3);
        two_camps(&mut w, &m);
        w.tribe.customs[culture::HIERARCHY] = 0.55;
        assert!(statecraft::leanings(&w)[Regime::Council as usize] >= 0.6);
        w.cfg.polities = false;
        assert_eq!(statecraft::leanings(&w)[Regime::Council as usize], 0.0);
    }

    #[test]
    fn whoever_will_not_go_among_people_who_bow_is_king() {
        let mut kings = 0;
        for seed in 0..40 {
            let (mut w, m) = world(60, seed);
            two_camps(&mut w, &m);
            w.tribe.customs[culture::HIERARCHY] = 0.7;
            // Whoever sits now is of neither house, so someone else is to follow.
            houses(&mut w, &m);
            (w.tribe.chief, w.tribe.last_chief) = (Some(m[0]), Some(m[0]));
            statecraft::install(&mut w, Regime::Council);
            w.sim_mut(m[0]).traits.set(Trait::Ambition, 100.0);
            w.sim_mut(m[0]).traits.set(Trait::Loyalty, 0.0);
            w.sim_mut(m[0]).prestige = 100.0;
            (0..50).for_each(|_| {
                if w.tribe.state.regime == Regime::Council {
                    w.month += 72;
                    statecraft::term_up(&mut w);
                }
            });
            if w.stats.polities.kept_on > 0 {
                kings += 1;
                assert!(w.tribe.state.regime == Regime::Kingship && w.tribe.state.until.is_none());
                assert!(w.chronicle.iter().any(|e| e.text.contains("no more talk of choosing")));
            }
        }
        assert!(kings > 0, "{kings}");
    }

    /// Give the active tribe two noble houses.
    fn houses(w: &mut World, m: &[SimId]) {
        for (k, pair) in [[m[2], m[3]], [m[4], m[5]]].into_iter().enumerate() {
            let tribe = w.tribe.id;
            let house = crate::nobility::NobleHouse { id: k as u32, name: String::new(), founder: pair[0], head: pair[0], tribe, founded: 0, ended: None, members: pair.to_vec(), horses: 0, chariots: 0, chiefs: 0, peak: 2, lands: Vec::new(), slight: 0.0 };
            w.noble_houses.push(house);
            pair.iter().for_each(|&id| w.sim_mut(id).noble_house = Some(k as u32));
        }
    }

    #[test]
    fn a_rule_ended_where_there_are_houses_passes_to_them() {
        let (mut w, m) = world(60, 4);
        statecraft::install(&mut w, Regime::Kingship);
        assert!(!ended(&mut w, Regime::Kingship), "no houses");
        houses(&mut w, &m);
        // A rising against a king.
        w.tribe.risen = Some((m[10], 40));
        crate::crowns::risings(&mut w);
        assert_eq!(w.tribe.state.regime, Regime::Council);
        assert_eq!(w.stats.polities.houses_after, 1);
        // Someone with no claim ends a temple, and the houses take over.
        statecraft::install(&mut w, Regime::Temple);
        politics::end_reign(&mut w);
        politics::install_chief(&mut w, m[20]);
        assert_eq!(w.tribe.state.regime, Regime::Council);
        w.cfg.polities = false;
        statecraft::install(&mut w, Regime::Temple);
        politics::end_reign(&mut w);
        politics::install_chief(&mut w, m[21]);
        assert_eq!(w.tribe.state.regime, Regime::Chiefs);
    }

    #[test]
    fn a_feared_neighbour_speaks_for_a_league() {
        let cfg = Config { statecraft: true, polities: true, camps: true, founding_tribes: 2, starting_population: 60, grid: 12, ..Config::bare() };
        let mut w = World::new(cfg, 5);
        let extra: Vec<SimId> = w.tribes[1].members.clone();
        w.activate(0);
        w.tribe.customs[culture::HIERARCHY] = 0.5;
        assert_eq!(banded(&w), 0.0);
        let (a, b) = (w.tribe.id, w.tribes[1].id);
        w.shift_relation(a, b, -0.5);
        w.tribes[1].members.extend(extra.iter().copied().chain(extra.iter().copied()));
        assert!(banded(&w) > 0.0);
    }

    #[test]
    fn the_same_seed_gives_the_same_world_and_off_draws_nothing() {
        let run = |polities: bool| {
            let cfg = Config { polities, grid: 6, across_km: 32.0, capacity: 75.0, founding_tribes: 2, farming_tribes: 2, years: 80, ..Config::default() };
            let mut w = World::new(cfg, 7);
            w.run();
            w
        };
        let (a, b) = (run(true), run(true));
        assert_eq!((a.fingerprint(), &a.stats.polities), (b.fingerprint(), &b.stats.polities));
        let off = run(false);
        assert_eq!(off.stats.polities.customs, [0; 4]);
        assert!(off.tribes.iter().all(|t| t.election == off.cfg.election));
        use rand::RngCore;
        assert_eq!(off.polities_rng.clone().next_u64(), World::new(off.cfg.clone(), 7).polities_rng.next_u64());
    }
}
