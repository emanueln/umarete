//! Who does what, and on what footing: the living counted by standing and by work.
//!
//! This only reads the world. It draws no random numbers and changes nothing.
//!
//! Everyone has one standing, the first of these that fits: slave, bound (working off
//! a debt or a fine, or a captive), noble, commoner. Every grown person has one kind
//! of work too: what takes them off the land for good comes first, then the land, and
//! last what people do who have none. Children are counted by standing only.

use crate::bondage;
use crate::guilds::GuildKind;
use crate::marriage;
use crate::nobility;
use crate::sim::{Sim, SimId};
use crate::specialists;
use crate::vice;
use crate::world::{Tribe, World};
use std::collections::{BTreeMap, BTreeSet};

pub const NOBLE: usize = 0;
pub const COMMONER: usize = 1;
pub const BOUND: usize = 2;
pub const SLAVE: usize = 3;
pub const STANDINGS: usize = 4;
pub const STANDING_NAMES: [&str; STANDINGS] = ["noble", "commoner", "bound", "slave"];

/// What a grown person does, in the order in which it is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Ruler,
    Governor,
    Priest,
    Scribe,
    Smith,
    Fighter,
    /// Sworn to a warband.
    Warband,
    /// Of a merchant house or a slavers' guild.
    Merchant,
    /// Of a craft guild.
    Craft,
    Innkeeper,
    Miner,
    /// Kept or hired to serve in a house (see `servants`).
    Servant,
    /// Steals with a crew, or lives in a band of outcasts.
    Gang,
    /// Their household lives mostly off its animals.
    Herder,
    /// Their household has more from those who work its land than from ploughing (see `tenants`).
    Landlord,
    /// Their household has fields, or, for the bound who are put to work, their holder's has.
    Farmer,
    Forager,
}

pub const WORKS: usize = 17;
pub const WORK_NAMES: [&str; WORKS] = [
    "rulers", "governors", "priests", "scribes", "smiths", "fighters", "in warbands", "merchants",
    "craftspeople", "innkeepers", "miners", "house servants", "gangs and outcasts", "herders", "living off rents", "farmers", "foragers",
];

/// The place of the herders among `diet::WAY_NAMES`.
const HERDING: u8 = 3;

/// Heads by work and by standing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Census {
    pub grown: [[u32; STANDINGS]; WORKS],
    pub children: [u32; STANDINGS],
    /// Farmers who are sworn to a warband, of a craft guild, hired by a house for some of their time,
    /// on land that belongs to a lord, and out with a host.
    pub beside: [u32; 5],
}

impl Census {
    pub fn work(&self, w: Work) -> u32 {
        self.grown[w as usize].iter().sum()
    }

    pub fn adults(&self) -> u32 {
        self.grown.iter().flatten().sum()
    }

    /// Everyone of one standing, children and all.
    pub fn of_standing(&self, k: usize) -> u32 {
        self.children[k] + self.grown.iter().map(|row| row[k]).sum::<u32>()
    }

    pub fn total(&self) -> u32 {
        self.adults() + self.children.iter().sum::<u32>()
    }
}

/// Whether the report and the CSV tell of it: where there is rank or bondage to tell of.
pub fn on(world: &World) -> bool {
    world.cfg.hierarchy || world.cfg.bondage
}

/// The living, born people of every tribe, outcasts and all.
pub fn of_world(world: &World) -> Census {
    census(world, world.tribes.iter())
}

/// The living, born people of one tribe.
pub fn of_tribe(world: &World, tribe: &Tribe) -> Census {
    census(world, std::iter::once(tribe))
}

