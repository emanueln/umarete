//! Generated names. Every tribe speaks its own small language: a handful of
//! sounds and a syllable shape, drawn at random. Its members' names and the
//! tribe's own name are made from it, so people of one tribe sound alike. A
//! band that splits off takes the language with it and it drifts a little, so
//! related tribes sound related.

use rand::Rng;
use rand::seq::SliceRandom;

const ONSETS: [&str; 22] =
    ["p", "t", "k", "b", "d", "g", "m", "n", "s", "h", "l", "r", "w", "y", "z", "v", "f", "sh", "ch", "th", "kh", "j"];
const VOWELS: [&str; 5] = ["a", "e", "i", "o", "u"];
const LONG_VOWELS: [&str; 6] = ["aa", "ii", "uu", "ai", "au", "ei"];
const CODAS: [&str; 9] = ["n", "m", "k", "r", "l", "s", "t", "ng", "sh"];

#[derive(Clone, Debug)]
pub struct Language {
    onsets: Vec<&'static str>,
    vowels: Vec<&'static str>,
    codas: Vec<&'static str>,
    /// Chance a syllable starts with a consonant, and that it ends with one.
    onset_rate: f64,
    coda_rate: f64,
    /// The ending most women's names take.
    female_end: &'static str,
    /// The ending of tribe names ("the people of ..."), often kept by daughter tribes.
    people_end: String,
}

impl Default for Language {
    fn default() -> Self {
        Language {
            onsets: vec!["t", "k", "m", "n", "s", "l"],
            vowels: vec!["a", "i", "u"],
            codas: vec!["n"],
            onset_rate: 0.9,
            coda_rate: 0.2,
            female_end: "a",
            people_end: String::new(),
        }
    }
}

/// `n` distinct items from `from`, in random order.
fn pick(from: &[&'static str], n: usize, rng: &mut impl Rng) -> Vec<&'static str> {
    from.choose_multiple(rng, n.min(from.len())).copied().collect()
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn is_vowel(c: char) -> bool {
    "aeiou".contains(c)
}

impl Language {
    pub fn random(rng: &mut impl Rng) -> Self {
        let mut lang = Language {
            onsets: pick(&ONSETS, rng.gen_range(6..=11), rng),
            vowels: pick(&VOWELS, rng.gen_range(3..=5), rng),
            codas: pick(&CODAS, rng.gen_range(0..=4), rng),
            onset_rate: rng.gen_range(0.65..=1.0),
            coda_rate: rng.gen_range(0.0..=0.45),
            female_end: "a",
            people_end: String::new(),
        };
        lang.female_end = lang.vowels.choose(rng).copied().unwrap_or("a");
        if rng.gen_bool(0.5) {
            lang.vowels.extend(pick(&LONG_VOWELS, 1, rng));
        }
        lang.people_end = lang.syllable(rng);
        lang
    }

    /// The language of a band that split off: one or two sounds change, and
    /// sometimes the ending of tribe names.
    pub fn drift(&self, rng: &mut impl Rng) -> Self {
        let mut lang = self.clone();
        for _ in 0..rng.gen_range(1..=2) {
            match rng.gen_range(0..4) {
                0 => {
                    let new = *ONSETS.choose(rng).expect("non-empty");
                    if !lang.onsets.contains(&new) {
                        let i = rng.gen_range(0..lang.onsets.len());
                        lang.onsets[i] = new;
                    }
                }
                1 => {
                    let new = *VOWELS.iter().chain(&LONG_VOWELS).collect::<Vec<_>>().choose(rng).copied().expect("non-empty");
                    if !lang.vowels.contains(&new) {
                        let i = rng.gen_range(0..lang.vowels.len());
                        if lang.vowels[i] == lang.female_end {
                            lang.female_end = new;
                        }
                        lang.vowels[i] = new;
                    }
                }
                2 => {
                    if !lang.codas.is_empty() && rng.gen_bool(0.5) {
                        let i = rng.gen_range(0..lang.codas.len());
                        lang.codas.swap_remove(i);
                    } else {
                        let new = *CODAS.choose(rng).expect("non-empty");
                        if !lang.codas.contains(&new) {
                            lang.codas.push(new);
                        }
                    }
                }
                _ => {
                    lang.onset_rate = (lang.onset_rate + rng.gen_range(-0.1..=0.1)).clamp(0.6, 1.0);
                    lang.coda_rate = (lang.coda_rate + rng.gen_range(-0.1..=0.1)).clamp(0.0, 0.5);
                }
            }
        }
        if rng.gen_bool(0.3) {
            lang.people_end = lang.syllable(rng);
        }
        lang
    }

    fn syllable(&self, rng: &mut impl Rng) -> String {
        self.syllable_after(false, rng)
    }

    /// A syllable; one that follows a vowel always starts with a consonant, so
    /// vowels don't pile up.
    fn syllable_after(&self, after_vowel: bool, rng: &mut impl Rng) -> String {
        let mut s = String::new();
        if after_vowel || rng.gen_bool(self.onset_rate) {
            s.push_str(self.onsets.choose(rng).expect("languages have onsets"));
        }
        s.push_str(self.vowels.choose(rng).expect("languages have vowels"));
        if !self.codas.is_empty() && rng.gen_bool(self.coda_rate) {
            s.push_str(self.codas.choose(rng).expect("non-empty"));
        }
        s
    }

    fn word(&self, syllables: usize, rng: &mut impl Rng) -> String {
        let mut word = String::new();
        for _ in 0..syllables {
            let after_vowel = word.chars().last().is_some_and(is_vowel);
            word.push_str(&self.syllable_after(after_vowel, rng));
        }
        word
    }

    pub fn person_name(&self, female: bool, rng: &mut impl Rng) -> String {
        loop {
            let syllables = match rng.gen_range(0..20) {
                0..=2 => 1,
                3..=14 => 2,
                _ => 3,
            };
            let mut name = self.word(syllables, rng);
            if female && rng.gen_bool(0.7) {
                name.truncate(name.trim_end_matches(is_vowel).len());
                if name.is_empty() {
                    continue;
                }
                name.push_str(self.female_end);
            } else if !female && name.ends_with(self.female_end) && !self.codas.is_empty() {
                name.push_str(self.codas.choose(rng).expect("non-empty"));
            }
            if name.len() >= 3 && name.len() <= 10 {
                return capitalize(&name);
            }
        }
    }

    pub fn tribe_name(&self, rng: &mut impl Rng) -> String {
        loop {
            let mut name = self.word(rng.gen_range(1..=2), rng);
            if name.chars().last().is_some_and(is_vowel) && self.people_end.starts_with(is_vowel) {
                name.push_str(self.onsets.choose(rng).expect("languages have onsets"));
            }
            name.push_str(&self.people_end);
            if name.len() >= 4 && name.len() <= 11 {
                return capitalize(&name);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    #[test]
    fn names_are_drawn_from_the_tribes_own_sounds() {
        let mut rng = ChaCha8Rng::seed_from_u64(5);
        let lang = Language::random(&mut rng);
        let letters: String = lang.onsets.iter().chain(&lang.vowels).chain(&lang.codas).copied().collect();
        for _ in 0..200 {
            let name = lang.person_name(rng.gen_bool(0.5), &mut rng).to_lowercase();
            assert!(name.chars().all(|c| letters.contains(c)), "{name} uses sounds outside the language");
        }
        let child = lang.drift(&mut rng);
        let shared = child.onsets.iter().filter(|o| lang.onsets.contains(o)).count();
        assert!(shared + 2 >= lang.onsets.len(), "a daughter language keeps most of its sounds");
    }
}
