//! The land: a square grid of parcels. Each parcel has a base fertility that
//! varies smoothly across the map (rich valleys, poor uplands) and a yearly
//! weather factor that varies by region: nearby parcels share their good and
//! bad years, distant regions don't, and droughts can last. The lean season
//! also comes earlier or later from region to region. A tribe's carrying
//! capacity is the sum of its parcels' yields.

use crate::maths::Maths;
use crate::ancestors::Roots;
use crate::belief::Monument;
use crate::farm;
use crate::herds;
use crate::urban;
use crate::wild::{self, Wild};
use rand::Rng;

pub const NO_OWNER: u32 = u32::MAX;

/// Wear from which a parcel has a track across it, and a road, and the most
/// there can be.
pub const TRACK: f32 = 0.15;
pub const ROAD: f32 = 0.5;
pub const MOST_ROAD: f32 = 1.5;
/// Share of the roads, and of travellers' fears, left after a month, and what is
/// too little to speak of.
const ROAD_LEFT: f32 = 0.98;
const RISK_LEFT: f32 = 0.92;
const FAINT: f32 = 0.005;

/// Spread of base fertility around the mean (0.3x to 1.7x before smoothing).
const FERTILITY_SPREAD: f32 = 0.7;
const SMOOTHING_PASSES: usize = 2;
/// Spread of the regional weather anomaly drawn each year (±35%).
const REGIONAL_WEATHER: f32 = 0.35;
/// Parcel-to-parcel weather noise on top (±10%).
const LOCAL_WEATHER: f32 = 0.1;
/// Share of last year's weather anomaly carried into this year: droughts last.
const WEATHER_PERSISTENCE: f32 = 0.4;
/// Weather regions are about this many parcels across.
const REGION_SIZE: f32 = 4.0;
/// Swing of the seasons: the land yields 1 ± this through the year.
const SEASONS: f32 = 0.3;
/// The same for grass on average ground.
const GRASS_SEASONS: f32 = 0.6;
/// How far, in months, the lean season shifts from one end of the map to the other at most.
const SEASON_SHIFT: f32 = 3.0;

/// How fertile each parcel is, with what follows from that alone worked out
/// beforehand. It reads like a slice, and only changes through `set` and `fill`,
/// so the rest always keeps up.
pub struct Fertility {
    of: Vec<f32>,
    /// What each parcel does for crops, and for the pasture of each kind of animal.
    crops: Vec<f32>,
    pasture: Vec<[f32; herds::SPECIES]>,
}

impl Fertility {
    fn new(of: Vec<f32>) -> Self {
        let crops = of.iter().map(|&f| farm::fertile(f)).collect();
        let pasture = of.iter().map(|&f| herds::fertile(f)).collect();
        Fertility { of, crops, pasture }
    }

    pub fn crops(&self, c: usize) -> f32 {
        self.crops[c]
    }

    pub fn pasture(&self, c: usize, kind: usize) -> f32 {
        self.pasture[c][kind]
    }

    #[cfg(test)]
    pub fn set(&mut self, c: usize, fertility: f32) {
        self.of[c] = fertility;
        *self = Fertility::new(std::mem::take(&mut self.of));
    }

    #[cfg(test)]
    pub fn fill(&mut self, fertility: f32) {
        *self = Fertility::new(vec![fertility; self.of.len()]);
    }
}

impl std::ops::Deref for Fertility {
    type Target = [f32];
    fn deref(&self) -> &[f32] {
        &self.of
    }
}

/// Old fields that lie resting on each parcel, and how many plots' worth of wild
/// food they still lack in all (see `farm::overgrown`). They read like a slice, and
/// only change through `change`, which keeps count.
pub struct OldFields {
    of: Vec<Vec<farm::Resting>>,
    overgrown: Vec<f32>,
}

