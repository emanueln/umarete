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
//! Where the world begins in early Italy (see `starts`), all of this is as `italy` has it instead (`Lore`).
//!
//! With `--no-levant` the peoples are of no particular place. Draws from `World::levant_rng`, but for
//! the lands beyond the sea, which are drawn with the rest of what lies there.

use crate::belief::{self, Taboo};
use crate::culture::{self, ANCESTORS, Customs, DIVISION, FEROCITY, HARSHNESS, HIERARCHY, INNOVATION, RICH_FOOD, SPARE_CHILDREN, SPARE_WOMEN, TABOO};
use crate::luxury::Luxury;
use crate::maths::pick;
use crate::names::{Tongues, AMORITE, CANAANITE, EGYPTIAN, FAMILY_COUNT, HATTIC, HURRIAN, LUWIAN, MINOAN, MYCENAEAN, root};
use crate::roles::{self, Bond, Office, Role::{self, Crafts, Dead, Grain, Healing, Love, Sea, Storm, Sun, War, Wild}};
use crate::sim::SimId;
use crate::world::{World, people, person};
use rand::Rng;

/// What there is to know of the peoples of a place and time, each in the order of its families of tongues.
pub(crate) struct Lore {
    pub tin_from: &'static [usize],
    pub wares: &'static [&'static [Luxury]; FAMILY_COUNT],
    pub leanings: &'static [&'static [(usize, f32)]; FAMILY_COUNT],
    pub cults: &'static [&'static [Cult]; FAMILY_COUNT],
    pub more: &'static [&'static [Cult]; FAMILY_COUNT],
    pub tales: &'static [(&'static str, &'static str, Bond)],
    /// The gods who were asked for rain, health, children and victory.
    pub asked: &'static [&'static [&'static str]; 4],
}

static LORE: Lore = Lore { tin_from: &TIN_FROM, wares: &WARES, leanings: &LEANINGS, cults: &CULTS, more: &MORE, tales: &TALES, asked: &ASKED };

/// The lore of the peoples who speak these tongues.
pub(crate) fn lore_of(tongues: Tongues) -> &'static Lore {
    if tongues == Tongues::Italy { &crate::italy::LORE } else { &LORE }
}

/// That of the peoples of this world.
pub(crate) fn lore(world: &World) -> &'static Lore {
    lore_of(world.cfg.spoken())
}

impl Lore {
    /// All the gods that those of a tongue know from of old.
    pub(crate) fn tradition(&self, tongue: usize) -> impl Iterator<Item = &'static Cult> + use<> {
        self.cults[root(tongue)].iter().chain(self.more[root(tongue)])
    }
}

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

/// The lands beyond the sea, which are others where the world begins at a real place (see `starts`).
pub(crate) fn lands(world: &World) -> Vec<(&'static str, usize)> {
    crate::starts::of(&world.cfg).map_or_else(|| LANDS.to_vec(), |s| s.beyond().collect())
}

