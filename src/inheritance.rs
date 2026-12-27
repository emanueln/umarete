//! Who gets the land: customs of inheritance, and what comes of them.
//!
//! Without this a dead farmer's fields go whole to one heir, son or daughter alike (see
//! `farm::heir`). Peoples differed far more than that, and it mattered.
//!
//! **Splitting or keeping it whole.** Each people has a custom (`Custom::split`, 0 to 1) of how
//! often an estate is shared out among the children. Where it is, every child who is grown, free
//! and at home gets a share of the plots, and farms grow smaller with every generation. Where it
//! isn't, the eldest gets it all, and the others have to find land of their own, marry into some,
//! or do without. Nobody sets the custom. A household head with several children weighs what each
//! of them would be left with: a share of the farm, and whatever ground is still open to clear
//! beside it. Where that would come to three quarters of what a household of their people usually
//! works, a younger child can still make a living, and the head would share the farm out. Where the
//! good land near camp has all been taken and shares would be too small to live on, the head would
//! keep it whole, and the others would have to go. A people's custom drifts each year toward the
//! share of its heads who would share, and more slowly where some are held to be born above others
//! (`culture::HIERARCHY`), whose great families keep what they have together.
//!
//! When a farmer dies, custom and their own reckoning both have a say. The estate is shared out
//! with a chance halfway between how often their people shares and whether shares, with the ground
//! still open, would keep the younger children: so a people at a custom of one half shares three
//! estates in four where they would and one in four where they would not. Peoples sit at every
//! custom between, and the two ways of doing it live side by side.
//!
//! **Sons and daughters.** A second custom (`Custom::sons`) says how often land goes to sons only.
//! Where it does, daughters get a share of the grain as a dowry instead, half of what a son gets,
//! and the land stays with the sons. Where nobody plows it leans as far as half of how far a people
//! splits work by sex (`culture::DIVISION`). The plow takes it the rest of the way: a plow behind oxen
//! is men's work, and where men work the fields the fields come to be theirs.
//!
//! A partner left with children to raise keeps everything, as before, and so do estates with a
//! single heir. Nobody gets less than a whole plot. Daughter peoples come to their own customs from
//! where they stand.
//!
//! The chances are rolled on `World::heirship_rng`. With `--no-inheritance` every estate goes whole
//! to the eldest, as before.

use std::collections::BTreeMap;

use rand::Rng;

use crate::camp;
use crate::culture;
use crate::farm::{self, Field};
use crate::herds;
use crate::sim::SimId;
use crate::tech::{self, Tech};
use crate::world::World;

/// Share of what a household of their people usually works that a child must be left with, share
/// and open ground together, for a head to share a farm out rather than keep it whole.
const ENOUGH: f32 = 0.75;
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
/// How far custom, against a dying farmer's own reckoning, decides whether their estate is shared.
const CUSTOM: f32 = 0.5;

/// How a people passes on its land, and how it stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Custom {
    /// How often an estate is shared out among the children, against going whole to the eldest,
    /// 0 to 1.
    pub split: f32,
    /// How often land goes to sons only, with dowries for the daughters, 0 to 1.
    pub sons: f32,
    /// Plots a household of the people usually works, and plots still open to clear in its range
    /// for each of them, as of the last new year. Poorer ground than they work counts for less,
    /// and so does ground far from camp, as the walk takes from the work.
    pub usual: f32,
    pub open: f32,
}

impl Custom {
    /// Whether `plots` shared among `heirs`, with the ground still open, leave each enough to live on.
    fn enough(&self, plots: u32, heirs: usize) -> bool {
        plots as f32 / heirs.max(1) as f32 + self.open >= ENOUGH * self.usual
    }

    /// Whether younger children could clear a farm of their own without any share at all.
    fn roomy(&self) -> bool {
        self.open >= ENOUGH * self.usual
    }
}

/// Estates of two plots or more that had more than one heir, and how many of them were shared out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Estates {
    pub heirs: u32,
    pub shared: u32,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Estates of two plots or more with two or more grown children at home to take them, where
    /// land was still open to clear and where it had run short.
    pub open: Estates,
    pub scarce: Estates,
    /// Estates of a single plot with more than one heir, which nobody cuts.
    pub single: u32,
    /// Plots that went to someone other than the first heir.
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

