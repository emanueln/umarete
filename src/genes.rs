//! Mendelian genetics.
//!
//! Each trait is controlled by `LOCI` genes, and every sim carries two alleles
//! per gene (one from each parent). The trait value is the sum of all alleles,
//! scaled to 0..=100. Because a child inherits one *random* allele per gene from
//! each parent (instead of the average of the parents, as the 2019 Python
//! version did), variation is preserved across generations and selection has
//! something to act on.

use rand::Rng;
use std::ops::Index;

pub const LOCI: usize = 4;
/// Max value of one allele. 2 alleles * LOCI * ALLELE_MAX / 10 = 100.
pub const ALLELE_MAX: u8 = 125;
/// How far a single mutation can move one allele.
const MUTATION_STEP: i16 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trait {
    /// Learning, lore and reckoning. How often one tries for something new is
    /// `Inventiveness`; both bear on whether it works (see `tech::invention_chance`).
    Intelligence,
    Attractiveness,
    Libido,
    Strength,
    Dexterity,
    Constitution,
    Ambition,
    Generosity,
    Loyalty,
    ParentalInvestment,
    Fertility,
    KinPreference,
    Inventiveness,
    /// How closely one's views keep to one's parents' (see `culture::inherited`).
    Tradition,
    /// Expressed only in men: added strength (see `Traits::express_sex`).
    Dimorphism,
}

impl Trait {
    pub const COUNT: usize = 15;
    pub const ALL: [Trait; Trait::COUNT] = [
        Trait::Intelligence,
        Trait::Attractiveness,
        Trait::Libido,
        Trait::Strength,
        Trait::Dexterity,
        Trait::Constitution,
        Trait::Ambition,
        Trait::Generosity,
        Trait::Loyalty,
        Trait::ParentalInvestment,
        Trait::Fertility,
        Trait::KinPreference,
        Trait::Inventiveness,
        Trait::Tradition,
        Trait::Dimorphism,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Trait::Intelligence => "intelligence",
            Trait::Attractiveness => "attractiveness",
            Trait::Libido => "libido",
            Trait::Strength => "strength",
            Trait::Dexterity => "dexterity",
            Trait::Constitution => "constitution",
            Trait::Ambition => "ambition",
            Trait::Generosity => "generosity",
            Trait::Loyalty => "loyalty",
            Trait::ParentalInvestment => "parental_investment",
            Trait::Fertility => "fertility",
            Trait::KinPreference => "kin_preference",
            Trait::Inventiveness => "inventiveness",
            Trait::Tradition => "tradition",
            Trait::Dimorphism => "dimorphism",
        }
    }
}

/// Expressed trait values (0..=100), cached from the genome at conception.
#[derive(Clone, Copy, Debug)]
pub struct Traits([f32; Trait::COUNT]);

#[cfg(test)]
impl Traits {
    pub fn set(&mut self, t: Trait, value: f32) {
        self.0[t as usize] = value;
    }
}

/// Strength a man gains per point of dimorphism.
const DIMORPHISM_STRENGTH: f32 = 0.4;
/// Ceiling of an expressed trait boosted by sex.
const EXPRESSED_MAX: f32 = 150.0;

impl Traits {
    /// Sex-limited expression: in men, dimorphism genes add to strength.
    /// Women carry and pass on those genes without expressing them.
    pub fn express_sex(&mut self, female: bool) {
        if !female {
            let s = Trait::Strength as usize;
            self.0[s] = (self.0[s] + DIMORPHISM_STRENGTH * self.0[Trait::Dimorphism as usize]).min(EXPRESSED_MAX);
        }
    }
}

impl Index<Trait> for Traits {
    type Output = f32;
    fn index(&self, t: Trait) -> &f32 {
        &self.0[t as usize]
    }
}

#[derive(Clone, Debug)]
pub struct Genome {
    alleles: [[[u8; 2]; LOCI]; Trait::COUNT],
}

