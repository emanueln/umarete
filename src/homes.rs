//! Houses: huts of wattle and daub, houses of timber or mudbrick, and houses of stone.
//!
//! People who have settled down build. A household puts up what it knows how to and can
//! afford, in its free time or by paying neighbours who are good at it, and lives in it
//! together: a couple, their children, whoever serves them, and grown sons and daughters who haven't
//! married. A roof and a fire keep out the cold, so those under one need less food for it,
//! and the smallest and the oldest among them outlive more sicknesses.
//!
//! A house stays where it was built. Whoever has one thinks twice about moving, and leaves
//! it to their heirs. Those with more houses than they can live in sell or let them, and
//! where nobody writes down what is whose, others move in.
//!
//! Houses want mending, and an empty one soon falls down. They also burn: from a hearth
//! in a dry month, from one roof to the next where they stand close, and when raiders
//! come.
//!
//! Everything here draws from `World::homes_rng`.

use crate::civic;
use crate::camp::{self, NO_CAMP};
use crate::disasters;
use crate::food;
use crate::guilds;
use crate::market;
use crate::marriage;
use crate::nobility;
use crate::publicworks;
use crate::rest::{TRAIN_FOOD, TRAIN_RESERVE};
use crate::sim::{DeathCause, Sim, SimId, ages};
use crate::skills;
use crate::tech::{self, Tech};
use crate::tools;
use crate::urban;
use crate::worth::{self, Local};
use crate::world::{ChronicleKind, Tribe, World, people, person};
use crate::writing;
use rand::Rng;
use std::collections::BTreeMap;

/// What a house is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Make {
    /// Wattle and daub under thatch, which anyone can put up.
    #[default]
    Hut,
    /// A frame of timber, or mudbrick where there is clay.
    Timber,
    Stone,
}

pub const MAKES: usize = 3;

impl Make {
    pub const ALL: [Make; MAKES] = [Make::Hut, Make::Timber, Make::Stone];

    pub fn name(self) -> &'static str {
        ["hut", "timber or mudbrick house", "stone house"][self as usize]
    }
}

/// Months of work that a house for six takes, by what it is made of.
const WORK: [f32; MAKES] = [1.0, 4.0, 12.0];
const USUAL: f32 = 6.0;
/// How well one keeps out the weather, and what it loses a month with someone in it.
/// An empty one falls down so much sooner.
const SHELTER: [f32; MAKES] = [0.4, 0.75, 1.0];
const WEAR: [f32; MAKES] = [0.014, 0.004, 0.0015];
const EMPTY: f32 = 3.0;
/// How readily one burns.
const BURNS: [f32; MAKES] = [1.0, 0.7, 0.1];
/// Condition below which a house is mended, and below which it has fallen down.
const MEND: f32 = 0.85;
const RUIN: f32 = 0.2;
/// Room in the smallest house and in the largest, and from how much it is a great one.
const SMALLEST: f32 = 4.0;
const LARGEST: f32 = 24.0;
pub const GREAT: f32 = 12.0;
/// How much more room chiefs, nobles and the rich build for themselves.
const GRAND: f32 = 2.5;
/// Months of food for a household, put by or in coin, from which it builds better than it
/// must, pays others to build for it, and counts as rich.
const WELL_OFF: f32 = 4.0;
const HIRES: f32 = 2.0;
const RICH: f32 = 14.0;
/// With rich going by the neighbours, only the best-off one in so many is.
const TOP: usize = 10;

fn rich_cutoff(n: usize) -> usize {
    n - n.div_ceil(TOP)
}
/// Monthly chance that a household without a roof sets about building one, and one that
/// could do better.
const STARTS: f64 = 0.35;
const BETTERS: f64 = 0.02;
/// Share of their free time people give to their own house, and to somebody else's for a
/// wage; and the food a month of that work earns.
const OWN_SHARE: f32 = 0.4;
const HIRED_SHARE: f32 = 0.5;
const WAGE: f32 = 0.7;
/// How much faster someone who knows the work gets on with it.
const BUILDER: f32 = 1.3;

/// Degrees that a roof and a fire make up for in the cold.
const WARMTH: f32 = 6.0;
/// Share of the danger of a sickness that the best house takes off small children and
/// the old, and off everyone else; and of the danger of old age.
const SPARES: [f32; 2] = [0.3, 0.1];
const EASES_AGE: f32 = 0.15;

/// What a month's work on a house is worth in food to whoever would leave it or buy it.
const WORTH: f32 = 0.8;
/// Share of what a house is worth that its tenants pay a month.
const RENT: f32 = 0.02;
/// Monthly chance that people without a house move into one nobody lives in, and that
/// they do where there are records of whose it is.
const MOVE_IN: f64 = 0.15;
const RECORDED: f32 = 0.3;
/// Most houses that one person holds on to.
const MOST: usize = 5;
/// What living in a great house does for its owner's name each month.
const RENOWN: f32 = 0.02;

/// Monthly chance that a hearth sets a house alight, in the driest year four times that.
const FIRES: f64 = 0.00015;
const DRY: f32 = 3.0;
/// Chance that the next one catches where they stand very close, and how many houses
/// make a place half that close.
const CATCHES: f32 = 0.55;
const CLOSE: f32 = 10.0;
/// Share of that which wells and drains take away.
const WELLS: f32 = 0.4;
/// Share of their stores people lose with their house, and the chance to die in it.
const LOST: f32 = 0.4;
const DIES: f64 = 0.012;
/// Chance that raiders set fire to the houses they plunder, and the share that burns.
/// A wall keeps them from it as far as it stands.
const TORCH: f64 = 0.3;
const TORCHED: f32 = 0.45;
const WALLED: f32 = 0.5;
/// How hard what a disaster does to the stores hits the house around them.
const STRUCK: f32 = 1.5;
/// Houses gone in one fire from which it is told of, and from which it is a great one.
const TOLD: usize = 3;
const GREAT_FIRE: usize = 8;

/// A house, standing or going up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Home {
    pub cell: u32,
    pub make: Make,
    /// People there is room for.
    pub size: f32,
    /// Share of it that is built, and how sound it is.
    pub done: f32,
    pub state: f32,
    /// Whether its owner pays others to work on it this month.
    pub hires: bool,
}

impl Home {
    fn work(&self) -> f32 {
        WORK[self.make as usize] * self.size / USUAL
    }

    pub fn stands(&self) -> bool {
        self.done >= 1.0
    }

