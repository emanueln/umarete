//! The island as something like Cyprus long ago (see `Config::levant`): which peoples there are, on it and
//! beyond the sea, what they call themselves and their gods, and what ways they lean to.
//!
//! Their tongues are the families of `names::LEVANT`. The realms over the sea are lands of that age,
//! by the names they had then (`LANDS`). Each people leans a little towards a few customs where
//! something is known of those who spoke its tongue, and a faith it founds is one of their old cults,
//! with what that cult forbids and teaches as a pull on the faith.
//!
//! All of it is a loose sketch. Little is known of some of these peoples and nothing for certain of
//! many of their ways; a people here is no more than its own draws, pulled gently one way, and may
//! well come out quite unlike its leaning.
//!
//! With `--no-levant` the peoples are of no particular place. Draws from `World::levant_rng`, but for
//! the lands beyond the sea, which are drawn with the rest of what lies there.

use crate::belief::{self, Taboo};
use crate::culture::{self, ANCESTORS, Customs, DIVISION, FEROCITY, HARSHNESS, HIERARCHY, INNOVATION, RICH_FOOD, SPARE_CHILDREN, SPARE_WOMEN, TABOO};
use crate::luxury::Luxury;
use crate::maths::pick;
use crate::names::{AMORITE, CANAANITE, EGYPTIAN, FAMILY_COUNT, HATTIC, HURRIAN, LUWIAN, MINOAN, MYCENAEAN};
use crate::world::{World, people};
use rand::Rng;

// ---- The lands beyond the sea ----

/// What they were called, and what was spoken there. The island's own tongue is spoken nowhere else.
pub(crate) const LANDS: [(&str, usize); 17] = [
    ("Kemet", EGYPTIAN),
    ("Hatti", HATTIC),
    ("Keftiu", MINOAN),
    ("Kaptara", MINOAN),
    ("Ahhiyawa", MYCENAEAN),
    ("Ugarit", CANAANITE),
    ("Gubla", CANAANITE),
    ("Sidon", CANAANITE),
    ("Mari", AMORITE),
    ("Yamhad", AMORITE),
    ("Qatna", AMORITE),
    ("Arzawa", LUWIAN),
    ("Lukka", LUWIAN),
    ("Tarhuntassa", LUWIAN),
    ("Mitanni", HURRIAN),
    ("Kizzuwatna", HURRIAN),
    ("Alalakh", HURRIAN),
];

/// Where the tongues are spoken whose lands the caravans with tin come through, on their way to the sea.
pub(crate) const TIN_FROM: [usize; 3] = [HURRIAN, CANAANITE, AMORITE];

/// The fine things that the lands of each tongue were known for, in the order of the families.
pub(crate) const WARES: [&[Luxury]; FAMILY_COUNT] = [
    &[Luxury::Wine],
    &[Luxury::Furs, Luxury::Wine],
    &[Luxury::Glass, Luxury::Furs],
    &[Luxury::Glass, Luxury::Wine, Luxury::Incense],
    &[Luxury::Spices, Luxury::Jewelry],
    &[Luxury::Jewelry, Luxury::Incense, Luxury::Glass],
    &[Luxury::Jewelry, Luxury::Spices, Luxury::Wine],
    &[Luxury::Amber, Luxury::Wine],
    &[Luxury::Furs, Luxury::Jewelry],
];

/// One of the lands where a tongue is spoken.
pub(crate) fn land(world: &mut World, tongue: usize) -> &'static str {
    let lands: Vec<&str> = LANDS.iter().filter(|l| l.1 == tongue).map(|l| l.0).collect();
    lands[pick(&mut world.offmap_rng, lands.len())]
}

/// A land beyond the sea as it is spoken of: those of that age by their names alone.
pub(crate) fn the(world: &World, name: &str) -> String {
    if world.cfg.levant { name.to_string() } else { format!("the {name}") }
}

// ---- Ways ----

