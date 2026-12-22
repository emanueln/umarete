//! Technology: invention, crafting, use, and how knowledge spreads.
//!
//! Knowledge belongs to individuals, not tribes. Inventive sims spend time and
//! food tinkering for a very small chance of inventing something; whoever knows
//! a technique may build its products, and may teach it, depending on their
//! traits and who is asking. A technique that nobody alive knows is lost.

use crate::skills;
use crate::camp;
use crate::culture;
use crate::genes::Trait;
use crate::marriage;
use crate::sim::{Sim, SimId, ages};
use crate::social;
use crate::specialists;
use crate::urban;
use crate::wild;
use crate::world::World;
use crate::writing;
use rand::Rng;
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
}

impl Artifact {
    pub const COUNT: usize = 9;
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
        }
    }

    /// Food bonus from using this artifact, if its maker knows the craft.
    fn forage(self) -> f32 {
        match self {
            Artifact::SpearThrower => 1.06,
            Artifact::Bow => 1.08,
            Artifact::Nets => 1.08,
            Artifact::GrindingStone => 1.06,
            Artifact::Clothing | Artifact::Woollens | Artifact::Shield | Artifact::Armor | Artifact::BronzeWeapon => 1.0,
        }
    }

    /// Combat bonus from using this artifact, if its maker knows the craft.
    fn combat(self) -> f32 {
        match self {
            Artifact::SpearThrower => 1.1,
            Artifact::Bow => 1.15,
            Artifact::Shield => 1.2,
            Artifact::Armor => 1.3,
            Artifact::BronzeWeapon => 1.5,
            _ => 1.0,
        }
    }

    /// Monthly chance a unit wears out: tools last about six years,
    /// garments about three, shields and armor about ten, bronze weapons
    /// about fifteen.
    fn wear(self) -> f64 {
        match self {
            Artifact::Clothing | Artifact::Woollens => 1.0 / 36.0,
            Artifact::Shield | Artifact::Armor => 1.0 / 120.0,
            Artifact::BronzeWeapon => 1.0 / 180.0,
            _ => 1.0 / 72.0,
        }
    }

    /// Heavy war gear takes multiple months of free time and surplus food
    /// to build; ordinary tools are built in a single crafting month.
    pub fn is_heavy(self) -> bool {
        matches!(self, Artifact::Shield | Artifact::Armor | Artifact::BronzeWeapon)
    }

    /// Months of full-time free work required to build a heavy artifact.
    pub fn work_cost(self) -> f32 {
        match self {
            Artifact::Shield => 1.5,
            Artifact::Armor => 2.5,
            Artifact::BronzeWeapon => 4.0,
            _ => 0.0,
        }
    }

    /// Total food (materials and sustenance) consumed while building a heavy artifact.
    pub fn food_cost(self) -> f32 {
        match self {
            Artifact::Shield => 0.5,
            Artifact::Armor => 0.9,
            Artifact::BronzeWeapon => 1.5,
            _ => 0.0,
        }
    }
}

/// Whether a sim holds at least one of an artifact.
pub fn has(goods: &[u8; Artifact::COUNT], artifact: Artifact) -> bool {
    goods[artifact as usize] > 0
}

/// Whether someone could use an artifact they don't have. Woollens do for a
/// garment of hides, but are made only where there is wool (see `woollens`).
pub fn lacks(goods: &[u8; Artifact::COUNT], artifact: Artifact) -> bool {
    match artifact {
        Artifact::Woollens => false,
        Artifact::Clothing => !has(goods, Artifact::Clothing) && !has(goods, Artifact::Woollens),
        _ => !has(goods, artifact),
    }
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
pub type Knowledge = u32;

impl Tech {
    pub const COUNT: usize = 18;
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
            Tech::SpearThrower | Tech::Granary | Tech::Sanitation => 2.0,
            Tech::Nets | Tech::Shield => 1.5,
            Tech::Bow | Tech::Fortification => 1.0,
            Tech::Writing => 0.7,
            Tech::Cultivation | Tech::Husbandry | Tech::Armor => 0.5,
            Tech::BronzeWeapon => 0.15,
        }
    }

    /// Whether this technique is labor-intensive war gear gated by `--no-war-prep`.
    pub fn is_war_tech(self) -> bool {
        matches!(self, Tech::Shield | Tech::Armor | Tech::BronzeWeapon | Tech::Fortification)
    }

    fn bit(self) -> Knowledge {
        1 << self as u32
    }
}