    /// How well it shelters this many people.
    fn shelter(&self, people: usize) -> f32 {
        SHELTER[self.make as usize] * self.state * (self.size / people.max(1) as f32).min(1.0)
    }

    /// What it is worth, in months of food.
    fn worth(&self) -> f32 {
        WORTH * self.work() * self.done * self.state
    }
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub built: [u32; MAKES],
    pub great: u32,
    /// Months of work put into them, how much of it for a wage, and the wages.
    pub work: f64,
    pub hired: f64,
    pub wages: f64,
    /// Fell down for want of mending.
    pub ruined: u32,
    /// Begun and never finished, left when their builders moved on.
    pub unfinished: u32,
    /// Fires that started at a hearth and those that raiders lit, the houses lost in
    /// each, the most in one, and the dead.
    pub fires: [u32; 2],
    pub burned: [u32; 2],
    pub worst: u32,
    pub dead: u32,
    pub inherited: u32,
    pub sold: u32,
    pub paid: f64,
    /// Months that households lived in a house they rented, and the rent.
    pub let_out: u32,
    pub rent: f64,
    /// Taken over by people who didn't own them.
    pub taken: u32,
}

/// Whether anybody builds houses: where people settle down.
pub(crate) fn on(world: &World) -> bool {
    world.cfg.homes && urban::on(world)
}

/// Degrees that the roof over someone's head makes up for in the cold.
pub(crate) fn warmth(s: &Sim) -> f32 {
    WARMTH * s.roof
}

/// How likely a sickness is to kill someone, for the roof over their head, next to one
/// who has none.
pub(crate) fn spares(s: &Sim) -> f32 {
    let tender = s.age < ages::BIRTH + 60 || s.age >= ages::SENESCENCE;
    1.0 - SPARES[!tender as usize] * s.roof
}

/// The same for old age.
pub(crate) fn eases_age(s: &Sim) -> f64 {
    1.0 - (EASES_AGE * s.roof) as f64
}

/// What the houses these people have on a parcel are worth to them, in months of food.
pub(crate) fn worth(world: &World, members: &[SimId], cell: usize) -> f32 {
    if !on(world) {
        return 0.0;
    }
    members.iter().flat_map(|&id| &world.sim(id).homes).filter(|h| h.cell as usize == cell).map(Home::worth).sum()
}

/// Whose house someone of the active tribe lives in: their holder's, their husband's,
/// their parents' until they marry, or their own.
pub(crate) fn head_of(world: &World, id: SimId) -> SimId {
    let mut at = id;
    // Nobody is further from the head of their house than this.
    for _ in 0..4 {
        let s = world.sim(at);
        let near = |p: SimId| p != at && world.sim(p).alive && world.sim(p).tribe == s.tribe && world.sim(p).camp == s.camp;
        let up = if let Some(b) = s.bond {
            near(b.holder).then_some(b.holder)
        } else if s.is_adult() && marriage::mates(s).any(near) {
            // A wife lives with her husband, whoever built the house.
            s.partner.filter(|&p| s.is_female() && near(p))
        } else if s.is_adult() && !s.homes.is_empty() {
            None
        } else {
            [s.father, s.mother].into_iter().flatten().find(|&p| near(p) && world.sim(p).bond.is_none())
        };
        match up {
            Some(up) => at = up,
            None => break,
        }
    }
    at
}

/// The best house someone has where they live.
fn lives_in(s: &Sim) -> Option<usize> {
    let here = s.homes.iter().enumerate().filter(|(_, h)| h.stands() && h.cell as usize == s.camp);
    here.max_by(|a, b| (SHELTER[a.1.make as usize] * a.1.state).total_cmp(&(SHELTER[b.1.make as usize] * b.1.state)).then(b.0.cmp(&a.0))).map(|x| x.0)
}

/// What someone could spend, in months of food.
fn means(world: &World, id: SimId) -> f32 {
    let s = world.sim(id);
    s.store.max(0.0) + s.grain + guilds::purse(world, id)
}

/// Someone pays another in coin as far as they take it, and the rest in food, or with free prices in whichever
/// is worth more to who is paid. Nothing comes of it if what there is won't do.
pub(crate) fn pay(world: &mut World, from: SimId, to: SimId, sum: f32) -> bool {
    let rest = if worth::on(world) {
        let table = worth::table(world, to);
        let s = world.sim(from);
        let Some((food, coin)) = worth::terms(world, &table, to, from, sum, s.store.max(0.0) + s.grain) else {
            worth::turned_down(world);
            return false;
        };
        guilds::settle(world, from, to, coin);
        worth::paid(world, &table, food, coin);
        food
    } else {
        sum - guilds::settle(world, from, to, sum)
    };
    let s = world.sim_mut(from);
    let store = rest.min(s.store.max(0.0));
    s.store -= store;
    let grain = (rest - store).min(s.grain);
    s.grain -= grain;
    crate::household::put(world, to, store + grain);
    true
}

/// A month of living in houses, letting them and planning new ones, in the active tribe.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let mut members: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_born()).collect();
    members.sort_unstable();
    let mut hearths: BTreeMap<SimId, Vec<SimId>> = BTreeMap::new();
    for &id in &members {
        hearths.entry(head_of(world, id)).or_default().push(id);
    }
    for (&head, house) in &hearths {
        for &id in house {
            let s = world.sim_mut(id);
            (s.hearth, s.roof) = (Some(head), 0.0);
        }
    }
    weather(world, &members);
    world.tribe.sites.clear();
    if world.tribe.outcast.is_some() {
        return;
    }
    let homeless = shelter(world, &hearths);
    let homeless = find_a_roof(world, &hearths, &members, homeless);
    plan(world, &hearths, &homeless);
    for &id in &members {
        for h in &world.sims[id as usize].homes {
            if h.done < 1.0 || h.state < MEND && h.cell as usize == world.sims[id as usize].camp {
                world.tribe.sites.push((h.cell, id));
            }
        }
    }
}

