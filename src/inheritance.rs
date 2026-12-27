//! Who gets the land: customs of inheritance, and what comes of them.
//!
//! Without this a dead farmer's fields go whole to one heir, son or daughter alike (see
//! `farm::heir`). Peoples differed far more than that, and it mattered.
//!
//! **Splitting or keeping it whole.** Each people has a custom (`Custom::split`, 0 to 1) of how
//! far an estate is shared out among the children. Where it holds, every child who is grown, free
//! and at home gets a share of the plots, and farms grow smaller with every generation. Where it
//! doesn't, the eldest gets it all, and the others have to find land of their own, marry into some,
//! or do without. Nobody sets the custom. A household head with several children weighs whether each
//! share would still be half of what a household of their people usually works: where it would, they
//! would share the farm out, and where shares would be too small they would keep it whole. A people's custom
//! drifts each year toward what its heads would do, and more slowly where some are held to be born
//! above others (`culture::HIERARCHY`), whose great families keep what they have together.
//!
//! **Sons and daughters.** A second custom (`Custom::sons`) says how far land goes to sons only.
//! Where it holds, daughters get a share of the grain as a dowry instead, half of what a son gets,
//! and the land stays with the sons. Where nobody plows it leans as far as half of how far a people
//! splits work by sex (`culture::DIVISION`). The plow takes it the rest of the way: a plow behind oxen
//! is men's work, and where men work the fields the fields come to be theirs.
//!
//! A partner left with children to raise keeps everything, as before, and so do estates with a
//! single heir. Daughter peoples come to their own customs from where they stand.
//!
//! Nothing here draws a random number. With `--no-inheritance` every estate goes whole to the
//! eldest, as before.

use std::collections::BTreeMap;

use crate::culture;
use crate::farm::{self, Field};
use crate::herds;
use crate::sim::SimId;
use crate::tech::{self, Tech};
use crate::world::World;

/// Share of what a household of their people usually works, below which heads would sooner keep a
/// farm whole than leave each child a share.
const ENOUGH: f32 = 0.5;
/// How far a custom moves in a year toward what heads would do.
const DRIFT: f32 = 0.05;
/// How much slower the split drifts where blood is everything.
const KEEP_WHOLE: f32 = 0.5;
/// How far work split by sex gives land to sons where nobody plows: a people that splits all work
/// by sex leans half way. The plow takes it the rest of the way.
const PLOWLESS: f32 = 0.5;
/// A daughter's dowry, next to a son's share of the grain.
const DOWRY: f32 = 0.5;
/// How far a people splits estates when it first has any custom at all.
const FIRST_SPLIT: f32 = 1.0;

/// How a people passes on its land, each 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Custom {
    /// How far an estate is shared out among the children, against going whole to the eldest.
    pub split: f32,
    /// How far land goes to sons only, with dowries for the daughters.
    pub sons: f32,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Estates shared out among heirs, kept whole by the eldest where they could have been
    /// shared, and plots that went to someone other than the first heir.
    pub split: u32,
    pub whole: u32,
    pub plots_shared: u32,
    /// Daughters given a dowry in place of land, and the grain it came to.
    pub dowries: u32,
    pub dowered: f64,
}

/// How peoples stand at a year's end.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Year {
    /// Mean customs, weighted by people.
    pub split: f32,
    pub sons: f32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.inheritance && world.cfg.farming
}

/// A people's custom, where it has one.
pub(crate) fn custom(world: &World, tribe: u32) -> Option<Custom> {
    world.heirship.get(&tribe).copied()
}

