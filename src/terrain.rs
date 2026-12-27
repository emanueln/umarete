//! The shape of a hex map, about the size of Cyprus: a mainland and an island or
//! two across a strait, a ridge with a pass or two through it, and woods, hills
//! and a desert in between. A river or two wind down from the high ground to the
//! sea, along the edges between hexes, so their banks are ground of any kind.
//!
//! What each kind of ground is good for is worked out where it matters: wild
//! food in `wild`, crops in `farm`, pasture in `herds`, and the way across it in
//! `trade`.

use crate::land::{self, Terrain};
use rand::Rng;
use rand::seq::SliceRandom;
use std::collections::{BTreeMap, BTreeSet};

/// Fewest parcels of land on which a people can live cut off from everyone else.
pub const VIABLE_ISLAND: usize = 16;
/// Smallest maps with room for one island, and for two.
const ONE_ISLAND: usize = 12;
const TWO_ISLANDS: usize = 16;
/// Share of the map under water, and of the land that is each kind of ground.
/// The rest is plains.
const SEA: f32 = 0.23;
const MOUNTAIN: f32 = 0.10;
const DESERT: f32 = 0.10;
const HILLS: f32 = 0.14;
const FOREST: f32 = 0.225;
/// How far off each of those a map may be, and how many are tried for a good one.
const LEEWAY: f32 = 0.021;
/// Share of the land that lies on a river, about, and the least and the most of it.
const RIVERSIDE: f32 = 0.13;
const LEAST_RIVERSIDE: f32 = 0.09;
const MOST_RIVERSIDE: f32 = 0.17;
const TRIES: usize = 100;
/// Steps from an island within which the mainland keeps its coast, so that the
/// strait stays narrow.
const STRAIT_COAST: usize = 4;

/// What came of the lie of the land, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Journeys with a load, attacks, and claims to land that went over water.
    pub sea_crossings: u32,
    /// Founding lines that met for the first time across a strait, one of them
    /// on an island and the other on the mainland; and the year the first two did.
    pub first_contacts: u32,
    pub first_contact_year: Option<u32>,
    /// Person-months in the mountains without warm clothes.
    pub mountain_cold_months: u32,
    /// Bridges built over rivers, and water mills finished.
    pub bridges_built: u32,
    pub mills_built: u32,
}

/// The lie of the land.
#[derive(Clone, Debug, PartialEq)]
pub struct Lie {
    pub terrain: Vec<Terrain>,
    /// The pairs of adjacent parcels that rivers run between: one river after
    /// another, each from its spring to the sea.
    pub rivers: Vec<(usize, usize)>,
}

/// A map of `side` by `side` hexes.
pub fn generate(side: usize, rng: &mut impl Rng) -> Lie {
    let mut map = Map::attempt(side, rng);
    for _ in 1..TRIES {
        if side < ONE_ISLAND || map.is_good() {
            break;
        }
        map = Map::attempt(side, rng);
    }
    Lie { terrain: map.of, rivers: map.rivers }
}

/// The course of a river that rises beside the first of some parcels, runs along each of the others in turn, and then
/// takes the shortest way to the sea: the pairs of parcels it runs between. None if there is no such way.
pub(crate) fn course(side: usize, terrain: &[Terrain], by: &[usize]) -> Option<Vec<(usize, usize)>> {
    let map = Map { side, of: terrain.to_vec(), isle: Vec::new(), islands: 0, rivers: Vec::new() };
    let wet = |c: &Corner| c.iter().any(|&x| map.is(x, Terrain::Sea));
    let mut springs: BTreeSet<Corner> = BTreeSet::new();
    for a in map.around(*by.first()?) {
        for b in map.around(a).into_iter().filter(|&b| map.apart(by[0], b) == 1) {
            let mut corner = [by[0], a, b];
            corner.sort_unstable();
            springs.extend(Some(corner).filter(|c| !wet(c)));
        }
    }
    let mut from: Vec<Corner> = springs.into_iter().collect();
    let mut been: BTreeSet<Corner> = BTreeSet::new();
    let mut course = Vec::new();
    for to in by[1..].iter().map(Some).chain([None]) {
        let there = |c: &Corner| to.map_or_else(|| wet(c), |p| c.contains(p) && !wet(c));
        // Outwards from where it has come to, never back over its own bed.
        let mut back: BTreeMap<Corner, Option<Bed>> = from.iter().map(|&c| (c, None)).collect();
        let (mut reached, mut i) = (from, 0);
        let mut at = loop {
            let at = *reached.get(i)?;
            if there(&at) {
                break at;
            }
            i += 1;
            for k in (0..3).filter(|_| !wet(&at)) {
                let (a, b) = (at[(k + 1) % 3], at[(k + 2) % 3]);
                if let Some(next) = map.along([a, b], at[k]).filter(|c| !back.contains_key(c) && !been.contains(c)) {
                    back.insert(next, Some((at, (a, b))));
                    reached.push(next);
                }
            }
        };
        from = vec![at];
        let mut leg = Vec::new();
        while let Some((before, banks)) = back[&at] {
            leg.push(banks);
            been.insert(at);
            at = before;
        }
        been.insert(at);
        course.extend(leg.into_iter().rev());
    }
    (!course.is_empty()).then_some(course)
}