impl Genome {
    /// A founder genome. Founders are drawn with a wide spread (like the
    /// original uniform 1..=100), by picking a target value per trait and
    /// scattering the alleles around it.
    pub fn founder(rng: &mut impl Rng) -> Self {
        let mut alleles = [[[0u8; 2]; LOCI]; Trait::COUNT];
        for (t, trait_alleles) in alleles.iter_mut().enumerate() {
            // Humans were already a dimorphic species: founders' men start
            // markedly stronger. Every other trait starts anywhere.
            let target = if t == Trait::Dimorphism as usize {
                rng.gen_range(45.0..=75.0f32) * 1.25
            } else {
                rng.gen_range(1.0..=100.0f32) * 1.25
            };
            for locus in trait_alleles.iter_mut() {
                for allele in locus.iter_mut() {
                    let v = target + rng.gen_range(-15.0..=15.0f32);
                    *allele = v.clamp(0.0, ALLELE_MAX as f32) as u8;
                }
            }
        }
        Genome { alleles }
    }

    /// Child genome: one random allele per locus from each parent, plus rare mutations.
    pub fn inherit(mother: &Genome, father: &Genome, mutation_rate: f64, rng: &mut impl Rng) -> Self {
        let mut alleles = [[[0u8; 2]; LOCI]; Trait::COUNT];
        for t in 0..Trait::COUNT {
            for l in 0..LOCI {
                let from_mother = mother.alleles[t][l][crate::maths::pick(rng, 2)];
                let from_father = father.alleles[t][l][crate::maths::pick(rng, 2)];
                alleles[t][l] = [
                    mutate(from_mother, mutation_rate, rng),
                    mutate(from_father, mutation_rate, rng),
                ];
            }
        }
        Genome { alleles }
    }

    pub fn phenotype(&self) -> Traits {
        let mut values = [0.0f32; Trait::COUNT];
        for (t, value) in values.iter_mut().enumerate() {
            let sum: u32 = self.alleles[t].iter().flatten().map(|&a| a as u32).sum();
            *value = (sum as f32 / 10.0).clamp(1.0, 100.0);
        }
        Traits(values)
    }
}

/// Highest share of working copies of the lactase gene in a founding tribe:
/// rare before anyone kept animals, and commoner in some tribes than others.
pub const FOUNDING_LACTASE: f64 = 0.1;

/// Most mammals stop digesting milk once weaned. One gene keeps that ability
/// going, and a single copy is enough.
pub fn digests_milk(copies: [bool; 2]) -> bool {
    copies[0] || copies[1]
}

/// Share of people who can drink milk all their lives.
pub fn carriers<'a>(people: impl Iterator<Item = &'a crate::sim::Sim>) -> f32 {
    let (mut n, mut can) = (0, 0);
    for s in people {
        n += 1;
        can += digests_milk(s.lactase) as u32;
    }
    can as f32 / n.max(1) as f32
}

fn mutate(allele: u8, rate: f64, rng: &mut impl Rng) -> u8 {
    if rng.gen_bool(rate) {
        let delta = rng.gen_range(-MUTATION_STEP..=MUTATION_STEP);
        (allele as i16 + delta).clamp(0, ALLELE_MAX as i16) as u8
    } else {
        allele
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    #[test]
    fn inheritance_preserves_variation() {
        // Under blending inheritance the spread collapses within a few
        // generations. Under Mendelian inheritance it should persist.
        let mut rng = ChaCha8Rng::seed_from_u64(7);
        let mut pop: Vec<Genome> = (0..200).map(|_| Genome::founder(&mut rng)).collect();
        for _ in 0..30 {
            pop = (0..200)
                .map(|_| {
                    let m = &pop[rng.gen_range(0..pop.len())];
                    let f = &pop[rng.gen_range(0..pop.len())];
                    Genome::inherit(m, f, 0.0, &mut rng)
                })
                .collect();
        }
        let vals: Vec<f32> = pop.iter().map(|g| g.phenotype()[Trait::Strength]).collect();
        let mean = vals.iter().sum::<f32>() / vals.len() as f32;
        let var = vals.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / vals.len() as f32;
        assert!(var.sqrt() > 3.0, "variation collapsed: sd = {}", var.sqrt());
    }
}
