//! What farmers grow, and blight.
//!
//! There are three kinds of crop. **Grain** likes good soil and keeps for years.
//! **Tubers** give more food, on poorer soil too, and mind a dry year less, but they take
//! more work, rot in store, and catch blight more easily. **Pulses** give less, but
//! early, feed people better, and build the soil up instead of wearing it out. Every
//! field is sown with one of them, and a household has seed of its own for each kind it
//! grows, which gets better with every harvest.
//!
//! **Blight** lives on one kind of crop. Where one kind stands field next to field it
//! comes often and takes most of it, and spreads to the next parcel. Among fields of other
//! kinds it finds less to live on. A household that grew nothing else is left with
//! little to eat and poor seed. Those who have seen it hedge more afterwards.

use crate::better_farming;
use crate::farm::{self, Field, WILD_SEED};
use crate::land::Land;
use crate::sim::{Sim, SimId};
use crate::social;
use crate::tech::Tech;
use crate::world::{ChronicleKind, World, people};
use crate::genes::Trait;
use crate::maths::Maths;
use crate::tech;
use rand::Rng;
use rand::seq::SliceRandom;

/// A kind of crop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Crop {
    #[default]
    Grain,
    Tubers,
    Pulses,
}

pub const KINDS: usize = 3;

impl Crop {
    pub const ALL: [Crop; KINDS] = [Crop::Grain, Crop::Tubers, Crop::Pulses];

    pub fn name(self) -> &'static str {
        ["grain", "tubers", "pulses"][self as usize]
    }

    fn profile(self) -> &'static Profile {
        &PROFILES[self as usize]
    }

    /// Months from sowing to harvest.
    pub fn grows(self) -> u32 {
        self.profile().grows
    }

    /// Months before the harvest in which there is something to eat in the field.
    pub fn ripe(self) -> u32 {
        self.profile().ripe
    }

    /// Work that a plot takes next to one of grain.
    pub fn labour(self) -> f32 {
        self.profile().labour
    }

    /// How much a crop takes out of the soil next to grain.
    pub fn wears(self) -> f32 {
        self.profile().wears
    }

    /// The food from a plot next to one of grain, from seed as good.
    pub fn yields(self) -> f32 {
        self.profile().yields
    }
}

/// What a kind of crop is like, next to grain unless it says otherwise.
struct Profile {
    yields: f32,
    /// Yield goes by fertility to this power, and a bad year moves it by this much
    /// more than wild food.
    fertility: f32,
    weather: f32,
    labour: f32,
    wears: f32,
    /// How fast it spoils in store.
    spoils: f32,
    /// How readily it catches blight.
    blight: f32,
    grows: u32,
    ripe: u32,
}

const PROFILES: [Profile; KINDS] = [
    Profile { yields: 1.0, fertility: farm::CROP_FERTILITY, weather: farm::CROP_WEATHER, labour: 1.0, wears: 1.0, spoils: 1.0, blight: 1.0, grows: farm::GROWING, ripe: 2 },
    Profile { yields: 1.05, fertility: 1.0, weather: 1.0, labour: 1.2, wears: 1.1, spoils: 3.0, blight: 1.5, grows: farm::GROWING, ripe: 4 },
    Profile { yields: 0.65, fertility: 1.2, weather: 1.2, labour: 0.9, wears: 0.2, spoils: 0.8, blight: 0.6, grows: 6, ripe: 1 },
];

/// Chance that a people that arrives farming has seed of each of the other kinds, and
/// how good it is.
const FOUNDING: f64 = 0.6;
const FOUNDING_SEED: f32 = 0.75;
/// Share of a household's land that it keeps for kinds other than the best, at least,
/// what the memory of blight adds to that, and what the most clever add.
const HEDGE: f32 = 0.12;
const AFRAID: f32 = 0.4;
const CLEVER: f32 = 0.08;
/// How much more pulses are wanted where the soil is worn out.
const ROTATION: f32 = 1.5;
/// Chance that the most inventive try the wild kin of a crop they have no seed of, each
/// time they sow.
const TRIES: f32 = 0.03;
/// Share of the way to a giver's better seed.
const GIFT_SHARE: f32 = 0.5;
/// What is left of how much better than wild a seed is after a year in which it isn't sown.
const STALE: f32 = 0.9;
/// Share of what they remember of a blight that people keep from month to month.
const REMEMBERS: f32 = 0.985;
/// Monthly chance that blight breaks out where nothing else grows and all there is to
/// clear is cleared, in the wettest year, and that it spreads from a parcel to the next.
const BREAKS_OUT: f32 = 0.045;
const SPREADS: f32 = 0.35;
/// How dry a year can keep it: what is left of that chance.
const DRY: f32 = 0.25;
/// Share of the crop it takes, for one that grows alone, at least and at most.
const TAKES: [f32; 2] = [0.35, 0.95];
/// Share of what makes seed better than wild that is lost with a whole crop.
const SEED_LOST: f32 = 0.45;
/// Months blight stays in a field.
const LASTS: u32 = 8;
/// Share of everything a people has sown that must go for it to be remembered.
const DISASTER: f32 = 0.4;