/// Which stretch of connected land each parcel belongs to (none for the sea),
/// and how large each is.
pub fn landmasses(side: usize, terrain: &[Terrain]) -> (Vec<Option<usize>>, Vec<usize>) {
    let mut of = vec![None; terrain.len()];
    let mut sizes = Vec::new();
    for start in 0..terrain.len() {
        if terrain[start] == Terrain::Sea || of[start].is_some() {
            continue;
        }
        let mut reached = vec![start];
        of[start] = Some(sizes.len());
        let mut i = 0;
        while i < reached.len() {
            for n in land::hex_neighbours(side, reached[i]) {
                if terrain[n] != Terrain::Sea && of[n].is_none() {
                    of[n] = Some(sizes.len());
                    reached.push(n);
                }
            }
            i += 1;
        }
        sizes.push(reached.len());
    }
    (of, sizes)
}

/// A map in the making.
struct Map {
    side: usize,
    of: Vec<Terrain>,
    /// Parcels meant for islands.
    isle: Vec<bool>,
    islands: usize,
    rivers: Vec<(usize, usize)>,
}

/// A corner where three hexes meet, in order. A river runs from one to the next:
/// two of them share an edge if they have two hexes in common, those on its banks.
type Corner = [usize; 3];

/// The corner a river came to another from, and the parcels on either bank on the way.
type Bed = (Corner, (usize, usize));

/// Where a river goes on to from a corner on its way to the sea.
struct Down {
    /// How high the corner lies, and how many edges it is from the sea.
    height: f32,
    steps: usize,
    /// The next corner, and the parcels on either bank, none by the sea.
    next: Option<(Corner, (usize, usize))>,
}

impl Map {
    fn attempt(side: usize, rng: &mut impl Rng) -> Map {
        let mut map = Map { side, of: vec![Terrain::Plains; side * side], isle: vec![false; side * side], islands: 0, rivers: Vec::new() };
        map.raise_islands(rng);
        map.flood(rng);
        let passes = map.raise_ridge(rng);
        map.run_rivers(rng);
        map.dry_out(rng);
        map.roll_hills(passes, rng);
        map.grow_woods(rng);
        map
    }

    fn cells(&self) -> std::ops::Range<usize> {
        0..self.of.len()
    }

    fn around(&self, c: usize) -> land::Around {
        land::hex_neighbours(self.side, c)
    }

    fn apart(&self, a: usize, b: usize) -> usize {
        land::hex_steps(self.side, a, b)
    }

    fn is(&self, c: usize, kind: Terrain) -> bool {
        self.of[c] == kind
    }

    fn count(&self, kind: Terrain) -> usize {
        self.of.iter().filter(|&&t| t == kind).count()
    }

    fn land(&self) -> usize {
        self.of.len() - self.count(Terrain::Sea)
    }

    /// Parcels that make up a share of the land.
    fn share(&self, share: f32) -> usize {
        (share * self.land() as f32).round() as usize
    }

    /// Plains on the mainland, nothing else made of them yet.
    fn open(&self, c: usize) -> bool {
        self.is(c, Terrain::Plains) && !self.isle[c]
    }

    fn coastal(&self, c: usize) -> bool {
        self.around(c).iter().any(|&n| self.is(n, Terrain::Sea))
    }

    /// Steps to the nearest of a kind of ground as the crow flies, or `none`.
    fn nearest(&self, c: usize, kind: Terrain, none: usize) -> usize {
        self.cells().filter(|&x| self.is(x, kind)).map(|x| self.apart(c, x)).min().unwrap_or(none)
    }

    /// A patch of about `size` parcels that `may` be used, grown out from `seed`.
    fn patch(&self, seed: usize, size: usize, may: impl Fn(usize) -> bool, rng: &mut impl Rng) -> Vec<usize> {
        let mut patch = vec![seed];
        let mut edge: Vec<(f32, usize)> = Vec::new();
        while patch.len() < size {
            for n in self.around(patch[patch.len() - 1]) {
                if may(n) && !patch.contains(&n) && !edge.iter().any(|e| e.1 == n) {
                    edge.push((self.apart(seed, n) as f32 + rng.gen_range(0.0..1.5), n));
                }
            }
            let Some(next) = (0..edge.len()).min_by(|&a, &b| edge[a].0.total_cmp(&edge[b].0)) else { break };
            patch.push(edge.swap_remove(next).1);
        }
        patch
    }

    /// The easiest ways from a parcel over open ground, where each costs what
    /// `cost` says: what it takes to get to each parcel, in steps, and from where.
    fn ways(&self, from: usize, may: impl Fn(usize) -> bool, cost: &[f32]) -> Vec<Option<(usize, usize)>> {
        let mut best = vec![f32::INFINITY; self.of.len()];
        let mut back: Vec<Option<(usize, usize)>> = vec![None; self.of.len()];
        let mut open = vec![from];
        (best[from], back[from]) = (0.0, Some((0, from)));
        while let Some(i) = (0..open.len()).min_by(|&a, &b| best[open[a]].total_cmp(&best[open[b]])) {
            let c = open.swap_remove(i);
            let steps = back[c].map_or(0, |b| b.0);
            for n in self.around(c) {
                if may(n) && best[c] + cost[n] < best[n] {
                    (best[n], back[n]) = (best[c] + cost[n], Some((steps + 1, c)));
                    if !open.contains(&n) {
                        open.push(n);
                    }
                }
            }
        }
        back
    }

    fn path(back: &[Option<(usize, usize)>], to: usize) -> Vec<usize> {
        let mut path = vec![to];
        while let Some((steps, from)) = back[path[path.len() - 1]].filter(|b| b.0 > 0) {
            debug_assert!(steps < back.len());
            path.push(from);
        }
        path.reverse();
        path
    }

