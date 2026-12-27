//! The ages people live through: stone, the first farmers, copper, bronze and iron.
//!
//! Every technique belongs to an age (`Tech::era`), and nothing it builds on belongs to a
//! later one. What an age has to offer comes only to a people that has most of what the
//! age before had. Most is enough: with less than half of it nobody works out anything new,
//! and with six in ten they are held back no longer, whatever they never came to. What counts is what a people knows between them,
//! so a craft that only two old smiths know counts as well as one that everybody does.
//! Only what they could know counts: a people far from the water isn't held back for want
//! of boats, nor a world without war for want of shields.
//!
//! How soon each technique is worked out is set so that history runs at about five times
//! the pace it did: some centuries for each age, from the first fields to steel. On a
//! wider map there are more people to think of something, and on a small one fewer, so
//! what each comes up with goes by how many the map can feed, though not in full: a wide
//! map takes longer to fill, and what is thought of at one end of it is long in coming to
//! the other. It doesn't go by how many there are: when a people grows it gets ahead
//! sooner, and after a plague later.
//!
//! Who thinks of a thing is luck, and a people may have bad luck for a very long time. But
//! what they try and fail at isn't lost on those who come after. A people that has lived in
//! an age for longer than most do has more to go by with every year, until somebody
//! gets there. Once a people reaches the Iron Age, where there is no later age to wait for,
//! anything missed from an earlier age keeps a flat catch-up bonus instead of resetting.
//!
//! Neighbours still teach each other, but only a people with a quarter of the age before
//! can make anything of it. Someone who moves takes along what they know.

use crate::arms;
use crate::civic;
use crate::ships;
use crate::cloth;
use crate::better_farming;
use crate::brewing;
use crate::guilds;
use crate::land::Terrain;
use crate::mining;
use crate::steel;
use crate::tech::{self, Knowledge, Tech};
use crate::urban;
use crate::world::{ChronicleKind, Config, Tribe, World, people};

/// An age, by what sets it apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, clap::ValueEnum)]
pub enum Era {
    #[default]
    Stone,
    Neolithic,
    Copper,
    Bronze,
    Iron,
}

pub const ERAS: usize = 5;

/// Share of an age's techniques a people must have before it works out any of the next,
/// and from which it is held back no longer.
const FLOOR: f64 = 0.5;
const FULL: f64 = 0.6;
/// How likely it is to, right at the floor, next to a people that isn't held back.
const AT_FLOOR: f64 = 0.05;
/// Share of the age before that it takes to learn something from a neighbour.
const TAUGHT: f64 = 0.25;
/// Share of an age's techniques that makes a people of that age, where there is no
/// telling by what gives it its name.
const WELL_IN: f64 = 0.34;
/// People the wild of a map feeds (`Config::capacity`) for which the ages are paced: 12
/// parcels to a side and 64 km across.
const STANDARD: f64 = 300.0;

/// How much likelier each new thing gets for a people that has been in an age for twice as
/// long as usual, and at most.
const LATE: f64 = 3.0;
const LATEST: f64 = 5.0;
/// Flat catch-up bonus in the Iron Age for crafts missed one age back, or two or more.
const BEHIND_ONE: f64 = 3.0;
const BEHIND_TWO: f64 = 5.0;

impl Era {
    pub const ALL: [Era; ERAS] = [Era::Stone, Era::Neolithic, Era::Copper, Era::Bronze, Era::Iron];