/// Houses wear, and fall down if nobody mends them. Someone has to live in one for that.
fn weather(world: &mut World, members: &[SimId]) {
    let (kept, brick) = (tech::mason_decay(world, &world.tribe.members), civic::brick(world));
    let month = world.month;
    for &id in members {
        let s = world.sim_mut(id);
        if s.homes.is_empty() {
            continue;
        }
        let (camp, bound) = (s.camp, s.is_bound(month));
        let (mut ruined, mut left) = (0, 0);
        s.homes.retain_mut(|h| {
            let lived_in = h.cell as usize == camp && !bound;
            h.state -= WEAR[h.make as usize] * if lived_in { 1.0 } else { EMPTY } * if h.make == Make::Stone { kept } else { 1.0 } * if h.make == Make::Hut { 1.0 } else { brick };
            h.hires = false;
            let keeps = h.state >= RUIN && (h.stands() || lived_in);
            // One never finished didn't fall down: it was left.
            if !keeps && h.stands() {
                ruined += 1;
            } else if !keeps {
                left += 1;
            }
            keeps
        });
        world.stats.homes.ruined += ruined;
        world.stats.homes.unfinished += left;
    }
}

/// Those with a house of their own live in it. Returns the households without one.
fn shelter(world: &mut World, hearths: &BTreeMap<SimId, Vec<SimId>>) -> Vec<SimId> {
    let mut homeless = Vec::new();
    for (&head, house) in hearths {
        // It may be the wife's.
        let owner = house.iter().copied().find(|&id| id == head).into_iter().chain(house.iter().copied()).find(|&id| lives_in(world.sim(id)).is_some());
        let Some(owner) = owner else {
            homeless.push(head);
            continue;
        };
        let s = world.sim(owner);
        let h = s.homes[lives_in(s).expect("just found")];
        house_them(world, house, &h);
        if h.size >= GREAT && h.make > Make::Hut {
            world.sim_mut(owner).prestige += RENOWN;
        }
    }
    homeless
}

pub(crate) fn house_them(world: &mut World, house: &[SimId], h: &Home) {
    let roof = h.shelter(house.len());
    for &id in house {
        world.sim_mut(id).roof = roof;
    }
}

/// Those without a house buy one, rent one, or move into one that stands empty. Returns
/// who is still without.
fn find_a_roof(world: &mut World, hearths: &BTreeMap<SimId, Vec<SimId>>, members: &[SimId], homeless: Vec<SimId>) -> Vec<SimId> {
    if homeless.is_empty() && !worth::on(world) {
        return homeless;
    }
    // Houses nobody of the household that owns them lives in, best first.
    let mut spare: Vec<(SimId, Home)> = Vec::new();
    for &id in members {
        let s = world.sim(id);
        // A wife may have brought one that her husband's household lives in, or doesn't need.
        let main = lives_in(s).filter(|_| s.roof > 0.0);
        spare.extend(s.homes.iter().enumerate().filter(|(i, h)| h.stands() && Some(*i) != main).map(|(_, h)| (id, *h)));
    }
    spare.sort_by(|a, b| b.1.worth().total_cmp(&a.1.worth()).then(a.0.cmp(&b.0)));
    // Empty houses bring rents down, and those who look for one bring them up.
    for (_, h) in &spare {
        worth::seen(world, h.cell as usize, Local::House, 1.0, 0.0);
    }
    let mut left = Vec::new();
    for head in homeless {
        if crate::living::is(world, head) { left.push(head); continue; }
        let (camp, size) = (world.sim(head).camp, hearths[&head].len());
        let fits = |x: &(SimId, Home)| x.1.cell as usize == camp && x.1.size >= 0.6 * size as f32 && x.0 != head;
        let Some(k) = spare.iter().position(fits).filter(|_| world.sim(head).is_adult() && camp != NO_CAMP) else {
            // They look for one all the same, if it is worth what it goes for to them and they could pay for a month in it.
            if worth::on(world) && world.sim(head).is_adult() && camp != NO_CAMP {
                let (rate, has) = (worth::asked(world, camp, Local::House), means(world, head));
                let usual = Home { cell: camp as u32, make: Make::Hut, size: size as f32, done: 1.0, state: 1.0, hires: false }.worth();
                if rate <= market::gives(world, head, has) && has >= RENT * usual * publicworks::address(world, camp) * rate {
                    worth::seen(world, camp, Local::House, 0.0, 1.0);
                }
            }
            left.push(head);
            continue;
        };
        let (owner, h) = spare[k];
        let away = world.sim(owner).camp != camp;
        let rate = worth::asked(world, camp, Local::House);
        let asks = h.worth() * publicworks::address(world, camp) * rate;
        if worth::on(world) && rate > market::gives(world, head, means(world, head)) {
            left.push(head);
            continue;
        }
        let recorded = writing::strength(world) >= RECORDED;
        if !recorded && world.homes_rng.gen_bool(if away { MOVE_IN } else { MOVE_IN / 4.0 }) {
            hand_over(world, owner, head, &h);
            world.stats.homes.taken += 1;
        } else if means(world, head) >= asks + HIRES * food::need(world, head) {
            if !pay(world, head, owner, asks) {
                left.push(head);
                continue;
            }
            hand_over(world, owner, head, &h);
            worth::seen(world, camp, Local::House, 0.0, 1.0);
            world.stats.homes.sold += 1;
            world.stats.homes.paid += asks as f64;
        } else {
            let rent = RENT * asks;
            if means(world, head) < rent {
                left.push(head);
                continue;
            }
            if !pay(world, head, owner, rent) {
                left.push(head);
                continue;
            }
            worth::seen(world, camp, Local::House, 0.0, 1.0);
            world.stats.homes.let_out += 1;
            world.stats.homes.rent += rent as f64;
        }
        spare.remove(k);
        house_them(world, &hearths[&head], &h);
    }
    left
}

/// A house changes hands.
fn hand_over(world: &mut World, from: SimId, to: SimId, h: &Home) {
    let homes = &mut world.sim_mut(from).homes;
    if let Some(i) = homes.iter().position(|x| x == h) {
        let h = homes.remove(i);
        world.sim_mut(to).homes.push(h);
    }
}

/// The best house a household knows how to have built where it lives: by one of its own,
/// or by anyone it could pay.
fn best_known(world: &World, house: &[SimId], hires: bool) -> Make {
    let ours = || house.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult()).fold(0, |all, s| all | s.knows);
    let near = if hires { world.lore() } else { ours() };
    let known = |t: Tech| tech::knows(near, t);
    if tech::tribe_masters(world, Tech::Masonry) && (hires || known(Tech::Masonry)) {
        Make::Stone
    } else if known(Tech::Fortification) || known(Tech::Pottery) {
        // Whoever can raise a palisade can put up a frame, and who bakes clay makes bricks.
        Make::Timber
    } else {
        Make::Hut
    }
}

