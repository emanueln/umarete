//! Technology: invention, crafting, use, and how knowledge spreads.
//!
//! Knowledge belongs to individuals, not tribes. Inventive sims spend time and
//! food tinkering for a very small chance of inventing something; whoever knows
//! a technique may build its products, and may teach it, depending on their
//! traits and who is asking. A technique that nobody alive knows is lost.
//!
//! The learned crafts (see `Tech::is_learned`) are not for everyone. A few in
//! each tribe master them, and take on apprentices to follow them: their own
//! children, the chief's circle, specialists and the clever before others (see
//! `apprentice_stage`). Everyone gains by what those few do, and a war or a
//! plague that kills them takes the craft with it.
//!
//! The advanced techniques (see `Tech::is_advanced`) are worked out by rolls of
//! their own, on `World::advanced_rng`, so that a run is the same with and
//! without them until someone invents one. They, and the other techniques with
//! rolls of their own, are no likelier for it: each is as likely as if it were
//! picked from among everything there is to work out.

use crate::market;
use crate::arms;
use crate::letters;
use crate::civic;
use crate::ships;
use crate::cloth;
use crate::better_farming;
use crate::eras::{self, Era};
use crate::imitation;
use crate::skills;
use crate::brewing;
use crate::camp;
use crate::climate;
use crate::culture;
use crate::genes::Trait;
use crate::guilds;
use crate::herds;
use crate::land::Outfit;
use crate::marriage;
use crate::mining;
use crate::sim::{Sim, SimId, ages};
use crate::social::{self, Clients};
use crate::specialists::{self, Role};
use crate::steel;
use crate::taverns;
use crate::tools;
use crate::trade;
use crate::urban;
use crate::wild;
use crate::world::{Tribe, World};
use crate::worth;
use crate::writing;
use rand::Rng;
use rand_chacha::ChaCha8Rng;
use rand::seq::SliceRandom;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tech {
    Cordage,
    SpearThrower,
    Bow,
    Nets,
    GrindingStone,
    Smoking,
    Herbalism,
    Clothing,
    Cultivation,
    Granary,
    Shield,
    Armor,
    BronzeWeapon,
    Fortification,
    Fire,
    Husbandry,
    Writing,
    Sanitation,
    Pottery,
    Irrigation,
    Plow,
    Masonry,
    Wheel,
    Calendar,
    Physic,
    Ironworking,
    /// Boats that cross a strait (see `land`). Only where there is terrain.
    Boats,
    /// Wheels that a river turns, to grind the grain. Only where there is terrain.
    WaterMill,
    /// Pieces of metal of a known worth, to pay with (see `guilds`).
    Coinage,
    /// Copper out of green stone and a hot fire (see `mining`).
    Copperworking,
    /// Salt out of the sea or the rock, and food that keeps in it (see `mining`).
    Saltmaking,
    /// Breaking horses to carry a rider or a load (see `herds`).
    Horsemanship,
    /// Light carts on spoked wheels, and horses trained to draw them into a fight.
    Chariotry,
    /// Baking iron in charcoal and quenching it, which makes steel (see `steel`).
    Steelworking,
    /// Beer out of wet grain (see `taverns`).
    Brewing,
    Dairying,
    CropRotation,
    HeavyPlow,
    Weaving,
    Dyeing,
    Sailing,
    Shipbuilding,
    /// Ovens hotter than any hearth, and the brick that comes out of them (see `civic`).
    Kilns,
    Weights,
    WrittenLaw,
    /// A letter for every sound, and few enough of them to learn in a winter.
    Alphabet,
    Bureaucracy,
    PavedRoads,
    Aqueducts,
    /// A short bow of wood, horn and sinew (see `arms`).
    CompositeBow,
    BronzeArmor,
    /// Riders with bits and saddles, who hold together in a charge.
    Cavalry,
    Siegecraft,
}

/// A physical thing made with a craft, held and used one at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Artifact {
    SpearThrower,
    Bow,
    Nets,
    GrindingStone,
    Clothing,
    Shield,
    Armor,
    BronzeWeapon,
    /// A garment woven from wool, warmer than one sewn from hides.
    Woollens,
    /// Better than bronze, for those who can work it, or worse but cheaper where
    /// it takes steel to beat bronze (see `steel`).
    IronWeapon,
    /// The first metal anyone worked: soft, but better than stone. Only where
    /// metal takes ore (see `mining`).
    CopperWeapon,
    /// For those with a horse to draw it (see `herds::mounts`). Worth little off
    /// open ground, so it has no part in `combat_bonus`.
    Chariot,
    /// Iron hardened in charcoal and water, better than anything before it.
    SteelWeapon,
    /// Sets of tools to work with, of no use in a fight (see `tools`).
    CopperTools,
    BronzeTools,
    IronTools,
    SteelTools,
    /// Better than a plain bow, and armor of metal (see `arms`).
    CompositeBow,
    BronzeArmor,
    Mail,
}

impl Artifact {
    pub const COUNT: usize = 20;
    pub const ALL: [Artifact; Artifact::COUNT] = [
        Artifact::SpearThrower,
        Artifact::Bow,
        Artifact::Nets,
        Artifact::GrindingStone,
        Artifact::Clothing,
        Artifact::Shield,
        Artifact::Armor,
        Artifact::BronzeWeapon,
        Artifact::Woollens,
        Artifact::IronWeapon,
        Artifact::CopperWeapon,
        Artifact::Chariot,
        Artifact::SteelWeapon,
        Artifact::CopperTools,
        Artifact::BronzeTools,
        Artifact::IronTools,
        Artifact::SteelTools,
        Artifact::CompositeBow,
        Artifact::BronzeArmor,
        Artifact::Mail,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Artifact::SpearThrower => "spear-throwers",
            Artifact::Bow => "bows",
            Artifact::Nets => "nets",
            Artifact::GrindingStone => "grinding stones",
            Artifact::Clothing => "garments",
            Artifact::Shield => "shields",
            Artifact::Armor => "armor",
            Artifact::BronzeWeapon => "bronze weapons",
            Artifact::Woollens => "woollens",
            Artifact::IronWeapon => "iron weapons",
            Artifact::CopperWeapon => "copper weapons",
            Artifact::Chariot => "chariots",
            Artifact::SteelWeapon => "steel weapons",
            Artifact::CopperTools => "copper tools",
            Artifact::BronzeTools => "bronze tools",
            Artifact::IronTools => "iron tools",
            Artifact::SteelTools => "steel tools",
            Artifact::CompositeBow => "composite bows",
            Artifact::BronzeArmor => "suits of bronze armor",
            Artifact::Mail => "coats of mail",
        }
    }

    /// The craft that teaches someone to make this thing.
    pub fn tech(self) -> Tech {
        match self {
            Artifact::SpearThrower => Tech::SpearThrower,
            Artifact::Bow => Tech::Bow,
            Artifact::Nets => Tech::Nets,
            Artifact::GrindingStone => Tech::GrindingStone,
            Artifact::Clothing => Tech::Clothing,
            // Husbandry takes cordage, and who can twist cord can spin.
            Artifact::Woollens => Tech::Husbandry,
            Artifact::Shield => Tech::Shield,
            Artifact::Armor => Tech::Armor,
            Artifact::BronzeWeapon => Tech::BronzeWeapon,
            Artifact::IronWeapon => Tech::Ironworking,
            Artifact::CopperWeapon => Tech::Copperworking,
            Artifact::Chariot => Tech::Chariotry,
            Artifact::SteelWeapon => Tech::Steelworking,
            Artifact::CompositeBow => Tech::CompositeBow,
            // Whoever fits plates to a body can fit rings, if somebody draws the wire.
            Artifact::BronzeArmor | Artifact::Mail => Tech::BronzeArmor,
            Artifact::CopperTools | Artifact::BronzeTools | Artifact::IronTools | Artifact::SteelTools => tools::tier(self).expect("a tool").tech,
        }
    }

    /// Food bonus from using this artifact, if its maker knows the craft.
    fn forage(self) -> f32 {
        match self {
            Artifact::SpearThrower => 1.06,
            Artifact::Bow => 1.08,
            Artifact::Nets => 1.08,
            Artifact::GrindingStone => 1.06,
            Artifact::Clothing | Artifact::Woollens | Artifact::Shield | Artifact::Armor | Artifact::CopperWeapon | Artifact::BronzeWeapon | Artifact::IronWeapon | Artifact::Chariot | Artifact::SteelWeapon => 1.0,
            Artifact::CopperTools | Artifact::BronzeTools | Artifact::IronTools | Artifact::SteelTools => 1.0,
            // It hunts as well as any (see `in_hand`).
            Artifact::CompositeBow | Artifact::BronzeArmor | Artifact::Mail => 1.0,
        }
    }

    /// Combat bonus from using this artifact, for those who can (see `can_use`).
    fn combat(self, world: &World) -> f32 {
        match self {
            _ if steel::is_bloomery(world, self) => steel::BLOOMERY,
            Artifact::SpearThrower => 1.1,
            Artifact::Bow => 1.15,
            Artifact::Shield => 1.2,
            Artifact::Armor => 1.3,
            Artifact::CopperWeapon => 1.3,
            Artifact::BronzeWeapon => 1.5,
            Artifact::IronWeapon | Artifact::SteelWeapon => 1.75,
            Artifact::CompositeBow => arms::BOW,
            Artifact::BronzeArmor => arms::PLATE,
            Artifact::Mail => arms::MAIL,
            _ => 1.0,
        }
    }

    /// Monthly chance a unit wears out: tools last about six years,
    /// garments about three, shields and armor about ten, bronze and iron
    /// weapons about fifteen, soft copper about eight, and steel about twenty.
    fn wear(self) -> f64 {
        match self {
            Artifact::Clothing | Artifact::Woollens => 1.0 / 36.0,
            Artifact::Shield | Artifact::Armor | Artifact::Chariot => 1.0 / 120.0,
            Artifact::BronzeWeapon | Artifact::IronWeapon => 1.0 / 180.0,
            Artifact::CopperWeapon => 1.0 / 96.0,
            Artifact::SteelWeapon | Artifact::BronzeArmor => 1.0 / 240.0,
            Artifact::CompositeBow => 1.0 / 120.0,
            Artifact::Mail => 1.0 / 150.0,
            a if a.is_tool() => tools::tier(a).map_or(0.0, |t| 1.0 / t.lasts),
            _ => 1.0 / 72.0,
        }
    }

    /// The same in a given world: iron rusts where it has to be won from the ground.
    pub(crate) fn wear_in(self, world: &World) -> f64 {
        match self {
            _ if steel::is_bloomery(world, self) => steel::BLOOMERY_RUSTS,
            Artifact::IronWeapon if mining::on(world) => RUSTS,
            _ => self.wear(),
        }
    }

    /// Heavy war gear takes multiple months of free time and surplus food
    /// to build, and metal tools go the same way; ordinary tools are built in a
    /// single crafting month.
    pub fn is_heavy(self) -> bool {
        matches!(self, Artifact::Shield | Artifact::Armor | Artifact::Chariot | Artifact::CompositeBow | Artifact::BronzeArmor | Artifact::Mail) || self.is_metal() || self.is_tool()
    }

    /// Weapons that only a smith can forge, and anyone can wield.
    pub fn is_metal(self) -> bool {
        matches!(self, Artifact::CopperWeapon | Artifact::BronzeWeapon | Artifact::IronWeapon | Artifact::SteelWeapon)
    }

    /// A set of metal tools (see `tools`), which are not weapons.
    pub fn is_tool(self) -> bool {
        tools::rank(self).is_some()
    }

    /// Whether it takes someone who has mastered a craft of the few, and so is only
    /// worth asking for where there is one.
    pub fn takes_master(self) -> bool {
        matches!(self, Artifact::Chariot | Artifact::CompositeBow | Artifact::BronzeArmor | Artifact::Mail) || self.is_metal() || self.is_tool()
    }

    /// Whether metal goes into it where metal takes ore (see `mining`).
    pub fn takes_ore(self) -> bool {
        self.takes_master() && self != Artifact::CompositeBow
    }

    /// Months of full-time free work required to build a heavy artifact.
    pub fn work_cost(self, world: &World) -> f32 {
        match self {
            _ if steel::is_bloomery(world, self) => steel::BLOOMERY_WORK,
            Artifact::Shield => 1.5,
            Artifact::Armor => 2.5,
            Artifact::CopperWeapon => 2.5,
            Artifact::BronzeWeapon => 4.0,
            Artifact::IronWeapon => 5.0,
            Artifact::Chariot => 6.0,
            Artifact::SteelWeapon => 3.0,
            Artifact::CompositeBow => 4.0,
            Artifact::BronzeArmor => 8.0,
            Artifact::Mail => 5.0,
            _ => tools::tier(self).map_or(0.0, |t| t.work),
        }
    }

    /// Total food (materials and sustenance) consumed while building a heavy artifact.
    pub fn food_cost(self, world: &World) -> f32 {
        match self {
            _ if steel::is_bloomery(world, self) => steel::BLOOMERY_FOOD,
            Artifact::Shield => 0.5,
            Artifact::Armor => 0.9,
            Artifact::CopperWeapon => 0.9,
            Artifact::BronzeWeapon => 1.5,
            Artifact::IronWeapon => 1.9,
            Artifact::Chariot => 2.0,
            Artifact::SteelWeapon => 1.2,
            Artifact::CompositeBow => 1.2,
            Artifact::BronzeArmor => 2.6,
            Artifact::Mail => 1.6,
            _ => tools::tier(self).map_or(0.0, |t| t.food),
        }
    }
}

/// Whether a sim holds at least one of an artifact.
pub fn has(goods: &[u8; Artifact::COUNT], artifact: Artifact) -> bool {
    goods[artifact as usize] > 0
}

/// Whether someone could use an artifact they don't have. Woollens do for a
/// garment of hides, but are made only where there is wool (see `woollens`), and
/// a better metal does for a worse one.
pub fn lacks(world: &World, goods: &[u8; Artifact::COUNT], artifact: Artifact) -> bool {
    match artifact {
        Artifact::Woollens => false,
        Artifact::Clothing => !has(goods, Artifact::Clothing) && !has(goods, Artifact::Woollens),
        a => !has(goods, a) && !better(world, a).iter().any(|&b| has(goods, b)),
    }
}

/// Weapons, or tools, that make another one useless to whoever holds them: those of
/// every metal above it (see `steel::ladder` and `tools::TIERS`).
fn better(world: &World, artifact: Artifact) -> &'static [Artifact] {
    match artifact {
        Artifact::Bow => return &[Artifact::CompositeBow],
        Artifact::Armor => return &[Artifact::Mail, Artifact::BronzeArmor],
        Artifact::Mail => return &[Artifact::BronzeArmor],
        _ => {}
    }
    let ladder = steel::ladder(world);
    ladder.iter().position(|&a| a == artifact).map_or_else(|| tools::better(artifact), |place| &ladder[place + 1..])
}

/// The things that leave whoever has them with no use for one of these, itself among them, by bit.
pub(crate) fn instead(world: &World, artifact: Artifact) -> u32 {
    let does = match artifact {
        Artifact::Clothing => &[Artifact::Woollens],
        a => better(world, a),
    };
    does.iter().fold(1 << artifact as usize, |all, &b| all | 1 << b as usize)
}

/// Whether someone has no use for one of these because of something better: a
/// weapon or tools of a worse metal, if they hold one of a better or it is `to_be_had`.
pub fn superseded(world: &World, goods: &[u8; Artifact::COUNT], artifact: Artifact, to_be_had: impl Fn(Artifact) -> bool) -> bool {
    better(world, artifact).iter().any(|&b| has(goods, b) || to_be_had(b))
}

/// Whether someone who knows `k` could put a thing to use. A blade or a pick cuts for
/// whoever holds it, however little they know of smelting. Everything else
/// takes knowing the craft, but for a chariot, which takes knowing horses.
pub fn can_use(k: Knowledge, artifact: Artifact) -> bool {
    let takes = match artifact {
        Artifact::Chariot => Tech::Horsemanship,
        Artifact::CompositeBow => Tech::Bow,
        a => a.tech(),
    };
    artifact.is_metal() || artifact.is_tool() || matches!(artifact, Artifact::BronzeArmor | Artifact::Mail) || knows(k, takes)
}

/// Whether someone has a tool to find food with, or something that does as well.
fn in_hand(goods: &[u8; Artifact::COUNT], artifact: Artifact) -> bool {
    has(goods, artifact) || artifact == Artifact::Bow && has(goods, Artifact::CompositeBow)
}

/// What clothes leave of the food a body burns.
pub fn warmth(goods: &[u8; Artifact::COUNT]) -> f32 {
    if has(goods, Artifact::Woollens) {
        WOOLLENS_NEED
    } else if has(goods, Artifact::Clothing) {
        CLOTHING_NEED
    } else {
        1.0
    }
}

/// The set of techniques a sim knows, one bit per `Tech`.
pub type Knowledge = u64;

