//! What each tribe amounts to in a war, kept until anything it was worked out from
//! changes.
//!
//! Every tribe sizes up its neighbours each month, several times over, and those who might
//! come to their help. That means going through all their people, though next to nothing
//! happens while they think about it. `World` counts the changes to people, tribes, land,
//! warbands and crews (see `watched`), and what is kept here is good while none come.

use crate::world::World;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// Someone who might fight for a tribe or its friends: where they camp, and what they bring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fighter {
    pub(crate) alive: bool,
    pub(crate) camp: usize,
    /// Whether they live by fighting, and otherwise how far custom lets them.
    pub(crate) paid: bool,
    pub(crate) fights: f32,
    pub(crate) power: f32,
    pub(crate) bonus: f32,
}

/// What is known of one tribe so far.
#[derive(Default)]
pub(crate) struct OfTribe {
    pub(crate) militia: Option<(f32, f32)>,
    pub(crate) standing: Option<f32>,
    pub(crate) hold: Option<f32>,
    pub(crate) stores: Option<f32>,
    pub(crate) hunger: Option<f32>,
    pub(crate) main_camp: Option<Option<usize>>,
    pub(crate) raided: Option<Option<usize>>,
    pub(crate) fighters: Option<Arc<[Fighter]>>,
    pub(crate) sails: Option<bool>,
    pub(crate) coinage: Option<bool>,
}

#[derive(Default)]
struct Known {
    /// How many changes there had been.
    at: u64,
    /// By place in `World::tribes`, with the id of whoever was there.
    tribes: Vec<(u32, OfTribe)>,
    related: HashMap<(u32, u32), f32>,
}

/// What is known of the active tribe while nothing changes, which is what most of a month's
/// questions about it come to: everyone in it asks the same.
#[derive(Default)]
pub(crate) struct OfOurs {
    /// Whether they have a priest of their faith.
    pub(crate) priest: Option<bool>,
    pub(crate) markets: Option<usize>,
    pub(crate) sails: Option<bool>,
    pub(crate) coinage: Option<bool>,
}

#[derive(Default)]
pub(crate) struct Kept {
    known: RefCell<Known>,
    /// With how many changes there had been, and whose it is.
    ours: RefCell<((u64, u32), OfOurs)>,
}

impl Kept {
    /// What is known as of now.
    fn now(&self, world: &World) -> std::cell::RefMut<'_, Known> {
        let mut known = self.known.borrow_mut();
        let at = world.changes();
        if known.at != at {
            known.at = at;
            known.tribes.clear();
            known.related.clear();
        }
        known
    }

    /// Something about the tribe in place `t`, worked out only if it isn't known.
    pub(crate) fn tribe<T: Clone + PartialEq + std::fmt::Debug>(&self, world: &World, t: usize, what: impl Fn(&mut OfTribe) -> &mut Option<T>, ask: impl Fn() -> T) -> T {
        // Between months anything may be changed, and whole worlds are swapped about.
        if !world.is_stepping() {
            return ask();
        }
        let id = world.tribes[t].id;
        let known = self.now(world).tribes.get_mut(t).filter(|x| x.0 == id).and_then(|x| what(&mut x.1).clone());
        if let Some(known) = known {
            debug_assert_eq!(known, ask(), "something about tribe {id} was not kept up to date");
            return known;
        }
        let new = ask();
        let mut all = self.now(world);
        if all.tribes.len() < world.tribes.len() {
            all.tribes.resize_with(world.tribes.len(), Default::default);
        }
        if all.tribes[t].0 != id {
            all.tribes[t] = (id, OfTribe::default());
        }
        *what(&mut all.tribes[t].1) = Some(new.clone());
        new
    }

    /// Something about the active tribe.
    pub(crate) fn ours<T: Copy + PartialEq + std::fmt::Debug>(&self, world: &World, what: impl Fn(&mut OfOurs) -> &mut Option<T>, ask: impl Fn() -> T) -> T {
        if !world.is_stepping() {
            return ask();
        }
        let at = (world.changes() + world.tribe.changes(), world.tribe.id);
        let known = {
            let mut kept = self.ours.borrow_mut();
            if kept.0 != at {
                *kept = (at, OfOurs::default());
            }
            *what(&mut kept.1)
        };
        if let Some(known) = known {
            debug_assert_eq!(known, ask(), "something about the {} was not kept up to date", world.tribe.name);
            return known;
        }
        let new = ask();
        *what(&mut self.ours.borrow_mut().1) = Some(new);
        new
    }

    /// Something about a pair of tribes by their ids.
    pub(crate) fn related(&self, world: &World, pair: (u32, u32), ask: impl Fn() -> f32) -> f32 {
        if !world.is_stepping() {
            return ask();
        }
        let known = self.now(world).related.get(&pair).copied();
        if let Some(known) = known {
            debug_assert_eq!(known, ask(), "how tribes {pair:?} are related was not kept up to date");
            return known;
        }
        let new = ask();
        self.now(world).related.insert(pair, new);
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    #[test]
    fn nothing_is_kept_past_a_change() {
        let mut w = World::new(Config { founding_tribes: 2, ..Config::flat() }, 1);
        let note = |w: &World| w.kept.now(w).related.insert((0, 1), 0.5);
        let known = |w: &World| !w.kept.now(w).related.is_empty();
        // Once the founding is over, tribes taking their turns changes nothing by itself.
        w.activate(1);
        note(&w);
        w.activate(1);
        w.activate(1);
        assert!(known(&w));
        w.activate(1);
        // Someone dies, a tribe is changed while it has its turn, land passes on, or a month goes by.
        let id = w.tribes[0].members[0];
        let changes: [fn(&mut World, u32); 4] = [
            |w, id| w.sim_mut(id).alive = false,
            |w, _| {
                w.activate(1);
                w.tribe.members.pop();
                w.activate(1);
            },
            |w, _| w.land.owner[0] = 1,
            |w, _| w.month += 1,
        ];
        for change in changes {
            note(&w);
            assert!(known(&w));
            change(&mut w, id);
            assert!(!known(&w));
        }
    }
}