/// Households that have settled down set about building.
fn plan(world: &mut World, hearths: &BTreeMap<SimId, Vec<SimId>>, homeless: &[SimId]) {
    let mut settled: BTreeMap<usize, bool> = BTreeMap::new();
    for (cell, there) in camp::camps(world) {
        settled.insert(cell, urban::tier(world, cell) > urban::Tier::Camp || urban::settled(world, cell, &there));
    }
    let builds = |world: &World, head: SimId| {
        let s = world.sim(head);
        s.is_adult() && !s.is_bound(world.month) && s.starvation <= 0.0 && settled.get(&s.camp).copied().unwrap_or(false)
    };
    let per_head = |world: &World, head: SimId, house: &[SimId]| {
        let need: f32 = house.iter().map(|&id| food::need(world, id)).sum();
        means(world, head) / need.max(0.1)
    };
    // Rich is next to the neighbours: where every farmer has a granary full, a full one is nothing grand.
    let rich = if world.cfg.rich_by_neighbours {
        let mut all: Vec<f32> = hearths.iter().filter(|&(&h, _)| builds(world, h)).map(|(&h, house)| per_head(world, h, house)).collect();
        all.sort_by(f32::total_cmp);
        all.get(rich_cutoff(all.len())).copied().unwrap_or(RICH).max(RICH)
    } else {
        RICH
    };
    for (&head, house) in hearths {
        if !builds(world, head) || crate::living::is(world, head) {
            continue;
        }
        let s = world.sim(head);
        let means = per_head(world, head, house);
        let grand = means >= WELL_OFF && (world.tribe.chief == Some(head) || nobility::noble(world, head) || means >= rich);
        let camp = s.camp as u32;
        // Those with a house under way go on with it.
        if let Some(h) = world.sim_mut(head).homes.iter_mut().find(|h| h.cell == camp && (h.done < 1.0 || h.state < MEND)) {
            h.hires = means >= HIRES;
            continue;
        }
        let none = homeless.binary_search(&head).is_ok();
        let best = best_known(world, house, means >= WELL_OFF);
        // What there is no time or food for is left for later.
        let make = if means >= WELL_OFF { best } else { best.min(if none { Make::Hut } else { Make::Timber }) };
        let size = (house.len() as f32 + 1.0).max(SMALLEST) * if grand { GRAND } else { 1.0 };
        let size = size.min(LARGEST);
        let now = lives_in(world.sim(head)).map(|i| world.sim(head).homes[i]);
        let better = now.is_none_or(|h| make > h.make || make == h.make && size >= 1.6 * h.size);
        let owned = world.sim(head).homes.len();
        if !better || owned >= MOST || !world.homes_rng.gen_bool(if none { STARTS } else if means >= WELL_OFF { BETTERS } else { BETTERS / 4.0 }) {
            continue;
        }
        world.sim_mut(head).homes.push(Home { cell: camp, make, size, done: 0.0, state: 1.0, hires: means >= HIRES });
    }
}

/// Someone gives part of their free time to the house they live in, or are going to, or
/// for a wage to somebody else's. Returns the time spent.
pub(crate) fn build(world: &mut World, id: SimId, free: f32) -> f32 {
    if crate::living::is(world, id) || free <= 0.0 || !on(world) || world.tribe.sites.is_empty() {
        return 0.0;
    }
    let s = world.sim(id);
    if s.role.is_some() || s.starvation > TRAIN_RESERVE || s.camp == NO_CAMP {
        return 0.0;
    }
    let (camp, hearth, bound) = (s.camp as u32, s.hearth, s.is_bound(world.month));
    let own = |owner: SimId| owner == id || world.sim(owner).hearth.is_some() && world.sim(owner).hearth == hearth;
    let ours = world.tribe.sites.iter().find(|x| x.0 == camp && own(x.1)).map(|x| x.1);
    let hired = || {
        let wants = |owner: SimId| world.sim(owner).homes.iter().any(|h| h.hires && h.cell == camp && (h.done < 1.0 || h.state < MEND));
        world.tribe.sites.iter().find(|x| x.0 == camp && !own(x.1) && world.sim(x.1).alive && wants(x.1)).map(|x| x.1)
    };
    let for_wage = ours.is_none();
    let Some(owner) = ours.or_else(|| if bound { None } else { hired() }) else { return 0.0 };
    let Some(i) = world.sim(owner).homes.iter().position(|h| h.cell == camp && (h.done < 1.0 || h.state < MEND)) else { return 0.0 };
    work_on(world, id, owner, i, for_wage, free)
}

/// A household may put up its own first roof, or finish or mend one already there.
pub(crate) fn site(world: &World, id: SimId) -> Option<(SimId, Home)> {
    let s = world.sim(id);
    if !on(world) || s.camp == NO_CAMP || s.role.is_some() || s.starvation >= TRAIN_RESERVE { return None; }
    let head = head_of(world, id);
    let owner = world.sim(head);
    let cell = s.camp as u32;
    if let Some(&h) = owner.homes.iter().find(|h| h.cell == cell && (!h.stands() || h.state < MEND)) {
        return Some((head, h));
    }
    if owner.homes.len() >= MOST { return None; }
    let there = camp::camps(world).into_iter().find(|x| x.0 == s.camp)?.1;
    if urban::tier(world, s.camp) == urban::Tier::Camp && !urban::settled(world, s.camp, &there) { return None; }
    let house: Vec<_> = there.into_iter().filter(|&x| head_of(world, x) == head).collect();
    let size = (house.len() as f32 + 1.0).clamp(SMALLEST, LARGEST);
    let make = best_known(world, &house, false);
    if let Some(i) = lives_in(owner) {
        let h = owner.homes[i];
        if make < h.make || make == h.make && size < 1.6 * h.size { return None; }
    }
    Some((head, Home { cell, make, size, done: 0.0, state: 1.0, hires: false }))
}

pub(crate) fn raise(world: &mut World, id: SimId, time: f32) -> f32 {
    let (head, h) = site(world, id).unwrap();
    let homes = &mut world.sim_mut(head).homes;
    let i = homes.iter().position(|x| x.cell == h.cell && (!x.stands() || x.state < MEND)).unwrap_or_else(|| {
        homes.push(h);
        homes.len() - 1
    });
    work_on(world, id, head, i, false, time / OWN_SHARE);
    let h = world.sim(head).homes[i];
    if h.stands() { h.state } else { h.done }
}