/// Blight on one kind of crop on a parcel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blight {
    pub cell: u32,
    pub kind: Crop,
    pub month: u32,
    /// Share of the crop it took.
    pub took: f32,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Plots sown with each kind, and food harvested of it.
    pub sown: [u32; KINDS],
    pub reaped: [f64; KINDS],
    /// Parcels struck by blight, by kind, those it spread to from elsewhere, and food lost.
    pub struck: [u32; KINDS],
    pub spread: u32,
    pub lost: [f64; KINDS],
    /// Households hit, and what they lost of all they had sown, for those growing one
    /// kind and those growing more.
    pub hit: [u32; 2],
    pub share: [f64; 2],
    /// Seed of another kind given away, and wild plants tried out.
    pub gifts: u32,
    pub tried: u32,
    /// Peoples that lost much of all they had sown.
    pub disasters: u32,
}

/// The weather that would do to grain what this does to a crop, for `farm::crop_yield`,
/// which reckons with grain.
pub(crate) fn felt(kind: Crop, weather: f32) -> f32 {
    if kind == Crop::Grain { weather } else { 1.0 + kind.profile().weather / farm::CROP_WEATHER * (weather - 1.0) }
}

/// How a crop does on a parcel next to what `farm::crop_yield` says grain does.
pub(crate) fn suits(land: &Land, cell: usize, kind: Crop) -> f32 {
    if kind == Crop::Grain { 1.0 } else { land.fertility[cell].max(0.05).to_the(kind.profile().fertility - farm::CROP_FERTILITY) }
}

/// How good someone's seed of a kind is: 0 if they have none.
fn quality(s: &Sim, kind: Crop) -> f32 {
    match kind {
        Crop::Grain => farm::grain_seed(s),
        other => s.strains[other as usize - 1],
    }
}

fn set_quality(s: &mut Sim, kind: Crop, quality: f32) {
    match kind {
        Crop::Grain => s.seed = quality,
        other => s.strains[other as usize - 1] = quality,
    }
}

/// People that an average plot of the best crop someone could sow would feed.
pub(crate) fn best_seed(world: &World, s: &Sim) -> f32 {
    if !world.cfg.crop_diversity {
        return farm::grain_seed(s);
    }
    Crop::ALL.into_iter().map(|k| quality(s, k) * k.yields()).fold(0.0, f32::max)
}

/// How much faster someone's harvest spoils than grain would, for what is in it.
pub(crate) fn spoils(world: &World, s: &Sim) -> f32 {
    if !world.cfg.crop_diversity {
        return 1.0;
    }
    let [tubers, pulses] = s.larder;
    1.0 + tubers * (Crop::Tubers.profile().spoils - 1.0) + pulses * (Crop::Pulses.profile().spoils - 1.0)
}

/// Share of what someone's household eats of its harvest that is pulses.
pub(crate) fn pulses(world: &World, id: SimId) -> f32 {
    if world.cfg.crop_diversity { world.sim(id).larder[1] } else { 0.0 }
}

/// Someone brought in this much of each kind, from seed that turned out this good, on
/// top of `before` in their granary.
pub(crate) fn reaped(world: &mut World, id: SimId, before: f32, food: [f32; KINDS], seed: [f32; KINDS]) {
    for (sum, food) in world.stats.crop_kinds.reaped.iter_mut().zip(food) {
        *sum += food as f64;
    }
    if !world.cfg.crop_diversity {
        return;
    }
    let all: f32 = food.iter().sum();
    let s = world.sim_mut(id);
    // The best grain is kept apart from what else is in the granary.
    s.seed = s.seed.max(seed[0]);
    for k in [Crop::Tubers, Crop::Pulses] {
        let (i, food) = (k as usize - 1, food[k as usize]);
        s.larder[i] = (s.larder[i] * before + food) / (before + all).max(1e-6);
        if food > 0.0 {
            s.strains[i] = s.strains[i].max(seed[k as usize]);
        }
    }
}