impl Tech {
    pub const COUNT: usize = 53;
    pub const ALL: [Tech; Tech::COUNT] = [
        Tech::Cordage,
        Tech::SpearThrower,
        Tech::Bow,
        Tech::Nets,
        Tech::GrindingStone,
        Tech::Smoking,
        Tech::Herbalism,
        Tech::Clothing,
        Tech::Cultivation,
        Tech::Granary,
        Tech::Shield,
        Tech::Armor,
        Tech::BronzeWeapon,
        Tech::Fortification,
        Tech::Fire,
        Tech::Husbandry,
        Tech::Writing,
        Tech::Sanitation,
        Tech::Pottery,
        Tech::Irrigation,
        Tech::Plow,
        Tech::Masonry,
        Tech::Wheel,
        Tech::Calendar,
        Tech::Physic,
        Tech::Ironworking,
        Tech::Boats,
        Tech::WaterMill,
        Tech::Coinage,
        Tech::Copperworking,
        Tech::Saltmaking,
        Tech::Horsemanship,
        Tech::Chariotry,
        Tech::Steelworking,
        Tech::Brewing,
        Tech::Dairying,
        Tech::CropRotation,
        Tech::HeavyPlow,
        Tech::Weaving,
        Tech::Dyeing,
        Tech::Sailing,
        Tech::Shipbuilding,
        Tech::Kilns,
        Tech::Weights,
        Tech::WrittenLaw,
        Tech::Alphabet,
        Tech::Bureaucracy,
        Tech::PavedRoads,
        Tech::Aqueducts,
        Tech::CompositeBow,
        Tech::BronzeArmor,
        Tech::Cavalry,
        Tech::Siegecraft,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Tech::Cordage => "cordage",
            Tech::SpearThrower => "spear-thrower",
            Tech::Bow => "bow",
            Tech::Nets => "nets",
            Tech::GrindingStone => "grinding stone",
            Tech::Smoking => "smoking and drying",
            Tech::Herbalism => "herbal medicine",
            Tech::Clothing => "sewn clothing",
            Tech::Cultivation => "cultivation",
            Tech::Granary => "granaries",
            Tech::Shield => "shield",
            Tech::Armor => "armor",
            Tech::BronzeWeapon => "bronze weapon",
            Tech::Fortification => "fortifications",
            Tech::Fire => "controlled fire",
            Tech::Husbandry => "animal husbandry",
            Tech::Writing => "writing",
            Tech::Sanitation => "sanitation",
            Tech::Pottery => "pottery",
            Tech::Irrigation => "irrigation",
            Tech::Plow => "plow",
            Tech::Masonry => "masonry",
            Tech::Wheel => "wheel",
            Tech::Calendar => "calendar",
            Tech::Physic => "physic",
            Tech::Ironworking => "ironworking",
            Tech::Boats => "boats",
            Tech::WaterMill => "water mill",
            Tech::Coinage => "coinage",
            Tech::Copperworking => "copperworking",
            Tech::Saltmaking => "saltmaking",
            Tech::Horsemanship => "horsemanship",
            Tech::Chariotry => "chariotry",
            Tech::Steelworking => "steelworking",
            Tech::Brewing => "brewing",
            Tech::Dairying => "dairying",
            Tech::CropRotation => "crop rotation",
            Tech::HeavyPlow => "heavy plow",
            Tech::Weaving => "weaving",
            Tech::Dyeing => "dyeing",
            Tech::Sailing => "sailing",
            Tech::Shipbuilding => "shipbuilding",
            Tech::Kilns => "kilns",
            Tech::Weights => "weights and measures",
            Tech::WrittenLaw => "written law",
            Tech::Alphabet => "the alphabet",
            Tech::Bureaucracy => "bureaucracy",
            Tech::PavedRoads => "paved roads",
            Tech::Aqueducts => "aqueducts",
            Tech::CompositeBow => "composite bow",
            Tech::BronzeArmor => "bronze armor",
            Tech::Cavalry => "cavalry",
            Tech::Siegecraft => "siegecraft",
        }
    }

    /// Techniques that must be known before this one can be invented or learned.
    pub fn requires(self) -> &'static [Tech] {
        match self {
            Tech::Bow => &[Tech::SpearThrower, Tech::Cordage],
            Tech::Nets | Tech::Clothing | Tech::Shield => &[Tech::Cordage],
            Tech::Cultivation => &[Tech::GrindingStone],
            Tech::Granary => &[Tech::Cultivation],
            Tech::Armor => &[Tech::Clothing],
            Tech::BronzeWeapon => &[Tech::GrindingStone, Tech::Smoking],
            Tech::Fortification => &[Tech::GrindingStone],
            Tech::Husbandry => &[Tech::SpearThrower, Tech::Cordage],
            // The first thing anyone writes down is what is in store.
            Tech::Writing => &[Tech::Granary],
            // Lined pits that keep the damp out of grain are half a drain.
            Tech::Sanitation => &[Tech::Granary],
            Tech::Pottery => &[Tech::GrindingStone, Tech::Fire],
            Tech::Irrigation => &[Tech::Cultivation, Tech::Granary],
            Tech::Plow => &[Tech::Cultivation, Tech::Husbandry],
            Tech::Masonry => &[Tech::Fortification, Tech::Granary],
            Tech::Wheel => &[Tech::Cordage, Tech::GrindingStone],
            Tech::Calendar => &[Tech::Writing, Tech::Granary],
            Tech::Physic => &[Tech::Herbalism, Tech::Writing],
            Tech::Ironworking => &[Tech::BronzeWeapon, Tech::Fire],
            Tech::WaterMill => &[Tech::Wheel, Tech::GrindingStone],
            Tech::Copperworking => &[Tech::GrindingStone, Tech::Fire],
            Tech::Saltmaking => &[Tech::Fire],
            Tech::Horsemanship => &[Tech::Husbandry],
            Tech::Chariotry => &[Tech::Horsemanship, Tech::Wheel],
            Tech::Steelworking => &[Tech::Ironworking],
            Tech::Brewing => &[Tech::Cultivation, Tech::Pottery],
            Tech::Dairying => &[Tech::Husbandry],
            Tech::CropRotation => &[Tech::Cultivation],
            Tech::HeavyPlow => &[Tech::Plow, Tech::Ironworking],
            Tech::Weaving => &[Tech::Cordage, Tech::Clothing],
            Tech::Dyeing => &[Tech::Weaving, Tech::Pottery],
            Tech::Sailing => &[Tech::Boats, Tech::Weaving],
            Tech::Shipbuilding => &[Tech::Sailing, Tech::Wheel],
            Tech::Kilns => &[Tech::Pottery, Tech::Fire],
            Tech::Weights => &[Tech::Granary],
            Tech::WrittenLaw | Tech::Alphabet => &[Tech::Writing],
            Tech::Bureaucracy => &[Tech::WrittenLaw, Tech::Weights],
            Tech::PavedRoads => &[Tech::Masonry],
            Tech::Aqueducts => &[Tech::Masonry, Tech::Sanitation],
            Tech::CompositeBow => &[Tech::Bow, Tech::Husbandry],
            Tech::BronzeArmor => &[Tech::Armor, Tech::BronzeWeapon],
            // Somebody else may be the smith (see `arms::use_for`).
            Tech::Cavalry => &[Tech::Horsemanship],
            Tech::Siegecraft => &[Tech::Masonry, Tech::Wheel],
            _ => &[],
        }
    }

    /// How easily someone who has all it builds on works it out, next to
    /// the bow. Roughly in the order people really came to them: string,
    /// smoke and fire are close at hand, sowing and taming take years to show
    /// they pay, and bronze takes the right ores, the
    /// right mix and more heat than any hearth gives.
    pub fn ease(self) -> f64 {
        match self {
            Tech::Cordage => 5.0,
            Tech::Smoking | Tech::Fire => 4.0,
            Tech::Herbalism | Tech::GrindingStone | Tech::Clothing => 3.0,
            Tech::SpearThrower | Tech::Granary => 2.0,
            Tech::Nets | Tech::Shield | Tech::Boats => 1.5,
            Tech::Saltmaking => 1.5,
            Tech::Horsemanship => 1.0,
            Tech::Chariotry => 0.8,
            Tech::Pottery | Tech::Brewing | Tech::Dairying | Tech::Weaving => 1.2,
            Tech::Bow | Tech::Fortification | Tech::Coinage | Tech::Copperworking => 1.0,
            Tech::Sanitation | Tech::Irrigation | Tech::Wheel | Tech::Masonry | Tech::Sailing | Tech::Kilns | Tech::Weights => 0.8,
            Tech::Writing => 0.7,
            Tech::Plow | Tech::Calendar | Tech::Physic | Tech::WaterMill | Tech::CropRotation | Tech::Dyeing | Tech::Shipbuilding | Tech::WrittenLaw => 0.6,
            Tech::Cultivation | Tech::Husbandry | Tech::Armor | Tech::CompositeBow => 0.5,
            Tech::Ironworking | Tech::HeavyPlow | Tech::Alphabet | Tech::Bureaucracy | Tech::PavedRoads | Tech::Aqueducts | Tech::BronzeArmor | Tech::Cavalry | Tech::Siegecraft => 0.4,
            Tech::Steelworking => 0.3,
            Tech::BronzeWeapon => 0.15,
        }
    }

    /// Whether this technique is labor-intensive war gear gated by `--no-war-prep`.
    pub fn is_war_tech(self) -> bool {
        matches!(self, Tech::Shield | Tech::Armor | Tech::BronzeWeapon | Tech::Fortification)
    }

    /// Whether this is one of the later techniques switched off by
    /// `--no-advanced-tech`, which have rolls of their own. (Chariotry and
    /// steelworking go with them, but are worked out elsewhere.)
    pub fn is_advanced(self) -> bool {
        matches!(
            self,
            Tech::Pottery | Tech::Irrigation | Tech::Plow | Tech::Masonry | Tech::Wheel | Tech::Calendar | Tech::Physic | Tech::Ironworking | Tech::WaterMill
        )
    }

    /// Whether this can be worked out in such a world only if it has terrain: there
    /// is no water on a map of plain squares.
    pub fn needs_water(self) -> bool {
        matches!(self, Tech::Boats | Tech::WaterMill | Tech::Sailing | Tech::Shipbuilding)
    }

    /// Whether this is a craft of the few, which takes years at a master's side:
    /// letters and what is built on them, metal, and building in stone.
    pub fn is_learned(self) -> bool {
        matches!(self, Tech::Writing | Tech::Calendar | Tech::Physic | Tech::BronzeWeapon | Tech::Ironworking | Tech::Masonry | Tech::Copperworking | Tech::Chariotry | Tech::Steelworking | Tech::HeavyPlow)
            || self.is_civic() && !matches!(self, Tech::Kilns | Tech::Weights)
            || self.is_arms()
    }

    /// Whether it is one of the later ways to fight (see `arms`).
    pub fn is_arms(self) -> bool {
        arms::TECHS.contains(&self)
    }

    /// Whether it is one of those that towns and states are built with (see `civic`).
    pub fn is_civic(self) -> bool {
        civic::TECHS.contains(&self)
    }

    /// Whether this belongs to horses and is left out when `--no-horses` is set.
    pub fn needs_horses(self) -> bool {
        matches!(self, Tech::Horsemanship | Tech::Chariotry | Tech::Cavalry)
    }

    /// The age it belongs to (see `eras`): never an earlier one than anything it builds on.
    pub fn era(self) -> Era {
        match self {
            Tech::Cordage | Tech::SpearThrower | Tech::Bow | Tech::Nets | Tech::Fire | Tech::Smoking | Tech::Herbalism | Tech::Clothing | Tech::GrindingStone | Tech::Boats => Era::Stone,
            Tech::Cultivation | Tech::Granary | Tech::Husbandry | Tech::Pottery | Tech::Fortification | Tech::Shield | Tech::Armor | Tech::Saltmaking | Tech::Brewing | Tech::Dairying | Tech::Weaving => Era::Neolithic,
            Tech::Copperworking | Tech::Wheel | Tech::Plow | Tech::Irrigation | Tech::Masonry | Tech::Sanitation | Tech::Horsemanship | Tech::Writing | Tech::Sailing | Tech::Kilns | Tech::Weights => Era::Copper,
            Tech::BronzeWeapon | Tech::Calendar | Tech::Physic | Tech::Chariotry | Tech::CropRotation | Tech::Dyeing | Tech::Shipbuilding | Tech::WrittenLaw | Tech::CompositeBow | Tech::BronzeArmor => Era::Bronze,
            Tech::Ironworking | Tech::WaterMill | Tech::Steelworking | Tech::HeavyPlow | Tech::Alphabet | Tech::Bureaucracy | Tech::PavedRoads | Tech::Aqueducts | Tech::Cavalry | Tech::Siegecraft | Tech::Coinage => Era::Iron,
        }
    }

    fn bit(self) -> Knowledge {
        1 << self as u32
    }
}

/// One of something for each technique. (There are too many for an array to be
/// `Default` by itself.)
#[derive(Clone, Debug, PartialEq)]
pub struct PerTech<T>([T; Tech::COUNT]);

impl<T: Default> Default for PerTech<T> {
    fn default() -> Self {
        PerTech(std::array::from_fn(|_| T::default()))
    }
}

impl<T> std::ops::Deref for PerTech<T> {
    type Target = [T; Tech::COUNT];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T> std::ops::DerefMut for PerTech<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

/// Knowledge of just these techniques.
pub fn with(techs: &[Tech]) -> Knowledge {
    techs.iter().fold(0, |k, t| k | t.bit())
}

pub fn knows(k: Knowledge, t: Tech) -> bool {
    k & t.bit() != 0
}

/// Not known yet, but everything it builds on is (smiths who know iron may also
/// work out bronze armor and mail without bronze blades).
pub fn can_learn(k: Knowledge, t: Tech) -> bool {
    if knows(k, t) {
        return false;
    }
    match t {
        Tech::BronzeArmor => knows(k, Tech::Armor) && (knows(k, Tech::BronzeWeapon) || knows(k, Tech::Ironworking)),
        _ => t.requires().iter().all(|&r| knows(k, r)),
    }
}

/// Whether someone has mastered an advanced technique, where there are any.
pub fn masters(world: &World, s: &Sim, t: Tech) -> bool {
    world.cfg.advanced_tech && s.alive && knows(s.knows, t)
}

/// Whether any grown-up among some people has mastered an advanced technique.
pub fn any_masters(world: &World, people: &[SimId], t: Tech) -> bool {
    world.cfg.advanced_tech && people.iter().map(|&id| world.sim(id)).any(|s| s.is_adult() && masters(world, s, t))
}

/// Whether a household in the active tribe can go by what a master of a craft
/// knows: one of its own `adults` or, where the learned serve everyone, anyone's
/// in the tribe.
pub fn guided(world: &World, adults: &[SimId], t: Tech) -> bool {
    any_masters(world, adults, t) || world.cfg.castes && tribe_masters(world, t)
}

/// The same as `any_masters` for the whole of the active tribe.
pub fn tribe_masters(world: &World, t: Tech) -> bool {
    world.cfg.advanced_tech && knows(world.lore(), t)
}

/// The same between tribes' months as well, for the tribe someone lives in.
fn masters_around(world: &World, id: SimId, t: Tech) -> bool {
    if !world.between_months() {
        return tribe_masters(world, t);
    }
    let knows_it = |&m: &SimId| Some(world.sim(m)).is_some_and(|s| s.alive && s.is_adult() && knows(s.knows, t));
    world.cfg.advanced_tech && world.tribe_around(id).members.iter().any(knows_it)
}

/// How fast someone gets on with walls, monuments and drains, next to one who is
/// no mason and has none in their tribe to direct the work: with the tools they
/// have at hand.
pub fn mason_pace(world: &World, id: SimId) -> f32 {
    let directed = || world.cfg.castes && masters_around(world, id, Tech::Masonry);
    let skilled = if masters(world, world.sim(id), Tech::Masonry) || directed() { MASON_PACE } else { 1.0 };
    skilled * tools::at_hand(world, id).builds
}

/// Share of the usual decay of walls, monuments and drains among some people:
/// less with a mason to see to them.
pub fn mason_decay(world: &World, people: &[SimId]) -> f32 {
    if any_masters(world, people, Tech::Masonry) { MASON_DECAY } else { 1.0 }
}

/// How fast someone makes things, next to one without metal tools. Where nobody
/// makes any (see `tools`), knowing iron is as good.
pub fn iron_tools(world: &World, id: SimId) -> f32 {
    if tools::on(world) {
        return tools::at_hand(world, id).crafts;
    }
    if masters(world, world.sim(id), Tech::Ironworking) { IRON_TOOLS } else { 1.0 }
}

/// Foraging bonus from cordage knowledge and tools the sim knows how to use.
pub fn forage_bonus(k: Knowledge, goods: &[u8; Artifact::COUNT]) -> f32 {
    let cordage = if knows(k, Tech::Cordage) { 1.03 } else { 1.0 };
    cordage
        * Artifact::ALL
            .iter()
            .filter(|&&a| knows(k, a.tech()) && in_hand(goods, a))
            .map(|&a| a.forage())
            .product::<f32>()
}

/// What tools and cordage add to work at one wild source (see `wild`). Each
/// tool serves one source, and helps there twice as much as it helps foraging
/// overall where the sources aren't told apart.
pub fn source_bonus(k: Knowledge, goods: &[u8; Artifact::COUNT], source: usize) -> f32 {
    let snares = if source == wild::SMALL && knows(k, Tech::Cordage) { 1.06 } else { 1.0 };
    let tools: &[Artifact] = match source {
        wild::BIG => &[Artifact::SpearThrower, Artifact::Bow],
        wild::SMALL => &[Artifact::Nets],
        _ => &[Artifact::GrindingStone],
    };
    let held = tools.iter().filter(|&&a| knows(k, a.tech()) && in_hand(goods, a));
    held.fold(snares, |b, a| b * (1.0 + 2.0 * (a.forage() - 1.0)))
}

/// Combat bonus from the war gear and hunting weapons someone can use.
/// Nobody fights with weapons of two metals at once.
pub fn combat_bonus(world: &World, k: Knowledge, goods: &[u8; Artifact::COUNT]) -> f32 {
    // The rest are no use in a fight.
    const ARMS: [Artifact; 11] = [
        Artifact::SpearThrower,
        Artifact::Bow,
        Artifact::Shield,
        Artifact::Armor,
        Artifact::CopperWeapon,
        Artifact::BronzeWeapon,
        Artifact::IronWeapon,
        Artifact::SteelWeapon,
        Artifact::CompositeBow,
        Artifact::BronzeArmor,
        Artifact::Mail,
    ];
    ARMS.iter()
        .filter(|&&a| has(goods, a) && can_use(k, a) && !superseded(world, goods, a, |_| false))
        .map(|&a| a.combat(world))
        .product()
}

/// Monthly chance that an iron weapon wears out where iron takes ore.
const RUSTS: f64 = 1.0 / 140.0;
/// Share of a month's foraging given up to tinker or craft.
pub const TINKER_TIME: f32 = 0.25;
/// Food spent on materials and failed attempts, taken from reserves.
const TINKER_FOOD: f32 = 0.15;
/// Food spent on materials when a craft succeeds, also taken from reserves.
const BUILD_FOOD: f32 = 0.15;
/// Craft succeeds much more surely than tinkering invents something.
const BUILD_RATE: f64 = 0.3;
/// Food a commissioner pays from their store for a finished good.
const COMMISSION_PRICE: f32 = 0.5;
/// Monthly chance a would-be commissioner finds the money to hire a craftsman.
const COMMISSION_RATE: f64 = 0.15;
/// Food wage a craftsman earns for spending the month on a commission.
const BUILDER_WAGE: f32 = 0.3;
/// Only sims with at least this much in reserve (negative food debt) tinker.
pub(crate) const TINKER_RESERVE: f32 = -0.3;
/// Monthly chance to tinker at inventiveness 100; scales with its square.
const TINKER_RATE: f64 = 0.5;
/// Chance that a month of tinkering at inventiveness 50 works out something
/// as hard as the bow (see `Tech::ease`): about one in two hundred and thirty
/// who tinkered all their life do. Scales with the square of inventiveness.
/// Four farming tribes come upon some two new things in 150 years.
const INVENT_CHANCE: f64 = 9e-6;
/// Prestige for an invention, and for teaching anyone outside the family.
const INVENT_PRESTIGE: f32 = 5.0;
const TEACH_PRESTIGE: f32 = 1.0;
/// Monthly chance a knower gets an occasion to teach someone in the tribe.
const SHARE_RATE: f64 = 0.1;
/// Monthly chance a child picks something up from a parent, at full parental
/// investment: some seven techniques by the time they are grown, if there are
/// so many to learn. Much less, and what everyone knows is lost in a few generations.
const CHILD_LEARN: f64 = 0.15;
/// Masters a people keeps of any learned craft, however little work there is for
/// them: one and someone to follow them, so that it outlives a single death.
pub(crate) const CASTE_LEAST: usize = 2;
/// Titled plots, and markets, that give one more person of letters enough to do,
/// and the share of the grown-ups beyond which nobody more learns to write.
const PLOTS_A_CLERK: usize = 50;
const MARKETS_A_CLERK: usize = 2;
const LETTERED_SHARE: f32 = 0.06;
/// Grown-ups who keep one more physician busy.
const PATIENTS: usize = 80;
/// Monthly chance that a master gives an apprentice a real lesson: while there
/// are too few masters, when there is only one, and when there are enough but
/// this one is getting on (from this age) and wants someone to follow them.
const APPRENTICE_RATE: f64 = 0.18;
const LONE_MASTER_RATE: f64 = 0.3;
const SUCCESSOR_RATE: f64 = 0.08;
const ELDERLY: u32 = 40 * 12;
/// Youngest age at which anyone is taken on.
const APPRENTICE_AGE: u32 = 12 * 12;
/// How clever someone from outside a tribe's elite must be for a foreign master
/// to teach them a learned craft.
const PROMISING: f32 = 60.0;
/// Monthly chance per pair of neighbouring tribes of an occasion to teach across the border.
const ABROAD_RATE: f64 = 0.1;
/// Relation gained when someone teaches a neighbouring tribe.
const TEACH_WARMTH: f32 = 0.02;
/// Herbal medicine in the household: childbirth and old-age risks are scaled by these.
pub const HERBAL_CHILDBIRTH: f64 = 0.6;
pub const HERBAL_AGEING: f64 = 0.8;
/// Smoked and dried food spoils at this fraction of the usual rate.
pub const SMOKED_SPOILAGE: f32 = 0.5;
/// Sewn clothing cuts the food a body burns.
pub const CLOTHING_NEED: f32 = 0.93;
pub const WOOLLENS_NEED: f32 = 0.89;
/// Share of the usual losses that sealed pots prevent, in stores where everyone
/// makes them and in the granary of a household that does.
pub const POTTERY_SAVES: f32 = 0.3;
/// How much faster a mason builds, and what is left of the usual decay where
/// there is one.
const MASON_PACE: f32 = 1.5;
pub const MASON_DECAY: f32 = 0.5;
/// What carts leave of the usual losses on the way.
pub const CART_LOSS: f32 = 0.5;
/// How much faster people make things with iron tools.
const IRON_TOOLS: f32 = 1.25;

/// How much likelier boats are to be worked out on a coast than on a river. Away
/// from both nobody ever does.
const COASTAL: f64 = 3.0;
/// How much likelier those who live by a river are to work out a water mill.
const BY_THE_RIVER: f64 = 1.5;
/// How much likelier people are to work out coins where someone can write, and
/// where someone works metal.
const COINS_WITH_LETTERS: f64 = 2.5;
const COINS_WITH_METAL: f64 = 1.5;
/// Fewest grown-ups who know boats, and share of them all, for a tribe to cross
/// the sea.
const CREW: usize = 2;
const SAILORS: f32 = 0.15;
/// Share of the grown-ups in warm clothes with which a tribe takes to the mountains.
const DRESSED: f32 = 0.4;
/// And of those with fields to their name from which it looks for land to farm.
const TILLING: f32 = 0.2;
/// Share of someone's food from their animals from which they count as living by them.
const HERDING: f32 = 0.2;

/// Who taught whom, for the stats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bond {
    Kin,
    Network,
    Tribe,
    Abroad,
}

/// A knower missing a light tool makes one; once equipped, a parent who knows
/// clothing dresses their first child in the tribe who has no garment. Heavy war
/// gear is built over multiple months of free time (see `rest::spend_free_time`).
fn project(world: &World, id: SimId) -> Option<(SimId, Artifact)> {
    let s = world.sim(id);
    let own = Artifact::ALL.into_iter().find(|&a| !a.is_heavy() && knows(s.knows, a.tech()) && lacks(world, &s.goods, a));
    if let Some(a) = own {
        return Some((id, a));
    }
    if !knows(s.knows, Tech::Clothing) {
        return None;
    }
    unclothed(world, s).map(|child| (child, Artifact::Clothing))
}

/// The first of someone's children in the tribe who has no garment.
fn unclothed(world: &World, s: &Sim) -> Option<SimId> {
    let bare = |child: SimId| {
        let c = world.sim(child);
        c.alive && c.is_born() && !c.is_adult() && lacks(world, &c.goods, Artifact::Clothing)
    };
    // Few have any, so look at the children before going through the tribe.
    if !s.children.iter().any(|&c| bare(c)) {
        return None;
    }
    world.tribe.members.iter().copied().find(|&child| s.children.contains(&child) && bare(child))
}

/// Who in someone's household keeps wool enough for a garment.
fn wool_keeper(world: &World, id: SimId) -> Option<SimId> {
    std::iter::once(id).chain(marriage::mates(world.sim(id))).find(|&k| world.sim(k).alive && world.sim(k).wool >= 1.0)
}

/// Someone who can weave and has wool dresses their household in woollens: first
/// themself, then spouses, then children.
fn woollens(world: &World, id: SimId) -> Option<(SimId, Artifact)> {
    let s = world.sim(id);
    if !knows(s.knows, cloth::craft(world, Artifact::Woollens)) || wool_keeper(world, id).is_none() {
        return None;
    }
    let family = std::iter::once(id).chain(marriage::mates(s)).chain(s.children.iter().copied().filter(|&c| !world.sim(c).is_adult()));
    family
        .filter(|&f| world.sim(f).alive && world.sim(f).is_born() && world.tribe.members.contains(&f))
        .find(|&f| !has(&world.sim(f).goods, Artifact::Woollens))
        .map(|f| (f, Artifact::Woollens))
}

/// Take the wool for a garment from the maker's household. Returns whose it was.
fn use_wool(world: &mut World, maker: SimId) -> Option<SimId> {
    let keeper = wool_keeper(world, maker)?;
    world.sim_mut(keeper).wool -= 1.0;
    world.stats.woollens += 1;
    Some(keeper)
}

pub(crate) fn can_make(world: &World, id: SimId, a: Artifact) -> bool {
    !a.is_heavy() && knows(world.sim(id).knows, cloth::craft(world, a)) && (a != Artifact::Woollens || wool_keeper(world, id).is_some())
}

pub(crate) fn making(world: &World, id: SimId) -> f64 {
    let chance = craft_chance(world) * skills::effect(world.sim(id), skills::CRAFTING) as f64 * iron_tools(world, id) as f64 * guilds::pace(world, id) as f64;
    chance.min(1.0)
}

/// A successful craft, after the roll: pay materials, give up foraging time,
/// and hand the finished thing to its maker or their child.
pub(crate) fn build(world: &mut World, maker: SimId, recipient: SimId, artifact: Artifact) {
    let wool = artifact == Artifact::Woollens && use_wool(world, maker).is_some();
    let s = world.sim_mut(maker);
    if !wool {
        // Good hands waste less.
        s.starvation += BUILD_FOOD / skills::effect(s, skills::CRAFTING);
    }
    s.made = s.made.saturating_add(1);
    s.tinkering = true;
    world.sim_mut(recipient).goods[artifact as usize] += 1;
    world.stats.goods_built += 1;
}