/// Knowledge of just these techniques.
pub fn with(techs: &[Tech]) -> Knowledge {
    techs.iter().fold(0, |k, t| k | t.bit())
}

pub fn knows(k: Knowledge, t: Tech) -> bool {
    k & t.bit() != 0
}

/// Not known yet, but everything it builds on is.
pub fn can_learn(k: Knowledge, t: Tech) -> bool {
    !knows(k, t) && t.requires().iter().all(|&r| knows(k, r))
}

/// Foraging bonus from cordage knowledge and tools the sim knows how to use.
pub fn forage_bonus(k: Knowledge, goods: &[u8; Artifact::COUNT]) -> f32 {
    let cordage = if knows(k, Tech::Cordage) { 1.03 } else { 1.0 };
    cordage
        * Artifact::ALL
            .iter()
            .filter(|&&a| knows(k, a.tech()) && has(goods, a))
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
    let held = tools.iter().filter(|&&a| knows(k, a.tech()) && has(goods, a));
    held.fold(snares, |b, a| b * (1.0 + 2.0 * (a.forage() - 1.0)))
}

pub fn combat_bonus(k: Knowledge, goods: &[u8; Artifact::COUNT]) -> f32 {
    Artifact::ALL
        .iter()
        .filter(|&&a| knows(k, a.tech()) && has(goods, a))
        .map(|&a| a.combat())
        .product()
}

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
const TINKER_RESERVE: f32 = -0.3;
/// Monthly chance to tinker at inventiveness 100; scales with its square.
const TINKER_RATE: f64 = 0.5;
/// Chance that a month of tinkering at inventiveness 50 works out something
/// as hard as the bow (see `Tech::ease`): about one in thirty-five who tinkered
/// all their life do. Scales with the square of inventiveness.
const INVENT_CHANCE: f64 = 6e-5;
/// Prestige for an invention, and for teaching anyone outside the family.
const INVENT_PRESTIGE: f32 = 5.0;
const TEACH_PRESTIGE: f32 = 1.0;
/// Monthly chance a knower gets an occasion to teach someone in the tribe.
const SHARE_RATE: f64 = 0.1;
/// Monthly chance a child picks something up from a parent, at full parental
/// investment: some seven techniques by the time they are grown, if there are
/// so many to learn. Much less, and what everyone knows is lost in a few generations.
const CHILD_LEARN: f64 = 0.15;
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
    let own = Artifact::ALL.into_iter().find(|&a| !a.is_heavy() && knows(s.knows, a.tech()) && lacks(&s.goods, a));
    if let Some(a) = own {
        return Some((id, a));
    }
    if !knows(s.knows, Tech::Clothing) {
        return None;
    }
    world.tribe.members.iter().copied().find(|&child| {
        let c = world.sim(child);
        s.children.contains(&child) && c.alive && c.is_born() && !c.is_adult() && lacks(&c.goods, Artifact::Clothing)
    }).map(|child| (child, Artifact::Clothing))
}

/// Who in someone's household keeps wool enough for a garment.
fn wool_keeper(world: &World, id: SimId) -> Option<SimId> {
    std::iter::once(id).chain(marriage::spouses(world.sim(id))).find(|&k| world.sim(k).alive && world.sim(k).wool >= 1.0)
}

