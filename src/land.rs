//! The land: a grid of parcels, hexes with seas, rivers and mountains (see
//! `terrain`), or where that is turned off plain squares. Each parcel has a base fertility that
//! varies smoothly across the map (rich valleys, poor uplands) and a yearly
//! weather factor that varies by region: nearby parcels share their good and
//! bad years, distant regions don't, and droughts can last. The lean season
//! also comes earlier or later from region to region. A tribe's carrying
//! capacity is the sum of its parcels' yields.

use crate::nomads;
use crate::maths::Maths;
use crate::ancestors::Roots;
use crate::belief::Monument;
use crate::climate;
use crate::farm;
use crate::herds;
use crate::terrain;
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
pub(crate) const SEASONS: f32 = 0.3;
/// The same for grass on average ground.
const GRASS_SEASONS: f32 = 0.6;
/// How far, in months, the lean season shifts from one end of the map to the other at most.
const SEASON_SHIFT: f32 = 3.0;

/// Length of a side of the map, in metres: about the size of Cyprus.
const MAP_METERS: f32 = 96_000.0;
/// Height of a row of hexes, and the area of one, next to its width and that squared.
const HEX_ROW: f32 = 0.866_025_4;
/// Steps to somewhere that nobody can walk to. More than anyone goes, and little
/// enough to add to.
pub const UNREACHABLE: usize = usize::MAX / 2;
/// Most parcels of sea that boats cross to settle, trade or fight.
pub(crate) const CROSSING: u8 = 2;
/// Wild food a plot takes the place of on a hex map, next to `farm::WILD_PER_PLOT`:
/// its parcels are worked as intensively as real ones were, from hamlets and all
/// around the year.
const HEX_PER_PLOT: f32 = 0.25;
/// What a plot yields on a hex map, next to one on plain squares, for the same reason.
const HEX_HARVEST: f32 = 1.3;
/// Most of the ground along a river or on the plains that can be cleared.
const FLAT_CLEARED: f32 = 0.75;
/// How much more fertile a river makes its banks.
const SILT: f32 = 1.1;
/// How much harder people are to beat by those who have to wade a river to them.
pub const RIVER_LINE: f32 = 1.25;
/// What people without warm clothes think of land in the mountains, and what
/// anyone thinks of land over the sea, next to what it yields.
pub const TOO_COLD: f32 = 0.25;
const OVERSEAS: f32 = 0.8;

/// What the ground of a parcel is like. All of it is plains where terrain is off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Terrain {
    Plains = 0,
    Forest = 1,
    Hills = 2,
    Mountain = 3,
    Desert = 4,
    Sea = 5,
}

impl Terrain {
    pub const COUNT: usize = 6;
    pub const ALL: [Terrain; Terrain::COUNT] =
        [Terrain::Plains, Terrain::Forest, Terrain::Hills, Terrain::Mountain, Terrain::Desert, Terrain::Sea];

    pub fn name(self) -> &'static str {
        match self {
            Terrain::Plains => "plains",
            Terrain::Forest => "forest",
            Terrain::Hills => "hills",
            Terrain::Mountain => "mountain",
            Terrain::Desert => "desert",
            Terrain::Sea => "sea",
        }
    }

    /// How much harder people are to beat on their own ground there.
    fn defence(self) -> f32 {
        match self {
            Terrain::Hills => 1.15,
            Terrain::Mountain => 1.3,
            _ => 1.0,
        }
    }
}

/// What a people that looks for new ground has for it: boats, and clothes for
/// the mountains; and whether it is after fields as much as wild food.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outfit {
    pub boats: bool,
    pub warm: bool,
    pub farms: bool,
    /// Whether they live enough by their herds to look for grass (see `pasture_appeal`).
    pub grazes: bool,
    /// How warm they like it, if that is to matter (see `climate`).
    pub comfort: Option<f32>,
}

/// The hex over one of the six sides of another, unless that is off the map. Rows
/// are shifted by turns: pointy side up, the odd rows half a hex to the right. The
/// sides go round with the clock from the upper right, so the side a hex shares
/// with another is three on from the one that other shares with it.
pub(crate) fn hex_over(side: usize, c: usize, i: usize) -> Option<usize> {
    const EVEN: [(isize, isize); 6] = [(0, -1), (1, 0), (0, 1), (-1, 1), (-1, 0), (-1, -1)];
    const ODD: [(isize, isize); 6] = [(1, -1), (1, 0), (1, 1), (0, 1), (-1, 0), (0, -1)];
    let (dx, dy) = if (c / side).is_multiple_of(2) { EVEN[i] } else { ODD[i] };
    let (x, y) = ((c % side) as isize + dx, (c / side) as isize + dy);
    let on = 0..side as isize;
    (on.contains(&x) && on.contains(&y)).then(|| y as usize * side + x as usize)
}

/// The hexes next to one, up to six.
pub(crate) fn hex_neighbours(side: usize, c: usize) -> Around {
    let mut out = Around::default();
    (0..6).filter_map(|i| hex_over(side, c, i)).for_each(|n| out.push(n));
    out
}

/// The squares next to one, up to four.
fn square_neighbours(side: usize, c: usize) -> Around {
    let (x, y) = (c % side, c / side);
    let mut out = Around::default();
    if x > 0 {
        out.push(c - 1);
    }
    if x + 1 < side {
        out.push(c + 1);
    }
    if y > 0 {
        out.push(c - side);
    }
    if y + 1 < side {
        out.push(c + side);
    }
    out
}

/// Steps between two hexes as the crow flies.
pub(crate) fn hex_steps(side: usize, a: usize, b: usize) -> usize {
    let axial = |c: usize| {
        let (col, row) = ((c % side) as isize, (c / side) as isize);
        (col - (row - (row & 1)) / 2, row)
    };
    let ((aq, ar), (bq, br)) = (axial(a), axial(b));
    let (q, r) = (aq - bq, ar - br);
    q.unsigned_abs().max(r.unsigned_abs()).max((q + r).unsigned_abs())
}

/// The middle of a hex, in widths of one.
pub(crate) fn hex_centre(side: usize, c: usize) -> (f32, f32) {
    let (col, row) = (c % side, c / side);
    (col as f32 + 0.5 * (row & 1) as f32, row as f32 * HEX_ROW)
}