    pub fn name(self) -> &'static str {
        ["Stone Age", "Neolithic", "Copper Age", "Bronze Age", "Iron Age"][self as usize]
    }

    /// What a polity of this age and way of rule is called, singular and plural.
    pub fn polity(self, regime: Option<crate::statecraft::Regime>) -> (&'static str, &'static str) {
        use crate::statecraft::Regime;
        let by_regime = match regime {
            Some(Regime::Kingship) => Some(("kingdom", "kingdoms")),
            Some(Regime::Council) => Some(("republic", "republics")),
            Some(Regime::Merchants) => Some(("merchant republic", "merchant republics")),
            Some(Regime::Temple) => Some(("temple-state", "temple-states")),
            Some(Regime::League) => Some(("league", "leagues")),
            Some(Regime::Chiefs) | None => None,
        };
        match self {
            Era::Stone => ("band", "bands"),
            Era::Neolithic => ("tribe", "tribes"),
            Era::Copper => by_regime.unwrap_or(("chiefdom", "chiefdoms")),
            Era::Bronze => by_regime.unwrap_or(("realm", "realms")),
            Era::Iron => by_regime.unwrap_or(("state", "states")),
        }
    }

    /// What an age is known by: whoever has any of these lives in it.
    fn marks(self) -> &'static [Tech] {
        match self {
            Era::Stone => &[],
            Era::Neolithic => &[Tech::Cultivation, Tech::Husbandry],
            Era::Copper => &[Tech::Copperworking],
            Era::Bronze => &[Tech::BronzeWeapon],
            Era::Iron => &[Tech::Ironworking],
        }
    }

    /// The one of those that a people coming from it can be told by.
    pub(crate) fn mark(self) -> Tech {
        self.marks().first().copied().unwrap_or(Tech::Cordage)
    }

    /// Years that a people usually spends in it, at the usual pace. Nobody is late for what comes after iron.
    fn usual(self) -> f64 {
        [900.0, 600.0, 300.0, 375.0, f64::INFINITY][self as usize]
    }

    fn all(self) -> Knowledge {
        Tech::ALL.into_iter().filter(|t| t.era() == self).fold(0, |k, t| k | tech::with(&[t]))
    }
}

/// How much sooner or later than its nature says (`Tech::ease`) a technique is worked out,
/// for each age to take some centuries. Most of what an age has to offer comes within its
/// first two or three. The metal it is waiting for takes the longest, so that decides when
/// the next begins.
fn pace(t: Tech) -> f64 {
    match t {
        Tech::Boats => 1.5,
        Tech::Cultivation => 20.0,
        Tech::Granary => 3.0,
        Tech::Husbandry | Tech::Dairying | Tech::Weaving => 0.25,
        Tech::Saltmaking => 0.025,
        Tech::Pottery => 0.75,
        Tech::Brewing | Tech::Shield | Tech::Fortification => 0.4,
        Tech::Armor => 0.6,
        Tech::Copperworking => 0.0035,
        Tech::Horsemanship => 0.0075,
        Tech::Wheel => 0.075,
        Tech::Irrigation | Tech::Plow | Tech::Masonry => 0.75,
        Tech::Sanitation | Tech::Writing => 0.4,
        Tech::Sailing => 0.5,
        Tech::Kilns | Tech::Weights => 0.25,
        Tech::BronzeWeapon => 0.0014,
        Tech::Chariotry => 0.025,
        Tech::Calendar | Tech::Physic => 8.0,
        Tech::Dyeing | Tech::Shipbuilding => 2.0,
        Tech::WrittenLaw => 1.2,
        Tech::BronzeArmor => 0.7,
        Tech::CropRotation | Tech::CompositeBow => 0.5,
        Tech::Ironworking => 0.035,
        Tech::Coinage => 0.0022,
        Tech::Steelworking => 0.025,
        Tech::WaterMill | Tech::Bureaucracy | Tech::PavedRoads | Tech::Aqueducts => 0.1,
        Tech::HeavyPlow | Tech::Alphabet | Tech::Cavalry | Tech::Siegecraft => 0.05,
        // The rest are of the Stone Age.
        _ => 6.0,
    }
}

/// How much sooner someone works something out than on a map of the usual size, for the
/// ages to take about as long on any: half as soon where there is room for four times as
/// many, for that many more room has only about twice as many people in it.
fn by_size(cfg: &Config) -> f64 {
    (STANDARD / cfg.capacity.max(1.0) as f64).sqrt()
}

