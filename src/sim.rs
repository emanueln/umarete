//! Individual sims. All ages are in months.

use crate::genes::{Genome, Trait, Traits};

/// Sims are stored in one `Vec` and referenced by index; ids are never reused.
pub type SimId = u32;

pub mod ages {
    /// Sims are created at conception and born at 9 months.
    pub const BIRTH: u32 = 9;
    pub const FORAGING: u32 = 69;
    pub const ADULT: u32 = 201;
    /// End of peak physical condition (35 years).
    pub const PEAK_END: u32 = 420;
    pub const MENOPAUSE: u32 = 561;
    pub const MAX: u32 = 720;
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
}

impl DeathCause {
    pub const COUNT: usize = 5;
    pub const ALL: [DeathCause; DeathCause::COUNT] = [
        DeathCause::Starvation,
        DeathCause::ChildhoodStarvation,
        DeathCause::MotherDied,
        DeathCause::OldAge,
        DeathCause::Challenge,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DeathCause::Starvation => "Deaths by starvation",
            DeathCause::ChildhoodStarvation => "Deaths by starvation in childhood",
            DeathCause::MotherDied => "Deaths caused by death of mother (unborn)",
            DeathCause::OldAge => "Deaths from old age",
            DeathCause::Challenge => "Deaths in leadership challenges",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Sim {
    pub id: SimId,
    pub name: &'static str,
    pub sex: Sex,
    pub genome: Genome,
    pub traits: Traits,
    pub mother: Option<SimId>,
    pub father: Option<SimId>,
    pub partner: Option<SimId>,
    pub children: Vec<SimId>,
    /// The unborn child she is carrying, if any.
    pub carrying: Option<SimId>,
    pub age: u32,
    pub alive: bool,
    pub death: Option<DeathCause>,
    /// Positive = food debt; dies above 3. Negative (down to -1) = reserves.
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

    pub fn is_grieving(&self, month: u32) -> bool {
        month < self.grieving_until
    }

    pub fn t(&self, t: Trait) -> f32 {
        self.traits[t]
    }

    /// Food gathered this month. `difficulty` rises as the tribe outgrows the biome.
    pub fn production(&self, difficulty: f32) -> f32 {
        let skill = self.t(Trait::FoodSkill) / difficulty;
        if self.age < ages::FORAGING {
            0.0
        } else if self.age < ages::ADULT {
            skill * (self.age - ages::FORAGING) as f32 / (ages::ADULT - ages::FORAGING) as f32
        } else {
            skill
        }
    }

    /// Physical condition multiplier: grows through childhood, peaks, then declines.
    /// Old chiefs get weaker, which is what makes them vulnerable to challengers.
    pub fn condition(&self) -> f32 {
        if self.age < ages::ADULT {
            self.age as f32 / ages::ADULT as f32
        } else if self.age <= ages::PEAK_END {
            1.0
        } else {
            let decline = (self.age - ages::PEAK_END) as f32 / (ages::MAX - ages::PEAK_END) as f32;
            1.0 - 0.6 * decline
        }
    }

    /// Bigger, tougher bodies burn more food: 0.8x to 1.2x base hunger.
    pub fn metabolism(&self) -> f32 {
        0.8 + 0.4 * (self.t(Trait::Strength) + self.t(Trait::Constitution)) / 200.0
    }

    pub fn combat_stat(&self, t: Trait) -> f32 {
        self.t(t) * self.condition()
    }

    pub fn combat_power(&self) -> f32 {
        self.combat_stat(Trait::Strength) + self.combat_stat(Trait::Dexterity) + self.combat_stat(Trait::Constitution)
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

    #[test]
    fn metabolism_stays_within_bounds() {
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        for _ in 0..1000 {
            let genome = Genome::founder(&mut rng);
            let sim = Sim {
                id: 0,
                name: "Test",
                sex: Sex::Male,
                traits: genome.phenotype(),
                genome,
                mother: None,
                father: None,
                partner: None,
                children: vec![],
                carrying: None,
                age: ages::ADULT,
                alive: true,
                death: None,
                starvation: 0.0,
                grieving_until: 0,
            };
            let m = sim.metabolism();
            assert!((0.8..=1.2).contains(&m), "metabolism {m}");
        }
    }
}