/// Someone who knows sheep and has wool dresses their household in woollens: first
/// themself, then spouses, then children.
fn woollens(world: &World, id: SimId) -> Option<(SimId, Artifact)> {
    let s = world.sim(id);
    if !knows(s.knows, Artifact::Woollens.tech()) || wool_keeper(world, id).is_none() {
        return None;
    }
    let family = std::iter::once(id).chain(marriage::spouses(s)).chain(s.children.iter().copied().filter(|&c| !world.sim(c).is_adult()));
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

/// A successful craft, after the roll: pay materials, give up foraging time,
/// and hand the finished thing to its maker or their child.
fn build(world: &mut World, maker: SimId, recipient: SimId, artifact: Artifact) {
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
fn commission_want(world: &World, payer: SimId) -> Option<(SimId, Artifact)> {
    let s = world.sim(payer);
    if !knows(s.knows, Tech::Clothing) {
        let child = world.tribe.members.iter().copied().find(|&child| {
            let c = world.sim(child);
            s.children.contains(&child) && c.alive && c.is_born() && !c.is_adult() && lacks(&c.goods, Artifact::Clothing)
        });
        if let Some(child) = child {
            return Some((child, Artifact::Clothing));
        }
    }
    if let Some(artifact) = Artifact::ALL.into_iter().find(|&a| !a.is_heavy() && knows(s.knows, a.tech()) && lacks(&s.goods, a)) {
        return Some((payer, artifact));
    }
    world.tribe.members.iter().copied().find_map(|client| {
        let c = world.sim(client);
        if c.patron != Some(payer) || !c.alive || !c.is_adult() {
            return None;
        }
        Artifact::ALL
            .into_iter()
            .find(|&a| !a.is_heavy() && knows(c.knows, a.tech()) && lacks(&c.goods, a))
            .map(|a| (client, a))
    })
}

/// The best available knower in the commissioner's household and network, and
/// the nearest of equals.
/// Searching never draws, so a failed search cannot change the run's randomness.
fn commission_builder(world: &World, payer: SimId, recipient: SimId, artifact: Artifact) -> Option<SimId> {
    let s = world.sim(payer);
    let qualifies = |id: SimId| {
        let c = world.sim(id);
        id != payer
            && id != recipient
            && c.alive
            && c.is_adult()
            && world.tribe.members.contains(&id)
            && knows(c.knows, artifact.tech())
            && !c.tinkering
            // They work for those they serve, below.
            && !specialists::is_smith(c)
            && (artifact != Artifact::Woollens || wool_keeper(world, id).is_some())
    };
    skills::best(world, craftsmen(world, s).filter(|&id| qualifies(id)), skills::CRAFTING)
}

/// Whom someone would turn to for something made, nearest first: their
/// patron, clients, parents and children, and where skill counts anyone who
/// follows the same patron.
pub fn craftsmen<'a>(world: &'a World, s: &'a Sim) -> impl Iterator<Item = SimId> + 'a {
    let members = || world.tribe.members.iter().copied();
    let fellows = members().filter(|&id| world.cfg.skills && s.patron.is_some() && world.sim(id).patron == s.patron);
    s.patron
        .into_iter()
        .chain(members().filter(|&id| world.sim(id).patron == Some(s.id)))
        .chain([s.mother, s.father].into_iter().flatten())
        .chain(members().filter(|id| s.children.contains(id)))
        .chain(fellows)
}

/// A commission agreed after the roll: the payer spends food, the craftsman
/// gives up the month for a wage, and the good goes to its chosen recipient.
fn commission(world: &mut World, payer: SimId, builder: SimId, recipient: SimId, artifact: Artifact) {
    world.sim_mut(payer).store -= COMMISSION_PRICE;
    // The better the work, the more of the price is wages.
    let wage = (BUILDER_WAGE * skills::effect(world.sim(builder), skills::CRAFTING)).min(COMMISSION_PRICE);
    if artifact == Artifact::Woollens
        && let Some(keeper) = use_wool(world, builder)
    {
        // What others spend on materials goes to whoever kept the sheep.
        world.sim_mut(keeper).store += COMMISSION_PRICE - wage;
    }
    let craftsman = world.sim_mut(builder);
    craftsman.starvation = (craftsman.starvation - wage).max(-1.0);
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
    for payer in members {
        let s = world.sim(payer);
        if !s.alive || !s.is_adult() || s.is_bound(month) {
            continue;
        }
        let hire = |(recipient, artifact)| commission_builder(world, payer, recipient, artifact).map(|b| (b, recipient, artifact));
        let warm = has(&s.goods, Artifact::Woollens);
        let deal = commission_want(world, payer).and_then(hire).or_else(|| if warm { None } else { hire((payer, Artifact::Woollens)) });
        let Some((builder, recipient, artifact)) = deal else { continue };
        if world.sim(payer).store < COMMISSION_PRICE {
            continue;
        }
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
    for &smith in &members {
        let Some(employer) = world.sim(smith).retainer_of.filter(|_| specialists::is_smith(world.sim(smith)) && free(world, smith)) else {
            continue;
        };
        let others = members.iter().copied().filter(|&p| p != employer && p != smith);
        for payer in std::iter::once(employer).chain(others) {
            while world.sim(smith).jobs < urban::smith_jobs(world, world.sim(smith).camp)
                && world.sim(payer).store >= material
                && free(world, payer)
                && specialists::serves(world, smith, payer)
                && let Some((recipient, artifact)) = smith_want(world, smith, payer)
            {
                world.sim_mut(payer).store -= material;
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

/// Something light a smith can make for someone, their children, or those they
/// feed or lead: a tool the user knows how to use, or a garment.
fn smith_want(world: &World, smith: SimId, payer: SimId) -> Option<(SimId, Artifact)> {
    let can = world.sim(smith).knows;
    let below = world.tribe.members.iter().copied().filter(|&id| {
        let s = world.sim(id);
        let theirs = s.patron == Some(payer) || s.retainer_of == Some(payer) || s.mother == Some(payer) || s.father == Some(payer);
        id != payer && theirs && s.alive && s.is_born()
    });
    std::iter::once(payer).chain(below).find_map(|id| {
        let s = world.sim(id);
        let uses = |a: Artifact| a == Artifact::Clothing || s.is_adult() && knows(s.knows, a.tech());
        Artifact::ALL.into_iter().find(|&a| !a.is_heavy() && knows(can, a.tech()) && uses(a) && lacks(&s.goods, a)).map(|a| (id, a))
    })
}

/// A single unit wears out; a fresh build can be unlucky enough to wear at once.
fn wear_one(world: &mut World, holder: SimId, artifact: Artifact) {
    let s = world.sim_mut(holder);
    s.goods[artifact as usize] -= 1;
    world.stats.goods_worn += 1;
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
    (tinker_chance(world, inventiveness) * urban::boost(world, world.sim(id).camp)).min(1.0)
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

/// Chance that a month of tinkering at inventiveness 100 scales to four times
/// the chance at 50.
fn invention_chance(inv: f64, t: Tech) -> f64 {
    (INVENT_CHANCE * t.ease() * (2.0 * inv).powi(2)).min(1.0)
}

/// A hungry tinkerer may draw materials from their network head's store.
/// The sponsorship roll happens even if the store turns out to be empty; the
/// store only pays once a tinkering month is actually spent.
fn sponsorship(world: &mut World, id: SimId) -> Option<SimId> {
    if !world.rng.gen_bool(world.tribe.customs[culture::INNOVATION] as f64) {
        return None;
    }
    let head = social::leader_of(world, id);
    (world.sim(head).store >= TINKER_FOOD).then_some(head)
}

/// Someone works out a technique for themself.
fn invent(world: &mut World, id: SimId, t: Tech) {
    let sim = world.sim_mut(id);
    sim.knows |= t.bit();
    sim.prestige += INVENT_PRESTIGE;
    world.stats.inventions[t as usize] += 1;
    let first_anywhere = world.stats.first_invented[t as usize].is_none();
    let who = world.sim(id).name.clone();
    if first_anywhere {
        world.stats.first_invented[t as usize] = Some((world.month / 12, who.clone(), world.tribe.name.clone()));
    }
    let tribe = world.tribe.id;
    if world.chronicle_invention(tribe, t as usize) {
        let what = match t.name() {
            n @ ("bow" | "spear-thrower" | "grinding stone" | "shield" | "bronze weapon") => format!("the {n}"),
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
fn ponder(world: &mut World, id: SimId, inv: f64, writes: bool) {
    let herds = world.cfg.husbandry && can_learn(world.sim(id).knows, Tech::Husbandry);
    let chance = tinker_chance_of(world, id, inv);
    if !(writes || herds) || !world.writing_rng.gen_bool(chance) {
        return;
    }
    let sim = world.sim_mut(id);
    sim.starvation += TINKER_FOOD;
    sim.tinkering = true;
    world.stats.tinkering += 1;
    if herds && world.herd_rng.gen_bool(invention_chance(inv, Tech::Husbandry)) {
        invent(world, id, Tech::Husbandry);
    }
    if writes && world.writing_rng.gen_bool(invention_chance(inv, Tech::Writing)) {
        invent(world, id, Tech::Writing);
    }
}

/// The same for whoever has only sanitation left to work out. If they already
/// spent the month on something else, they still think of this.
fn ponder_drains(world: &mut World, id: SimId, inv: f64) {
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
    work_out_drains(world, id, inv);
}

/// Someone who tinkers this month may work out sanitation. Drawn apart, on top
/// of whatever else they work on (see `World::urban_rng`).
fn work_out_drains(world: &mut World, id: SimId, inv: f64) {
    if world.urban_rng.gen_bool(invention_chance(inv, Tech::Sanitation)) {
        invent(world, id, Tech::Sanitation);
    }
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

    for &id in &members {
        let s = &world.sims[id as usize];
        if !s.alive || !s.is_adult() || s.is_bound(month) {
            continue;
        }
        let starving = s.starvation > TINKER_RESERVE;
        let inv = (s.t(Trait::Inventiveness) / 100.0) as f64;
        let known = s.knows;
        // With nothing left to work out, there is nothing to tinker with.
        let options: Vec<Tech> = Tech::ALL
            .into_iter()
            .filter(|&t| {
                can_learn(known, t)
                    && (world.cfg.farming || t != Tech::Cultivation)
                    && (world.cfg.war_prep || !t.is_war_tech())
                    && (world.cfg.camps || t != Tech::Fortification)
                    && ((world.cfg.depletion && world.cfg.fire) || t != Tech::Fire)
                    // Worked out by their own rolls, below.
                    && !matches!(t, Tech::Husbandry | Tech::Writing | Tech::Sanitation)
            })
            .collect();
        let writes = writing::can_invent(world) && can_learn(known, Tech::Writing);
        let drains = can_learn(known, Tech::Sanitation) && urban::can_invent(world, world.sim(id).camp);
        if options.is_empty() {
            // Without writing, whoever has only herding left never works it out.
            if world.cfg.writing && !starving {
                ponder(world, id, inv, writes);
            }
            if drains && !starving {
                ponder_drains(world, id, inv);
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
        if world.rng.gen_bool(invention_chance(inv, t)) {
            invent(world, id, t);
        }
        // As likely as any one of the others, but drawn apart (see `World::herd_rng`).
        if world.cfg.husbandry
            && can_learn(known, Tech::Husbandry)
            && world.herd_rng.gen_bool(invention_chance(inv, Tech::Husbandry) / options.len() as f64)
        {
            invent(world, id, Tech::Husbandry);
        }
        // Drawn apart too, and on top of the others (see `World::writing_rng`).
        if writes && world.writing_rng.gen_bool(invention_chance(inv, Tech::Writing)) {
            invent(world, id, Tech::Writing);
        }
        if drains {
            work_out_drains(world, id, inv);
        }
    }

    // Craft one thing per month. A knower without a tool wants one before
    // anything else; equipped parents then clothe their children.
    for &id in &members {
        let s = world.sim(id);
        if !s.alive || !s.is_adult() || s.is_bound(month) || s.starvation > TINKER_RESERVE || s.tinkering {
            continue;
        }
        let Some((recipient, artifact)) = woollens(world, id).or_else(|| project(world, id)) else { continue };
        if world.rng.gen_bool((craft_chance(world) * skills::effect(world.sim(id), skills::CRAFTING) as f64).min(1.0)) {
            build(world, id, recipient, artifact);
        }
    }

    smith_stage(world);
    // A would-be commissioner may hire a knower who still has the month free.
    commission_stage(world);

    // Goods wear with use, one unit at a time, after this month's building.
    for &id in &members {
        for artifact in Artifact::ALL {
            for _ in 0..world.sim(id).goods[artifact as usize] {
                if world.rng.gen_bool(artifact.wear()) {
                    wear_one(world, id, artifact);
                }
            }
        }
    }

    let together = camp::gathered(world);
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
        if teach(world, id, learner, willing) {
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
        if teach(world, parent, id, (care / 1.5) as f64) {
            world.stats.child_learned += 1;
        }
    }
}

/// How willing `teacher` is to show `learner` what they know, and why:
/// relatives by kin preference or generosity, a patron out of loyalty, others
/// by generosity tempered by how much the teacher favours kin.
fn willingness(world: &World, teacher: SimId, learner: SimId) -> (Bond, f64) {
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
/// in; curious learners pick it up more easily. Returns whether they learned.
fn teach(world: &mut World, teacher: SimId, learner: SimId, willing: f64) -> bool {
    if !world.rng.gen_bool(willing.clamp(0.0, 1.0)) {
        return false;
    }
    let (known, theirs) = (world.sim(teacher).knows, world.sim(learner).knows);
    let options: Vec<Tech> = Tech::ALL.into_iter().filter(|&t| knows(known, t) && can_learn(theirs, t)).collect();
    let Some(&t) = options.choose(&mut world.rng) else { return false };
    let aptitude = 0.3 + 0.5 * world.sim(learner).t(Trait::Inventiveness) as f64 / 100.0;
    if world.rng.gen_bool(aptitude) {
        world.sim_mut(learner).knows |= t.bit();
        true
    } else {
        false
    }
}

/// Someone asks to be shown one technique in particular. Returns whether they
/// learned it.
pub fn show(world: &mut World, teacher: SimId, learner: SimId, t: Tech) -> bool {
    let (bond, willing) = willingness(world, teacher, learner);
    let aptitude = 0.3 + 0.5 * world.sim(learner).t(Trait::Inventiveness) as f64 / 100.0;
    if !world.rng.gen_bool((willing * aptitude).clamp(0.0, 1.0)) {
        return false;
    }
    world.sim_mut(learner).knows |= t.bit();
    world.stats.taught[bond as usize] += 1;
    if bond != Bond::Kin {
        world.sim_mut(teacher).prestige += TEACH_PRESTIGE;
    }
    true
}

/// Teaching across borders: now and then someone meets a member of a
/// neighbouring tribe that isn't hostile. Generous people who don't favour
/// their own share what they know, more readily with friends.
pub fn share_abroad(world: &mut World) {
    let month = world.month;
    for a in 0..world.tribes.len() {
        let my_id = world.tribes[a].id;
        for their_id in world.land.neighbouring_tribes(&world.tribes[a].cells, my_id) {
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
            if teach(world, teacher, learner, willing as f64) {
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
    skills::best(world, [Some(s.id), s.partner, s.mother, s.father].into_iter().flatten().filter(heals), skills::HEALING)
}

/// What is left of a danger in a healer's care, when one of usual experience leaves `usual` of it.
pub fn healed(world: &World, healer: Option<SimId>, usual: f64) -> f64 {
    healer.map_or(1.0, |h| if world.cfg.skills { 1.0 - (1.0 - usual) * skills::effect(world.sim(h), skills::HEALING) as f64 } else { usual })
}

#[cfg(test)]
mod tests {
    use super::*;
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
        assert!(combat_bonus(k | Tech::Bow.bit(), &no_goods) < combat_bonus(k | Tech::Bow.bit(), &goods));
    }

    fn test_world() -> World {
        let cfg = crate::world::Config {
            capacity: 300.0,
            grid: 4,
            founding_tribes: 1,
            starting_population: 2,
            years: 0,
            election: crate::politics::ElectionMethod::Tournament,
            forced_policy: None,
            challenges: false,
            crime: false,
            mutation_rate: 0.01,
            spoilage: 1.0,
            farming: true,
            farming_tribes: 0,
            depletion: false,
            camps: false,
            restraint: false,
            war_prep: false,
            fire: true,
            husbandry: false,
            nutrition: false,
            disease: false,
            lactase: false,
            skills: false,
            soil: false,
            ancestors: false,
            breakups: false,
            joining: false,
            outcasts: false,
            crews: false,
            bosses: false,
            crackdowns: false,
            turf: false,
            tributaries: false,
            specialists: false,
            belief: false,
            writing: false,
            urbanisation: false,
        };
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
    fn invention_chance_scales_with_squared_inventiveness() {
        assert_eq!(invention_chance(0.5, Tech::Bow), INVENT_CHANCE);
        assert_eq!(invention_chance(1.0, Tech::Bow), 4.0 * INVENT_CHANCE);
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
        let bare_combat = combat_bonus(sim.knows, &sim.goods);
        assert!((bare_forage - 1.03).abs() < 1e-6);
        assert_eq!(bare_combat, 1.0);
        build(&mut world, id, id, Artifact::Bow);
        let equipped = world.sim(id);
        assert!(forage_bonus(equipped.knows, &equipped.goods) > bare_forage);
        assert!(combat_bonus(equipped.knows, &equipped.goods) > bare_combat);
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
            ["spear-throwers", "bows", "nets", "grinding stones", "garments", "shields", "armor", "bronze weapons", "woollens"]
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
            ]
        );
    }

    #[test]
    fn heavy_war_artifacts_are_skipped_by_instant_crafting() {
        let mut world = test_world();
        let id = world.tribe.members[0];
        world.sim_mut(id).knows = with(&[Tech::Shield, Tech::Armor, Tech::BronzeWeapon]);
        assert_eq!(project(&world, id), None);
        assert_eq!(commission_want(&world, id), None);
        let bare = combat_bonus(world.sim(id).knows, &world.sim(id).goods);
        assert_eq!(bare, 1.0);
        world.sim_mut(id).goods[Artifact::Shield as usize] = 1;
        world.sim_mut(id).goods[Artifact::BronzeWeapon as usize] = 1;
        assert!((combat_bonus(world.sim(id).knows, &world.sim(id).goods) - 1.2 * 1.5).abs() < 1e-6);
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

        assert_eq!(commission_want(&world, parent), Some((child, Artifact::Clothing)));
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

        assert_eq!(commission_want(&world, patron), Some((client, Artifact::Bow)));
        assert_eq!(commission_builder(&world, patron, client, Artifact::Bow), Some(builder));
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

        assert_eq!(commission_builder(&world, payer, recipient, Artifact::Bow), Some(patron));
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

        assert_eq!(commission_builder(&world, payer, recipient, Artifact::Bow), Some(available));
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
        assert!(!lacks(&w.sim(herder).goods, Artifact::Clothing) && warmth(&w.sim(herder).goods) < CLOTHING_NEED);
        w.sim_mut(friend).patron = Some(herder);
        w.sim_mut(herder).tinkering = false;
        assert_eq!(commission_builder(&w, friend, friend, Artifact::Woollens), Some(herder));
        w.sim_mut(friend).store = 1.0;
        let before = w.sim(herder).store;
        commission(&mut w, friend, herder, friend, Artifact::Woollens);
        assert!(has(&w.sim(friend).goods, Artifact::Woollens) && w.sim(herder).store > before);
        assert_eq!(commission_builder(&w, friend, friend, Artifact::Woollens), None, "the wool is used up");
    }
}