/// Whether a technique can be known at all in this world, as it is set up.
fn allowed(world: &World, t: Tech) -> bool {
    let cfg = &world.cfg;
    (cfg.advanced_tech || !t.is_advanced())
        && (cfg.war_prep || !t.is_war_tech())
        && (cfg.terrain || !t.needs_water())
        && (cfg.horses || !t.needs_horses())
        && match t {
            Tech::Cultivation => cfg.farming,
            Tech::Fortification => cfg.camps,
            Tech::Fire => cfg.depletion && cfg.fire,
            Tech::Husbandry => cfg.husbandry,
            Tech::Writing => cfg.writing,
            Tech::Sanitation => urban::on(world),
            Tech::Coinage => guilds::on(world),
            Tech::Copperworking | Tech::Saltmaking => mining::on(world),
            Tech::Chariotry => cfg.advanced_tech && cfg.war_prep,
            Tech::Steelworking => steel::on(world),
            Tech::Brewing => brewing::on(world) && cfg.advanced_tech,
            Tech::Dairying => better_farming::on(world) && cfg.husbandry,
            Tech::CropRotation => better_farming::on(world) && cfg.farming,
            Tech::HeavyPlow => better_farming::on(world),
            Tech::Weaving | Tech::Dyeing => cloth::on(world),
            Tech::Sailing | Tech::Shipbuilding => ships::on(world),
            _ if t.is_civic() => civic::allowed(world, t),
            _ if t.is_arms() => arms::allowed(world, t),
            _ => true,
        }
}

/// Everything that can be known in this world: what is allowed, and builds on nothing
/// that isn't.
pub(crate) fn knowable(world: &World) -> Knowledge {
    let mut k = Tech::ALL.into_iter().filter(|&t| allowed(world, t)).fold(0, |k, t| k | tech::with(&[t]));
    loop {
        let left = Tech::ALL.into_iter().filter(|&t| tech::knows(k, t) && t.requires().iter().all(|&r| tech::knows(k, r))).fold(0, |k, t| k | tech::with(&[t]));
        if left == k {
            return k;
        }
        k = left;
    }
}

/// What a people could know where it lives: boats take water, ships the sea, and riding open country.
fn within_reach(world: &World, tribe: &Tribe) -> Knowledge {
    let mut k = knowable(world);
    let land = &world.land;
    if !tribe.cells.iter().any(|&c| land.is_coastal(c) || land.has_river(c)) {
        k &= !tech::with(&[Tech::Boats, Tech::WaterMill]);
    }
    if !tribe.cells.iter().any(|&c| land.is_coastal(c)) {
        k &= !tech::with(&[Tech::Sailing, Tech::Shipbuilding]);
    }
    if !tribe.cells.iter().any(|&c| matches!(land.terrain[c], Terrain::Plains | Terrain::Hills)) {
        k &= !tech::with(&[Tech::Horsemanship, Tech::Chariotry, Tech::Cavalry]);
    }
    k
}

/// What the grown-ups of a people know between them.
fn known(world: &World, tribe: &Tribe) -> Knowledge {
    tribe.members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult()).fold(0, |k, s| k | s.knows)
}

/// What a people that comes from an age knows, where it settles: all of the ages before,
/// what its own is known by, and whatever that builds on.
pub(crate) fn brought(world: &World, tribe: &Tribe, era: Era) -> Knowledge {
    let reach = within_reach(world, tribe);
    let mut k = (Era::ALL.into_iter().filter(|&e| e < era).fold(0, |k, e| k | e.all()) | tech::with(era.marks())) & reach;
    loop {
        let more = Tech::ALL.into_iter().filter(|&t| tech::knows(k, t)).fold(k, |k, t| k | tech::with(t.requires()));
        if more == k {
            return k;
        }
        k = more;
    }
}

/// Share they have of what an age had to offer them. What they have although it is out of
/// their reach counts too. An age with nothing to offer is had in full.
fn share(known: Knowledge, reach: Knowledge, era: Era) -> f64 {
    let all = era.all() & (reach | known);
    if all == 0 { 1.0 } else { (known & all).count_ones() as f64 / all.count_ones() as f64 }
}

/// How likely a people with this share of the age before is to work out something new, next
/// to one that isn't held back.
fn gate(share: f64) -> f64 {
    if share < FLOOR {
        return 0.0;
    }
    AT_FLOOR + (1.0 - AT_FLOOR) * ((share - FLOOR) / (FULL - FLOOR)).min(1.0)
}

/// The same for the techniques of each age.
fn gates(known: Knowledge, reach: Knowledge) -> [f64; ERAS] {
    std::array::from_fn(|e| if e == 0 { 1.0 } else { gate(share(known, reach, Era::ALL[e - 1])) })
}

