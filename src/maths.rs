//! Arithmetic that comes out the same everywhere.
//!
//! A seed must give the same world on the command line and in the browser, to
//! the last bit: one rounding apart, and two worlds drift into different
//! histories. The usual `exp`, `powf` and so on round differently from one
//! system to the next, so the simulation uses these instead (`clippy.toml`
//! forbids the others). And `usize` is half as wide in a browser, so drawing
//! one uses up random numbers differently: draw places in a list with `pick`.

use rand::Rng;

pub trait Maths {
    fn e_to(self) -> Self;
    fn log_e(self) -> Self;
    fn sine(self) -> Self;
    fn to_the(self, power: Self) -> Self;
}

impl Maths for f32 {
    fn e_to(self) -> f32 {
        libm::expf(self)
    }
    fn log_e(self) -> f32 {
        libm::logf(self)
    }
    fn sine(self) -> f32 {
        libm::sinf(self)
    }
    #[inline]
    fn to_the(self, power: f32) -> f32 {
        // What `powf` gives too, a good while later.
        if power == 2.0 { self * self } else { libm::powf(self, power) }
    }
}

impl Maths for f64 {
    fn e_to(self) -> f64 {
        libm::exp(self)
    }
    fn log_e(self) -> f64 {
        libm::log(self)
    }
    fn sine(self) -> f64 {
        libm::sin(self)
    }
    fn to_the(self, power: f64) -> f64 {
        libm::pow(self, power)
    }
}

/// A random place in a list of `n`. Never draw a `usize` from the generator itself: it takes 64 bits here and 32 in a browser,
/// and from then on the same world goes another way there.
pub fn pick(rng: &mut impl Rng, n: usize) -> usize {
    rng.gen_range(0..n as u64) as usize
}
