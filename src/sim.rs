//! Individual sims. All ages are in months.

use crate::maths::Maths;
use crate::money;
use crate::diet;
use crate::farm::Field;
use crate::physique;
use crate::genes::{Genome, Makeup, Trait, Traits};
use crate::tech::{self, Knowledge};
use crate::world::World;

/// Sims are stored in one `Vec` and referenced by index; ids are never reused.
pub type SimId = u32;

/// Food skill per unit of foraging effort. An adult of average skill (50)
/// puts in 3 units: several times what the land can give back per head, so
/// a tribe near its land's capacity is limited by the land, not by effort.
const EFFORT_PER_SKILL: f32 = 50.0 / 3.0;
/// Combat power lost at the edge of starvation.
const HUNGER_WEAKNESS: f32 = 0.5;

pub mod ages {
    /// Sims are created at conception and born at 9 months.
    pub const BIRTH: u32 = 9;
    pub const FORAGING: u32 = 69;
    pub const ADULT: u32 = 201;
    /// End of peak physical condition (35 years).
    pub const PEAK_END: u32 = 420;
    pub const MENOPAUSE: u32 = 561;
    /// Old-age mortality starts rising at 40 years.
    pub const SENESCENCE: u32 = 480;
    /// Physical decline reaches its floor at 60 years.
    pub const DECLINE_END: u32 = 720;
    /// Nobody lives past 90.
    pub const MAX: u32 = 1080;
    pub const GRIEF_MONTHS: u32 = 6;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sex {
    Female,
    Male,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeathCause {
    Starvation,
    ChildhoodStarvation,
    MotherDied,
    OldAge,
    Challenge,
    Childbirth,
    Raid,
    Massacre,
    Punishment,
    Violence,
    PoorFood,
    Sickness,
    Epidemic,
    MineAccident,
    Murder,
    Disaster,
    Drowned,
    /// Not dead for all anyone knows, but gone beyond the sea (see `offmap`). Counted there.
    Departed,
    /// Struck down by a god (see `god`).
    Struck,
    /// A newborn its mother couldn't raise (see `families`).
    Exposed,
    /// Killed to go with a ruler into death (see `sacrifice`).
    Sacrificed,
    /// Killed by those who blamed them for a death or a loss, as a witch (see `witchcraft`).
    Witch,
}

impl DeathCause {
    pub const COUNT: usize = 22;
    pub const ALL: [DeathCause; DeathCause::COUNT] = [
        DeathCause::Starvation,
        DeathCause::ChildhoodStarvation,
        DeathCause::MotherDied,
        DeathCause::OldAge,
        DeathCause::Challenge,
        DeathCause::Childbirth,
        DeathCause::Raid,
        DeathCause::Massacre,
        DeathCause::Punishment,
        DeathCause::Violence,
        DeathCause::PoorFood,
        DeathCause::Sickness,
        DeathCause::Epidemic,
        DeathCause::MineAccident,
        DeathCause::Murder,
        DeathCause::Disaster,
        DeathCause::Drowned,
        DeathCause::Departed,
        DeathCause::Struck,
        DeathCause::Exposed,
        DeathCause::Sacrificed,
        DeathCause::Witch,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DeathCause::Starvation => "Deaths by starvation",
            DeathCause::ChildhoodStarvation => "Deaths by starvation in childhood",
            DeathCause::MotherDied => "Deaths caused by death of mother (unborn)",
            DeathCause::OldAge => "Deaths from old age",
            DeathCause::Challenge => "Deaths in leadership challenges",
            DeathCause::Childbirth => "Deaths in childbirth",
            DeathCause::Raid => "Deaths in raids and wars",
            DeathCause::Massacre => "Killed after defeat",
            DeathCause::Punishment => "Punished to death",
            DeathCause::Violence => "Killed over a grudge",
            DeathCause::PoorFood => "Small children weakened by poor food",
            DeathCause::Sickness => "Deaths of everyday sickness",
            DeathCause::Epidemic => "Deaths in epidemics",
            DeathCause::MineAccident => "Killed in mine collapses",
            DeathCause::Murder => "Murdered for gain",
            DeathCause::Disaster => "Killed by floods, fires and earthquakes",
            DeathCause::Drowned => "Drowned at sea",
            DeathCause::Departed => "Gone beyond the sea",
            DeathCause::Struck => "Struck down by a god",
            DeathCause::Exposed => "Newborns not raised",
            DeathCause::Sacrificed => "Killed to follow a ruler into death",
            DeathCause::Witch => "Killed as witches",
        }
    }
}

/// A heavy war artifact being worked on in free time, and for whom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Project {
    pub artifact: tech::Artifact,
    pub progress: f32,
    /// Who gets the finished item.
    pub recipient: SimId,
    /// The patron paying for it, or none if the builder is making it for themself.
    pub payer: Option<SimId>,
}

