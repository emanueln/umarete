//! The island as something like Cyprus long ago (see `Config::levant`): which peoples there are, on it and
//! beyond the sea, what they call themselves and their gods, and what ways they lean to.
//!
//! With `--no-levant` the peoples are of no particular place.

use crate::world::World;

pub fn on(world: &World) -> bool {
    world.cfg.levant
}
