//! What each tribe amounts to in a war, kept until anything it was worked out from
//! changes.
//!
//! Every tribe sizes up its neighbours each month, several times over, and those who might
//! come to their help. That means going through all their people, though next to nothing
//! happens while they think about it. `World` counts the changes to people, tribes, land,
//! warbands and crews (see `watched`), and what is kept here is good while none come.

use crate::sim::SimId;
use crate::world::World;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// In place of the hearth of someone who has none.
pub(crate) const NOBODY: SimId = SimId::MAX;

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

/// How much of the pasture around a camp is eaten.
#[derive(Default)]
struct Pastures {
    /// Changes to the land and the tribes, whose they are, and when.
    at: (u64, u32, u32),
    /// By camp and kind of animal, over the year or for the grass there is this month.
    eaten: Vec<((usize, usize, bool), f32)>,
    /// How this month's wild food compares with the year's across the active tribe's land.
    season: Option<f32>,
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

/// Whose hearth each of some people eats at, by their place among them: many ask who eats at theirs, and
/// everyone's has to be worked out for that.
#[derive(Default)]
struct Hearths {
    /// How many changes there had been to more than what people have.
    at: u64,
    /// Those people, and the hearth of each who is alive and born, or `NOBODY`.
    all: Vec<(Vec<SimId>, Vec<SimId>)>,
}

/// Who could part with something, and how much.
type Spare = Vec<(f32, SimId)>;

/// Who at a camp could part with some of a metal, those with most first: whoever has something made asks them all.
#[derive(Default)]
struct Spares {
    /// How many changes there had been.
    at: u64,
    /// By camp and kind.
    all: Vec<((usize, usize), Spare)>,
}

#[derive(Default)]
pub(crate) struct Kept {
    known: RefCell<Known>,
    pastures: RefCell<Pastures>,
    hearths: RefCell<Hearths>,
    spares: RefCell<Spares>,
    /// The hearth of each by their id, with how many such changes there had been when it was worked out.
    hearth: RefCell<Vec<(u64, SimId)>>,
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

    /// The pastures as they are now.
    fn pastures(&self, world: &World) -> std::cell::RefMut<'_, Pastures> {
        let mut kept = self.pastures.borrow_mut();
        let at = (world.land.changes() + world.tribe.changes() + world.tribes.changes(), world.tribe.id, world.month);
        if kept.at != at {
            kept.at = at;
            kept.eaten.clear();
            kept.season = None;
        }
        kept
    }

    /// How much of the pasture around a camp of the active tribe is eaten.
    pub(crate) fn pasture(&self, world: &World, which: (usize, usize, bool), ask: impl Fn() -> f32) -> f32 {
        if !world.is_stepping() {
            return ask();
        }
        let mut kept = self.pastures(world);
        if let Some(&(_, known)) = kept.eaten.iter().find(|x| x.0 == which) {
            debug_assert_eq!(known, ask(), "the pasture around {which:?} was not kept up to date");
            return known;
        }
        let new = ask();
        kept.eaten.push((which, new));
        new
    }

    /// The season across the active tribe's land.
    pub(crate) fn season(&self, world: &World) -> f32 {
        let ask = || world.land.season_of(&world.tribe.cells, world.month);
        if !world.is_stepping() {
            return ask();
        }
        let season = *self.pastures(world).season.get_or_insert_with(ask);
        debug_assert_eq!(season, ask(), "the season of the {} was not kept up to date", world.tribe.name);
        season
    }

    /// Whose hearth someone eats at.
    pub(crate) fn hearth(&self, world: &World, id: SimId, ask: impl Fn() -> SimId) -> SimId {
        if !world.is_stepping() {
            return ask();
        }
        let at = world.upheavals();
        let i = id as usize;
        let known = self.hearth.borrow().get(i).filter(|x| x.0 == at).map(|x| x.1);
        if let Some(known) = known {
            debug_assert_eq!(known, ask(), "whose hearth {id} eats at was not kept up to date");
            return known;
        }
        let new = ask();
        let mut all = self.hearth.borrow_mut();
        if all.len() <= i {
            all.resize(world.sims.len().max(i + 1), (u64::MAX, NOBODY));
        }
        all[i] = (at, new);
        new
    }

    /// Whose hearth each of `members` eats at, or `NOBODY` for those who are dead or not yet born, handed to `then`.
    pub(crate) fn hearths<R>(&self, world: &World, members: &[SimId], then: impl FnOnce(&[SimId]) -> R) -> R {
        let ask = || members.iter().map(|&m| if world.sim(m).alive && world.sim(m).is_born() { crate::household::hearth(world, m) } else { NOBODY }).collect::<Vec<SimId>>();
        if !world.is_stepping() {
            return then(&ask());
        }
        let at = world.upheavals();
        let mut kept = self.hearths.borrow_mut();
        if kept.at != at {
            kept.at = at;
            kept.all.clear();
        }
        let i = match kept.all.iter().position(|x| x.0 == members) {
            Some(i) => {
                debug_assert_eq!(kept.all[i].1, ask(), "who eats at whose hearth was not kept up to date");
                i
            }
            None => {
                kept.all.push((members.to_vec(), ask()));
                kept.all.len() - 1
            }
        };
        then(&kept.all[i].1)
    }

    /// Who at a camp could part with some of a kind of metal, handed to `then`.
    pub(crate) fn spare<R>(&self, world: &World, which: (usize, usize), ask: impl Fn() -> Spare, then: impl FnOnce(&[(f32, SimId)]) -> R) -> R {
        if !world.is_stepping() {
            return then(&ask());
        }
        let at = world.changes() + world.tribe.changes();
        let mut kept = self.spares.borrow_mut();
        if kept.at != at {
            kept.at = at;
            kept.all.clear();
        }
        let i = match kept.all.iter().position(|x| x.0 == which) {
            Some(i) => {
                debug_assert_eq!(kept.all[i].1, ask(), "who could spare metal at {which:?} was not kept up to date");
                i
            }
            None => {
                kept.all.push((which, ask()));
                kept.all.len() - 1
            }
        };
        then(&kept.all[i].1)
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