/// Seed of every kind goes along with a household's grain, where it is better.
pub(crate) fn share_seed(world: &mut World, from: SimId, to: SimId) {
    if world.cfg.crop_diversity {
        let theirs = world.sim(from).strains;
        for (own, theirs) in world.sim_mut(to).strains.iter_mut().zip(theirs) {
            *own = own.max(theirs);
        }
    }
}

/// A people that arrives farming has grown other crops than grain too, or not.
pub(crate) fn founders(world: &mut World) {
    if !world.cfg.crop_diversity {
        return;
    }
    let strains: [f32; KINDS - 1] = std::array::from_fn(|_| if world.crops_rng.gen_bool(FOUNDING) { FOUNDING_SEED } else { 0.0 });
    for id in world.tribe.members.clone() {
        if world.sim(id).is_adult() {
            world.sim_mut(id).strains = strains;
        }
    }
}

/// How much of a household's land goes to each kind, by what each would bring it, how
/// much it has seen of blight, and how worn its soil is.
fn mix(world: &World, head: SimId, fertility: f32, soil: f32) -> [f32; KINDS] {
    let s = world.sim(head);
    let worth: [f32; KINDS] = Crop::ALL.map(|k| {
        let p = k.profile();
        let stored = 1.0 - 0.04 * (p.spoils - 1.0);
        quality(s, k) * p.yields * stored / p.labour * fertility.max(0.05).to_the(p.fertility - farm::CROP_FERTILITY)
    });
    let best = (0..KINDS).max_by(|&a, &b| worth[a].total_cmp(&worth[b]).then(b.cmp(&a))).expect("three");
    let (turned, to_pulses) = better_farming::rests(world, head, soil);
    let hedge = (HEDGE + turned + AFRAID * s.blighted + CLEVER * s.t(Trait::Intelligence).clamp(0.0, 100.0) / 100.0).min(0.6);
    let mut others: [f32; KINDS] = std::array::from_fn(|k| {
        if k == best || worth[k] <= 0.0 {
            return 0.0;
        }
        // Nobody gives up much to plants hardly worth growing yet.
        let next = worth[k] / worth[best];
        let rests = if Crop::ALL[k] == Crop::Pulses { (1.0 + ROTATION * (1.0 - soil)) * to_pulses } else { 1.0 };
        next * next * rests
    });
    let all: f32 = others.iter().sum();
    let set_aside = hedge * all.min(1.5);
    others.iter_mut().for_each(|x| *x *= set_aside / all.max(1e-6));
    others[best] = 1.0 - set_aside.min(1.0);
    others
}

/// What a household's fields are to be sown with: pulses where the soil is worn, tubers on
/// the poorest ground left, and grain elsewhere, or whatever it has most use for.
pub(crate) fn assign(world: &mut World, head: SimId, fields: Vec<Field>) -> Vec<Field> {
    if !world.cfg.crop_diversity || fields.is_empty() {
        return fields;
    }
    try_out(world, head);
    let plots: u32 = fields.iter().map(|f| f.plots).sum();
    let mean = |of: &dyn Fn(&Field) -> f32| fields.iter().map(|f| f.plots as f32 * of(f)).sum::<f32>() / plots.max(1) as f32;
    let (fertility, soil) = (mean(&|f| world.land.fertility[f.cell]), mean(&|f| f.soil.unwrap_or(1.0)));
    let mix = mix(world, head, fertility, soil);
    let mut wanted = [Crop::Tubers, Crop::Pulses].map(|k| {
        let exact = mix[k as usize] * plots as f32;
        exact as u32 + world.crops_rng.gen_bool((exact - exact.floor()).clamp(0.0, 1.0) as f64) as u32
    });
    wanted[1] = wanted[1].min(plots.saturating_sub(wanted[0]));
    let mut rest = fields;
    let mut sown: Vec<Field> = Vec::with_capacity(rest.len() + 2);
    for (kind, wanted) in [(Crop::Pulses, wanted[1]), (Crop::Tubers, wanted[0])] {
        let land = &world.land;
        rest.sort_by(|a, b| match kind {
            Crop::Pulses => a.soil.unwrap_or(1.0).total_cmp(&b.soil.unwrap_or(1.0)),
            _ => land.fertility[a.cell].total_cmp(&land.fertility[b.cell]),
        });
        let mut left = wanted;
        for f in &mut rest {
            let n = left.min(f.plots);
            if n > 0 {
                sown.push(Field { plots: n, kind, ..*f });
                f.plots -= n;
                left -= n;
            }
        }
        rest.retain(|f| f.plots > 0);
    }
    sown.extend(rest.into_iter().map(|f| Field { kind: Crop::Grain, ..f }));
    // Together again, what is alike.
    let mut whole: Vec<Field> = Vec::with_capacity(sown.len());
    for f in sown {
        match whole.iter_mut().find(|w| w.cell == f.cell && w.matches(&f)) {
            Some(w) => w.plots += f.plots,
            None => whole.push(f),
        }
    }
    whole.sort_by_key(|f| (f.cell, f.kind as usize));
    let s = world.sim_mut(head);
    for k in [Crop::Tubers, Crop::Pulses] {
        let seed = &mut s.strains[k as usize - 1];
        if *seed > WILD_SEED && whole.iter().chain(&s.fields).all(|f| f.kind != k) {
            *seed = WILD_SEED + STALE * (*seed - WILD_SEED);
        }
    }
    whole
}