    /// Islands in corners of the map, with a strait around each.
    fn raise_islands(&mut self, rng: &mut impl Rng) {
        let wanted = match self.side {
            s if s >= TWO_ISLANDS => 1 + rng.gen_bool(0.5) as usize,
            s if s >= ONE_ISLAND => 1,
            _ => 0,
        };
        let mut corners = [(false, false), (true, false), (false, true), (true, true)];
        corners.shuffle(rng);
        for (right, bottom) in corners.into_iter().take(wanted) {
            let mut at = |far: bool| {
                let i = 1 + crate::maths::pick(rng, 2);
                if far { self.side - 1 - i } else { i }
            };
            let seed = at(bottom) * self.side + at(right);
            let most = if self.side >= TWO_ISLANDS { VIABLE_ISLAND + 8 } else { VIABLE_ISLAND + 1 };
            let size = VIABLE_ISLAND + crate::maths::pick(rng, most - VIABLE_ISLAND + 1);
            let clear = |c: usize| self.cells().all(|x| !self.isle[x] || self.apart(x, c) > 4);
            let patch = self.patch(seed, size, clear, rng);
            for &c in &patch {
                self.isle[c] = true;
            }
            self.islands += 1;
        }
        for c in self.cells() {
            let off = self.cells().filter(|&x| self.isle[x]).map(|x| self.apart(x, c)).min().unwrap_or(usize::MAX);
            // Here and there a strait is two parcels wide.
            if off == 1 || off == 2 && rng.gen_bool(0.2) {
                self.of[c] = Terrain::Sea;
            }
        }
        // Scraps of the mainland that the straits cut off go under.
        let (mass, sizes) = landmasses(self.side, &self.of);
        let main = (0..sizes.len()).max_by_key(|&i| sizes[i]);
        for (c, mass) in mass.into_iter().enumerate() {
            if !self.isle[c] && mass != main {
                self.of[c] = Terrain::Sea;
            }
        }
    }

    /// The sea eats into the edges of the mainland, without cutting it in two.
    fn flood(&mut self, rng: &mut impl Rng) {
        let target = (SEA * self.of.len() as f32).round() as usize;
        let edge = |c: usize| {
            let (x, y) = (c % self.side, c / self.side);
            x.min(y).min(self.side - 1 - x).min(self.side - 1 - y)
        };
        let mut order: Vec<(f32, usize)> = self
            .cells()
            .filter(|&c| self.open(c) && self.cells().all(|x| !self.isle[x] || self.apart(x, c) > STRAIT_COAST))
            .map(|c| (1.5 * edge(c) as f32 + rng.gen_range(0.0..3.0), c))
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let masses = landmasses(self.side, &self.of).1.len();
        while self.count(Terrain::Sea) < target {
            let next = order.iter().position(|&(_, c)| {
                (edge(c) == 0 || self.coastal(c)) && {
                    let mut without = self.of.clone();
                    without[c] = Terrain::Sea;
                    landmasses(self.side, &without).1.len() == masses
                }
            });
            let Some(next) = next else { break };
            self.of[order.remove(next).1] = Terrain::Sea;
        }
    }

    /// A ridge across the middle of the mainland. Returns the passes through it.
    fn raise_ridge(&mut self, rng: &mut impl Rng) -> Vec<usize> {
        let main: Vec<usize> = self.cells().filter(|&c| self.open(c)).collect();
        let target = self.share(MOUNTAIN);
        if main.is_empty() || target == 0 {
            return Vec::new();
        }
        let centre = |cells: &[usize]| {
            let (x, y) = cells.iter().map(|&c| land::hex_centre(self.side, c)).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
            (x / cells.len() as f32, y / cells.len() as f32)
        };
        let middle = centre(&main);
        let span = 0.65 * self.side as f32;
        let off = |&(a, b): &(usize, usize)| {
            let m = centre(&[a, b]);
            (m.0 - middle.0).abs() + (m.1 - middle.1).abs() + 2.0 * (self.apart(a, b) as f32 - span).abs()
        };
        let pairs: Vec<(usize, usize)> = (0..40).map(|_| (main[crate::maths::pick(rng, main.len())], main[crate::maths::pick(rng, main.len())])).collect();
        let Some((from, to)) = pairs.into_iter().min_by(|a, b| off(a).total_cmp(&off(b))) else { return Vec::new() };
        let cost: Vec<f32> = self.cells().map(|_| rng.gen_range(1.0..2.5)).collect();
        let mut ridge = Self::path(&self.ways(from, |c| self.open(c), &cost), to);
        ridge.truncate(target.max(1));
        let passes: Vec<usize> = match ridge.len() {
            0..5 => Vec::new(),
            n if n < 10 || rng.gen_bool(0.5) => vec![ridge[n / 2]],
            n => vec![ridge[n / 3], ridge[2 * n / 3]],
        };
        for &c in &ridge {
            self.of[c] = Terrain::Mountain;
        }
        for &c in &passes {
            self.of[c] = Terrain::Hills;
        }
        while self.count(Terrain::Mountain) < target {
            // The ridge stays thin beside a pass, or there would be no way through.
            let beside = |c: usize| self.around(c).iter().any(|&n| self.is(n, Terrain::Mountain));
            let wider: Vec<usize> = self.cells().filter(|&c| self.open(c) && beside(c) && passes.iter().all(|&p| self.apart(p, c) > 1)).collect();
            let Some(&c) = wider.choose(rng) else { break };
            self.of[c] = Terrain::Mountain;
        }
        passes
    }

    /// The other end of the edge between two hexes that starts at a corner, if it
    /// is on the map.
    fn along(&self, [a, b]: [usize; 2], other: usize) -> Option<Corner> {
        let there = self.around(a).into_iter().find(|&n| n != other && self.apart(n, b) == 1)?;
        let mut corner = [a, b, there];
        corner.sort_unstable();
        Some(corner)
    }