impl OldFields {
    fn new(parcels: usize) -> Self {
        OldFields { of: vec![Vec::new(); parcels], overgrown: vec![farm::overgrown(&[]); parcels] }
    }

    pub fn overgrown(&self, c: usize) -> f32 {
        self.overgrown[c]
    }

    pub fn change<T>(&mut self, c: usize, how: impl FnOnce(&mut Vec<farm::Resting>) -> T) -> T {
        let out = how(&mut self.of[c]);
        self.overgrown[c] = farm::overgrown(&self.of[c]);
        out
    }
}

impl std::ops::Deref for OldFields {
    type Target = [Vec<farm::Resting>];
    fn deref(&self) -> &[Vec<farm::Resting>] {
        &self.of
    }
}

/// The parcels next to one: up to four.
#[derive(Clone, Copy)]
pub struct Around {
    cells: [usize; 4],
    n: usize,
}

impl std::ops::Deref for Around {
    type Target = [usize];
    fn deref(&self) -> &[usize] {
        &self.cells[..self.n]
    }
}

impl IntoIterator for Around {
    type Item = usize;
    type IntoIter = std::iter::Take<std::array::IntoIter<usize, 4>>;
    fn into_iter(self) -> Self::IntoIter {
        self.cells.into_iter().take(self.n)
    }
}

/// The yield of a parcel with the seasons this far off, next to its yearly average.
fn season(phase: f32, month: u32) -> f32 {
    let m = month as f32 + phase;
    1.0 + SEASONS * (std::f32::consts::TAU * m / 12.0).sine()
}

pub struct Land {
    pub side: usize,
    /// Carrying capacity of an average parcel in an average year.
    pub parcel_capacity: f32,
    pub fertility: Fertility,
    pub weather: Vec<f32>,
    /// This year's weather anomaly (weather - 1 before clamping), carried into next year.
    anomaly: Vec<f32>,
    /// Each parcel's offset of the seasons, in months, and its yield in each month.
    season_phase: Vec<f32>,
    seasons: Vec<[f32; 12]>,
    /// Plots cleared for farming on each parcel (see `farm`).
    pub plots: Vec<u32>,
    /// People those plots would feed on average land, by the seed sown there.
    pub crops: Vec<f32>,
    /// The mean soil of those plots, and old fields that lie resting there.
    pub tilth: Vec<f32>,
    pub resting: OldFields,
    /// Wild food that runs out, unless that is turned off (see `wild`).
    pub wild: Option<Wild>,
    /// Chance of catching a poacher on each parcel, and food outsiders took
    /// from it since the watch was last set (see `guard`).
    pub watch: Vec<f32>,
    pub poached: Vec<f32>,
    /// Strength of the camp palisade on each parcel, 0 to 1, or up to 2 for the
    /// walls of a town (see `camp`, `urban`).
    pub fort: Vec<f32>,
    /// Whose dead lie in each parcel (see `ancestors`).
    pub roots: Vec<Vec<Roots>>,
    /// The faith each parcel is sacred to, if any, and the monument that stands
    /// on it, finished or not (see `belief`).
    pub sacred: Vec<Option<u32>>,
    pub monument: Vec<Option<Monument>>,
    /// Months of post-burn regrowth remaining on each parcel, 0 if unburned (see `wild`).
    pub burned: Vec<u32>,
    /// Share of each parcel's pasture that herds eat, over 1 when there are too
    /// many, and the share of each wild source they crowd out (see `herds`).
    pub grazed: Vec<f32>,
    pub crowded_out: Vec<[f32; wild::SOURCES]>,
    /// Each parcel's column and row.
    at: Vec<(u32, u32)>,
    /// How well each parcel's grass stands, next to ground never grazed.
    pub grass: Vec<f32>,
    /// Waste piled up on each parcel, in person-months (see `disease`).
    pub filth: Vec<f32>,
    /// How far each parcel has the drains, wells and latrines its settlement
    /// needs, 0 to 1, whether that has been counted as built, and how large the
    /// settlement is (see `urban`).
    pub sanitation: Vec<f32>,
    pub(crate) drained: Vec<bool>,
    pub tier: Vec<urban::Tier>,
    /// How well trodden each parcel is, 0 to `MOST_ROAD`: from `TRACK` there is a
    /// track across it, and from `ROAD` a road (see `trade`).
    pub road: Vec<f32>,
    /// How dangerous travellers hold each parcel to be, 0 to 1, for those lately
    /// robbed there (see `bandits`).
    pub risk: Vec<f32>,
    /// Id of the tribe holding each parcel, or NO_OWNER.
    pub owner: Vec<u32>,
}