/// How fertile each parcel is, with what follows from that alone worked out
/// beforehand. It reads like a slice, and only changes through `set` and `fill`,
/// so the rest always keeps up.
pub struct Fertility {
    of: Vec<f32>,
    /// What each parcel does for crops, and for the pasture of each kind of animal.
    crops: Vec<f32>,
    pasture: Vec<[f32; herds::SPECIES]>,
    /// How much better or worse for crops the kind of ground makes each parcel.
    tillage: Vec<f32>,
    /// The kind of ground, or nothing where terrain is off, and whether a river
    /// runs along it, to work this out again.
    terrain: Vec<Terrain>,
    banks: Vec<bool>,
    /// Which parcels are dry grassland (see `nomads`). Empty where nobody asks.
    steppe: Vec<bool>,
    /// How much more every field brings in than usual (see `density`).
    brings: f32,
    /// How much richer the grass grows where crops do poorly (see `herds::MARGINAL`), or 0.
    rich: f32,
}

impl Fertility {
    fn new(of: Vec<f32>, terrain: Vec<Terrain>, banks: Vec<bool>, steppe: Vec<bool>) -> Self {
        let dry = |c: usize| steppe.get(c).is_some_and(|&d| d);
        let ground = |c: usize| terrain.get(c).copied();
        let wet = |c: usize| banks.get(c).is_some_and(|&b| b);
        let tillage: Vec<f32> = (0..of.len()).map(|c| ground(c).map_or(1.0, |t| farm::tillage(t, wet(c))) * if dry(c) { nomads::SOD } else { 1.0 }).collect();
        let crops = of.iter().zip(&tillage).map(|(&f, t)| farm::fertile(f) * t * if terrain.is_empty() { 1.0 } else { HEX_HARVEST }).collect();
        let pasture = of
            .iter()
            .enumerate()
            .map(|(c, &f)| {
                let grass = ground(c).map_or([1.0; herds::SPECIES], herds::grazing_on);
                let base = herds::fertile(f);
                std::array::from_fn(|k| base[k] * grass[k] * if dry(c) { nomads::GRASS[k] } else { 1.0 })
            })
            .collect();
        Fertility {
            of,
            crops,
            pasture,
            tillage,
            terrain,
            banks,
            steppe,
            brings: 1.0,
            rich: 0.0,
        }
    }

    /// Whether a parcel is dry grassland.
    pub fn is_steppe(&self, c: usize) -> bool {
        self.steppe.get(c).is_some_and(|&d| d)
    }

    /// These parcels are, and no others.
    pub(crate) fn dry_out(&mut self, steppe: Vec<bool>) {
        self.steppe = steppe;
        self.renew();
    }

    /// A river comes to run along a parcel.
    fn water(&mut self, c: usize) {
        self.banks.resize(self.of.len(), false);
        if !std::mem::replace(&mut self.banks[c], true) {
            self.renew();
        }
    }

    fn renew(&mut self) {
        let take = std::mem::take::<Vec<f32>>;
        let (brings, rich) = (self.brings, self.rich);
        *self = Fertility::new(take(&mut self.of), std::mem::take(&mut self.terrain), std::mem::take(&mut self.banks), std::mem::take(&mut self.steppe));
        self.bring(brings);
        self.enrich(rich);
    }

    /// Grass grows the richer where the ground is the poorer for crops: mountain meadows,
    /// desert scrub and hill pasture, `rich` times more for ground that bears no crops at all.
    pub(crate) fn enrich(&mut self, rich: f32) {
        if rich == 0.0 && self.rich == 0.0 {
            return;
        }
        let (before, after) = (|t: f32| 1.0 + self.rich * (1.0 - t).max(0.0), |t: f32| 1.0 + rich * (1.0 - t).max(0.0));
        for (p, &t) in self.pasture.iter_mut().zip(&self.tillage) {
            let more = after(t) / before(t);
            p.iter_mut().for_each(|x| *x *= more);
        }
        self.rich = rich;
    }

    fn bring(&mut self, brings: f32) {
        self.crops.iter_mut().for_each(|c| *c *= brings / self.brings);
        self.brings = brings;
    }

    /// How good a parcel is for fields.
    pub fn arable(&self, c: usize) -> f32 {
        self.of[c] * self.tillage[c]
    }

    pub fn crops(&self, c: usize) -> f32 {
        self.crops[c]
    }

    /// How much better or worse for crops the kind of ground makes a parcel.
    pub fn tillage(&self, c: usize) -> f32 {
        self.tillage[c]
    }

    pub fn pasture(&self, c: usize, kind: usize) -> f32 {
        self.pasture[c][kind]
    }

    /// The ground of a parcel is worth so much now, for crops and for grass alike (see `scars`).
    pub(crate) fn wear(&mut self, c: usize, to: f32) {
        self.of[c] = to;
        let grass = self.terrain.get(c).copied().map_or([1.0; herds::SPECIES], herds::grazing_on);
        let base = herds::fertile(to);
        let dry = self.is_steppe(c);
        self.pasture[c] = std::array::from_fn(|k| base[k] * grass[k] * if dry { nomads::GRASS[k] } else { 1.0 });
        let more = 1.0 + self.rich * (1.0 - self.tillage[c]).max(0.0);
        self.pasture[c].iter_mut().for_each(|x| *x *= more);
        self.crops[c] = farm::fertile(to) * self.tillage[c] * if self.terrain.is_empty() { 1.0 } else { HEX_HARVEST };
        self.crops[c] *= self.brings;
    }

    #[cfg(test)]
    pub fn set(&mut self, c: usize, fertility: f32) {
        self.of[c] = fertility;
        self.renew();
    }