/// What heads of the tribe at `t` would do, and what work and the plow say of sons.
fn leaning(world: &World, t: usize) -> (Option<f32>, f32) {
    let tribe = &world.tribes[t];
    let (mut share, mut heads) = (0.0f32, 0u32);
    let (mut plowing, mut farming, mut held) = (0u32, 0u32, 0u32);
    for &id in &tribe.members {
        let s = world.sim(id);
        if s.alive && !s.fields.is_empty() {
            farming += 1;
            held += s.fields.iter().map(|f| f.plots).sum::<u32>();
        }
    }
    let usual = held as f32 / farming.max(1) as f32;
    for &id in &tribe.members {
        let s = world.sim(id);
        if !s.alive || s.fields.is_empty() {
            continue;
        }
        plowing += (tech::knows(s.knows, Tech::Plow) && s.herd[herds::CATTLE] >= 1.0) as u32;
        let children = s.children.iter().filter(|&&c| world.sim(c).alive && world.sim(c).bond.is_none() && world.sim(c).tribe == s.tribe).count();
        if children < 2 {
            continue;
        }
        let plots: u32 = s.fields.iter().map(|f| f.plots).sum();
        heads += 1;
        share += (plots as f32 / children as f32 >= ENOUGH * usual) as u32 as f32;
    }
    let split = (heads > 0).then(|| share / heads as f32 * (1.0 - KEEP_WHOLE * tribe.customs[culture::HIERARCHY]));
    let plow = if farming > 0 { plowing as f32 / farming as f32 } else { 0.0 };
    let division = tribe.customs[culture::DIVISION];
    (split, PLOWLESS * division + plow * (1.0 - PLOWLESS * division))
}

/// A year has gone by: each people's custom drifts toward what its heads would do.
pub(crate) fn new_year(world: &mut World) {
    if !on(world) {
        return;
    }
    let mut seen = Vec::with_capacity(world.tribes.len());
    for t in 0..world.tribes.len() {
        let id = world.tribes[t].id;
        seen.push(id);
        if world.tribes[t].members.iter().all(|&m| world.sim(m).fields.is_empty()) && !world.heirship.contains_key(&id) {
            continue;
        }
        let (split, sons) = leaning(world, t);
        let c = world.heirship.entry(id).or_insert(Custom { split: FIRST_SPLIT, sons });
        if let Some(split) = split {
            c.split += DRIFT * (split - c.split);
        }
        c.sons += DRIFT * (sons - c.sons);
    }
    seen.sort_unstable();
    world.heirship.retain(|id, _| seen.binary_search(id).is_ok());
}

/// Who shares in a dead farmer's estate under their people's custom, among `staying`: those who
/// get land, eldest first, and daughters who get a dowry instead. Nothing where the custom leaves
/// it to `farm::heir`: a partner with children to raise, or a single heir.
pub(crate) fn heirs(world: &World, dead: SimId, staying: &[SimId]) -> Option<(Vec<SimId>, Vec<SimId>)> {
    let here = |id: SimId| world.sim(id).alive && world.sim(id).is_adult() && world.sim(id).bond.is_none() && staying.contains(&id);
    let d = world.sim(dead);
    let c = custom(world, d.tribe)?;
    let raising = d.children.iter().any(|&c| world.sim(c).alive && !world.sim(c).is_adult());
    if raising && crate::marriage::spouses(d).into_iter().any(here) {
        return None;
    }
    let mut kids: Vec<SimId> = d.children.iter().copied().filter(|&c| here(c)).collect();
    kids.sort_by_key(|&c| (std::cmp::Reverse(world.sim(c).age), c));
    let (sons, daughters): (Vec<SimId>, Vec<SimId>) = kids.iter().partition(|&&c| !world.sim(c).is_female());
    let (mut land, dowered) = if c.sons >= 0.5 && !sons.is_empty() { (sons, daughters) } else { (kids, Vec::new()) };
    if c.split < 0.5 {
        land.truncate(1);
    }
    (land.len() + dowered.len() > 1 || land.first().is_some_and(|&h| Some(h) != farm::heir(world, dead, staying))).then_some((land, dowered))
}

/// Fields shared out among `n` heirs, plot by plot, the first heir first, so that each ends up with
/// as near the same as whole plots allow.
fn share_out(fields: Vec<Field>, n: usize) -> Vec<Vec<Field>> {
    let mut out: Vec<Vec<Field>> = vec![Vec::new(); n];
    let mut had = vec![0u32; n];
    for f in fields {
        let mut parts = vec![0u32; n];
        for _ in 0..f.plots {
            let i = (0..n).min_by_key(|&i| (had[i] + parts[i], i)).unwrap_or(0);
            parts[i] += 1;
        }
        for (i, p) in parts.into_iter().enumerate() {
            if p > 0 {
                had[i] += p;
                out[i].push(Field { plots: p, ..f });
            }
        }
    }
    out
}