fn census<'a>(world: &World, tribes: impl Iterator<Item = &'a Tribe>) -> Census {
    let innkeepers: BTreeSet<SimId> = world.houses.iter().filter(|h| h.closed.is_none() && h.trade == vice::Trade::Tavern).map(|h| h.keeper).collect();
    let mut rents: BTreeMap<SimId, u32> = BTreeMap::new();
    for l in &world.leases {
        *rents.entry(l.lord).or_default() += l.plots;
    }
    let tenants: BTreeSet<SimId> = world.leases.iter().map(|l| l.tenant).collect();
    let mut census = Census::default();
    for t in tribes {
        let governors: BTreeSet<SimId> = t.state.governors.iter().map(|g| g.who).chain(t.realm.provinces.iter().filter_map(|p| p.governor)).collect();
        for s in world.tribe_population(t) {
            let standing = standing(world, s);
            if !s.is_adult() {
                census.children[standing] += 1;
                continue;
            }
            let (guild, staff) = (guild_work(world, s), world.servants.staff.get(&s.id));
            let work = if t.chief == Some(s.id) {
                Work::Ruler
            } else if governors.contains(&s.id) {
                Work::Governor
            } else if specialists::is_priest(s) {
                Work::Priest
            } else if specialists::is_scribe(s) {
                Work::Scribe
            } else if specialists::is_smith(s) {
                Work::Smith
            } else if specialists::is_fighter(s) {
                Work::Fighter
            } else if guild == Some(Work::Merchant) {
                Work::Merchant
            } else if innkeepers.contains(&s.id) {
                Work::Innkeeper
            } else if s.mining > 0.0 {
                Work::Miner
            } else if staff.is_some_and(|x| x.owned) {
                Work::Servant
            } else if t.outcast.is_some() {
                Work::Gang
            } else if s.way == HERDING {
                Work::Herder
            } else if (!rents.is_empty() || crate::manors::on(world)) && s.bond.is_none() && lives_off_rents(world, s, &rents) {
                Work::Landlord
            } else if farms(world, s) {
                // Most who fight, make things or steal do so when the fields can spare them.
                census.beside[0] += s.warband.is_some() as u32;
                census.beside[1] += (guild == Some(Work::Craft)) as u32;
                census.beside[2] += staff.is_some() as u32;
                census.beside[3] += [Some(s.id), s.partner].into_iter().flatten().any(|x| tenants.contains(&x)) as u32;
                census.beside[4] += crate::levies::out(world, s.id) as u32;
                Work::Farmer
            } else if let Some(work) = guild {
                work
            } else if s.warband.is_some() {
                Work::Warband
            } else if staff.is_some() {
                Work::Servant
            } else if s.crew.is_some_and(|c| world.crews[c as usize].ended.is_none()) {
                Work::Gang
            } else {
                Work::Forager
            };
            census.grown[work as usize][standing] += 1;
        }
    }
    census
}

fn standing(world: &World, s: &Sim) -> usize {
    if bondage::is_slave(s) {
        SLAVE
    } else if s.bond.is_some() || s.is_bound(world.month) {
        BOUND
    } else if nobility::noble(world, s.id) {
        NOBLE
    } else {
        COMMONER
    }
}

fn guild_work(world: &World, s: &Sim) -> Option<Work> {
    let guild = &world.guilds[s.guild? as usize];
    match guild.kind {
        _ if guild.ended.is_some() => None,
        GuildKind::Merchant | GuildKind::Slaver => Some(Work::Merchant),
        GuildKind::Craft => Some(Work::Craft),
        GuildKind::Scribal => None,
    }
}

/// Whether a household's rents come to more than what it can bring in from its own fields.
fn lives_off_rents(world: &World, s: &Sim, rents: &BTreeMap<SimId, u32>) -> bool {
    if crate::manors::on(world) {
        return crate::manors::fed(world, s.id);
    }
    let of = |f: &dyn Fn(SimId) -> u32| f(s.id) + marriage::spouses(s).into_iter().map(f).sum::<u32>();
    let due = of(&|x| rents.get(&x).copied().unwrap_or(0)) as f32 * crate::agrarian::rent_share(world, s.id);
    due > 0.0 && due >= of(&|x| world.sim(x).fields.iter().map(|f| f.plots).sum()) as f32
}

/// Whether their household has fields.
fn farms(world: &World, s: &Sim) -> bool {
    let household = |s: &Sim| !s.fields.is_empty() || marriage::spouses(s).into_iter().any(|p| !world.sim(p).fields.is_empty());
    household(s) || bondage::toils(s) && s.bond.is_some_and(|b| world.sim(b.holder).alive && household(world.sim(b.holder)))
}

// ---- Told ----

