//! The world: a grid of land parcels held by tribes, stepped month by month.

use crate::genes::{Genome, Trait};
use crate::names::Language;
use crate::politics::{ElectionMethod, Policy};
use crate::sim::{DeathCause, Sex, Sim, SimId, ages};
use crate::land::{Land, NO_OWNER};
use crate::tech::{self, Tech};
use crate::{culture, exchange, food, intertribal, life, politics};
use std::collections::HashMap;
use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

#[derive(Clone, Debug)]
pub struct Config {
    /// Carrying capacity of the whole biome in an average year.
    pub capacity: f32,
    /// The land is a `grid` x `grid` square of parcels.
    pub grid: usize,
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
    pub id: u32,
    pub name: String,
    /// Land parcels held.
    pub cells: Vec<usize>,
    /// For a band that just split off: (parent tribe id, parcels to settle).
    pub founding: Option<(u32, usize)>,
    /// Living members, including the unborn.
    pub members: Vec<SimId>,
    /// This year's carrying capacity of the tribe's land.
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
    /// Group solidarity (Ibn Khaldun's asabiyyah), 0..1, measured each month
    /// from the tribe's social structure (see `social::cohesion`).
    pub cohesion: f32,
    /// The tribe's own small language, which its names are made from.
    pub language: Language,
    /// The tribe's customs (see `culture`). A daughter tribe starts with the
    /// customs its founding network wanted.
    pub customs: culture::Customs,
    /// Each adult man's standing (rank 0..1, see `marriage::standing`),
    /// worked out once at the start of the tribe's month.
    pub standing: std::collections::HashMap<SimId, f32>,
}