impl Land {
    pub fn new(side: usize, capacity: f32, rng: &mut impl Rng) -> Self {
        let n = side * side;
        let mut land = Land {
            side,
            parcel_capacity: capacity / n as f32,
            fertility: Fertility::new(Vec::new()),
            weather: vec![1.0; n],
            anomaly: vec![0.0; n],
            season_phase: vec![0.0; n],
            seasons: Vec::new(),
            plots: vec![0; n],
            crops: vec![0.0; n],
            tilth: vec![1.0; n],
            resting: OldFields::new(n),
            wild: None,
            watch: vec![0.0; n],
            poached: vec![0.0; n],
            fort: vec![0.0; n],
            roots: vec![Vec::new(); n],
            sacred: vec![None; n],
            monument: vec![None; n],
            burned: vec![0; n],
            grazed: vec![0.0; n],
            crowded_out: vec![[0.0; wild::SOURCES]; n],
            at: (0..n).map(|c| ((c % side) as u32, (c / side) as u32)).collect(),
            grass: vec![1.0; n],
            filth: vec![0.0; n],
            sanitation: vec![0.0; n],
            drained: vec![false; n],
            tier: vec![urban::Tier::Camp; n],
            road: vec![0.0; n],
            risk: vec![0.0; n],
            owner: vec![NO_OWNER; n],
        };
        land.season_phase = land.regional_noise(rng).into_iter().map(|v| v * SEASON_SHIFT).collect();
        land.seasons = land.season_phase.iter().map(|&phase| std::array::from_fn(|month| season(phase, month as u32))).collect();
        let mut fertility = land.smooth_noise(FERTILITY_SPREAD, rng);
        // Normalise so the biome's total capacity matches the configured value.
        let mean = fertility.iter().sum::<f32>() / n as f32;
        for f in &mut fertility {
            *f /= mean;
        }
        land.fertility = Fertility::new(fertility);
        land
    }

    /// Stock the land with wild food that can run out.
    pub fn stock_wild(&mut self, rng: &mut impl Rng) {
        self.wild = Some(Wild::new(self.len(), rng, |spread, mut rng| self.smooth_noise(spread, &mut rng)));
    }

    /// How rich a parcel is now, depleted or not: 1 is an average one at its best.
    pub fn worth(&self, c: usize) -> f32 {
        self.fertility[c] * self.health(c)
    }

    pub fn health(&self, c: usize) -> f32 {
        self.wild.as_ref().map_or_else(|| wild::spared(&self.crowded_out[c]), |w| w.health(c))
    }

    /// People a parcel's uncleared land feeds in an average year at its best.
    pub fn wild_area(&self, c: usize) -> f32 {
        let wild = 1.0 - (self.plots[c] as f32 + self.resting.overgrown(c)) * farm::WILD_PER_PLOT / self.parcel_capacity;
        self.parcel_capacity * self.fertility[c] * wild
    }

    /// How full a wild source gets on a parcel, next to one without herds.
    pub fn uncrowded(&self, c: usize, source: usize) -> f32 {
        1.0 - self.crowded_out[c][source]
    }

    pub fn len(&self) -> usize {
        self.side * self.side
    }

