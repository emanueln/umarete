//! Mendelian genetics.
//!
//! Each trait is controlled by `LOCI` genes, and every sim carries two alleles
//! per gene (one from each parent). The trait value is the sum of all alleles,
//! scaled to 0..=100. Because a child inherits one *random* allele per gene from
//! each parent (instead of the average of the parents, as the 2019 Python
//! version did), variation is preserved across generations and selection has
//! something to act on.

use crate::sim::SimId;
use crate::world::World;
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

/// Expressed trait values (0..=100), cached from the genome at conception (except
/// ambition, which is drawn at random when `random_ambition` is on).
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

    /// Override expressed ambition with a non-genetic roll (or preserve one across sex-flip).
    pub(crate) fn set_ambition(&mut self, value: f32) {
        self.0[Trait::Ambition as usize] = value;
    }
}

/// Random ambition for one person: the mean of four uniform rolls (mean 50.5, SD ~14.3),
/// matching a 4-locus Mendelian spread without inheritance or drift.
pub(crate) fn draw_ambition(rng: &mut impl Rng) -> f32 {
    (0..4).map(|_| rng.gen_range(1.0..=100.0f32)).sum::<f32>() / 4.0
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

/// How far a founder's genes for one trait lie from what they average.
const SCATTER: f32 = 15.0;
/// The middle of a trait's range, which does nothing either way.
pub const MIDDLING: f32 = 50.0;

/// One more trait like those of the genome, but kept outside it, so that it can
/// draw its own random numbers and leave the rest of the world as it was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Polygene([[u8; 2]; LOCI]);

impl Default for Polygene {
    /// Middling genes.
    fn default() -> Self {
        // The sum over all alleles comes to 500.
        Polygene([[62, 63]; LOCI])
    }
}

impl Polygene {
    /// Genes that come to about `target`, from 0 to 100.
    pub fn founder(target: f32, rng: &mut impl Rng) -> Self {
        let mut genes = [[0u8; 2]; LOCI];
        for allele in genes.iter_mut().flatten() {
            let v = target * 1.25 + rng.gen_range(-SCATTER..=SCATTER);
            *allele = v.clamp(0.0, ALLELE_MAX as f32) as u8;
        }
        Polygene(genes)
    }

    /// A child's genes: a random allele of each pair from each parent, plus rare
    /// mutations, as in the genome.
    pub fn inherit(mother: Self, father: Self, mutation_rate: f64, rng: &mut impl Rng) -> Self {
        Polygene(std::array::from_fn(|l| {
            [mother, father].map(|p| {
                let allele = p.0[l][crate::maths::pick(rng, 2)];
                mutate(allele, mutation_rate, rng)
            })
        }))
    }

    /// What they come to, from 0 to 100.
    pub fn value(&self) -> f32 {
        self.0.iter().flatten().map(|&a| a as u32).sum::<u32>() as f32 / 10.0
    }
}

/// Traits kept outside the genome, each belonging to a feature that can be switched
/// off (see `World::draws_for`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gene {
    /// The climate a body is made for, from the heat to the cold (see `climate`).
    Hardiness,
    /// How long someone can keep going, and how sparing their body is with food (see
    /// `physique`).
    Endurance,
    Thrift,
    /// How much someone gets out of grain and tubers, and how well they take beer (see
    /// `digestion`).
    Starch,
    Tolerance,
    /// How far someone goes along with what most people do (see `imitation`).
    Conformity,
    /// How faithful someone is to whoever they marry (see `affairs`).
    Fidelity,
}

impl Gene {
    pub const COUNT: usize = 7;
    pub const ALL: [Gene; Gene::COUNT] = [Gene::Hardiness, Gene::Endurance, Gene::Thrift, Gene::Starch, Gene::Tolerance, Gene::Conformity, Gene::Fidelity];

    pub fn name(self) -> &'static str {
        match self {
            Gene::Hardiness => "hardiness",
            Gene::Endurance => "endurance",
            Gene::Thrift => "thrift",
            Gene::Starch => "starch",
            Gene::Tolerance => "tolerance",
            Gene::Conformity => "conformity",
            Gene::Fidelity => "fidelity",
        }
    }
}