#[derive(Clone, Debug)]
pub struct Sim {
    pub id: SimId,
    pub name: String,
    pub sex: Sex,
    pub genome: Genome,
    pub traits: Traits,
    /// Whether each copy of the gene for drinking milk as an adult works (see `genes::digests_milk`).
    pub lactase: [bool; 2],
    /// The climate it is made for, its endurance, and how sparing it is with food.
    pub makeup: Makeup,
    pub mother: Option<SimId>,
    pub father: Option<SimId>,
    /// A woman's husband; a man's first wife.
    pub partner: Option<SimId>,
    /// A man's other wives, where custom allows more than one (see `marriage`).
    pub wives: Vec<SimId>,
    /// The sim this one follows: gets food and protection, gives loyalty.
    pub patron: Option<SimId>,
    /// The parcel this sim camps on, and the share of this month lost moving
    /// (see `camp`).
    /// Food this sim had this month.
    pub ate: f32,
    pub camp: usize,
    pub moving: f32,
    /// How much of the chief's word this sim's camp has lately set aside.
    pub defied: f32,
    /// Discontent of this sim and their following with the one above them: their
    /// patron's network, or the chief if they are independent (see `lieutenants`).
    pub grievance: f32,
    /// How much help the present patron has given lately.
    pub gratitude: f32,
    /// Share of the tribute the chief asks for that this head hands over.
    pub pays: f32,
    /// Food per person taken from this head's network last month as tribute,
    /// beyond what the chief gave back. With `fair_tribute`, the share that was of what they
    /// brought in, times what they eat.
    pub taken: f32,
    /// Food this sim's patron took from them last month as dues, beyond what
    /// the patron gave back.
    pub patron_taken: f32,
    /// Standing from holding power or wealth for long, 0 to 1, part of which
    /// passes to children (see `specialists`).
    pub rank: f32,
    /// What this sim does for a living instead of finding food, the share of
    /// the month it takes, who feeds them for it, and jobs done this month.
    pub role: Option<crate::specialists::Role>,
    pub service: f32,
    pub retainer_of: Option<SimId>,
    pub jobs: u8,
    /// Share of this month a smith gave to heavy work.
    pub crafted: f32,
    /// Standing earned by giving food away and feeding others. Decays slowly.
    pub prestige: f32,
    /// The mutual food store of the network this sim leads, if any.
    pub store: f32,
    /// Coins of their own, worth so many months of food. They don't go off, and
    /// nobody can eat them (see `guilds`).
    pub coin: f32,
    /// What else they were paid in, and what they expect others to take (see `money`).
    pub purse: money::Purse,
    /// Food borrowed from the network store and not yet repaid.
    pub debt: f32,
    /// How far the network trusts this sim to repay (0..1).
    pub credit: f32,
    /// How bad this sim's name is, 0 to 1: grows with convictions, just or
    /// not, and is slowly forgotten (see `crime`).
    pub infamy: f32,
    /// Thefts committed, and convictions, over a lifetime.
    pub thefts: u16,
    pub convictions: u16,
    /// People this sim would hurt for what they did, and attacks made on such
    /// people (see `violence`).
    pub grudges: Vec<crate::violence::Grudge>,
    /// How hard it is for them to leave a game alone, 0 to 1; what they owe from
    /// one; and whether they live by selling their company (see `vice`).
    pub habit: f32,
    pub marker: Option<crate::vice::Marker>,
    pub sells_company: bool,
    /// How hard they drink, 0 to 1 (see `taverns`).
    pub thirst: f32,
    /// Beer they have in jars, in months of the grain that went into it.
    pub beer: f32,
    /// The crew they steal with, by its place in `World::crews`.
    pub crew: Option<u32>,
    /// When they last did a job with it.
    pub last_job: u32,
    /// The warband they are sworn to, by its place in `World::warbands`; the
    /// renown they have won by fighting, which fades slowly; and the battles
    /// they have come through (see `warbands`).
    pub warband: Option<u32>,
    pub glory: f32,
    pub battles: u16,
    /// The guild, order or merchant house they belong to, by its place in
    /// `World::guilds`.
    pub guild: Option<u32>,
    /// The noble house they belong to, by its place in `World::noble_houses`
    /// (see `nobility`).
    pub noble_house: Option<u32>,
    /// The gang they pay to be left alone (see `bosses`).
    pub protector: Option<u32>,
    pub attacks: u16,
    /// People killed, by hand or by order.
    pub kills: u16,
    /// The tribe they last lived in.
    pub tribe: u32,
    /// Hurt by a beating, and slower at work, until this month.
    pub beaten_until: u32,
    /// Ill, and good for little, until this month; the sickness they can pass
    /// on now, and those they have had (see `disease`).
    pub ill_until: u32,
    pub sick: Option<u16>,
    pub immune: Vec<u16>,
    /// A captive is bound to their captor as a client until this month.
    pub bound_until: u32,
    /// The adult and tribe a captive was taken from, for ransoms.
    pub captured_from: Option<(SimId, u32)>,
    /// What binds them to whoever holds them, if anything (see `bondage`);
    /// `bound_until` and `patron` follow it.
    pub bond: Option<crate::bondage::Bond>,
    /// How many slaves they own, as of the end of last month.
    pub holds: u16,
    /// The man who owns her and keeps her as a concubine; and those he keeps.
    /// They are apart from `partner` and `wives`.
    pub concubine_of: Option<SimId>,
    pub concubines: Vec<SimId>,
    /// Newcomers to a tribe stay put at least until this month.
    pub settled_until: u32,
    /// Techniques this sim knows (see `tech`).
    pub knows: Knowledge,
    /// Things this sim holds, counted by artifact (see `tech::Artifact`).
    pub goods: [u8; tech::Artifact::COUNT],
    /// Wool in store, in garments.
    pub wool: f32,
    /// Spending part of this month tinkering or crafting instead of foraging.
    pub tinkering: bool,
    /// Share of this month spent working fields (see `farm`).
    pub farming: f32,
    /// Share of this month spent looking after a herd (see `herds`).
    pub herding: f32,
    /// Share of this month spent down a mine or at the salt pans, and until when
    /// that weighs on someone who is made to (see `mining`).
    pub mining: f32,
    pub mined_until: u32,
    /// Share of this month left free after foraging and farming (see `rest`).
    pub free_time: f32,
    /// How good they are at each kind of work, 0..1 (see `skills`; for fighting, `rest`).
    pub skills: crate::skills::Skills,
    /// Goods they have made.
    pub made: u16,
    /// In-progress heavy war artifact (see `rest`, `tech`).
    pub project: Option<Project>,
    /// Fields this sim's household works, and the grain they brought in.
    pub fields: Vec<Field>,
    pub grain: f32,
    /// Animals this sim's household keeps.
    pub herd: crate::herds::Herd,
    /// How good that grain is as seed: people an average plot of it feeds.
    pub seed: f32,
    /// How good their seed of tubers and pulses is, 0 without any, and what shares of
    /// their grain are really those (see `crops`).
    pub strains: [f32; crate::crops::KINDS - 1],
    pub larder: [f32; crate::crops::KINDS - 1],
    /// How well they remember a blight, 0 to 1.
    pub blighted: f32,
    /// What a full month of foraging has brought this sim lately.
    pub foraged: f32,
    /// What foraging did bring in, rest and watch included: what time in the
    /// fields takes away.
    pub brought: f32,
    /// How rich in protein and fat the food they forage is, and that in the
    /// store they keep; and their own diet, over a couple of years (see `diet`).
    pub wild_fare: f32,
    pub store_fare: f32,
    pub diet: f32,
    /// How well they grew on what they ate as a child, 0 to 1.
    pub stature: f32,
    /// Share of their household's food from each source this past year, and
    /// the way of life that makes.
    pub sources: [f32; crate::diet::SOURCES],
    pub way: u8,
    /// This sim's own views of the customs (see `culture`).
    pub norms: crate::culture::Customs,
    /// How far their own mind takes them from what those around them hold (see `distinct`).
    pub bent: crate::culture::Customs,
    /// The faith they hold, by its number, or 0 for none (see `belief`).
    pub faith: u32,
    /// Whom else they worship, with the share of their devotion each has, and the god they last asked for help until
    /// they know what came of it (see `pantheon`).
    pub others: crate::pantheon::Others,
    pub vow: Option<crate::pantheon::Vow>,
    /// Their mother tongue: an index into `names::FAMILIES` (see `tongue`).
    pub tongue: u8,
    /// Share of this sim's ancestry from each founding tribe.
    pub ancestry: [f32; crate::world::MAX_FOUNDING_TRIBES],
    /// Gift-exchange partners in other tribes, called on in hard times.
    pub gift_partners: Vec<crate::exchange::Gift>,
    pub children: Vec<SimId>,
    /// Who fathered this sim, whoever takes them for his, and whom they are seeing
    /// besides their husband or wife, since when (see `affairs`).
    pub sire: Option<SimId>,
    pub lover: Option<(SimId, u32)>,
    /// Pits they keep food in, or left some in, and how much the pots around it hold
    /// (see `pits`).
    pub pits: Vec<crate::pits::Pit>,
    pub pots: f32,
    /// Houses they own, whose they live in, and how well it shelters them this month, from
    /// 0 for no roof at all to 1 (see `homes`).
    pub homes: Vec<crate::homes::Home>,
    pub hearth: Option<SimId>,
    pub roof: f32,
    /// The ditches or terraces their household is working on (see `earthworks`).
    pub digs: Option<(u32, crate::earthworks::Work)>,
    /// Food in cheese they have put by, their trees, and the parcel their household is
    /// planting more on, with whose they will be (see `better_farming`).
    pub cheese: f32,
    /// Bolts of cloth they have to sell, plain and dyed, and the finery they wear (see
    /// `cloth`).
    pub cloth: [f32; 2],
    pub finery: f32,
    pub grove: Option<crate::better_farming::Grove>,
    pub plants: Option<(u32, SimId)>,
    /// Share of their usual foraging someone pregnant, nursing or beaten
    /// manages this month (see `life::set_labour`); 1 for everyone else.
    pub labour: f32,
    /// Keep the reason from the day labour was reckoned, even if the illness has since ended.
    pub sits_out: bool,
    pub(crate) resting: Option<crate::life::Rest>,
    /// The unborn child she is carrying, if any.
    pub carrying: Option<SimId>,
    pub age: u32,
    pub alive: bool,
    pub death: Option<DeathCause>,
    /// The month they died in.
    pub died: u32,
    /// Positive = food debt; dies above `starvation_limit()`. Negative (down to -1) = reserves.
    pub starvation: f32,
    pub grieving_until: u32,
}