/// How the tribe at `t` stands: what its heads would do, and what work and the plow say of sons,
/// with the usual farm and the open ground in `c`.
fn leaning(world: &World, t: usize, c: &mut Custom) -> (Option<f32>, f32) {
    let tribe = &world.tribes[t];
    let (mut share, mut heads) = (0u32, 0u32);
    let (mut plowing, mut farming, mut held) = (0u32, 0u32, 0u32);
    let land = &world.land;
    let mut worked = 0.0f32;
    for &id in &tribe.members {
        let s = world.sim(id);
        if s.alive && !s.fields.is_empty() {
            farming += 1;
            held += s.fields.iter().map(|f| f.plots).sum::<u32>();
            worked += s.fields.iter().map(|f| f.plots as f32 * land.fertility.arable(f.cell)).sum::<f32>();
        }
    }
    // Ground counts for as much as it would bring next to what is worked already, and for less
    // the further it is to walk.
    let good = worked / held.max(1) as f32;
    let worth = |c: usize| if good > 0.0 { (land.fertility.arable(c) / good).min(1.0) } else { 1.0 } * camp::field_walk_from(world, tribe.camp, c);
    let room: f32 = tribe.cells.iter().filter(|c| !tribe.groves.contains(c)).map(|&c| land.room(c) as f32 * worth(c)).sum();
    c.usual = held as f32 / farming.max(1) as f32;
    c.open = room / farming.max(1) as f32;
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
        heads += 1;
        share += c.enough(s.fields.iter().map(|f| f.plots).sum(), children) as u32;
    }
    let split = (heads > 0).then(|| share as f32 / heads as f32 * (1.0 - KEEP_WHOLE * tribe.customs[culture::HIERARCHY]));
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
        let fresh = !world.heirship.contains_key(&id);
        let mut c = world.heirship.get(&id).copied().unwrap_or_default();
        let (split, sons) = leaning(world, t, &mut c);
        if fresh {
            (c.split, c.sons) = (FIRST_SPLIT, sons);
        }
        if let Some(split) = split {
            c.split += DRIFT * (split - c.split);
        }
        c.sons += DRIFT * (sons - c.sons);
        world.heirship.insert(id, c);
    }
    seen.sort_unstable();
    world.heirship.retain(|id, _| seen.binary_search(id).is_ok());
}