    /// Random values around 1.0, averaged with their neighbours so nearby
    /// parcels are alike.
    fn smooth_noise(&self, spread: f32, rng: &mut impl Rng) -> Vec<f32> {
        let mut values: Vec<f32> = (0..self.len()).map(|_| 1.0 + rng.gen_range(-spread..=spread)).collect();
        for _ in 0..SMOOTHING_PASSES {
            values = (0..self.len())
                .map(|c| {
                    let around = self.neighbours(c);
                    (values[c] * 2.0 + around.iter().map(|&n| values[n]).sum::<f32>()) / (2 + around.len()) as f32
                })
                .collect();
        }
        values
    }

    /// Values in -1..1 that vary smoothly over regions about `REGION_SIZE`
    /// parcels across: random values on a coarse grid, interpolated.
    fn regional_noise(&self, rng: &mut impl Rng) -> Vec<f32> {
        let k = ((self.side as f32 / REGION_SIZE).ceil() as usize).max(1) + 1;
        let coarse: Vec<f32> = (0..k * k).map(|_| rng.gen_range(-1.0..=1.0)).collect();
        let scale = (k - 1) as f32 / (self.side.max(2) - 1) as f32;
        (0..self.len())
            .map(|c| {
                let (x, y) = ((c % self.side) as f32 * scale, (c / self.side) as f32 * scale);
                // k >= 2, so every point has a coarse cell to its lower right.
                let (x0, y0) = ((x as usize).min(k - 2), (y as usize).min(k - 2));
                let (x1, y1) = (x0 + 1, y0 + 1);
                let (fx, fy) = (x - x0 as f32, y - y0 as f32);
                let at = |x: usize, y: usize| coarse[y * k + x];
                let top = at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx;
                let bottom = at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx;
                top * (1.0 - fy) + bottom * fy
            })
            .collect()
    }

    /// New year, new weather: a regional anomaly, part of last year's, and local noise.
    pub fn new_year(&mut self, rng: &mut impl Rng) {
        let regional = self.regional_noise(rng);
        for c in 0..self.len() {
            let fresh = REGIONAL_WEATHER * regional[c] + rng.gen_range(-LOCAL_WEATHER..=LOCAL_WEATHER);
            self.anomaly[c] = WEATHER_PERSISTENCE * self.anomaly[c] + fresh;
            self.weather[c] = (1.0 + self.anomaly[c]).clamp(0.3, 1.8);
        }
    }

    /// This month's yield of a parcel relative to its yearly average: a fat
    /// season and a lean one, shifted by region.
    pub fn season(&self, c: usize, month: u32) -> f32 {
        self.seasons[c][(month % 12) as usize]
    }

    /// This month's grass on a parcel relative to its yearly average. Rich ground
    /// holds water and stays green; poor ground is lush for a season, then dries out.
    pub fn grass_season(&self, c: usize, month: u32) -> f32 {
        let swing = (GRASS_SEASONS * (2.0 - self.fertility[c])).clamp(SEASONS, 0.9);
        1.0 + (self.season(c, month) - 1.0) / SEASONS * swing
    }

    /// The season across a tribe's land, weighted by what each parcel yields.
    pub fn season_of(&self, cells: &[usize], month: u32) -> f32 {
        let (mut total, mut now) = (0.0f32, 0.0f32);
        for &c in cells {
            let yielded = self.wild_yield(c);
            total += yielded;
            now += yielded * self.season(c, month);
        }
        if total <= 0.0 { 1.0 } else { now / total }
    }

    /// Centre of a set of parcels, in parcel coordinates.
    pub fn centre(&self, cells: &[usize]) -> Option<(f32, f32)> {
        if cells.is_empty() {
            return None;
        }
        let n = cells.len() as f32;
        let x = cells.iter().map(|&c| (c % self.side) as f32).sum::<f32>() / n;
        let y = cells.iter().map(|&c| (c / self.side) as f32).sum::<f32>() / n;
        Some((x, y))
    }