/// What a commissioner wants most: a garment for an unclothed child if they
/// cannot sew, then a missing tool of their own, then one for a client who
/// knows how to use it.
fn commission_want(world: &World, payer: SimId, followers: &Clients) -> Option<(SimId, Artifact)> {
    let s = world.sim(payer);
    if !knows(s.knows, Tech::Clothing)
        && let Some(child) = unclothed(world, s)
    {
        return Some((child, Artifact::Clothing));
    }
    if let Some(artifact) = Artifact::ALL.into_iter().find(|&a| !a.is_heavy() && knows(s.knows, a.tech()) && lacks(world, &s.goods, a)) {
        return Some((payer, artifact));
    }
    followers.of(payer).find_map(|client| {
        let c = world.sim(client);
        if !c.alive || !c.is_adult() {
            return None;
        }
        Artifact::ALL
            .into_iter()
            .find(|&a| !a.is_heavy() && knows(c.knows, a.tech()) && lacks(world, &c.goods, a))
            .map(|a| (client, a))
    })
}

/// The best available knower in the commissioner's household and network, and
/// the nearest of equals.
/// Searching never draws, so a failed search cannot change the run's randomness.
/// `offered` is what anyone in the tribe can still make for others this month.
fn commission_builder(world: &World, payer: SimId, recipient: SimId, artifact: Artifact, offered: Knowledge, followers: &Clients) -> Option<SimId> {
    let craft = cloth::craft(world, artifact);
    if !knows(offered, craft) {
        return None;
    }
    let s = world.sim(payer);
    let qualifies = |id: SimId| {
        let c = world.sim(id);
        id != payer
            && id != recipient
            && knows(c.knows, craft)
            && makes_for_others(c)
            && !guilds::on_strike(world, id)
            && world.tribe.members.contains(&id)
            && (artifact != Artifact::Woollens || wool_keeper(world, id).is_some())
    };
    craftsman(world, s, followers, qualifies)
}

/// Whether someone could take on something for someone else this month. Smiths
/// work for those they serve (see `smith_stage`).
fn makes_for_others(s: &Sim) -> bool {
    s.alive && s.is_adult() && !s.tinkering && !specialists::is_smith(s)
}

/// The best at crafts of those someone would turn to for something made, and the nearest of
/// equals: their patron, clients, parents and children, and where skill counts anyone who
/// follows the same patron.
pub(crate) fn craftsman(world: &World, s: &Sim, followers: &Clients, qualifies: impl Fn(SimId) -> bool) -> Option<SimId> {
    let children: Vec<SimId> = s.children.iter().copied().filter(|&id| qualifies(id)).collect();
    let children: Vec<SimId> = match children[..] {
        [] => Vec::new(),
        // The first of them among the members.
        _ => world.tribe.members.iter().copied().filter(|id| children.contains(id)).collect(),
    };
    let fellows = s.patron.filter(|_| world.cfg.skills).into_iter().flat_map(|p| followers.of(p));
    let near = s.patron.into_iter().chain(followers.of(s.id)).chain([s.mother, s.father].into_iter().flatten());
    let able = near.filter(|&id| qualifies(id)).chain(children).chain(fellows.filter(|&id| qualifies(id)));
    skills::best(world, able, skills::CRAFTING)
}

/// A commission agreed after the roll: the payer spends food, the craftsman
/// gives up the month for a wage, and the good goes to its chosen recipient.
fn commission(world: &mut World, payer: SimId, builder: SimId, recipient: SimId, artifact: Artifact) {
    // The better the work, the more of the price is wages.
    let wage = (BUILDER_WAGE * skills::effect(world.sim(builder), skills::CRAFTING)).min(COMMISSION_PRICE);
    let most = world.sim(payer).store - (COMMISSION_PRICE - wage);
    if !worth::hires(world, payer, builder, wage, most) {
        return;
    }
    world.sim_mut(payer).store -= COMMISSION_PRICE;
    if artifact == Artifact::Woollens
        && let Some(keeper) = use_wool(world, builder)
    {
        // What others spend on materials goes to whoever kept the sheep.
        crate::household::put(world, keeper, COMMISSION_PRICE - wage);
    }
    // What is paid in coin stays in the payer's store, and the guild has its dues.
    let (eaten, coin) = guilds::wage(world, payer, builder, wage, most);
    world.sim_mut(payer).store += coin;
    let craftsman = world.sim_mut(builder);
    craftsman.starvation = (craftsman.starvation - eaten).max(-1.0);
    craftsman.tinkering = true;
    craftsman.made = craftsman.made.saturating_add(1);
    world.sim_mut(recipient).goods[artifact as usize] += 1;
    world.stats.commissions += 1;
    world.stats.commission_wages += wage;
}

/// Paying a craftsman to make something the commissioner cannot or did not
/// make this month. Wants and builders are drawless; only the deal rolls.
fn commission_stage(world: &mut World) {
    let month = world.month;
    let members = world.tribe.members.clone();
    // Nobody learns anything here, and craftsmen only get busier.
    let followers = Clients::of_tribe(world);
    let offered = members.iter().map(|&id| world.sim(id)).filter(|s| makes_for_others(s)).fold(0, |k, s| k | s.knows);
    for payer in members {
        let s = world.sim(payer);
        // Without the price there is no deal, whatever they want.
        if !s.alive || !s.is_adult() || s.is_bound(month) || s.store < COMMISSION_PRICE {
            continue;
        }
        let hire = |(recipient, artifact)| commission_builder(world, payer, recipient, artifact, offered, &followers).map(|b| (b, recipient, artifact));
        let warm = has(&s.goods, Artifact::Woollens);
        let deal = commission_want(world, payer, &followers).and_then(hire).or_else(|| if warm { None } else { hire((payer, Artifact::Woollens)) });
        let Some((builder, recipient, artifact)) = deal else { continue };
        if world.rng.gen_bool(COMMISSION_RATE) {
            commission(world, payer, builder, recipient, artifact);
        }
    }
}

/// Smiths make what those they serve are short of, several things a month. They
/// have their keep already, so whoever orders something pays only for materials.
fn smith_stage(world: &mut World) {
    if !world.cfg.specialists {
        return;
    }
    let material = COMMISSION_PRICE - BUILDER_WAGE;
    let members = world.tribe.members.clone();
    let free = |world: &World, id: SimId| world.sim(id).alive && world.sim(id).is_adult() && !world.sim(id).is_bound(world.month);
    // Who feeds, leads or raised whom stays as it is while they work.
    let mut below: Option<Below> = None;
    for &smith in &members {
        let Some(employer) = world.sim(smith).retainer_of.filter(|_| specialists::is_smith(world.sim(smith)) && free(world, smith) && !guilds::on_strike(world, smith)) else {
            continue;
        };
        let most = urban::smith_jobs(world, world.sim(smith).camp);
        let can = light_work(world.sim(smith).knows);
        if can.is_empty() {
            continue;
        }
        let below = below.get_or_insert_with(|| Below::of(world, &members));
        let others = members.iter().copied().filter(|&p| p != employer && p != smith);
        for payer in std::iter::once(employer).chain(others) {
            if world.sim(smith).jobs >= most {
                break;
            }
            while world.sim(smith).jobs < most
                && world.sim(payer).store >= material
                && free(world, payer)
                && specialists::serves(world, smith, payer)
                && let Some((recipient, artifact)) = smith_want(world, &can, payer, below.under(payer, &members))
            {
                world.sim_mut(payer).store -= material;
                guilds::dues(world, smith, material);
                let s = world.sim_mut(smith);
                s.jobs += 1;
                s.made = s.made.saturating_add(1);
                world.sim_mut(recipient).goods[artifact as usize] += 1;
                world.stats.commissions += 1;
                world.stats.specialists.light_made += 1;
            }
        }
    }
}

/// The light things someone who knows this much can make.
fn light_work(k: Knowledge) -> Vec<Artifact> {
    Artifact::ALL.into_iter().filter(|a| !a.is_heavy() && knows(k, a.tech())).collect()
}

/// Whom in the tribe each person feeds, leads or raised: pairs of the one above
/// and the place of the one below among the members, in that order.
struct Below(Vec<u64>);

impl Below {
    fn of(world: &World, members: &[SimId]) -> Self {
        let mut pairs = Vec::with_capacity(2 * members.len());
        for (i, &id) in members.iter().enumerate() {
            let s = world.sim(id);
            if s.alive && s.is_born() {
                let above = [s.patron, s.retainer_of, s.mother, s.father].into_iter().flatten();
                pairs.extend(above.filter(|&a| a != id).map(|a| (a as u64) << 32 | i as u64));
            }
        }
        pairs.sort_unstable();
        pairs.dedup();
        Below(pairs)
    }

    fn under<'a>(&'a self, above: SimId, members: &'a [SimId]) -> impl Iterator<Item = SimId> + 'a {
        let from = self.0.partition_point(|x| x >> 32 < above as u64);
        self.0[from..].iter().take_while(move |&x| x >> 32 == above as u64).map(|&x| members[x as u32 as usize])
    }
}

/// Something light a smith `can` make for someone, their children, or those they
/// feed or lead: a tool the user knows how to use, or a garment.
fn smith_want(world: &World, can: &[Artifact], payer: SimId, below: impl Iterator<Item = SimId>) -> Option<(SimId, Artifact)> {
    std::iter::once(payer).chain(below).find_map(|id| {
        let s = world.sim(id);
        let uses = |a: Artifact| a == Artifact::Clothing || s.is_adult() && knows(s.knows, a.tech());
        can.iter().copied().find(|&a| uses(a) && lacks(world, &s.goods, a)).map(|a| (id, a))
    })
}

/// A single unit wears out; a fresh build can be unlucky enough to wear at once.
fn wear_one(world: &mut World, holder: SimId, artifact: Artifact) {
    let s = world.sim_mut(holder);
    s.goods[artifact as usize] -= 1;
    world.stats.goods_worn += 1;
    tools::worn(world, artifact);
    mining::scrap(world, holder, artifact);
}

/// How eagerly a tribe tinkers and crafts: half-hearted at innovation 0,
/// one-and-a-half times as eager at 1.
fn zeal(world: &World) -> f32 {
    0.5 + world.tribe.customs[culture::INNOVATION]
}

/// Monthly chance to tinker at inventiveness 100; scales with its square and zeal.
fn tinker_chance(world: &World, inventiveness: f64) -> f64 {
    (TINKER_RATE * inventiveness * inventiveness * zeal(world) as f64).min(1.0)
}

/// The same for someone in particular: people who live among many others tinker more.
fn tinker_chance_of(world: &World, id: SimId, inventiveness: f64) -> f64 {
    (tinker_chance(world, inventiveness) * urban::boost(world, world.sim(id).camp) * imitation::original(world, world.sim(id)) * letters::well_read(world, world.sim(id).camp)).min(1.0)
}

/// Monthly chance to craft when a knower lacks a product, scaled by zeal.
fn craft_chance(world: &World) -> f64 {
    BUILD_RATE * zeal(world) as f64
}

/// How much extra teaching happens per unit of free time a teacher or parent has.
const FREE_TEACH: f64 = 3.0;

/// Monthly chance a knower gets an occasion to teach: a tribe that values
/// innovation talks shop, and adults with free time teach more.
fn share_chance(world: &World) -> f64 {
    SHARE_RATE * zeal(world) as f64
}

/// Chance that a month of tinkering ends in a breakthrough. It goes with the
/// square of `mind`, the mean of inventiveness and intelligence (0 to 1):
/// four times as likely at 100 as at 50.
fn invention_chance(mind: f64, t: Tech) -> f64 {
    (INVENT_CHANCE * t.ease() * (2.0 * mind).powi(2)).min(1.0)
}

/// The same for someone of the active tribe, by the age it lives in and how far it has
/// come (see `eras`).
pub(crate) fn chance_of(world: &World, mind: f64, t: Tech) -> f64 {
    (invention_chance(mind, t) * eras::factor(world, t)).min(1.0)
}

/// How much likelier people of the active tribe who camp somewhere are to work out
/// boats: most on a coast, and not at all away from any water. Those without a camp
/// know the water if there is any on their land.
pub(crate) fn on_the_water(world: &World, camp: usize) -> f64 {
    let wet = |c: usize| world.land.is_coastal(c) || world.land.has_river(c);
    if camp >= world.land.len() {
        world.tribe.cells.iter().any(|&c| wet(c)) as u32 as f64
    } else if world.land.is_coastal(camp) {
        COASTAL
    } else {
        wet(camp) as u32 as f64
    }
}

/// How much likelier someone is to work a technique out for where they camp.
pub(crate) fn suited(world: &World, id: SimId, t: Tech) -> f64 {
    let camp = world.sim(id).camp;
    match t {
        Tech::Boats => on_the_water(world, camp),
        Tech::WaterMill if camp < world.land.len() && world.land.has_river(camp) => BY_THE_RIVER,
        _ => 1.0,
    }
}

/// Whether a tribe has the hands to build boats and sail them across a strait:
/// two or more of its grown-ups, and enough of them all, know how.
pub fn sails(world: &World, tribe: &Tribe) -> bool {
    if !world.cfg.terrain {
        return false;
    }
    let count = || {
        let (mut adults, mut sailors) = (0, 0);
        for s in world.tribe_population(tribe).filter(|s| s.is_adult()) {
            adults += 1;
            sailors += knows(s.knows, Tech::Boats) as usize;
        }
        sailors >= CREW && sailors as f32 >= SAILORS * adults as f32
    };
    if std::ptr::eq(tribe, &*world.tribe) { world.kept.ours(world, |x| &mut x.sails, count) } else { count() }
}

/// The same for the tribe at a place in `World::tribes`.
pub fn has_boats(world: &World, tribe_idx: usize) -> bool {
    world.kept.tribe(world, tribe_idx, |x| &mut x.sails, || sails(world, &world.tribes[tribe_idx]))
}

/// Whether enough of a tribe's grown-ups have warm clothes for the mountains.
pub fn dressed_warmly(world: &World, tribe: &Tribe) -> bool {
    if !world.cfg.terrain {
        return true;
    }
    let (mut adults, mut dressed) = (0, 0);
    for s in world.tribe_population(tribe).filter(|s| s.is_adult()) {
        adults += 1;
        dressed += !lacks(world, &s.goods, Artifact::Clothing) as usize;
    }
    dressed as f32 >= DRESSED * adults as f32
}

/// What a tribe has to go after new ground with.
pub fn outfit(world: &World, tribe: &Tribe) -> Outfit {
    if !world.cfg.terrain {
        return Outfit { boats: false, warm: true, farms: false, grazes: false, comfort: climate::sought(world, tribe) };
    }
    let adults = || world.tribe_population(tribe).filter(|s| s.is_adult());
    let tilling = adults().filter(|s| !s.fields.is_empty()).count();
    // Fields are in the name of whoever heads the household.
    let farms = tilling as f32 >= TILLING * adults().count().max(1) as f32;
    let herding = adults().filter(|s| s.sources[crate::diet::HERDS] >= HERDING).count();
    let grazes = world.cfg.pasture_appeal && herding as f32 >= TILLING * adults().count().max(1) as f32;
    Outfit { boats: sails(world, tribe), warm: dressed_warmly(world, tribe), farms, grazes, comfort: climate::sought(world, tribe) }
}

/// A hungry tinkerer may draw materials from their network head's store.
/// The sponsorship roll happens even if the store turns out to be empty; the
/// store only pays once a tinkering month is actually spent. Where each hearth
/// keeps its own, the head helps out with what their house can spare once the
/// tinkerer's has nothing.
fn sponsorship(world: &mut World, id: SimId) -> Option<SimId> {
    if !world.rng.gen_bool(world.tribe.customs[culture::INNOVATION] as f64) {
        return None;
    }
    let head = crate::household::across_camps(world, id);
    if world.sim(head).store >= TINKER_FOOD {
        return Some(head);
    }
    if !world.cfg.household_stores {
        return None;
    }
    let patron = crate::household::across_camps(world, social::leader_of(world, id));
    let month = || crate::writing::need_among(world, patron, &world.tribe.members);
    (patron != head && world.sim(patron).store >= TINKER_FOOD && world.sim(patron).store - month() >= TINKER_FOOD).then_some(patron)
}

/// Someone works out a technique for themself.
pub(crate) fn invent(world: &mut World, id: SimId, t: Tech) {
    world.learn(id, t.bit());
    world.sim_mut(id).prestige += INVENT_PRESTIGE;
    world.stats.inventions[t as usize] += 1;
    let first_anywhere = world.stats.first_invented[t as usize].is_none();
    let who = world.sim(id).name.clone();
    if first_anywhere {
        world.stats.first_invented[t as usize] = Some((world.month / 12, who.clone(), world.tribe.name.clone()));
    }
    let tribe = world.tribe.id;
    if world.chronicle_invention(tribe, t as usize) {
        let what = match t.name() {
            n @ ("bow" | "spear-thrower" | "grinding stone" | "shield" | "bronze weapon" | "plow" | "wheel" | "calendar" | "water mill") => format!("the {n}"),
            n => n.to_string(),
        };
        let (who, whose) = (crate::world::person(id), crate::world::people(tribe));
        let text = if first_anywhere {
            format!("{who} of the {whose} worked out {what}, which nobody anywhere had known")
        } else {
            format!("{who} worked out {what} for the {whose}")
        };
        world.chronicle(crate::world::ChronicleKind::Discovery, if first_anywhere { 3 } else { 1 }, tribe, text);
    }
}

/// Someone with nothing left to work out but what has a roll of its own may
/// spend the month on that. Draws nothing from the world's main numbers.
fn ponder(world: &mut World, id: SimId, inv: f64, mind: f64, writes: bool) {
    let herds = world.cfg.husbandry && can_learn(world.sim(id).knows, Tech::Husbandry) && eras::open(world, Tech::Husbandry);
    let chance = tinker_chance_of(world, id, inv);
    if !(writes || herds) || !world.writing_rng.gen_bool(chance) {
        return;
    }
    let sim = world.sim_mut(id);
    sim.starvation += TINKER_FOOD;
    sim.tinkering = true;
    world.stats.tinkering += 1;
    if herds && world.herd_rng.gen_bool(chance_of(world, mind, Tech::Husbandry)) {
        invent(world, id, Tech::Husbandry);
    }
    if writes && world.writing_rng.gen_bool(chance_of(world, mind, Tech::Writing)) {
        invent(world, id, Tech::Writing);
    }
}

/// The same for whoever has only sanitation left to work out. If they already
/// spent the month on something else, they still think of this.
fn ponder_drains(world: &mut World, id: SimId, inv: f64, mind: f64) {
    if !world.sim(id).tinkering {
        let chance = tinker_chance_of(world, id, inv);
        if !world.urban_rng.gen_bool(chance) {
            return;
        }
        let sim = world.sim_mut(id);
        sim.starvation += TINKER_FOOD;
        sim.tinkering = true;
        world.stats.tinkering += 1;
    }
    work_out_drains(world, id, mind, 1);
}

/// Someone who tinkers this month may work out sanitation: as likely as any one
/// of the `pool` techniques they might be working on, but drawn apart (see
/// `World::urban_rng`).
fn work_out_drains(world: &mut World, id: SimId, mind: f64, pool: usize) {
    if world.urban_rng.gen_bool(chance_of(world, mind, Tech::Sanitation) / pool as f64) {
        invent(world, id, Tech::Sanitation);
    }
}

/// Someone who tinkers this month may work out one of the advanced techniques
/// they have the grounding for: each is as likely as if it were picked from
/// among them and the `base_options` other techniques they might be working on.
/// Drawn apart (see `World::advanced_rng`). Returns whether they worked it out.
fn work_out_advanced(world: &mut World, id: SimId, mind: f64, base_options: usize) -> bool {
    if !world.cfg.advanced_tech {
        return false;
    }
    let known = world.sim(id).knows;
    let eligible: Vec<Tech> = Tech::ALL.into_iter().filter(|&t| t.is_advanced() && (world.cfg.terrain || !t.needs_water()) && can_learn(known, t) && eras::open(world, t)).collect();
    let Some(&t) = eligible.choose(&mut world.advanced_rng) else { return false };
    let share = eligible.len() as f64 / (base_options + eligible.len()) as f64;
    let suited = suited(world, id, t);
    let found = world.advanced_rng.gen_bool((chance_of(world, mind, t) * share * suited).min(1.0));
    if found {
        invent(world, id, t);
    }
    found
}

/// The same for whoever has none of the usual techniques left to work out. It is
/// idle thought unless something comes of it: only then does it take up the month.
fn ponder_advanced(world: &mut World, id: SimId, inv: f64, mind: f64) {
    if !world.cfg.advanced_tech {
        return;
    }
    let busy = world.sim(id).tinkering;
    let chance = tinker_chance_of(world, id, inv);
    if !busy && !world.advanced_rng.gen_bool(chance) {
        return;
    }
    if work_out_advanced(world, id, mind, 0) && !busy {
        let sim = world.sim_mut(id);
        sim.starvation += TINKER_FOOD;
        sim.tinkering = true;
        world.stats.tinkering += 1;
    }
}

/// How much sooner than any other technique people of the active tribe would work
/// out coins: not at all without a market, or before they have iron where there are
/// ages, and the sooner the more markets they have, where there are letters to vouch
/// for them, and smiths to cast them.
pub(crate) fn use_for_coins(world: &World, members: &[SimId]) -> f64 {
    let markets = if guilds::on(world) { trade::markets_of(world, &world.tribe) } else { 0 };
    if markets == 0 {
        return 0.0;
    }
    let known = members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult()).fold(0, |k, s| k | s.knows);
    if eras::before_iron(world, known) {
        return 0.0;
    }
    let letters = if knows(known, Tech::Writing) { COINS_WITH_LETTERS } else { 1.0 };
    let metal = if [Tech::BronzeWeapon, Tech::Ironworking, Tech::Copperworking].iter().any(|&t| knows(known, t)) { COINS_WITH_METAL } else { 1.0 };
    markets as f64 * letters * metal * mining::coin_metal(world) * civic::by_weight(world)
}

/// Where people come to market, someone may think of paying with pieces of metal
/// of a known worth. A roll of its own, on `World::guild_rng`, which like the
/// advanced techniques takes up the month only if something comes of it.
fn work_out_coinage(world: &mut World, members: &[SimId]) {
    let use_for_it = use_for_coins(world, members);
    if use_for_it <= 0.0 {
        return;
    }
    for &id in members {
        let s = world.sim(id);
        if !s.alive || !s.is_adult() || s.is_bound(world.month) || s.starvation > TINKER_RESERVE || knows(s.knows, Tech::Coinage) {
            continue;
        }
        let inv = (s.t(Trait::Inventiveness) / 100.0) as f64;
        let mind = 0.5 * (inv + (s.t(Trait::Intelligence) / 100.0) as f64);
        let chance = tinker_chance_of(world, id, inv) * chance_of(world, mind, Tech::Coinage) * use_for_it;
        if !world.guild_rng.gen_bool(chance.min(1.0)) {
            continue;
        }
        if !world.sim(id).tinkering {
            let s = world.sim_mut(id);
            (s.starvation, s.tinkering) = (s.starvation + TINKER_FOOD, true);
            world.stats.tinkering += 1;
        }
        invent(world, id, Tech::Coinage);
    }
}