impl Sim {
    pub fn is_female(&self) -> bool {
        self.sex == Sex::Female
    }

    pub fn is_born(&self) -> bool {
        self.age >= ages::BIRTH
    }

    pub fn is_adult(&self) -> bool {
        self.age >= ages::ADULT
    }

    pub fn is_bound(&self, month: u32) -> bool {
        month < self.bound_until
    }

    pub fn is_grieving(&self, month: u32) -> bool {
        month < self.grieving_until
    }

    pub fn t(&self, t: Trait) -> f32 {
        self.traits[t]
    }

    /// Foraging effort this month, before known techniques: intelligence (knowing
    /// the land and what it offers), with
    /// strength and dexterity helping with hunting (0.85x to 1.15x). A month
    /// spent tinkering takes from it, and so do late pregnancy and nursing. How much food it brings in depends on
    /// the land and on everyone else foraging it (see `food::food_stage`).
    /// `hunting_weight` scales how much hunting counts: more for men and less
    /// for women where work is divided by sex (see `culture::hunting_weight`).
    pub fn effort(&self, hunting_weight: f32) -> f32 {
        let hunting = 1.0 + hunting_weight * (0.3 * (self.t(Trait::Strength) + self.t(Trait::Dexterity)) / 200.0 - 0.15);
        let time = if self.tinkering { 1.0 - tech::TINKER_TIME } else { 1.0 };
        let time = time * (1.0 - self.away());
        let skill = self.t(Trait::Intelligence) / EFFORT_PER_SKILL * hunting * time * self.labour;
        if self.age < ages::FORAGING {
            0.0
        } else if self.age < ages::ADULT {
            skill * (self.age - ages::FORAGING) as f32 / (ages::ADULT - ages::FORAGING) as f32
        } else {
            skill
        }
    }