/// How hard a people's ways are pulled towards what it leans to. A custom drawn at one end stays
/// there, and one drawn half-way moves by a quarter of this, so over many peoples of a tongue the
/// mean moves by a sixth of it.
const LEAN: f32 = 0.6;

/// Which customs those of each tongue lean to, and which way, in the order of the families.
const LEANINGS: [&[(usize, f32)]; FAMILY_COUNT] = [
    // Eteocypriot: chamber tombs, and copper.
    &[(ANCESTORS, 1.0), (INNOVATION, 1.0)],
    // Luwian: banquets on the stones set up for the dead.
    &[(ANCESTORS, 1.0), (RICH_FOOD, 1.0)],
    // Hurrian: horses and glass, and rites of cleansing.
    &[(INNOVATION, 1.0), (TABOO, 1.0)],
    // Canaanite: the alphabet, and feasts with the forefathers.
    &[(INNOVATION, 1.0), (ANCESTORS, 1.0)],
    // Amorite: offerings to long lines of forefathers, and written law.
    &[(ANCESTORS, 1.0), (HARSHNESS, 1.0)],
    // Egyptian: tombs, rank, and purity.
    &[(ANCESTORS, 1.0), (HIERARCHY, 1.0), (TABOO, 1.0)],
    // Minoan: women to the fore, few walls, saffron and wine.
    &[(DIVISION, -1.0), (FEROCITY, -1.0), (RICH_FOOD, 1.0)],
    // Mycenaean: lords in their halls, buried with their arms.
    &[(HIERARCHY, 1.0), (FEROCITY, 1.0)],
    // Hattic: many festivals, and laws that would sooner have amends than blood.
    &[(culture::FAITH, 1.0), (HARSHNESS, -1.0)],
];

/// Pull customs as they were drawn towards what those of a tongue lean to. No draws: a custom at
/// either end stays put, so a people can still be anything.
pub(crate) fn lean(customs: &mut Customs, tongue: usize) {
    for &(k, way) in LEANINGS[tongue] {
        let v = customs[k];
        customs[k] = v + way * LEAN * v * (1.0 - v);
    }
}

// ---- Cults ----

/// One of the old cults: its god, what it is apt to forbid, and what it teaches, as far as
/// anything is known of that.
#[derive(Debug, PartialEq)]
pub struct Cult {
    pub god: &'static str,
    taboos: &'static [Taboo],
    views: &'static [(usize, f32)],
}

const fn cult(god: &'static str, taboos: &'static [Taboo], views: &'static [(usize, f32)]) -> Cult {
    Cult { god, taboos, views }
}

/// Much of something, and little of it.
const MUCH: f32 = 0.95;
const LITTLE: f32 = 0.05;