impl Tribe {
    pub fn new(id: u32, election: ElectionMethod) -> Self {
        Tribe {
            id,
            name: String::new(),
            cells: Vec::new(),
            founding: None,
            members: Vec::new(),
            territory: 0.0,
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
            language: Language::default(),
            customs: Default::default(),
            standing: Default::default(),
        }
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
    /// Techniques known per adult, on average.
    pub techs: f32,
    /// Share of adults in food debt, and share with full reserves, averaged over the year's months.
    pub hungry: f32,
    pub well_fed: f32,
    /// Population over what the tribes' land feeds this year.
    pub crowding: f32,
    /// Customs, averaged over tribes weighted by population.
    pub customs: culture::Customs,
    /// Mean strength of adult men over that of adult women.
    pub strength_ratio: f32,
    /// Share of married men with more than one wife, and of adult men with none.
    pub polygynous_men: f32,
    pub unmarried_men: f32,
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
    /// Times a chief moved customs towards a pressing network.
    pub custom_concessions: u32,
    /// Food lent from network stores, and lost to defaults.
    pub lent: f32,
    pub defaulted: f32,
    /// Marriages that allied two factions.
    pub alliances_formed: u32,
    /// Factions that left to found their own tribe.
    pub splits: u32,
    /// Split-off bands that settled open land rather than carving up the old.
    pub migrations: u32,
    pub tribes_extinct: u32,
    pub expansions: u32,
    pub raids: u32,
    pub raids_won: u32,
    pub land_fights: u32,
    pub land_fights_won: u32,
    pub captives: u32,
    /// Of the captives, girls and women, and women married to a man of the war party.
    pub female_captives: u32,
    pub captive_wives: u32,
    /// Captives whose captor died: passed to an heir, or set free.
    pub captives_inherited: u32,
    pub captives_freed: u32,
    pub loot: f32,
    pub conquests: u32,
    pub conquests_failed: u32,
    /// Men, women and children killed after a won raid; and at a conquest,
    /// how many were killed and how many spared.
    pub massacred: [u32; 3],
    pub conquest_killed: [u32; 3],
    pub conquest_spared: [u32; 3],
    /// Women of a conquered tribe taken as wives by the conquerors.
    pub conquest_wives: u32,
    /// Tribes a raid wiped out to the last member.
    pub tribes_wiped_out: u32,
    /// Sims who moved to another tribe with their households, fleeing hunger.
    pub emigrants: u32,
    pub refused: u32,
    pub intermarriages: u32,
    /// Women who married as a co-wife, and the most wives any man has had at once.
    pub co_wives: u32,
    pub most_wives: u32,
    /// Sim-months spent tinkering, inventions per technique, and the year each was first invented.
    pub tinkering: u32,
    pub inventions: [u32; Tech::COUNT],
    /// For each technique, its first invention: (year, inventor, tribe).
    pub first_invented: [Option<(u32, String, String)>; Tech::COUNT],
    /// Techniques taught, by bond (see `tech::Bond`), and picked up by children from parents.
    pub taught: [u32; 4],
    pub child_learned: u32,
    /// Gift partnerships formed across tribes, broken by a refusal to help,
    /// and the times (and food) a partner fed someone hungry.
    pub gift_partnerships: u32,
    pub gift_partnerships_broken: u32,
    /// Of the pacts, those kept with kin left behind; of the help, that given by a partner who owed the asker.
    pub kin_partnerships: u32,
    pub famine_help_returned: u32,
    pub famine_help: u32,
    pub famine_food: f32,
    /// Food given times the distance it travelled, in parcels.
    pub famine_distance: f32,
    /// Completed reign lengths in months.
    pub reigns: Vec<u32>,
    /// Tribe-months under each policy.
    pub policy_months: [u32; Policy::COUNT],
    pub yearly: Vec<YearSnapshot>,
}

#[derive(Clone, Copy, Debug)]
pub enum Ending {
    DiedOut,
    /// Conquered by this tribe: its land and any survivors taken over.
    Conquered(u32),
    /// Killed to the last member in a raid by this tribe.
    WipedOut(u32),
}

/// One tribe in the family tree of every tribe that ever lived.
#[derive(Clone, Debug)]
pub struct Branch {
    pub id: u32,
    pub name: String,
    pub parent: Option<u32>,
    pub founded: u32,
    pub founders: usize,
    /// Peak population.
    pub peak: usize,
    /// When it ended (month), and how.
    pub ended: Option<(u32, Ending)>,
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
    pub land: Land,
    /// Relations between pairs of tribes (by id, smaller first): -1 hostile to +1 friendly.
    pub relations: HashMap<(u32, u32), f32>,
    /// Tribes founded this month, added once every tribe has been stepped.
    pub new_tribes: Vec<Tribe>,
    pub next_tribe_id: u32,
    /// Every tribe ever founded, in order of founding.
    pub lineage: Vec<Branch>,
    pub month: u32,
    pub stats: Stats,
    /// Scratch SimId -> position table, reused across stages to avoid
    /// rebuilding a hash map every month. Entries must be reset after use.
    pub index_scratch: Vec<u32>,
    /// Sums over this year's months of the share of adults hungry and well fed.
    year_hunger: (f32, f32),
}

impl World {
    pub fn new(cfg: Config, seed: u64) -> Self {
        let mut founders = Tribe::new(0, cfg.election);
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let land = Land::new(cfg.grid.max(1), cfg.capacity, &mut rng);
        let mut world = World {
            seed,
            rng,
            sims: Vec::new(),
            tribe: Tribe::new(u32::MAX, cfg.election),
            tribes: Vec::new(),
            land,
            relations: HashMap::new(),
            new_tribes: Vec::new(),
            next_tribe_id: 1,
            lineage: Vec::new(),
            month: 0,
            stats: Stats::default(),
            index_scratch: Vec::new(),
            year_hunger: (0.0, 0.0),
            cfg,
        };
        founders.language = Language::random(&mut world.rng);
        founders.customs = std::array::from_fn(|_| world.rng.gen_range(0.0..=1.0));
        founders.name = world.name_tribe(&founders.language);
        // Founders are named in their tribe's language, so it stands in as the active tribe.
        std::mem::swap(&mut world.tribe, &mut founders);
        for _ in 0..world.cfg.starting_population {
            let genome = Genome::founder(&mut world.rng);
            let id = world.add_sim(genome, None, None, ages::ADULT);
            world.tribe.members.push(id);
        }
        std::mem::swap(&mut world.tribe, &mut founders);
        // The founders settle the most fertile parcel and enough land around it
        // to feed themselves with room to spare.
        let start = (0..world.land.len()).max_by(|&a, &b| world.land.fertility[a].total_cmp(&world.land.fertility[b])).unwrap_or(0);
        world.claim(&mut founders, start);
        let wanted = world.cfg.starting_population as f32 * 1.5;
        while world.land.capacity_of(&founders.cells) < wanted {
            let Some(&next) = world.land.open_frontier(&founders.cells).first() else { break };
            world.claim(&mut founders, next);
        }
        founders.territory = world.land.capacity_of(&founders.cells);
        world.record_branch(&founders, None);
        world.tribes.push(founders);
        world
    }

    /// A new tribe name in `language`, unlike any tribe's now living.
    pub fn name_tribe(&mut self, language: &Language) -> String {
        for _ in 0..20 {
            let name = language.tribe_name(&mut self.rng);
            let taken = self.tribes.iter().chain(&self.new_tribes).chain([&self.tribe]).any(|t| t.name == name);
            if !taken {
                return name;
            }
        }
        language.tribe_name(&mut self.rng)
    }