    /// Steps between two parcels.
    pub fn distance(&self, a: usize, b: usize) -> usize {
        let ((ax, ay), (bx, by)) = (self.at[a], self.at[b]);
        (ax.abs_diff(bx) + ay.abs_diff(by)) as usize
    }

    /// How far apart two sets of parcels lie, centre to centre: infinitely far
    /// if either is empty.
    pub fn gap(&self, a: &[usize], b: &[usize]) -> f32 {
        match (self.centre(a), self.centre(b)) {
            (Some((ax, ay)), Some((bx, by))) => ((ax - bx).powi(2) + (ay - by).powi(2)).sqrt(),
            _ => f32::INFINITY,
        }
    }

    /// Where `n` founding tribes start, at most one to a corner: a lone one on
    /// the most fertile parcel, several each on the best parcel near a corner
    /// (two in opposite corners).
    pub fn starting_parcels(&self, n: usize) -> Vec<usize> {
        let fertility = &self.fertility;
        let best = |cells: &mut dyn Iterator<Item = usize>| cells.max_by(|&a, &b| fertility[a].total_cmp(&fertility[b]));
        let side = self.side;
        if n <= 1 || side < 2 {
            return best(&mut (0..self.len())).into_iter().collect();
        }
        let near = side.div_ceil(4).min(side / 2);
        [(false, false), (true, true), (true, false), (false, true)]
            .iter()
            .take(n)
            .filter_map(|&(right, bottom)| {
                let at = |far: bool, i: usize| if far { side - 1 - i } else { i };
                best(&mut (0..near * near).map(|i| at(bottom, i / near) * side + at(right, i % near)))
            })
            .collect()
    }

    /// The 4 adjacent parcels (fewer at the edges).
    pub fn neighbours(&self, c: usize) -> Around {
        let (x, y, s) = (c % self.side, c / self.side, self.side);
        let mut out = Around { cells: [0; 4], n: 0 };
        let mut push = |c: usize| {
            out.cells[out.n] = c;
            out.n += 1;
        };
        if x > 0 {
            push(c - 1);
        }
        if x + 1 < s {
            push(c + 1);
        }
        if y > 0 {
            push(c - s);
        }
        if y + 1 < s {
            push(c + s);
        }
        out
    }

    /// How many people a parcel's wild food feeds this year: what is left of it
    /// after clearing and overuse.
    fn wild_yield(&self, c: usize) -> f32 {
        let wild = 1.0 - (self.plots[c] as f32 + self.resting.overgrown(c)) * farm::WILD_PER_PLOT / self.parcel_capacity;
        self.parcel_capacity * self.fertility[c] * self.weather[c] * wild * self.health(c)
    }

    /// This year's carrying capacity of a parcel: wild food, crops and herds.
    pub fn yield_of(&self, c: usize) -> f32 {
        let crops = self.crops[c] * farm::crop_yield(self, c, self.weather[c]);
        self.wild_yield(c) + crops + herds::feeds(self, c)
    }

    pub fn wild_capacity(&self, cells: &[usize]) -> f32 {
        cells.iter().map(|&c| self.wild_yield(c)).sum()
    }

    /// Plots that can still be cleared on a parcel.
    pub fn room(&self, c: usize) -> u32 {
        ((farm::MAX_CLEARED * self.parcel_capacity / farm::WILD_PER_PLOT) as u32).saturating_sub(self.plots[c])
    }

    /// How far the seasons are shifted across a set of parcels, on average.
    pub fn mean_phase(&self, cells: &[usize]) -> f32 {
        cells.iter().map(|&c| self.season_phase[c]).sum::<f32>() / cells.len().max(1) as f32
    }

    pub fn capacity_of(&self, cells: &[usize]) -> f32 {
        cells.iter().map(|&c| self.yield_of(c)).sum()
    }