/// The age a people lives in: the latest it has what that is known by of.
fn lives_in(known: Knowledge, reach: Knowledge) -> Era {
    let of = |&era: &Era| {
        let marks = era.marks().iter().filter(|&&t| tech::knows(reach | known, t));
        // Those who took in a smith are not all of a sudden people of the Iron Age.
        let grounded = era == Era::Stone || share(known, reach, Era::ALL[era as usize - 1]) >= TAUGHT;
        grounded && if marks.clone().count() > 0 { marks.into_iter().any(|&t| tech::knows(known, t)) } else { known & era.all() != 0 && share(known, reach, era) >= WELL_IN }
    };
    Era::ALL.into_iter().rev().find(|e| *e == Era::Stone || of(e)).unwrap_or_default()
}

/// How much sooner a people comes to new things for all that it has tried, `months` after it
/// came to the age it lives in.
fn long_tried(cfg: &Config, era: Era, months: u32) -> f64 {
    let usual = era.usual() / cfg.tech_pace.max(1e-9);
    (1.0 + LATE * (months as f64 / 12.0 / usual - 1.0).max(0.0)).min(LATEST)
}

/// How much sooner a people comes to a technique: once it has reached the Iron Age,
/// anything missed from the Bronze, Copper or earlier ages keeps a flat catch-up bonus
/// (`BEHIND_ONE` / `BEHIND_TWO`) instead of resetting to 1.0×.
fn catch_up(cfg: &Config, reached: Era, era: Era, months: u32) -> f64 {
    if reached == Era::Iron && era < Era::Iron {
        if reached as usize - era as usize >= 2 { BEHIND_TWO } else { BEHIND_ONE }
    } else {
        long_tried(cfg, reached, months)
    }
}

/// How much likelier than by nature someone of the active tribe is to work a technique out.
pub(crate) fn factor(world: &World, t: Tech) -> f64 {
    let tribe = &world.tribe;
    let tried = || catch_up(&world.cfg, tribe.reached, t.era(), world.month.saturating_sub(tribe.reached_at));
    let by_age = if world.cfg.tech_eras { tribe.gates[t.era() as usize] * pace(t) * by_size(&world.cfg) * tried() } else { 1.0 };
    by_age * world.cfg.tech_pace
}

/// What a people only works out once they live in its age: writing, building in stone, and the law
/// and offices that come of them. Their gates open early, while the metal that names the age is slow
/// to come, so without this writing came before pottery and copper.
const OWN_AGE: [Tech; 5] = [Tech::Writing, Tech::Masonry, Tech::WrittenLaw, Tech::Alphabet, Tech::Bureaucracy];

/// Whether people of the active tribe could work it out at all yet.
pub(crate) fn open(world: &World, t: Tech) -> bool {
    !world.cfg.tech_eras || world.tribe.gates[t.era() as usize] > 0.0 && (!world.cfg.late_letters || !OWN_AGE.contains(&t) || world.tribe.reached >= t.era())
}

/// Whether a people that knows this between them is still to come by iron, in a world where
/// there is any. Coins came some centuries after it, and nobody thinks of them before.
pub(crate) fn before_iron(world: &World, known: Knowledge) -> bool {
    world.cfg.tech_eras && !tech::knows(known, Tech::Ironworking) && tech::knows(knowable(world), Tech::Ironworking)
}

/// What a neighbour can't teach a people yet, for want of the age before.
pub(crate) fn beyond(world: &World, tribe: &Tribe) -> Knowledge {
    if !world.cfg.tech_eras {
        return 0;
    }
    let (known, reach) = (known(world, tribe), within_reach(world, tribe));
    Era::ALL[1..].iter().filter(|&&e| share(known, reach, Era::ALL[e as usize - 1]) < TAUGHT).fold(0, |k, e| k | e.all())
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// The year each age began, and the people that began it.
    pub first: [Option<(u32, String)>; ERAS],
    /// Years from one age to the next, summed over peoples that went through it, and
    /// how many did.
    pub years: [u32; ERAS],
    pub through: [u32; ERAS],
    /// Times a people lost what its age is known by.
    pub fell_back: u32,
}