/// Beer comes to those with pots and grain to spare. Rolls of its own, on
/// `World::vice_rng`, which like coins take up the month only if something comes of
/// them.
fn work_out_beer(world: &mut World, members: &[SimId]) {
    if !brewing::on(world) || !world.cfg.advanced_tech {
        return;
    }
    for &id in members {
        let s = world.sim(id);
        if !s.alive || !s.is_adult() || s.is_bound(world.month) || s.starvation > TINKER_RESERVE || !can_learn(s.knows, Tech::Brewing) {
            continue;
        }
        let inv = (s.t(Trait::Inventiveness) / 100.0) as f64;
        let mind = 0.5 * (inv + (s.t(Trait::Intelligence) / 100.0) as f64);
        let chance = tinker_chance_of(world, id, inv) * chance_of(world, mind, Tech::Brewing) * taverns::use_for(world, id);
        if chance <= 0.0 || !world.vice_rng.gen_bool(chance.min(1.0)) {
            continue;
        }
        if !world.sim(id).tinkering {
            let s = world.sim_mut(id);
            (s.starvation, s.tinkering) = (s.starvation + TINKER_FOOD, true);
            world.stats.tinkering += 1;
        }
        invent(world, id, Tech::Brewing);
    }
}

/// Someone may work a technique out for the use they have for it, which says how much
/// sooner than by the usual chance. Rolls of its own, on the stream given, which like
/// coins take up the month only if something comes of them.
fn work_out_for_use(world: &mut World, members: &[SimId], t: Tech, use_for: fn(&World, SimId, Tech) -> f64, rng: fn(&mut World) -> &mut ChaCha8Rng) {
    if !eras::open(world, t) {
        return;
    }
    // For some it takes a look at all the people have, and comes to the same whoever asks.
    let for_all = matches!(t, Tech::CompositeBow | Tech::BronzeArmor | Tech::Cavalry | Tech::HeavyPlow);
    let mut known: Option<f64> = None;
    for &id in members {
        let s = world.sim(id);
        if !s.alive || !s.is_adult() || s.is_bound(world.month) || s.starvation > TINKER_RESERVE || !can_learn(s.knows, t) {
            continue;
        }
        let use_for_it = known.unwrap_or_else(|| use_for(world, id, t));
        known = Some(use_for_it).filter(|_| for_all);
        if use_for_it <= 0.0 {
            continue;
        }
        let s = world.sim(id);
        let inv = (s.t(Trait::Inventiveness) / 100.0) as f64;
        let mind = 0.5 * (inv + (s.t(Trait::Intelligence) / 100.0) as f64);
        let chance = tinker_chance_of(world, id, inv) * chance_of(world, mind, t) * use_for_it;
        if !rng(world).gen_bool(chance.min(1.0)) {
            continue;
        }
        if !world.sim(id).tinkering {
            let s = world.sim_mut(id);
            (s.starvation, s.tinkering) = (s.starvation + TINKER_FOOD, true);
            world.stats.tinkering += 1;
        }
        invent(world, id, t);
        known = None;
    }
}

/// What people dig for, and how to smelt it, comes to those who live by the ore
/// and have a use for it (see `mining::use_for`). Rolls of its own, on
/// `World::mining_rng`, which like coins take up the month only if something
/// comes of them.
pub(crate) fn work_out_metals(world: &mut World, members: &[SimId]) {
    if !mining::on(world) {
        return;
    }
    let metals = [Tech::Fire, Tech::Smoking, Tech::Copperworking, Tech::Saltmaking, Tech::BronzeWeapon, Tech::Ironworking, Tech::Steelworking];
    for t in metals {
        let allowed = (world.cfg.war_prep || !t.is_war_tech()) && (world.cfg.advanced_tech || !t.is_advanced());
        let use_for_it = if allowed { mining::use_for(world, t) } else { 0.0 };
        if use_for_it <= 0.0 {
            continue;
        }
        for &id in members {
            let s = world.sim(id);
            if !s.alive || !s.is_adult() || s.is_bound(world.month) || s.starvation > TINKER_RESERVE || !can_learn(s.knows, t) {
                continue;
            }
            let inv = (s.t(Trait::Inventiveness) / 100.0) as f64;
            let mind = 0.5 * (inv + (s.t(Trait::Intelligence) / 100.0) as f64);
            // Steel comes to those with the best hands for iron.
            let hands = if t == Tech::Steelworking { skills::effect(s, skills::CRAFTING) as f64 } else { 1.0 };
            let chance = tinker_chance_of(world, id, inv) * chance_of(world, mind, t) * use_for_it * hands * civic::hot_fire(world);
            if !world.mining_rng.gen_bool(chance.min(1.0)) {
                continue;
            }
            if !world.sim(id).tinkering {
                let s = world.sim_mut(id);
                (s.starvation, s.tinkering) = (s.starvation + TINKER_FOOD, true);
                world.stats.tinkering += 1;
            }
            invent(world, id, t);
        }
    }
}

/// How much sooner than any other technique people of the active tribe work out how
/// to ride, in the open country where horses run; to hunt what runs there from afar,
/// twist rope to hold it, keep animals at all and make wheels, on top of the usual
/// chance; and how to build a chariot, where there are horses to draw it, the more so
/// for smiths who cast metal for the hubs. People who sow hardly come to any of that
/// otherwise, for want of a spear-thrower.
const RIDING_COUNTRY: f64 = 25.0;
const HUNTING_COUNTRY: f64 = 15.0;
const ROPE: f64 = 2.0;
const TAMING_COUNTRY: f64 = 50.0;
const ROLLING_COUNTRY: f64 = 6.0;
const HORSES_TO_DRAW: f64 = 60.0;
const FITTINGS: f64 = 2.5;

/// Horses, and what they draw. Rolls of their own, on `World::horses_rng`, which
/// like coins take up the month only if something comes of them.
fn work_out_horses(world: &mut World, members: &[SimId]) {
    if !world.cfg.horses {
        return;
    }
    let horses = members.iter().any(|&id| world.sim(id).alive && world.sim(id).herd[herds::HORSES] >= 1.0);
    let known = members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult()).fold(0, |k, s| k | s.knows);
    let farms = knows(known, Tech::Cultivation);
    let metal = knows(known, Tech::Copperworking) || knows(known, Tech::BronzeWeapon);
    let mut country: std::collections::BTreeMap<usize, f64> = Default::default();
    for t in [Tech::Cordage, Tech::SpearThrower, Tech::Husbandry, Tech::Wheel, Tech::Horsemanship, Tech::Chariotry] {
        let allowed = match t {
            Tech::Cordage | Tech::SpearThrower => farms,
            Tech::Husbandry => world.cfg.husbandry && farms,
            Tech::Wheel => world.cfg.advanced_tech,
            Tech::Chariotry => world.cfg.advanced_tech && world.cfg.war_prep && horses,
            _ => true,
        };
        if !allowed {
            continue;
        }
        for &id in members {
            let s = world.sim(id);
            if !s.alive || !s.is_adult() || s.is_bound(world.month) || s.starvation > TINKER_RESERVE || !can_learn(s.knows, t) {
                continue;
            }
            let open = *country.entry(s.camp).or_insert_with(|| herds::use_for_horses(world, id) as f64);
            let use_for_it = match t {
                Tech::Horsemanship => RIDING_COUNTRY * open,
                Tech::Chariotry => HORSES_TO_DRAW * (0.5 + 0.5 * open) * if metal { FITTINGS } else { 1.0 },
                Tech::Cordage => ROPE * open,
                Tech::SpearThrower => HUNTING_COUNTRY * open,
                Tech::Husbandry => TAMING_COUNTRY * open,
                _ => ROLLING_COUNTRY * open,
            };
            if use_for_it <= 0.0 {
                continue;
            }
            let inv = (s.t(Trait::Inventiveness) / 100.0) as f64;
            let mind = 0.5 * (inv + (s.t(Trait::Intelligence) / 100.0) as f64);
            let chance = tinker_chance_of(world, id, inv) * chance_of(world, mind, t) * use_for_it;
            if !world.horses_rng.gen_bool(chance.min(1.0)) {
                continue;
            }
            if !world.sim(id).tinkering {
                let s = world.sim_mut(id);
                (s.starvation, s.tinkering) = (s.starvation + TINKER_FOOD, true);
                world.stats.tinkering += 1;
            }
            invent(world, id, t);
        }
    }
}

pub(crate) fn tinkering(world: &World) -> Vec<(Tech, Knowledge)> {
    let mines = mining::on(world);
    // What anyone could work out by tinkering, and what each takes knowing first.
    Tech::ALL
        .into_iter()
        .filter(|&t| {
            (world.cfg.farming || t != Tech::Cultivation)
                && (world.cfg.war_prep || !t.is_war_tech())
                && (world.cfg.camps || t != Tech::Fortification)
                && ((world.cfg.depletion && world.cfg.fire) || t != Tech::Fire)
                // Worked out by their own rolls, below.
                && !matches!(t, Tech::Husbandry | Tech::Writing | Tech::Sanitation | Tech::Coinage | Tech::Copperworking | Tech::Saltmaking | Tech::Steelworking | Tech::Brewing | Tech::Dairying | Tech::CropRotation | Tech::HeavyPlow | Tech::Weaving | Tech::Dyeing | Tech::Sailing | Tech::Shipbuilding)
                && !t.is_civic()
                && !t.is_arms()
                && !t.needs_horses()
                && !(mines && t == Tech::BronzeWeapon)
                && !t.is_advanced()
                && (world.cfg.terrain || !t.needs_water())
                && eras::open(world, t)
        })
        .map(|t| (t, with(t.requires())))
        .collect()
}

/// Tinkering, invention, crafting, wear and teaching within the active tribe.
/// Runs before the food stage, so a month spent on a project shows up in what
/// the sim gathers.
pub fn tech_stage(world: &mut World) {
    let month = world.month;
    let members = world.tribe.members.clone();
    for &id in &members {
        world.sims[id as usize].tinkering = false;
        world.sims[id as usize].jobs = 0;
    }

    let open = tinkering(world);
    let mut options: Vec<Tech> = Vec::with_capacity(open.len());
    for &id in &members {
        let s = &world.sims[id as usize];
        if !s.alive || !s.is_adult() || s.is_bound(month) {
            continue;
        }
        let starving = s.starvation > TINKER_RESERVE;
        // Curiosity says how often they tinker; with wits, how often it works.
        let inv = (s.t(Trait::Inventiveness) / 100.0) as f64;
        let intel = (s.t(Trait::Intelligence) / 100.0) as f64;
        let mind = 0.5 * (inv + intel);
        let known = s.knows;
        // With nothing left to work out, there is nothing to tinker with.
        options.clear();
        options.extend(open.iter().filter(|&&(t, first)| !knows(known, t) && known & first == first).map(|x| x.0));
        let writes = writing::can_invent(world) && can_learn(known, Tech::Writing) && eras::open(world, Tech::Writing);
        let drains = can_learn(known, Tech::Sanitation) && urban::can_invent(world, world.sim(id).camp) && eras::open(world, Tech::Sanitation);
        if options.is_empty() {
            // Without writing, whoever has only herding left never works it out.
            if world.cfg.writing && !starving {
                ponder(world, id, inv, mind, writes);
            }
            if drains && !starving {
                ponder_drains(world, id, inv, mind);
            }
            if !starving {
                ponder_advanced(world, id, inv, mind);
            }
            continue;
        }
        // A hungry tinkerer may be sponsored by their network's store: the
        // offer is rolled here, but the store pays only on a spent month.
        let sponsor = if starving { sponsorship(world, id) } else { None };
        if starving && sponsor.is_none() {
            continue;
        }
        if !world.rng.gen_bool(tinker_chance_of(world, id, inv)) {
            continue;
        }
        if let Some(head) = sponsor {
            // Sponsored materials feed the project, not the tinkerer: their
            // food debt stays where it was, and the network store pays instead.
            world.sim_mut(head).store -= TINKER_FOOD;
        } else {
            world.sim_mut(id).starvation += TINKER_FOOD;
        }
        let sim = world.sim_mut(id);
        sim.tinkering = true;
        world.stats.tinkering += 1;
        let &t = options.choose(&mut world.rng).expect("checked above");
        let place = suited(world, id, t);
        if world.rng.gen_bool((chance_of(world, mind, t) * place).min(1.0)) {
            invent(world, id, t);
        }
        // As likely as any one of the others, but drawn apart (see `World::herd_rng`).
        if world.cfg.husbandry
            && can_learn(known, Tech::Husbandry)
            && world.herd_rng.gen_bool(chance_of(world, mind, Tech::Husbandry) / options.len() as f64)
        {
            invent(world, id, Tech::Husbandry);
        }
        // Likewise (see `World::writing_rng`).
        if writes && world.writing_rng.gen_bool(chance_of(world, mind, Tech::Writing) / options.len() as f64) {
            invent(world, id, Tech::Writing);
        }
        if drains {
            work_out_drains(world, id, mind, options.len());
        }
        work_out_advanced(world, id, mind, options.len());
    }
    work_out_coinage(world, &members);
    work_out_metals(world, &members);
    work_out_horses(world, &members);
    work_out_beer(world, &members);
    if better_farming::on(world) {
        for t in [Tech::Dairying, Tech::CropRotation, Tech::HeavyPlow] {
            work_out_for_use(world, &members, t, better_farming::use_for, |w| &mut w.better_farming_rng);
        }
    }
    if cloth::on(world) {
        for t in [Tech::Weaving, Tech::Dyeing] {
            work_out_for_use(world, &members, t, cloth::use_for, |w| &mut w.cloth_rng);
        }
    }
    if ships::on(world) {
        for t in [Tech::Sailing, Tech::Shipbuilding] {
            work_out_for_use(world, &members, t, ships::use_for, |w| &mut w.ships_rng);
        }
    }
    if civic::on(world) {
        for t in civic::TECHS {
            work_out_for_use(world, &members, t, civic::use_for, |w| &mut w.civic_rng);
        }
    }
    if arms::on(world) {
        for t in arms::TECHS {
            work_out_for_use(world, &members, t, arms::use_for, |w| &mut w.arms_rng);
        }
    }

    // Craft one thing per month. A knower without a tool wants one before
    // anything else; equipped parents then clothe their children.
    for &id in &members {
        let s = world.sim(id);
        if !s.alive || !s.is_adult() || s.is_bound(month) || s.starvation > TINKER_RESERVE || s.tinkering {
            continue;
        }
        if crate::living::is(world, id) { continue; }
        let Some((recipient, artifact)) = woollens(world, id).or_else(|| project(world, id)) else { continue };
        if world.rng.gen_bool(making(world, id)) {
            build(world, id, recipient, artifact);
        }
    }

    smith_stage(world);
    tools::smith_stage(world);
    // A would-be commissioner may hire a knower who still has the month free.
    commission_stage(world);

    // Goods wear with use, one unit at a time, after this month's building.
    for &id in &members {
        for artifact in Artifact::ALL {
            for _ in 0..world.sim(id).goods[artifact as usize] {
                let wear = artifact.wear_in(world);
                let rng = if artifact.is_tool() { &mut world.tools_rng } else { &mut world.rng };
                if rng.gen_bool(wear) {
                    wear_one(world, id, artifact);
                }
            }
        }
    }

    let together = camp::gathered(world);
    // What nobody picks up in passing.
    let guarded = guarded(world);
    // Adults teach when the occasion arises: half the time to a relative,
    // otherwise to whoever they happen to be with.
    for &id in &members {
        let s = &world.sims[id as usize];
        let bonus = if world.cfg.war_prep { 1.0 + FREE_TEACH * s.free_time as f64 } else { 1.0 };
        let chance = (share_chance(world) * bonus * urban::boost(world, s.camp)).min(1.0);
        if s.knows == 0 || !s.alive || !s.is_adult() || s.is_bound(month) || !world.rng.gen_bool(chance) {
            continue;
        }
        let learner = if world.rng.gen_bool(0.5) {
            social::kin_of(world, id).choose(&mut world.rng).copied()
        } else {
            members.choose(&mut world.rng).copied()
        };
        let Some(learner) = learner.filter(|&l| l != id && world.sim(l).alive && world.sim(l).is_adult() && (together || camp::within_reach(world, id, l))) else {
            continue;
        };
        let (bond, willing) = willingness(world, id, learner);
        if teach(world, id, learner, willing, guarded) {
            world.stats.taught[bond as usize] += 1;
            if bond != Bond::Kin {
                world.sim_mut(id).prestige += TEACH_PRESTIGE;
            }
        }
    }

    // Children pick things up from their parents, as far as the parents invest in them.
    // Parents with free time teach more.
    for &id in &members {
        let s = &world.sims[id as usize];
        if !s.alive || s.age < ages::FORAGING || s.is_adult() {
            continue;
        }
        let parents: Vec<SimId> = [s.mother, s.father].into_iter().flatten().collect();
        let best_free = parents.iter().map(|&p| world.sim(p).free_time).fold(0.0f32, f32::max);
        let bonus = if world.cfg.war_prep { 1.0 + FREE_TEACH * best_free as f64 } else { 1.0 };
        if !world.rng.gen_bool((CHILD_LEARN * bonus * urban::boost(world, s.camp)).min(1.0)) {
            continue;
        }
        let Some(&parent) = parents.choose(&mut world.rng) else {
            continue;
        };
        let p = world.sim(parent);
        if !p.alive || !world.tribe.members.contains(&parent) {
            continue;
        }
        let care = 0.5 + p.t(Trait::ParentalInvestment) / 100.0;
        if teach(world, parent, id, (care / 1.5) as f64, guarded) {
            world.stats.child_learned += 1;
        }
    }
    if world.cfg.castes {
        apprentice_stage(world);
    }
}

/// The crafts that are kept from casual learners.
fn guarded(world: &World) -> Knowledge {
    if world.cfg.castes { Tech::ALL.into_iter().filter(|t| t.is_learned()).fold(0, |k, t| k | t.bit()) } else { 0 }
}

/// How many masters of a learned craft a tribe has work for, which need not be
/// the active one. Those who live by the craft each bring along someone to learn it.
fn caste_target(world: &World, tribe: &Tribe, t: Tech) -> usize {
    let adults = grown_ups(world, &tribe.members);
    let serving = |role: Role| tribe.members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.role == Some(role) && !s.is_bound(world.month)).count();
    let work = match t {
        Tech::Writing => {
            let (titled, _) = writing::estate(world, tribe);
            serving(Role::Scribe) + serving(Role::Priest) + titled / PLOTS_A_CLERK + trade::markets_of(world, tribe) / MARKETS_A_CLERK + civic::readers(tribe, adults)
        }
        Tech::Copperworking | Tech::BronzeWeapon | Tech::Ironworking | Tech::Chariotry | Tech::Steelworking | Tech::HeavyPlow => serving(Role::Smith),
        Tech::Masonry | Tech::PavedRoads | Tech::Aqueducts => urban::settlements_on(world, &tribe.cells),
        Tech::WrittenLaw | Tech::Bureaucracy => serving(Role::Scribe) + serving(Role::Priest),
        Tech::Alphabet => serving(Role::Scribe) + serving(Role::Priest) + civic::readers(tribe, adults),
        Tech::Physic => serving(Role::Priest) + adults / PATIENTS,
        _ if t.is_arms() => arms::trade(world, tribe, t),
        Tech::Calendar => serving(Role::Priest) + serving(Role::Scribe),
        _ => 0,
    };
    // More where its wares are dear.
    let work = ((((CASTE_LEAST + work) as f32) * market::drawn_to(world, &tribe.members, t)).round() as usize).saturating_sub(CASTE_LEAST);
    let lettered = if tribe.arts.alphabet { civic::LETTERED } else { LETTERED_SHARE };
    let most = if matches!(t, Tech::Writing | Tech::Alphabet) { (lettered * adults as f32).round() as usize } else { adults };
    // An order sees to it that what its people know has one more to know it.
    let work = work + guilds::kept_by_order(world, tribe, t) as usize;
    (CASTE_LEAST + work).min(most.max(CASTE_LEAST)).min(adults)
}

/// Those among some people who know a craft: the grown-ups, and everyone old
/// enough to have learned it as an apprentice.
fn holders(world: &World, people: &[SimId], t: Tech) -> (usize, usize) {
    let known = people.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.age >= APPRENTICE_AGE && knows(s.knows, t));
    known.fold((0, 0), |(grown, all), s| (grown + s.is_adult() as usize, all + 1))
}

fn grown_ups(world: &World, people: &[SimId]) -> usize {
    people.iter().filter(|&&id| world.sim(id).alive && world.sim(id).is_adult()).count()
}

/// Masters of the learned crafts in the active tribe pass them on: each who is
/// free and fed may teach an apprentice, as long as there are too few to follow
/// them. Draws only from `World::caste_rng`, and only where there is a master.
fn apprentice_stage(world: &mut World) {
    let members = world.tribe.members.clone();
    // Peoples who value clever ways teach them more readily.
    let zeal = 0.75 + 0.5 * world.tribe.customs[culture::INNOVATION] as f64;
    for t in Tech::ALL.into_iter().filter(|t| t.is_learned()) {
        let (grown, mut all) = holders(world, &members, t);
        if grown == 0 {
            continue;
        }
        let wanted = caste_target(world, &world.tribe, t);
        let base = if grown == 1 { LONE_MASTER_RATE } else { APPRENTICE_RATE };
        let masters: Vec<SimId> = members.iter().copied().filter(|&id| world.sim(id).is_adult() && knows(world.sim(id).knows, t)).collect();
        for master in masters {
            let s = world.sim(master);
            let kept = specialists::is_scribe(s) || specialists::is_priest(s) || specialists::is_smith(s);
            if !s.alive || s.is_bound(world.month) || s.starvation > TINKER_RESERVE && !kept {
                continue;
            }
            // Youths still learning count, or there would be too many in a few years.
            let rate = match all {
                n if n < wanted => base,
                n if n == wanted && s.age >= ELDERLY => SUCCESSOR_RATE,
                _ => continue,
            };
            if !world.caste_rng.gen_bool((rate * zeal).clamp(0.0, 1.0)) {
                continue;
            }
            let Some(learner) = apprentice(world, &members, master, t) else { continue };
            let aptitude = 0.35 + 0.55 * world.sim(learner).t(Trait::Intelligence) as f64 / 100.0;
            let aptitude = if t == Tech::Writing { (aptitude * civic::abc(world)).min(1.0) } else { aptitude };
            if world.caste_rng.gen_bool((aptitude * letters::by_the_book(world, t)).min(1.0)) {
                world.learn(learner, t.bit());
                world.sim_mut(master).prestige += TEACH_PRESTIGE;
                world.stats.apprenticeships += 1;
                all += 1;
            }
        }
    }
}