    /// Which way water runs off the mainland, from every corner it can leave: the
    /// land rises from the sea unevenly, most of all towards the ridge, and always
    /// somewhere, so whoever follows it down comes out at the sea. The corners that
    /// are `taken` are left out.
    fn drainage(&self, taken: &[Corner], rng: &mut impl Rng) -> BTreeMap<Corner, Down> {
        let mainland = |c: usize| !self.is(c, Terrain::Sea) && !self.isle[c];
        let mut down: BTreeMap<Corner, Down> = BTreeMap::new();
        for a in self.cells() {
            for b in self.around(a) {
                for c in self.around(b).into_iter().filter(|&c| c > b && b > a && self.apart(a, c) == 1) {
                    let banks = [a, b, c].into_iter().filter(|&x| mainland(x)).count();
                    if banks == 2 && [a, b, c].iter().any(|&x| self.is(x, Terrain::Sea)) && !taken.contains(&[a, b, c]) {
                        down.insert([a, b, c], Down { height: 0.0, steps: 0, next: None });
                    }
                }
            }
        }
        let mut open: Vec<Corner> = down.keys().copied().collect();
        let mut done: BTreeSet<Corner> = BTreeSet::new();
        while let Some(i) = (0..open.len()).min_by(|&a, &b| down[&open[a]].height.total_cmp(&down[&open[b]].height)) {
            let at = open.swap_remove(i);
            done.insert(at);
            let (height, steps) = (down[&at].height, down[&at].steps);
            for k in 0..3 {
                let (a, b) = (at[(k + 1) % 3], at[(k + 2) % 3]);
                let Some(up) = self.along([a, b], at[k]).filter(|_| mainland(a) && mainland(b)) else { continue };
                if done.contains(&up) || taken.contains(&up) || !up.iter().all(|&c| mainland(c)) {
                    continue;
                }
                let steep = [a, b].iter().filter(|&&c| self.is(c, Terrain::Mountain)).count() as f32;
                let height = height + rng.gen_range(1.0..6.0) + 4.0 * steep;
                let known = down.get(&up);
                if known.is_none() {
                    open.push(up);
                }
                if known.is_none_or(|d| height < d.height) {
                    down.insert(up, Down { height, steps: steps + 1, next: Some((at, (a, b))) });
                }
            }
        }
        down
    }

    /// A river or two, from the mountains or the hills down to the sea.
    fn run_rivers(&mut self, rng: &mut impl Rng) {
        let target = self.share(RIVERSIDE);
        let rivers = if self.side >= TWO_ISLANDS && rng.gen_bool(0.75) { 2 } else { 1 };
        let mut taken: Vec<Corner> = Vec::new();
        for i in 0..rivers {
            // Each edge has one parcel more on its banks than the last.
            let length = (target.saturating_sub(self.riverside()) / (rivers - i)).saturating_sub(1);
            let down = self.drainage(&taken, rng);
            let high = |c: &Corner| c.iter().any(|&x| matches!(self.of[x], Terrain::Mountain | Terrain::Hills));
            let springs = down.iter().filter(|(c, d)| d.steps > 0 && high(c));
            let Some((&spring, _)) = springs.min_by_key(|(c, d)| (d.steps.abs_diff(length), **c)) else { continue };
            let mut at = spring;
            let mut corners = vec![at];
            while let Some((next, banks)) = down[&at].next {
                self.rivers.push(banks);
                corners.push(next);
                at = next;
            }
            // The next one keeps to its own banks.
            let near: BTreeSet<usize> = corners.into_iter().flatten().collect();
            taken.extend(down.keys().filter(|c| c.iter().any(|x| near.contains(x))));
        }
    }

    /// Whether a river runs along a parcel.
    fn on_river(&self, c: usize) -> bool {
        self.rivers.iter().any(|&(a, b)| a == c || b == c)
    }

    fn riverside(&self) -> usize {
        self.cells().filter(|&c| self.on_river(c)).count()
    }

    /// A desert in the rain shadow: under the ridge, away from the rivers but for
    /// one that may cross it.
    fn dry_out(&mut self, rng: &mut impl Rng) {
        let size = self.share(DESERT);
        let far = |c: usize| 0.5 * self.cells().filter(|&x| self.on_river(x)).map(|x| self.apart(c, x)).min().unwrap_or(6).min(6) as f32 - 0.5 * self.nearest(c, Terrain::Mountain, 0) as f32;
        let seeds: Vec<(f32, usize)> = self.cells().filter(|&c| self.open(c)).map(|c| (far(c) + rng.gen_range(0.0..2.0), c)).collect();
        let Some(&(_, seed)) = seeds.iter().max_by(|a, b| a.0.total_cmp(&b.0)) else { return };
        if size > 0 {
            for c in self.patch(seed, size, |c| self.open(c), rng) {
                self.of[c] = Terrain::Desert;
            }
        }
    }

    /// Hills, most of them at the foot of the mountains, and a few on the islands.
    fn roll_hills(&mut self, passes: Vec<usize>, rng: &mut impl Rng) {
        let left = self.share(HILLS).saturating_sub(passes.len());
        let near = |c: usize| if self.isle[c] { 2.5 } else { self.nearest(c, Terrain::Mountain, 3) as f32 };
        let order = self.cells().filter(|&c| self.is(c, Terrain::Plains)).map(|c| (near(c) + rng.gen_range(0.0..2.0), c)).collect();
        self.make(Terrain::Hills, order, left);
    }