fn work_on(world: &mut World, id: SimId, owner: SimId, i: usize, for_wage: bool, free: f32) -> f32 {
    let s = world.sim(id);
    let h = world.sim(owner).homes[i];
    let pace = match h.make {
        Make::Stone => tech::mason_pace(world, id),
        make => {
            let knows = |t| tech::knows(s.knows, t);
            tools::at_hand(world, id).builds * if make == Make::Hut || knows(Tech::Fortification) || knows(Tech::Pottery) { BUILDER } else { 1.0 }
        }
    } * skills::effect(s, skills::CRAFTING)
        * guilds::pace(world, id);
    let missing = if h.done < 1.0 { (1.0 - h.done) * h.work() } else { (1.0 - h.state) * h.work() };
    let affordable = (TRAIN_RESERVE - s.starvation) / TRAIN_FOOD;
    let mut time = (if for_wage { HIRED_SHARE } else { OWN_SHARE } * free).min(affordable).min(missing / pace);
    if for_wage {
        time = time.min(means(world, owner) / WAGE);
        if time <= 0.0 {
            return 0.0;
        }
        let wage = WAGE * time;
        let o = world.sim(owner);
        let most = o.store.max(0.0) + o.grain;
        if !worth::hires(world, owner, id, wage, most) {
            return 0.0;
        }
        let (food, coin) = guilds::wage(world, owner, id, wage, most);
        let p = world.sim_mut(owner);
        let store = (wage - coin).min(p.store.max(0.0));
        p.store -= store;
        p.grain = (p.grain - (wage - coin - store)).max(0.0);
        let b = world.sim_mut(id);
        b.starvation = (b.starvation - food).max(-1.0);
        world.stats.homes.hired += time as f64;
        world.stats.homes.wages += wage as f64;
    }
    world.sim_mut(id).starvation += TRAIN_FOOD * time;
    skills::practise(world, id, skills::CRAFTING, time);
    world.stats.homes.work += time as f64;
    let h = &mut world.sim_mut(owner).homes[i];
    let gain = time * pace / h.work();
    if h.done >= 1.0 {
        h.state = (h.state + gain).min(1.0);
        return time;
    }
    h.done += gain;
    if h.done >= 0.999 {
        h.done = 1.0;
        finished(world, owner, i);
    }
    time
}

/// A house is ready to live in. What stood there before goes into it.
fn finished(world: &mut World, owner: SimId, i: usize) {
    let h = world.sim(owner).homes[i];
    let old: Vec<Home> = world.sim(owner).homes.iter().enumerate().filter(|&(k, o)| k != i && o.stands() && o.cell == h.cell && o.make == Make::Hut).map(|x| *x.1).collect();
    world.sim_mut(owner).homes.retain(|o| !old.contains(o));
    let t = &mut world.stats.homes;
    t.built[h.make as usize] += 1;
    let great = h.size >= GREAT && h.make > Make::Hut;
    t.great += great as u32;
    let (first, first_great) = (t.built[h.make as usize] == 1, great && t.great == 1);
    let tribe = world.tribe.id;
    let what = h.make.name();
    if great {
        let whose = if world.tribe.chief == Some(owner) { format!(", chief of the {},", people(tribe)) } else { format!(" of the {}", people(tribe)) };
        let tail = if first_great { ", the first great house anywhere" } else { "" };
        world.chronicle(ChronicleKind::Tribe, if first_great { 2 } else { 1 }, tribe, format!("{}{whose} had a {what} built with room for {:.0}{tail}", person(owner), h.size));
    } else if first && h.make > Make::Hut {
        world.chronicle(ChronicleKind::Tribe, 2, tribe, format!("{} of the {} finished a {what}, the first anywhere", person(owner), people(tribe)));
    }
}

/// Houses go to whoever takes over from someone.
pub(crate) fn inherit(world: &mut World, dead: SimId) {
    if world.sim(dead).homes.is_empty() {
        return;
    }
    let homes = std::mem::take(&mut world.sim_mut(dead).homes);
    let staying = world.tribe.members.clone();
    let Some(heir) = crate::farm::heir(world, dead, &staying) else { return };
    world.stats.homes.inherited += homes.iter().filter(|h| h.stands()).count() as u32;
    let h = world.sim_mut(heir);
    h.homes.extend(homes);
    // The best of them are worth holding on to.
    h.homes.sort_by(|a, b| b.worth().total_cmp(&a.worth()));
    h.homes.truncate(MOST);
}

/// What a disaster that takes this share of the stores does to the houses around them.
pub(crate) fn struck(s: &mut Sim, cell: usize, stores: f32) {
    for h in s.homes.iter_mut().filter(|h| h.cell as usize == cell) {
        h.state *= 1.0 - (STRUCK * stores).clamp(0.0, 1.0);
    }
}

/// Who owns the houses that stand on each parcel.
fn standing(world: &World) -> BTreeMap<usize, Vec<SimId>> {
    let mut at: BTreeMap<usize, Vec<SimId>> = BTreeMap::new();
    for t in &world.tribes {
        for &id in &t.members {
            let s = world.sim(id);
            for h in s.homes.iter().filter(|h| s.alive && h.stands()) {
                at.entry(h.cell as usize).or_default().push(id);
            }
        }
    }
    at
}

/// Hearths set houses alight, and the fire goes from one to the next. Every tribe has had
/// its month.
pub(crate) fn fires(world: &mut World) {
    if !on(world) {
        return;
    }
    for (cell, owners) in standing(world) {
        let n = owners.len();
        let dry = 1.0 + DRY * (1.0 - world.land.weather[cell]).max(disasters::dryness(world, cell)).clamp(0.0, 1.0);
        let chance = (FIRES * dry as f64 * n as f64).min(1.0);
        if !world.homes_rng.gen_bool(chance) {
            continue;
        }
        let from = crate::maths::pick(&mut world.homes_rng, n);
        let near = CATCHES * (n as f32 / (n as f32 + CLOSE)) * (1.0 - WELLS * urban::sanitation(world, cell));
        let mut lost: Vec<SimId> = Vec::new();
        for (k, &id) in owners.iter().enumerate() {
            if lost.contains(&id) {
                continue;
            }
            let Some(h) = world.sim(id).homes.iter().find(|h| h.cell as usize == cell && h.stands()).copied() else { continue };
            if k == from || world.homes_rng.gen_bool((near * BURNS[h.make as usize]) as f64) {
                lost.push(id);
            }
        }
        let dead = burn(world, cell, &lost);
        world.stats.homes.fires[0] += 1;
        world.stats.homes.burned[0] += lost.len() as u32;
        world.stats.homes.worst = world.stats.homes.worst.max(lost.len() as u32);
        if lost.len() >= TOLD {
            let tribe = world.sim(owners[from]).tribe;
            let great = lost.len() >= GREAT_FIRE;
            let toll = if dead > 0 { format!(" and killed {dead}") } else { String::new() };
            let what = if great { "A great fire" } else { "Fire" };
            world.chronicle(ChronicleKind::Sickness, if great { 2 } else { 1 }, tribe, format!("{what} went through the houses of the {}, burned down {}{toll}", people(tribe), lost.len()));
        }
    }
}