/// The cults of each tongue, in the order of the families.
pub(crate) const CULTS: [&[Cult]; FAMILY_COUNT] = [
    // Eteocypriot: what the sanctuaries and bronzes of the island show.
    &[
        cult("the Great Goddess", &[Taboo::Grove, Taboo::SmallGame], &[(DIVISION, LITTLE), (SPARE_CHILDREN, MUCH)]),
        cult("the Horned God", &[Taboo::BigGame], &[(RICH_FOOD, MUCH), (ANCESTORS, MUCH)]),
        cult("the Ingot God", &[Taboo::Grove, Taboo::BigGame], &[(INNOVATION, MUCH), (FEROCITY, MUCH)]),
    ],
    // Luwian.
    &[
        cult("Tarhunt", &[Taboo::Grove, Taboo::BigGame], &[(HIERARCHY, MUCH), (ANCESTORS, MUCH)]),
        cult("Kamrusepa", &[Taboo::Plants], &[(SPARE_CHILDREN, MUCH), (TABOO, MUCH)]),
        cult("Santa", &[Taboo::BigGame], &[(FEROCITY, MUCH), (RICH_FOOD, MUCH)]),
    ],
    // Hurrian.
    &[
        cult("Teshub", &[Taboo::BigGame, Taboo::Grove], &[(HIERARCHY, MUCH), (FEROCITY, MUCH)]),
        cult("Shaushka", &[Taboo::SmallGame], &[(DIVISION, LITTLE), (TABOO, MUCH)]),
        cult("Kumarbi", &[Taboo::Plants], &[(ANCESTORS, MUCH), (INNOVATION, MUCH)]),
    ],
    // Canaanite.
    &[
        cult("Baal", &[Taboo::BigGame], &[(FEROCITY, MUCH), (RICH_FOOD, MUCH)]),
        cult("Astarte", &[Taboo::SmallGame], &[(DIVISION, LITTLE), (RICH_FOOD, MUCH)]),
        cult("Reshef", &[Taboo::BigGame, Taboo::Grove], &[(FEROCITY, MUCH), (TABOO, MUCH)]),
        cult("Kothar", &[Taboo::Grove], &[(INNOVATION, MUCH), (HARSHNESS, LITTLE)]),
    ],
    // Amorite.
    &[
        cult("Dagan", &[Taboo::Plants], &[(ANCESTORS, MUCH), (HIERARCHY, MUCH)]),
        cult("Amurru", &[Taboo::SmallGame], &[(DIVISION, MUCH), (RICH_FOOD, MUCH)]),
        cult("Addu", &[Taboo::Grove], &[(HARSHNESS, MUCH), (ANCESTORS, MUCH)]),
    ],
    // Egyptian.
    &[
        cult("Osiris", &[Taboo::Plants, Taboo::Grove], &[(ANCESTORS, MUCH), (TABOO, MUCH)]),
        cult("Hathor", &[Taboo::Grove], &[(FEROCITY, LITTLE), (RICH_FOOD, MUCH)]),
        cult("Ptah", &[Taboo::SmallGame], &[(INNOVATION, MUCH), (HIERARCHY, MUCH)]),
    ],
    // Minoan.
    &[
        cult("Britomartis", &[Taboo::SmallGame], &[(DIVISION, LITTLE), (SPARE_WOMEN, MUCH)]),
        cult("Asasara", &[Taboo::Grove], &[(DIVISION, LITTLE), (FEROCITY, LITTLE)]),
        cult("Velchanos", &[Taboo::BigGame], &[(RICH_FOOD, MUCH), (INNOVATION, MUCH)]),
    ],
    // Mycenaean.
    &[
        cult("Potnia", &[Taboo::Grove], &[(HIERARCHY, MUCH), (ANCESTORS, MUCH)]),
        cult("Poseidaon", &[Taboo::BigGame], &[(FEROCITY, MUCH), (HIERARCHY, MUCH)]),
        cult("Dionysos", &[Taboo::Plants], &[(RICH_FOOD, MUCH), (HARSHNESS, LITTLE)]),
    ],
    // Hattic.
    &[
        cult("Wurunsemu", &[Taboo::Grove], &[(HARSHNESS, LITTLE), (DIVISION, LITTLE)]),
        cult("Taru", &[Taboo::BigGame], &[(HIERARCHY, MUCH), (TABOO, MUCH)]),
        cult("Telipinu", &[Taboo::Plants], &[(SPARE_CHILDREN, MUCH), (HARSHNESS, LITTLE)]),
    ],
];

/// Chance that a faith takes what its cult is apt to forbid and not something else, how far what the
/// cult teaches weighs against what its founders hold to, and chance that those who break away keep the god.
const FORBIDS: f64 = 0.75;
const PULL: f32 = 0.5;
const KEEPS_GOD: f64 = 0.5;

/// The cult that a faith is, and what tells it from others of the same god.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Following {
    pub cult: &'static Cult,
    /// It broke with a faith of the same god.
    reformed: bool,
    /// The people who first held it, by tribe id, where another faith would be called the same.
    among: Option<u32>,
    /// And where even that would not tell them apart.
    later: bool,
}