/// The active tribe takes stock of what it knows, before anyone sets to work.
pub(crate) fn month(world: &mut World) {
    if !world.cfg.tech_eras {
        return;
    }
    let (known, reach) = (known(world, &world.tribe), within_reach(world, &world.tribe));
    let tribe = &mut world.tribe;
    tribe.gates = gates(known, reach);
    let (was, now) = (tribe.era, lives_in(known, reach));
    tribe.era = now;
    if tribe.outcast.is_some() || tribe.members.is_empty() {
        return;
    }
    if now < was {
        world.stats.eras.fell_back += 1;
    }
    let (id, reached, since) = (world.tribe.id, world.tribe.reached, world.tribe.reached_at);
    let first = world.stats.eras.first[now as usize].is_none();
    if first {
        world.stats.eras.first[now as usize] = Some((world.month / 12, world.tribe.name.clone()));
    }
    if now <= reached {
        return;
    }
    (world.tribe.reached, world.tribe.reached_at) = (now, world.month);
    // Those who came with fields of their own were farmers long before.
    if world.month == 0 {
        return;
    }
    if now as usize == reached as usize + 1 {
        world.stats.eras.years[reached as usize] += (world.month - since) / 12;
        world.stats.eras.through[reached as usize] += 1;
    }
    let what = match now {
        Era::Stone => return,
        Era::Neolithic => "began to live by fields and herds".to_string(),
        now => format!("entered the {}", now.name()),
    };
    let text = if first { format!("The {} {what}, the first people anywhere to do so", people(id)) } else { format!("The {} {what}", people(id)) };
    world.chronicle(ChronicleKind::Discovery, if first { 3 } else { 2 }, id, text);
}