/// The estate goes to those who share in it. Returns the first heir, who takes on the leases, the
/// dues, the pits and the records along with their share.
pub(crate) fn pass_on(world: &mut World, dead: SimId, fields: Vec<Field>, grain: f32, (land, dowered): (Vec<SimId>, Vec<SimId>)) -> Option<SimId> {
    let first = *land.first().or(dowered.first())?;
    let seed = world.sim(dead).seed;
    let plots: u32 = fields.iter().map(|f| f.plots).sum();
    let shares = if land.is_empty() { Vec::new() } else { share_out(fields, land.len()) };
    let weight = land.len() as f32 + DOWRY * dowered.len() as f32;
    let son = grain / weight.max(1.0);
    let t = &mut world.stats.inheritance;
    if land.len() > 1 {
        t.split += 1;
        t.plots_shared += plots - shares.first().map_or(0, |f| f.iter().map(|f| f.plots).sum::<u32>());
    }
    t.dowries += dowered.len() as u32;
    t.dowered += f64::from(DOWRY * son) * dowered.len() as f64;
    for (&h, fields) in land.iter().zip(shares) {
        farm::take_over(world, h, fields, son, seed);
    }
    for &h in &dowered {
        farm::take_over(world, h, Vec::new(), DOWRY * son, seed);
    }
    Some(first)
}

/// A whole estate kept by the eldest where there were others it could have gone to.
pub(crate) fn kept_whole(world: &mut World, dead: SimId, staying: &[SimId]) {
    if !on(world) || custom(world, world.sim(dead).tribe).is_none_or(|c| c.split >= 0.5) {
        return;
    }
    let others = world.sim(dead).children.iter().filter(|&&c| world.sim(c).alive && world.sim(c).is_adult() && staying.contains(&c)).count();
    if others > 1 {
        world.stats.inheritance.whole += 1;
    }
}

pub(crate) fn year(world: &World) -> Year {
    let (mut split, mut sons, mut n) = (0.0f32, 0.0f32, 0.0f32);
    for t in &world.tribes {
        if let Some(c) = custom(world, t.id) {
            let k = t.members.len() as f32;
            (split, sons, n) = (split + k * c.split, sons + k * c.sons, n + k);
        }
    }
    if n > 0.0 { Year { split: split / n, sons: sons / n } } else { Year::default() }
}

pub(crate) const CSV_HEAD: &str = ",heirs_split,land_to_sons";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{:.3},{:.3}", self.split, self.sons)
    }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.inheritance;
    let y = year(world);
    let mut splits: BTreeMap<u8, u32> = BTreeMap::new();
    for c in world.heirship.values() {
        *splits.entry(u8::from(c.split >= 0.5) + 2 * u8::from(c.sons >= 0.5)).or_default() += 1;
    }
    let count = |k: u8| splits.get(&k).copied().unwrap_or(0);
    format!(
        "Inheritance: {} estates shared out among heirs ({} plots to younger ones) and {} kept whole by the eldest; {} daughters dowered with {:.0} food in place of land. Peoples now: {} share among all children, {} among sons, {} leave it to the eldest child, {} to the eldest son (custom of sharing {:.2}, of land to sons {:.2}, by head)",
        t.split, t.plots_shared, t.whole, t.dowries, t.dowered, count(1), count(3), count(0), count(2), y.split, y.sons
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(plots: u32) -> Field {
        Field { cell: 0, plots, sown: None, growth: 0.0, seed: 0.5, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() }
    }

    #[test]
    fn plots_are_shared_as_evenly_as_whole_plots_allow() {
        let out = share_out(vec![field(3), field(2)], 2);
        let sums: Vec<u32> = out.iter().map(|f| f.iter().map(|f| f.plots).sum()).collect();
        assert_eq!(sums, [3, 2]);
        let out = share_out(vec![field(1)], 3);
        assert_eq!(out.iter().map(Vec::len).collect::<Vec<_>>(), [1, 0, 0], "a single plot isn't cut");
    }

    #[test]
    fn csv_columns_match_header() {
        assert_eq!(Year::default().csv().matches(',').count(), CSV_HEAD.matches(',').count());
    }
}