/// Someone's genes for those, and what they come to, from 0 to 100: middling for
/// everybody where the feature is off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Makeup {
    genes: [Polygene; Gene::COUNT],
    values: [f32; Gene::COUNT],
}

impl Default for Makeup {
    fn default() -> Self {
        Makeup { genes: [Polygene::default(); Gene::COUNT], values: [MIDDLING; Gene::COUNT] }
    }
}

impl Makeup {
    pub fn of(&self, gene: Gene) -> f32 {
        self.values[gene as usize]
    }

    pub fn set(&mut self, gene: Gene, genes: Polygene) {
        self.genes[gene as usize] = genes;
        self.values[gene as usize] = genes.value();
    }

    /// Make someone come out at some value, whatever their genes.
    #[cfg(test)]
    pub fn put(&mut self, gene: Gene, value: f32) {
        self.values[gene as usize] = value;
    }
}

/// A founder comes out near `target` for a gene, if it is one that counts.
pub(crate) fn found(world: &mut World, id: SimId, gene: Gene, target: f32) {
    if let Some(rng) = world.draws_for(gene) {
        let genes = Polygene::founder(target.clamp(0.0, 100.0), rng);
        world.sim_mut(id).makeup.set(gene, genes);
    }
}

/// A child gets its genes for each trait outside the genome from both parents.
pub(crate) fn inherit(world: &mut World, child: SimId, mother: SimId, father: SimId) {
    let rate = world.cfg.mutation_rate;
    for gene in Gene::ALL {
        let [m, f] = [mother, father].map(|p| world.sim(p).makeup.genes[gene as usize]);
        if let Some(rng) = world.draws_for(gene) {
            let genes = Polygene::inherit(m, f, rate, rng);
            world.sim_mut(child).makeup.set(gene, genes);
        }
    }
}

/// What people come out at for a gene, on average.
pub fn mean<'a>(people: impl Iterator<Item = &'a crate::sim::Sim>, gene: Gene) -> f32 {
    let (n, sum) = people.fold((0, 0.0), |(n, sum), s| (n + 1, sum + s.makeup.of(gene)));
    if n > 0 { sum / n as f32 } else { MIDDLING }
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
    fn genes_outside_the_genome_are_handed_down_the_same_way() {
        let mut rng = ChaCha8Rng::seed_from_u64(3);
        assert_eq!(Polygene::default().value(), MIDDLING);
        let founders = |target: f32, rng: &mut ChaCha8Rng| -> Vec<Polygene> { (0..200).map(|_| Polygene::founder(target, rng)).collect() };
        let mean = |x: &[Polygene]| x.iter().map(Polygene::value).sum::<f32>() / x.len() as f32;
        let (low, high) = (founders(20.0, &mut rng), founders(80.0, &mut rng));
        assert!((mean(&low) - 20.0).abs() < 1.0 && (mean(&high) - 80.0).abs() < 1.0);
        let children: Vec<Polygene> = low.iter().zip(&high).map(|(&m, &f)| Polygene::inherit(m, f, 0.0, &mut rng)).collect();
        assert!((mean(&children) - 50.0).abs() < 1.0);
        // The next generation differ again: nothing is averaged away.
        let grandchildren: Vec<f32> = children.windows(2).map(|x| Polygene::inherit(x[0], x[1], 0.0, &mut rng).value()).collect();
        let spread = |x: &[f32]| x.iter().cloned().fold(f32::MIN, f32::max) - x.iter().cloned().fold(f32::MAX, f32::min);
        assert!(spread(&grandchildren) > 25.0);
    }

    #[test]
    fn inheritance_preserves_variation() {
        // Under blending inheritance the spread collapses within a few
        // generations. Under Mendelian inheritance it should persist.
        let mut rng = ChaCha8Rng::seed_from_u64(7);
        let mut pop: Vec<Genome> = (0..200).map(|_| Genome::founder(&mut rng)).collect();
        for _ in 0..30 {
            pop = (0..200)
                .map(|_| {
                    let m = &pop[crate::maths::pick(&mut rng, pop.len())];
                    let f = &pop[crate::maths::pick(&mut rng, pop.len())];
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