/// Whom a master would rather teach than anyone else in the active tribe, of all
/// who know enough to begin.
fn apprentice(world: &World, members: &[SimId], master: SimId, t: Tech) -> Option<SimId> {
    let able = |id: SimId| {
        let s = world.sim(id);
        id != master && s.alive && s.age >= APPRENTICE_AGE && !s.is_bound(world.month) && can_learn(s.knows, t)
    };
    let scored = members.iter().copied().filter(|&id| able(id)).map(|id| (promise(world, members, master, id, t), id));
    scored.reduce(|best, x| if x.0 > best.0 { x } else { best }).map(|(_, id)| id)
}

/// How much a master wants someone for an apprentice in a craft.
fn promise(world: &World, members: &[SimId], master: SimId, id: SimId, t: Tech) -> f32 {
    let (m, s) = (world.sim(master), world.sim(id));
    let chief = world.tribe.chief;
    let mut score = 2.5 * s.rank + 2.0 * s.t(Trait::Intelligence) / 100.0;
    if s.mother == Some(master) || s.father == Some(master) || m.children.contains(&id) {
        score += 3.0;
    }
    if of_the_elite(world, members, chief, id) {
        score += 1.5;
    }
    if follows_trade(s, t) {
        score += 3.0;
    }
    score += guilds::sponsors(world, master, id);
    // A chief has use for people of letters close by.
    if matches!(t, Tech::Writing | Tech::Calendar) && chief.is_some_and(|c| camp::same(world, c, id)) {
        score += 1.0;
    }
    score
        + match s.age {
            // The young have the longest use of it.
            a if a < 25 * 12 => 0.5,
            a if a < 30 * 12 => 0.25,
            _ => 0.0,
        }
}

/// Whether someone among some people is their chief, close to the chief by
/// blood or marriage, or the head of a network.
fn of_the_elite(world: &World, members: &[SimId], chief: Option<SimId>, id: SimId) -> bool {
    let s = world.sim(id);
    let heads = || s.patron.is_none() && members.iter().any(|&m| world.sim(m).alive && world.sim(m).patron == Some(id));
    chief.is_some_and(|c| c == id || social::close_kin(world.sim(c), s)) || heads()
}

/// Whether someone already lives by the kind of work a learned craft belongs to.
fn follows_trade(s: &Sim, t: Tech) -> bool {
    match t {
        Tech::Copperworking | Tech::BronzeWeapon | Tech::Ironworking | Tech::Masonry | Tech::Steelworking | Tech::HeavyPlow | Tech::PavedRoads | Tech::Aqueducts | Tech::CompositeBow | Tech::BronzeArmor | Tech::Siegecraft => specialists::is_smith(s),
        Tech::Cavalry => specialists::is_fighter(s),
        Tech::Physic => specialists::is_priest(s),
        _ => specialists::is_scribe(s) || specialists::is_priest(s),
    }
}

/// The learned crafts a master from elsewhere would not teach someone of tribe
/// `b`: those it has enough masters of, and all of them unless the learner is
/// one of its elite, lives by a trade, or is clever enough.
fn guarded_abroad(world: &World, b: usize, learner: SimId) -> Knowledge {
    let guarded = guarded(world);
    if guarded == 0 {
        return 0;
    }
    let (tribe, s) = (&world.tribes[b], world.sim(learner));
    let trade = specialists::is_scribe(s) || specialists::is_priest(s) || specialists::is_smith(s);
    if !trade && s.t(Trait::Intelligence) < PROMISING && !of_the_elite(world, &tribe.members, tribe.chief, learner) {
        return guarded;
    }
    let enough = |t: &Tech| guarded & t.bit() != 0 && holders(world, &tribe.members, *t).1 >= caste_target(world, tribe, *t);
    Tech::ALL.into_iter().filter(enough).fold(0, |k, t| k | t.bit())
}

/// How willing `teacher` is to show `learner` what they know, and why:
/// relatives by kin preference or generosity, a patron out of loyalty, others
/// by generosity tempered by how much the teacher favours kin.
pub(crate) fn willingness(world: &World, teacher: SimId, learner: SimId) -> (Bond, f64) {
    let (t, l) = (world.sim(teacher), world.sim(learner));
    let generous = t.t(Trait::Generosity) / 100.0;
    let kin = t.t(Trait::KinPreference) / 100.0;
    let w = if social::close_kin(t, l) {
        return (Bond::Kin, generous.max(kin) as f64);
    } else if t.patron == Some(learner) {
        (Bond::Network, t.t(Trait::Loyalty) / 100.0)
    } else if social::leader_of(world, teacher) == social::leader_of(world, learner) {
        (Bond::Network, generous)
    } else {
        (Bond::Tribe, generous * (1.0 - kin))
    };
    (w.0, w.1 as f64)
}

/// If the teacher is willing, show the learner one technique they can take
/// in, but none of those `guarded`; clever learners pick it up more easily. Returns whether they learned.
fn teach(world: &mut World, teacher: SimId, learner: SimId, willing: f64, guarded: Knowledge) -> bool {
    if !world.rng.gen_bool(willing.clamp(0.0, 1.0)) {
        return false;
    }
    let (known, theirs) = (world.sim(teacher).knows & !guarded, world.sim(learner).knows);
    let options: Vec<Tech> = Tech::ALL.into_iter().filter(|&t| knows(known, t) && can_learn(theirs, t)).collect();
    let Some(&t) = options.choose(&mut world.rng) else { return false };
    let aptitude = (0.3 + 0.5 * world.sim(learner).t(Trait::Intelligence) as f64 / 100.0) * imitation::takes_up(world, learner, t);
    if world.rng.gen_bool(aptitude.min(1.0)) {
        world.learn(learner, t.bit());
        true
    } else {
        false
    }
}

/// Someone asks to be shown one technique in particular. Returns whether they
/// learned it.
pub fn show(world: &mut World, teacher: SimId, learner: SimId, t: Tech) -> bool {
    let chance = lesson(world, teacher, learner, t, 0.0);
    if !world.rng.gen_bool(chance) {
        return false;
    }
    taught(world, teacher, learner, t);
    true
}

pub(crate) fn lesson(world: &World, teacher: SimId, learner: SimId, t: Tech, regard: f64) -> f64 {
    let willing = willingness(world, teacher, learner).1;
    let aptitude = (0.3 + 0.5 * world.sim(learner).t(Trait::Intelligence) as f64 / 100.0) * imitation::takes_up(world, learner, t);
    ((willing + regard).clamp(0.0, 1.0) * aptitude).clamp(0.0, 1.0)
}

pub(crate) fn taught(world: &mut World, teacher: SimId, learner: SimId, t: Tech) {
    let bond = willingness(world, teacher, learner).0;
    world.learn(learner, t.bit());
    world.stats.taught[bond as usize] += 1;
    if bond != Bond::Kin {
        world.sim_mut(teacher).prestige += TEACH_PRESTIGE;
    }
}

/// Teaching across borders: now and then someone meets a member of a
/// neighbouring tribe that isn't hostile. Generous people who don't favour
/// their own share what they know, more readily with friends. A learned craft
/// goes only to those fit for it, in a tribe that is short of masters.
pub fn share_abroad(world: &mut World) {
    let month = world.month;
    for a in 0..world.tribes.len() {
        let my_id = world.tribes[a].id;
        for their_id in world.neighbouring_tribes(&world.tribes[a].cells, my_id) {
            let relation = world.relation(my_id, their_id);
            if relation < 0.0 || !world.rng.gen_bool(ABROAD_RATE) {
                continue;
            }
            let Some(b) = world.tribe_index(their_id) else { continue };
            let pick = |world: &World, t: usize, knower: bool| -> Vec<SimId> {
                world.tribes[t]
                    .members
                    .iter()
                    .copied()
                    .filter(|&id| {
                        let s = world.sim(id);
                        s.alive && s.is_adult() && !s.is_bound(month) && (!knower || s.knows != 0)
                    })
                    .collect()
            };
            let (Some(&teacher), Some(&learner)) =
                (pick(world, a, true).choose(&mut world.rng), pick(world, b, false).choose(&mut world.rng))
            else {
                continue;
            };
            let t = world.sim(teacher);
            let willing = t.t(Trait::Generosity) / 100.0 * (1.0 - t.t(Trait::KinPreference) / 100.0) * (0.5 + relation / 2.0);
            let guarded = guarded_abroad(world, b, learner) | eras::beyond(world, &world.tribes[b]);
            if teach(world, teacher, learner, willing as f64, guarded) {
                world.stats.taught[Bond::Abroad as usize] += 1;
                world.sim_mut(teacher).prestige += TEACH_PRESTIGE;
                world.shift_relation(my_id, their_id, TEACH_WARMTH);
            }
        }
    }
}

/// Whoever in the sim's household is best at herbal medicine: the sim,
/// their partner or a parent.
pub fn healer_near(world: &World, s: &Sim) -> Option<SimId> {
    let heals = |id: &SimId| world.sim(*id).alive && knows(world.sim(*id).knows, Tech::Herbalism);
    best_healer(world, [Some(s.id), s.partner, s.mother, s.father].into_iter().flatten().filter(heals))
}

/// The best of some healers: a physician if there is one, however practised the
/// others are with herbs.
pub fn best_healer(world: &World, healers: impl Iterator<Item = SimId> + Clone) -> Option<SimId> {
    let physicians = healers.clone().filter(|&h| masters(world, world.sim(h), Tech::Physic));
    skills::best(world, physicians, skills::HEALING).or_else(|| skills::best(world, healers, skills::HEALING))
}