/// Somebody inventive digs up the wild kin of a crop they have no seed of.
fn try_out(world: &mut World, head: SimId) {
    let chance = TRIES * world.sim(head).t(Trait::Inventiveness).clamp(0.0, 100.0) / 100.0;
    if world.crops_rng.gen_bool(chance as f64) {
        let k = crate::maths::pick(&mut world.crops_rng, KINDS - 1);
        if world.sim(head).strains[k] <= 0.0 {
            world.sim_mut(head).strains[k] = WILD_SEED;
            world.stats.crop_kinds.tried += 1;
        }
    }
}

/// The seed a field of a kind is sown with, given how good the grain sown was, and what
/// share of it all was `saved` and not gathered in the wild.
pub(crate) fn sow(world: &mut World, head: SimId, kind: Crop, plots: u32, grain: f32, saved: f32) -> f32 {
    world.stats.crop_kinds.sown[kind as usize] += plots;
    if kind == Crop::Grain {
        return grain;
    }
    let s = world.sim_mut(head);
    let seed = WILD_SEED + (quality(s, kind) - WILD_SEED).max(0.0) * saved;
    set_quality(s, kind, seed);
    seed * kind.yields()
}

/// Before sowing, a farmer may ask somebody they know for seed of a kind they have none
/// or poorer of, as they do for grain.
pub(crate) fn seek(world: &mut World, head: SimId, members: &[SimId]) {
    if !world.cfg.crop_diversity || !tech::knows(world.sim(head).knows, Tech::Cultivation) {
        return;
    }
    let source = match crate::maths::pick(&mut world.crops_rng, 3) {
        0 => social::kin_of(world, head).choose(&mut world.crops_rng).copied(),
        1 => world.sims[head as usize].gift_partners.choose(&mut world.crops_rng).map(|g| g.partner),
        _ => members.choose(&mut world.crops_rng).copied(),
    };
    let Some(giver) = source.filter(|&g| g != head && world.sim(g).alive) else { return };
    let better = |world: &World, k: Crop| quality(world.sim(giver), k) - quality(world.sim(head), k);
    let Some(kind) = [Crop::Tubers, Crop::Pulses].into_iter().filter(|&k| better(world, k) > 0.01).max_by(|&a, &b| better(world, a).total_cmp(&better(world, b))) else { return };
    let gives = social::generosity_chance(world.sim(giver), world.sim(head));
    if world.crops_rng.gen_bool(gives) {
        let (mine, theirs) = (quality(world.sim(head), kind), quality(world.sim(giver), kind));
        let got = if mine > 0.0 { mine + GIFT_SHARE * (theirs - mine) } else { theirs };
        set_quality(world.sim_mut(head), kind, got);
        world.stats.crop_kinds.gifts += 1;
    }
}

/// Plots of each kind that stand on a parcel, and on it and those around it.
struct Standing {
    on: Vec<[f32; KINDS]>,
    /// Plots on it of people who change crops from year to year.
    turned: Vec<f32>,
}

impl Standing {
    fn new(world: &World) -> Self {
        let mut on = vec![[0.0; KINDS]; world.land.len()];
        let mut turned = vec![0.0; world.land.len()];
        for t in &world.tribes {
            for s in t.members.iter().map(|&id| world.sim(id)).filter(|s| s.alive) {
                let turns = !s.fields.is_empty() && better_farming::turns(world, &[s.id]);
                for f in s.fields.iter().filter(|f| f.sown.is_some()) {
                    if turns {
                        turned[f.cell] += f.plots as f32 * f.density;
                    }
                    on[f.cell][f.kind as usize] += f.plots as f32 * f.density;
                }
            }
        }
        Standing { on, turned }
    }