    /// Share of this month taken up by fields, herds and mines, or a specialist's work.
    pub fn away(&self) -> f32 {
        self.farming + self.herding + self.service + self.mining
    }

    /// Share of an adult's full working month this sim can forage: less for
    /// children, and for anyone taken up by fields, a herd, tinkering or a baby.
    pub fn working_month(&self) -> f32 {
        let grown = self.age.saturating_sub(ages::FORAGING) as f32 / (ages::ADULT - ages::FORAGING) as f32;
        grown.min(1.0) * self.spare_time() * (1.0 - self.away())
    }

    /// Remember what foraging brings, as running averages of about a year:
    /// `full` is what a month without rest or watch would have, `brought` what
    /// did come in. Both are what a month out of the fields would bring.
    pub fn note_foraged(&mut self, full: f32, brought: f32) {
        let out = (1.0 - self.away()).max(0.25);
        for (average, amount) in [(&mut self.foraged, full), (&mut self.brought, brought)] {
            let amount = amount / out;
            *average = if *average == 0.0 { amount } else { *average + (amount - *average) / 12.0 };
        }
    }

    /// Share of a month's work this sim can put into fields, after tinkering
    /// and looking after a baby.
    pub fn spare_time(&self) -> f32 {
        self.labour * if self.tinkering { 1.0 - tech::TINKER_TIME } else { 1.0 }
    }

