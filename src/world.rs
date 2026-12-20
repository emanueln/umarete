//! The world: a biome whose territory is divided between tribes, stepped month by month.

use crate::genes::{Genome, Trait};
use crate::names;
use crate::politics::{ElectionMethod, Policy};
use crate::sim::{DeathCause, Sex, Sim, SimId, ages};
use crate::{food, life, politics};
use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

#[derive(Clone, Debug)]
pub struct Config {
    /// Carrying capacity of the whole biome, divided between tribes as territory.
    pub capacity: f32,
    pub starting_population: u32,
    pub years: u32,
    /// The founding tribe's succession custom. Tribes that split off inherit it.
    pub election: ElectionMethod,
    /// Force a distribution policy instead of letting the chief decide.
    pub forced_policy: Option<Policy>,
    pub challenges: bool,
    pub mutation_rate: f64,
    /// Fraction of the communal food store that rots each month.
    pub spoilage: f32,
}

#[derive(Clone, Debug)]
pub struct Tribe {
    pub name: String,
    /// Living members, including the unborn.
    pub members: Vec<SimId>,
    /// This tribe's share of the biome's carrying capacity.
    pub territory: f32,
    /// How a successor is picked when a chief dies and their network holds.
    pub election: ElectionMethod,
    pub food_store: f32,
    pub chief: Option<SimId>,
    pub chief_since: u32,
    /// The most recent chief, used for hereditary succession.
    pub last_chief: Option<SimId>,
    pub policy: Policy,
    /// Until this month the chief shares food equally, having given in to a faction.
    pub concession_until: u32,
    /// Direct clients of a chief who just died. If their network still holds
    /// together, the tribe's custom picks a successor from it; otherwise
    /// leadership lapses.
    pub vacated_network: Vec<SimId>,
    /// Faction leaders bound by a marriage between their networks.
    pub alliances: Vec<(SimId, SimId)>,
    /// Group solidarity (Ibn Khaldun's asabiyyah), 0..1. Rises under hardship,
    /// erodes with prosperity and size.
    pub cohesion: f32,
}

impl Tribe {
    pub fn new(id: u32, territory: f32, election: ElectionMethod) -> Self {
        Tribe {
            name: tribe_name(id),
            members: Vec::new(),
            territory,
            election,
            food_store: 0.0,
            chief: None,
            chief_since: 0,
            last_chief: None,
            policy: Policy::Merit,
            concession_until: 0,
            vacated_network: Vec::new(),
            alliances: Vec::new(),
            cohesion: 0.5,
        }
    }
}

fn tribe_name(id: u32) -> String {
    const NAMES: [&str; 12] =
        ["Ash", "Birch", "Cedar", "Dune", "Elm", "Fern", "Gale", "Heath", "Iris", "Juniper", "Kestrel", "Lark"];
    let base = NAMES[id as usize % NAMES.len()];
    match id as usize / NAMES.len() {
        0 => base.to_string(),
        n => format!("{base} {}", n + 1),
    }
}

#[derive(Clone, Debug)]
pub struct YearSnapshot {
    pub year: u32,
    pub population: usize,
    pub tribes: usize,
    pub food_store: f32,
    /// Policy of the largest tribe.
    pub policy: Policy,
    pub trait_means: [f32; Trait::COUNT],
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub deaths: [u32; DeathCause::COUNT],
    pub births: u32,
    /// Lifespans (months) of sims who died after being born.
    pub lifespan_total: u64,
    pub born_deaths: u32,
    /// Bids for leadership by strong networks in a chiefless tribe.
    pub bids: u32,
    /// Bids nobody resisted: leadership by prestige.
    pub bids_accepted: u32,
    /// Bids that beat a counter-coalition: leadership by force.
    pub bids_won: u32,
    /// Chiefs succeeded by custom because their network held together.
    pub successions: u32,
    /// Chiefs whose death left the tribe without a leader.
    pub lapses: u32,
    /// Months tribes spent without a chief.
    pub chiefless_months: u32,
    pub challenges: u32,
    /// Challenges won by the challenger, who then took the seat.
    pub successful_challenges: u32,
    /// Chiefs deposed by a challenger too weakly backed to rule.
    pub depositions: u32,
    /// Challenges by someone nobody rallied behind.
    pub lone_challenges: u32,
    pub lone_successes: u32,
    /// Allies who joined either side, summed over all challenges.
    pub allies_in_challenges: u32,
    /// Times a chief gave in to a faction and shared food equally for a while.
    pub concessions: u32,
    /// Food lent from network stores, and lost to defaults.
    pub lent: f32,
    pub defaulted: f32,
    /// Marriages that allied two factions.
    pub alliances_formed: u32,
    /// Factions that left to found their own tribe.
    pub splits: u32,
    pub tribes_extinct: u32,
    /// Completed reign lengths in months.
    pub reigns: Vec<u32>,
    /// Tribe-months under each policy.
    pub policy_months: [u32; Policy::COUNT],
    pub yearly: Vec<YearSnapshot>,
}

pub struct World {
    pub cfg: Config,
    pub seed: u64,
    pub rng: ChaCha8Rng,
    pub sims: Vec<Sim>,
    /// The tribe being stepped. Stages operate on it; between steps it is an
    /// empty placeholder and every tribe lives in `tribes`.
    pub tribe: Tribe,
    pub tribes: Vec<Tribe>,
    /// Tribes founded this month, added once every tribe has been stepped.
    pub new_tribes: Vec<Tribe>,
    pub next_tribe_id: u32,
    pub month: u32,
    pub stats: Stats,
    /// Scratch SimId -> position table, reused across stages to avoid
    /// rebuilding a hash map every month. Entries must be reset after use.
    pub index_scratch: Vec<u32>,
}