    /// Woods, in clusters.
    fn grow_woods(&mut self, rng: &mut impl Rng) {
        let mut noise: Vec<f32> = self.cells().map(|_| rng.gen_range(0.0..1.0)).collect();
        for _ in 0..2 {
            noise = self.cells().map(|c| (noise[c] + self.around(c).iter().map(|&n| noise[n]).sum::<f32>()) / (1 + self.around(c).len()) as f32).collect();
        }
        let order = self.cells().filter(|&c| self.is(c, Terrain::Plains)).map(|c| (noise[c], c)).collect();
        self.make(Terrain::Forest, order, self.share(FOREST));
    }

    /// The first `n` parcels, by their score, become a kind of ground.
    fn make(&mut self, kind: Terrain, mut order: Vec<(f32, usize)>, n: usize) {
        order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (_, c) in order.into_iter().take(n) {
            self.of[c] = kind;
        }
    }

    /// Whether everything came out as it should.
    fn is_good(&self) -> bool {
        let near = |n: usize, all: usize, share: f32| (n as f32 / all as f32 - share).abs() <= LEEWAY;
        let (_, mut sizes) = landmasses(self.side, &self.of);
        sizes.sort_unstable();
        let kinds = [(Terrain::Mountain, MOUNTAIN), (Terrain::Desert, DESERT), (Terrain::Hills, HILLS), (Terrain::Forest, FOREST)];
        sizes.len() == 1 + self.islands
            && sizes[0] >= VIABLE_ISLAND
            && near(self.count(Terrain::Sea), self.of.len(), SEA)
            && kinds.iter().all(|&(kind, share)| near(self.count(kind), self.land(), share))
            && (LEAST_RIVERSIDE..=MOST_RIVERSIDE).contains(&(self.riverside() as f32 / self.land() as f32))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::camp;
    use crate::food;
    use crate::intertribal;
    use crate::land::{Land, NO_OWNER, Outfit, UNREACHABLE};
    use crate::tech::{self, Artifact, Tech};
    use crate::trade;
    use crate::world::{Config, World};
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    /// A map of 8 by 8 with one parcel of sea between an island in the west, 3
    /// parcels wide, and the mainland in the east, 4 wide.
    pub(crate) fn strait() -> Vec<Terrain> {
        (0..64).map(|c| if c % 8 == 3 { Terrain::Sea } else { Terrain::Plains }).collect()
    }

    /// Put a world of 8 by 8 on some terrain that nobody holds, all as fertile.
    pub(crate) fn lay(w: &mut World, terrain: Vec<Terrain>) {
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        w.cfg.terrain = true;
        *w.land = Land::on(8, 640.0, terrain, &mut rng);
        for c in 0..w.land.len() {
            if !w.land.is_sea(c) {
                w.land.fertility.set(c, 1.0);
            }
        }
    }

    /// Two tribes of six grown-ups, one on either side of the strait.
    fn across() -> World {
        let mut w = World::new(Config { grid: 8, founding_tribes: 2, starting_population: 6, ..Config::flat() }, 42);
        lay(&mut w, strait());
        for (t, cell) in [(0, 2), (1, 4)] {
            w.tribes[t].cells = vec![cell];
            w.land.owner[cell] = w.tribes[t].id;
            for id in w.tribes[t].members.clone() {
                let s = w.sim_mut(id);
                (s.age, s.camp, s.knows) = (400, cell, 0);
                s.goods = [0; Artifact::COUNT];
            }
        }
        w
    }

    fn teach_boats(w: &mut World, t: usize, n: usize) {
        for id in w.tribes[t].members.clone().into_iter().take(n) {
            w.sim_mut(id).knows |= tech::with(&[Tech::Boats]);
        }
    }

    fn maps() -> impl Iterator<Item = Lie> {
        (0..40).map(|seed| generate(18, &mut ChaCha8Rng::seed_from_u64(seed)))
    }

    #[test]
    fn maps_have_a_bit_of_everything() {
        for (seed, lie) in maps().enumerate() {
            let map = &lie.terrain;
            let count = |kind| map.iter().filter(|&&t| t == kind).count() as f32;
            let sea = count(Terrain::Sea);
            let share = |kind| count(kind) / (map.len() as f32 - sea);
            let shares = Terrain::ALL.map(share);
            let within = |kind, lo: f32, hi: f32| assert!((lo..=hi).contains(&share(kind)), "seed {seed}: {kind:?} of {shares:?}");
            assert!((0.2..=0.26).contains(&(sea / map.len() as f32)), "seed {seed}: {sea} parcels of sea");
            within(Terrain::Mountain, 0.075, 0.125);
            within(Terrain::Forest, 0.2, 0.25);
            within(Terrain::Hills, 0.115, 0.165);
            within(Terrain::Desert, 0.075, 0.125);
            let (_, mut sizes) = landmasses(18, map);
            sizes.sort_unstable();
            assert!((2..=3).contains(&sizes.len()) && sizes[0] >= VIABLE_ISLAND, "seed {seed}: {sizes:?}");
            assert_eq!(lie, generate(18, &mut ChaCha8Rng::seed_from_u64(seed as u64)), "one seed gives one map");
        }
    }

    #[test]
    fn boats_reach_every_island_and_each_people_starts_apart() {
        for (seed, map) in maps().enumerate() {
            let land = Land::along(18, 675.0, map.terrain, &map.rivers, &mut ChaCha8Rng::seed_from_u64(seed as u64));
            let mut to: Vec<Option<usize>> = (0..land.len()).map(|c| land.is_island(c).then_some(c)).collect();
            to.retain(|c| c.is_some_and(|c| land.sea_links[c].iter().any(|&(n, _)| !land.is_island(n))));
            assert!(!to.is_empty(), "seed {seed}: no way to the islands");
            for (c, links) in land.sea_links.iter().enumerate() {
                assert!(links.iter().all(|&(n, sea)| (1..=2).contains(&sea) && land.sea_links[n].contains(&(c, sea))), "seed {seed}: one way only");
            }
            for n in 1..=6 {
                let seats = land.starting_parcels(n);
                assert_eq!(seats.len(), n, "seed {seed}");
                assert!(seats.iter().all(|&c| land.is_passable(c)));
                let cut_off: Vec<bool> = seats.iter().map(|&c| land.is_island(c)).collect();
                assert!(cut_off[..n - 1].iter().all(|x| !x) && cut_off[n - 1] == (n >= 3), "seed {seed}: {cut_off:?} on islands");
                for (i, &a) in seats.iter().enumerate() {
                    assert!(seats[..i].iter().all(|&b| land.hex_distance(a, b) >= 3), "seed {seed}: {seats:?} are too close");
                }
            }
        }
    }

    #[test]
    fn small_maps_work_too() {
        for side in 1..12 {
            for seed in 0..5 {
                let map = generate(side, &mut ChaCha8Rng::seed_from_u64(seed));
                assert!(map.terrain.iter().any(|&t| t != Terrain::Sea), "{side} to a side is all sea");
                let mut w = World::new(Config { grid: side, years: 1, ..Config::default() }, seed);
                w.run();
            }
        }
    }

    #[test]
    fn the_sea_keeps_peoples_apart_until_one_has_boats() {
        let mut w = across();
        let bare = Outfit { boats: false, warm: true, farms: false, grazes: false, comfort: None };
        let (a, b) = (w.tribes[0].id, w.tribes[1].id);
        let near = |w: &World, id: u32| w.neighbouring_tribes(&w.tribes[(id == b) as usize].cells, id);
        let frontier = |w: &World, outfit| w.land.open_frontier(&w.tribes[0].cells, outfit);
        assert!(w.land.distance(2, 4) >= UNREACHABLE && !w.land.joined(&[2], &[4]));
        assert!(near(&w, a).is_empty() && near(&w, b).is_empty());
        assert!(!w.in_touch(0, 1));
        assert_eq!(trade::route(&w, 2, 4, 1.0, false), None);
        assert!(!frontier(&w, bare).is_empty());
        assert!(frontier(&w, bare).iter().all(|&c| w.land.is_island(c)));
        assert!(w.land.open_land_near(&[2], 64, bare).iter().all(|&c| w.land.is_island(c)));

        // One who knows how is no crew.
        teach_boats(&mut w, 0, 1);
        assert!(!tech::has_boats(&w, 0));
        teach_boats(&mut w, 0, 2);
        assert!(tech::has_boats(&w, 0) && !tech::has_boats(&w, 1));
        let outfit = tech::outfit(&w, &w.tribes[0]);
        assert!(outfit.boats);
        assert_eq!((near(&w, a), near(&w, b)), (vec![b], vec![a]), "both sides hear of each other");
        assert!(w.can_reach(0, 1) && !w.can_reach(1, 0) && w.in_touch(1, 0));
        let (path, cost) = trade::route(&w, 2, 4, 1.0, true).unwrap();
        assert!(path.iter().any(|&c| w.land.is_sea(c)) && cost > 2.0, "{path:?} for {cost}");
        let reach = frontier(&w, outfit);
        assert!(reach.iter().any(|&c| !w.land.is_island(c)), "they can settle over the water");
        assert!(reach.iter().all(|&c| w.land.is_passable(c)), "but not on it");
        assert!(reach.contains(&1) && w.land.is_island(reach[0]), "and look at home first");
    }

    #[test]
    fn war_parties_cross_the_sea_only_in_boats() {
        let fought = |boats: bool| {
            let mut w = across();
            // They hold land on the far side too, but their people don't live there.
            w.tribes[0].cells = vec![2, 5];
            w.land.owner[5] = w.tribes[0].id;
            if boats {
                teach_boats(&mut w, 0, 6);
            }
            let party = w.tribes[0].members.clone();
            intertribal::warband_raid(&mut w, 0, 1, party[0], party);
            (w.stats.attacks, w.stats.terrain.sea_crossings)
        };
        assert_eq!(fought(false), (0, 0));
        assert_eq!(fought(true), (1, 1));
    }

    #[test]
    fn boats_cross_no_more_than_two_parcels_of_sea_at_a_time() {
        let over = |wide: usize| {
            let mut w = across();
            lay(&mut w, (0..64).map(|c| if (3..3 + wide).contains(&(c % 8)) { Terrain::Sea } else { Terrain::Plains }).collect());
            let far = 3 + wide;
            let route = trade::route(&w, 2, far, 1.0, true).is_some();
            assert_eq!(route, w.land.boat_distance(2, far) < UNREACHABLE);
            route
        };
        assert_eq!((over(1), over(2), over(3)), (true, true, false));
    }

    #[test]
    fn a_crowded_island_spills_over_only_in_boats() {
        let settled = |boats: bool| {
            let mut w = across();
            w.cfg.warbands = false;
            // They hold the whole island, and it is far too small for them.
            w.tribes[0].cells = (0..64).filter(|&c| w.land.is_island(c)).collect();
            for c in w.tribes[0].cells.clone() {
                w.land.owner[c] = w.tribes[0].id;
            }
            w.land.parcel_capacity = 0.01;
            if boats {
                teach_boats(&mut w, 0, 6);
            }
            for month in 0..240 {
                w.month = 12 * month + 1;
                intertribal::expand_and_shift(&mut w);
            }
            assert!((0..64).all(|c| !w.land.is_sea(c) || w.land.owner[c] == NO_OWNER), "nobody holds the sea");
            let over = w.tribes[0].cells.iter().filter(|&&c| !w.land.is_island(c)).count();
            (over, w.stats.terrain.sea_crossings)
        };
        assert_eq!(settled(false), (0, 0));
        let (over, crossings) = settled(true);
        assert!(over > 0 && crossings > 0, "{over} parcels over {crossings} crossings");
    }

    #[test]
    fn nobody_ends_up_in_the_sea_or_across_it_without_boats() {
        // Boats come early to the first of these, and never to the second.
        for (seed, boats) in [(107, true), (2, false)] {
            let mut w = World::new(Config { years: 40, farming_tribes: 4, mining: false, horses: false, hierarchy: false, ..Config::default().lawful() }, seed);
            while w.month < 480 {
                w.step();
                assert!(w.population().all(|s| s.camp >= w.land.len() || w.land.is_passable(s.camp)), "seed {seed}: a camp in the sea");
                if !boats {
                    assert_eq!(w.stats.inventions[Tech::Boats as usize], 0, "or it would prove nothing");
                    for t in &w.tribes {
                        assert!(t.cells.iter().all(|&c| w.land.joined(&t.cells[..1], &[c])), "seed {seed}: land over the sea");
                    }
                }
            }
            for c in (0..w.land.len()).filter(|&c| w.land.is_sea(c)) {
                assert_eq!((w.land.owner[c], w.land.plots[c], w.land.road[c]), (NO_OWNER, 0, 0.0));
            }
            assert_eq!(w.stats.terrain.sea_crossings > 0, boats, "seed {seed}");
            assert_eq!(w.stats.terrain.first_contacts > 0, boats, "seed {seed}");
            assert_eq!(w.stats.terrain.first_contact_year.is_some(), boats, "seed {seed}");
        }
    }

    #[test]
    fn boats_are_worked_out_by_the_water() {
        let at = |sea: bool, river: bool| {
            let mut w = across();
            let mut map = vec![Terrain::Plains; 64];
            if sea {
                map[1] = Terrain::Sea;
            }
            lay(&mut w, map);
            if river {
                w.land.set_river_edge(0, 8);
            }
            tech::on_the_water(&w, 0)
        };
        assert_eq!((at(true, false), at(false, true), at(false, false)), (3.0, 1.0, 0.0));
        assert_eq!((Tech::Boats.ease(), at(true, true)), (1.5, 3.0));
    }

    #[test]
    fn mountains_are_cold_without_warm_clothes() {
        let mut w = across();
        let id = w.tribes[0].members[0];
        let needs = |w: &mut World, kind: Terrain, wears: Option<Artifact>| {
            let mut map = strait();
            map[2] = kind;
            lay(w, map);
            w.sim_mut(id).goods = [0; Artifact::COUNT];
            if let Some(a) = wears {
                w.sim_mut(id).goods[a as usize] = 1;
            }
            food::need(w, id)
        };
        let mild = needs(&mut w, Terrain::Plains, None);
        let cold = needs(&mut w, Terrain::Mountain, None);
        assert!((cold / mild - 1.18).abs() < 1e-3, "{cold} against {mild}");
        for warm in [Artifact::Clothing, Artifact::Woollens] {
            assert_eq!(needs(&mut w, Terrain::Mountain, Some(warm)), needs(&mut w, Terrain::Plains, Some(warm)), "{warm:?}");
        }
    }

    #[test]
    fn people_in_rags_keep_out_of_the_mountains() {
        let mut w = across();
        let mut map = strait();
        map[1] = Terrain::Mountain;
        lay(&mut w, map);
        w.land.fertility.set(1, 1.5);
        let first = |w: &World| w.land.open_frontier(&[2], tech::outfit(w, &w.tribes[0]))[0];
        assert_ne!(first(&w), 1);
        for id in w.tribes[0].members.clone() {
            w.sim_mut(id).goods[Artifact::Clothing as usize] = 1;
        }
        assert_eq!(first(&w), 1, "in warm clothes they take the best there is");
    }

    #[test]
    fn hills_and_mountains_help_those_who_live_there() {
        let defence = |kind: Terrain| {
            let mut w = across();
            let mut map = strait();
            map[2] = kind;
            lay(&mut w, map);
            assert_eq!(intertribal::main_camp(&w, 0), Some(2));
            assert_eq!(camp::fort(&w, 2), 0.0);
            intertribal::defence(&w, 0)
        };
        let flat = defence(Terrain::Plains);
        assert!((defence(Terrain::Hills) / flat - 1.15).abs() < 1e-3);
        assert!((defence(Terrain::Mountain) / flat - 1.3).abs() < 1e-3);
    }

    #[test]
    fn rivers_run_unbroken_from_high_ground_to_the_sea() {
        let mut oases = 0;
        for (seed, map) in maps().enumerate() {
            let land = Land::along(18, 675.0, map.terrain.clone(), &map.rivers, &mut ChaCha8Rng::seed_from_u64(seed as u64));
            let is = |c: usize, kind| land.terrain[c] == kind;
            // Both banks agree, and there is land on both.
            let mut edges = 0;
            for a in 0..land.len() {
                for i in 0..6 {
                    let over = land::hex_over(18, a, i);
                    assert_eq!(over.and_then(|b| land.side_between(a, b)), over.map(|_| i));
                    if land.river_edge[a] & 1 << i != 0 {
                        let b = over.expect("no river along the edge of the map");
                        assert!(land.crosses_river(a, b) && land.crosses_river(b, a), "seed {seed}: {a} and {b}");
                        assert!(!land.is_sea(a) && !land.is_sea(b) && !land.is_island(a), "seed {seed}");
                        edges += 1;
                    }
                }
            }
            assert_eq!(edges, 2 * map.rivers.len(), "seed {seed}: no edge twice");
            oases += (0..land.len()).filter(|&c| is(c, Terrain::Desert) && land.has_river(c)).count();
            // The corners at the ends of each edge: those in the middle of a river have
            // two edges, and those with one are a spring or a mouth.
            let mut corners: BTreeMap<Corner, usize> = BTreeMap::new();
            for &(a, b) in &map.rivers {
                for c in land.neighbours(a).into_iter().filter(|&c| land.hex_distance(c, b) == 1) {
                    let mut corner = [a, b, c];
                    corner.sort_unstable();
                    *corners.entry(corner).or_default() += 1;
                }
            }
            assert!(corners.values().all(|&n| n <= 2), "seed {seed}: it forks");
            let ends: Vec<&Corner> = corners.iter().filter(|x| *x.1 == 1).map(|x| x.0).collect();
            let (mouths, springs): (Vec<&Corner>, Vec<&Corner>) = ends.into_iter().partition(|c| c.iter().any(|&x| land.is_sea(x)));
            assert!((1..=2).contains(&mouths.len()) && springs.len() == mouths.len(), "seed {seed}: {springs:?} to {mouths:?}");
            assert_eq!(corners.len(), map.rivers.len() + mouths.len(), "seed {seed}: no loops");
            for spring in springs {
                assert!(spring.iter().any(|&c| is(c, Terrain::Mountain) || is(c, Terrain::Hills)), "seed {seed}");
            }
            assert!(corners.iter().all(|(c, &n)| n == 1 || c.iter().all(|&x| !land.is_sea(x))), "seed {seed}: it stops at the sea");
            let share = (0..land.len()).filter(|&c| land.has_river(c)).count() as f32 / land.terrain.iter().filter(|&&t| t != Terrain::Sea).count() as f32;
            assert!((LEAST_RIVERSIDE..=MOST_RIVERSIDE).contains(&share), "seed {seed}: {share}");
        }
        assert!(oases > 0, "some rivers cross a desert");
    }

    #[test]
    fn edges_are_kept_on_both_sides_and_never_by_the_sea() {
        let mut w = across();
        // Two is on the coast and three in the sea, nought and twenty are far apart, and
        // one is next to two.
        w.land.set_river_edge(2, 3);
        w.land.set_river_edge(0, 20);
        assert!(w.land.river_edge.iter().all(|&e| e == 0) && !w.land.crosses_river(1, 2));
        w.land.set_bridge_edge(1, 2, true);
        assert!(!w.land.has_bridge(1, 2), "no bridge without a river");
        w.land.set_river_edge(1, 2);
        assert!(w.land.crosses_river(1, 2) && w.land.crosses_river(2, 1) && w.land.must_ford(2, 1));
        assert!(w.land.has_river(1) && w.land.has_river(2) && !w.land.has_river(0));
        assert_eq!((w.land.side_between(1, 2), w.land.side_between(2, 1), w.land.side_between(1, 5)), (Some(1), Some(4), None));
        w.land.set_bridge_edge(2, 1, true);
        assert!(w.land.has_bridge(1, 2) && w.land.has_bridge(2, 1) && !w.land.must_ford(1, 2));
        w.land.set_bridge_edge(1, 2, false);
        assert!(w.land.bridge_edge.iter().all(|&e| e == 0) && w.land.crosses_river(1, 2));
    }

    #[test]
    fn a_river_in_the_way_helps_defenders_until_there_is_a_bridge() {
        // Tribe 0 at 5 attacks tribe 1 at 4, on the mainland, and nothing else is held.
        let mut w = across();
        w.tribes[0].cells = vec![5];
        let line = |w: &World| intertribal::river_line(w, 0, Some(4));
        assert_eq!(line(&w), 1.0);
        w.land.set_river_edge(4, 5);
        assert_eq!(line(&w), 1.25);
        let id = w.tribes[1].id;
        let guard = |w: &World| intertribal::raid_prospects(w, 0, false).into_iter().find(|p| w.tribes[p.tribe].id == id).expect("next door").guard;
        let wading = guard(&w);
        w.land.set_bridge_edge(4, 5, true);
        assert_eq!(line(&w), 1.0);
        assert!((wading / guard(&w) - 1.25).abs() < 1e-3, "raiders reckon with it");
        w.land.set_bridge_edge(4, 5, false);
        // Nor does it help against those with a dry way in.
        assert_eq!(w.land.distance(12, 4), 1);
        w.tribes[0].cells.push(12);
        assert_eq!(line(&w), 1.0);
        // From further off, all the shortest ways end at the river.
        w.tribes[0].cells = vec![6];
        assert_eq!(line(&w), 1.25);
    }

    #[test]
    fn attackers_who_wade_a_river_win_less() {
        let won = |bridge: bool| {
            let mut w = across();
            w.land.set_river_edge(4, 5);
            w.land.set_bridge_edge(4, 5, bridge);
            w.tribes[0].cells = vec![5];
            let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
            let ground = w.land.high_ground(4) * intertribal::river_line(&w, 0, Some(4));
            let mut won = 0;
            for _ in 0..4000 {
                won += intertribal::battle(&mut w, &a, &b, (0.5, 0.5), (1.0, 1.0), (0.0, ground, None), ("a test", None)) as u32;
                for &id in a.iter().chain(&b) {
                    w.sim_mut(id).alive = true;
                }
            }
            won
        };
        let (bridged, wading) = (won(true), won(false));
        assert!((wading as f32) < 0.93 * bridged as f32, "{wading} against {bridged}");
    }
}
