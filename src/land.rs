//! The land: a square grid of parcels. Each parcel has a base fertility that
//! varies smoothly across the map (rich valleys, poor uplands) and a yearly
//! weather factor that varies by region, so a bad year can hit one area harder
//! than another. A tribe's carrying capacity is the sum of its parcels' yields.

use rand::Rng;

pub const NO_OWNER: u32 = u32::MAX;

/// Spread of base fertility around the mean (0.3x to 1.7x before smoothing).
const FERTILITY_SPREAD: f32 = 0.7;
/// Spread of yearly weather (0.7x to 1.3x before smoothing).
const WEATHER_SPREAD: f32 = 0.3;
const SMOOTHING_PASSES: usize = 2;

pub struct Land {
    pub side: usize,
    /// Carrying capacity of an average parcel in an average year.
    pub parcel_capacity: f32,
    pub fertility: Vec<f32>,
    pub weather: Vec<f32>,
    /// Id of the tribe holding each parcel, or NO_OWNER.
    pub owner: Vec<u32>,
}

impl Land {
    pub fn new(side: usize, capacity: f32, rng: &mut impl Rng) -> Self {
        let n = side * side;
        let mut land = Land {
            side,
            parcel_capacity: capacity / n as f32,
            fertility: vec![1.0; n],
            weather: vec![1.0; n],
            owner: vec![NO_OWNER; n],
        };
        land.fertility = land.smooth_noise(FERTILITY_SPREAD, rng);
        // Normalise so the biome's total capacity matches the configured value.
        let mean = land.fertility.iter().sum::<f32>() / n as f32;
        for f in &mut land.fertility {
            *f /= mean;
        }
        land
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

    /// New year, new weather.
    pub fn new_year(&mut self, rng: &mut impl Rng) {
        self.weather = self.smooth_noise(WEATHER_SPREAD, rng);
    }

    /// The 4 adjacent parcels (fewer at the edges).
    pub fn neighbours(&self, c: usize) -> Vec<usize> {
        let (x, y, s) = (c % self.side, c / self.side, self.side);
        let mut out = Vec::with_capacity(4);
        if x > 0 {
            out.push(c - 1);
        }
        if x + 1 < s {
            out.push(c + 1);
        }
        if y > 0 {
            out.push(c - s);
        }
        if y + 1 < s {
            out.push(c + s);
        }
        out
    }

    /// This year's carrying capacity of a parcel.
    pub fn yield_of(&self, c: usize) -> f32 {
        self.parcel_capacity * self.fertility[c] * self.weather[c]
    }

    pub fn capacity_of(&self, cells: &[usize]) -> f32 {
        cells.iter().map(|&c| self.yield_of(c)).sum()
    }

    /// Unclaimed parcels bordering `cells`, best land first.
    pub fn open_frontier(&self, cells: &[usize]) -> Vec<usize> {
        let mut frontier: Vec<usize> =
            cells.iter().flat_map(|&c| self.neighbours(c)).filter(|&n| self.owner[n] == NO_OWNER).collect();
        frontier.sort_unstable();
        frontier.dedup();
        frontier.sort_by(|&a, &b| self.fertility[b].total_cmp(&self.fertility[a]));
        frontier
    }

    /// Ids of tribes holding parcels next to `cells`.
    pub fn neighbouring_tribes(&self, cells: &[usize], own: u32) -> Vec<u32> {
        let mut ids: Vec<u32> = cells
            .iter()
            .flat_map(|&c| self.neighbours(c))
            .map(|n| self.owner[n])
            .filter(|&o| o != NO_OWNER && o != own)
            .collect();
        ids.sort_unstable();
        ids.dedup();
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
}