/// The houses these people have on a parcel burn down. Returns how many died in them.
fn burn(world: &mut World, cell: usize, owners: &[SimId]) -> u32 {
    let mut dead = 0;
    for &id in owners {
        let s = world.sim(id);
        let Some(i) = s.homes.iter().position(|h| h.cell as usize == cell && h.stands()) else { continue };
        let (at_home, hearth, tribe) = (s.camp == cell && lives_in(s) == Some(i), s.hearth, s.tribe);
        world.sim_mut(id).homes.remove(i);
        if !at_home {
            continue;
        }
        let s = world.sim_mut(id);
        s.store -= LOST * s.store.max(0.0);
        s.grain *= 1.0 - LOST;
        s.pots *= 1.0 - LOST;
        crate::speculation::burned(world, id, cell);
        let inside: Vec<SimId> = world.tribes.iter().find(|t| t.id == tribe).map_or_else(Vec::new, |t| t.members.iter().copied().filter(|&m| world.sim(m).alive && world.sim(m).is_born() && world.sim(m).hearth == hearth && world.sim(m).camp == cell).collect());
        for m in inside {
            world.sim_mut(m).roof = 0.0;
            if world.homes_rng.gen_bool(DIES) {
                world.kill(m, DeathCause::Disaster);
                dead += 1;
            }
        }
    }
    world.stats.homes.dead += dead;
    dead
}

/// Raiders of tribe `by` who have plundered these people may set fire to their houses.
pub(crate) fn torched(world: &mut World, victims: &[SimId], by: u32) {
    if !on(world) {
        return;
    }
    let mut at: BTreeMap<usize, Vec<SimId>> = BTreeMap::new();
    for &id in victims {
        let s = world.sim(id);
        if s.alive && s.homes.iter().any(|h| h.stands() && h.cell as usize == s.camp) {
            at.entry(s.camp).or_default().push(id);
        }
    }
    for (cell, owners) in at {
        let open = 1.0 - WALLED * camp::fort(world, cell).min(1.0);
        if !world.homes_rng.gen_bool(TORCH * open as f64) {
            continue;
        }
        let mut lost = Vec::new();
        for id in owners {
            let s = world.sim(id);
            let make = s.homes.iter().find(|h| h.stands() && h.cell as usize == cell).expect("they have one there").make;
            if world.homes_rng.gen_bool((TORCHED * BURNS[make as usize]) as f64) {
                lost.push(id);
            }
        }
        if lost.is_empty() {
            continue;
        }
        let tribe = world.sim(lost[0]).tribe;
        burn(world, cell, &lost);
        world.stats.homes.fires[1] += 1;
        world.stats.homes.burned[1] += lost.len() as u32;
        world.stats.homes.worst = world.stats.homes.worst.max(lost.len() as u32);
        if lost.len() >= TOLD {
            world.chronicle(ChronicleKind::War, 1, tribe, format!("Raiders of the {} burned down {} houses of the {}", people(by), lost.len(), people(tribe)));
        }
    }
}

/// Houses that stand among some people, by what they are made of, and how many are great.
pub fn of_tribe(world: &World, tribe: &Tribe) -> ([u32; MAKES], u32) {
    let mut n = ([0; MAKES], 0);
    for h in tribe.members.iter().map(|&id| world.sim(id)).filter(|s| s.alive).flat_map(|s| &s.homes).filter(|h| h.stands()) {
        n.0[h.make as usize] += 1;
        n.1 += (h.size >= GREAT && h.make > Make::Hut) as u32;
    }
    n
}

/// Share of all people who have a roof over their heads, how well it shelters them, and
/// the houses there are.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stock {
    pub housed: f32,
    pub roof: f32,
    pub houses: [u32; MAKES],
}

