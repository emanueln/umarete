//! Worlds that begin at a real place and time, such as Greece in 1700 BC.
//!
//! The usual world is an island nobody has heard of, drawn anew for every seed. Here the lie of the
//! land is given: its coasts, mountains, plains and rivers, who lives where at the start and what they
//! speak, the ore that was dug there and the lands beyond the sea. The seed still draws everything
//! else, from the soil and the weather to each person's genes, and nothing after the first month is
//! told to go as it once went.
//!
//! Each start is a plain text file in `src/starts/`, and to add one is to write such a file and name
//! it in `FILES` (and in the list on the live page, which a test holds to it). A line is a word and
//! what it says; `#` begins a remark. Parcels are `x,y` from the upper left, from 0, as in acts of god.
//!
//! | Line | What it says |
//! | --- | --- |
//! | `name`, `when`, `ground` | what it is called, the year it begins (`1700 BC`, `AD 100`), and what people call the land they are on |
//! | `tongues` | whose tongues, gods and ways there are: those of the `levant` in the age of bronze, or of early `italy` |
//! | `age` | the age its peoples arrive from (see `arrivals`) |
//! | `across`, `capacity` | as `--across` and `--capacity` |
//! | `warmth N S` | how warm low ground is over the year at the northern and the southern end of the map, in degrees |
//! | `people TONGUE farming/herding/foraging X,Y [NAME]` | a founding people, those who farm first, then herders, then foragers |
//! | `home X,Y ...` | more parcels that the people of the line before hold from the first day, each next to one they have |
//! | `beyond TONGUE NAME` | a land beyond the sea |
//! | `ore KIND X,Y ...` | where the ore of a kind lies; of a kind that isn't named it lies wherever it would |
//! | `place X,Y NAME` | what a parcel was called |
//! | `river NAME X,Y ...` | parcels a river runs along from its spring; it finds its own way between them and on to the sea |
//! | `map` | the last word: a row of parcels to each line after it |
//!
//! The tongues are those of `names::LEVANT` or `names::ITALY`, with their gods and ways (see `levant`
//! and `italy`), and a start somewhere else needs a set of nine of its own. Draws no random numbers.

use crate::eras::Era;
use crate::land::{Land, Terrain};
use crate::levant;
use crate::mining::Deposit;
use crate::names::{self, Tongues};
use crate::terrain::{self, Lie};
use crate::world::{Config, MAX_FOUNDING_TRIBES, World};
use clap::ValueEnum;
use rand::Rng;
use std::sync::LazyLock;

/// The starts there are, by the names they are asked for.
const FILES: [(&str, &str); 2] = [("greece", include_str!("starts/greece.txt")), ("italy", include_str!("starts/italy.txt"))];

static STARTS: LazyLock<Vec<Start>> = LazyLock::new(|| FILES.iter().map(|(id, text)| Start::read(id, text).unwrap_or_else(|e| panic!("the start {id}: {e}"))).collect());

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Living {
    Farming,
    Herding,
    Foraging,
}

/// One of the peoples who live there at the start.
#[derive(Clone, Debug, PartialEq)]
struct People {
    tongue: usize,
    living: Living,
    seat: usize,
    /// What they hold around it from the first day, before anyone looks for more.
    home: Vec<usize>,
    name: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    pub id: String,
    pub name: String,
    ground: String,
    /// The year it begins, where 1 BC is 0 and those before it count down.
    year: i32,
    tongues: Tongues,
    age: Era,
    across_km: f32,
    capacity: f32,
    /// How warm it is in the north and the south (see `climate`).
    ends: (f32, f32),
    side: usize,
    lie: Lie,
    peoples: Vec<People>,
    /// Lands beyond the sea, with the tongue spoken in each.
    beyond: Vec<(String, usize)>,
    ores: Vec<(Deposit, Vec<usize>)>,
    /// What some parcels were called.
    places: Vec<(usize, String)>,
}

/// What those who start worlds can ask for.
pub fn names() -> Vec<&'static str> {
    FILES.iter().map(|f| f.0).collect()
}