/// One of the lands where a tongue is spoken.
pub(crate) fn land(world: &mut World, tongue: usize) -> &'static str {
    let lands: Vec<&'static str> = lands(world).into_iter().filter(|l| l.1 == tongue).map(|l| l.0).collect();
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
pub(crate) fn lean(lore: &Lore, customs: &mut Customs, tongue: usize) {
    for &(k, way) in lore.leanings[root(tongue)] {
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
    /// What it was turned to for, as far as anyone can tell (see `roles`).
    pub office: Office,
}

pub(crate) const fn cult(god: &'static str, taboos: &'static [Taboo], views: &'static [(usize, f32)], office: Office) -> Cult {
    Cult { god, taboos, views, office }
}

pub(crate) const fn he(main: Role, second: Option<Role>) -> Office {
    Office { main, second, she: false }
}

pub(crate) const fn she(main: Role, second: Option<Role>) -> Office {
    Office { main, second, she: true }
}

/// Much of something, and little of it.
pub(crate) const MUCH: f32 = 0.95;
pub(crate) const LITTLE: f32 = 0.05;

/// The cults of each tongue, in the order of the families.
pub(crate) const CULTS: [&[Cult]; FAMILY_COUNT] = [
    // Eteocypriot: what the sanctuaries and bronzes of the island show.
    &[
        cult("the Great Goddess", &[Taboo::Grove, Taboo::SmallGame], &[(DIVISION, LITTLE), (SPARE_CHILDREN, MUCH)], she(Love, Some(Grain))),
        cult("the Horned God", &[Taboo::BigGame], &[(RICH_FOOD, MUCH), (ANCESTORS, MUCH)], he(Grain, Some(Wild))),
        cult("the Ingot God", &[Taboo::Grove, Taboo::BigGame], &[(INNOVATION, MUCH), (FEROCITY, MUCH)], he(Crafts, Some(War))),
    ],
    // Luwian.
    &[
        cult("Tarhunt", &[Taboo::Grove, Taboo::BigGame], &[(HIERARCHY, MUCH), (ANCESTORS, MUCH)], he(Storm, Some(War))),
        cult("Kamrusepa", &[Taboo::Plants], &[(SPARE_CHILDREN, MUCH), (TABOO, MUCH)], she(Healing, None)),
        cult("Santa", &[Taboo::BigGame], &[(FEROCITY, MUCH), (RICH_FOOD, MUCH)], he(War, None)),
    ],
    // Hurrian.
    &[
        cult("Teshub", &[Taboo::BigGame, Taboo::Grove], &[(HIERARCHY, MUCH), (FEROCITY, MUCH)], he(Storm, Some(War))),
        cult("Shaushka", &[Taboo::SmallGame], &[(DIVISION, LITTLE), (TABOO, MUCH)], she(Love, Some(War))),
        cult("Kumarbi", &[Taboo::Plants], &[(ANCESTORS, MUCH), (INNOVATION, MUCH)], he(Grain, Some(Dead))),
    ],
    // Canaanite.
    &[
        cult("Baal", &[Taboo::BigGame], &[(FEROCITY, MUCH), (RICH_FOOD, MUCH)], he(Storm, Some(Sea))),
        cult("Astarte", &[Taboo::SmallGame], &[(DIVISION, LITTLE), (RICH_FOOD, MUCH)], she(Love, Some(War))),
        cult("Reshef", &[Taboo::BigGame, Taboo::Grove], &[(FEROCITY, MUCH), (TABOO, MUCH)], he(Healing, Some(War))),
        cult("Kothar", &[Taboo::Grove], &[(INNOVATION, MUCH), (HARSHNESS, LITTLE)], he(Crafts, None)),
    ],
    // Amorite.
    &[
        cult("Dagan", &[Taboo::Plants], &[(ANCESTORS, MUCH), (HIERARCHY, MUCH)], he(Grain, Some(Dead))),
        cult("Amurru", &[Taboo::SmallGame], &[(DIVISION, MUCH), (RICH_FOOD, MUCH)], he(Wild, None)),
        cult("Addu", &[Taboo::Grove], &[(HARSHNESS, MUCH), (ANCESTORS, MUCH)], he(Storm, Some(Sun))),
    ],
    // Egyptian.
    &[
        cult("Osiris", &[Taboo::Plants, Taboo::Grove], &[(ANCESTORS, MUCH), (TABOO, MUCH)], he(Dead, Some(Grain))),
        cult("Hathor", &[Taboo::Grove], &[(FEROCITY, LITTLE), (RICH_FOOD, MUCH)], she(Love, Some(Crafts))),
        cult("Ptah", &[Taboo::SmallGame], &[(INNOVATION, MUCH), (HIERARCHY, MUCH)], he(Crafts, None)),
    ],
    // Minoan.
    &[
        cult("Britomartis", &[Taboo::SmallGame], &[(DIVISION, LITTLE), (SPARE_WOMEN, MUCH)], she(Wild, None)),
        cult("Asasara", &[Taboo::Grove], &[(DIVISION, LITTLE), (FEROCITY, LITTLE)], she(Love, None)),
        cult("Velchanos", &[Taboo::BigGame], &[(RICH_FOOD, MUCH), (INNOVATION, MUCH)], he(Storm, Some(Grain))),
    ],
    // Mycenaean.
    &[
        cult("Potnia", &[Taboo::Grove], &[(HIERARCHY, MUCH), (ANCESTORS, MUCH)], she(Grain, Some(Crafts))),
        cult("Poseidaon", &[Taboo::BigGame], &[(FEROCITY, MUCH), (HIERARCHY, MUCH)], he(Sea, None)),
        cult("Dionysos", &[Taboo::Plants], &[(RICH_FOOD, MUCH), (HARSHNESS, LITTLE)], he(Dead, Some(Grain))),
    ],
    // Hattic.
    &[
        cult("Wurunsemu", &[Taboo::Grove], &[(HARSHNESS, LITTLE), (DIVISION, LITTLE)], she(Sun, None)),
        cult("Taru", &[Taboo::BigGame], &[(HIERARCHY, MUCH), (TABOO, MUCH)], he(Storm, None)),
        cult("Telipinu", &[Taboo::Plants], &[(SPARE_CHILDREN, MUCH), (HARSHNESS, LITTLE)], he(Grain, None)),
    ],
];

/// More gods that those of each tongue had beside them, for peoples who worship a whole pantheon (see `roles`). Nothing is known of the
/// island's own beyond a few bronzes and clay shrines, and the one here goes by the bulls and bull masks among them.
const MORE: [&[Cult]; FAMILY_COUNT] = [
    &[cult("the Bull God", &[Taboo::BigGame], &[(HIERARCHY, MUCH), (RICH_FOOD, MUCH)], he(Storm, Some(Dead)))],
    &[
        cult("Tiwat", &[Taboo::SmallGame], &[(HARSHNESS, MUCH), (HIERARCHY, MUCH)], he(Sun, None)),
        cult("Runtiya", &[Taboo::BigGame], &[(TABOO, MUCH), (ANCESTORS, MUCH)], he(Wild, None)),
    ],
    &[
        cult("Shimige", &[Taboo::Grove], &[(HARSHNESS, MUCH), (HIERARCHY, MUCH)], he(Sun, None)),
        cult("Allani", &[Taboo::Plants], &[(ANCESTORS, MUCH), (TABOO, MUCH)], she(Dead, None)),
    ],
    &[
        cult("Shapash", &[Taboo::Plants], &[(HARSHNESS, LITTLE), (ANCESTORS, MUCH)], she(Sun, Some(Dead))),
        cult("Athirat", &[Taboo::Grove], &[(SPARE_CHILDREN, MUCH), (DIVISION, LITTLE)], she(Sea, Some(Love))),
    ],
    &[
        cult("Shamash", &[Taboo::Plants], &[(HARSHNESS, MUCH), (SPARE_WOMEN, MUCH)], he(Sun, None)),
        cult("Ishtar", &[Taboo::BigGame], &[(FEROCITY, MUCH), (DIVISION, LITTLE)], she(War, Some(Love))),
    ],
    &[
        cult("Re", &[Taboo::SmallGame], &[(HIERARCHY, MUCH), (HARSHNESS, MUCH)], he(Sun, None)),
        cult("Sekhmet", &[Taboo::BigGame], &[(FEROCITY, MUCH), (TABOO, MUCH)], she(Healing, Some(War))),
        cult("Set", &[Taboo::Plants], &[(FEROCITY, MUCH), (INNOVATION, MUCH)], he(Storm, Some(War))),
    ],
    &[cult("the Snake Goddess", &[Taboo::Plants], &[(ANCESTORS, MUCH), (DIVISION, LITTLE)], she(Dead, Some(Healing)))],
    &[
        cult("Zeus", &[Taboo::Grove], &[(HIERARCHY, MUCH), (HARSHNESS, MUCH)], he(Storm, Some(Sun))),
        cult("Enyalios", &[Taboo::BigGame], &[(FEROCITY, MUCH), (HIERARCHY, MUCH)], he(War, None)),
        cult("Paiawon", &[Taboo::SmallGame], &[(TABOO, MUCH), (HARSHNESS, LITTLE)], he(Healing, None)),
    ],
    &[
        cult("Wurunkatte", &[Taboo::Grove], &[(FEROCITY, MUCH), (HIERARCHY, MUCH)], he(War, None)),
        cult("Lelwani", &[Taboo::Plants], &[(ANCESTORS, MUCH), (TABOO, MUCH)], she(Dead, Some(Healing))),
        cult("Inara", &[Taboo::BigGame], &[(DIVISION, LITTLE), (RICH_FOOD, MUCH)], she(Wild, None)),
    ],
];

/// What was told of them at the time, or not long after: whose child, wife, brother or enemy one was.
const TALES: [(&str, &str, Bond); 17] = [
    ("Teshub", "Shaushka", Bond::Siblings),
    ("Kumarbi", "Teshub", Bond::Parent),
    ("Dagan", "Baal", Bond::Parent),
    ("Shaushka", "Shimige", Bond::Siblings),
    ("Dagan", "Addu", Bond::Parent),
    ("Shamash", "Ishtar", Bond::Siblings),
    ("Osiris", "Set", Bond::Rivals),
    ("Re", "Hathor", Bond::Parent),
    ("Ptah", "Sekhmet", Bond::Spouses),
    ("Athirat", "Baal", Bond::Rivals),
    ("Zeus", "Poseidaon", Bond::Siblings),
    ("Zeus", "Dionysos", Bond::Parent),
    ("Taru", "Wurunsemu", Bond::Spouses),
    ("Taru", "Telipinu", Bond::Parent),
    ("Taru", "Inara", Bond::Parent),
    ("the Great Goddess", "the Bull God", Bond::Spouses),
    ("Tarhunt", "Santa", Bond::Rivals),
];

/// Who was asked for rain, for health, for children and for victory, as far as that is known.
const ASKED: [&[&str]; 4] = [
    &["Tarhunt", "Teshub", "Baal", "Addu", "Taru", "Dagan"],
    &["Kamrusepa", "Reshef"],
    &["the Great Goddess", "Hathor"],
    &["Santa", "Shaushka", "Astarte"],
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
    /// What else tells it apart.
    told: Told,
}

/// What tells a faith from others of the same god that would be called the same: the people who first held it, by tribe id,
/// whoever preached it, or how many there had been among that people.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Told {
    Alone,
    Among(u32),
    By(SimId),
    Nth(usize, u32),
    /// It is that of a land beyond the sea (see `missions`).
    Of(&'static str),
}

impl Following {
    /// "the cult of Astarte", "the reformed cult of Baal among the ...", with `who` naming the people and `whose` telling
    /// of the one who preached it.
    fn name(&self, who: impl Fn(u32) -> String, whose: impl Fn(SimId, &str) -> String) -> String {
        let cult = format!("{}cult of {}", if self.reformed { "reformed " } else { "" }, self.cult.god);
        match self.told {
            Told::Alone => format!("the {cult}"),
            Told::Among(t) => format!("the {cult} among the {}", who(t)),
            Told::By(id) => whose(id, &cult),
            Told::Of(land) => format!("the {cult} of {land}"),
            Told::Nth(n, t) => {
                let ending = match (n % 10, n % 100) {
                    (_, 11..=13) => "th",
                    (1, _) => "st",
                    (2, _) => "nd",
                    (3, _) => "rd",
                    _ => "th",
                };
                let nth = ["second", "third", "fourth", "fifth", "sixth"].get(n - 2).map_or_else(|| format!("{n}{ending}"), |o| o.to_string());
                format!("the {nth} {cult} among the {}", who(t))
            }
        }
    }
}

/// How many faiths there have been of a god.
fn held(world: &World, god: &str) -> usize {
    world.faiths.iter().filter(|f| f.cult.is_some_and(|c| c.cult.god == god)).count()
}

/// One of the cults of a tongue whose god has the fewest faiths, leaving out `old`.
fn freshest(world: &mut World, tongue: usize, old: Option<&Cult>) -> &'static Cult {
    let open: Vec<&'static Cult> = lore(world).cults[root(tongue)].iter().filter(|c| Some(*c) != old).collect();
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
/// is otherwise what the quarrel made of it. `by` is whoever preached it, if that is known.
pub(crate) fn take_cult(world: &mut World, faith: u32, tongue: usize, customs: &Customs, brought: Option<&'static Cult>, by: Option<SimId>) {
    if !world.cfg.levant {
        return;
    }
    let k = faith as usize - 1;
    let from = world.faiths[k].from;
    let old = from.and_then(|f| world.faiths[f as usize - 1].cult).map(|f| f.cult);
    let cult = match old {
        // Where each has its own business, it is over the ways of one of them that people part.
        Some(old) if roles::on(world) => old,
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
    let namesakes: Vec<(u32, Told)> = world.faiths.iter().filter_map(|f| f.cult.filter(|c| c.cult.god == cult.god && c.reformed == reformed).map(|c| (f.tribe, c.told))).collect();
    // Two who preached may well have had the same name.
    let same = |a: Told, b: Told| match (a, b) {
        (Told::By(x), Told::By(y)) => world.sim(x).name == world.sim(y).name,
        _ => a == b,
    };
    let nth = Told::Nth(1 + namesakes.iter().filter(|n| n.0 == tribe).count(), tribe);
    let told = [namesakes.is_empty().then_some(Told::Alone), namesakes.iter().all(|n| n.0 != tribe).then_some(Told::Among(tribe)), by.map(Told::By)];
    let told = told.into_iter().flatten().find(|&t| namesakes.iter().all(|n| !same(n.1, t))).unwrap_or(nth);
    world.faiths[k].cult = Some(Following { cult, reformed, told });
}

/// A faith is called after the land beyond the sea that it comes from.
pub(crate) fn of_land(world: &mut World, faith: u32, name: &str) {
    let land = lands(world).into_iter().find(|l| l.0 == name);
    if let (Some(land), Some(cult)) = (land, &mut world.faiths[faith as usize - 1].cult) {
        cult.told = Told::Of(land.0);
    }
}

fn following(world: &World, faith: u32) -> Option<Following> {
    faith.checked_sub(1).and_then(|k| world.faiths.get(k as usize)).and_then(|f| f.cult)
}

/// A new faith's cult as the chronicle names it when it tells of whoever preached it, after a comma; or nothing where there
/// are no cults.
pub(crate) fn named(world: &World, faith: u32) -> String {
    following(world, faith).map_or_else(String::new, |f| format!(", {}", f.name(people, |_, cult| format!("their own {cult}"))))
}

/// Any faith's cult as the chronicle names it.
pub(crate) fn told(world: &World, faith: u32) -> Option<String> {
    following(world, faith).map(|f| f.name(people, |id, cult| format!("the {cult} that {} preached", person(id))))
}

/// The god of a faith, where they have names.
pub(crate) fn god(world: &World, faith: u32) -> Option<&'static str> {
    following(world, faith).map(|f| f.cult.god)
}

/// What the god of a faith was turned to for, where it has a name.
pub(crate) fn office(world: &World, faith: u32) -> Option<Office> {
    following(world, faith).map(|f| f.cult.office)
}

/// What people of the time asked the god of a faith for, as far as that is known: rain, health, children or victory.
pub(crate) fn asked_for(world: &World, faith: u32) -> Option<usize> {
    let god = god(world, faith)?;
    lore(world).asked.iter().position(|gods| gods.contains(&god))
}

/// The same for the report and the page, with the people's name written out.
pub(crate) fn cult_name(world: &World, faith: u32) -> Option<String> {
    let who = |t: u32| world.lineage.iter().find(|b| b.id == t).map_or_else(|| "outcasts".to_string(), |b| b.name.clone());
    following(world, faith).map(|f| f.name(who, |id, cult| format!("the {cult} that {} preached", world.sim(id).name)))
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
        let lores = [Tongues::Levant, Tongues::Italy].map(lore_of);
        for (lore, tongue, leanings) in lores.into_iter().flat_map(|l| l.leanings.iter().enumerate().map(move |(t, k)| (l, t, k))) {
            for &(k, way) in *leanings {
                let drawn: Vec<f32> = (0..=1000).map(|n| {
                    let mut customs = [n as f32 / 1000.0; culture::COUNT];
                    lean(lore, &mut customs, tongue);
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
                take_cult(&mut w, id, tongue, &customs, None, None);
                let god = following(&w, id).unwrap().cult.god;
                assert!(!gods.contains(&god) && held(&w, god) == 1, "{god} again, with others free");
                gods.push(god);
            }
            assert_eq!(w.faiths.len() - before, gods.len());
        }
        // Once all are taken, another people has its own cult of one of them, and is told apart.
        let names: Vec<String> = (0..CULTS[HURRIAN].len() * 2).map(|n| {
            let id = belief::found(&mut w, 100 + n as u32, customs, None);
            take_cult(&mut w, id, HURRIAN, &customs, None, None);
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
            let mut w = World::new(Config { pantheons: false, ..small(1) }, seed);
            let old = w.tribes[0].faith;
            let tongue = w.tribes[0].language.family;
            let new = belief::found(&mut w, 0, customs, Some(old));
            let drawn = w.faiths[new as usize - 1].clone();
            take_cult(&mut w, new, tongue, &customs, None, None);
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
    fn however_often_a_people_falls_out_over_a_god_each_faith_has_a_name_of_its_own() {
        for preached in [true, false] {
            let mut w = World::new(small(1), 4);
            let (tongue, customs) = (w.tribes[0].language.family, [0.5; culture::COUNT]);
            let members = w.tribes[0].members.clone();
            let mut names = vec![cult_name(&w, w.tribes[0].faith).unwrap()];
            for n in 0..12 {
                let last = w.faiths.len() as u32;
                let new = belief::found(&mut w, 0, customs, Some(last));
                // One of them preaches two new ways in a row.
                let by = members[if n == 5 { 4 } else { n }];
                take_cult(&mut w, new, tongue, &customs, None, preached.then_some(by));
                let name = cult_name(&w, new).unwrap();
                assert!(!names.contains(&name), "{name} twice");
                assert!(name.len() < 80 && !name.contains("later"), "{name}");
                assert!(!named(&w, new).contains(" that "), "whoever preached it is spoken of already: {}", named(&w, new));
                names.push(name);
            }
            assert_eq!(names.iter().any(|n| n.ends_with(" preached")), preached, "{names:?}");
        }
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
            take_cult(&mut w, id, CANAANITE, &customs, Some(astarte), None);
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
        take_cult(&mut w, id, CANAANITE, &customs, Some(&CULTS[CANAANITE][0]), None);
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