impl Following {
    /// "the cult of Astarte", "the reformed cult of Baal among the ...", with `who` naming the people.
    fn name(&self, who: impl Fn(u32) -> String) -> String {
        let later = if self.later { "later " } else { "" };
        let reformed = if self.reformed { "reformed " } else { "" };
        let among = self.among.map_or_else(String::new, |t| format!(" among the {}", who(t)));
        format!("the {later}{reformed}cult of {}{among}", self.cult.god)
    }
}

/// How many faiths there have been of a god.
fn held(world: &World, god: &str) -> usize {
    world.faiths.iter().filter(|f| f.cult.is_some_and(|c| c.cult.god == god)).count()
}

/// One of the cults of a tongue whose god has the fewest faiths, leaving out `old`.
fn freshest(world: &mut World, tongue: usize, old: Option<&Cult>) -> &'static Cult {
    let open: Vec<&'static Cult> = CULTS[tongue].iter().filter(|c| Some(*c) != old).collect();
    let fewest = open.iter().map(|c| held(world, c.god)).min().unwrap_or(0);
    let open: Vec<&'static Cult> = open.into_iter().filter(|c| held(world, c.god) == fewest).collect();
    open[pick(&mut world.levant_rng, open.len())]
}

/// The cult that the people of a land beyond the sea hold to.
pub(crate) fn cult_over_there(world: &mut World, tongue: usize) -> &'static Cult {
    freshest(world, tongue, None)
}

/// A faith just founded by people of a tongue, who live by `customs`, is one of the old cults: the
/// one they bring with them (`brought`), or one of their tongue's that nobody has taken up yet. What it
/// forbids and teaches leans that way. One that broke with another keeps its god or takes another, and
/// is otherwise what the quarrel made of it.
pub(crate) fn take_cult(world: &mut World, faith: u32, tongue: usize, customs: &Customs, brought: Option<&'static Cult>) {
    if !world.cfg.levant {
        return;
    }
    let k = faith as usize - 1;
    let from = world.faiths[k].from;
    let old = from.and_then(|f| world.faiths[f as usize - 1].cult).map(|f| f.cult);
    let cult = match old {
        Some(old) if world.levant_rng.gen_bool(KEEPS_GOD) => old,
        Some(old) => freshest(world, tongue, Some(old)),
        None => match brought {
            Some(cult) => cult,
            None => freshest(world, tongue, None),
        },
    };
    if old.is_none() {
        for &(custom, stance) in cult.views {
            if belief::open_customs(world).contains(&custom) {
                world.faiths[k].tenets[custom] = Some(PULL * stance + (1.0 - PULL) * customs[custom]);
            }
        }
        if world.levant_rng.gen_bool(FORBIDS) {
            world.faiths[k].taboo = cult.taboos[pick(&mut world.levant_rng, cult.taboos.len())];
        }
    }
    let tribe = world.faiths[k].tribe;
    let reformed = old.is_some_and(|o| o.god == cult.god);
    let namesakes: Vec<(u32, bool)> = world.faiths.iter().filter_map(|f| f.cult.filter(|c| c.cult.god == cult.god && c.reformed == reformed).map(|_| (f.tribe, true))).collect();
    let (among, later) = ((!namesakes.is_empty()).then_some(tribe), namesakes.iter().any(|n| n.0 == tribe));
    world.faiths[k].cult = Some(Following { cult, reformed, among, later });
}

fn following(world: &World, faith: u32) -> Option<Following> {
    faith.checked_sub(1).and_then(|k| world.faiths.get(k as usize)).and_then(|f| f.cult)
}

/// A new faith's cult as the chronicle names it, after a comma; or nothing where there are no cults.
pub(crate) fn named(world: &World, faith: u32) -> String {
    following(world, faith).map_or_else(String::new, |f| format!(", {}", f.name(people)))
}

