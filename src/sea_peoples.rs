//! Sea peoples: the rare great waves of whole peoples on the move (see `offmap`).
//!
//! Raiders come for what a town has in store. Those of a great wave have lost their homes, and come for the town.
//!
//! **How many.** Word of a coast travels: the more people live on it, the more think there is a living to be had there,
//! and the more ships set out together. So a wave is about as great a threat to a crowded island as to an empty one.
//!
//! **Together.** They come within a sailing season or two of each other. The first to get a foothold are kin to all who
//! come after: the next fleets land near them, and those of them within reach fight at their side. If they win they
//! are one people with them, and if they are beaten whoever gets back to the ships goes to them.
//!
//! **To stay.** They keep the town they take. Its ruler and fighters get away to the rest of their people; everybody else
//! stays in their houses under new lords, and holds it against them.
//!
//! Whether any of it lasts is up to walls, helpers and how well the islanders stand together. Apocalyptic worlds have
//! waves of their own. Draws from `World::sea_peoples_rng`. `--no-sea-peoples` turns it off.

use crate::sim::SimId;
use crate::world::World;
use rand::Rng;

/// Months from the word of them within which they come.
pub(crate) const TOGETHER: (u32, u32) = (4, 28);
/// Fighters in a fleet for each of the people who live on the coast.
const DRAWN: (f32, f32) = (0.03, 0.07);
/// How much they hold it against their new lords that their town was taken, 0 to 1.
pub(crate) const TAKEN: f32 = 0.7;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// The people the last wave has ashore, by tribe id.
    pub foothold: Option<u32>,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Fleets of great waves, everybody on board, and the most fighters in one; how many won, and were beaten.
    pub fleets: u32,
    pub people: u32,
    pub largest: u32,
    pub won: u32,
    pub beaten: u32,
    /// Fleets that had kin ashore fight at their side, and those who joined them, in victory and in defeat.
    pub helped: u32,
    pub joined: u32,
    /// Towns taken and kept, and townspeople who came under new lords.
    pub towns: u32,
    pub townsfolk: u32,
}

/// Whether great waves come like this.
pub(crate) fn on(world: &World) -> bool {
    world.cfg.sea_peoples && !world.cfg.apocalyptic && crate::offmap::on(world)
}

/// Ships in a fleet that sets out for a coast where so many live.
pub(crate) fn ships(world: &mut World, there: usize, fighters: usize) -> usize {
    let share = world.sea_peoples_rng.gen_range(DRAWN.0..=DRAWN.1);
    (there as f32 * share / fighters as f32).round() as usize
}

/// Where in `world.tribes` the people of the wave who are ashore are, and somebody to go to there, if any are left.
pub(crate) fn foothold(world: &World) -> Option<(usize, SimId)> {
    let t = world.tribe_index(world.sea_peoples.foothold?)?;
    let tribe = &world.tribes[t];
    let grown = |&m: &SimId| world.sim(m).alive && world.sim(m).is_adult() && world.sim(m).bond.is_none();
    let head = tribe.chief.filter(grown).or_else(|| tribe.members.iter().copied().find(grown))?;
    (!tribe.cells.is_empty()).then_some((t, head))
}

// ---- Reports ----

/// Yearly snapshot for CSV export.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub fleets: u32,
    pub towns: u32,
    pub townsfolk: u32,
}

pub(crate) const CSV_HEAD: &str = ",wave_fleets,wave_towns,wave_townsfolk";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{},{}", self.fleets, self.towns, self.townsfolk)
    }
}

pub(crate) fn year(world: &World) -> Year {
    let t = &world.stats.sea_peoples;
    Year { fleets: t.fleets, towns: t.towns, townsfolk: t.townsfolk }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.sea_peoples;
    let ashore = foothold(world).map_or(0, |(f, _)| world.tribe_population(&world.tribes[f]).count());
    format!(
        "Sea peoples: {} fleets of great waves with {} people, at most {} fighters in one; {} won and {} were beaten; {} had kin ashore fight at their side, and {} people joined those kin; {} towns taken and kept, with {} townspeople; the people they became has {ashore} now",
        t.fleets, t.people, t.largest, t.won, t.beaten, t.helped, t.joined, t.towns, t.townsfolk
    )
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    mix(world.sea_peoples.foothold.unwrap_or(u32::MAX));
    let draws = world.sea_peoples_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}