    #[cfg(test)]
    pub fn fill(&mut self, fertility: f32) {
        self.of.fill(fertility);
        self.renew();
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

/// The parcels next to one: up to four squares, or six hexes.
#[derive(Clone, Copy, Default)]
pub struct Around {
    cells: [usize; 6],
    n: usize,
}

impl Around {
    fn push(&mut self, c: usize) {
        self.cells[self.n] = c;
        self.n += 1;
    }
}

impl std::ops::Deref for Around {
    type Target = [usize];
    fn deref(&self) -> &[usize] {
        &self.cells[..self.n]
    }
}

impl IntoIterator for Around {
    type Item = usize;
    type IntoIter = std::iter::Take<std::array::IntoIter<usize, 6>>;
    fn into_iter(self) -> Self::IntoIter {
        self.cells.into_iter().take(self.n)
    }
}

/// The yield of a parcel with the seasons this far off, and swinging this far, next
/// to its yearly average.
fn season(phase: f32, swing: f32, month: u32) -> f32 {
    let m = month as f32 + phase;
    1.0 + swing * (std::f32::consts::TAU * m / 12.0).sine()
}

pub struct Land {
    pub side: usize,
    /// Whether the parcels are hexes with terrain on them, or plain squares.
    pub hex: bool,
    /// Width of a parcel.
    pub parcel_meters: f32,
    pub terrain: Vec<Terrain>,
    /// Whether each parcel lies on land cut off from the mainland, and next to
    /// the sea.
    pub island: Vec<bool>,
    coastal: Vec<bool>,
    /// Which stretch of connected land each parcel is on.
    landmass: Vec<Option<usize>>,
    /// Steps by land between any two parcels, `u16::MAX` where there is no way.
    /// Only on a hex map.
    land_dist: Vec<u16>,
    /// The same for those with boats, who cross up to `CROSSING` parcels of sea
    /// at a time.
    sail_dist: Vec<u16>,
    /// The coasts that boats reach from each parcel of coast, on other land or a
    /// long way round by foot, and over how many parcels of sea.
    pub sea_links: Vec<Vec<(usize, u8)>>,
    /// The sides of each parcel along which a river runs, and those with a bridge
    /// over it, one bit per side as `side_between` counts them. Both parcels that
    /// share a side always agree (see `set_river_edge`), and no river runs along
    /// the sea.
    pub river_edge: Vec<u8>,
    pub bridge_edge: Vec<u8>,
    /// Carrying capacity of an average parcel of land in an average year.
    pub parcel_capacity: f32,
    /// Wild food a plot takes the place of, next to what it usually does (see `density`).
    room: f32,
    pub fertility: Fertility,
    pub weather: Vec<f32>,
    /// How low rivers run at each parcel after years of drought, 0 to 1, and how much of
    /// what grows a dim sun takes this year (see `disasters`).
    pub river_low: Vec<f32>,
    /// Ditches and terraces (see `earthworks`).
    pub works: crate::earthworks::Works,
    /// Salt in the fields, and what each parcel's ground was worth before anyone wore it
    /// down (see `scars`).
    pub scars: crate::scars::Scars,
    pub dim: f32,
    /// This year's weather anomaly (weather - 1 before clamping), carried into next year.
    anomaly: Vec<f32>,
    /// Each parcel's offset of the seasons, in months, and its yield in each month.
    season_phase: Vec<f32>,
    seasons: Vec<[f32; 12]>,
    /// How far the seasons swing on each parcel, and how warm it is there over the
    /// year, in degrees. Empty where one climate does for all (see `climate`).
    season_swing: Vec<f32>,
    pub warmth: Vec<f32>,
    /// How warm it is on low ground at the northern and the southern end of the map (see `climate`).
    pub ends: (f32, f32),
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
    /// The parcels next to each.
    around: Vec<Around>,
    /// How well each parcel's grass stands, next to ground never grazed.
    pub grass: Vec<f32>,
    /// Waste piled up on each parcel, in person-months (see `disease`).
    pub filth: Vec<f32>,
    /// How far each parcel has the drains, wells and latrines its settlement
    /// needs, 0 to 1, whether that has been counted as built, and how large the
    /// settlement is (see `urban`).
    pub sanitation: Vec<f32>,
    pub(crate) drained: Vec<bool>,
    /// What lies in the ground, and the parcels charcoal burners have stripped
    /// that have yet to grow back (see `mining`).
    pub mines: Vec<crate::mining::Mine>,
    pub stripped: Vec<bool>,
    pub tier: Vec<urban::Tier>,
    /// How far each parcel has a water mill, 0 to 1, whether it has been counted
    /// as built, and whether anyone saw to it this month (see `urban`).
    pub mill: Vec<f32>,
    pub(crate) milled: Vec<bool>,
    pub(crate) mill_kept: Vec<bool>,
    /// How well trodden each parcel is, 0 to `MOST_ROAD`: from `TRACK` there is a
    /// track across it, and from `ROAD` a road (see `trade`).
    pub road: Vec<f32>,
    /// How far each parcel is paved with stone, and how far there is an aqueduct to it, 0 to
    /// 1 (see `civic`).
    pub paved: Vec<f32>,
    pub aqueduct: Vec<f32>,
    /// How far there is a wall of stone round each camp, 0 to 1 (see `sieges`).
    pub wall: Vec<f32>,
    /// How dangerous travellers hold each parcel to be, 0 to 1, for those lately
    /// robbed there (see `bandits`).
    pub risk: Vec<f32>,
    /// Id of the tribe holding each parcel, or NO_OWNER.
    pub owner: Vec<u32>,
}

impl Land {
    /// A map of plain squares.
    pub fn new(side: usize, capacity: f32, rng: &mut impl Rng) -> Self {
        Self::on(side, capacity, Vec::new(), rng)
    }

    /// A map of hexes with terrain. `rng` is for the soil and the seasons, as on
    /// any map, and `shape` for the lie of the land.
    pub fn with_terrain(side: usize, capacity: f32, rng: &mut impl Rng, shape: &mut impl Rng) -> Self {
        let map = terrain::generate(side, shape);
        Self::along(side, capacity, map.terrain, &map.rivers, rng)
    }

    /// Land on some terrain without rivers, or on none in particular.
    pub(crate) fn on(side: usize, capacity: f32, terrain: Vec<Terrain>, rng: &mut impl Rng) -> Self {
        Self::along(side, capacity, terrain, &[], rng)
    }

    /// Land on some terrain, with rivers that run between these pairs of parcels.
    pub(crate) fn along(side: usize, capacity: f32, terrain: Vec<Terrain>, rivers: &[(usize, usize)], rng: &mut impl Rng) -> Self {
        let n = side * side;
        let hex = !terrain.is_empty();
        let dry = n - terrain.iter().filter(|&&t| t == Terrain::Sea).count();
        let mut land = Land {
            side,
            hex,
            parcel_meters: MAP_METERS / side as f32,
            terrain: if hex { terrain.clone() } else { vec![Terrain::Plains; n] },
            island: vec![false; n],
            coastal: vec![false; n],
            landmass: vec![Some(0); n],
            land_dist: Vec::new(),
            sail_dist: Vec::new(),
            sea_links: vec![Vec::new(); n],
            river_edge: vec![0; n],
            bridge_edge: vec![0; n],
            parcel_capacity: capacity / dry.max(1) as f32,
            room: 1.0,
            fertility: Fertility::new(Vec::new(), Vec::new(), Vec::new(), Vec::new()),
            weather: vec![1.0; n],
            river_low: vec![0.0; n],
            works: Default::default(),
            scars: Default::default(),
            dim: 0.0,
            anomaly: vec![0.0; n],
            season_phase: vec![0.0; n],
            seasons: Vec::new(),
            season_swing: vec![SEASONS; n],
            warmth: Vec::new(),
            ends: climate::ENDS,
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
            around: (0..n).map(|c| if hex { hex_neighbours(side, c) } else { square_neighbours(side, c) }).collect(),
            grass: vec![1.0; n],
            filth: vec![0.0; n],
            sanitation: vec![0.0; n],
            drained: vec![false; n],
            mines: Vec::new(),
            stripped: vec![false; n],
            tier: vec![urban::Tier::Camp; n],
            mill: vec![0.0; n],
            milled: vec![false; n],
            mill_kept: vec![false; n],
            road: vec![0.0; n],
            paved: vec![0.0; n],
            aqueduct: vec![0.0; n],
            wall: vec![0.0; n],
            risk: vec![0.0; n],
            owner: vec![NO_OWNER; n],
        };
        if hex {
            land.survey();
        }
        for &(a, b) in rivers {
            land.mark_river(a, b);
        }
        land.season_phase = land.regional_noise(rng).into_iter().map(|v| v * SEASON_SHIFT).collect();
        land.set_seasons();
        let mut fertility = land.smooth_noise(FERTILITY_SPREAD, rng);
        for (f, _) in fertility.iter_mut().zip(&terrain).filter(|x| *x.1 == Terrain::Sea) {
            *f = 0.0;
        }
        for (c, f) in fertility.iter_mut().enumerate().filter(|(c, _)| land.has_river(*c)) {
            debug_assert!(!land.is_sea(c));
            *f *= SILT;
        }
        // Normalise so the biome's total capacity matches the configured value.
        let mean = fertility.iter().sum::<f32>() / dry.max(1) as f32;
        for f in &mut fertility {
            *f /= mean;
        }
        let banks = (0..n).map(|c| land.has_river(c)).collect();
        land.fertility = Fertility::new(fertility, terrain, banks, Vec::new());
        land
    }

    /// Work out each parcel's yield month by month.
    fn set_seasons(&mut self) {
        self.seasons = self.season_phase.iter().zip(&self.season_swing).map(|(&phase, &swing)| std::array::from_fn(|month| season(phase, swing, month as u32))).collect();
    }

    /// Make it colder in the north and up in the mountains than in the south (see
    /// `climate`), with seasons that swing further where it is cold.
    pub fn set_climate(&mut self, rng: &mut impl Rng) {
        self.warmth = climate::lie_of(self, rng);
        self.season_swing = self.warmth.iter().map(|&w| climate::swing(w)).collect();
        self.set_seasons();
    }

    /// Row and number of rows of a parcel, from the north.
    pub(crate) fn row(&self, c: usize) -> (usize, usize) {
        (self.at[c].1 as usize, self.side)
    }

    /// Work out what follows from where the sea is.
    fn survey(&mut self) {
        let n = self.len();
        let (landmass, sizes) = terrain::landmasses(self.side, &self.terrain);
        let main = (0..sizes.len()).max_by_key(|&i| (sizes[i], std::cmp::Reverse(i)));
        self.island = landmass.iter().map(|m| m.is_some() && *m != main).collect();
        self.landmass = landmass;
        self.coastal = (0..n).map(|c| !self.is_sea(c) && self.neighbours(c).iter().any(|&x| self.is_sea(x))).collect();
        self.land_dist = vec![u16::MAX; n * n];
        for from in 0..n {
            self.land_dist[from * n + from] = 0;
            let mut queue = std::collections::VecDeque::from([from]);
            while let Some(c) = queue.pop_front().filter(|_| !self.is_sea(from)) {
                let steps = self.land_dist[from * n + c] + 1;
                for next in self.neighbours(c) {
                    if !self.is_sea(next) && self.land_dist[from * n + next] == u16::MAX {
                        self.land_dist[from * n + next] = steps;
                        queue.push_back(next);
                    }
                }
            }
        }
        self.sail_dist = vec![u16::MAX; n * n];
        for from in 0..n {
            self.sail(from);
        }
        self.sea_links = (0..n).map(|c| self.crossings(c)).collect();
    }

    /// On a map cut out of a larger world, land that runs on past its edge is no island,
    /// however little of it is to be seen here.
    pub(crate) fn join_what_goes_on(&mut self) {
        let (n, side) = (self.len(), self.side);
        let edge = |c: usize| c < side || c + side >= n || c.is_multiple_of(side) || c % side == side - 1;
        let on: std::collections::BTreeSet<usize> = (0..n).filter(|&c| edge(c)).filter_map(|c| self.landmass[c]).collect();
        self.island = self.landmass.iter().map(|m| m.is_some_and(|m| !on.contains(&m))).collect();
    }

    /// Fill in the steps by boat and foot from one parcel of land.
    fn sail(&mut self, from: usize) {
        if self.is_sea(from) {
            return;
        }
        // A parcel, and how many of the parcels of sea just behind led to it.
        const RUNS: usize = CROSSING as usize + 1;
        let n = self.len();
        let mut seen = vec![false; n * RUNS];
        seen[from * RUNS] = true;
        let mut queue = std::collections::VecDeque::from([(from, 0, 0u16)]);
        while let Some((c, run, steps)) = queue.pop_front() {
            if !self.is_sea(c) {
                let found = &mut self.sail_dist[from * n + c];
                *found = steps.min(*found);
            }
            for next in self.neighbours(c) {
                let run = if self.is_sea(next) { run + 1 } else { 0 };
                if run < RUNS && !seen[next * RUNS + run] {
                    seen[next * RUNS + run] = true;
                    queue.push_back((next, run, steps + 1));
                }
            }
        }
    }

    /// The coasts within a crossing of a parcel, other than those that are as
    /// easy to walk to.
    fn crossings(&self, from: usize) -> Vec<(usize, u8)> {
        let mut found: Vec<(usize, u8)> = Vec::new();
        if !self.coastal[from] {
            return found;
        }
        let mut seen = vec![from];
        let mut reached = vec![from];
        for sea in 0..=CROSSING {
            let mut next = Vec::new();
            for n in reached.iter().flat_map(|&c| self.neighbours(c)) {
                if seen.contains(&n) {
                    continue;
                }
                seen.push(n);
                if self.is_sea(n) {
                    next.push(n);
                } else if sea > 0 && self.distance(from, n) > 2 * (sea as usize + 1) {
                    found.push((n, sea));
                }
            }
            reached = next;
        }
        found.sort_unstable();
        found
    }

    pub fn is_sea(&self, c: usize) -> bool {
        self.terrain[c] == Terrain::Sea
    }

    /// Whether people can go there on foot.
    pub fn is_passable(&self, c: usize) -> bool {
        !self.is_sea(c)
    }

    pub fn is_coastal(&self, c: usize) -> bool {
        self.coastal[c]
    }

    pub fn is_island(&self, c: usize) -> bool {
        self.island[c]
    }

    // ---- Rivers ----

    /// Whether a river runs along any side of a parcel.
    pub fn has_river(&self, c: usize) -> bool {
        self.river_edge[c] != 0
    }

    /// The side of hex `a` that faces hex `b`, in the order of `neighbours` with
    /// those off the map counted in: 0 is the upper right, and on with the clock.
    /// None if they aren't adjacent hexes.
    pub fn side_between(&self, a: usize, b: usize) -> Option<usize> {
        if !self.hex {
            return None;
        }
        (0..6).find(|&i| hex_over(self.side, a, i) == Some(b))
    }

    fn marked(&self, edges: &[u8], a: usize, b: usize) -> bool {
        edges[a] != 0 && self.side_between(a, b).is_some_and(|i| edges[a] & 1 << i != 0)
    }

    /// Whether a river runs between two adjacent parcels.
    pub fn crosses_river(&self, a: usize, b: usize) -> bool {
        self.marked(&self.river_edge, a, b)
    }

    /// Whether there is a bridge between two adjacent parcels.
    pub fn has_bridge(&self, a: usize, b: usize) -> bool {
        self.marked(&self.bridge_edge, a, b)
    }

    /// Whether people who go from one parcel to the next have to wade a river.
    pub fn must_ford(&self, a: usize, b: usize) -> bool {
        self.crosses_river(a, b) && !self.has_bridge(a, b)
    }

    /// Note a river on both sides of an edge. Returns whether there can be one.
    fn mark_river(&mut self, a: usize, b: usize) -> bool {
        let Some(i) = self.side_between(a, b).filter(|_| !self.is_sea(a) && !self.is_sea(b)) else { return false };
        self.river_edge[a] |= 1 << i;
        self.river_edge[b] |= 1 << ((i + 3) % 6);
        true
    }

    /// A river runs between two adjacent parcels of land from now on. Anywhere else
    /// this does nothing. What grows wild there stays what it was.
    pub fn set_river_edge(&mut self, a: usize, b: usize) {
        if self.mark_river(a, b) {
            self.fertility.water(a);
            self.fertility.water(b);
        }
    }

    /// Build a bridge between two adjacent parcels, if there is a river to cross,
    /// or let it fall.
    pub fn set_bridge_edge(&mut self, a: usize, b: usize, built: bool) {
        let Some(i) = self.side_between(a, b).filter(|_| self.crosses_river(a, b)) else { return };
        for (c, i) in [(a, i), (b, (i + 3) % 6)] {
            if built {
                self.bridge_edge[c] |= 1 << i;
            } else {
                self.bridge_edge[c] &= !(1 << i);
            }
        }
    }

    /// How much harder a parcel is to take for people who come from `cells` by the
    /// shortest way: `RIVER_LINE` if every such way ends by wading a river, and 1 if
    /// they can come up dry, over a bridge or by sea.
    pub fn river_line(&self, cells: &[usize], target: usize) -> f32 {
        if !self.has_river(target) {
            return 1.0;
        }
        let steps = cells.iter().map(|&c| self.distance(c, target)).min().unwrap_or(0);
        if steps == 0 || steps >= UNREACHABLE {
            return 1.0;
        }
        let from = |n: usize| cells.iter().any(|&c| self.distance(c, n) == steps - 1);
        let dry = self.neighbours(target).into_iter().any(|n| !self.is_sea(n) && !self.must_ford(n, target) && from(n));
        if dry { 1.0 } else { RIVER_LINE }
    }

    /// Whether anyone could walk from one set of parcels to another.
    pub fn joined(&self, a: &[usize], b: &[usize]) -> bool {
        !self.hex || a.iter().any(|&x| b.iter().any(|&y| self.landmass[x].is_some() && self.landmass[x] == self.landmass[y]))
    }

    pub fn parcel_km2(&self) -> f32 {
        (self.parcel_meters / 1000.0).powi(2) * if self.hex { HEX_ROW } else { 1.0 }
    }

    /// Kilometres between the middles of two parcels, as the crow flies.
    pub fn distance_km(&self, a: usize, b: usize) -> f32 {
        self.gap(&[a], &[b]) * self.parcel_meters / 1000.0
    }

    /// How much harder people are to beat on this ground.
    pub fn high_ground(&self, c: usize) -> f32 {
        self.terrain[c].defence()
    }

    /// Stock the land with wild food that can run out.
    pub fn stock_wild(&mut self, rng: &mut impl Rng) {
        self.wild = Some(Wild::new(self, rng));
    }

    /// How rich a parcel is now, depleted or not: 1 is an average one at its best.
    pub fn worth(&self, c: usize) -> f32 {
        self.fertility[c] * self.lushness(c) * self.health(c)
    }

    /// How bearable a parcel is to live on: 1 where nothing is the matter, and little
    /// up in the mountains for people with nothing warm to wear, unless they are made
    /// for it.
    pub(crate) fn shelter(&self, c: usize, outfit: Outfit) -> f32 {
        let suits = outfit.comfort.filter(|_| !self.warmth.is_empty()).map(|comfort| climate::suits(self.warmth[c], comfort, outfit.warm));
        let hardened = suits.is_some_and(|s| s >= 1.0);
        let cold = if self.terrain[c] == Terrain::Mountain && !outfit.warm && !hardened { TOO_COLD } else { 1.0 };
        suits.map_or(cold, |s| s * cold)
    }

    /// How a parcel strikes people who look for new ground.
    pub(crate) fn appeal(&self, c: usize, outfit: Outfit) -> f32 {
        let cold = self.shelter(c, outfit);
        let fields = if outfit.farms { (1.0 + self.fertility.tillage[c]) / 2.0 } else { 1.0 };
        let land = self.worth(c) * cold * fields;
        // Grass is worth as much to a herder as game to a hunter: hills, mountain meadows, scrub
        // and steppe that feed nobody else feed their animals.
        if outfit.grazes { land.max(self.fertility.pasture(c, 0).max(self.fertility.pasture(c, 1)) * self.grass.get(c).copied().unwrap_or(1.0) * cold) } else { land }
    }

    /// How much more wild food the kind of ground gives than its fertility says.
    fn lushness(&self, c: usize) -> f32 {
        self.wild.as_ref().map_or(1.0, |w| w.lush[c])
    }

    /// Fields that take so much less room and bring in so much more.
    pub(crate) fn intensify(&mut self, (room, brings): (f32, f32)) {
        self.room = room;
        self.fertility.bring(brings);
    }

    /// Wild food lost to a cleared plot, as people fed.
    pub fn wild_per_plot(&self) -> f32 {
        self.room * if self.hex { farm::WILD_PER_PLOT * HEX_PER_PLOT } else { farm::WILD_PER_PLOT }
    }

    /// Most of a parcel that can be cleared.
    fn clearable(&self, c: usize) -> f32 {
        match self.terrain[c] {
            Terrain::Sea => 0.0,
            Terrain::Plains if self.hex => FLAT_CLEARED,
            Terrain::Forest | Terrain::Hills | Terrain::Desert if self.has_river(c) => FLAT_CLEARED,
            _ => farm::MAX_CLEARED,
        }
    }

    pub fn health(&self, c: usize) -> f32 {
        self.wild.as_ref().map_or_else(|| wild::spared(&self.crowded_out[c]), |w| w.health(c))
    }

    /// People a parcel's uncleared land feeds in an average year at its best.
    pub fn wild_area(&self, c: usize) -> f32 {
        let wild = 1.0 - (self.plots[c] as f32 + self.resting.overgrown(c)) * self.wild_per_plot() / self.parcel_capacity;
        self.parcel_capacity * self.fertility[c] * self.lushness(c) * wild
    }

    /// How full a wild source gets on a parcel, next to one without herds.
    pub fn uncrowded(&self, c: usize, source: usize) -> f32 {
        let open = 1.0 - self.crowded_out[c][source];
        // Woods grow back only as far as the soil they stand in (see `scars`).
        if source == wild::PLANTS && self.scars.on() { open * crate::scars::cover(self, c) } else { open }
    }

    pub fn len(&self) -> usize {
        self.side * self.side
    }

    /// Random values around 1.0, averaged with their neighbours so nearby
    /// parcels are alike.
    pub(crate) fn smooth_noise(&self, spread: f32, rng: &mut impl Rng) -> Vec<f32> {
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
        // Mountain meadows are for the summer.
        let swing = if self.terrain[c] == Terrain::Mountain { 0.9 } else { (GRASS_SEASONS * (2.0 - self.fertility[c])).clamp(SEASONS, 0.9) };
        1.0 + (self.season(c, month) - 1.0) / self.season_swing[c] * swing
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

    /// Centre of a set of parcels, in widths of a parcel.
    pub fn centre(&self, cells: &[usize]) -> Option<(f32, f32)> {
        if cells.is_empty() {
            return None;
        }
        let n = cells.len() as f32;
        if self.hex {
            let (x, y) = cells.iter().map(|&c| hex_centre(self.side, c)).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
            return Some((x / n, y / n));
        }
        let x = cells.iter().map(|&c| (c % self.side) as f32).sum::<f32>() / n;
        let y = cells.iter().map(|&c| (c / self.side) as f32).sum::<f32>() / n;
        Some((x, y))
    }

    /// Steps between two parcels on foot, `UNREACHABLE` if there is sea between
    /// them. The sea itself is out of reach of everywhere, so whoever looks
    /// around within some steps never finds any.
    pub fn distance(&self, a: usize, b: usize) -> usize {
        if self.hex {
            return match self.land_dist[a * self.len() + b] {
                u16::MAX => UNREACHABLE,
                steps => steps as usize,
            };
        }
        let ((ax, ay), (bx, by)) = (self.at[a], self.at[b]);
        (ax.abs_diff(bx) + ay.abs_diff(by)) as usize
    }

    /// Steps between two parcels for those with boats, `UNREACHABLE` if there is
    /// more sea on every way than they cross at a time.
    pub fn boat_distance(&self, a: usize, b: usize) -> usize {
        if !self.hex {
            return self.distance(a, b);
        }
        match self.sail_dist[a * self.len() + b] {
            u16::MAX => UNREACHABLE,
            steps => steps as usize,
        }
    }

    /// Steps between two hexes as the crow flies, over land and sea alike.
    pub fn hex_distance(&self, a: usize, b: usize) -> usize {
        hex_steps(self.side, a, b)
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
    /// (two in opposite corners). On a hex map, see `founding_seats`.
    pub fn starting_parcels(&self, n: usize) -> Vec<usize> {
        if self.hex {
            return self.founding_seats(n);
        }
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

    /// Where founding tribes start on a map with terrain: on good ground, far from
    /// each other, and with three or more, the last of them on an island if there
    /// is one large enough. Those who arrive farming come first, so it is foragers
    /// who live cut off as long as there are any.
    fn founding_seats(&self, n: usize) -> Vec<usize> {
        let livable = |c: usize| match self.terrain[c] {
            Terrain::Sea | Terrain::Mountain => false,
            Terrain::Desert => self.has_river(c),
            _ => true,
        };
        let seat = |c: usize| {
            let around = self.neighbours(c);
            let good = |c: usize| if livable(c) { self.worth(c) * (1.0 + self.fertility.tillage[c]) / 2.0 } else { 0.0 };
            (2.0 * good(c) + around.iter().map(|&x| good(x)).sum::<f32>()) / 8.0
        };
        let best = |cells: &mut dyn Iterator<Item = usize>, score: &dyn Fn(usize) -> f32| {
            cells.filter(|&c| livable(c)).max_by(|&a, &b| score(a).total_cmp(&score(b)).then(b.cmp(&a)))
        };
        let size = |c: usize| self.landmass.iter().filter(|m| **m == self.landmass[c]).count();
        let viable = |c: &usize| self.island[*c] && size(*c) >= terrain::VIABLE_ISLAND;
        let island = if n >= 3 { best(&mut (0..self.len()).filter(viable), &seat) } else { None };
        let main: Vec<usize> = (0..self.len()).filter(|&c| !self.is_sea(c) && !self.island[c]).collect();
        let mut seats: Vec<usize> = island.into_iter().collect();
        while seats.len() < n.max(1) {
            let score = |c: usize| {
                let gap = |x: f32| x.min(0.7 * self.side as f32) * 6.0 / self.side as f32;
                let apart = if n <= 1 {
                    0.0
                } else if seats.len() == island.is_some() as usize {
                    // The first of them away from the middle, to leave room for the rest.
                    gap(self.gap(&[c], &main))
                } else {
                    gap(seats.iter().map(|&s| self.hex_distance(s, c)).min().unwrap_or(0) as f32)
                };
                apart + seat(c)
            };
            let Some(next) = best(&mut main.iter().copied().filter(|c| !seats.contains(c)), &score) else { break };
            seats.push(next);
        }
        if island.is_some() {
            seats.rotate_left(1);
        }
        seats
    }

    /// The adjacent parcels, the sea included: 4 squares or 6 hexes, fewer at the
    /// edges.
    pub fn neighbours(&self, c: usize) -> Around {
        self.around[c]
    }

    /// How many people a parcel's wild food feeds this year: what is left of it
    /// after clearing and overuse.
    fn wild_yield(&self, c: usize) -> f32 {
        let wild = 1.0 - (self.plots[c] as f32 + self.resting.overgrown(c)) * self.wild_per_plot() / self.parcel_capacity;
        self.parcel_capacity * self.fertility[c] * self.lushness(c) * self.weather[c] * wild * self.health(c)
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
        ((self.clearable(c) * self.parcel_capacity / self.wild_per_plot()) as u32).saturating_sub(self.plots[c])
    }

    /// How far the seasons are shifted across a set of parcels, on average.
    pub fn mean_phase(&self, cells: &[usize]) -> f32 {
        cells.iter().map(|&c| self.season_phase[c]).sum::<f32>() / cells.len().max(1) as f32
    }

    pub fn capacity_of(&self, cells: &[usize]) -> f32 {
        cells.iter().map(|&c| self.yield_of(c)).sum()
    }

    /// Someone's feet wear a parcel down. They leave no trace on the sea.
    pub fn tread(&mut self, c: usize, wear: f32) {
        if self.is_sea(c) {
            return;
        }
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
        // Nothing grows between the stones.
        for (road, &paved) in self.road.iter_mut().zip(&self.paved).filter(|x| *x.1 > 0.0) {
            *road = road.max(paved);
        }
    }

    /// Whether nobody holds a parcel and somebody could.
    pub(crate) fn is_free(&self, c: usize) -> bool {
        self.owner[c] == NO_OWNER && !self.is_sea(c)
    }

    /// Unclaimed parcels bordering `cells`, best land first; for those with boats
    /// also on the coasts within reach of theirs.
    pub fn open_frontier(&self, cells: &[usize], outfit: Outfit) -> Vec<usize> {
        let mut frontier: Vec<usize> = cells.iter().flat_map(|&c| self.neighbours(c)).filter(|&n| self.is_free(n)).collect();
        frontier.sort_unstable();
        frontier.dedup();
        let near = frontier.len();
        if outfit.boats {
            for &(c, _) in cells.iter().flat_map(|&c| &self.sea_links[c]) {
                if self.is_free(c) && !frontier.contains(&c) {
                    frontier.push(c);
                }
            }
        }
        let mut ranked: Vec<(f32, usize)> =
            frontier.iter().enumerate().map(|(i, &c)| (self.appeal(c, outfit) * if i < near { 1.0 } else { OVERSEAS }, c)).collect();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
        ranked.into_iter().map(|x| x.1).collect()
    }

    /// Ids of tribes holding parcels next to `cells`. For those who can meet over
    /// the sea as well, see `World::neighbouring_tribes`.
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
    pub fn open_land_near(&self, cells: &[usize], k: usize, outfit: Outfit) -> Vec<usize> {
        let mut seen = vec![false; self.len()];
        let mut queue: std::collections::VecDeque<usize> = self.open_frontier(cells, outfit).into();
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
                if !seen[n] && self.is_free(n) {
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
    use crate::tech::{self, Tech};
    use crate::world::{Config, World};
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    #[test]
    fn worn_ground_keeps_its_marginal_grass() {
        let mut ground = Fertility::new(vec![1.0], vec![Terrain::Hills], vec![false], vec![true]);
        ground.enrich(2.0);
        ground.bring(1.5);
        ground.wear(0, 0.7);
        let worn = (ground.pasture[0], ground.crops[0]);
        ground.renew();
        assert_eq!(worn, (ground.pasture[0], ground.crops[0]));
    }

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

    #[test]
    fn hexes_have_six_neighbours_each_a_step_away() {
        let side = 9;
        let land = Land::on(side, 300.0, vec![Terrain::Plains; side * side], &mut ChaCha8Rng::seed_from_u64(1));
        for c in 0..land.len() {
            let around = land.neighbours(c);
            let (x, y) = (c % side, c / side);
            if (1..side - 1).contains(&x) && (1..side - 1).contains(&y) {
                assert_eq!(around.len(), 6);
            }
            for n in around {
                assert!(land.neighbours(n).contains(&c), "{c} and {n}");
                assert!((land.gap(&[c], &[n]) - 1.0).abs() < 1e-5, "all are as far off");
            }
            // With nothing in the way, walking is as short as the crow flies.
            for b in 0..land.len() {
                assert_eq!(land.distance(c, b), land.hex_distance(c, b), "{c} to {b}");
                assert_eq!(land.hex_distance(c, b), land.hex_distance(b, c));
            }
        }
        assert!((land.distance_km(0, 1) - 96.0 / side as f32).abs() < 1e-3);
    }

    #[test]
    fn the_sea_feeds_nobody_and_the_land_makes_up_for_it() {
        for seed in 0..8 {
            let (mut rng, mut shape) = (ChaCha8Rng::seed_from_u64(seed), ChaCha8Rng::seed_from_u64(seed + 100));
            let mut land = Land::with_terrain(18, 675.0, &mut rng, &mut shape);
            let all: Vec<usize> = (0..land.len()).collect();
            assert!((land.capacity_of(&all) - 675.0).abs() < 0.1);
            land.stock_wild(&mut rng);
            assert!((land.capacity_of(&all) - 675.0).abs() < 0.1, "nor does the kind of ground change the total");
            for c in all {
                if land.is_sea(c) {
                    assert_eq!((land.room(c), land.yield_of(c), land.fertility[c]), (0, 0.0, 0.0));
                    assert!(!land.is_passable(c) && !land.is_coastal(c) && !land.is_island(c));
                } else {
                    assert!(land.room(c) > 0 && land.yield_of(c) > 0.0);
                }
            }
        }
    }

    #[test]
    fn islands_are_what_the_mainland_cannot_walk_to() {
        let land = Land::on(8, 300.0, terrain::tests::strait(), &mut ChaCha8Rng::seed_from_u64(1));
        for c in 0..64 {
            assert_eq!(land.is_island(c), c % 8 < 3, "{c}");
        }
        assert!(land.is_coastal(2) && land.is_coastal(4) && !land.is_coastal(0));
        assert_eq!(land.distance(0, 7), UNREACHABLE);
        assert!(land.distance(0, 7).checked_add(land.distance(7, 0)).is_some());
        assert_eq!((land.distance(0, 1), land.hex_distance(0, 7)), (1, 7));
    }

    #[test]
    fn each_kind_of_ground_has_its_uses() {
        let mut rng = ChaCha8Rng::seed_from_u64(3);
        // A strip of each kind, away from the sea in the last one, with a river
        // between the first two hexes of each pair in the first.
        let kinds = [Terrain::Plains, Terrain::Plains, Terrain::Forest, Terrain::Hills, Terrain::Mountain, Terrain::Desert, Terrain::Plains, Terrain::Sea];
        let mut land = Land::on(8, 640.0, (0..64).map(|c| kinds[c / 8]).collect(), &mut rng);
        for c in [0, 2, 4, 6] {
            land.set_river_edge(c, c + 1);
        }
        for c in 0..56 {
            land.fertility.set(c, 1.0);
        }
        // The same luck with what grows where, on average over many maps.
        let mut has = [[0.0f32; wild::SOURCES]; 8];
        for _ in 0..200 {
            let wild = Wild::new(&land, &mut rng);
            for (c, mix) in wild.mix.iter().enumerate() {
                for (has, share) in has[c / 8].iter_mut().zip(mix) {
                    *has += share * wild.lush[c];
                }
            }
        }
        let [river, plains, forest, _, mountain, desert, coast, sea] = has;
        assert!(forest[wild::BIG] > 1.2 * plains[wild::BIG] && forest[wild::PLANTS] > 1.2 * plains[wild::PLANTS], "{forest:?} {plains:?}");
        assert!(river[wild::SMALL] > 1.25 * plains[wild::SMALL] && coast[wild::SMALL] > 1.25 * plains[wild::SMALL], "fish");
        assert!(mountain[wild::PLANTS] < 0.6 * plains[wild::PLANTS] && desert[wild::BIG] < 0.6 * plains[wild::BIG]);
        assert_eq!(sea, [0.0; wild::SOURCES]);

        let crops: Vec<f32> = [0, 1, 2, 3, 5, 4, 7].iter().map(|&row| farm::crop_yield(&land, 8 * row, 1.0)).collect();
        assert!(crops.is_sorted_by(|a, b| a > b), "river, plains, forest, hills, desert, mountain, sea: {crops:?}");
        assert!(land.room(0) > land.room(40), "and more of the flats can be cleared");
        let pasture = |row: usize, kind: usize| land.fertility.pasture(8 * row, kind);
        assert!(pasture(5, 0) > pasture(0, 0), "goats like the desert");
        assert!(pasture(5, 1) < pasture(0, 1), "and cattle don't");
        assert!(pasture(3, 0) > pasture(2, 0) && pasture(7, 0) == 0.0);
    }

    #[test]
    fn grass_grows_richer_the_poorer_the_ground_is_for_crops() {
        let ground = [Terrain::Plains, Terrain::Hills, Terrain::Desert, Terrain::Mountain];
        let usual = Fertility::new(vec![1.0; 4], ground.to_vec(), vec![false; 4], Vec::new());
        let mut rich = Fertility::new(vec![1.0; 4], ground.to_vec(), vec![false; 4], Vec::new());
        rich.enrich(herds::MARGINAL);
        let more = |c: usize| rich.pasture(c, 0) / usual.pasture(c, 0);
        assert_eq!(more(0), 1.0, "plains bear crops well");
        assert!(1.0 < more(1) && more(1) < more(2) && more(2) < more(3), "{:?}", (0..4).map(more).collect::<Vec<_>>());
        // It keeps through any reckoning again, and comes undone.
        rich.dry_out(vec![false, true, false, false]);
        assert!(rich.pasture(1, 0) > rich.pasture(0, 0));
        rich.enrich(0.0);
        rich.dry_out(Vec::new());
        assert!((0..4).all(|c| (rich.pasture(c, 1) - usual.pasture(c, 1)).abs() < 1e-6));
    }

    #[test]
    fn riverbanks_are_fertile_even_in_the_desert() {
        for kind in [Terrain::Plains, Terrain::Forest, Terrain::Hills, Terrain::Desert] {
            let mut rng = ChaCha8Rng::seed_from_u64(3);
            let mut land = Land::on(8, 640.0, vec![kind; 64], &mut rng);
            land.fertility.fill(1.0);
            let (dry, room) = (farm::crop_yield(&land, 9, 1.0), land.room(9));
            land.set_river_edge(9, 10);
            let more = farm::crop_yield(&land, 9, 1.0) / dry;
            assert!(if kind == Terrain::Desert { more > 4.0 } else { (more - 1.45).abs() < 1e-3 }, "{kind:?}: {more}");
            assert!(land.fertility.arable(9) > land.fertility.arable(11) && land.room(9) >= room, "and people go for it");
            assert_eq!(farm::crop_yield(&land, 11, 1.0), dry);
        }
        // A river makes the ground itself richer when the map is laid out, and leaves the total.
        let on = |rivers: &[(usize, usize)]| Land::along(8, 640.0, vec![Terrain::Plains; 64], rivers, &mut ChaCha8Rng::seed_from_u64(3));
        let (with, without) = (on(&[(9, 10)]), on(&[]));
        assert!((with.fertility[9] / with.fertility[20] / (without.fertility[9] / without.fertility[20]) - SILT).abs() < 1e-3);
        assert!((with.fertility.iter().sum::<f32>() - 64.0).abs() < 1e-2);
    }

    /// Without terrain everything goes as it did before there was any. Should this
    /// fail for a change to something else that is meant to make a difference, the
    /// numbers are those that `--no-terrain --years 40` prints.
    #[test]
    fn switched_off_nothing_changes() {
        // Taken again when crime came to be rarer; without crime they had not changed.
        // Taken again when learned crafts came to be kept by as many as there is work for, and courts to bring prestige.
        for (seed, farming_tribes, fingerprint) in [(2, 0, 0x1a3c_38a0), (2, 4, 0x5eee_37e8)] {
            let mut w = World::new(Config { years: 40, farming_tribes, guilds: false, ..Config::flat().lawful() }, seed);
            let untouched = w.terrain_rng.clone();
            w.run();
            assert_eq!(w.fingerprint(), fingerprint, "seed {seed}, {farming_tribes} farming tribes: {:08x}", w.fingerprint());
            assert_eq!(w.terrain_rng, untouched);
            assert_eq!(untouched.get_word_pos(), 0);
            assert_eq!(w.stats.inventions[Tech::Boats as usize], 0);
            assert!(w.sims.iter().all(|s| !tech::knows(s.knows, Tech::Boats)));
            assert_eq!(w.stats.terrain, terrain::Tally::default());
            assert!(!w.land.hex && w.land.terrain.iter().all(|&t| t == Terrain::Plains) && w.land.parcel_meters == 8000.0);
        }
    }
}
