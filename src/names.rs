//! Generated names. Every tribe speaks its own small language, drawn from one
//! of a handful of families modelled loosely on the sound of Eurasian language
//! groups (Norse, Slavic, Celtic, Finnic, Turkic, Iranian, Kartvelian, Basque,
//! Greek). A language takes part of its family's sounds and a few of its name
//! endings; its members' names and the tribe's own name are made from it, so
//! people of one tribe sound alike. A band that splits off takes the language
//! with it and it drifts a little, so related tribes sound related. Only its
//! people can carry it further than that (see `tongue`); where nobody keeps
//! track of who speaks what, a daughter band's speech shifts to a neighbouring
//! family now and then.

use rand::Rng;
use rand::seq::SliceRandom;

pub struct Family {
    pub name: &'static str,
    onsets: &'static [&'static str],
    vowels: &'static [&'static str],
    codas: &'static [&'static str],
    /// Chance a syllable starts with a consonant, and that it ends with one.
    onset_rate: f64,
    coda_rate: f64,
    male_ends: &'static [&'static str],
    female_ends: &'static [&'static str],
    tribe_ends: &'static [&'static str],
    /// Families a daughter band's speech may shift to.
    neighbours: &'static [usize],
}

const NORSE: usize = 0;
const SLAVIC: usize = 1;
const CELTIC: usize = 2;
const FINNIC: usize = 3;
const TURKIC: usize = 4;
const IRANIAN: usize = 5;
const KARTVELIAN: usize = 6;
const BASQUE: usize = 7;
const GREEK: usize = 8;

/// How many families there are.
pub const FAMILY_COUNT: usize = 9;