    pub fn claim(&mut self, tribe: &mut Tribe, cell: usize) {
        self.land.owner[cell] = tribe.id;
        tribe.cells.push(cell);
    }

    pub fn relation(&self, a: u32, b: u32) -> f32 {
        self.relations.get(&(a.min(b), a.max(b))).copied().unwrap_or(0.0)
    }

    pub fn shift_relation(&mut self, a: u32, b: u32, delta: f32) {
        let r = self.relations.entry((a.min(b), a.max(b))).or_insert(0.0);
        *r = (*r + delta).clamp(-1.0, 1.0);
    }

    pub fn tribe_index(&self, id: u32) -> Option<usize> {
        self.tribes.iter().position(|t| t.id == id)
    }

    pub fn add_sim(&mut self, genome: Genome, mother: Option<SimId>, father: Option<SimId>, age: u32) -> SimId {
        let id = self.sims.len() as SimId;
        let parents: Vec<&Sim> = [mother, father].into_iter().flatten().map(|p| &self.sims[p as usize]).collect();
        let mut traits = genome.phenotype();
        let norms = culture::inherited(&parents, culture::of(&self.tribe), traits[Trait::Tradition], &mut self.rng);
        let female = self.rng.gen_bool(0.5);
        traits.express_sex(female);
        self.sims.push(Sim {
            id,
            name: self.tribe.language.person_name(female, &mut self.rng),
            sex: if female { Sex::Female } else { Sex::Male },
            traits,
            genome,
            mother,
            father,
            partner: None,
            wives: Vec::new(),
            patron: None,
            grievance: 0.0,
            prestige: 0.0,
            store: 0.0,
            debt: 0.0,
            credit: 0.5,
            bound_until: 0,
            settled_until: 0,
            knows: 0,
            tinkering: false,
            gift_partners: Vec::new(),
            norms,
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
        if self.month.is_multiple_of(12) {
            self.land.new_year(&mut self.rng);
        }
        for t in 0..self.tribes.len() {
            self.activate(t);
            self.tribe.territory = self.land.capacity_of(&self.tribe.cells);
            self.tribe.standing =
                crate::marriage::standing(self, &self.tribe.members, self.tribe.chief).into_iter().collect();
            politics::politics_stage(self);
            tech::tech_stage(self);
            food::food_stage(self);
            life::handle_deaths(self);
            life::reproduction_stage(self);
            life::mating_stage(self);
            life::aging_stage(self);
            life::handle_deaths(self);
            self.activate(t);
        }
        intertribal::intertribal_stage(self);
        tech::share_abroad(self);
        exchange::exchange_stage(self);
        let founded = std::mem::take(&mut self.new_tribes);
        for tribe in founded {
            self.settle(tribe);
        }
        self.remove_extinct_tribes();
        let adults: Vec<f32> = self.population().filter(|s| s.is_adult()).map(|s| s.starvation).collect();
        let n = adults.len().max(1) as f32;
        self.year_hunger.0 += adults.iter().filter(|&&x| x > 0.0).count() as f32 / n;
        self.year_hunger.1 += adults.iter().filter(|&&x| x <= -0.9).count() as f32 / n;
        self.month += 1;
    }

    /// A band that split off settles open land near its old home if there is
    /// any (migration); otherwise it carves its share out of the old territory.
    fn settle(&mut self, mut tribe: Tribe) {
        let Some((parent_id, wanted)) = tribe.founding.take() else {
            self.record_branch(&tribe, None);
            self.tribes.push(tribe);
            return;
        };
        self.record_branch(&tribe, Some(parent_id));
        let parent = self.tribe_index(parent_id);
        let near: Vec<usize> = parent.map(|p| self.tribes[p].cells.clone()).unwrap_or_default();
        let open = self.land.open_land_near(&near, wanted);
        if open.len() == wanted {
            self.stats.migrations += 1;
        }
        for &c in &open {
            self.claim(&mut tribe, c);
        }
        if let Some(p) = parent {
            // Carve the rest from the parent's parcels nearest the new band (or
            // from its edge), always leaving the parent at least one.
            while tribe.cells.len() < wanted && self.tribes[p].cells.len() > 1 {
                let parent_cells = &self.tribes[p].cells;
                let pick = parent_cells
                    .iter()
                    .position(|&c| self.land.neighbours(c).iter().any(|n| tribe.cells.contains(n)))
                    .or_else(|| {
                        parent_cells
                            .iter()
                            .position(|&c| self.land.neighbours(c).iter().any(|&n| self.land.owner[n] != parent_id))
                    })
                    .unwrap_or(0);
                let c = self.tribes[p].cells.swap_remove(pick);
                self.claim(&mut tribe, c);
            }
            self.relations.insert((parent_id.min(tribe.id), parent_id.max(tribe.id)), 0.0);
        }
        tribe.territory = self.land.capacity_of(&tribe.cells);
        self.tribes.push(tribe);
    }

    fn record_branch(&mut self, tribe: &Tribe, parent: Option<u32>) {
        self.lineage.push(Branch {
            id: tribe.id,
            name: tribe.name.clone(),
            parent,
            founded: self.month,
            founders: tribe.members.len(),
            peak: tribe.members.len(),
            ended: None,
        });
    }

    pub fn branch_mut(&mut self, id: u32) -> Option<&mut Branch> {
        // Ids are handed out in order, so the lineage is sorted by id.
        self.lineage.binary_search_by_key(&id, |b| b.id).ok().map(|i| &mut self.lineage[i])
    }

    /// An empty tribe's land returns to the wild, open to anyone.
    fn remove_extinct_tribes(&mut self) {
        let before = self.tribes.len();
        let month = self.month;
        for t in 0..self.tribes.len() {
            let (id, n) = (self.tribes[t].id, self.tribes[t].members.len());
            if let Some(b) = self.branch_mut(id) {
                b.peak = b.peak.max(n);
                if n == 0 && b.ended.is_none() {
                    b.ended = Some((month, Ending::DiedOut));
                }
            }
        }
        for t in self.tribes.iter().filter(|t| t.members.is_empty()) {
            for &c in &t.cells {
                self.land.owner[c] = NO_OWNER;
            }
        }
        let gone: Vec<u32> = self.tribes.iter().filter(|t| t.members.is_empty()).map(|t| t.id).collect();
        self.tribes.retain(|t| !t.members.is_empty());
        self.relations.retain(|(a, b), _| !gone.contains(a) && !gone.contains(b));
        self.stats.tribes_extinct += (before - self.tribes.len()) as u32;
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
        let adults: Vec<_> = self.population().filter(|s| s.is_adult()).collect();
        let techs = adults.iter().map(|s| s.knows.count_ones()).sum::<u32>() as f32 / adults.len().max(1) as f32;
        let (hungry, well_fed) = (self.year_hunger.0 / 12.0, self.year_hunger.1 / 12.0);
        let capacity: f32 = self.tribes.iter().map(|t| self.land.capacity_of(&t.cells)).sum();
        let crowding = n as f32 / capacity.max(1.0);
        let pops: Vec<f32> = self.tribes.iter().map(|t| self.tribe_population(t).count() as f32).collect();
        let weighted = |f: &dyn Fn(&Tribe) -> f32| {
            self.tribes.iter().zip(&pops).map(|(t, p)| f(t) * p).sum::<f32>() / pops.iter().sum::<f32>().max(1.0)
        };
        let customs = std::array::from_fn(|k| weighted(&|t| t.customs[k]));
        let mean_strength = |female: bool| {
            let xs: Vec<f32> = adults.iter().filter(|s| s.is_female() == female).map(|s| s.t(Trait::Strength)).collect();
            xs.iter().sum::<f32>() / xs.len().max(1) as f32
        };
        let strength_ratio = mean_strength(false) / mean_strength(true).max(1.0);
        let men: Vec<_> = adults.iter().filter(|s| !s.is_female()).collect();
        let married: Vec<_> = men.iter().filter(|s| s.partner.is_some()).collect();
        let polygynous_men = married.iter().filter(|s| !s.wives.is_empty()).count() as f32 / married.len().max(1) as f32;
        let unmarried_men = (men.len() - married.len()) as f32 / men.len().max(1) as f32;
        let largest = self.tribes.iter().max_by_key(|t| t.members.len());
        self.stats.yearly.push(YearSnapshot {
            year: self.month / 12,
            population: n,
            tribes: self.tribes.len(),
            food_store: self.tribes.iter().map(|t| t.food_store).sum(),
            policy: largest.map(|t| t.policy).unwrap_or(Policy::Merit),
            trait_means,
            techs,
            hungry,
            well_fed,
            crowding,
            customs,
            strength_ratio,
            polygynous_men,
            unmarried_men,
        });
        self.year_hunger = (0.0, 0.0);
    }

    /// Completed reigns plus those of sitting chiefs, counted as ending now.
    pub fn all_reigns(&self) -> Vec<u32> {
        let mut reigns = self.stats.reigns.clone();
        reigns.extend(self.tribes.iter().filter(|t| t.chief.is_some()).map(|t| self.month - t.chief_since));
        reigns
    }
}