/// The start of a name, if there is one.
pub fn named(id: &str) -> Option<&'static Start> {
    STARTS.iter().find(|s| s.id == id)
}

/// The one at a place in the list, which the live page counts from 1.
pub(crate) fn nth(n: u32) -> Option<&'static Start> {
    STARTS.get((n as usize).checked_sub(1)?)
}

/// Where the world of these settings begins, if that is anywhere in particular.
pub(crate) fn of(cfg: &Config) -> Option<&'static Start> {
    cfg.start.and_then(named)
}

/// What the ground is spoken of as: "the island", or a place by its name.
pub(crate) fn ground(world: &World) -> &'static str {
    of(&world.cfg).map_or("the island", |s| &s.ground)
}

/// A year as people write it now.
fn dated(year: i32) -> String {
    if year > 0 { format!("AD {year}") } else { format!("{} BC", 1 - year) }
}

/// The date of the last month that the world has lived, where it has any. Its first year is the one it begins in.
pub fn ended(world: &World) -> Option<String> {
    of(&world.cfg).map(|s| dated(s.year + (world.month.saturating_sub(1) / 12) as i32))
}

/// Where and when the world was, for the report.
pub(crate) fn summary(world: &World) -> Option<String> {
    let start = of(&world.cfg)?;
    Some(format!("It began in {}, and it is {} now.", start.told(), ended(world)?))
}

/// What a parcel was called, if anybody knows.
pub(crate) fn place(world: &World, cell: usize) -> Option<&'static str> {
    of(&world.cfg)?.places.iter().find(|p| p.0 == cell).map(|p| p.1.as_str())
}

/// For the pages: where the world is, the year its first one was, as `Start` counts them, and what places are called.
pub(crate) fn shown(world: &World) -> String {
    of(&world.cfg).map_or_else(String::new, |s| {
        let places: Vec<String> = s.places.iter().map(|(c, n)| format!("\"{c}\":{}", crate::chronicle::text(n))).collect();
        format!("\"start\":[{},{}],\"named\":{{{}}},", crate::chronicle::text(&s.name), s.year, places.join(","))
    })
}

impl Start {
    /// The settings of a world that begins here, and whatever else is as in `cfg`.
    pub fn settle(&'static self, cfg: Config) -> Config {
        let count = |l: Living| self.peoples.iter().filter(|p| p.living == l).count() as u32;
        Config {
            start: Some(&self.id),
            grid: self.side,
            across_km: self.across_km,
            capacity: self.capacity,
            founding_tribes: self.peoples.len() as u32,
            farming_tribes: if cfg.farming { count(Living::Farming) } else { 0 },
            pastoral_tribes: count(Living::Herding),
            start_era: self.age,
            terrain: true,
            ..cfg
        }
    }

    /// How many founders each of its peoples has, if nobody says otherwise.
    pub fn founders(&self) -> u32 {
        crate::arrivals::PEOPLE[self.age as usize]
    }

    /// The place and date in a line.
    pub fn told(&self) -> String {
        format!("{}, {}", self.name, dated(self.year))
    }

    /// The land as it lies there, with soil and seasons drawn as on any map.
    pub(crate) fn land(&self, capacity: f32, rng: &mut impl Rng) -> Land {
        let mut land = Land::along(self.side, capacity, self.lie.terrain.clone(), &self.lie.rivers, rng);
        land.join_what_goes_on();
        land.ends = self.ends;
        land
    }

    /// Whose tongues are spoken here.
    pub(crate) fn tongues(&self) -> Tongues {
        self.tongues
    }

    pub(crate) fn seats(&self) -> Vec<usize> {
        self.peoples.iter().map(|p| p.seat).collect()
    }

    /// What each people holds around its seat before anyone looks for more.
    pub(crate) fn homes(&self) -> impl Iterator<Item = &[usize]> {
        self.peoples.iter().map(|p| &p.home[..])
    }