    /// The share of what grows on and around a parcel that is of this kind, and how
    /// close together it stands there, 0 to 1.
    fn crowd(&self, land: &Land, cell: usize, kind: Crop) -> (f32, f32) {
        let (mut own, mut all) = (2.0 * self.on[cell][kind as usize], 2.0 * self.on[cell].iter().sum::<f32>());
        for n in land.neighbours(cell) {
            own += self.on[n][kind as usize];
            all += self.on[n].iter().sum::<f32>();
        }
        let room = (land.plots[cell] + land.room(cell)).max(1) as f32;
        (own / all.max(1e-6), (self.on[cell][kind as usize] / room).min(1.0))
    }
}

/// Monthly chance that blight breaks out on a kind of crop that is this share of what
/// grows around, and stands this close together, in a year this wet (0 to 1).
fn breaks_out(kind: Crop, share: f32, close: f32, wet: f32) -> f32 {
    BREAKS_OUT * kind.profile().blight * share * share * close.sqrt() * (DRY + (1.0 - DRY) * wet)
}

/// Share of the crop that blight takes, by how much else grows around and by `luck`.
fn takes(share: f32, luck: f32) -> f32 {
    (TAKES[0] + (TAKES[1] - TAKES[0]) * luck) * (0.25 + 0.75 * share)
}

/// A month of blight, everywhere.
pub(crate) fn month(world: &mut World) {
    if !world.cfg.blight {
        return;
    }
    let month = world.month;
    world.blights.retain(|b| month - b.month < LASTS);
    let standing = Standing::new(world);
    let mut new: Vec<Blight> = Vec::new();
    for cell in 0..standing.on.len() {
        for kind in Crop::ALL {
            if standing.on[cell][kind as usize] <= 0.0 || world.blights.iter().any(|b| b.cell as usize == cell && b.kind == kind) {
                continue;
            }
            let (share, close) = standing.crowd(&world.land, cell, kind);
            let wet = ((world.land.weather[cell] - 0.7) / 0.8).clamp(0.0, 1.0);
            let near = world.blights.iter().any(|b| b.kind == kind && month - b.month <= 1 && world.land.neighbours(cell).into_iter().any(|n| n == b.cell as usize));
            let by_itself = breaks_out(kind, share, close, wet);
            let caught = if near { SPREADS * share * (DRY + (1.0 - DRY) * wet) } else { 0.0 };
            let clean = better_farming::clean(standing.turned[cell] / standing.on[cell].iter().sum::<f32>());
            if !world.crops_rng.gen_bool(((by_itself + caught) * clean).clamp(0.0, 1.0) as f64) {
                continue;
            }
            let luck = world.crops_rng.gen_range(0.0..=1.0);
            world.stats.crop_kinds.struck[kind as usize] += 1;
            world.stats.crop_kinds.spread += near as u32;
            new.push(Blight { cell: cell as u32, kind, month, took: takes(share, luck) });
        }
    }
    strike(world, &new);
    world.blights.extend(new);
}

/// Blight takes its share of the fields it broke out in, and the seed of those who grew
/// nothing else.
pub(crate) fn strike(world: &mut World, blights: &[Blight]) {
    for t in 0..world.tribes.len() {
        for i in 0..world.tribes[t].members.len() {
            let id = world.tribes[t].members[i];
            let s = world.sim_mut(id);
            s.blighted *= REMEMBERS;
            if s.fields.is_empty() || blights.is_empty() || !s.alive {
                continue;
            }
            let of = |f: &Field| f.plots as f32 * farm::harvest_per_plot(f.seed) * f.density * f.richness();
            let (mut lost, mut had) = ([0.0f32; KINDS], [0.0f32; KINDS]);
            for f in s.fields.iter_mut().filter(|f| f.sown.is_some()) {
                had[f.kind as usize] += of(f);
                if let Some(b) = blights.iter().find(|b| b.cell as usize == f.cell && b.kind == f.kind) {
                    lost[f.kind as usize] += b.took * of(f);
                    f.density *= 1.0 - b.took;
                }
            }
            let (all, gone): (f32, f32) = (had.iter().sum(), lost.iter().sum());
            if gone <= 0.0 {
                continue;
            }
            for kind in Crop::ALL {
                let k = kind as usize;
                if lost[k] <= 0.0 {
                    continue;
                }
                // What they would have saved for seed went with it.
                let left = 1.0 - SEED_LOST * lost[k] / had[k];
                let better = (quality(s, kind) - WILD_SEED).max(0.0);
                set_quality(s, kind, WILD_SEED + better * left);
                for f in s.fields.iter_mut().filter(|f| f.kind == kind && f.sown.is_some()) {
                    let wild = WILD_SEED * kind.yields();
                    f.seed = f.seed.min(wild + (f.seed - wild).max(0.0) * left.max(0.5));
                }
            }
            s.blighted = s.blighted.max((2.0 * gone / all).min(1.0));
            let one = had.iter().filter(|&&x| x > 0.0).count() == 1;
            let tally = &mut world.stats.crop_kinds;
            tally.hit[!one as usize] += 1;
            tally.share[!one as usize] += (gone / all) as f64;
            for (sum, x) in tally.lost.iter_mut().zip(lost) {
                *sum += x as f64;
            }
        }
        if !blights.is_empty() {
            remembered(world, t, blights);
        }
    }
}