/// The same for the report and the page, with the people's name written out.
pub(crate) fn cult_name(world: &World, faith: u32) -> Option<String> {
    let who = |t: u32| world.lineage.iter().find(|b| b.id == t).map_or_else(|| "outcasts".to_string(), |b| b.name.clone());
    following(world, faith).map(|f| f.name(who))
}

pub fn on(world: &World) -> bool {
    world.cfg.levant
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::ETEOCYPRIOT;
    use crate::world::Config;

    fn small(tribes: u32) -> Config {
        Config { grid: 6, founding_tribes: tribes, ..Config::default() }
    }

    #[test]
    fn a_leaning_shifts_the_mean_and_leaves_a_wide_spread() {
        for (tongue, leanings) in LEANINGS.iter().enumerate() {
            for &(k, way) in *leanings {
                let drawn: Vec<f32> = (0..=1000).map(|n| {
                    let mut customs = [n as f32 / 1000.0; culture::COUNT];
                    lean(&mut customs, tongue);
                    customs[k]
                }).collect();
                let mean = drawn.iter().sum::<f32>() / drawn.len() as f32;
                assert!((mean - (0.5 + way * 0.1)).abs() < 0.01, "{tongue} {k}: {mean}");
                assert_eq!((drawn[0], drawn[1000]), (0.0, 1.0), "anything can still come out");
                assert!(drawn.windows(2).all(|w| w[0] < w[1]));
            }
        }
    }

    #[test]
    fn somebody_always_speaks_the_islands_own_tongue_and_nobody_over_the_sea_does() {
        for seed in 0..20 {
            let w = World::new(small(4), seed);
            let island: Vec<usize> = w.tribes.iter().map(|t| t.language.family).filter(|&f| f == ETEOCYPRIOT).collect();
            assert_eq!(island.len(), 1);
        }
        assert!(LANDS.iter().all(|l| l.1 != ETEOCYPRIOT));
    }

    #[test]
    fn peoples_of_one_tongue_lean_together_over_many_worlds() {
        let mut honoured: Vec<Vec<f32>> = vec![Vec::new(); 2];
        for seed in 0..150 {
            for (levant, out) in honoured.iter_mut().enumerate() {
                let w = World::new(Config { levant: levant == 1, ..small(4) }, seed);
                out.extend(w.tribes.iter().filter(|t| levant == 0 || t.language.family == EGYPTIAN).map(|t| t.customs[ANCESTORS]));
            }
        }
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        let (plain, leaning) = (mean(&honoured[0]), mean(&honoured[1]));
        assert!(leaning > plain + 0.04, "{plain} {leaning}");
        assert!(honoured[1].iter().any(|&v| v < 0.2) && honoured[1].iter().any(|&v| v > 0.8));
    }

    #[test]
    fn a_god_is_not_taken_up_twice_while_another_is_free() {
        let mut w = World::new(small(1), 3);
        let customs = [0.5; culture::COUNT];
        for (tongue, cults) in CULTS.iter().enumerate() {
            let mut gods: Vec<&str> = Vec::new();
            let before = w.faiths.len();
            let already = cults.iter().filter(|c| held(&w, c.god) > 0).count();
            for _ in already..cults.len() {
                let id = belief::found(&mut w, 0, customs, None);
                take_cult(&mut w, id, tongue, &customs, None);
                let god = following(&w, id).unwrap().cult.god;
                assert!(!gods.contains(&god) && held(&w, god) == 1, "{god} again, with others free");
                gods.push(god);
            }
            assert_eq!(w.faiths.len() - before, gods.len());
        }
        // Once all are taken, another people has its own cult of one of them, and is told apart.
        let names: Vec<String> = (0..CULTS[HURRIAN].len() * 2).map(|n| {
            let id = belief::found(&mut w, 100 + n as u32, customs, None);
            take_cult(&mut w, id, HURRIAN, &customs, None);
            named(&w, id)
        }).collect();
        for (k, name) in names.iter().enumerate() {
            assert!(name.contains(" among the {t"), "{name}");
            assert!(!names[..k].contains(name), "{name} twice");
        }
    }

    #[test]
    fn a_faith_that_breaks_away_can_be_told_from_the_old_one() {
        let customs = [0.5; culture::COUNT];
        let (mut kept, mut left) = (0, 0);
        for seed in 0..40 {
            let mut w = World::new(small(1), seed);
            let old = w.tribes[0].faith;
            let tongue = w.tribes[0].language.family;
            let new = belief::found(&mut w, 0, customs, Some(old));
            let drawn = w.faiths[new as usize - 1].clone();
            take_cult(&mut w, new, tongue, &customs, None);
            let (was, now) = (following(&w, old).unwrap(), following(&w, new).unwrap());
            // The quarrel makes it what it is: the cult only names it.
            assert_eq!((w.faiths[new as usize - 1].taboo, w.faiths[new as usize - 1].tenets), (drawn.taboo, drawn.tenets));
            assert!(CULTS[tongue].iter().any(|c| c == now.cult));
            assert_ne!(named(&w, new), named(&w, old));
            assert_eq!(named(&w, new).contains("reformed cult of"), was.cult == now.cult, "{}", named(&w, new));
            (kept, left) = (kept + (was.cult == now.cult) as u32, left + (was.cult != now.cult) as u32);
        }
        assert!(kept > 8 && left > 8, "{kept} {left}");
    }

    #[test]
    fn what_a_cult_forbids_and_teaches_pulls_a_faith_without_fixing_it() {
        // Canaanites of Astarte: small game, shared work and rich food.
        let astarte = &CULTS[CANAANITE][1];
        let mut w = World::new(Config { belief: true, ..small(1) }, 1);
        let (mut forbidden, mut work) = (0, Vec::new());
        for n in 0..400 {
            let mut customs = [0.5; culture::COUNT];
            customs[DIVISION] = w.levant_rng.gen_range(0.0..=1.0);
            let id = belief::found(&mut w, 0, customs, None);
            take_cult(&mut w, id, CANAANITE, &customs, Some(astarte));
            let faith = &w.faiths[id as usize - 1];
            forbidden += (faith.taboo == Taboo::SmallGame) as u32;
            work.push(faith.tenets[DIVISION].unwrap());
            assert!(faith.tenets.iter().flatten().count() >= belief::MIN_TENETS && faith.tenets[culture::FAITH].is_none(), "{n}: {faith:?}");
        }
        assert!((270..390).contains(&forbidden), "{forbidden} of 400");
        let mean = work.iter().sum::<f32>() / work.len() as f32;
        assert!((mean - 0.275).abs() < 0.04, "{mean}");
        assert!(work.iter().any(|&v| v < 0.1) && work.iter().any(|&v| v > 0.45), "they still differ");
    }

    #[test]
    fn a_cult_teaches_nothing_of_what_people_do_not_hold() {
        let mut w = World::new(Config { nutrition: false, ..small(1) }, 2);
        let customs = [0.5; culture::COUNT];
        let id = belief::found(&mut w, 0, customs, None);
        take_cult(&mut w, id, CANAANITE, &customs, Some(&CULTS[CANAANITE][0]));
        assert_eq!(w.faiths[id as usize - 1].tenets[RICH_FOOD], None);
    }

    #[test]
    fn without_the_switch_there_are_no_cults_and_nothing_is_drawn_for_them() {
        let mut w = World::new(Config { levant: false, ..small(4) }, 5);
        let fresh = w.levant_rng.clone();
        for _ in 0..24 {
            w.step();
        }
        assert!(w.levant_rng == fresh);
        assert!(w.faiths.iter().all(|f| f.cult.is_none() && named(&w, f.id).is_empty()));
    }
}