/// Who shares in a dead farmer's estate of `plots` under their people's custom, among `staying`:
/// those who get land, eldest first, and daughters who get a dowry instead. Nothing where it is
/// left to `farm::heir`: a partner with children to raise, or a single heir.
pub(crate) fn heirs(world: &mut World, dead: SimId, plots: u32, staying: &[SimId]) -> Option<(Vec<SimId>, Vec<SimId>)> {
    let here = |id: SimId| world.sim(id).alive && world.sim(id).is_adult() && world.sim(id).bond.is_none() && staying.contains(&id);
    let d = world.sim(dead);
    let c = custom(world, d.tribe)?;
    let raising = d.children.iter().any(|&c| world.sim(c).alive && !world.sim(c).is_adult());
    if raising && crate::marriage::spouses(d).into_iter().any(here) {
        return None;
    }
    let mut kids: Vec<SimId> = d.children.iter().copied().filter(|&c| here(c)).collect();
    if kids.len() < 2 {
        return None;
    }
    kids.sort_by_key(|&c| (std::cmp::Reverse(world.sim(c).age), c));
    let (sons, daughters): (Vec<SimId>, Vec<SimId>) = kids.iter().partition(|&&c| !world.sim(c).is_female());
    let to_sons = !sons.is_empty() && !daughters.is_empty() && world.heirship_rng.gen_bool(f64::from(c.sons.clamp(0.0, 1.0)));
    let (mut land, dowered) = if to_sons { (sons, daughters) } else { (kids, Vec::new()) };
    // Nobody gets less than a whole plot.
    land.truncate(plots.max(1) as usize);
    if land.len() > 1 {
        let chance = CUSTOM * c.split + (1.0 - CUSTOM) * f32::from(u8::from(c.enough(plots, land.len())));
        if !world.heirship_rng.gen_bool(f64::from(chance.clamp(0.0, 1.0))) {
            land.truncate(1);
        }
    }
    let t = &mut world.stats.inheritance;
    if plots == 1 {
        t.single += 1;
    } else if plots > 1 {
        let e = if c.roomy() { &mut t.open } else { &mut t.scarce };
        e.heirs += 1;
        e.shared += u32::from(land.len() > 1);
    }
    Some((land, dowered))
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

/// Share out the land and grain. The eldest land heir takes on the household's obligations.
pub(crate) fn pass_on(world: &mut World, dead: SimId, fields: Vec<Field>, grain: f32, (land, dowered): (Vec<SimId>, Vec<SimId>)) {
    let seed = world.sim(dead).seed;
    let plots: u32 = fields.iter().map(|f| f.plots).sum();
    let shares = share_out(fields, land.len());
    let weight = land.len() as f32 + DOWRY * dowered.len() as f32;
    let son = grain / weight;
    let t = &mut world.stats.inheritance;
    if land.len() > 1 {
        t.plots_shared += plots - shares[0].iter().map(|f| f.plots).sum::<u32>();
    }
    if son > 0.0 {
        t.dowries += dowered.len() as u32;
        t.dowered += f64::from(DOWRY * son) * dowered.len() as f64;
    }
    for (&h, fields) in land.iter().zip(shares) {
        farm::take_over(world, h, fields, son, seed);
        if h != land[0] {
            crate::crops::share_seed(world, dead, h);
        }
    }
    for &h in &dowered {
        farm::take_over(world, h, Vec::new(), DOWRY * son, seed);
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
    let mut kinds: BTreeMap<u8, u32> = BTreeMap::new();
    let (mut usual, mut open, mut n) = (0.0f32, 0.0f32, 0.0f32);
    for tribe in &world.tribes {
        if let Some(c) = custom(world, tribe.id) {
            *kinds.entry(u8::from(c.split >= 0.5) + 2 * u8::from(c.sons >= 0.5)).or_default() += 1;
            let k = tribe.members.len() as f32;
            (usual, open, n) = (usual + k * c.usual, open + k * c.open, n + k);
        }
    }
    let count = |k: u8| kinds.get(&k).copied().unwrap_or(0);
    let heirs = t.open.heirs + t.scarce.heirs;
    let shared = t.open.shared + t.scarce.shared;
    format!(
        "Inheritance: of {} estates with land and more than one grown child at home to take it, {} were divided among them ({} plots to younger ones) and {} went whole to one heir, {} of those a single plot, which nobody cuts. Of the {} of two plots or more, {} of {} were divided where land was still open to clear and {} of {} where it had run short. {} daughters dowered with {:.0} food in place of land. Peoples now: {} mostly share among all children, {} among sons, {} mostly leave it to the eldest child, {} to the eldest son (custom of sharing {:.2}, of land to sons {:.2}, by head; a usual farm of {:.1} plots and {:.1} more open to clear for each)",
        heirs + t.single, shared, t.plots_shared, heirs + t.single - shared, t.single, heirs, t.open.shared, t.open.heirs, t.scarce.shared, t.scarce.heirs,
        t.dowries, t.dowered, count(1), count(3), count(0), count(2), y.split, y.sons, usual / n.max(1.0), open / n.max(1.0)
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
    fn younger_children_weigh_their_share_and_the_open_ground() {
        let full = Custom { usual: 4.0, open: 0.0, ..Custom::default() };
        assert!(full.enough(6, 2), "three plots each is three quarters of a usual farm");
        assert!(!full.enough(4, 2), "with nothing left to clear, two plots each isn't");
        assert!(!full.roomy());
        let open = Custom { open: 1.5, ..full };
        assert!(open.enough(6, 4), "a plot and a half each, with as much to clear beside it, will do");
        assert!(!open.roomy());
        assert!(Custom { open: 3.0, ..full }.roomy());
    }

    #[test]
    fn csv_columns_match_header() {
        assert_eq!(Year::default().csv().matches(',').count(), CSV_HEAD.matches(',').count());
    }
}