pub const FAMILIES: [Family; FAMILY_COUNT] = [
    Family {
        name: "Norse",
        onsets: &["b", "d", "f", "g", "h", "k", "l", "m", "n", "r", "s", "t", "th", "v", "sk", "st", "br", "fr", "gr", "hr", "thr", "sv", "bj"],
        vowels: &["a", "e", "i", "o", "u", "y", "ei", "au"],
        codas: &["r", "n", "l", "d", "k", "rn", "ld", "lf", "nd", "st", "ng", "rk"],
        onset_rate: 0.9,
        coda_rate: 0.5,
        male_ends: &["ulf", "mund", "ar", "ir", "vald", "geir", "bjorn", "rik", "stein"],
        female_ends: &["a", "hild", "run", "gerd", "dis", "frid", "veig"],
        tribe_ends: &["ings", "ungar", "mark", "heim", "ungs"],
        neighbours: &[SLAVIC, CELTIC, FINNIC],
    },
    Family {
        name: "Slavic",
        onsets: &["b", "d", "g", "k", "l", "m", "n", "p", "r", "s", "t", "v", "z", "br", "dr", "gr", "kr", "pr", "sl", "sv", "st", "zl", "ch", "sh", "zh", "vl", "j"],
        vowels: &["a", "e", "i", "o", "u", "y"],
        codas: &["n", "m", "r", "l", "s", "v", "k", "sk", "d"],
        onset_rate: 0.95,
        coda_rate: 0.3,
        male_ends: &["omir", "oslav", "ogost", "ek", "ko", "an", "imir", "or"],
        female_ends: &["a", "ka", "na", "ena", "ava", "ica", "slava"],
        tribe_ends: &["ane", "ichi", "ovtsi", "yane", "ici"],
        neighbours: &[NORSE, FINNIC, TURKIC, GREEK],
    },
    Family {
        name: "Celtic",
        onsets: &["b", "c", "d", "f", "g", "m", "n", "r", "s", "t", "br", "cr", "dr", "gw", "ll", "bl", "cl", "tr", "v"],
        vowels: &["a", "e", "i", "o", "u", "ai", "ia", "ae"],
        codas: &["n", "r", "l", "c", "d", "th", "rn", "nn", "s"],
        onset_rate: 0.85,
        coda_rate: 0.45,
        male_ends: &["ach", "an", "ric", "orix", "os", "agnos", "wyn", "ius"],
        female_ends: &["a", "wen", "ith", "ena", "ina", "issa"],
        tribe_ends: &["ates", "ici", "ones", "avii", "uni"],
        neighbours: &[NORSE, BASQUE, GREEK],
    },
    Family {
        name: "Finnic",
        onsets: &["h", "j", "k", "l", "m", "n", "p", "r", "s", "t", "v", "kk", "tt", "ll", "ss", "pp"],
        vowels: &["a", "e", "i", "o", "u", "y", "aa", "ee", "ii", "uu", "ai", "oi", "ei"],
        codas: &["n", "s", "t", "l", "r"],
        onset_rate: 0.95,
        coda_rate: 0.2,
        male_ends: &["o", "i", "ko", "nen", "mo", "kki", "ari"],
        female_ends: &["a", "i", "tta", "kki", "ja", "na", "ina"],
        tribe_ends: &["laiset", "la", "maa", "ola", "vesi"],
        neighbours: &[NORSE, SLAVIC, TURKIC],
    },
    Family {
        name: "Turkic",
        onsets: &["b", "ch", "d", "g", "j", "k", "kh", "m", "n", "q", "s", "sh", "t", "y", "z", "ay", "or", "er"],
        vowels: &["a", "e", "i", "o", "u", "ai"],
        codas: &["n", "r", "l", "k", "t", "z", "sh", "y", "q", "rt", "lt"],
        onset_rate: 0.85,
        coda_rate: 0.55,
        male_ends: &["bek", "tai", "dur", "ar", "uk", "temur", "bai", "khan", "tash"],
        female_ends: &["gul", "ai", "a", "an", "ike", "sylu", "nur"],
        tribe_ends: &["lar", "ler", "ut", "chak", "an"],
        neighbours: &[SLAVIC, FINNIC, IRANIAN],
    },
    Family {
        name: "Iranian",
        onsets: &["b", "d", "f", "g", "k", "kh", "m", "n", "p", "r", "s", "sh", "t", "v", "z", "sp", "sk", "st", "dr", "fr", "ar", "ar"],
        vowels: &["a", "e", "i", "o", "u", "aa", "ai"],
        codas: &["r", "s", "sh", "n", "t", "rd", "st", "rt", "sp"],
        onset_rate: 0.8,
        coda_rate: 0.5,
        male_ends: &["es", "asp", "ard", "ak", "dat", "aspes", "aban", "zad"],
        female_ends: &["a", "ana", "ira", "ene", "ita", "dukht"],
        tribe_ends: &["ani", "atai", "aspi", "ii"],
        neighbours: &[TURKIC, KARTVELIAN, GREEK],
    },
    Family {
        name: "Kartvelian",
        onsets: &["b", "d", "g", "k", "kh", "m", "n", "p", "r", "s", "sh", "t", "ts", "ch", "z", "dz", "gv", "mt", "tsk", "kv", "gr", "mk", "tk"],
        vowels: &["a", "e", "i", "o", "u"],
        codas: &["n", "r", "l", "s", "t"],
        onset_rate: 0.95,
        coda_rate: 0.25,
        male_ends: &["uri", "eli", "ia", "ani", "ad", "ar", "iko"],
        female_ends: &["a", "eta", "ina", "eli", "ana", "iko"],
        tribe_ends: &["eti", "uri", "shi", "avi", "ani"],
        neighbours: &[IRANIAN, TURKIC, GREEK],
    },
    Family {
        name: "Basque",
        onsets: &["b", "d", "g", "k", "l", "m", "n", "s", "t", "tx", "tz", "ts", "z", "x", "h", "ib", "ur", "an"],
        vowels: &["a", "e", "i", "o", "u", "ai", "au", "ei"],
        codas: &["n", "r", "s", "tz", "ts", "k", "rr"],
        onset_rate: 0.75,
        coda_rate: 0.4,
        male_ends: &["ko", "ez", "ar", "on", "atz", "eko", "urdin"],
        female_ends: &["e", "a", "ne", "ika", "itz", "aitz", "ane"],
        tribe_ends: &["ak", "tarrak", "ar", "eta", "uli"],
        neighbours: &[CELTIC, GREEK],
    },
    Family {
        name: "Greek",
        onsets: &["ph", "th", "kh", "p", "t", "k", "d", "l", "m", "n", "r", "s", "x", "ps", "kl", "kr", "pl", "pr", "tr", "st", "h", "g"],
        vowels: &["a", "e", "i", "o", "u", "ei", "ai", "oi", "eu"],
        codas: &["s", "n", "r", "x", "l"],
        onset_rate: 0.85,
        coda_rate: 0.3,
        male_ends: &["os", "as", "on", "eus", "ides", "andros", "ikles", "ippos"],
        female_ends: &["a", "e", "is", "ike", "ene", "eia", "ope"],
        tribe_ends: &["oi", "eis", "ioi", "atai", "enoi"],
        neighbours: &[SLAVIC, CELTIC, IRANIAN, KARTVELIAN, BASQUE],
    },
];

