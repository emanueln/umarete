//! What the settled trades need: a servant in the house, a guild of craftsmen,
//! a gang under a boss.
//!
//! A band under tents has little use for any of them. A servant sleeps under a
//! roof that will still stand next year, and is fed from what will still be
//! there next year. A guild needs a few people who live by their craft where
//! there are always buyers. A gang needs a busy place to hide in, with stores
//! worth taking. Where these are missing people still take each other in, make
//! things, steal in passing crews and nurse their feuds.
//!
//! No age is asked about and nothing is forbidden: a village of fishers that
//! has got that far may have all three. Nothing here draws at all.
//! `--no-settled-trades` goes back to asking none of it.

use crate::camp::NO_CAMP;
use crate::herds;
use crate::homes::{self, Make};
use crate::maths::Maths;
use crate::pits;
use crate::sim::SimId;
use crate::skills;
use crate::specialists;
use crate::trade::{self, MARKET_ROAD};
use crate::urban::{self, Tier};
use crate::world::World;

/// Craftsmen it takes to found a guild, and to keep one going.
pub const SEVERAL: usize = 3;
const FEW: usize = 2;
/// Months a guild lasts where it can't, before it fades.
pub const FADES: u16 = 24;
/// Followers a boss needs, so that a gang is more than a pair and their chief.
pub const BEHIND: usize = 3;
/// Households with so much put by that make a place worth living off.
const STORES: usize = 3;
const WORTH_TAKING: f32 = 4.0;
/// Months that what rots must last to count as put by.
const A_YEAR: f32 = 12.0;

pub(crate) fn on(world: &World) -> bool {
    world.cfg.settled_trades
}

/// Whether someone lives under a roof that stays where it is: a hut counts only
/// where a village has grown up around it. Where nobody builds houses, the
/// village must do.
pub(crate) fn house(world: &World, id: SimId) -> bool {
    if !on(world) || !urban::on(world) {
        return true;
    }
    let s = world.sim(id);
    let village = urban::tier(world, s.camp) >= Tier::Village;
    if !homes::on(world) {
        return village;
    }
    let solid = || s.homes.iter().any(|h| h.stands() && h.cell as usize == s.camp && h.make > Make::Hut);
    s.roof > 0.0 && (village || solid())
}

/// What someone has put by that will still be there in a year: grain, coin,
/// beasts, and what little of their store hasn't rotted.
pub(crate) fn kept(world: &World, id: SimId) -> f32 {
    let s = world.sim(id);
    let left = (1.0 - world.cfg.spoilage * pits::spoils(world, id)).clamp(0.0, 1.0).to_the(A_YEAR);
    let beasts = if herds::has_any(&s.herd) { herds::meat(&s.herd) } else { 0.0 };
    s.grain + crate::guilds::purse(world, id) + beasts + left * s.store
}

/// Whether so many come and go at a place that there are always buyers, and
/// strangers don't stand out: a town, or a village on a trodden way.
fn busy(world: &World, cell: usize) -> bool {
    match urban::tier(world, cell) {
        Tier::Town => true,
        Tier::Village => !trade::on(world) || world.land.road[cell] >= MARKET_ROAD,
        Tier::Camp => false,
    }
}

/// Whether craftsmen could live by their work at a place.
pub(crate) fn workshop(world: &World, cell: usize) -> bool {
    !urban::on(world) || busy(world, cell)
}

/// Whether someone makes their living by their craft more than by anything else.
pub(crate) fn lives_by_craft(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    specialists::is_smith(s) || s.skills.iter().all(|&x| x <= s.skills[skills::CRAFTING])
}

/// Whether enough of a guild's people still live by their craft.
pub(crate) fn still_a_guild(world: &World, cell: usize, members: &[SimId]) -> bool {
    workshop(world, cell) && members.iter().filter(|&&m| lives_by_craft(world, m)).count() >= FEW
}

/// Whether a boss could hide a gang where they camp, and feed it: a busy place
/// where several households have something put by. Outcasts have their own
/// ways, and are asked nothing.
pub(crate) fn hideout(world: &World, adults: &[SimId], boss: SimId) -> bool {
    if !on(world) || !urban::on(world) {
        return true;
    }
    let cell = world.sim(boss).camp;
    let stocked = |&&id: &&SimId| world.sim(id).camp == cell && world.sim(id).alive && kept(world, id) >= WORTH_TAKING;
    cell != NO_CAMP && busy(world, cell) && adults.iter().filter(stocked).take(STORES).count() == STORES
}