/// Peoples that live in each age, and the people in them. Outcasts are nobody's.
pub fn spread(world: &World) -> ([u32; ERAS], [u32; ERAS]) {
    let (mut tribes, mut heads) = ([0; ERAS], [0; ERAS]);
    if world.cfg.tech_eras {
        for t in world.tribes.iter().filter(|t| t.outcast.is_none() && !t.members.is_empty()) {
            tribes[t.era as usize] += 1;
            heads[t.era as usize] += world.tribe_population(t).count() as u32;
        }
    }
    (tribes, heads)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::SimId;

    const STONE: [Tech; 9] = [Tech::Cordage, Tech::SpearThrower, Tech::Bow, Tech::Nets, Tech::Fire, Tech::Smoking, Tech::Herbalism, Tech::Clothing, Tech::GrindingStone];
    const FARMERS: [Tech; 6] = [Tech::Cultivation, Tech::Granary, Tech::Husbandry, Tech::Pottery, Tech::Fortification, Tech::Shield];

    /// A world with everything in it, whose first people is the active one and knows nothing.
    fn world(cfg: Config) -> (World, Vec<SimId>) {
        let mut w = World::new(Config { founding_tribes: 2, ..cfg }, 3);
        let m = w.tribes[0].members.clone();
        w.sims.iter_mut().for_each(|s| s.knows = 0);
        w.activate(0);
        (w, m)
    }

    #[test]
    fn nothing_builds_on_a_later_age_and_every_age_has_something_to_offer() {
        for t in Tech::ALL {
            for r in t.requires() {
                assert!(r.era() <= t.era(), "{} needs {}", t.name(), r.name());
            }
            assert!(pace(t) > 0.0);
        }
        for e in Era::ALL {
            assert!(e.all().count_ones() >= 3 && e.marks().iter().all(|t| t.era() == e), "{}", e.name());
        }
    }

    #[test]
    fn an_age_is_shut_below_the_floor_and_opens_the_wider_the_more_is_known() {
        let mut last = 0.0;
        for k in 0..=20 {
            let now = gate(k as f64 / 20.0);
            assert!(now >= last && (now == 0.0) == (k < 10), "{k}: {now}");
            last = now;
        }
        assert_eq!((gate(FLOOR), gate(FULL), last), (AT_FLOOR, 1.0, 1.0));
        // Most of an age will do: it may never come to the rest.
        let reach = Era::Neolithic.all();
        let most = tech::with(&FARMERS[..5]) | tech::with(&[Tech::Weaving, Tech::Saltmaking]);
        assert!(share(most, reach, Era::Neolithic) < 0.7 && gates(most, reach)[Era::Copper as usize] == 1.0);
        // One technique of the farmers' age is not enough to come to copper.
        let (mut w, m) = world(Config::default());
        w.sim_mut(m[0]).knows = tech::with(&STONE) | tech::with(&[Tech::Cultivation]);
        month(&mut w);
        assert!(w.tribe.gates[Era::Neolithic as usize] == 1.0 && !open(&w, Tech::Copperworking) && factor(&w, Tech::Wheel) == 0.0);
        assert!(factor(&w, Tech::Pottery) > 0.0);
        // It needn't be one person who knows it all.
        for (k, &t) in FARMERS.iter().enumerate() {
            w.sim_mut(m[k + 1]).knows |= tech::with(&[t]);
        }
        month(&mut w);
        let some = factor(&w, Tech::Copperworking);
        assert!(some > 0.0 && !open(&w, Tech::BronzeWeapon));
        w.sim_mut(m[8]).knows |= tech::with(&[Tech::Armor, Tech::Saltmaking]);
        month(&mut w);
        assert!(factor(&w, Tech::Copperworking) > some);
    }

    #[test]
    fn what_a_people_cannot_have_does_not_hold_it_back() {
        // Without war there are no shields to miss, without farming no granaries.
        for cfg in [Config { war_prep: false, ..Config::default() }, Config { horses: false, ..Config::default() }, Config { mining: false, ..Config::default() }, Config { advanced_tech: false, ..Config::default() }, Config { farming: false, ..Config::default() }] {
            let (w, _) = world(cfg);
            let reach = knowable(&w);
            for e in Era::ALL {
                // Whoever knows all there is of each age may go on to the next.
                let known = Era::ALL.iter().filter(|x| **x <= e).fold(0, |k, x| k | x.all()) & reach;
                assert!(gates(known, reach)[..=e as usize].iter().all(|&g| g == 1.0));
            }
            for t in Tech::ALL.into_iter().filter(|&t| tech::knows(reach, t)) {
                assert!(allowed(&w, t) && t.requires().iter().all(|&r| tech::knows(reach, r)));
            }
        }
        assert!(!tech::knows(knowable(&world(Config { farming: false, ..Config::default() }).0), Tech::Granary));
        // Far from the water there are no boats to miss.
        let (mut w, _) = world(Config::default());
        let inland = (0..w.land.len()).find(|&c| !w.land.is_sea(c) && !w.land.is_coastal(c) && !w.land.has_river(c)).unwrap();
        w.tribe.cells = vec![inland];
        let reach = within_reach(&w, &w.tribe);
        assert!(!tech::knows(reach, Tech::Boats) && tech::knows(reach, Tech::Bow));
        assert_eq!(share(tech::with(&STONE), reach, Era::Stone), 1.0);
    }

    #[test]
    fn entering_an_age_is_told_once_and_a_lone_smith_does_not_make_one() {
        let (mut w, m) = world(Config::default());
        w.month = 1;
        month(&mut w);
        assert_eq!((w.tribe.era, w.chronicle.iter().filter(|e| e.text.contains("began to live")).count()), (Era::Stone, 0));
        w.sim_mut(m[0]).knows = tech::with(&[Tech::Ironworking]);
        month(&mut w);
        assert_eq!(w.tribe.era, Era::Stone, "a stranger's craft");
        w.sim_mut(m[1]).knows = tech::with(&STONE) | tech::with(&FARMERS);
        w.month = 1200;
        month(&mut w);
        assert_eq!((w.tribe.era, w.stats.eras.years[0], w.stats.eras.through[0]), (Era::Neolithic, 100, 1));
        w.sim_mut(m[2]).knows = tech::with(&[Tech::Copperworking]);
        month(&mut w);
        month(&mut w);
        assert_eq!(w.tribe.era, Era::Copper);
        let told = |w: &World, what: &str| w.chronicle.iter().filter(|e| e.text.contains(what)).count();
        assert_eq!((told(&w, "began to live by fields"), told(&w, "entered the Copper Age, the first people anywhere")), (1, 1));
        // What nobody knows any more is lost, and with it the age.
        w.sim_mut(m[2]).knows = 0;
        month(&mut w);
        assert_eq!((w.tribe.era, w.tribe.reached, w.stats.eras.fell_back), (Era::Neolithic, Era::Copper, 1));
        w.sim_mut(m[2]).knows = tech::with(&[Tech::Copperworking]);
        month(&mut w);
        assert_eq!(told(&w, "entered the Copper Age"), 1);
    }

    #[test]
    fn neighbours_teach_only_what_a_people_has_the_ground_for() {
        let (mut w, m) = world(Config::default());
        assert!(tech::knows(beyond(&w, &w.tribe), Tech::Cultivation) && !tech::knows(beyond(&w, &w.tribe), Tech::Bow));
        w.sim_mut(m[0]).knows = tech::with(&STONE[..4]);
        let shut = beyond(&w, &w.tribe);
        assert!(!tech::knows(shut, Tech::Cultivation) && tech::knows(shut, Tech::Wheel));
        w.cfg.tech_eras = false;
        assert_eq!(beyond(&w, &w.tribe), 0);
    }

    #[test]
    fn on_a_wider_map_each_thinks_of_less_and_how_many_there_are_does_not_matter() {
        let on = |capacity: f32, heads: usize| {
            let (mut w, m) = world(Config { capacity, ..Config::default() });
            w.sim_mut(m[0]).knows = tech::with(&STONE);
            w.tribe.members.truncate(heads);
            month(&mut w);
            factor(&w, Tech::Pottery)
        };
        let usual = on(STANDARD as f32, 20);
        assert!((usual - pace(Tech::Pottery)).abs() < 1e-9);
        assert!((on(1200.0, 20) - usual / 2.0).abs() < 1e-9 && (on(75.0, 20) - usual * 2.0).abs() < 1e-9);
        assert_eq!(on(STANDARD as f32, 5), usual);
        assert!(on(0.0, 20).is_finite());
    }

    #[test]
    fn a_quicker_pace_speeds_up_everything_that_is_open_and_opens_nothing() {
        let (mut w, m) = world(Config::default());
        w.sim_mut(m[0]).knows = tech::with(&STONE);
        month(&mut w);
        let usual = Tech::ALL.map(|t| factor(&w, t));
        w.cfg.tech_pace = 2.0;
        assert_eq!(Tech::ALL.map(|t| factor(&w, t)), usual.map(|x| 2.0 * x));
        assert!(!open(&w, Tech::Ironworking) && factor(&w, Tech::Ironworking) == 0.0);
        w.cfg.tech_eras = false;
        assert_eq!(factor(&w, Tech::Bow), 2.0);
    }

    #[test]
    fn a_people_long_in_an_age_gets_on_the_sooner_for_all_it_has_tried() {
        let (mut w, m) = world(Config::default());
        w.sim_mut(m[0]).knows = tech::with(&STONE) | tech::with(&FARMERS) | tech::with(&[Tech::Weaving]);
        w.month = 1200;
        month(&mut w);
        let mut after = |years: u32, pace: f64| {
            (w.month, w.cfg.tech_pace) = (1200 + 12 * years, pace);
            assert!(!open(&w, Tech::Ironworking) && factor(&w, Tech::Ironworking) == 0.0, "it opens nothing");
            factor(&w, Tech::Copperworking) / pace
        };
        let usual = after(0, 1.0);
        assert_eq!((after(600, 1.0), after(300, 2.0)), (usual, usual), "nobody is late yet");
        assert!((after(800, 1.0) - 2.0 * usual).abs() < 1e-9 && (after(600, 2.0) - 4.0 * usual).abs() < 1e-9);
        assert!((after(90_000, 1.0) - LATEST * usual).abs() < 1e-9);
        // Once they get there they have it all before them again.
        w.cfg.tech_pace = 1.0;
        w.sim_mut(m[1]).knows = tech::with(&[Tech::Copperworking]);
        month(&mut w);
        assert_eq!((w.tribe.reached, factor(&w, Tech::Pottery)), (Era::Copper, pace(Tech::Pottery) * by_size(&w.cfg)));
        assert_eq!(long_tried(&w.cfg, Era::Iron, u32::MAX), 1.0);
    }

    #[test]
    fn iron_age_keeps_catch_up_on_earlier_ages() {
        let (mut w, m) = world(Config::default());
        w.sim_mut(m[0]).knows = Era::Stone.all() | Era::Neolithic.all() | Era::Copper.all() | Era::Bronze.all() | tech::with(&[Tech::Ironworking]);
        month(&mut w);
        assert_eq!(w.tribe.reached, Era::Iron);
        let base = |t: Tech| pace(t) * by_size(&w.cfg);
        assert!((factor(&w, Tech::BronzeArmor) - BEHIND_ONE * base(Tech::BronzeArmor)).abs() < 1e-9);
        assert!((factor(&w, Tech::Wheel) - BEHIND_TWO * base(Tech::Wheel)).abs() < 1e-9);
        assert!((factor(&w, Tech::Steelworking) - base(Tech::Steelworking)).abs() < 1e-9);
    }

    #[test]
    fn coins_wait_for_iron() {
        let (mut w, m) = world(Config::default());
        w.sim_mut(m[0]).knows = tech::with(&STONE) | tech::with(&FARMERS) | Era::Copper.all();
        month(&mut w);
        assert!(open(&w, Tech::BronzeWeapon) && !open(&w, Tech::Coinage));
        w.sim_mut(m[0]).knows |= Era::Bronze.all();
        month(&mut w);
        assert!(factor(&w, Tech::Coinage) > 0.0);
        // Even then not before someone knows iron, where there is any to know.
        assert!(before_iron(&w, Era::Bronze.all()) && !before_iron(&w, tech::with(&[Tech::Ironworking])));
        w.cfg.advanced_tech = false;
        assert!(!before_iron(&w, Era::Bronze.all()));
    }

    #[test]
    fn polity_nouns_follow_the_age_and_way_of_rule() {
        use crate::statecraft::Regime;
        assert_eq!(Era::Stone.polity(None), ("band", "bands"));
        assert_eq!(Era::Stone.polity(Some(Regime::Kingship)), ("band", "bands"));
        assert_eq!(Era::Neolithic.polity(None), ("tribe", "tribes"));
        assert_eq!(Era::Neolithic.polity(Some(Regime::Temple)), ("tribe", "tribes"));
        assert_eq!(Era::Copper.polity(None), ("chiefdom", "chiefdoms"));
        assert_eq!(Era::Copper.polity(Some(Regime::Chiefs)), ("chiefdom", "chiefdoms"));
        assert_eq!(Era::Copper.polity(Some(Regime::Council)), ("republic", "republics"));
        assert_eq!(Era::Bronze.polity(None), ("realm", "realms"));
        assert_eq!(Era::Bronze.polity(Some(Regime::Kingship)), ("kingdom", "kingdoms"));
        assert_eq!(Era::Bronze.polity(Some(Regime::Temple)), ("temple-state", "temple-states"));
        assert_eq!(Era::Bronze.polity(Some(Regime::Council)), ("republic", "republics"));
        assert_eq!(Era::Bronze.polity(Some(Regime::Merchants)), ("merchant republic", "merchant republics"));
        assert_eq!(Era::Bronze.polity(Some(Regime::League)), ("league", "leagues"));
        assert_eq!(Era::Iron.polity(None), ("state", "states"));
        assert_eq!(Era::Iron.polity(Some(Regime::Kingship)), ("kingdom", "kingdoms"));
        assert_eq!(Era::Iron.polity(Some(Regime::Merchants)), ("merchant republic", "merchant republics"));
        assert_eq!(Era::Iron.polity(Some(Regime::Temple)), ("temple-state", "temple-states"));
    }

    #[test]
    fn writing_waits_for_its_own_age_when_enabled() {
        let (mut w, _) = world(Config::default());
        w.tribe.gates[Era::Copper as usize] = 1.0;
        w.tribe.reached = Era::Neolithic;
        assert!(!open(&w, Tech::Writing) && !open(&w, Tech::Masonry));
        w.cfg.late_letters = false;
        assert!(open(&w, Tech::Writing) && open(&w, Tech::Masonry));
        w.cfg.late_letters = true;
        w.tribe.reached = Era::Copper;
        assert!(open(&w, Tech::Writing) && open(&w, Tech::Masonry));
    }

    #[test]
    fn switched_off_nothing_is_held_back_or_told() {
        let (mut w, m) = world(Config { tech_eras: false, ..Config::default() });
        w.sim_mut(m[0]).knows = tech::with(&FARMERS);
        w.month = 5;
        month(&mut w);
        assert!(Tech::ALL.into_iter().all(|t| factor(&w, t) == 1.0 && open(&w, t)));
        assert!(w.stats.eras == Tally::default() && spread(&w) == ([0; ERAS], [0; ERAS]) && w.tribe.era == Era::Stone);
    }
}