/// What is left of a danger in a healer's care, when one of usual experience leaves `usual` of it.
pub fn healed(world: &World, healer: Option<SimId>, usual: f64) -> f64 {
    healer.map_or(1.0, |h| if world.cfg.skills { 1.0 - (1.0 - usual) * skills::effect(world.sim(h), skills::HEALING) as f64 } else { usual })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::herds;
    use rand::RngCore;

    #[test]
    fn prerequisites_gate_learning_and_bonuses_stack() {
        let none: Knowledge = 0;
        let no_goods = [0; Artifact::COUNT];
        assert!(can_learn(none, Tech::Cordage));
        assert!(can_learn(none, Tech::Fire), "controlled fire needs no prerequisites");
        assert!(!can_learn(none, Tech::Bow), "the bow needs cordage and the spear-thrower");
        let k = Tech::Cordage.bit() | Tech::SpearThrower.bit();
        assert!(can_learn(k, Tech::Bow));
        assert!(!can_learn(k, Tech::Cordage), "already known");
        assert_eq!(forage_bonus(none, &no_goods), 1.0);
        assert!((forage_bonus(k, &no_goods) - 1.03).abs() < 1e-6);
        let mut goods = no_goods;
        goods[Artifact::SpearThrower as usize] = 1;
        assert!((forage_bonus(k, &goods) - 1.03 * 1.06).abs() < 1e-6);
        let world = test_world();
        assert!(combat_bonus(&world, k | Tech::Bow.bit(), &no_goods) < combat_bonus(&world, k | Tech::Bow.bit(), &goods));
    }

    fn test_world() -> World {
        let cfg = crate::world::Config { capacity: 300.0, starting_population: 2, spoilage: 1.0, ..crate::world::Config::bare() };
        let mut world = World::new(cfg, 5);
        world.activate(0);
        let members = world.tribe.members.clone();
        for id in members {
            world.sim_mut(id).traits.set(Trait::Inventiveness, 0.0);
        }
        world
    }

    fn child(world: &mut World, parent: SimId, age: u32) -> SimId {
        let genome = world.sim(parent).genome.clone();
        let id = world.add_sim(genome, Some(parent), None, age);
        world.sim_mut(parent).children.push(id);
        world.tribe.members.push(id);
        id
    }

    fn extra(world: &mut World, age: u32) -> SimId {
        let genome = world.sim(world.tribe.members[0]).genome.clone();
        let id = world.add_sim(genome, None, None, age);
        world.tribe.members.push(id);
        id
    }

    #[test]
    fn innovation_sets_zeal_and_scales_tinkering_and_crafting_chances() {
        let mut world = test_world();
        for (custom, expected) in [(0.0, 0.5), (0.5, 1.0), (1.0, 1.5)] {
            world.tribe.customs[culture::INNOVATION] = custom;
            assert!((zeal(&world) - expected).abs() < 1e-6);
        }
        world.tribe.customs[culture::INNOVATION] = 0.0;
        let low_tinker = tinker_chance(&world, 0.5);
        let low_craft = craft_chance(&world);
        world.tribe.customs[culture::INNOVATION] = 1.0;
        assert!((tinker_chance(&world, 0.5) - 3.0 * low_tinker).abs() < 1e-6);
        assert!((craft_chance(&world) - 3.0 * low_craft).abs() < 1e-6);
        assert!((tinker_chance(&world, 0.5) - TINKER_RATE * 0.25 * 1.5).abs() < 1e-6);
        assert!((craft_chance(&world) - BUILD_RATE * 1.5).abs() < 1e-6);
    }

    #[test]
    fn invention_chance_scales_with_the_square_of_mind() {
        assert_eq!(invention_chance(0.5, Tech::Bow), INVENT_CHANCE);
        assert_eq!(invention_chance(1.0, Tech::Bow), 4.0 * INVENT_CHANCE);
    }

    #[test]
    fn cleverer_tinkerers_break_through_more_often_but_tinker_no_more() {
        // Equally curious (all far beyond the usual, so that finds are common
        // enough to count), and nothing but cordage left to find.
        let found = |intelligence: f32| {
            let (mut w, m) = late(40);
            for _ in 0..2000 {
                for &id in &m {
                    let s = w.sim_mut(id);
                    (s.knows, s.starvation) = (with(&Tech::ALL) & !Tech::Cordage.bit(), -1.0);
                    // Each keeps to themself, so only finds count.
                    [Trait::Generosity, Trait::KinPreference, Trait::Loyalty].into_iter().for_each(|t| s.traits.set(t, 0.0));
                    s.traits.set(Trait::Inventiveness, 100.0);
                    s.traits.set(Trait::Intelligence, intelligence);
                }
                tech_stage(&mut w);
            }
            (w.stats.tinkering as f64, w.stats.inventions[Tech::Cordage as usize] as f64)
        };
        let (dull, bright) = (found(900.0), found(1900.0));
        assert!((0.97..1.03).contains(&(bright.0 / dull.0)), "{dull:?} {bright:?}");
        // A mind of 10 against one of 5: four times the odds.
        assert!((3.0..5.0).contains(&(bright.1 / dull.1)), "{dull:?} {bright:?}");
    }

    #[test]
    fn what_everyone_knows_is_passed_on() {
        let mut w = World::new(crate::world::Config { years: 80, ..Default::default() }, 901);
        let known = with(&[Tech::Cordage, Tech::SpearThrower, Tech::GrindingStone, Tech::Smoking, Tech::Bow]);
        for s in &mut w.sims {
            s.knows |= known;
        }
        w.run();
        let adults: Vec<_> = w.population().filter(|s| s.is_adult()).collect();
        let share = |t| adults.iter().filter(|s| knows(s.knows, t)).count() as f32 / adults.len() as f32;
        assert!(share(Tech::Cordage) > 0.75, "{}", share(Tech::Cordage));
        assert!(share(Tech::Bow) > 0.35, "though it takes two others first: {}", share(Tech::Bow));
    }

    #[test]
    fn harder_techniques_are_worked_out_less_often() {
        let chance = |t| invention_chance(0.5, t);
        assert!(chance(Tech::Cordage) > chance(Tech::Bow) && chance(Tech::Bow) > chance(Tech::BronzeWeapon));
        for t in Tech::ALL {
            assert!((0.0..=1.0).contains(&invention_chance(1.0, t)) && t.ease() > 0.0);
        }
    }

    #[test]
    fn innovation_scales_teaching_occasions() {
        let mut world = test_world();
        for (custom, expected) in [(0.0, 0.05), (0.5, 0.10), (1.0, 0.15)] {
            world.tribe.customs[culture::INNOVATION] = custom;
            assert!((share_chance(&world) - expected).abs() < 1e-6);
        }
    }

    fn sponsored_world() -> (World, SimId, SimId) {
        let mut world = test_world();
        let head = world.tribe.members[0];
        let tinkerer = world.tribe.members[1];
        world.tribe.customs[culture::INNOVATION] = 1.0;
        world.sim_mut(head).traits.set(Trait::Inventiveness, 0.0);
        world.sim_mut(head).starvation = -1.0;
        world.sim_mut(head).store = TINKER_FOOD;
        world.sim_mut(tinkerer).patron = Some(head);
        world.sim_mut(tinkerer).traits.set(Trait::Inventiveness, 100.0);
        world.sim_mut(tinkerer).starvation = 0.1;
        (world, head, tinkerer)
    }

    #[test]
    fn a_rich_head_can_sponsor_a_starving_tinkerers_materials() {
        let (mut world, head, tinkerer) = sponsored_world();
        for _ in 0..200 {
            world.sim_mut(head).store = TINKER_FOOD;
            tech_stage(&mut world);
            if world.stats.tinkering > 0 {
                break;
            }
        }
        assert_eq!(world.stats.tinkering, 1);
        assert!(world.sim(tinkerer).tinkering);
        assert_eq!(world.sim(head).store, 0.0);
        assert!(world.sim(tinkerer).starvation > TINKER_RESERVE);
        assert_eq!(world.sim(tinkerer).starvation, 0.1, "sponsorship does not feed the tinkerer");
    }

    #[test]
    fn a_patron_pays_for_a_tinkerer_out_of_what_their_house_can_spare() {
        let (mut world, head, tinkerer) = sponsored_world();
        world.cfg.household_stores = true;
        let month = crate::writing::need_among(&world, head, &world.tribe.members);
        assert!(month > 0.0);
        world.sim_mut(tinkerer).store = 0.0;
        world.sim_mut(head).store = 0.9 * month + TINKER_FOOD;
        assert_eq!(sponsorship(&mut world, tinkerer), None, "their own come first");
        world.sim_mut(head).store = 1.1 * month + TINKER_FOOD;
        assert_eq!(sponsorship(&mut world, tinkerer), Some(head));
        world.sim_mut(tinkerer).store = TINKER_FOOD;
        assert_eq!(sponsorship(&mut world, tinkerer), Some(tinkerer), "what they have at home goes first");
    }

    #[test]
    fn no_innovation_or_an_empty_store_cannot_sponsor_a_starving_tinkerer() {
        for store in [TINKER_FOOD, 0.0] {
            let (mut world, head, tinkerer) = sponsored_world();
            world.tribe.customs[culture::INNOVATION] = if store > 0.0 { 0.0 } else { 1.0 };
            world.sim_mut(head).store = store;
            for _ in 0..50 {
                tech_stage(&mut world);
            }
            assert_eq!(world.stats.tinkering, 0);
            assert_eq!(world.sim(head).store, store);
            assert_eq!(world.sim(tinkerer).starvation, 0.1);
        }
    }

    #[test]
    fn a_failed_tinkering_chance_spends_no_store_food() {
        let (mut world, head, tinkerer) = sponsored_world();
        world.sim_mut(tinkerer).traits.set(Trait::Inventiveness, 0.0);
        for _ in 0..50 {
            tech_stage(&mut world);
        }
        assert_eq!(world.stats.tinkering, 0, "an uninventive sim never spends a tinkering month");
        assert_eq!(world.sim(head).store, TINKER_FOOD, "the store pays only for months actually spent");
        assert_eq!(world.sim(tinkerer).starvation, 0.1);
    }

    #[test]
    fn a_sponsored_tinkering_month_arrives_within_a_bounded_seeded_loop() {
        let (mut world, head, tinkerer) = sponsored_world();
        let mut tries = 0;
        while tries < 300 && world.stats.tinkering == 0 {
            // Restore the head's store so the test measures the seeded chance
            // of a tinkering month, not a run of unlucky sponsorship offers.
            world.sim_mut(head).store = TINKER_FOOD;
            tech_stage(&mut world);
            tries += 1;
        }
        assert!(world.stats.tinkering > 0, "no sponsored tinkering month in {tries} tries");
        assert_eq!(world.sim(head).store, 0.0);
        assert_eq!(world.sim(tinkerer).starvation, 0.1);
    }

    #[test]
    fn knowing_a_bow_without_holding_one_gives_no_edge() {
        let mut world = test_world();
        let id = world.tribe.members[0];
        let sim = world.sim_mut(id);
        sim.knows = Tech::Cordage.bit() | Tech::Bow.bit();
        sim.starvation = -1.0;
        let bare_forage = forage_bonus(sim.knows, &sim.goods);
        let bare_combat = combat_bonus(&world, world.sim(id).knows, &world.sim(id).goods);
        assert!((bare_forage - 1.03).abs() < 1e-6);
        assert_eq!(bare_combat, 1.0);
        build(&mut world, id, id, Artifact::Bow);
        let equipped = world.sim(id);
        assert!(forage_bonus(equipped.knows, &equipped.goods) > bare_forage);
        assert!(combat_bonus(&world, equipped.knows, &equipped.goods) > bare_combat);
    }

    #[test]
    fn clothing_saves_food_only_when_held() {
        let mut world = test_world();
        let id = world.tribe.members[0];
        world.sim_mut(id).knows = Tech::Clothing.bit();
        let knowing_only = crate::food::need(&world, id);
        world.sim_mut(id).goods[Artifact::Clothing as usize] = 1;
        let holding = crate::food::need(&world, id);
        assert!(holding < knowing_only);
        assert!((knowing_only * crate::tech::CLOTHING_NEED - holding).abs() < 1e-6);
    }

    #[test]
    fn monthly_crafting_builds_a_missing_tool_but_not_while_starving() {
        let mut world = test_world();
        let id = world.tribe.members[0];
        world.sim_mut(id).knows = Tech::Bow.bit();
        for _ in 0..60 {
            world.sim_mut(id).starvation = -1.0;
            tech_stage(&mut world);
            if world.stats.goods_built > 0 {
                break;
            }
        }
        assert_eq!(world.stats.goods_built, 1);
        assert!(world.sim(id).tinkering);
        assert!(world.sim(id).starvation > -1.0);

        let mut world = test_world();
        let id = world.tribe.members[0];
        world.sim_mut(id).knows = Tech::Bow.bit();
        for _ in 0..12 {
            world.sim_mut(id).starvation = 0.0;
            tech_stage(&mut world);
        }
        assert_eq!(world.stats.goods_built, 0, "a starving sim cannot spare materials");
    }

    #[test]
    fn parents_clothe_the_first_unclothed_child_not_a_spare() {
        let mut world = test_world();
        let parent = world.tribe.members[0];
        world.sim_mut(parent).knows = Tech::Clothing.bit();
        world.sim_mut(parent).goods[Artifact::Clothing as usize] = 1;
        world.sim_mut(parent).starvation = -1.0;
        let first = child(&mut world, parent, ages::BIRTH);
        let second = child(&mut world, parent, ages::BIRTH);
        world.sim_mut(second).goods[Artifact::Clothing as usize] = 1;
        assert_eq!(project(&world, parent), Some((first, Artifact::Clothing)));
        build(&mut world, parent, first, Artifact::Clothing);
        assert_eq!(world.stats.goods_built, 1);
        assert!(has(&world.sim(first).goods, Artifact::Clothing));
        assert_eq!(world.sim(second).goods[Artifact::Clothing as usize], 1);
        assert_eq!(world.sim(parent).goods[Artifact::Clothing as usize], 1, "the child comes before a spare");
    }

    #[test]
    fn fortifications_are_a_war_tech_built_on_grinding_stones() {
        assert!(Tech::Fortification.is_war_tech());
        assert!(Tech::Fortification.requires().contains(&Tech::GrindingStone));
        assert!(can_learn(with(&[Tech::GrindingStone]), Tech::Fortification));
    }

    #[test]
    fn artifacts_name_their_products_and_crafts() {
        assert_eq!(
            Artifact::ALL.map(Artifact::name),
            ["spear-throwers", "bows", "nets", "grinding stones", "garments", "shields", "armor", "bronze weapons", "woollens", "iron weapons", "copper weapons", "chariots", "steel weapons", "copper tools", "bronze tools", "iron tools", "steel tools", "composite bows", "suits of bronze armor", "coats of mail"]
        );
        assert_eq!(
            Artifact::ALL.map(Artifact::tech),
            [
                Tech::SpearThrower,
                Tech::Bow,
                Tech::Nets,
                Tech::GrindingStone,
                Tech::Clothing,
                Tech::Shield,
                Tech::Armor,
                Tech::BronzeWeapon,
                Tech::Husbandry,
                Tech::Ironworking,
                Tech::Copperworking,
                Tech::Chariotry,
                Tech::Steelworking,
                Tech::Copperworking,
                Tech::BronzeWeapon,
                Tech::Ironworking,
                Tech::Steelworking,
                Tech::CompositeBow,
                Tech::BronzeArmor,
                Tech::BronzeArmor,
            ]
        );
    }

    #[test]
    fn heavy_war_artifacts_are_skipped_by_instant_crafting() {
        let mut world = test_world();
        let id = world.tribe.members[0];
        world.sim_mut(id).knows = with(&[Tech::Shield, Tech::Armor, Tech::BronzeWeapon]);
        assert_eq!(project(&world, id), None);
        assert_eq!(commission_want(&world, id, &Clients::of_tribe(&world)), None);
        let bare = combat_bonus(&world, world.sim(id).knows, &world.sim(id).goods);
        assert_eq!(bare, 1.0);
        world.sim_mut(id).goods[Artifact::Shield as usize] = 1;
        world.sim_mut(id).goods[Artifact::BronzeWeapon as usize] = 1;
        assert!((combat_bonus(&world, world.sim(id).knows, &world.sim(id).goods) - 1.2 * 1.5).abs() < 1e-6);
        assert_eq!(forage_bonus(world.sim(id).knows, &world.sim(id).goods), 1.0, "war gear adds no foraging bonus");
    }

    #[test]
    fn a_parent_can_pay_a_seamster_to_clothe_their_child() {
        let mut world = test_world();
        let parent = world.tribe.members[0];
        let builder = world.tribe.members[1];
        let child = child(&mut world, parent, ages::BIRTH);
        world.sim_mut(parent).store = 2.0;
        world.sim_mut(builder).knows = Tech::Clothing.bit();
        world.sim_mut(builder).starvation = -0.5;

        assert_eq!(commission_want(&world, parent, &Clients::of_tribe(&world)), Some((child, Artifact::Clothing)));
        commission(&mut world, parent, builder, child, Artifact::Clothing);

        assert!((world.sim(parent).store - 1.5).abs() < 1e-6);
        assert!((world.sim(builder).starvation + 0.8).abs() < 1e-6);
        assert!(world.sim(builder).tinkering);
        assert!(has(&world.sim(child).goods, Artifact::Clothing));
        assert_eq!(world.stats.commissions, 1);
        assert!((world.stats.commission_wages - BUILDER_WAGE).abs() < 1e-6);
        assert_eq!(world.stats.goods_built, 0);
    }

    #[test]
    fn a_patron_can_buy_a_bow_for_a_client_who_knows_the_craft() {
        let mut world = test_world();
        let patron = world.tribe.members[0];
        let client = world.tribe.members[1];
        let child = child(&mut world, patron, ages::BIRTH);
        let builder = extra(&mut world, ages::ADULT);
        world.sim_mut(patron).knows = Tech::ALL.into_iter().fold(0, |k, t| k | t.bit());
        world.sim_mut(patron).goods = [1; Artifact::COUNT];
        world.sim_mut(patron).store = 1.0;
        world.sim_mut(child).goods[Artifact::Clothing as usize] = 1;
        world.sim_mut(client).patron = Some(patron);
        world.sim_mut(client).knows = Tech::Bow.bit();
        world.sim_mut(builder).patron = Some(patron);
        world.sim_mut(builder).knows = Tech::Bow.bit();

        assert_eq!(commission_want(&world, patron, &Clients::of_tribe(&world)), Some((client, Artifact::Bow)));
        assert_eq!(commission_builder(&world, patron, client, Artifact::Bow, Knowledge::MAX, &Clients::of_tribe(&world)), Some(builder));
        commission(&mut world, patron, builder, client, Artifact::Bow);

        assert!(has(&world.sim(client).goods, Artifact::Bow));
        assert_eq!(world.stats.commissions, 1);
    }

    #[test]
    fn commission_builder_search_prefers_the_payers_patron() {
        let mut world = test_world();
        let payer = world.tribe.members[0];
        let patron = world.tribe.members[1];
        let recipient = child(&mut world, payer, ages::BIRTH);
        let client = extra(&mut world, ages::ADULT);
        world.sim_mut(payer).patron = Some(patron);
        world.sim_mut(patron).knows = Tech::Bow.bit();
        world.sim_mut(client).patron = Some(payer);
        world.sim_mut(client).knows = Tech::Bow.bit();

        assert_eq!(commission_builder(&world, payer, recipient, Artifact::Bow, Knowledge::MAX, &Clients::of_tribe(&world)), Some(patron));
    }

    #[test]
    fn commission_builder_search_skips_someone_who_already_crafted() {
        let mut world = test_world();
        let payer = world.tribe.members[0];
        let busy = world.tribe.members[1];
        let available = extra(&mut world, ages::ADULT);
        let recipient = child(&mut world, payer, ages::BIRTH);
        world.sim_mut(payer).patron = Some(busy);
        world.sim_mut(busy).knows = Tech::Bow.bit();
        world.sim_mut(busy).tinkering = true;
        world.sim_mut(available).patron = Some(payer);
        world.sim_mut(available).knows = Tech::Bow.bit();

        assert_eq!(commission_builder(&world, payer, recipient, Artifact::Bow, Knowledge::MAX, &Clients::of_tribe(&world)), Some(available));
    }

    #[test]
    fn a_payer_without_the_price_does_not_roll_for_a_commission() {
        let mut world = test_world();
        let payer = world.tribe.members[0];
        let builder = world.tribe.members[1];
        world.sim_mut(payer).knows = Tech::Bow.bit();
        world.sim_mut(payer).patron = Some(builder);
        world.sim_mut(payer).store = COMMISSION_PRICE - 0.01;
        world.sim_mut(builder).knows = Tech::Bow.bit();
        let mut expected = world.rng.clone();

        commission_stage(&mut world);

        assert_eq!(world.rng.next_u64(), expected.next_u64());
        assert_eq!(world.stats.commissions, 0);
        assert_eq!(world.sim(payer).store, COMMISSION_PRICE - 0.01);
    }

    #[test]
    fn a_commission_wage_cannot_push_reserves_below_the_cap() {
        let mut world = test_world();
        let payer = world.tribe.members[0];
        let builder = world.tribe.members[1];
        let child = child(&mut world, payer, ages::BIRTH);
        world.sim_mut(payer).store = 1.0;
        world.sim_mut(builder).knows = Tech::Clothing.bit();
        world.sim_mut(builder).starvation = -1.0;

        commission(&mut world, payer, builder, child, Artifact::Clothing);

        assert_eq!(world.sim(builder).starvation, -1.0);
        assert_eq!(world.stats.commissions, 1);
        assert!((world.stats.commission_wages - BUILDER_WAGE).abs() < 1e-6);
    }

    #[test]
    fn monthly_commissions_complete_through_the_full_tech_stage() {
        let mut world = test_world();
        let payer = world.tribe.members[0];
        let builder = world.tribe.members[1];
        let child = child(&mut world, payer, ages::BIRTH);
        world.sim_mut(payer).patron = Some(builder);
        world.sim_mut(builder).knows = Tech::Clothing.bit();
        world.sim_mut(builder).traits.set(Trait::Inventiveness, 0.0);
        let mut completed = false;

        for _ in 0..200 {
            world.sim_mut(payer).knows = 0;
            world.sim_mut(payer).store = 2.0;
            world.sim_mut(builder).goods[Artifact::Clothing as usize] = 1;
            world.sim_mut(builder).starvation = -1.0;
            world.sim_mut(builder).tinkering = false;
            world.sim_mut(child).goods[Artifact::Clothing as usize] = 0;
            let before = world.stats.commissions;

            tech_stage(&mut world);

            if world.stats.commissions > before && has(&world.sim(child).goods, Artifact::Clothing) {
                completed = true;
                break;
            }
        }

        assert!(completed, "the seeded retry loop never completed a commission");
        assert!((world.sim(payer).store - 1.5).abs() < 1e-6);
        assert_eq!(world.sim(builder).starvation, -1.0);
        assert!(world.sim(builder).tinkering);
        assert!(has(&world.sim(child).goods, Artifact::Clothing));
        assert_eq!(world.stats.goods_built, 0);
        assert_eq!(world.stats.commissions, 1);
        assert!((world.stats.commission_wages - BUILDER_WAGE).abs() < 1e-6);
    }

    #[test]
    fn wearing_a_good_counts_the_lost_unit() {
        let mut world = test_world();
        let id = world.tribe.members[0];
        world.sim_mut(id).goods[Artifact::SpearThrower as usize] = 1;
        wear_one(&mut world, id, Artifact::SpearThrower);
        assert!(!has(&world.sim(id).goods, Artifact::SpearThrower));
        assert_eq!(world.stats.goods_worn, 1);
        assert!((Artifact::SpearThrower.wear() - 1.0 / 72.0).abs() < 1e-12);
        assert!((Artifact::Clothing.wear() - 1.0 / 36.0).abs() < 1e-12);
    }

    #[test]
    fn a_month_spent_tinkering_cannot_also_craft() {
        let mut world = test_world();
        let id = world.tribe.members[0];
        world.sim_mut(id).traits.set(Trait::Inventiveness, 100.0);
        for _ in 0..60 {
            world.sim_mut(id).starvation = -1.0;
            tech_stage(&mut world);
            if world.stats.tinkering > 0 {
                break;
            }
        }
        assert_eq!(world.stats.tinkering, 1);
        assert_eq!(world.stats.goods_built, 0);
        assert!(world.sim(id).tinkering);
    }

    #[test]
    fn someone_who_knows_everything_stops_tinkering() {
        let mut world = test_world();
        let id = world.tribe.members[0];
        world.sim_mut(id).knows = Tech::ALL.iter().fold(0, |k, t| k | t.bit());
        world.sim_mut(id).traits.set(Trait::Inventiveness, 100.0);
        for _ in 0..60 {
            world.sim_mut(id).starvation = -1.0;
            tech_stage(&mut world);
        }
        assert_eq!(world.stats.tinkering, 0);
    }

    #[test]
    fn food_keeps_longer_the_more_of_the_tribe_can_smoke_it() {
        let stored = |knowers: usize| {
            let mut world = test_world();
            let m = world.tribe.members.clone();
            for &id in &m {
                world.sim_mut(id).starvation = -1.0;
            }
            for &id in &m[..knowers] {
                world.sim_mut(id).knows |= Tech::Smoking.bit();
            }
            world.sim_mut(m[0]).store = 1000.0;
            crate::food::food_stage(&mut world);
            world.sim(m[0]).store
        };
        let all = test_world().tribe.members.len();
        assert!(stored(1) > stored(0), "one knower helps everyone a little");
        assert!(stored(all) > stored(1));
    }

    #[test]
    fn skilled_hands_earn_more_and_skilled_healers_save_more() {
        let mut w = test_world();
        w.cfg.skills = true;
        let (payer, maker) = (extra(&mut w, ages::ADULT), extra(&mut w, ages::ADULT));
        let mut earns = |skill: f32| {
            w.sim_mut(payer).store = 5.0;
            w.sim_mut(maker).starvation = 0.0;
            w.sim_mut(maker).skills[skills::CRAFTING] = skill;
            commission(&mut w, payer, maker, payer, Artifact::Bow);
            assert_eq!(w.sim(payer).store, 5.0 - COMMISSION_PRICE);
            -w.sim(maker).starvation
        };
        assert!(earns(0.9) > 1.3 * earns(0.0));
        let mut left = |skill: f32| {
            w.sim_mut(maker).skills[skills::HEALING] = skill;
            healed(&w, Some(maker), 0.75)
        };
        assert!(left(0.8) < 0.7 && left(0.0) > 0.75 && left(0.0) < 1.0);
        assert_eq!(healed(&w, None, 0.75), 1.0);
    }

    #[test]
    fn wool_makes_warmer_clothes_for_the_household_and_for_sale() {
        let mut w = test_world();
        let adults: Vec<SimId> = w.tribe.members.iter().copied().filter(|&id| w.sim(id).is_adult() && w.sim(id).partner.is_none()).collect();
        let (herder, friend) = (adults[0], adults[1]);
        w.sim_mut(herder).knows = with(&[Tech::Cordage, Tech::Husbandry]);
        w.sim_mut(herder).children.clear();
        assert_eq!(woollens(&w, herder), None, "no wool");
        w.sim_mut(herder).wool = 2.5;
        assert_eq!(woollens(&w, herder), Some((herder, Artifact::Woollens)));
        let hungry = w.sim(herder).starvation;
        build(&mut w, herder, herder, Artifact::Woollens);
        assert_eq!((w.sim(herder).wool, w.sim(herder).starvation), (1.5, hungry), "wool is all it takes");
        assert_eq!(woollens(&w, herder), None, "everyone is dressed");
        assert!(!lacks(&w, &w.sim(herder).goods, Artifact::Clothing) && warmth(&w.sim(herder).goods) < CLOTHING_NEED);
        w.sim_mut(friend).patron = Some(herder);
        w.sim_mut(herder).tinkering = false;
        assert_eq!(commission_builder(&w, friend, friend, Artifact::Woollens, Knowledge::MAX, &Clients::of_tribe(&w)), Some(herder));
        w.sim_mut(friend).store = 1.0;
        let before = w.sim(herder).store;
        commission(&mut w, friend, herder, friend, Artifact::Woollens);
        assert!(has(&w.sim(friend).goods, Artifact::Woollens) && w.sim(herder).store > before);
        assert_eq!(commission_builder(&w, friend, friend, Artifact::Woollens, Knowledge::MAX, &Clients::of_tribe(&w)), None, "the wool is used up");
    }

    // ---- The advanced techniques ----

    use crate::belief::{self, Monument};
    use crate::exchange::{self, Gift};
    use crate::tribute::{self, Allies};
    use crate::urban::Tier;
    use crate::world::Config;
    use crate::{disease, farm, food, rest};

    const HOME: usize = 5;

    /// Some well-fed grown-ups with no ties, all camped on one parcel of the
    /// whole land, which is theirs. Next to nothing but the advanced techniques
    /// is switched on.
    fn late(n: u32) -> (World, Vec<SimId>) {
        let cfg = Config { advanced_tech: true, starting_population: n, spoilage: 0.05, ..test_world().cfg };
        let mut w = World::new(cfg, 5);
        w.tribes[0].cells = (0..w.land.len()).collect();
        w.land.owner.fill(w.tribes[0].id);
        w.land.fertility.fill(1.0);
        w.land.weather.fill(1.0);
        w.activate(0);
        w.tribe.customs = [0.5; culture::COUNT];
        let m = w.tribe.members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            Trait::ALL.into_iter().for_each(|t| s.traits.set(t, 50.0));
            s.traits.set(Trait::Inventiveness, 0.0);
            (s.partner, s.patron, s.mother, s.father) = (None, None, None, None);
            (s.camp, s.age, s.starvation, s.foraged, s.brought) = (HOME, 300, -1.0, 3.0, 0.1);
        }
        (w, m)
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3 * b.abs().max(1.0)
    }

    #[test]
    fn advanced_techniques_come_after_the_others_and_build_on_them() {
        let advanced: Vec<Tech> = Tech::ALL.into_iter().filter(|t| t.is_advanced()).collect();
        assert_eq!(advanced, [&Tech::ALL[18..Tech::Boats as usize], &[Tech::WaterMill]].concat());
        let names = ["pottery", "irrigation", "plow", "masonry", "wheel", "calendar", "physic", "ironworking", "water mill"];
        assert_eq!(advanced.iter().map(|t| t.name()).collect::<Vec<_>>(), names);
        assert_eq!(advanced.iter().map(|t| t.ease()).collect::<Vec<_>>(), [1.2, 0.8, 0.6, 0.8, 0.8, 0.6, 0.6, 0.4, 0.6]);
        for (i, t) in Tech::ALL.into_iter().enumerate() {
            assert_eq!(t as usize, i);
            assert!(!t.is_advanced() || !t.is_war_tech() && !t.requires().is_empty() && (t == Tech::WaterMill || t.requires().iter().all(|r| !r.is_advanced())));
        }
        assert!(can_learn(with(&[Tech::GrindingStone, Tech::Fire]), Tech::Pottery));
        assert!(!can_learn(with(&[Tech::Cultivation]), Tech::Plow));
    }

    /// So inventive that something comes of it often enough to count.
    const GENIUS: f64 = 30.0;

    #[test]
    fn towns_think_about_advanced_techniques_more_but_get_no_further_with_each_thought() {
        // Nothing but pottery is left to find.
        let known = with(&Tech::ALL) & !Tech::Pottery.bit();
        let found = |tier| {
            let (mut w, m) = late(40);
            (w.cfg.camps, w.cfg.urbanisation, w.land.tier[HOME]) = (true, true, tier);
            for _ in 0..2000 {
                for &id in &m {
                    ponder_advanced(&mut w, id, GENIUS, GENIUS);
                    let s = w.sim_mut(id);
                    assert_eq!(s.tinkering, knows(s.knows, Tech::Pottery), "it takes up the month only if something comes of it");
                    (s.knows, s.starvation, s.tinkering) = (known, -1.0, false);
                }
            }
            (tinker_chance_of(&w, m[0], 0.5), w.stats.inventions[Tech::Pottery as usize] as f64)
        };
        let [camp, village, town] = [Tier::Camp, Tier::Village, Tier::Town].map(found);
        assert!((village.0 / camp.0 - 1.4).abs() < 1e-9 && (town.0 / camp.0 - 2.0).abs() < 1e-9, "{camp:?} {village:?} {town:?}");
        assert!([village, town].iter().all(|t| (0.9..1.1).contains(&(t.1 / camp.1))) && camp.1 > 1000.0, "{camp:?} {village:?} {town:?}");
    }

    #[test]
    fn techniques_with_their_own_rolls_are_as_likely_as_if_picked_from_among_all() {
        // Pottery and the wheel are open to them, and nothing else advanced.
        let known = with(&[Tech::Cordage, Tech::GrindingStone, Tech::Fire]);
        let tries = 80_000;
        let found = |t: Tech, others: usize| {
            let (mut w, m) = late(1);
            for _ in 0..tries {
                w.sim_mut(m[0]).knows = known;
                match t {
                    Tech::Sanitation => work_out_drains(&mut w, m[0], GENIUS, others),
                    _ => _ = work_out_advanced(&mut w, m[0], GENIUS, others),
                }
            }
            w.stats.inventions[t as usize] as f64 / tries as f64 / invention_chance(GENIUS, t)
        };
        for (t, others, share) in [
            (Tech::Pottery, 0, 1.0 / 2.0),
            (Tech::Pottery, 6, 1.0 / 8.0),
            (Tech::Wheel, 0, 1.0 / 2.0),
            (Tech::Wheel, 6, 1.0 / 8.0),
            (Tech::Sanitation, 1, 1.0),
            (Tech::Sanitation, 5, 1.0 / 5.0),
        ] {
            let was = found(t, others);
            assert!((0.8..1.2).contains(&(was / share)), "{} among {others}: {was} for {share}", t.name());
        }
    }

    #[test]
    fn writing_is_worked_out_less_often_the_more_else_there_is_to_work_out() {
        // With this many others left to find, by the usual ways.
        let found = |others: &[Tech]| {
            let (mut w, m) = late(40);
            (w.cfg.writing, w.cfg.specialists, w.cfg.advanced_tech) = (true, true, false);
            (w.tribe.chiefdom, w.tribe.chief) = (true, Some(m[0]));
            let known = with(&Tech::ALL) & !Tech::Writing.bit() & !with(others);
            for _ in 0..1000 {
                for &id in &m {
                    let s = w.sim_mut(id);
                    (s.knows, s.starvation) = (known, -1.0);
                    // Each keeps to themself, so only finds count.
                    [Trait::Generosity, Trait::KinPreference, Trait::Loyalty].into_iter().for_each(|t| s.traits.set(t, 0.0));
                    s.traits.set(Trait::Inventiveness, 100.0 * GENIUS as f32);
                    s.traits.set(Trait::Intelligence, 100.0 * GENIUS as f32);
                }
                tech_stage(&mut w);
            }
            w.stats.inventions[Tech::Writing as usize] as f64
        };
        let (one, four) = (found(&[Tech::Smoking]), found(&[Tech::Smoking, Tech::Herbalism, Tech::Nets, Tech::Bow]));
        assert!(one > 500.0 && (3.2..4.8).contains(&(one / four)), "{one} {four}");
    }

    #[test]
    fn thinking_about_advanced_techniques_leaves_the_other_odds_alone() {
        let all = with(&Tech::ALL);
        let base = Tech::ALL.into_iter().filter(|t| !t.is_advanced()).fold(0, |k, t| k | t.bit());
        // Much still to work out, and then nothing but the advanced techniques.
        for known in [with(&[Tech::Cordage, Tech::GrindingStone, Tech::Fire]), base] {
            let run = |on: bool, known: Knowledge, starvation: f32| {
                let (mut w, m) = late(6);
                w.cfg.advanced_tech = on;
                for _ in 0..300 {
                    for &id in &m {
                        (w.sim_mut(id).knows, w.sim_mut(id).starvation) = (known, starvation);
                        w.sim_mut(id).traits.set(Trait::Inventiveness, 60.0);
                    }
                    tech_stage(&mut w);
                }
                assert_eq!(w.stats.inventions[Tech::Pottery as usize..Tech::Boats as usize], [0; 8], "or it would be no fair comparison");
                w
            };
            let (on, off) = (run(true, known, -1.0), run(false, known, -1.0));
            assert_eq!((&on.rng, on.stats.tinkering, on.stats.goods_built), (&off.rng, off.stats.tinkering, off.stats.goods_built));
            assert_eq!((&on.herd_rng, &on.writing_rng, &on.urban_rng), (&off.herd_rng, &off.writing_rng, &off.urban_rng));
            assert_ne!(on.advanced_rng, off.advanced_rng, "but they were thought of");
            assert_eq!(off.advanced_rng, World::new(off.cfg.clone(), 5).advanced_rng);
            // The hungry have no mind for it, and nobody pays them to.
            if known == base {
                assert_eq!(run(true, known, 0.5).advanced_rng, off.advanced_rng);
            }
        }
        let (mut w, m) = late(1);
        w.sim_mut(m[0]).knows = all;
        assert!(!work_out_advanced(&mut w, m[0], 1.0, 0), "nothing left");
    }

    /// Share of each kind of store lost in a month: of what the heads of
    /// households keep, and of grain, where `n` of six know `known`.
    fn spoilt(n: usize, known: Knowledge, change: &dyn Fn(&mut World)) -> (f32, f32) {
        let (mut w, m) = late(6);
        change(&mut w);
        for (i, &id) in m.iter().enumerate() {
            let s = w.sim_mut(id);
            (s.knows, s.grain) = (if i < n { known } else { 0 }, 100.0);
        }
        let eaten = farm::rations(&mut w, &m)[0];
        let grain = (100.0 - eaten - w.sim(m[0]).grain) / (100.0 - eaten);
        for &id in &m {
            (w.sim_mut(id).grain, w.sim_mut(id).store) = (0.0, 1e5);
        }
        food::food_stage(&mut w);
        let store = m.iter().map(|&id| w.sim(id).store).sum::<f32>();
        // What they gathered this month is next to nothing.
        (1.0 - store / 6e5, grain)
    }

    #[test]
    fn pottery_keeps_stores_and_grain() {
        let pots = with(&[Tech::Pottery]);
        let near = |a: (f32, f32), b: (f32, f32)| assert!((a.0 - b.0).abs() < 2e-4 && (a.1 - b.1).abs() < 2e-4, "{a:?} {b:?}");
        near(spoilt(0, pots, &|_| ()), (0.05, 0.05));
        near(spoilt(6, pots, &|_| ()), (0.05 * 0.7, 0.05 * 0.7));
        near(spoilt(3, pots, &|_| ()), (0.05 * 0.85, 0.05 * 0.7));
        near(spoilt(6, pots | with(&[Tech::Granary, Tech::Smoking]), &|_| ()), (0.025 * 0.7, 0.01 * 0.7));
        let town = |w: &mut World| (w.cfg.camps, w.cfg.urbanisation, w.land.tier[HOME]) = (true, true, Tier::Town);
        near(spoilt(6, pots, &town), (0.05 * 0.75 * 0.7, 0.05 * 0.65 * 0.7));
        near(spoilt(6, pots, &|w| w.cfg.advanced_tech = false), (0.05, 0.05));
    }

    fn sown(plots: u32) -> farm::Field {
        farm::Field { cell: HOME, plots, sown: Some(0), growth: 0.0, seed: 1.0, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() }
    }

    /// How far a crop comes in a month, and what a household reckons a plot yields.
    fn growth(known: &[Tech], weather: f32, on: bool) -> (f32, f32) {
        let (mut w, m) = late(1);
        w.cfg.advanced_tech = on;
        w.land.weather.fill(weather);
        w.sim_mut(m[0]).knows = with(known);
        w.sim_mut(m[0]).fields = vec![sown(1)];
        let plan = |seed: f32| farm::crop_on(&w, &m, seed, HOME, 0.6);
        // Seed for the next year comes off either.
        let expected = plan(1.0) - plan(0.5);
        farm::farm_stage(&mut w);
        (w.sim(m[0]).fields[0].growth, expected)
    }

    #[test]
    fn irrigation_yields_more_and_cushions_drought() {
        let by = |weather, on| {
            let (with, without) = (growth(&[Tech::Irrigation], weather, on), growth(&[], weather, on));
            (with.0 / without.0, with.1 / without.1)
        };
        let (usual, wet, dry) = (by(1.0, true), by(1.2, true), by(0.6, true));
        assert!(close(usual.0, 1.1) && close(wet.0, 1.1), "{usual:?} {wet:?}");
        // Rain at 0.6 leaves 0.4 of a crop, or 0.76 where only 0.4 of the lack is felt.
        assert!(close(dry.0, 1.1 * 0.76 / 0.4), "{dry:?}");
        assert!([usual, wet, dry].iter().all(|x| close(x.1, 1.1)), "and people reckon with it");
        assert_eq!(by(0.6, false), (1.0, 1.0));
    }

    #[test]
    fn a_plow_needs_cattle_and_lets_a_household_work_more_land() {
        let farmer = |plow: bool, herd: herds::Herd, on: bool| {
            let (mut w, m) = late(1);
            w.cfg.advanced_tech = on;
            let s = w.sim_mut(m[0]);
            (s.knows, s.herd) = (with(&[Tech::GrindingStone, Tech::Cultivation]) | if plow { Tech::Plow.bit() } else { 0 }, herd);
            (s.grain, s.seed) = (10.0, 0.35);
            let wants = farm::short_of(&mut w, m[0], &sown(1));
            w.sim_mut(m[0]).fields = vec![sown(3)];
            farm::farm_stage(&mut w);
            (farm::plot_labour(&w, &m), wants, w.sim(m[0]).farming)
        };
        let (plowed, by_hand) = (farmer(true, [0.0, 1.0, 0.0], true), farmer(false, [0.0, 1.0, 0.0], true));
        assert_eq!((plowed.0, plowed.1), (0.15, 5));
        assert_eq!((by_hand.0, by_hand.1), (0.25, 3));
        assert!(close(plowed.2 / by_hand.2, 0.6), "{plowed:?} {by_hand:?}");
        for (plow, herd, on) in [(true, [0.0, 0.0, 0.0], true), (true, [9.0, 0.9, 0.0], true), (true, [0.0, 5.0, 0.0], false)] {
            assert_eq!(farmer(plow, herd, on).0, 0.25, "{herd:?}");
        }
        // One of a couple may know how and the other keep the cattle.
        let (mut w, m) = late(2);
        w.sim_mut(m[0]).knows = with(&[Tech::Plow]);
        w.sim_mut(m[1]).herd = [0.0, 2.0, 0.0];
        assert_eq!([farm::plot_labour(&w, &m), farm::plot_labour(&w, &m[..1])], [0.15, 0.25]);
    }

    /// A place where people build walls, drains and monuments.
    fn builders(mason: bool, on: bool) -> (World, Vec<SimId>) {
        let (mut w, m) = late(4);
        (w.cfg.camps, w.cfg.war_prep, w.cfg.urbanisation, w.cfg.belief, w.cfg.advanced_tech) = (true, true, true, true, on);
        w.land.tier[HOME] = Tier::Town;
        w.tribe.faith = 1;
        w.tribe.customs[culture::FAITH] = 1.0;
        for &id in &m {
            w.sim_mut(id).faith = 1;
            w.sim_mut(id).norms[culture::FAITH] = 1.0;
        }
        w.sim_mut(m[0]).knows = with(&[Tech::Fortification, Tech::Sanitation]) | if mason { Tech::Masonry.bit() } else { 0 };
        (w, m)
    }

    #[test]
    fn masons_build_faster_and_what_they_built_lasts() {
        let built = |mason, on| {
            let (mut w, m) = builders(mason, on);
            let site = belief::site(&w).expect("a devout people");
            belief::build(&mut w, m[0], 0.5, site);
            urban::build(&mut w, m[0], 0.5);
            w.cfg.belief = false;
            w.cfg.urbanisation = false;
            w.sim_mut(m[0]).starvation = -1.0;
            rest::spend_free_time(&mut w, &m, &[0.5, 1.0, 1.0, 1.0]);
            [w.land.fort[HOME], w.land.monument[HOME].unwrap().progress, w.land.sanitation[HOME]]
        };
        let (mason, plain) = (built(true, true), built(false, true));
        for k in 0..3 {
            assert!(plain[k] > 0.0 && close(mason[k] / plain[k], 1.5), "{mason:?} {plain:?}");
        }
        assert_eq!(built(true, false), plain);
        // A whole wall takes them less time, and is no higher.
        let whole = |mason| {
            let (mut w, m) = builders(mason, true);
            (w.cfg.belief, w.cfg.urbanisation) = (false, false);
            for _ in 0..40 {
                w.sim_mut(m[0]).starvation = -1.0;
                rest::spend_free_time(&mut w, &m, &[0.2, 1.0, 1.0, 1.0]);
            }
            assert!(close(w.land.fort[HOME], 1.0));
            w.stats.fort_time as f32
        };
        assert!(close(whole(true) * 1.5, whole(false)));

        let lost = |mason, on| {
            let (mut w, _) = builders(mason, on);
            // Another people's monument, that nobody here looks after.
            let left = Monument { faith: 2, progress: 0.8, raised: true };
            (w.land.fort[HOME], w.land.sanitation[HOME], w.land.monument[HOME]) = (0.8, 0.8, Some(left));
            camp::camp_stage(&mut w);
            w.activate(0);
            belief::month(&mut w);
            urban::month(&mut w);
            [w.land.fort[HOME], w.land.monument[HOME].unwrap().progress, w.land.sanitation[HOME]].map(|x| 0.8 - x)
        };
        let (mason, plain) = (lost(true, true), lost(false, true));
        for k in 0..3 {
            assert!(plain[k] > 0.0 && (mason[k] / plain[k] - 0.5).abs() < 1e-2, "{mason:?} {plain:?}");
        }
        assert_eq!(lost(true, false), plain);
    }

    #[test]
    fn carts_carry_more_and_lose_less_on_the_way() {
        let (mut w, m) = late(1);
        w.sim_mut(m[0]).store = 5.0;
        let mut over = |known, on| {
            (w.sim_mut(m[0]).knows, w.cfg.advanced_tech) = (known, on);
            camp::overloaded(&w, &m)
        };
        let wheel = with(&[Tech::Wheel]);
        assert!(close(over(0, true), 5.0 / 3.0 - 1.0) && close(over(wheel, true), 5.0 / 4.5 - 1.0) && close(over(wheel, false), 5.0 / 3.0 - 1.0));

        // Two peoples, one with carts: what arrives of tribute, of spoils and of a gift.
        let arrives = |known, on| {
            let cfg = Config { founding_tribes: 2, starting_population: 6, advanced_tech: on, ..test_world().cfg };
            let mut w = World::new(cfg, 5);
            for s in &mut w.sims {
                (s.store, s.starvation, s.patron, s.age) = (0.0, 0.0, None, 300);
            }
            let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
            w.sim_mut(b[1]).knows = known;
            (w.tribes[0].chief, w.tribes[1].chief) = (Some(a[0]), Some(b[0]));
            w.sim_mut(b[0]).store = 100.0;
            tribute::pay(&mut w, 1, 0);
            let tribute = w.sim(a[0]).store / (100.0 - w.sim(b[0]).store);

            (w.sim_mut(a[0]).store, w.sim_mut(b[0]).store) = (100.0, 0.0);
            let fighters = b[2..5].to_vec();
            let allies = [Allies { tribe: w.tribes[1].id, fighters }];
            tribute::share_spoils(&mut w, 0, &allies, 6);
            let spoils = w.sim(b[0]).store / (100.0 - w.sim(a[0]).store);

            // Now whoever has the cart is the one asked for help.
            let (hungry, host) = (a[2], b[1]);
            w.sim_mut(hungry).gift_partners = vec![Gift { partner: host, balance: 0.0 }];
            w.sim_mut(host).gift_partners = vec![Gift { partner: hungry, balance: 0.0 }];
            w.sim_mut(host).traits.set(Trait::Generosity, 100.0);
            (w.sim_mut(hungry).starvation, w.sim_mut(host).starvation) = (1.5, -1.0);
            exchange::exchange_stage(&mut w);
            [tribute, spoils, (1.5 - w.sim(hungry).starvation) / (w.sim(host).starvation + 1.0)].map(|x| 1.0 - x)
        };
        let (carts, none) = (arrives(wheel, true), arrives(0, true));
        assert!((none[0] - 0.1).abs() < 1e-4 && (none[1] - 0.1).abs() < 1e-4 && none[2] > 0.04, "{none:?}");
        for k in 0..3 {
            assert!((carts[k] / none[k] - 0.5).abs() < 1e-2, "{carts:?} {none:?}");
        }
        assert_eq!(arrives(wheel, false), none);
    }

    #[test]
    fn a_calendar_times_the_sowing_and_the_rites() {
        let (dated, plain) = (growth(&[Tech::Calendar], 0.8, true), growth(&[], 0.8, true));
        assert!(close(dated.0 / plain.0, 1.1) && close(dated.1 / plain.1, 1.1), "{dated:?} {plain:?}");
        assert!(close(growth(&[Tech::Calendar, Tech::Irrigation], 1.0, true).0 / growth(&[], 1.0, true).0, 1.21));
        assert_eq!(growth(&[Tech::Calendar], 0.8, false), plain);

        let bound = |known, on, rite| {
            let (mut w, m) = late(4);
            (w.cfg.belief, w.cfg.advanced_tech, w.tribe.faith) = (true, on, 1);
            m.iter().for_each(|&id| w.sim_mut(id).faith = 1);
            if rite {
                (w.tribe.rite_until, w.tribe.rite_faith) = (w.month + 1, 1);
            }
            w.sim_mut(m[2]).knows = known;
            belief::bonds(&w, &m)
        };
        let calendar = with(&[Tech::Calendar]);
        assert!(bound(0, true, true) > 0.0 && close(bound(calendar, true, true) / bound(0, true, true), 1.25));
        assert_eq!(bound(calendar, false, true), bound(0, true, true));
        assert_eq!(bound(calendar, true, false), 0.0, "without rites it does nothing for them");
    }

    #[test]
    fn physicians_save_more_and_are_sent_for_first() {
        let herbs = with(&[Tech::Herbalism]);
        let physic = herbs | with(&[Tech::Physic]);
        let (mut w, m) = late(3);
        let (patient, partner, mother) = (m[0], m[1], m[2]);
        w.sim_mut(partner).knows = physic;
        let danger = |w: &World, healer| disease::danger(w, w.sim(patient), 0.1, healer);
        let (none, cared) = (danger(&w, None), danger(&w, Some(partner)));
        assert!(close(cared / none, 0.55), "{cared} {none}");
        w.cfg.advanced_tech = false;
        assert!(close(danger(&w, Some(partner)) / none, 0.75));

        // However good the herbalist is.
        w.cfg.skills = true;
        w.sim_mut(mother).knows = herbs;
        w.sim_mut(mother).skills[skills::HEALING] = 0.9;
        (w.sim_mut(patient).partner, w.sim_mut(patient).mother) = (Some(partner), Some(mother));
        assert_eq!(healer_near(&w, w.sim(patient)), Some(mother));
        w.cfg.advanced_tech = true;
        assert_eq!(healer_near(&w, w.sim(patient)), Some(partner));
        w.sim_mut(partner).alive = false;
        assert_eq!(healer_near(&w, w.sim(patient)), Some(mother));

        // Someone who knows only herbs sends for a physician in their camp, for a fee.
        let paid = |own: Knowledge, theirs: Knowledge, on: bool, skills: bool| {
            let (mut w, m) = late(3);
            (w.cfg.advanced_tech, w.cfg.skills) = (on, skills);
            (w.sim_mut(m[0]).knows, w.sim_mut(m[1]).knows, w.sim_mut(m[0]).store) = (own, theirs, 1.0);
            // Sickness goes around once every tribe has had its month.
            w.activate(0);
            disease::fall_ill(&mut w, m[0], 0.0, crate::sim::DeathCause::Sickness);
            assert_eq!(w.sim(m[0]).store < 1.0, w.stats.healers_paid == 1);
            w.stats.healers_paid
        };
        assert_eq!(paid(herbs, physic, true, true), 1);
        assert_eq!([paid(herbs, herbs, true, true), paid(physic, physic, true, true)], [0, 0], "no need");
        assert_eq!([paid(herbs, physic, false, true), paid(herbs, physic, true, false)], [0, 0]);
        assert_eq!([paid(0, physic, true, true), paid(0, herbs, true, true), paid(0, physic, false, true)], [1, 1, 1], "as ever");
    }

    #[test]
    fn iron_takes_the_place_of_bronze() {
        let smith = with(&[Tech::BronzeWeapon, Tech::Ironworking]);
        let w = late(1).0;
        let mut goods = [0; Artifact::COUNT];
        goods[Artifact::BronzeWeapon as usize] = 1;
        assert_eq!(combat_bonus(&w, smith, &goods), 1.5);
        goods[Artifact::IronWeapon as usize] = 1;
        assert_eq!(combat_bonus(&w, smith, &goods), 1.75, "never both at once");
        assert_eq!(combat_bonus(&w, 0, &goods), 1.75, "it cuts as well for those who never saw a forge");
        assert!(!lacks(&w, &goods, Artifact::BronzeWeapon));
        let iron = Artifact::IronWeapon;
        assert_eq!((iron.work_cost(&w), iron.food_cost(&w), iron.wear(), iron.is_heavy()), (5.0, 1.9, 1.0 / 180.0, true));

        // Left to themselves, those who know both make iron.
        let work = [0.2, 1.0, 1.0];
        let make = |bronze_begun: f32, holds_iron: bool, war_prep: bool| {
            let (mut w, m) = late(3);
            w.cfg.war_prep = war_prep;
            w.sim_mut(m[0]).knows = smith;
            w.sim_mut(m[0]).goods[Artifact::IronWeapon as usize] = holds_iron as u8;
            if bronze_begun > 0.0 {
                let begun = crate::sim::Project { artifact: Artifact::BronzeWeapon, progress: bronze_begun, recipient: m[0], payer: None };
                w.sim_mut(m[0]).project = Some(begun);
            }
            for _ in 0..6 {
                w.sim_mut(m[0]).starvation = -1.0;
                rest::spend_free_time(&mut w, &m, &work);
            }
            (w.stats.heavy_built, w.sim(m[0]).project.map(|p| p.artifact))
        };
        assert_eq!(make(0.0, false, true), ([0, 0, 0, 1], None));
        assert_eq!(make(3.5, false, true), ([0, 0, 1, 1], None), "bronze nearly done is finished first");
        assert_eq!(make(3.5, true, true), ([0; 4], None), "but not once they have iron");
        assert_eq!(make(0.0, false, false), ([0; 4], None));

        // Patrons order iron too, and bronze where nobody works iron.
        let ordered = |client: Knowledge, maker: Knowledge| {
            let (mut w, m) = late(3);
            w.cfg.war_prep = true;
            let (payer, client_id, builder) = (m[0], m[1], m[2]);
            (w.sim_mut(payer).store, w.sim_mut(client_id).patron, w.sim_mut(builder).patron) = (50.0, Some(payer), Some(payer));
            (w.sim_mut(client_id).knows, w.sim_mut(builder).knows) = (client, maker);
            w.sim_mut(builder).goods = [1; Artifact::COUNT];
            for _ in 0..200 {
                for &id in &m {
                    w.sim_mut(id).starvation = -1.0;
                }
                rest::spend_free_time(&mut w, &m, &[1.0, 1.0, 0.2]);
            }
            let has = |a: Artifact| w.sim(client_id).goods[a as usize];
            (has(Artifact::BronzeWeapon), has(Artifact::IronWeapon))
        };
        assert_eq!(ordered(smith, smith), (0, 1));
        assert_eq!(ordered(0, smith), (0, 1), "whether or not they know how it is made");
        assert_eq!(ordered(0, with(&[Tech::BronzeWeapon])), (1, 0));
        assert_eq!(ordered(0, 0), (0, 0));
    }

    #[test]
    fn iron_tools_speed_up_crafts_and_clearing() {
        let iron = with(&[Tech::Ironworking]);
        let made = |known: Knowledge, on: bool| {
            let (mut w, m) = late(6);
            (w.cfg.war_prep, w.cfg.advanced_tech) = (true, on);
            for _ in 0..3000 {
                for &id in &m {
                    let s = w.sim_mut(id);
                    (s.knows, s.goods, s.starvation) = (known | Tech::Nets.bit(), [0; Artifact::COUNT], -1.0);
                }
                tech_stage(&mut w);
            }
            let light = w.stats.goods_built as f32;
            w.sim_mut(m[0]).knows = known | Tech::Shield.bit();
            (w.sim_mut(m[0]).starvation, w.sim_mut(m[0]).tinkering) = (-1.0, false);
            rest::spend_free_time(&mut w, &m, &[0.5, 1.0, 1.0, 1.0, 1.0, 1.0]);
            (light, w.sim(m[0]).project.expect("not done yet").progress)
        };
        let (with_iron, without) = (made(iron, true), made(0, true));
        assert!((with_iron.0 / without.0 - 1.25).abs() < 0.07, "{with_iron:?} {without:?}");
        assert!(close(with_iron.1 / without.1, 1.25), "{with_iron:?} {without:?}");
        assert_eq!(made(iron, false), without);

        let cleared = |known: Knowledge, on: bool| {
            let (mut w, m) = late(1);
            w.cfg.advanced_tech = on;
            while !farm::before_sowing(&w) {
                w.month += 1;
            }
            let s = w.sim_mut(m[0]);
            (s.knows, s.grain, s.seed) = (known | with(&[Tech::GrindingStone, Tech::Cultivation]), 10.0, 0.35);
            farm::farm_stage(&mut w);
            w.sim(m[0]).fields.iter().map(|f| f.plots).sum::<u32>()
        };
        assert_eq!([cleared(0, true), cleared(iron, true), cleared(iron, false)], [2, 3, 2]);
    }

    #[test]
    fn switched_off_advanced_techniques_change_nothing() {
        // What these worlds came to before there were any (at 393bd48, inventing as rarely as now, with intelligence
        // in the place of food skill).
        // Taken again when faiths came to be reformed from within; without belief they had not changed.
        // Taken again when crime came to be rarer; without crime they had not changed.
        // Taken again when courts came to bring prestige and a second priest or scribe; without either they had not changed.
        for (seed, farming_tribes, was) in [(7, 0, 0xbed5_f009), (3, 4, 0x036f_17e5)] {
            let mut w = World::new(Config { years: 40, farming_tribes, advanced_tech: false, warbands: false, bondage: false, castes: false, tongues: false, trade: false, bandits: false, guilds: false, ..Config::flat().lawful() }, seed);
            let fresh = w.advanced_rng.clone();
            w.run();
            assert_eq!(w.fingerprint(), was, "seed {seed}: {:08x}", w.fingerprint());
            assert_eq!(w.advanced_rng, fresh, "no draws");
            assert!(w.sims.iter().all(|s| s.knows >> Tech::Pottery as u32 == 0 && !has(&s.goods, Artifact::IronWeapon)));
        }
    }

    #[test]
    fn a_world_is_the_same_until_someone_works_out_an_advanced_technique() {
        // Most worlds find none in their first century; this one does early on.
        let start = |advanced_tech| World::new(Config { years: 100, farming_tribes: 4, advanced_tech, ..Config::flat().lawful() }, 68);
        let (mut on, mut off) = (start(true), start(false));
        let found = |w: &World| w.stats.inventions[Tech::Pottery as usize..].iter().sum::<u32>();
        while found(&on) == 0 && on.month < 1200 {
            assert_eq!((on.fingerprint(), &on.rng), (off.fingerprint(), &off.rng), "month {}", on.month);
            on.step();
            off.step();
        }
        assert!(found(&on) > 0 && on.month > 12, "found in month {}", on.month);
    }

    #[test]
    fn intelligence_learns_and_inventiveness_invents() {
        let set = |w: &mut World, id: SimId, wits: f32, ideas: f32| {
            w.sim_mut(id).traits.set(Trait::Intelligence, wits);
            w.sim_mut(id).traits.set(Trait::Inventiveness, ideas);
        };
        // Picking up a technique.
        let shown = |wits: f32, ideas: f32| {
            let (mut w, m) = late(2);
            w.sim_mut(m[0]).traits.set(Trait::Generosity, 100.0);
            w.sim_mut(m[0]).traits.set(Trait::KinPreference, 0.0);
            set(&mut w, m[1], wits, ideas);
            (0..4000).filter(|_| show(&mut w, m[0], m[1], Tech::Cordage)).count() as f32 / 4000.0
        };
        assert!((shown(100.0, 0.0) - 0.8).abs() < 0.03 && (shown(0.0, 100.0) - 0.3).abs() < 0.03);

        let (mut w, m) = late(2);
        w.cfg.skills = true;
        let (clever, original) = (m[0], m[1]);
        set(&mut w, clever, 100.0, 0.0);
        set(&mut w, original, 0.0, 100.0);
        // Practice, foraging, plants before game, and letters.
        for id in [clever, original] {
            w.sim_mut(id).skills = [0.0; skills::COUNT];
            skills::practise(&mut w, id, skills::FARMING, 1.0);
        }
        assert!(close(w.sim(clever).skills[skills::FARMING], 3.0 * w.sim(original).skills[skills::FARMING]));
        assert!(w.sim(clever).effort(0.0) > 0.0 && w.sim(original).effort(0.0) == 0.0);
        assert!(wild::gathers(&w, clever) > wild::gathers(&w, original) + 0.1);
        assert!(close(writing::learning(w.sim(clever)) - writing::learning(w.sim(original)), 1.0 / 3.0));
        // But new things come to the inventive.
        assert!(tinker_chance_of(&w, original, 1.0) > 0.0 && invention_chance(0.0, Tech::Bow) == 0.0);
    }

    /// All that the learned crafts build on, and nothing learned.
    fn schooled() -> Knowledge {
        Tech::ALL.into_iter().filter(|t| !t.is_learned()).fold(0, |k, t| k | t.bit())
    }

    /// Some grown-ups with all the common techniques, who talk shop all day, the
    /// first of them a master of every learned craft, and their children.
    fn masters_and_children(castes: bool) -> (World, Vec<SimId>, Vec<SimId>) {
        let (mut w, m) = late(40);
        w.cfg.castes = castes;
        let children: Vec<SimId> = m.iter().map(|&p| child(&mut w, p, 100)).collect();
        for &id in m.iter().chain(&children) {
            w.sim_mut(id).knows = schooled();
            w.sim_mut(id).traits.set(Trait::Generosity, 100.0);
            w.sim_mut(id).traits.set(Trait::Inventiveness, 0.0);
        }
        w.sim_mut(m[0]).knows = with(&Tech::ALL);
        (w, m, children)
    }

    #[test]
    fn learned_crafts_pass_only_from_master_to_apprentice() {
        let run = |castes: bool, months: u32| {
            let (mut w, m, children) = masters_and_children(castes);
            // With all the time in the world to talk.
            w.cfg.war_prep = true;
            for _ in 0..months {
                m.iter().for_each(|&id| (w.sim_mut(id).starvation, w.sim_mut(id).free_time) = (-1.0, 1.0));
                tech_stage(&mut w);
            }
            (w, m, children)
        };
        let (w, m, children) = run(true, 480);
        let learned = |ids: &[SimId], t: Tech| ids.iter().filter(|&&id| knows(w.sim(id).knows, t)).count();
        for t in Tech::ALL.into_iter().filter(|t| t.is_learned()) {
            assert_eq!(learned(&m, t), CASTE_LEAST, "with no work for more, two master {}", t.name());
            assert_eq!(learned(&children, t), 0, "too young");
        }
        let crafts = Tech::ALL.into_iter().filter(|t| t.is_learned()).count() as u32;
        assert_eq!((w.stats.apprenticeships, w.stats.taught, w.stats.child_learned), (crafts, [0; 4], 0), "and nobody any other way");
        assert!(w.sim(m[0]).prestige > 0.0);

        // It takes a while to get beyond the first few they show.
        let (mut w, m, children) = run(false, 720);
        let able = m.iter().filter(|&&id| writing::literate(w.sim(id))).count();
        assert!(able > 20, "{able}");
        assert!(children.iter().any(|&id| writing::literate(w.sim(id))));
        assert_eq!(w.stats.apprenticeships, 0);
        assert_eq!(w.caste_rng, World::new(w.cfg.clone(), 5).caste_rng, "no draws");
        // Everything else spreads as it always did, castes or none.
        w.cfg.castes = true;
        assert!(guarded(&w) & schooled() == 0 && guarded(&w) | schooled() == with(&Tech::ALL));
    }

    #[test]
    fn masters_choose_their_own_the_great_and_the_clever() {
        let (mut w, m, children) = masters_and_children(true);
        let master = m[0];
        let everyone = w.tribe.members.clone();
        let pick = |w: &World, t: Tech| apprentice(w, &everyone, master, t);
        assert!(pick(&w, Tech::Writing).is_some(), "with nobody special about");
        w.sim_mut(m[5]).traits.set(Trait::Intelligence, 90.0);
        assert_eq!(pick(&w, Tech::Writing), Some(m[5]));
        // A chief, whose brother stands above a clever nobody.
        w.tribe.chief = Some(m[6]);
        w.sim_mut(m[6]).knows = with(&Tech::ALL);
        (w.sim_mut(m[6]).mother, w.sim_mut(m[7]).mother) = (Some(children[0]), Some(children[0]));
        assert_eq!(pick(&w, Tech::Writing), Some(m[7]));
        // Smiths learn metal and stone, scribes letters, and priests physic too.
        w.sim_mut(m[8]).role = Some(specialists::Role::Smith);
        w.sim_mut(m[9]).role = Some(specialists::Role::Scribe);
        w.sim_mut(m[8]).knows |= Tech::BronzeWeapon.bit();
        w.sim_mut(m[9]).knows |= Tech::Writing.bit();
        assert_eq!([Tech::Ironworking, Tech::Masonry, Tech::Calendar].map(|t| pick(&w, t)), [m[8], m[8], m[9]].map(Some));
        w.sim_mut(m[10]).role = Some(specialists::Role::Priest);
        assert_eq!(pick(&w, Tech::Writing), Some(m[10]));
        w.sim_mut(m[10]).knows |= Tech::Writing.bit();
        assert_eq!(pick(&w, Tech::Physic), Some(m[10]));
        // Before them all their own child, once old enough.
        assert_ne!(pick(&w, Tech::Writing), Some(children[0]));
        w.sim_mut(children[0]).age = 13 * 12;
        assert_eq!(pick(&w, Tech::Writing), Some(children[0]));
        w.sim_mut(children[0]).knows = 0;
        assert_ne!(pick(&w, Tech::Writing), Some(children[0]), "who has to know what it builds on");
        everyone.iter().filter(|&&id| id != master).for_each(|&id| w.sim_mut(id).knows = 0);
        assert_eq!(pick(&w, Tech::Writing), None);
    }

    #[test]
    fn the_old_train_a_successor_and_a_craft_dies_with_its_last_master() {
        let masters_after = |age: u32, bound: bool, hungry: bool| {
            let (mut w, m, _) = masters_and_children(true);
            for &id in &m[..2] {
                w.sim_mut(id).knows = with(&Tech::ALL);
                w.sim_mut(id).age = age;
            }
            for _ in 0..240 {
                for &id in &m[..2] {
                    w.sim_mut(id).starvation = if hungry { 0.0 } else { -1.0 };
                    w.sim_mut(id).bound_until = if bound { u32::MAX } else { 0 };
                }
                apprentice_stage(&mut w);
            }
            holders(&w, &m, Tech::Writing).1
        };
        assert_eq!(masters_after(25 * 12, false, false), 2, "there are enough");
        assert_eq!(masters_after(50 * 12, false, false), 3, "someone to follow them");
        assert_eq!([masters_after(50 * 12, true, false), masters_after(50 * 12, false, true)], [2, 2]);

        let (mut w, m, _) = masters_and_children(true);
        w.sim_mut(m[0]).alive = false;
        let fresh = w.caste_rng.clone();
        (0..100).for_each(|_| apprentice_stage(&mut w));
        assert!(w.stats.apprenticeships == 0 && w.caste_rng == fresh);
    }

    #[test]
    fn a_tribe_trains_as_many_masters_as_it_has_work_for() {
        let learned = [Tech::Writing, Tech::BronzeWeapon, Tech::Ironworking, Tech::Masonry, Tech::Physic, Tech::Calendar];
        let targets = |w: &World| learned.map(|t| caste_target(w, &w.tribe, t));
        // Never more than there are, nor fewer than a master and someone to follow them.
        assert_eq!([1, 2, 24, 79].map(|n| targets(&late(n).0)), [[1; 6], [2; 6], [2; 6], [2; 6]]);
        let (mut w, m) = late(200);
        assert_eq!(targets(&w), [2, 2, 2, 2, 4, 2], "a large people with nothing to write down has few who can");

        let serve = |w: &mut World, id: SimId, role: Role| (w.sim_mut(id).role, w.sim_mut(id).retainer_of) = (Some(role), Some(m[0]));
        serve(&mut w, m[1], Role::Smith);
        serve(&mut w, m[2], Role::Smith);
        serve(&mut w, m[3], Role::Fighter);
        assert_eq!(targets(&w), [2, 4, 4, 2, 4, 2]);
        serve(&mut w, m[4], Role::Scribe);
        assert_eq!(targets(&w), [3, 4, 4, 2, 4, 3]);
        serve(&mut w, m[5], Role::Priest);
        assert_eq!(targets(&w), [4, 4, 4, 2, 5, 4]);
        assert!((0.02..=0.05).contains(&(targets(&w)[0] as f32 / 200.0)));
        // One carried off does no work here.
        w.sim_mut(m[5]).bound_until = u32::MAX;
        assert_eq!(targets(&w), [3, 4, 4, 2, 4, 3]);

        // Titles, not land, make work for those who write.
        w.sim_mut(m[0]).fields = vec![sown(2 * PLOTS_A_CLERK as u32)];
        assert_eq!(targets(&w)[0], 3);
        w.sim_mut(m[0]).fields[0].titled = true;
        assert_eq!(targets(&w)[0], 5);
        // As do places to barter, and settlements for those who build.
        (w.cfg.camps, w.cfg.urbanisation, w.cfg.trade) = (true, true, true);
        let cells = w.tribe.cells[..4].to_vec();
        m.iter().enumerate().for_each(|(i, &id)| w.sim_mut(id).camp = cells[i % 4]);
        cells.iter().for_each(|&c| w.land.tier[c] = urban::Tier::Village);
        w.land.tier[cells[0]] = urban::Tier::Town;
        assert_eq!(targets(&w), [7, 4, 4, 6, 4, 3]);
        assert!(w.markets.is_empty(), "though none has been held yet this month");
        // However much there is to write, most people never learn.
        w.sim_mut(m[0]).fields[0].plots = 5000;
        assert_eq!(targets(&w)[0], 12);
    }

    #[test]
    fn peoples_who_value_invention_teach_sooner() {
        let lessons = |innovation: f32| {
            (0..40u64)
                .map(|seed| {
                    let (mut w, ..) = masters_and_children(true);
                    w.caste_rng = rand::SeedableRng::seed_from_u64(seed);
                    w.tribe.customs[culture::INNOVATION] = innovation;
                    (0..3).for_each(|_| apprentice_stage(&mut w));
                    w.stats.apprenticeships
                })
                .sum::<u32>()
        };
        let (old_ways, new_ways) = (lessons(0.0), lessons(1.0));
        assert!(new_ways as f32 > 1.15 * old_ways as f32, "{old_ways} then {new_ways}");
    }

    #[test]
    fn a_foreign_court_learns_a_craft_it_lacks() {
        let cfg = Config { castes: true, founding_tribes: 2, starting_population: 20, ..late(1).0.cfg };
        let mut w = World::new(cfg, 5);
        let theirs = w.tribes[1].members.clone();
        for &id in &theirs {
            w.sim_mut(id).traits.set(Trait::Intelligence, 20.0);
            w.sim_mut(id).patron = None;
        }
        let all = guarded(&w);
        assert_eq!(guarded_abroad(&w, 1, theirs[3]), all, "nobody in particular");
        w.sim_mut(theirs[3]).traits.set(Trait::Intelligence, 80.0);
        w.tribes[1].chief = Some(theirs[4]);
        assert_eq!([theirs[3], theirs[4]].map(|id| guarded_abroad(&w, 1, id)), [0, 0]);
        for &id in &theirs[..2] {
            w.sim_mut(id).knows = with(&[Tech::Writing]);
        }
        assert_eq!(guarded_abroad(&w, 1, theirs[3]), with(&[Tech::Writing]), "they have enough who can write");
        w.cfg.castes = false;
        assert_eq!(guarded_abroad(&w, 1, theirs[5]), 0);
    }

    #[test]
    fn a_whole_people_goes_by_what_its_masters_know() {
        // The second of four strangers is the master, and the first works alone.
        let harvest = |castes: bool, t: Tech| {
            let (mut w, m) = late(4);
            w.cfg.castes = castes;
            w.sim_mut(m[1]).knows = with(&[t]);
            w.sim_mut(m[0]).fields = vec![sown(1)];
            farm::farm_stage(&mut w);
            w.sim(m[0]).fields[0].growth
        };
        let plain = harvest(true, Tech::Cordage);
        assert!(close(harvest(true, Tech::Calendar) / plain, 1.1));
        assert_eq!([harvest(false, Tech::Calendar), harvest(true, Tech::Irrigation)], [plain; 2]);

        let cleared = |castes: bool| {
            let (mut w, m) = late(4);
            w.cfg.castes = castes;
            while !farm::before_sowing(&w) {
                w.month += 1;
            }
            w.sim_mut(m[1]).knows = with(&[Tech::Ironworking]);
            let s = w.sim_mut(m[0]);
            (s.knows, s.grain, s.seed) = (with(&[Tech::GrindingStone, Tech::Cultivation]), 10.0, 0.35);
            farm::farm_stage(&mut w);
            w.sim(m[0]).fields.iter().map(|f| f.plots).sum::<u32>()
        };
        assert_eq!([cleared(false), cleared(true)], [2, 3]);

        let paces = |castes: bool| {
            let (mut w, m) = builders(false, true);
            w.cfg.castes = castes;
            w.sim_mut(m[1]).knows = with(&[Tech::Masonry]);
            let site = belief::site(&w).expect("a devout people");
            belief::build(&mut w, m[0], 0.5, site);
            urban::build(&mut w, m[0], 0.5);
            (w.cfg.belief, w.cfg.urbanisation, w.sim_mut(m[0]).starvation) = (false, false, -1.0);
            rest::spend_free_time(&mut w, &m, &[0.5, 1.0, 1.0, 1.0]);
            [w.land.fort[HOME], w.land.monument[HOME].unwrap().progress, w.land.sanitation[HOME]]
        };
        let (directed, alone) = (paces(true), paces(false));
        for k in 0..3 {
            assert!(alone[k] > 0.0 && close(directed[k] / alone[k], 1.5), "{directed:?} {alone:?}");
        }
    }

    #[test]
    fn a_smith_arms_warriors_who_know_nothing_of_metal() {
        let (mut w, m) = late(4);
        (w.cfg.war_prep, w.cfg.specialists, w.tribe.chiefdom, w.tribe.chief) = (true, true, true, Some(m[0]));
        w.sim_mut(m[2]).patron = Some(m[0]);
        w.sim_mut(m[1]).knows = with(&[Tech::BronzeWeapon, Tech::Ironworking]);
        specialists::take_on(&mut w, m[0], m[1], specialists::Role::Smith);
        let before = w.sim(m[2]).combat_power(&w);
        for _ in 0..40 {
            w.sim_mut(m[0]).store = 50.0;
            m.iter().for_each(|&id| w.sim_mut(id).starvation = -1.0);
            rest::spend_free_time(&mut w, &m, &[1.0; 4]);
        }
        for id in [m[0], m[2]] {
            assert!(has(&w.sim(id).goods, Artifact::IronWeapon) && w.sim(id).knows == 0);
        }
        w.sim_mut(m[2]).skills[skills::FIGHTING] = 0.0;
        assert!(close(w.sim(m[2]).combat_power(&w) / before, 1.75));
    }

    /// Share of the grown-ups who can write, in a world of farmers where one of
    /// them learned how early on, some decades later.
    fn literacy(castes: bool) -> (World, f32) {
        let mut w = World::new(Config { farming_tribes: 4, castes, trade: false, bandits: false, guilds: false, ..Config::flat().lawful() }, 1);
        (0..120).for_each(|_| w.step());
        let big = w.landed().max_by_key(|t| t.members.len()).expect("someone is left");
        let first = big.members.iter().copied().find(|&id| {
            let s = w.sim(id);
            s.is_adult() && s.age < 30 * 12 && s.bond.is_none() && knows(s.knows, Tech::Granary)
        });
        w.sim_mut(first.expect("farmers store grain")).knows |= Tech::Writing.bit();
        (0..720).for_each(|_| w.step());
        let adults: Vec<_> = w.population().filter(|s| s.is_adult()).collect();
        let share = adults.iter().filter(|s| writing::literate(s)).count() as f32 / adults.len() as f32;
        (w, share)
    }

    #[test]
    fn few_can_write_where_letters_are_a_craft_and_most_where_they_are_not() {
        let ((few, some), (many, most)) = (literacy(true), literacy(false));
        assert!((0.02..0.10).contains(&some) && most > 0.7, "{some} {most}");
        assert!(few.stats.apprenticeships > 10 && many.stats.apprenticeships == 0);
        assert_eq!(many.caste_rng, World::new(many.cfg.clone(), 1).caste_rng, "no draws");
    }

    #[test]
    fn a_world_is_the_same_with_castes_until_someone_masters_a_learned_craft() {
        let start = |castes| World::new(Config { farming_tribes: 4, castes, ..Config::flat() }, 3);
        let (mut on, mut off) = (start(true), start(false));
        for _ in 0..360 {
            on.step();
            off.step();
        }
        assert!(on.sims.iter().all(|s| s.knows & with(&Tech::ALL) & !schooled() == 0), "or it would be no fair comparison");
        assert_eq!((on.fingerprint(), &on.rng, &on.caste_rng), (off.fingerprint(), &off.rng, &off.caste_rng));
    }

    #[test]
    fn water_mills_take_wheels_and_a_river_helps() {
        assert_eq!(Tech::WaterMill.requires(), [Tech::Wheel, Tech::GrindingStone]);
        assert!(!can_learn(with(&[Tech::GrindingStone]), Tech::WaterMill) && can_learn(with(&[Tech::Wheel, Tech::GrindingStone]), Tech::WaterMill));
        assert!(Tech::WaterMill.is_advanced() && !Tech::WaterMill.is_learned() && !Tech::WaterMill.is_war_tech());
        // Nothing else is left to work out.
        let known = with(&Tech::ALL) & !Tech::WaterMill.bit();
        let found = |terrain: bool, advanced: bool, river: bool| {
            let (mut w, m) = late(1);
            *w.land = crate::land::Land::on(4, 160.0, vec![crate::land::Terrain::Plains; 16], &mut w.terrain_rng.clone());
            (w.cfg.terrain, w.cfg.advanced_tech) = (terrain, advanced);
            if river {
                w.land.set_river_edge(HOME, HOME + 1);
            }
            let fresh = w.advanced_rng.clone();
            for _ in 0..40_000 {
                w.sim_mut(m[0]).knows = known;
                work_out_advanced(&mut w, m[0], GENIUS, 0);
            }
            assert_eq!(w.advanced_rng == fresh, !terrain || !advanced);
            w.stats.inventions[Tech::WaterMill as usize] as f64
        };
        assert_eq!((found(false, true, true), found(true, false, true)), (0.0, 0.0));
        let more = found(true, true, true) / found(true, true, false);
        assert!((1.35..1.65).contains(&more), "{more}");
    }

    #[test]
    fn ironworking_smiths_can_learn_bronze_armor_without_bronze_weapons() {
        assert!(!can_learn(with(&[Tech::Ironworking]), Tech::BronzeArmor));
        assert!(!can_learn(with(&[Tech::Armor]), Tech::BronzeArmor));
        assert!(can_learn(with(&[Tech::Armor, Tech::BronzeWeapon]), Tech::BronzeArmor));
        assert!(can_learn(with(&[Tech::Armor, Tech::Ironworking]), Tech::BronzeArmor));
        assert_eq!(Artifact::Mail.tech(), Tech::BronzeArmor);
        assert_eq!(Tech::BronzeArmor.era(), Era::Bronze);
    }
}