    /// Someone's feet wear a parcel down.
    pub fn tread(&mut self, c: usize, wear: f32) {
        self.road[c] = (self.road[c] + wear).min(MOST_ROAD);
    }

    /// Word gets round that a parcel is dangerous.
    pub fn alarm(&mut self, c: usize, risk: f32) {
        self.risk[c] = (self.risk[c] + risk).min(1.0);
    }

    /// A month in which roads grow over and robberies are forgotten.
    pub fn overgrow(&mut self) {
        for (values, left) in [(&mut self.road, ROAD_LEFT), (&mut self.risk, RISK_LEFT)] {
            for v in values.iter_mut().filter(|v| **v > 0.0) {
                *v = if *v * left < FAINT { 0.0 } else { *v * left };
            }
        }
    }

    /// Unclaimed parcels bordering `cells`, best land first.
    pub fn open_frontier(&self, cells: &[usize]) -> Vec<usize> {
        let mut frontier: Vec<usize> =
            cells.iter().flat_map(|&c| self.neighbours(c)).filter(|&n| self.owner[n] == NO_OWNER).collect();
        frontier.sort_unstable();
        frontier.dedup();
        frontier.sort_by(|&a, &b| self.worth(b).total_cmp(&self.worth(a)));
        frontier
    }

    /// Ids of tribes holding parcels next to `cells`.
    pub fn neighbouring_tribes(&self, cells: &[usize], own: u32) -> Vec<u32> {
        let mut ids: Vec<u32> = Vec::new();
        for &c in cells {
            for n in self.neighbours(c) {
                let owner = self.owner[n];
                if owner != NO_OWNER && owner != own && !ids.contains(&owner) {
                    ids.push(owner);
                }
            }
        }
        ids.sort_unstable();
        ids
    }

    /// Up to `k` unclaimed parcels reachable from `cells` through unclaimed
    /// land, nearest first: where a band that strikes out on its own settles.
    pub fn open_land_near(&self, cells: &[usize], k: usize) -> Vec<usize> {
        let mut seen = vec![false; self.len()];
        let mut queue: std::collections::VecDeque<usize> = self.open_frontier(cells).into();
        for &c in &queue {
            seen[c] = true;
        }
        let mut found = Vec::new();
        while let Some(c) = queue.pop_front() {
            found.push(c);
            if found.len() == k {
                break;
            }
            for n in self.neighbours(c) {
                if !seen[n] && self.owner[n] == NO_OWNER {
                    seen[n] = true;
                    queue.push_back(n);
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    #[test]
    fn capacity_adds_up_and_fertility_varies() {
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        let land = Land::new(8, 300.0, &mut rng);
        let all: Vec<usize> = (0..land.len()).collect();
        assert!((land.capacity_of(&all) - 300.0).abs() < 1e-2);
        let (lo, hi) = land.fertility.iter().fold((f32::MAX, f32::MIN), |(l, h), &f| (l.min(f), h.max(f)));
        assert!(hi - lo > 0.3, "fertility should vary: {lo}..{hi}");
        assert_eq!(land.neighbours(0).len(), 2);
        assert_eq!(land.neighbours(9).len(), 4);
    }

    #[test]
    fn weather_is_shared_nearby_and_differs_far_away() {
        let mut rng = ChaCha8Rng::seed_from_u64(2);
        let mut land = Land::new(16, 300.0, &mut rng);
        let (mut near, mut far) = (0.0, 0.0);
        let years = 400;
        for _ in 0..years {
            land.new_year(&mut rng);
            // Parcel 0 against its neighbour, and against the far corner.
            near += (land.weather[0] - land.weather[1]).abs();
            far += (land.weather[0] - land.weather[land.len() - 1]).abs();
        }
        assert!(far > 2.0 * near, "near {near}, far {far}");
        assert!(far / years as f32 > 0.15, "distant regions should differ a lot");
    }
}