/// What a family of languages is called.
pub fn family_name_of(family: usize) -> &'static str {
    FAMILIES[family].name
}

/// Chance that a daughter band's speech shifts to a neighbouring family, where
/// nobody keeps track of who speaks what (see `tongue`).
const SHIFTS: f64 = 0.08;

#[derive(Clone, Debug)]
pub struct Language {
    /// Index into `FAMILIES`.
    pub family: usize,
    onsets: Vec<&'static str>,
    vowels: Vec<&'static str>,
    codas: Vec<&'static str>,
    onset_rate: f64,
    coda_rate: f64,
    male_ends: Vec<&'static str>,
    female_ends: Vec<&'static str>,
    /// The ending of tribe names ("the people of ..."), usually kept by daughter tribes.
    tribe_end: &'static str,
}

impl Default for Language {
    fn default() -> Self {
        let f = &FAMILIES[NORSE];
        Language {
            family: NORSE,
            onsets: f.onsets.to_vec(),
            vowels: f.vowels.to_vec(),
            codas: f.codas.to_vec(),
            onset_rate: f.onset_rate,
            coda_rate: f.coda_rate,
            male_ends: f.male_ends.to_vec(),
            female_ends: f.female_ends.to_vec(),
            tribe_end: f.tribe_ends[0],
        }
    }
}

