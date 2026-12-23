//! One-on-one fights, ported from the Python version but using age-adjusted stats.

use crate::genes::Trait;
use crate::sim::Sim;
use rand::Rng;

const ROUNDS: u32 = 10;

fn roll_d20(modifier: f32, rng: &mut impl Rng) -> f32 {
    rng.gen_range(1..=20) as f32 + modifier
}

/// Returns true if `a` wins. Ties go to `a`, the defender when a chief is challenged.
pub fn duel(a: &Sim, b: &Sim, rng: &mut impl Rng) -> bool {
    duel_with_backing(a, 0.0, b, 0.0, rng)
}

/// A duel where each side's allies add a bonus to every attack roll.
pub fn duel_with_backing(a: &Sim, a_bonus: f32, b: &Sim, b_bonus: f32, rng: &mut impl Rng) -> bool {
    let mut a_health = (a.combat_stat(Trait::Constitution) / 5.0).floor();
    let mut b_health = (b.combat_stat(Trait::Constitution) / 5.0).floor();
    let (a_dex, b_dex) = (
        (a.combat_stat(Trait::Dexterity) / 20.0).floor() + crate::rest::TRAIN_DUEL_BONUS * a.skills[crate::skills::FIGHTING],
        (b.combat_stat(Trait::Dexterity) / 20.0).floor() + crate::rest::TRAIN_DUEL_BONUS * b.skills[crate::skills::FIGHTING],
    );
    let (a_tire, b_tire) = (
        (100.0 - a.combat_stat(Trait::Constitution)) / 100.0,
        (100.0 - b.combat_stat(Trait::Constitution)) / 100.0,
    );
    let (mut a_fatigue, mut b_fatigue) = (0.0, 0.0);
    for _ in 0..ROUNDS {
        if roll_d20(a_dex + a_bonus, rng) - a_fatigue > roll_d20(b_dex + b_bonus, rng) - b_fatigue {
            b_health -= a.combat_stat(Trait::Strength);
        } else {
            a_health -= b.combat_stat(Trait::Strength);
        }
        a_fatigue += a_tire;
        b_fatigue += b_tire;
    }
    a_health >= b_health
}