    /// The part of that time a specialist's work, or a mine, leaves for fields and herds.
    pub fn home_time(&self) -> f32 {
        self.spare_time() * (1.0 - self.service) * (1.0 - self.mining)
    }

    /// Physical condition multiplier: grows through childhood, peaks, then declines.
    /// Old chiefs get weaker, which is what makes them vulnerable to challengers.
    pub fn condition(&self) -> f32 {
        if self.age < ages::ADULT {
            self.age as f32 / ages::ADULT as f32
        } else if self.age <= ages::PEAK_END {
            1.0
        } else {
            let decline = (self.age - ages::PEAK_END) as f32 / (ages::DECLINE_END - ages::PEAK_END) as f32;
            1.0 - 0.6 * decline.min(1.0)
        }
    }

    /// Bigger, tougher bodies burn more food: 0.8x to 1.2x base hunger, and less
    /// for those who grew up small on poor food, and for sparing bodies.
    pub fn metabolism(&self) -> f32 {
        (0.8 + 0.4 * (self.t(Trait::Strength) + self.t(Trait::Constitution)) / 200.0) * diet::appetite(self) * physique::burns(self)
    }

    /// Food debt a sim survives: 2 to 4 months of food, by constitution, and
    /// less for those who live on poor food. Some bodies store fat better than others.
    pub fn starvation_limit(&self) -> f32 {
        (2.0 + 2.0 * self.t(Trait::Constitution) / 100.0) * diet::fat(self) * physique::fat(self)
    }

    /// Monthly chance of dying of old age. Rises exponentially from 40,
    /// lowered by constitution and raised by fertility: a fertile body ages
    /// faster (antagonistic pleiotropy).
    pub fn old_age_risk(&self) -> f64 {
        if self.age >= ages::MAX {
            return 1.0;
        }
        if self.age < ages::SENESCENCE {
            return 0.0;
        }
        let years_past = (self.age - ages::SENESCENCE) as f64 / 12.0;
        let frailty = 1.5 - self.t(Trait::Constitution) as f64 / 100.0;
        let fertility_cost = 0.75 + 0.5 * self.t(Trait::Fertility) as f64 / 100.0;
        (0.0005 * (years_past / 5.0).e_to() * frailty * fertility_cost * diet::frailty(self)).min(1.0)
    }

    /// Chance of dying while giving birth, lowered by constitution.
    pub fn childbirth_risk(&self) -> f64 {
        0.02 * (1.5 - self.t(Trait::Constitution) as f64 / 100.0) * diet::frailty(self)
    }

    pub fn combat_stat(&self, t: Trait) -> f32 {
        self.t(t) * self.condition()
    }