    /// The tongue of the people that starts at a place in the list, and what they are called.
    pub(crate) fn people(&self, t: usize) -> Option<(usize, Option<&str>)> {
        self.peoples.get(t).map(|p| (p.tongue, p.name.as_deref()))
    }

    pub(crate) fn beyond(&self) -> impl Iterator<Item = (&str, usize)> {
        self.beyond.iter().map(|(name, tongue)| (name.as_str(), *tongue))
    }

    /// The parcels where ore of a kind lies, if the start says.
    pub(crate) fn ore(&self, kind: Deposit) -> Option<&[usize]> {
        self.ores.iter().find(|o| o.0 == kind).map(|o| o.1.as_slice())
    }

    /// A start as its file has it.
    fn read(id: &str, text: &str) -> Result<Start, String> {
        let (mut said, mut rows, mut drawing) = (Vec::new(), Vec::new(), false);
        for (n, line) in text.lines().enumerate() {
            let words: Vec<&str> = line.split('#').next().unwrap_or("").split_whitespace().collect();
            match words[..] {
                [] => {}
                _ if drawing => rows.push(words),
                ["map"] => drawing = true,
                [word, ref rest @ ..] => said.push((n + 1, word, rest.to_vec())),
            }
        }
        let side = rows.len();
        let mut lie = Lie { terrain: Vec::with_capacity(side * side), rivers: Vec::new() };
        for (y, row) in rows.iter().enumerate() {
            if row.len() != side {
                return Err(format!("row {y} of the map has {} parcels, and there are {side} rows", row.len()));
            }
            for letter in row {
                lie.terrain.push(ground_of(letter).ok_or_else(|| format!("row {y} of the map has a \"{letter}\""))?);
            }
        }
        let parcel = |word: &str| -> Result<usize, String> {
            let xy = word.split_once(',').and_then(|(x, y)| Some((x.parse::<usize>().ok()?, y.parse::<usize>().ok()?)));
            let (x, y) = xy.filter(|&(x, y)| x < side && y < side).ok_or_else(|| format!("no parcel \"{word}\""))?;
            let c = y * side + x;
            if lie.terrain[c] == Terrain::Sea { Err(format!("the parcel {word} is sea")) } else { Ok(c) }
        };
        let parcels = |words: &[&str]| words.iter().map(|w| parcel(w)).collect::<Result<Vec<usize>, String>>();
        let (mut name, mut ground, mut year, mut age, mut across_km, mut capacity, mut ends) = (None, None, None, None, None, None, None);
        // Which tongues there are comes before anyone who speaks them, wherever the line stands.
        let tongues = match said.iter().find(|s| s.1 == "tongues").map(|s| &s.2[..]) {
            Some(["levant"]) => Tongues::Levant,
            Some(["italy"]) => Tongues::Italy,
            Some(other) => return Err(format!("no tongues of \"{}\"", other.join(" "))),
            None => return Err("it doesn't say \"tongues\"".into()),
        };
        let tongue = |name: &str| names::families(tongues).iter().position(|f| f.name == name).ok_or_else(|| format!("nobody speaks \"{name}\""));
        let (mut peoples, mut beyond, mut ores, mut rivers, mut places) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::<(usize, String)>::new());
        for (line, word, rest) in said {
            let amount = || rest.first().and_then(|x| x.parse::<f32>().ok()).filter(|x| *x > 0.0).ok_or("a number above 0, please".to_string());
            let mut take = || -> Result<(), String> {
                match (word, &rest[..]) {
                    ("name", [_, ..]) => name = Some(rest.join(" ")),
                    ("ground", [_, ..]) => ground = Some(rest.join(" ")),
                    ("when", [y, "BC"] | ["AD", y]) => {
                        let y = y.parse::<i32>().ok().filter(|y| (1..100_000).contains(y)).ok_or("no such year")?;
                        year = Some(if rest[0] == "AD" { y } else { 1 - y });
                    }
                    ("tongues", _) => {}
                    ("age", [a]) => age = Some(Era::from_str(a, true)?),
                    ("across", [_]) => across_km = Some(amount()?),
                    ("capacity", [_]) => capacity = Some(amount()?),
                    ("warmth", [n, s]) => ends = Some((n.parse().map_err(|_| "degrees, please")?, s.parse().map_err(|_| "degrees, please")?)),
                    ("people", [t, how, at, called @ ..]) => {
                        let living = match *how {
                            "farming" => Living::Farming,
                            "herding" => Living::Herding,
                            "foraging" => Living::Foraging,
                            _ => return Err(format!("nobody lives by \"{how}\"")),
                        };
                        peoples.push(People { tongue: tongue(t)?, living, seat: parcel(at)?, home: Vec::new(), name: (!called.is_empty()).then(|| called.join(" ")) });
                    }
                    ("home", [_, ..]) => {
                        let theirs = peoples.last_mut().ok_or("whose? it comes after a line of \"people\"")?;
                        for c in parcels(&rest)? {
                            if !crate::land::hex_neighbours(side, c).into_iter().any(|n| n == theirs.seat || theirs.home.contains(&n)) { return Err("it doesn't join on to the rest of their land".into()); }
                            theirs.home.push(c);
                        }
                    }
                    ("beyond", [t, _, ..]) => beyond.push((rest[1..].join(" "), tongue(t)?)),
                    ("ore", [kind, at @ ..]) => {
                        let kind = Deposit::ALL.into_iter().find(|k| k.name() == *kind).ok_or_else(|| format!("no ore of \"{kind}\""))?;
                        ores.push((kind, parcels(at)?));
                    }
                    ("place", [at, _, ..]) => {
                        let at = parcel(at)?;
                        if places.iter().any(|p| p.0 == at) { return Err("that parcel has a name".into()); }
                        places.push((at, rest[1..].join(" ")));
                    }
                    ("river", [_, at @ ..]) if !at.is_empty() => {
                        rivers.push(terrain::course(side, &lie.terrain, &parcels(at)?).ok_or("it finds no way to the sea")?);
                    }
                    _ => return Err("no such line".into()),
                }
                Ok(())
            };
            take().map_err(|e| format!("line {line}, \"{word}\": {e}"))?;
        }
        lie.rivers = rivers.concat();
        let lacks = |what: &str| format!("it doesn't say \"{what}\"");
        if !(1..=MAX_FOUNDING_TRIBES).contains(&peoples.len()) || !peoples.is_sorted_by_key(|p: &People| p.living) {
            return Err(format!("one to {MAX_FOUNDING_TRIBES} peoples, please, farmers first, then herders, then foragers"));
        }
        let mut held: Vec<usize> = peoples.iter().flat_map(|p: &People| p.home.iter().copied().chain([p.seat])).collect();
        held.sort_unstable();
        if held.windows(2).any(|w| w[0] == w[1]) {
            return Err("one parcel can't be home to two peoples, or twice to one".into());
        }
        if !levant::lore_of(tongues).tin_from.iter().any(|t| beyond.iter().any(|b: &(String, usize)| b.1 == *t)) {
            return Err("nobody beyond the sea has tin".into());
        }
        let mut heard: Vec<usize> = beyond.iter().map(|b| b.1).collect();
        heard.sort_unstable();
        heard.dedup();
        if heard.len() < crate::offmap::REALMS {
            return Err(format!("the lands beyond the sea speak {} tongues, and it takes {}", heard.len(), crate::offmap::REALMS));
        }
        Ok(Start {
            id: id.into(),
            name: name.ok_or_else(|| lacks("name"))?,
            ground: ground.ok_or_else(|| lacks("ground"))?,
            year: year.ok_or_else(|| lacks("when"))?,
            tongues,
            age: age.ok_or_else(|| lacks("age"))?,
            across_km: across_km.ok_or_else(|| lacks("across"))?,
            capacity: capacity.ok_or_else(|| lacks("capacity"))?,
            ends: ends.ok_or_else(|| lacks("warmth"))?,
            side,
            lie,
            peoples,
            beyond,
            ores,
            places,
        })
    }
}