/// A people that lost most of what it had sown remembers the year.
fn remembered(world: &mut World, t: usize, blights: &[Blight]) {
    let (mut all, mut gone) = (0.0f32, [0.0f32; KINDS]);
    for s in world.tribes[t].members.iter().map(|&id| world.sim(id)).filter(|s| s.alive) {
        for f in s.fields.iter().filter(|f| f.sown.is_some()) {
            all += f.plots as f32;
            let took = blights.iter().find(|b| b.cell as usize == f.cell && b.kind == f.kind).map_or(0.0, |b| b.took);
            gone[f.kind as usize] += f.plots as f32 * took;
        }
    }
    let lost: f32 = gone.iter().sum();
    if all < 6.0 || lost < DISASTER * all {
        return;
    }
    let worst = Crop::ALL.into_iter().max_by(|&a, &b| gone[a as usize].total_cmp(&gone[b as usize])).expect("three");
    world.stats.crop_kinds.disasters += 1;
    let tribe = world.tribes[t].id;
    let text = format!("Blight took {:.0}% of what the {} had sown, most of it {}", 100.0 * lost / all, people(tribe), worst.name());
    world.chronicle(ChronicleKind::Sickness, 2, tribe, text);
}

/// Shares of all plots under each kind of crop, sown or bare.
pub fn shares(world: &World) -> [f32; KINDS] {
    let mut plots = [0.0f32; KINDS];
    for f in world.population().flat_map(|s| &s.fields) {
        plots[f.kind as usize] += f.plots as f32;
    }
    let all: f32 = plots.iter().sum();
    plots.map(|p| p / all.max(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// The only tribe, which is the active one. The first of them is a farmer of ten
    /// plots on two parcels, with good seed of everything.
    fn world(seed: u64) -> (World, Vec<SimId>) {
        let mut w = World::new(Config { crop_diversity: true, blight: true, soil: true, ..Config::bare() }, seed);
        let m = w.tribes[0].members.clone();
        w.land.fertility.fill(1.0);
        w.land.weather.fill(1.0);
        let cells = [w.tribes[0].cells[0], w.tribes[0].cells[1]];
        let s = w.sim_mut(m[0]);
        (s.seed, s.grain, s.strains) = (0.9, 30.0, [0.9; 2]);
        s.traits.set(Trait::Inventiveness, 0.0);
        s.traits.set(Trait::Intelligence, 50.0);
        s.knows = tech::with(&[Tech::Cultivation]);
        s.fields = cells.map(|c| field(c, 5, Crop::Grain)).to_vec();
        (w, m)
    }

    fn assign_all(world: &mut World, head: SimId) {
        let fields = std::mem::take(&mut world.sim_mut(head).fields);
        world.sim_mut(head).fields = assign(world, head, fields);
    }

    fn field(cell: usize, plots: u32, kind: Crop) -> Field {
        Field { cell, plots, sown: Some(3), growth: 0.4, seed: 0.9 * kind.yields(), density: 1.0, manure: 0.0, soil: Some(0.8), titled: false, fallow: 0, sow_again: None, kind }
    }

    fn food(w: &World, id: SimId) -> f32 {
        w.sim(id).fields.iter().map(|f| f.plots as f32 * farm::harvest_per_plot(f.seed) * f.density).sum()
    }

    #[test]
    fn blight_comes_oftener_and_takes_more_the_more_of_one_kind_there_is() {
        for kind in Crop::ALL {
            let mut last = (0.0, 0.0);
            for share in [0.2, 0.4, 0.6, 0.8, 1.0] {
                let now = (breaks_out(kind, share, 0.5, 0.5), takes(share, 0.5));
                assert!(now.0 > last.0 && now.1 > last.1);
                last = now;
            }
            assert!(breaks_out(kind, 1.0, 0.9, 0.5) > breaks_out(kind, 1.0, 0.1, 0.5), "field next to field");
            assert!(breaks_out(kind, 1.0, 0.5, 1.0) > breaks_out(kind, 1.0, 0.5, 0.0), "in a wet year");
        }
        // And so it turns out: the same land under one kind, or two or three.
        let struck = |kinds: usize| {
            let mut n = (0, 0.0);
            for seed in 0..40 {
                let (mut w, m) = world(seed);
                let cell = w.tribes[0].cells[0];
                w.sim_mut(m[0]).fields = Crop::ALL[..kinds].iter().map(|&k| field(cell, 12 / kinds as u32, k)).collect();
                w.land.plots[cell] = 12;
                let had = food(&w, m[0]);
                for _ in 0..24 {
                    w.month += 1;
                    month(&mut w);
                    for f in &mut w.sim_mut(m[0]).fields {
                        (f.density, f.seed) = (1.0, 0.9 * f.kind.yields());
                    }
                }
                let t = &w.stats.crop_kinds;
                n = (n.0 + t.struck.iter().sum::<u32>(), n.1 + t.lost.iter().sum::<f64>() / had as f64);
            }
            n
        };
        let (one, two, three) = (struck(1), struck(2), struck(3));
        assert!(one.0 > two.0 && two.0 > three.0, "{one:?} {two:?} {three:?}");
        assert!(one.1 > 2.0 * two.1 && two.1 > three.1);
    }

    #[test]
    fn a_mixed_farm_loses_less_to_a_blight_than_one_of_as_much_worth_in_one_crop() {
        let blighted = |fields: &dyn Fn(usize) -> Vec<Field>| {
            let (mut w, m) = world(3);
            let cell = w.tribes[0].cells[0];
            w.sim_mut(m[0]).fields = fields(cell);
            let had = food(&w, m[0]);
            strike(&mut w, &[Blight { cell: cell as u32, kind: Crop::Grain, month: 0, took: 0.8 }]);
            (had, food(&w, m[0]), w.sim(m[0]).seed, w.sim(m[0]).blighted, w.stats.crop_kinds.hit)
        };
        // Seed is made as much better as the others give less, for the same yield.
        let even = |f: Field| Field { seed: 0.9, ..f };
        let one = blighted(&|c| vec![field(c, 9, Crop::Grain)]);
        let mixed = blighted(&|c| Crop::ALL.map(|k| even(field(c, 3, k))).to_vec());
        assert!((one.0 - mixed.0).abs() < 1e-3, "worth the same in any other year");
        assert!(one.1 < 0.25 * one.0 && mixed.1 > 0.7 * mixed.0, "{one:?} {mixed:?}");
        assert!(one.3 > mixed.3 && mixed.3 > 0.0, "and it is remembered the better");
        assert_eq!((one.4, mixed.4), ([1, 0], [0, 1]));
        // The seed that generations bred goes with it, except for what other fields saved.
        assert!(one.2 < 0.72 && one.2 > WILD_SEED);
        let spared = blighted(&|c| vec![field(c, 3, Crop::Grain), field((c + 1) % 16, 6, Crop::Grain)]);
        assert!(spared.2 > one.2 + 0.1);
    }

    #[test]
    fn households_grow_what_suits_their_land_and_hedge_after_a_blight() {
        let (mut w, m) = world(1);
        let cells = [w.tribes[0].cells[0], w.tribes[0].cells[1]];
        let of = |w: &World, id: SimId| {
            let mut plots = [0; KINDS];
            w.sim(id).fields.iter().for_each(|f| plots[f.kind as usize] += f.plots);
            plots
        };
        let mut calm = [0; KINDS];
        let mut afraid = [0; KINDS];
        for _ in 0..200 {
            for (fear, sum) in [(0.0, &mut calm), (1.0, &mut afraid)] {
                w.sim_mut(m[0]).blighted = fear;
                w.sim_mut(m[0]).strains = [0.9; 2];
                assign_all(&mut w, m[0]);
                let plots = of(&w, m[0]);
                assert_eq!(plots.iter().sum::<u32>(), 10, "all of it, and no more");
                sum.iter_mut().zip(plots).for_each(|(s, p)| *s += p);
            }
        }
        assert!(calm[0] > 1_500 && calm[1] > 50 && calm[2] > 50, "{calm:?}");
        assert!(afraid[0] < calm[0] - 400, "{afraid:?}");
        // On poor soil tubers do best; without seed of a kind there is none of it.
        w.land.fertility.fill(0.4);
        w.sim_mut(m[0]).blighted = 0.0;
        assign_all(&mut w, m[0]);
        assert!(of(&w, m[0])[1] >= 5, "{:?}", of(&w, m[0]));
        w.sim_mut(m[0]).strains = [0.0; 2];
        assign_all(&mut w, m[0]);
        assert_eq!(of(&w, m[0]), [10, 0, 0]);
        // Pulses go where the soil is worn, and tubers on the poorer ground.
        w.land.fertility.fill(1.0);
        w.sim_mut(m[0]).strains = [0.9; 2];
        w.sim_mut(m[0]).blighted = 1.0;
        w.sim_mut(m[0]).fields = vec![Field { soil: Some(0.9), ..field(cells[0], 5, Crop::Grain) }, Field { soil: Some(0.2), ..field(cells[1], 5, Crop::Grain) }];
        assign_all(&mut w, m[0]);
        assert!(w.sim(m[0]).fields.iter().filter(|f| f.kind == Crop::Pulses).all(|f| f.cell == cells[1]));
    }

    #[test]
    fn each_kind_minds_the_weather_and_the_soil_in_its_own_way() {
        let (w, _) = world(1);
        assert_eq!((felt(Crop::Grain, 0.6), suits(&w.land, 0, Crop::Grain)), (0.6, 1.0));
        let does = |k: Crop, weather: f32| farm::crop_yield(&w.land, 0, felt(k, weather)) * suits(&w.land, 0, k);
        assert!(does(Crop::Tubers, 0.5) > does(Crop::Pulses, 0.5) && does(Crop::Pulses, 0.5) > does(Crop::Grain, 0.5));
        assert!((does(Crop::Tubers, 1.0) - does(Crop::Grain, 1.0)).abs() < 1e-3);
        let (mut other, _) = world(1);
        other.land.fertility.fill(0.5);
        let poor = &other.land;
        assert!(suits(poor, 0, Crop::Tubers) > suits(poor, 0, Crop::Pulses) && suits(poor, 0, Crop::Pulses) > 1.0);
        assert!(Crop::Pulses.wears() < 0.5 && Crop::Pulses.grows() < Crop::Grain.grows() && Crop::Tubers.labour() > 1.0);
    }

    #[test]
    fn a_harvest_of_tubers_rots_and_seed_goes_from_hand_to_hand() {
        let (mut w, m) = world(1);
        assert_eq!(spoils(&w, w.sim(m[0])), 1.0);
        reaped(&mut w, m[0], 30.0, [0.0, 30.0, 0.0], [0.0, 0.95, 0.0]);
        let s = w.sim(m[0]);
        assert_eq!((s.larder, s.strains), ([0.5, 0.0], [0.95, 0.9]));
        assert!((spoils(&w, s) - 2.0).abs() < 1e-6);
        // Those who know them come to have it too.
        w.activate(0);
        for &id in &m[1..] {
            w.sim_mut(id).knows = tech::with(&[Tech::Cultivation]);
        }
        for _ in 0..20 {
            for &id in &m {
                seek(&mut w, id, &m);
            }
        }
        assert!(w.stats.crop_kinds.gifts > 5 && m.iter().filter(|&&id| w.sim(id).strains[0] > 0.8).count() > 5);
    }

    #[test]
    fn worlds_have_a_mix_of_crops_and_one_without_only_grain() {
        let run = |crop_diversity: bool, blight: bool| {
            let mut w = World::new(Config { years: 80, farming_tribes: 4, crop_diversity, blight, ..Config::default().plain() }, 6);
            w.run();
            w
        };
        let w = run(true, true);
        let [grain, tubers, pulses] = w.stats.crop_kinds.sown;
        assert!(grain > tubers && tubers > 50 && pulses > 50, "{:?}", w.stats.crop_kinds);
        assert!(w.stats.crop_kinds.struck.iter().sum::<u32>() > 5);
        let w = run(false, true);
        assert!(w.stats.crop_kinds.sown[1..] == [0, 0] && w.stats.crop_kinds.struck[0] > 5 && w.stats.crop_kinds.struck[1..] == [0, 0]);
        let w = run(false, false);
        assert_eq!((w.stats.crop_kinds.struck, w.sims.iter().filter(|s| s.blighted > 0.0 || s.strains != [0.0; 2]).count()), ([0; 3], 0));
    }
}