impl World {
    pub fn new(cfg: Config, seed: u64) -> Self {
        let mut founders = Tribe::new(0, cfg.capacity, cfg.election);
        let mut world = World {
            seed,
            rng: ChaCha8Rng::seed_from_u64(seed),
            sims: Vec::new(),
            tribe: Tribe::new(u32::MAX, 0.0, cfg.election),
            tribes: Vec::new(),
            new_tribes: Vec::new(),
            next_tribe_id: 1,
            month: 0,
            stats: Stats::default(),
            index_scratch: Vec::new(),
            cfg,
        };
        for _ in 0..world.cfg.starting_population {
            let genome = Genome::founder(&mut world.rng);
            founders.members.push(world.add_sim(genome, None, None, ages::ADULT));
        }
        world.tribes.push(founders);
        world
    }

    pub fn add_sim(&mut self, genome: Genome, mother: Option<SimId>, father: Option<SimId>, age: u32) -> SimId {
        let id = self.sims.len() as SimId;
        let female = self.rng.gen_bool(0.5);
        self.sims.push(Sim {
            id,
            name: names::random_name(female, &mut self.rng),
            sex: if female { Sex::Female } else { Sex::Male },
            traits: genome.phenotype(),
            genome,
            mother,
            father,
            partner: None,
            patron: None,
            grievance: 0.0,
            prestige: 0.0,
            store: 0.0,
            debt: 0.0,
            credit: 0.5,
            children: Vec::new(),
            carrying: None,
            age,
            alive: true,
            death: None,
            starvation: 0.0,
            grieving_until: 0,
        });
        id
    }

    pub fn sim(&self, id: SimId) -> &Sim {
        &self.sims[id as usize]
    }

    pub fn sim_mut(&mut self, id: SimId) -> &mut Sim {
        &mut self.sims[id as usize]
    }

    pub fn kill(&mut self, id: SimId, cause: DeathCause) {
        let sim = &mut self.sims[id as usize];
        if !sim.alive {
            return;
        }
        sim.alive = false;
        sim.death = Some(cause);
        self.stats.deaths[cause as usize] += 1;
        if sim.is_born() {
            self.stats.born_deaths += 1;
            self.stats.lifespan_total += sim.age as u64;
        }
    }

    /// Living, born members of a tribe.
    pub fn tribe_population<'a>(&'a self, tribe: &'a Tribe) -> impl Iterator<Item = &'a Sim> + 'a {
        tribe.members.iter().map(|&id| self.sim(id)).filter(|s| s.is_born())
    }

    /// Living, born sims in every tribe.
    pub fn population(&self) -> impl Iterator<Item = &Sim> {
        self.tribes.iter().flat_map(|t| self.tribe_population(t))
    }

    pub fn is_extinct(&self) -> bool {
        self.tribes.is_empty()
    }

    /// Make tribe `t` the active one (used by tests and stages).
    pub fn activate(&mut self, t: usize) {
        std::mem::swap(&mut self.tribe, &mut self.tribes[t]);
    }

    pub fn step_month(&mut self) {
        for t in 0..self.tribes.len() {
            self.activate(t);
            politics::politics_stage(self);
            food::food_stage(self);
            life::handle_deaths(self);
            life::reproduction_stage(self);
            life::mating_stage(self);
            life::aging_stage(self);
            life::handle_deaths(self);
            self.activate(t);
        }
        self.tribes.append(&mut self.new_tribes);
        self.remove_extinct_tribes();
        self.month += 1;
    }

    /// An empty tribe's territory is absorbed by the others, in proportion to their land.
    fn remove_extinct_tribes(&mut self) {
        let freed: f32 = self.tribes.iter().filter(|t| t.members.is_empty()).map(|t| t.territory).sum();
        let before = self.tribes.len();
        self.tribes.retain(|t| !t.members.is_empty());
        self.stats.tribes_extinct += (before - self.tribes.len()) as u32;
        let held: f32 = self.tribes.iter().map(|t| t.territory).sum();
        if freed > 0.0 && held > 0.0 {
            for t in &mut self.tribes {
                t.territory += freed * t.territory / held;
            }
        }
    }

    pub fn run(&mut self) {
        for _ in 0..self.cfg.years {
            for _ in 0..12 {
                self.step_month();
            }
            self.record_year();
            if self.is_extinct() {
                break;
            }
        }
    }

    fn record_year(&mut self) {
        let mut sums = [0.0f32; Trait::COUNT];
        let mut n = 0usize;
        for sim in self.population() {
            for t in Trait::ALL {
                sums[t as usize] += sim.t(t);
            }
            n += 1;
        }
        let trait_means = sums.map(|s| if n > 0 { s / n as f32 } else { 0.0 });
        let largest = self.tribes.iter().max_by_key(|t| t.members.len());
        self.stats.yearly.push(YearSnapshot {
            year: self.month / 12,
            population: n,
            tribes: self.tribes.len(),
            food_store: self.tribes.iter().map(|t| t.food_store).sum(),
            policy: largest.map(|t| t.policy).unwrap_or(Policy::Merit),
            trait_means,
        });
    }

    /// Completed reigns plus those of sitting chiefs, counted as ending now.
    pub fn all_reigns(&self) -> Vec<u32> {
        let mut reigns = self.stats.reigns.clone();
        reigns.extend(self.tribes.iter().filter(|t| t.chief.is_some()).map(|t| self.month - t.chief_since));
        reigns
    }
}