/// About `share` of `from`'s items (at least `min`), in random order.
fn pick(from: &[&'static str], share: f64, min: usize, rng: &mut impl Rng) -> Vec<&'static str> {
    let n = ((from.len() as f64 * share).round() as usize).max(min).min(from.len());
    from.choose_multiple(rng, n).copied().collect()
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn is_vowel(c: char) -> bool {
    "aeiouy".contains(c)
}

/// Join a stem and an ending without piling up vowels or consonants: a vowel
/// ending replaces the stem's final vowels, and a consonant ending after a
/// consonant cluster gets a linking vowel.
fn join(stem: &str, end: &str, link: &str) -> String {
    let starts_vowel = end.chars().next().is_some_and(is_vowel);
    let tail: Vec<bool> = stem.chars().rev().take(2).map(is_vowel).collect();
    if starts_vowel {
        let trimmed = stem.trim_end_matches(is_vowel);
        if trimmed.is_empty() { format!("{stem}{end}") } else { format!("{trimmed}{end}") }
    } else if tail.len() == 2 && !tail[0] && !tail[1] {
        format!("{stem}{link}{end}")
    } else {
        format!("{stem}{end}")
    }
}

impl Language {
    pub fn random(rng: &mut impl Rng) -> Self {
        Language::of_family(crate::maths::pick(rng, FAMILIES.len()), rng)
    }

    /// A language from a family not in `taken`, while there are any left.
    pub fn random_other(taken: &[usize], rng: &mut impl Rng) -> Self {
        if taken.is_empty() {
            return Language::random(rng);
        }
        let free: Vec<usize> = (0..FAMILIES.len()).filter(|f| !taken.contains(f)).collect();
        match free.choose(rng) {
            Some(&family) => Language::of_family(family, rng),
            None => Language::random(rng),
        }
    }

    pub(crate) fn of_family(family: usize, rng: &mut impl Rng) -> Self {
        let f = &FAMILIES[family];
        Language {
            family,
            onsets: pick(f.onsets, rng.gen_range(0.4..=0.7), 5, rng),
            vowels: pick(f.vowels, rng.gen_range(0.6..=1.0), 3, rng),
            codas: pick(f.codas, rng.gen_range(0.4..=0.8), 2, rng),
            onset_rate: (f.onset_rate + rng.gen_range(-0.05..=0.05)).clamp(0.6, 1.0),
            coda_rate: (f.coda_rate + rng.gen_range(-0.1..=0.1)).clamp(0.0, 0.7),
            male_ends: pick(f.male_ends, 0.4, 2, rng),
            female_ends: pick(f.female_ends, 0.4, 2, rng),
            tribe_end: f.tribe_ends.choose(rng).copied().expect("families have tribe endings"),
        }
    }

    /// The language of a band that split off: a sound or two change within the
    /// family, sometimes a name ending; rarely the band's speech shifts to a
    /// neighbouring family, keeping its old tribe-name ending for a while.
    pub fn drift(&self, rng: &mut impl Rng) -> Self {
        self.drift_with(SHIFTS, rng)
    }

    /// The same, with this chance that it shifts to a neighbouring family.
    pub fn drift_with(&self, shift: f64, rng: &mut impl Rng) -> Self {
        let f = &FAMILIES[self.family];
        if rng.gen_bool(shift) {
            let new_family = *f.neighbours.choose(rng).expect("families have neighbours");
            let mut lang = Language::of_family(new_family, rng);
            let kept = (self.onsets.len() / 2).max(1);
            lang.onsets.truncate(lang.onsets.len().saturating_sub(kept).max(3));
            lang.onsets.extend(self.onsets.iter().take(kept));
            lang.onsets.sort_unstable();
            lang.onsets.dedup();
            if rng.gen_bool(0.5) {
                lang.tribe_end = self.tribe_end;
            }
            return lang;
        }
        let mut lang = self.clone();
        fn swap(list: &mut Vec<&'static str>, pool: &'static [&'static str], rng: &mut impl Rng) {
            let new = *pool.choose(rng).expect("non-empty");
            if !list.contains(&new) && !list.is_empty() {
                let i = crate::maths::pick(rng, list.len());
                list[i] = new;
            }
        }
        for _ in 0..rng.gen_range(1..=2) {
            match rng.gen_range(0..5) {
                0 | 1 => swap(&mut lang.onsets, f.onsets, rng),
                2 => swap(&mut lang.vowels, f.vowels, rng),
                3 => swap(&mut lang.codas, f.codas, rng),
                _ => {
                    if rng.gen_bool(0.5) {
                        swap(&mut lang.male_ends, f.male_ends, rng)
                    } else {
                        swap(&mut lang.female_ends, f.female_ends, rng)
                    }
                }
            }
        }
        if rng.gen_bool(0.15) {
            lang.tribe_end = f.tribe_ends.choose(rng).copied().expect("non-empty");
        }
        lang
    }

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

    fn stem(&self, syllables: usize, rng: &mut impl Rng) -> String {
        let mut word = String::new();
        for _ in 0..syllables {
            let after_vowel = word.chars().last().is_some_and(is_vowel);
            word.push_str(&self.syllable_after(after_vowel, rng));
        }
        word
    }

    fn link(&self, rng: &mut impl Rng) -> &'static str {
        self.vowels.iter().copied().filter(|v| v.len() == 1).collect::<Vec<_>>().choose(rng).copied().unwrap_or("a")
    }

    pub fn person_name(&self, female: bool, rng: &mut impl Rng) -> String {
        let ends = if female { &self.female_ends } else { &self.male_ends };
        loop {
            let syllables = if rng.gen_bool(0.6) { 1 } else { 2 };
            let stem = self.stem(syllables, rng);
            let name = if rng.gen_bool(0.8) {
                join(&stem, ends.choose(rng).expect("languages have name endings"), self.link(rng))
            } else {
                stem
            };
            if (3..=11).contains(&name.len()) {
                return capitalize(&name);
            }
        }
    }

    pub fn tribe_name(&self, rng: &mut impl Rng) -> String {
        loop {
            let stem = self.stem(1 + crate::maths::pick(rng, 2), rng);
            let name = join(&stem, self.tribe_end, self.link(rng));
            if (4..=13).contains(&name.len()) {
                return capitalize(&name);
            }
        }
    }

    pub fn family_name(&self) -> &'static str {
        family_name_of(self.family)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    #[test]
    fn names_are_drawn_from_the_tribes_own_family() {
        let mut rng = ChaCha8Rng::seed_from_u64(5);
        for (family, f) in FAMILIES.iter().enumerate() {
            let lang = Language::of_family(family, &mut rng);
            let letters: String = f
                .onsets
                .iter()
                .chain(f.vowels)
                .chain(f.codas)
                .chain(f.male_ends)
                .chain(f.female_ends)
                .chain(f.tribe_ends)
                .copied()
                .collect();
            for _ in 0..100 {
                let name = lang.person_name(rng.gen_bool(0.5), &mut rng).to_lowercase();
                assert!(name.chars().all(|c| letters.contains(c)), "{name} uses sounds outside {}", f.name);
                let tribe = lang.tribe_name(&mut rng).to_lowercase();
                assert!(tribe.ends_with(lang.tribe_end), "{tribe} should end in -{}", lang.tribe_end);
            }
        }
    }

    #[test]
    fn daughter_languages_usually_stay_in_the_family() {
        let mut rng = ChaCha8Rng::seed_from_u64(9);
        let lang = Language::of_family(SLAVIC, &mut rng);
        let same = (0..200).filter(|_| lang.drift(&mut rng).family == SLAVIC).count();
        assert!(same > 160, "only {same} of 200 daughters kept the family");
    }
}