fn ground_of(letter: &str) -> Option<Terrain> {
    Some(match letter {
        "-" => Terrain::Plains,
        "f" => Terrain::Forest,
        "n" => Terrain::Hills,
        "^" => Terrain::Mountain,
        "d" => Terrain::Desert,
        "~" => Terrain::Sea,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tech::{self, Tech};

    fn world(start: &'static Start, seed: u64) -> World {
        World::new(start.settle(Config { starting_population: start.founders(), ..Config::default() }), seed)
    }

    #[test]
    fn every_start_reads_and_begins_as_its_file_says() {
        assert_eq!(STARTS.len(), FILES.len());
        for start in STARTS.iter() {
            let w = world(start, 3);
            assert_eq!(w.land.terrain, start.lie.terrain, "{}", start.id);
            assert_eq!(w.tribes.len(), start.peoples.len());
            for (t, p) in w.tribes.iter().zip(&start.peoples) {
                assert_eq!((t.language.family, t.nomads, t.members.len()), (p.tongue, p.living == Living::Herding, start.founders() as usize));
                assert!(t.cells.contains(&p.seat) && p.name.as_ref().is_none_or(|n| *n == t.name));
                assert!(!matches!(w.land.terrain[p.seat], Terrain::Mountain | Terrain::Sea), "{} starts on ground nobody can live on", t.name);
            }
            for kind in Deposit::ALL {
                let mut lies: Vec<usize> = w.land.mines.iter().filter(|m| m.kind == kind).map(|m| m.cell).collect();
                lies.sort_unstable();
                if let Some(at) = start.ore(kind) {
                    let mut at = at.to_vec();
                    at.sort_unstable();
                    assert_eq!(lies, at, "{} of {}", kind.name(), start.id);
                }
            }
        }
    }

    #[test]
    fn every_river_runs_unbroken_between_dry_banks() {
        for start in STARTS.iter() {
            let land = start.land(100.0, &mut <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(1));
            assert!(start.lie.rivers.iter().all(|&(a, b)| !land.is_sea(a) && !land.is_sea(b) && land.side_between(a, b).is_some()));
            let breaks = start.lie.rivers.windows(2).filter(|w| ![w[0].0, w[0].1].iter().any(|c| [w[1].0, w[1].1].contains(c))).count();
            assert!(breaks < start.lie.rivers.len() / 3, "{}: {breaks} breaks in {:?}", start.id, start.lie.rivers);
            assert!(start.seats().iter().all(|&c| !land.is_sea(c)));
        }
    }

    #[test]
    fn the_land_is_given_and_the_seed_draws_the_rest() {
        let start = named("greece").unwrap();
        let (a, b, again) = (world(start, 1), world(start, 2), world(start, 1));
        assert_eq!(a.land.terrain, b.land.terrain);
        assert_eq!((a.fingerprint(), &a.land.fertility[..]), (again.fingerprint(), &again.land.fertility[..]));
        assert_ne!(&a.land.fertility[..], &b.land.fertility[..]);
        assert_ne!(a.fingerprint(), b.fingerprint());
    }

    /// The Latins begin at Rome, even with better soil next door.
    #[test]
    fn everyone_begins_at_home() {
        for start in STARTS.iter() {
            for seed in 0..3 {
                let w = world(start, seed);
                for (t, p) in w.tribes.iter().zip(&start.peoples) {
                    assert!(t.camp == p.seat && t.members.iter().all(|&id| w.sims.iter().any(|s| s.id == id && s.camp == p.seat)), "{} of seed {seed} are not at home", t.name);
                }
            }
        }
    }
    /// Whoever has boats can get from Greece to Crete, over the Cyclades and to Anatolia, as they could then.
    #[test]
    fn boats_go_from_isle_to_isle_all_round_the_aegean() {
        let w = world(named("greece").unwrap(), 1);
        let land = &w.land;
        let seats: Vec<usize> = w.tribes.iter().map(|t| t.cells[0]).collect();
        let far = crate::land::UNREACHABLE;
        assert!(land.distance(seats[0], seats[1]) >= far && land.distance(seats[1], seats[2]) >= far, "the sea lies between them");
        assert!(land.distance(seats[1], seats[3]) < far, "and the Argolid and Thessaly are one country");
        for &a in &seats {
            assert!(seats.iter().all(|&b| land.boat_distance(a, b) < far));
        }
        assert!(land.is_island(seats[0]) && seats[1..].iter().all(|&c| !land.is_island(c)), "only Crete is an island");
    }

    #[test]
    fn greece_begins_in_the_bronze_age_under_its_own_sky() {
        let mut w = world(named("greece").unwrap(), 1);
        assert!(w.sims.iter().any(|s| tech::knows(s.knows, Tech::BronzeWeapon)));
        let mean = |rows: std::ops::Range<usize>| {
            let of: Vec<f32> = (0..w.land.len()).filter(|&c| rows.contains(&(c / w.land.side)) && matches!(w.land.terrain[c], Terrain::Plains)).map(|c| w.land.warmth[c]).collect();
            of.iter().sum::<f32>() / of.len() as f32
        };
        assert!((12.0..15.0).contains(&mean(0..3)) && (17.0..20.0).contains(&mean(28..32)), "{} {}", mean(0..3), mean(28..32));
        assert!(!crate::copper::on(&w), "it is no Cyprus");
        assert_eq!((ended(&w).as_deref(), ground(&w)), (Some("1700 BC"), "the Aegean"));
        for _ in 0..13 {
            w.step();
        }
        assert_eq!(ended(&w).as_deref(), Some("1699 BC"));
        let lands: Vec<&str> = w.offmap.realms.iter().map(|r| r.name.as_str()).collect();
        assert!(!lands.is_empty() && lands.iter().all(|&l| of(&w.cfg).unwrap().beyond().any(|b| b.0 == l)), "{lands:?}");
        assert!(!lands.contains(&"Keftiu") && !lands.contains(&"Ahhiyawa"), "those are here");
        assert!(shown(&w).contains("[\"Greece\",-1699]"));
    }

    /// Eight peoples who speak each their own tongue, and call on the gods of that.
    #[test]
    fn italy_begins_in_the_iron_age_with_its_own_tongues_and_gods() {
        for seed in 0..4 {
            let w = world(named("italy").unwrap(), seed);
            assert!(w.sims.iter().any(|s| tech::knows(s.knows, Tech::Ironworking)));
            let spoken: Vec<&str> = w.tribes.iter().map(|t| w.tongue_name(t.language.family)).collect();
            assert_eq!(spoken, ["Etruscan", "Latin", "Umbrian", "Oscan", "Greek", "Messapic", "Nuragic", "Phoenician"]);
            let lore = levant::lore_of(Tongues::Italy);
            for t in &w.tribes {
                let own: Vec<&str> = lore.tradition(t.language.family).map(|c| c.god).collect();
                assert!(!t.pantheon.is_empty() && t.pantheon.iter().all(|k| levant::god(&w, k.god).is_some_and(|g| own.contains(&g))), "{}", t.name);
            }
            // Those of Cumae and Motya came from lands that still send ships.
            assert!(w.offmap.realms.iter().all(|r| of(&w.cfg).unwrap().beyond().any(|b| b == (r.name.as_str(), r.language.family))));
            assert_eq!((ended(&w).as_deref(), ground(&w)), (Some("750 BC"), "these shores"));
        }
    }

    #[test]
    fn boats_go_from_tuscany_to_sardinia_and_over_the_straits() {
        let w = world(named("italy").unwrap(), 1);
        let seats: Vec<usize> = w.tribes.iter().map(|t| t.cells[0]).collect();
        let far = crate::land::UNREACHABLE;
        for (k, &a) in seats.iter().enumerate() {
            assert!(seats.iter().all(|&b| w.land.boat_distance(a, b) < far), "{} is cut off", w.tribes[k].name);
            assert_eq!(w.land.distance(seats[1], a) >= far, k >= 6, "Sardinia and Sicily, and no others, lie over the sea");
        }
    }

    #[test]
    fn salt_by_the_sea_comes_from_pans_and_elsewhere_from_the_rock() {
        let w = world(named("italy").unwrap(), 1);
        let salt = |rock: bool| w.land.mines.iter().filter(|m| m.kind == Deposit::Salt && m.rock == rock).count();
        assert_eq!((salt(false), salt(true)), (5, 2));
        assert!(w.land.mines.iter().all(|m| m.rock || m.kind == Deposit::Salt));
    }

    #[test]
    fn the_usual_world_is_nowhere_and_has_no_date() {
        let w = World::new(Config { grid: 6, founding_tribes: 2, ..Config::default() }, 1);
        assert_eq!((ended(&w), ground(&w), shown(&w), summary(&w)), (None, "the island", String::new(), None));
        assert!(crate::copper::on(&w) && levant::lands(&w) == levant::LANDS);
    }

    #[test]
    fn years_count_down_to_one_bc_and_up_from_ad_one() {
        assert_eq!([-1699, -1, 0, 1, 2].map(dated), ["1700 BC", "2 BC", "1 BC", "AD 1", "AD 2"].map(String::from));
    }

    /// Whoever else looks for land finds Latium taken, down the coast to Circeo.
    #[test]
    fn latium_is_the_latins_from_the_first_day() {
        let start = named("italy").unwrap();
        for seed in 0..3 {
            let w = world(start, seed);
            assert_eq!(start.peoples[1].home.len(), 7);
            assert!(start.peoples[1].home.iter().all(|c| w.tribes[1].cells.contains(c)));
        }
        let italy = FILES[1].1;
        for (home, why) in [("home 30,24", "doesn't join on"), ("home 19,17 19,17", "twice"), ("home 17,18", "sea")] {
            let e = Start::read("x", &italy.replacen("home    19,17", &format!("{home}\nhome    19,17"), 1)).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
    }
    #[test]
    fn a_start_that_makes_no_sense_says_where() {
        let good = FILES[0].1;
        assert!(Start::read("x", good).is_ok());
        let bad = |from: &str, to: &str| {
            assert!(good.contains(from), "{from}");
            Start::read("x", &good.replacen(from, to, 1)).unwrap_err()
        };
        for (from, to, why) in [
            ("when    1700 BC", "", "\"when\""),
            ("when    1700 BC", "when 0 BC", "no such year"),
            ("age     bronze", "age silver", "\"age\""),
            ("tongues levant", "tongues klingon", "no tongues of \"klingon\""),
            ("tongues levant", "tongues italy", "nobody speaks \"Minoan\""),
            ("Minoan      farming", "Klingon farming", "nobody speaks \"Klingon\""),
            ("Minoan      farming", "Minoan foraging", "farmers first"),
            ("16,29  Keftiu", "0,31 Keftiu", "is sea"),
            ("16,29  Keftiu", "99,1 Keftiu", "no parcel \"99,1\""),
            ("place   16,30 Phaistos", "place   16,29 Phaistos", "that parcel has a name"),
            ("silver  12,16", "gold 12,16", "no ore of \"gold\""),
            ("river   Axios", "riverr Axios", "no such line"),
            ("map\nf ^ f", "map\n^ f", "row 0 of the map has 31"),
            ("map\nf ^ f", "map\nf x f", "a \"x\""),
        ] {
            let told = bad(from, to);
            assert!(told.contains(why), "{told}");
        }
    }

    #[test]
    fn the_live_page_offers_every_start() {
        let page = include_str!("live.html");
        for (i, start) in STARTS.iter().enumerate() {
            assert!(page.contains(&format!("<option value=\"{}\">{}</option>", i + 1, start.told())), "{}", start.told());
            assert_eq!(nth(i as u32 + 1), Some(start));
        }
        let list: String = names().iter().map(|n| format!(",'{n}'")).collect();
        assert!(page.contains(&format!("PLACES=[{list}]")), "{list}");
        assert_eq!(nth(0), None);
    }
}