    pub fn combat_power(&self, world: &World) -> f32 {
        let power = (self.combat_stat(Trait::Strength) + self.combat_stat(Trait::Dexterity) + self.combat_stat(Trait::Constitution))
            * tech::combat_bonus(world, self.knows, &self.goods)
            * (1.0 + crate::rest::TRAIN_BONUS * self.skills[crate::skills::FIGHTING])
            * self.fed()
            * diet::build(self);
        if crate::ravages::on(world) && world.month < self.ill_until { 0.80 * power } else { power }
    }

    /// A hungry body is a weak one: down to half strength at the edge of starvation.
    pub fn fed(&self) -> f32 {
        1.0 - HUNGER_WEAKNESS * (self.starvation / self.starvation_limit()).clamp(0.0, 1.0)
    }
}

/// Monthly food need by age, before pregnancy.
pub fn base_hunger(age: u32) -> f32 {
    if age < ages::ADULT {
        0.1 + age as f32 * 0.0045
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    fn test_sim(rng: &mut ChaCha8Rng) -> Sim {
        let genome = Genome::founder(rng);
        Sim {
            id: 0,
            name: "Test".into(),
            sex: Sex::Male,
            traits: genome.phenotype(),
            lactase: [false; 2],
            makeup: Makeup::default(),
            genome,
            mother: None,
            father: None,
            partner: None,
            wives: Vec::new(),
            patron: None,
            grievance: 0.0,
            gratitude: 0.0,
            pays: 1.0,
            camp: crate::camp::NO_CAMP,
            moving: 0.0,
            ate: 0.0,
            defied: 0.0,
            taken: 0.0,
            patron_taken: 0.0,
            rank: 0.0,
            role: None,
            service: 0.0,
            retainer_of: None,
            jobs: 0,
            crafted: 0.0,
            prestige: 0.0,
            store: 0.0,
            coin: 0.0,
            purse: Default::default(),
            debt: 0.0,
            credit: 0.5,
            infamy: 0.0,
            thefts: 0,
            convictions: 0,
            grudges: Vec::new(),
            crew: None,
            last_job: 0,
            warband: None,
            guild: None,
            noble_house: None,
            glory: 0.0,
            battles: 0,
            protector: None,
            attacks: 0,
            kills: 0,
            tribe: 0,
            beaten_until: 0,
            ill_until: 0,
            sick: None,
            immune: Vec::new(),
            bound_until: 0,
            captured_from: None,
            bond: None,
            holds: 0,
            concubine_of: None,
            concubines: Vec::new(),
            settled_until: 0,
            knows: 0,
            goods: [0; tech::Artifact::COUNT],
            wool: 0.0,
            tinkering: false,
            farming: 0.0,
            herding: 0.0,
            mining: 0.0,
            mined_until: 0,
            free_time: 0.0,
            skills: [0.0; crate::skills::COUNT],
            made: 0,
            habit: 0.0,
            marker: None,
            sells_company: false,
            thirst: 0.0,
            beer: 0.0,
            project: None,
            fields: Vec::new(),
            grain: 0.0,
            herd: [0.0; crate::herds::SPECIES],
            seed: 0.0,
            foraged: 0.0,
            brought: 0.0,
            wild_fare: crate::diet::ENOUGH,
            store_fare: crate::diet::ENOUGH,
            diet: 1.0,
            stature: 1.0,
            sources: [0.0; crate::diet::SOURCES],
            way: 0,
            labour: 1.0,
            sits_out: false,
            resting: None,
            gift_partners: Vec::new(),
            norms: Default::default(),
            bent: Default::default(),
            faith: 0,
            others: Default::default(),
            vow: None,
            tongue: 0,
            ancestry: Default::default(),
            children: vec![],
            lover: None,
            strains: Default::default(),
            larder: Default::default(),
            blighted: 0.0,
            pits: Vec::new(),
            pots: 0.0,
            homes: Vec::new(),
            hearth: None,
            roof: 0.0,
            digs: None,
            cheese: 0.0,
            cloth: [0.0; 2],
            finery: 0.0,
            grove: None,
            plants: None,
            sire: None,
            carrying: None,
            age: ages::ADULT,
            alive: true,
            death: None,
            died: 0,
            starvation: 0.0,
            grieving_until: 0,
        }
    }

    #[test]
    fn old_age_risk_rises_with_age_and_falls_with_constitution() {
        let mut rng = ChaCha8Rng::seed_from_u64(2);
        let mut sims: Vec<Sim> = (0..200).map(|_| test_sim(&mut rng)).collect();
        sims.sort_by(|a, b| a.t(Trait::Constitution).total_cmp(&b.t(Trait::Constitution)));
        let mut frail = sims[0].clone();
        for age in [ages::SENESCENCE - 1, ages::SENESCENCE + 60, ages::SENESCENCE + 240] {
            frail.age = age;
            let risk = frail.old_age_risk();
            frail.age = age + 12;
            assert!(frail.old_age_risk() >= risk);
        }
        frail.age = ages::MAX;
        assert_eq!(frail.old_age_risk(), 1.0);
        let (a, b) = (&sims[0], &sims[199]);
        let at = |s: &Sim| {
            let mut s = s.clone();
            s.age = ages::SENESCENCE + 120;
            s.old_age_risk() / (0.75 + 0.5 * s.t(Trait::Fertility) as f64 / 100.0)
        };
        assert!(at(a) > at(b), "low constitution should age faster");
    }

    #[test]
    fn metabolism_stays_within_bounds() {
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        for _ in 0..1000 {
            let genome = Genome::founder(&mut rng);
            let sim = Sim {
                id: 0,
                name: "Test".into(),
                sex: Sex::Male,
                traits: genome.phenotype(),
                lactase: [false; 2],
                makeup: Makeup::default(),
                genome,
                mother: None,
                father: None,
                partner: None,
                wives: Vec::new(),
                patron: None,
                grievance: 0.0,
                gratitude: 0.0,
                pays: 1.0,
                camp: crate::camp::NO_CAMP,
                moving: 0.0,
                ate: 0.0,
                defied: 0.0,
                taken: 0.0,
                patron_taken: 0.0,
                rank: 0.0,
                role: None,
                service: 0.0,
                retainer_of: None,
                jobs: 0,
                crafted: 0.0,
                    prestige: 0.0,
                store: 0.0,
                coin: 0.0,
                purse: Default::default(),
                debt: 0.0,
                credit: 0.5,
                infamy: 0.0,
                thefts: 0,
                convictions: 0,
            grudges: Vec::new(),
            crew: None,
            last_job: 0,
            warband: None,
            guild: None,
            noble_house: None,
            glory: 0.0,
            battles: 0,
            protector: None,
            attacks: 0,
            kills: 0,
            tribe: 0,
                beaten_until: 0,
            ill_until: 0,
            sick: None,
            immune: Vec::new(),
                bound_until: 0,
                captured_from: None,
                bond: None,
            holds: 0,
                concubine_of: None,
                concubines: Vec::new(),
                settled_until: 0,
            knows: 0,
            goods: [0; tech::Artifact::COUNT],
            wool: 0.0,
            tinkering: false,
            farming: 0.0,
            herding: 0.0,
            mining: 0.0,
            mined_until: 0,
            free_time: 0.0,
            skills: [0.0; crate::skills::COUNT],
            made: 0,
            habit: 0.0,
            marker: None,
            sells_company: false,
            thirst: 0.0,
            beer: 0.0,
            project: None,
            fields: Vec::new(),
            grain: 0.0,
            herd: [0.0; crate::herds::SPECIES],
            seed: 0.0,
            foraged: 0.0,
            brought: 0.0,
            wild_fare: crate::diet::ENOUGH,
            store_fare: crate::diet::ENOUGH,
            diet: 1.0,
            stature: 1.0,
            sources: [0.0; crate::diet::SOURCES],
            way: 0,
            labour: 1.0,
            sits_out: false,
            resting: None,
            gift_partners: Vec::new(),
            norms: Default::default(),
            bent: Default::default(),
            faith: 0,
            others: Default::default(),
            vow: None,
            tongue: 0,
            ancestry: Default::default(),
                children: vec![],
            lover: None,
            strains: Default::default(),
            larder: Default::default(),
            blighted: 0.0,
            pits: Vec::new(),
            pots: 0.0,
            homes: Vec::new(),
            hearth: None,
            roof: 0.0,
            digs: None,
            cheese: 0.0,
            cloth: [0.0; 2],
            finery: 0.0,
            grove: None,
            plants: None,
            sire: None,
                carrying: None,
                age: ages::ADULT,
                alive: true,
                death: None,
            died: 0,
                starvation: 0.0,
                grieving_until: 0,
            };
            let m = sim.metabolism();
            assert!((0.8..=1.2).contains(&m), "metabolism {m}");
        }
    }
}