/// The table at the end of the report.
pub fn print(world: &World) {
    if !on(world) {
        return;
    }
    let census = of_world(world);
    let adults = census.adults();
    let line = |name: &str, row: [u32; STANDINGS], share: Option<u32>| {
        let cells: String = row.iter().map(|n| format!("{n:>9}")).collect();
        let share = share.map_or_else(String::new, |n| format!("{:>8.1}%", 100.0 * n as f32 / adults.max(1) as f32));
        println!("{name:<20}{cells}{:>9}{share}", row.iter().sum::<u32>());
    };
    println!("--------WORK AND STANDING----");
    let heads: String = STANDING_NAMES.iter().map(|n| format!("{n:>9}")).collect();
    println!("{:<20}{heads}{:>9}{:>9}", "work", "total", "grown");
    for (name, row) in WORK_NAMES.iter().zip(census.grown) {
        let n = row.iter().sum::<u32>();
        if n > 0 {
            line(name, row, Some(n));
        }
    }
    line("all the grown", std::array::from_fn(|k| census.grown.iter().map(|row| row[k]).sum()), Some(adults));
    line("children", census.children, None);
    let [sworn, craft, hired, tenants, out] = census.beside;
    println!("Of the farmers {sworn} are sworn to a warband, {craft} of a craft guild, {hired} hired by a house for some of their time, {tenants} on a lord's land and {out} out with a host");
}

pub const CSV_HEAD: &str = ",slaves_share,bound_share,nobles_share,commoners_share,foragers,craftspeople,traders";

/// A year's counts for the CSV: shares of everyone living, and grown people at work.
/// Farmers, fighters, priests, scribes and smiths have columns of their own already.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Yearly {
    pub slaves_share: f32,
    pub bound_share: f32,
    pub nobles_share: f32,
    pub commoners_share: f32,
    pub foragers: u32,
    pub craftspeople: u32,
    pub traders: u32,
}

impl Yearly {
    pub fn csv(&self) -> String {
        format!(",{:.3},{:.3},{:.3},{:.3},{},{},{}", self.slaves_share, self.bound_share, self.nobles_share, self.commoners_share, self.foragers, self.craftspeople, self.traders)
    }
}

pub fn yearly(world: &World) -> Yearly {
    if !on(world) {
        return Yearly::default();
    }
    let census = of_world(world);
    let share = |k| census.of_standing(k) as f32 / census.total().max(1) as f32;
    Yearly {
        slaves_share: share(SLAVE),
        bound_share: share(BOUND),
        nobles_share: share(NOBLE),
        commoners_share: share(COMMONER),
        foragers: census.work(Work::Forager),
        craftspeople: census.work(Work::Craft),
        traders: census.work(Work::Merchant),
    }
}

/// For the live view: `[noble, commoner, bound, slave]` for each kind of work, then for the children.
pub fn shown(world: &World, tribe: &Tribe) -> String {
    let census = of_tribe(world, tribe);
    let rows: Vec<String> = census.grown.iter().chain([&census.children]).map(|r| format!("[{},{},{},{}]", r[0], r[1], r[2], r[3])).collect();
    format!("[{}]", rows.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bondage::{Bond, Kind};
    use crate::specialists::Role;
    use crate::world::Config;

    #[test]
    fn everyone_is_counted_once() {
        let mut w = World::new(Config { grid: 6, founding_tribes: 2, years: 60, farming_tribes: 2, ..Config::default() }, 3);
        w.run();
        let all = of_world(&w);
        assert_eq!(all.total() as usize, w.population().count());
        assert_eq!(all.adults() as usize, w.population().filter(|s| s.is_adult()).count());
        assert_eq!((0..STANDINGS).map(|k| all.of_standing(k)).sum::<u32>(), all.total());
        assert_eq!(w.tribes.iter().map(|t| of_tribe(&w, t).total()).sum::<u32>(), all.total());
    }

    #[test]
    fn a_noble_a_slave_and_a_priest_land_in_their_cells() {
        let mut w = World::new(Config { years: 0, hierarchy: true, bondage: true, ..Config::bare() }, 3);
        for s in &mut w.sims {
            (s.age, s.role) = (400, None);
        }
        w.activate(0);
        let [lord, slave, priest] = [0, 1, 2].map(|k| w.tribe.members[k]);
        (w.tribe.chief, w.sim_mut(lord).children) = (None, Vec::new());
        crate::nobility::found(&mut w, lord);
        w.sim_mut(slave).bond = Some(Bond { kind: Kind::Slave, holder: lord, owed: 0.0, since: 0 });
        w.sim_mut(priest).role = Some(Role::Priest);
        w.activate(0);
        let all = of_world(&w);
        let n = w.population().count() as u32;
        assert_eq!(all.grown[Work::Forager as usize], [1, n - 3, 0, 1]);
        assert_eq!(all.grown[Work::Priest as usize], [0, 1, 0, 0]);
        assert_eq!(all.total(), n);
    }
}