pub fn of_all(world: &World) -> Stock {
    if !on(world) {
        return Stock::default();
    }
    let (mut all, mut housed, mut roofs) = (0u32, 0u32, 0.0);
    for s in world.population() {
        all += 1;
        housed += (s.roof > 0.0) as u32;
        roofs += s.roof;
    }
    let mut made = [0; MAKES];
    for t in &world.tribes {
        made.iter_mut().zip(of_tribe(world, t).0).for_each(|(sum, n)| *sum += n);
    }
    Stock { housed: housed as f32 / all.max(1) as f32, roof: roofs / housed.max(1) as f32, houses: made }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_richest_tenth_with_room_for_one() {
        assert_eq!([0, 2, 10, 11, 20].map(rich_cutoff), [0, 1, 9, 9, 18]);
    }
    use crate::world::Config;

    const HERE: usize = 5;

    /// A band settled behind a wall on one parcel, everyone a stranger to the others.
    fn world() -> (World, Vec<SimId>) {
        let cfg = Config { starting_population: 8, capacity: 160.0, camps: true, urbanisation: true, homes: true, climate: true, war_prep: true, ..Config::bare() };
        let mut w = World::new(cfg, 5);
        w.activate(0);
        w.tribe.cells = (0..16).collect();
        w.land.fort[HERE] = 1.0;
        let m = w.tribe.members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            (s.partner, s.patron, s.mother, s.father, s.age, s.starvation, s.camp, s.store, s.grain) = (None, None, None, None, 300, -1.0, HERE, 0.0, 0.0);
            (s.children, s.knows) = (Vec::new(), 0);
            s.role = None;
        }
        (w, m)
    }

    fn home(make: Make, size: f32) -> Home {
        Home { cell: HERE as u32, make, size, done: 1.0, state: 1.0, hires: false }
    }

    #[test]
    fn a_household_builds_and_lives_under_its_own_roof() {
        let (mut w, m) = world();
        let (man, wife, child) = (m[0], m[1], m[2]);
        (w.sim_mut(man).partner, w.sim_mut(wife).partner) = (Some(wife), Some(man));
        w.sim_mut(man).traits.set(crate::genes::Trait::Fertility, 50.0);
        for (id, female) in [(man, false), (wife, true)] {
            w.sim_mut(id).sex = if female { crate::sim::Sex::Female } else { crate::sim::Sex::Male };
        }
        (w.sim_mut(child).age, w.sim_mut(child).father) = (60, Some(man));
        for _ in 0..24 {
            month(&mut w);
            for &id in &m {
                w.sim_mut(id).starvation = -1.0;
                build(&mut w, id, 0.5);
            }
        }
        assert_eq!([man, wife, child].map(|id| w.sim(id).hearth), [Some(man); 3]);
        assert!([man, wife, child].iter().all(|&id| w.sim(id).roof > 0.2), "{:?}", w.sim(man).homes);
        assert!(w.sim(wife).homes.is_empty() && w.sim(man).homes.len() == 1 && w.sim(man).homes[0].make == Make::Hut);
        assert!(w.stats.homes.built[0] >= 3 && w.stats.homes.built[1..] == [0, 0]);
        // Whoever can raise a palisade builds better, given the means.
        w.sim_mut(man).knows = tech::with(&[Tech::Fortification]);
        w.sim_mut(man).store = 20.0;
        for _ in 0..240 {
            month(&mut w);
            for id in [man, wife] {
                w.sim_mut(id).starvation = -1.0;
                build(&mut w, id, 0.5);
            }
        }
        assert!(w.sim(man).homes.iter().any(|h| h.make == Make::Timber && h.stands()));
        assert!(w.sim(child).roof > 0.5);
    }

    #[test]
    fn nobody_builds_in_a_passing_camp_nor_among_outcasts() {
        for outcast in [false, true] {
            let (mut w, _) = world();
            if outcast {
                w.tribe.outcast = Some(crate::outcasts::Outcast { from: 0, judge: None });
            } else {
                w.land.fort[HERE] = 0.0;
            }
            for _ in 0..24 {
                month(&mut w);
            }
            assert!(w.tribe.sites.is_empty() && w.sims.iter().all(|s| s.homes.is_empty() && s.roof == 0.0));
        }
    }

    #[test]
    fn a_roof_keeps_out_the_cold_and_spares_the_tender_most() {
        let (mut w, m) = world();
        w.land.warmth[HERE] = 0.0;
        w.sim_mut(m[0]).age = 40;
        let cold = |w: &World| (crate::climate::toll(w, w.sim(m[0])), crate::climate::ill_suited(w, w.sim(m[1])));
        let without = cold(&w);
        w.sim_mut(m[0]).roof = 0.8;
        w.sim_mut(m[1]).roof = 0.8;
        let with = cold(&w);
        assert!(with.0.child < 0.8 * without.0.child && with.1 > without.1, "{without:?} {with:?}");
        assert!(spares(w.sim(m[0])) < spares(w.sim(m[1])) && spares(w.sim(m[1])) < 1.0);
        assert!(spares(w.sim(m[2])) == 1.0 && eases_age(w.sim(m[2])) == 1.0 && eases_age(w.sim(m[1])) < 1.0);
        // The better the house, and the fewer in it, the more it does.
        assert!(home(Make::Stone, 6.0).shelter(6) > home(Make::Timber, 6.0).shelter(6) && home(Make::Timber, 6.0).shelter(6) > home(Make::Hut, 6.0).shelter(6));
        assert!(home(Make::Hut, 6.0).shelter(12) < home(Make::Hut, 6.0).shelter(6) && home(Make::Hut, 6.0).shelter(2) == home(Make::Hut, 6.0).shelter(6));
    }

    #[test]
    fn those_who_can_pay_have_others_build_for_them() {
        let (mut w, m) = world();
        let (rich, poor) = (m[0], m[1]);
        w.sim_mut(rich).store = 10.0;
        w.sim_mut(rich).homes.push(Home { done: 0.0, hires: true, ..home(Make::Timber, 6.0) });
        w.sim_mut(poor).starvation = -0.6;
        w.tribe.sites = vec![(HERE as u32, rich)];
        let time = build(&mut w, poor, 0.4);
        assert!(time > 0.0 && w.sim(rich).homes[0].done > 0.0);
        assert!((10.0 - w.sim(rich).store - WAGE * time).abs() < 1e-4 && w.sim(poor).starvation < -0.6, "a wage beats the work");
        // Nobody works for one who doesn't pay, or can't.
        w.sim_mut(rich).homes[0].hires = false;
        assert_eq!(build(&mut w, poor, 0.4), 0.0);
        w.sim_mut(rich).homes[0].hires = true;
        w.sim_mut(rich).store = 0.0;
        assert_eq!(build(&mut w, poor, 0.4), 0.0);
        // But its owner does.
        assert!(build(&mut w, rich, 0.4) > 0.0);
    }

    #[test]
    fn empty_houses_fall_down_and_heirs_get_the_rest() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).homes = vec![home(Make::Timber, 6.0), Home { cell: 9, ..home(Make::Timber, 6.0) }];
        let mut months = 0;
        while w.sim(m[0]).homes.len() == 2 {
            weather(&mut w, &m);
            months += 1;
        }
        assert!((60..80).contains(&months), "{months}");
        assert!(w.sim(m[0]).homes[0].cell as usize == HERE && w.stats.homes.ruined == 1);
        w.sim_mut(m[0]).children = vec![m[3]];
        w.sim_mut(m[0]).alive = false;
        inherit(&mut w, m[0]);
        assert!(w.sim(m[0]).homes.is_empty() && w.sim(m[3]).homes.len() == 1 && w.stats.homes.inherited == 1);
    }

    #[test]
    fn a_second_house_is_sold_or_let_and_without_records_taken() {
        let run = |means: f32, records: f32| {
            let (mut w, m) = world();
            w.cfg.writing = true;
            w.tribe.records = records;
            w.land.fort[HERE] = 0.0;
            w.sim_mut(m[0]).homes = vec![home(Make::Timber, 6.0); 2];
            w.sim_mut(m[0]).homes[1].size = 5.0;
            w.sim_mut(m[1]).store = means;
            for _ in 0..60 {
                month(&mut w);
                assert!(w.sim(m[0]).roof > 0.0, "its owner keeps one");
            }
            (w.stats.homes.clone(), w.sim(m[1]).homes.len(), w.sim(m[0]).store)
        };
        let (bought, owns, paid) = run(20.0, 1.0);
        assert!(bought.sold == 1 && owns == 1 && paid > 1.0 && bought.taken == 0, "{bought:?} {owns} {paid}");
        let (rented, owns, paid) = run(2.0, 1.0);
        assert!(rented.sold == 0 && rented.let_out > 20 && owns == 0 && (paid as f64 - rented.rent).abs() < 0.01, "{rented:?}");
        let (taken, ..) = run(0.0, 0.0);
        assert_eq!(taken.taken, 1);
    }

    #[test]
    fn fire_goes_through_huts_standing_close_and_stops_at_stone() {
        let lost = |make: Make| {
            let (mut w, m) = world();
            for &id in &m {
                w.sim_mut(id).homes = vec![home(make, 6.0); 1];
            }
            w.land.weather[HERE] = 0.0;
            w.tribes[0] = Tribe::clone(&w.tribe);
            let (mut fires, mut burned) = (0, 0);
            for _ in 0..30000 {
                fires_and_rebuild(&mut w, &m, make);
                (fires, burned) = (w.stats.homes.fires[0], w.stats.homes.burned[0]);
            }
            assert!(fires > 30);
            burned as f32 / fires as f32
        };
        fn fires_and_rebuild(w: &mut World, m: &[SimId], make: Make) {
            fires(w);
            for &id in m {
                w.sim_mut(id).alive = true;
                w.sim_mut(id).homes = vec![home(make, 6.0); 1];
            }
        }
        let (huts, stone) = (lost(Make::Hut), lost(Make::Stone));
        assert!(huts > 2.0 && stone < 1.5, "{huts} {stone}");
    }

    #[test]
    fn raiders_burn_what_no_wall_keeps_them_from() {
        let burned = |fort: f32| {
            let mut n = 0;
            for seed in 0..200 {
                let (mut w, m) = world();
                w.homes_rng = rand::SeedableRng::seed_from_u64(seed);
                w.land.fort[HERE] = fort;
                for &id in &m {
                    w.sim_mut(id).homes = vec![home(Make::Hut, 6.0)];
                    w.sim_mut(id).store = 1.0;
                }
                w.tribes[0] = Tribe::clone(&w.tribe);
                torched(&mut w, &m, 7);
                n += w.stats.homes.burned[1];
            }
            n
        };
        let (open, walled) = (burned(0.0), burned(1.0));
        assert!(open > walled && walled > 0, "{open} {walled}");
    }

    #[test]
    fn a_shaken_house_is_mended_and_a_good_one_keeps_people_where_they_are() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).homes = vec![home(Make::Stone, 6.0)];
        let before = worth(&w, &m, HERE);
        assert!(before > 5.0 && worth(&w, &m, HERE + 1) == 0.0);
        struck(w.sim_mut(m[0]), HERE, 0.3);
        assert!(worth(&w, &m, HERE) < 0.6 * before);
        month(&mut w);
        assert!(w.tribe.sites.contains(&(HERE as u32, m[0])));
        let state = w.sim(m[0]).homes[0].state;
        build(&mut w, m[0], 0.5);
        assert!(w.sim(m[0]).homes[0].state > state);
        w.cfg.homes = false;
        assert!(worth(&w, &m, HERE) == 0.0 && build(&mut w, m[0], 0.5) == 0.0);
    }

    #[test]
    fn farmers_come_to_live_in_houses() {
        let mut w = World::new(Config { years: 60, farming_tribes: 3, ..Config::default() }, 2);
        w.run();
        let all = of_all(&w);
        assert!(all.housed > 0.4 && all.roof > 0.2 && all.houses[0] + all.houses[1] > 10, "{all:?}");
        let t = &w.stats.homes;
        assert!(t.built[0] > t.great && t.inherited > 0 && t.ruined > 0 && t.hired > 0.0 && t.hired < t.work);
    }

    #[test]
    fn a_builder_is_paid_with_food_that_was_there() {
        // An owner with little food, and coin or none, and a builder with nothing in store, as well fed as one can be or less so.
        let cases = [(0.0, 0.05, 10.0, -0.2), (0.02, 0.0, 10.0, -0.2), (5.0, 0.0, 0.0, -0.2), (0.0, 0.1, 10.0, -1.0), (0.0, 0.05, 0.0, -0.2)];
        for ((store, grain, coin, hunger), free) in cases.into_iter().flat_map(|x| [(x, true), (x, false)]) {
            let (mut w, m) = world();
            (w.cfg.trade, w.cfg.guilds, w.cfg.free_prices) = (true, true, free);
            w.sim_mut(m[2]).knows = tech::with(&[Tech::Coinage]);
            (w.sim_mut(m[0]).store, w.sim_mut(m[0]).grain, w.sim_mut(m[0]).coin) = (store, grain, coin);
            w.sim_mut(m[0]).homes = vec![Home { done: 0.0, hires: true, ..home(Make::Timber, 4.0) }];
            w.tribe.sites = vec![(HERE as u32, m[0])];
            w.sim_mut(m[1]).starvation = hunger;
            let food = |w: &World| w.sims.iter().map(|s| s.store + s.grain - s.starvation).sum::<f32>();
            let coins = |w: &World| w.sims.iter().map(|s| s.coin).sum::<f32>();
            let had = (food(&w), coins(&w));
            let time = build(&mut w, m[1], 0.5);
            // With the old limits, what they can't eat of it is lost.
            let kept = food(&w) + TRAIN_FOOD * time - had.0;
            assert!(kept < 1e-4 && (kept > -1e-4 || !free) && (coins(&w) - had.1).abs() < 1e-4, "{store} {grain} {coin} {hunger} {free}: {} from {}", food(&w), had.0);
            assert!(time > 0.0 || coin == 0.0, "coin makes up for what is missing: {store} {grain} {coin} {hunger}");
        }
    }

    #[test]
    fn rent_comes_down_while_houses_stand_empty_and_goes_up_when_they_are_sought() {
        let (mut w, m) = world();
        (w.cfg.trade, w.cfg.guilds, w.cfg.free_prices) = (true, true, true);
        // Someone has two houses, and those who have none can't pay.
        w.sim_mut(m[0]).homes = vec![home(Make::Timber, 4.0); 3];
        let mut months = |food: f32, n: u32| {
            for _ in 0..n {
                for &id in &m[1..] {
                    (w.sim_mut(id).store, w.sim_mut(id).starvation) = (food, -1.0);
                    w.sim_mut(id).homes.clear();
                }
                month(&mut w);
                worth::turn(&mut w);
                w.month += 1;
            }
            worth::asked(&w, HERE, Local::House)
        };
        let empty = months(0.0, 12);
        let sought = months(40.0, 36);
        assert!(empty < 0.8 && sought > 1.0, "{empty} {sought}");
    }
}
