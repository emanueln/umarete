//! The world: one tribe living in one biome, stepped month by month.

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
    pub capacity: f32,
    pub starting_population: u32,
    pub years: u32,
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
    pub food_store: f32,
    pub chief: Option<SimId>,
    pub chief_since: u32,
    /// The most recent chief, used for hereditary succession.
    pub last_chief: Option<SimId>,
    pub policy: Policy,
}

#[derive(Clone, Debug)]
pub struct YearSnapshot {
    pub year: u32,
    pub population: usize,
    pub food_store: f32,
    pub chief: Option<SimId>,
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
    pub elections: u32,
    pub challenges: u32,
    /// Challenges won by the challenger, who then took the seat.
    pub successful_challenges: u32,
    /// Allies who joined either side, summed over all challenges.
    pub allies_in_challenges: u32,
    /// Completed reign lengths in months.
    pub reigns: Vec<u32>,
    pub policy_months: [u32; Policy::COUNT],
    pub yearly: Vec<YearSnapshot>,
}

pub struct World {
    pub cfg: Config,
    pub seed: u64,
    pub rng: ChaCha8Rng,
    pub sims: Vec<Sim>,
    pub tribe: Tribe,
    pub month: u32,
    pub stats: Stats,
    /// Scratch lookup table used by the food stage.
    pub member_index: Vec<u32>,
}

impl World {
    pub fn new(cfg: Config, seed: u64) -> Self {
        let mut world = World {
            seed,
            rng: ChaCha8Rng::seed_from_u64(seed),
            sims: Vec::new(),
            tribe: Tribe {
                name: "First Tribe".into(),
                members: Vec::new(),
                food_store: 0.0,
                chief: None,
                chief_since: 0,
                last_chief: None,
                policy: Policy::Merit,
            },
            month: 0,
            stats: Stats::default(),
            member_index: Vec::new(),
            cfg,
        };
        for _ in 0..world.cfg.starting_population {
            let genome = Genome::founder(&mut world.rng);
            let id = world.add_sim(genome, None, None, ages::ADULT);
            world.tribe.members.push(id);
        }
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

    /// Living, born members.
    pub fn population(&self) -> impl Iterator<Item = &Sim> {
        self.tribe.members.iter().map(|&id| self.sim(id)).filter(|s| s.is_born())
    }

    pub fn is_extinct(&self) -> bool {
        self.tribe.members.is_empty()
    }

    pub fn step_month(&mut self) {
        politics::politics_stage(self);
        food::food_stage(self);
        life::handle_deaths(self);
        life::reproduction_stage(self);
        life::mating_stage(self);
        life::aging_stage(self);
        life::handle_deaths(self);
        self.month += 1;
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
        self.stats.yearly.push(YearSnapshot {
            year: self.month / 12,
            population: n,
            food_store: self.tribe.food_store,
            chief: self.tribe.chief,
            policy: self.tribe.policy,
            trait_means,
        });
    }

    /// Reign length of the sitting chief, counted as completed at the end of a run.
    pub fn all_reigns(&self) -> Vec<u32> {
        let mut reigns = self.stats.reigns.clone();
        if self.tribe.chief.is_some() {
            reigns.push(self.month - self.tribe.chief_since);
        }
        reigns
    }
}
