//! umarete: a simulation of life, adaptation and reproduction.

mod interrupt;
mod progress;

use clap::{Parser, ValueEnum};
use umarete::eras::Era;
use umarete::politics::{ElectionMethod, Policy};
use rayon::prelude::*;
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use std::time::Instant;
use progress::Progress;
use umarete::world::{self, Config, World};
use umarete::{arrivals, chronicle, god, report, starts};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum ElectionArg {
    Tournament,
    Elder,
    Vote,
    Hereditary,
    /// Run every method and compare them.
    All,
}

/// Lays out `Cli` with a `--no-...` flag for every switch of the table in `world.rs`.
macro_rules! cli_with_switches {
    ( $(#[$sm:meta])* struct Cli { $($fields:tt)* } ; $( $(#[$m:meta])* $name:ident $no:ident $cli:literal; )* ) => {
        $(#[$sm])*
        struct Cli {
            $($fields)*
            $( #[doc = $cli] #[arg(long)] $no: bool, )*
        }

        impl Cli {
            /// Sets every switch of the table as its flag says.
            fn table_switches(&self, c: &mut Config) {
                $( c.$name = !self.$no; )*
            }
        }
    };
}

umarete::switches!(cli_with_switches! { #[derive(Parser, Debug)]
#[command(version, about = "A simulation of life, adaptation and reproduction.", args_override_self = true)]
struct Cli {
    /// Carrying capacity of the whole biome in an average year.
    #[arg(long, default_value_t = 675.0)]
    capacity: f32,
    /// The land is grid x grid parcels of varying fertility: 18 to a side if not
    /// given, or 12 with --no-terrain.
    #[arg(long)]
    grid: Option<usize>,
    /// Kilometres across the map. For a small world with parcels of the usual size: --grid 6 --across 32 --capacity 75.
    #[arg(long, default_value_t = 96.0)]
    across: f32,
    /// Founding tribes, each with its own language and customs, starting in
    /// different corners of the land (1 starts on the best parcel instead).
    #[arg(long, default_value_t = 4, value_parser = clap::value_parser!(u32).range(1..=world::CORNERS as i64))]
    tribes: u32,
    /// Number of founding sims in each founding tribe: 20, or more from the Copper
    /// Age on (see --start-age).
    #[arg(long)]
    population: Option<u32>,
    /// Years to simulate.
    #[arg(long, default_value_t = 100)]
    years: u32,
    /// Random seed of the first run; run N uses seed + N.
    #[arg(long, default_value_t = 1)]
    seed: u64,
    /// Independent runs per election method, executed in parallel.
    #[arg(long, default_value_t = 1)]
    runs: u32,
    /// How tribes choose a chief.
    #[arg(long, value_enum, default_value_t = ElectionArg::Tournament)]
    election: ElectionArg,
    /// Force a food distribution policy instead of letting each chief choose.
    #[arg(long, value_enum)]
    policy: Option<Policy>,
    /// Disable challenges to the chief.
    #[arg(long)]
    no_challenges: bool,
    /// Nobody steals, or attacks anyone over a grudge.
    #[arg(long)]
    no_crime: bool,
    /// Per-allele mutation chance at conception.
    #[arg(long, default_value_t = 0.01)]
    mutation_rate: f64,
    /// Share of the food store that spoils each month.
    #[arg(long, default_value_t = 0.05)]
    spoilage: f32,
    /// Keep everyone foraging: cultivation is never invented.
    #[arg(long)]
    no_farming: bool,
    /// Founding tribes that already farm when they arrive, with cleared fields,
    /// good seed and grain put by; the rest start as foragers. No more than
    /// there are tribes, and none with --no-farming.
    #[arg(long, value_name = "N", default_value_t = 0)]
    farming_tribes: u32,
    /// Founding tribes that arrive with herds to live off, after those that farm.
    #[arg(long, value_name = "N", default_value_t = 0)]
    pastoral_tribes: u32,
    /// The age that founding tribes with fields or herds arrive from, knowing all that
    /// came before it. If --farming-tribes doesn't say how many farm, all without herds do.
    #[arg(long, value_enum, value_name = "AGE", default_value = "stone")]
    start_age: Era,
    /// Begin at a real place and time instead of on an island nobody has heard of: "greece" is
    /// the Aegean in 1700 BC and "italy" Italy in 750 BC. It brings its own land, peoples and age; the rest is up
    /// to the seed.
    #[arg(long, value_name = "PLACE", value_parser = clap::builder::PossibleValuesParser::new(starts::names()),
        conflicts_with_all = ["grid", "across", "capacity", "tribes", "farming_tribes", "pastoral_tribes", "start_age", "no_terrain", "no_levant"])]
    start: Option<String>,
    /// Nobody tames animals or keeps herds.
    #[arg(long)]
    no_husbandry: bool,
    /// Fields never wear out.
    #[arg(long)]
    no_soil: bool,
    /// Nobody gets better at anything but fighting by doing it.
    #[arg(long)]
    no_skills: bool,
    /// The dead are buried and forgotten: nobody is tied to where they lie.
    #[arg(long)]
    no_ancestors: bool,
    /// Nothing is sacred: no faiths, taboos, rites, priests or monuments.
    #[arg(long)]
    no_belief: bool,
    /// Nobody works out how to write: no scribes, ledgers or titles to land.
    #[arg(long)]
    no_writing: bool,
    /// Camps never grow into villages and towns, and nobody digs drains.
    /// Without camps they never do.
    #[arg(long)]
    no_urbanisation: bool,
    /// Nobody works out pottery, irrigation, the plow, masonry, the wheel, the
    /// calendar, physic or ironworking.
    #[arg(long)]
    no_advanced_tech: bool,

    /// Nobody swears themselves to a captain: no warbands, their raids, or
    /// captains who rise to be chief.
    #[arg(long)]
    no_warbands: bool,

    /// Nobody is owned or bound for a debt or a fine: raiders' captives serve
    /// ten years, and there are no concubines, slave trade, runaways or revolts
    #[arg(long)]
    no_bondage: bool,

    /// Writing, metalwork, masonry, the calendar and physic spread by word of
    /// mouth like any other technique, instead of staying with a few masters
    /// and their apprentices.
    #[arg(long)]
    no_castes: bool,

    /// Nobody has a mother tongue of their own: conquered peoples leave no
    /// minorities who speak differently, and nobody resents foreign rule for it.
    #[arg(long)]
    no_tongues: bool,

    /// Camps don't barter, no roads or markets come of it, and whatever is
    /// carried abroad gets there by itself. Without camps there is no trade.
    #[arg(long)]
    no_trade: bool,
    /// Nobody lies in wait along the roads. Without trade or outcasts nobody does.
    #[arg(long)]
    no_bandits: bool,
    /// Nobody works out coins, prices are the same at every market, and there are
    /// no craft guilds, orders of scribes or merchant houses. Without trade there
    /// are none either.
    #[arg(long)]
    no_guilds: bool,
    /// Metal takes no ore or charcoal, coins are struck from food put by, and there
    /// is no salt, no copper and nobody down a mine. Without terrain, fire or wild
    /// food that runs out there is none of it either.
    #[arg(long)]
    no_mining: bool,
    /// Nobody tames horses: no riders, chariots or pack horses. Without herds there
    /// are none either.
    #[arg(long)]
    no_horses: bool,
    /// Nobody has a view of how far some are born above others, and there are no
    /// noble houses. Without rank (see --no-specialists) there are none either.
    #[arg(long)]
    no_hierarchy: bool,
    /// Iron is better than bronze as soon as anyone can work it, and dearer, and
    /// nobody works out steel. Without mining or advanced techniques nobody does
    /// either.
    #[arg(long)]
    no_steel: bool,
    /// Nobody makes tools of metal, and knowing how to work iron is as good as
    /// having them. Without mining there are none either.
    #[arg(long)]
    no_metal_tools: bool,
    /// A mine is empty for good when the best of it is gone, and worn-out weapons are
    /// lost, so that metal runs out in the end.
    #[arg(long)]
    no_lasting_metal: bool,
    /// Nobody is murdered for what they have or the place they hold. People still
    /// kill over grudges.
    #[arg(long)]
    no_murder: bool,
    /// Nobody is carried off for a ransom or to be sold.
    #[arg(long)]
    no_kidnapping: bool,
    /// Nobody plays for stakes.
    #[arg(long)]
    no_gambling: bool,
    /// Nobody sells their company, so taverns have only beer to offer.
    #[arg(long)]
    no_prostitution: bool,
    /// There are no guilds of slavers. Without bondage or guilds there are none
    /// either.
    #[arg(long)]
    no_slavers: bool,
    /// Chiefs take no toll of the trade over their land, and nobody smuggles. Without
    /// trade there are none either.
    #[arg(long)]
    no_tolls: bool,
    /// Bandits and gangs don't fight for pay. Without crews there is nobody to hire.
    #[arg(long)]
    no_mercenaries: bool,
    /// Nobody at court steals from the chief.
    #[arg(long)]
    no_embezzlement: bool,
    /// Nobody brews beer: no taverns or credit from their keepers, no feasts, and no
    /// faith forbids it.
    #[arg(long)]
    no_brewing: bool,
    /// Everybody gets as much out of grain and takes beer as well as everybody else.
    /// Without nutrition they do anyway.
    #[arg(long)]
    no_dietary_genes: bool,
    /// Disasters are far worse and come far more often: volcanoes erupt, tsunamis sweep the coasts,
    /// and rivers drown whole valleys. Does nothing with --no-disasters.
    #[arg(long)]
    apocalyptic: bool,
    /// How many times as soon people work things out: 2 for a history in half the years.
    #[arg(long, default_value_t = 1.0, value_name = "TIMES", value_parser = times)]
    tech_pace: f64,
    /// Everybody has one god and no other, and no two cults ever become one.
    #[arg(long)]
    no_many_gods: bool,

    /// Avengers keep coming one at a time, however many have died of it.
    #[arg(long)]
    no_feud_parties: bool,
    /// The land is a flat grid of squares, without seas, rivers, mountains or
    /// boats.
    #[arg(long)]
    no_terrain: bool,
    /// Big tribes hold together as well as small ones, custom alone picks the
    /// next chief from the last one's people, and nobody leaves over it.
    #[arg(long)]
    no_breakups: bool,
    /// Bands too small to go on never join a neighbour.
    #[arg(long)]
    no_joining: bool,
    /// Exiles whom no tribe takes in die at once, alone. Without camps they do anyway.
    #[arg(long)]
    no_outcasts: bool,
    /// Everyone steals alone, and outcasts don't steal from the tribes.
    #[arg(long)]
    no_crews: bool,
    /// Heads of networks don't order thefts or take food for protection.
    #[arg(long)]
    no_bosses: bool,
    /// Nobody bands together against a boss.
    #[arg(long)]
    no_crackdowns: bool,
    /// Gangs leave each other alone.
    #[arg(long)]
    no_turf: bool,
    /// Tribes don't pay tribute to stronger ones.
    #[arg(long)]
    no_tributaries: bool,
    /// Chiefs need no surplus to lead, nobody is born to rank, and nobody lives
    /// by a craft or by arms alone.
    #[arg(long)]
    no_specialists: bool,
    /// Genes for drinking milk as an adult do nothing.
    #[arg(long)]
    no_lactase: bool,
    /// Nobody falls ill.
    #[arg(long)]
    no_disease: bool,
    /// Food is food: what it is made of matters to nobody's health or choices.
    #[arg(long)]
    no_nutrition: bool,
    /// Nobody works out how to burn land under control.
    #[arg(long)]
    no_fire: bool,
    /// Wild food never runs out, however hard the land is foraged.
    #[arg(long)]
    no_depletion: bool,
    /// Tribes forage all their land alike instead of camping on one parcel.
    #[arg(long)]
    no_camps: bool,
    /// People forage all month however much they have, and hold no more land
    /// than they need.
    #[arg(long)]
    no_restraint: bool,
    /// No free-time war training, labor-intensive war gear, its commissions
    /// or camp fortifications.
    #[arg(long)]
    no_war_prep: bool,
    /// Write the yearly time series of every run to this CSV file.
    #[arg(long)]
    csv: Option<PathBuf>,
    /// Say nothing on stderr about how the run is getting on. Otherwise a line
    /// comes every hundred years, and every ten seconds when those are slow.
    #[arg(long)]
    no_progress: bool,
    /// Write the run as a history to read in a browser: a chart of the peoples,
    /// a map, annals, feuds and lives. With several runs, one file per run.
    #[arg(long)]
    chronicle: Option<PathBuf>,
    /// Step into the world: a file of acts of god, one to a line, each done before the month it
    /// names, such as "y10 drought tribe 2 years 3" (see README.md).
    #[arg(long, value_name = "FILE")]
    acts: Option<PathBuf>,
    /// Write this world down as its settings, seed and acts of god, to run again with --load-world.
    #[arg(long, value_name = "FILE")]
    save_world: Option<PathBuf>,
    /// Run a world written down with --save-world. Whatever else is given goes over what it says,
    /// and acts given with --acts come after its own.
    #[arg(long, value_name = "FILE")]
    load_world: Option<PathBuf>,
} });

/// Arguments that say where to write things, or what to do to a world, not how it works, each
/// with whether a value follows.
const NOT_SETTINGS: [(&str, bool); 7] = [("--acts", true), ("--save-world", true), ("--load-world", true), ("--csv", true), ("--chronicle", true), ("--seed", true), ("--no-progress", false)];

/// The settings a world was run with, as given on the command line, without the program's name.
fn settings(argv: &[String]) -> Result<Vec<String>, String> {
    let mut kept = Vec::new();
    let mut args = argv.iter().skip(1);
    while let Some(a) = args.next() {
        let name = a.split('=').next().unwrap_or(a);
        match NOT_SETTINGS.iter().find(|n| n.0 == name) {
            Some(&(_, value)) => {
                if value && !a.contains('=') {
                    args.next();
                }
            }
            None if a.chars().any(char::is_whitespace) => return Err(format!("can't write down a setting with spaces in it: \"{a}\"")),
            None => kept.push(a.clone()),
        }
    }
    Ok(kept)
}

/// The arguments to run a saved world with: what it says, then whatever else was given now.
fn merged(given: &[String], saved: &god::Saved) -> Vec<String> {
    let mut argv = vec![given.first().cloned().unwrap_or_else(|| "umarete".into())];
    argv.extend(saved.settings.iter().cloned());
    argv.extend(["--seed".to_string(), saved.seed.to_string()]);
    let mut rest = given.iter().skip(1);
    while let Some(a) = rest.next() {
        match a.as_str() {
            "--load-world" => {
                rest.next();
            }
            _ if a.starts_with("--load-world=") => {}
            _ => argv.push(a.clone()),
        }
    }
    argv
}

/// A saved world cannot choose files to read or overwrite on the next run.
fn read_world(text: &str) -> Result<god::Saved, String> {
    let saved = god::Saved::read(text)?;
    for arg in &saved.settings {
        let name = arg.split('=').next().unwrap_or(arg);
        if NOT_SETTINGS.iter().any(|&(option, _)| option == name) {
            return Err(format!("{name} is not a world setting"));
        }
    }
    Ok(saved)
}

/// Whatever goes wrong before a world is begun.
fn give_up(why: String) -> ! {
    eprintln!("error: {why}");
    std::process::exit(2)
}

/// How many times as much as usual: anything from nothing to a hundredfold.
fn times(text: &str) -> Result<f64, String> {
    text.parse().ok().filter(|x| (0.0..=100.0).contains(x)).ok_or_else(|| "a number from 0 to 100, please".into())
}

fn config(cli: &Cli, election: ElectionMethod) -> Config {
    let mut c = Config {
        capacity: cli.capacity,
        grid: cli.grid.unwrap_or(if cli.no_terrain { 12 } else { 18 }),
        founding_tribes: cli.tribes,
        starting_population: cli.population.unwrap_or(arrivals::PEOPLE[cli.start_age as usize]),
        years: cli.years,
        election,
        forced_policy: cli.policy,
        challenges: !cli.no_challenges,
        crime: !cli.no_crime,
        mutation_rate: cli.mutation_rate,
        spoilage: cli.spoilage,
        farming: !cli.no_farming,
        farming_tribes: if cli.no_farming { 0 } else { arrivals::farmers(cli.start_age, cli.farming_tribes, cli.pastoral_tribes.min(cli.tribes), cli.tribes) },
        pastoral_tribes: cli.pastoral_tribes.min(cli.tribes),
        start_era: cli.start_age,
        depletion: !cli.no_depletion,
        camps: !cli.no_camps,
        restraint: !cli.no_restraint,
        war_prep: !cli.no_war_prep,
        fire: !cli.no_fire,
        husbandry: !cli.no_husbandry,
        nutrition: !cli.no_nutrition,
        disease: !cli.no_disease,
        lactase: !cli.no_lactase,
        skills: !cli.no_skills,
        soil: !cli.no_soil,
        // The dead lie at the camps.
        ancestors: !cli.no_ancestors && !cli.no_camps,
        belief: !cli.no_belief,
        writing: !cli.no_writing,
        urbanisation: !cli.no_urbanisation && !cli.no_camps,
        advanced_tech: !cli.no_advanced_tech,
        warbands: !cli.no_warbands,
        bondage: !cli.no_bondage,
        castes: !cli.no_castes,
        tongues: !cli.no_tongues,
        trade: !cli.no_trade && !cli.no_camps,
        // Outcasts need camps too.
        bandits: !cli.no_bandits && !cli.no_trade && !cli.no_outcasts && !cli.no_camps,
        breakups: !cli.no_breakups,
        joining: !cli.no_joining,
        outcasts: !cli.no_outcasts && !cli.no_camps,
        crews: !cli.no_crews && !cli.no_crime,
        bosses: !cli.no_bosses && !cli.no_crews && !cli.no_crime,
        crackdowns: !cli.no_crackdowns && !cli.no_bosses && !cli.no_crews && !cli.no_crime,
        tributaries: !cli.no_tributaries,
        specialists: !cli.no_specialists,
        terrain: !cli.no_terrain,
        guilds: !cli.no_guilds && !cli.no_trade && !cli.no_camps,
        mining: !cli.no_mining,
        horses: !cli.no_horses && !cli.no_husbandry,
        hierarchy: !cli.no_hierarchy && !cli.no_specialists,
        steel: !cli.no_steel && !cli.no_mining && !cli.no_advanced_tech,
        metal_tools: !cli.no_metal_tools && !cli.no_mining,
        lasting_metal: !cli.no_lasting_metal && !cli.no_mining,
        murder: !cli.no_murder && !cli.no_crime,
        kidnapping: !cli.no_kidnapping && !cli.no_crime,
        gambling: !cli.no_gambling && !cli.no_crime,
        prostitution: !cli.no_prostitution && !cli.no_crime,
        slavers: !cli.no_slavers && !cli.no_bondage && !cli.no_guilds && !cli.no_trade && !cli.no_camps,
        tolls: !cli.no_tolls && !cli.no_trade && !cli.no_camps,
        mercenaries: !cli.no_mercenaries && !cli.no_crews && !cli.no_crime && !cli.no_camps,
        embezzlement: !cli.no_embezzlement && !cli.no_crime,
        brewing: !cli.no_brewing && !cli.no_advanced_tech,
        dietary_genes: !cli.no_dietary_genes && !cli.no_nutrition,
        apocalyptic: cli.apocalyptic && !cli.no_disasters,
        tech_pace: cli.tech_pace,
        many_gods: !cli.no_many_gods && !cli.no_belief,
        feud_parties: !cli.no_feud_parties && !cli.no_crime,
        across_km: cli.across,
        turf: !cli.no_turf && !cli.no_bosses && !cli.no_crews && !cli.no_crime,
        ..Config::default()
    };
    cli.table_switches(&mut c);
    match cli.start.as_deref().and_then(starts::named) {
        Some(start) => start.settle(Config { starting_population: cli.population.unwrap_or(start.founders()), ..c }),
        None => c,
    }
}

fn main() -> std::io::Result<()> {
    let given: Vec<String> = std::env::args().collect();
    let mut cli = Cli::parse_from(&given);
    let mut argv = given;
    let mut commands = Vec::new();
    if let Some(path) = &cli.load_world {
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| give_up(format!("{}: {e}", path.display())));
        let saved = read_world(&text).unwrap_or_else(|e| give_up(format!("{}: {e}", path.display())));
        argv = merged(&argv, &saved);
        cli = Cli::parse_from(&argv);
        commands = saved.commands;
    }
    if let Some(path) = &cli.acts {
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| give_up(format!("{}: {e}", path.display())));
        commands.extend(god::read(&text).unwrap_or_else(|e| give_up(format!("{}: {e}", path.display()))));
    }
    if let Some(path) = &cli.save_world {
        let world = god::Saved { settings: settings(&argv).unwrap_or_else(|e| give_up(e)), seed: cli.seed, commands: commands.clone() };
        std::fs::write(path, world.write())?;
        eprintln!("Wrote the world down in {}", path.display());
    }
    let methods: Vec<ElectionMethod> = match cli.election {
        ElectionArg::Tournament => vec![ElectionMethod::Tournament],
        ElectionArg::Elder => vec![ElectionMethod::Elder],
        ElectionArg::Vote => vec![ElectionMethod::Vote],
        ElectionArg::Hereditary => vec![ElectionMethod::Hereditary],
        ElectionArg::All => ElectionMethod::ALL.to_vec(),
    };

    let jobs: Vec<(Config, u64)> = methods
        .iter()
        .flat_map(|&election| {
            let cfg = config(&cli, election);
            (0..cli.runs as u64).map(move |i| (cfg.clone(), cli.seed + i))
        })
        .collect();

    let started = Instant::now();
    let asked_for = jobs.len();
    let progress = Progress::new(!cli.no_progress, cli.years, asked_for);
    interrupt::listen();
    let worlds: Vec<World> = jobs
        .into_par_iter()
        .enumerate()
        .filter_map(|(i, (cfg, seed))| {
            // Once asked to stop, no more runs are begun, though there is always one.
            if i > 0 && interrupt::asked() {
                return None;
            }
            let mut world = World::new(cfg, seed);
            god::ordain(&mut world, &commands);
            world.run_while(|world| {
                progress.year(world);
                !interrupt::asked()
            });
            progress.over(&world, interrupt::asked());
            Some(world)
        })
        .collect();
    interrupt::release();
    let elapsed = started.elapsed();
    if interrupt::asked() {
        let short = worlds.iter().filter(|w| w.month < 12 * cli.years && !w.is_extinct());
        if let Some(year) = short.map(|w| w.month / 12).min() {
            match asked_for {
                1 => eprintln!("Stopped at the end of year {year} of {}; what follows covers the years run.", cli.years),
                _ => eprintln!("Stopped early: {} of {asked_for} runs begun, the shortest to year {year} of {}.", worlds.len(), cli.years),
            }
        }
    }

    for world in &worlds {
        for d in world.god.deeds.iter().filter(|d| d.refused.is_some()) {
            let whose = if worlds.len() > 1 { format!(" in world {}", world.seed) } else { String::new() };
            eprintln!("Refused{whose}: {}, as {}", d.command, d.refused.as_deref().unwrap_or_default());
        }
    }
    if worlds.len() == 1 {
        report::print_run(&worlds[0]);
    } else {
        report::print_comparison(&worlds);
    }
    let sim_count: usize = worlds.iter().map(|w| w.sims.len()).sum();
    eprintln!("\n{} run(s), {} sims total, in {:.2?}", worlds.len(), sim_count, elapsed);
    if let [world] = &worlds[..] {
        eprintln!("Fingerprint of world {} after {} months: {:08x}", world.seed, world.month, world.fingerprint());
    }

    if let Some(path) = cli.csv {
        let mut out = BufWriter::new(File::create(&path)?);
        report::write_csv(&worlds, &mut out)?;
        eprintln!("Wrote yearly time series to {}", path.display());
    }
    if let Some(path) = &cli.chronicle {
        for world in &worlds {
            let out_path = if asked_for == 1 {
                path.clone()
            } else {
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("chronicle");
                path.with_file_name(format!("{stem}-{}.html", world.seed))
            };
            chronicle::write(world, &out_path)?;
            eprintln!("Wrote chronicle ({} events) to {}", world.chronicle.len(), out_path.display());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn people_work_things_out_at_the_usual_pace_unless_told_otherwise() {
        let pace = |args: &[&str]| Cli::try_parse_from([&["umarete"], args].concat()).map(|cli| config(&cli, ElectionMethod::Tournament).tech_pace);
        assert_eq!((pace(&[]).unwrap(), pace(&["--tech-pace", "2"]).unwrap()), (1.0, 2.0));
        assert!(["-1", "NaN", "inf", "fast"].iter().all(|x| pace(&[&format!("--tech-pace={x}")]).is_err()));
    }

    #[test]
    fn the_usual_world_is_the_same_here_as_in_the_browser() {
        let cli = Cli::parse_from(["umarete"]);
        assert_eq!(config(&cli, ElectionMethod::Tournament), Config::default());
    }

    #[test]
    fn a_run_stopped_early_is_the_start_of_the_full_one() {
        let cli = Cli::parse_from("umarete --grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2 --years 12".split(' '));
        let cfg = config(&cli, ElectionMethod::Tournament);
        let csv = |w: &World| {
            let mut out = Vec::new();
            report::write_csv(std::slice::from_ref(w), &mut out).unwrap();
            String::from_utf8(out).unwrap()
        };
        let mut full = World::new(cfg.clone(), 1);
        full.run();
        let mut asked = World::new(cfg.clone(), 1);
        asked.run_while(|_| true);
        assert_eq!((asked.fingerprint(), csv(&asked)), (full.fingerprint(), csv(&full)));

        let stop = AtomicBool::new(false);
        let mut cut = World::new(cfg, 1);
        cut.run_while(|w| {
            // The signal comes in the middle of things and is heeded at the year's end.
            stop.store(w.month / 12 >= 5, Ordering::Relaxed);
            !stop.load(Ordering::Relaxed)
        });
        assert_eq!((cut.month, cut.stats.yearly.len(), cut.borders.len()), (60, 5, full.borders[..5].len()));
        // Columns for lines and customs are fixed for the file, so whole rows match.
        assert_eq!(csv(&cut).lines().count(), 6);
        assert!(csv(&full).starts_with(&csv(&cut)));
    }

    #[test]
    fn farming_tribes_are_capped_and_need_farming() {
        let tribes = |args: &[&str]| config(&Cli::parse_from([&["umarete"], args].concat()), ElectionMethod::Tournament).farming_tribes;
        assert_eq!(tribes(&[]), 0);
        assert_eq!(tribes(&["--farming-tribes", "2"]), 2);
        assert_eq!(tribes(&["--farming-tribes", "4", "--tribes", "2"]), 2);
        assert_eq!(tribes(&["--farming-tribes", "4", "--no-farming"]), 0);
        assert_eq!(tribes(&["--start-age", "bronze", "--pastoral-tribes", "1"]), 3);
    }

    #[test]
    fn settlements_can_be_switched_off_and_need_camps() {
        let on = |args: &[&str]| config(&Cli::parse_from([&["umarete"], args].concat()), ElectionMethod::Tournament).urbanisation;
        assert!(on(&[]) && on(&["--no-disease"]));
        assert!(!on(&["--no-urbanisation"]) && !on(&["--no-camps"]));
    }

    #[test]
    fn advanced_techniques_can_be_switched_off() {
        let on = |args: &[&str]| config(&Cli::parse_from([&["umarete"], args].concat()), ElectionMethod::Tournament).advanced_tech;
        assert!(on(&[]) && on(&["--no-urbanisation"]) && !on(&["--no-advanced-tech"]));
    }

    #[test]
    fn warbands_can_be_switched_off() {
        let on = |args: &[&str]| config(&Cli::parse_from([&["umarete"], args].concat()), ElectionMethod::Tournament).warbands;
        assert!(on(&[]) && on(&["--no-advanced-tech"]) && !on(&["--no-warbands"]));
    }

    #[test]
    fn bondage_can_be_switched_off() {
        let on = |args: &[&str]| config(&Cli::parse_from([&["umarete"], args].concat()), ElectionMethod::Tournament).bondage;
        assert!(on(&[]) && on(&["--no-warbands"]) && !on(&["--no-bondage"]));
    }

    #[test]
    fn castes_can_be_switched_off() {
        let on = |args: &[&str]| config(&Cli::parse_from([&["umarete"], args].concat()), ElectionMethod::Tournament).castes;
        assert!(on(&[]) && on(&["--no-bondage"]) && !on(&["--no-castes"]));
    }

    #[test]
    fn tongues_can_be_switched_off() {
        let on = |args: &[&str]| config(&Cli::parse_from([&["umarete"], args].concat()), ElectionMethod::Tournament).tongues;
        assert!(on(&[]) && on(&["--no-castes"]) && !on(&["--no-tongues"]));
    }

    #[test]
    fn terrain_can_be_switched_off_and_sets_the_size_of_the_map() {
        let on = |args: &[&str]| {
            let cfg = config(&Cli::parse_from([&["umarete"], args].concat()), ElectionMethod::Tournament);
            (cfg.terrain, cfg.grid)
        };
        assert_eq!((on(&[]), on(&["--no-terrain"])), ((true, 18), (false, 12)));
        assert_eq!((on(&["--grid", "14"]), on(&["--no-terrain", "--grid", "14"])), ((true, 14), (false, 14)));
    }

    #[test]
    fn guilds_can_be_switched_off_and_need_trade() {
        let on = |args: &[&str]| config(&Cli::parse_from([&["umarete"], args].concat()), ElectionMethod::Tournament).guilds;
        assert!(on(&[]) && on(&["--no-bandits"]) && on(&["--no-urbanisation"]));
        assert!(!on(&["--no-guilds"]) && !on(&["--no-trade"]) && !on(&["--no-camps"]));
    }

    #[test]
    fn mining_can_be_switched_off() {
        let on = |args: &[&str]| config(&Cli::parse_from([&["umarete"], args].concat()), ElectionMethod::Tournament).mining;
        assert!(on(&[]) && on(&["--no-guilds"]) && !on(&["--no-mining"]));
    }

    #[test]
    fn steel_can_be_switched_off_and_needs_mining_and_advanced_techniques() {
        let on = |args: &[&str]| config(&Cli::parse_from([&["umarete"], args].concat()), ElectionMethod::Tournament).steel;
        assert!(on(&[]) && on(&["--no-horses"]) && !on(&["--no-steel"]));
        assert!(!on(&["--no-mining"]) && !on(&["--no-advanced-tech"]));
    }

    #[test]
    fn lasting_metal_can_be_switched_off_and_needs_mining() {
        let on = |args: &[&str]| config(&Cli::parse_from([&["umarete"], args].concat()), ElectionMethod::Tournament).lasting_metal;
        assert!(on(&[]) && on(&["--no-metal-tools"]) && !on(&["--no-lasting-metal"]) && !on(&["--no-mining"]));
    }

    #[test]
    fn vices_and_worse_crimes_can_be_switched_off() {
        let on = |args: &[&str]| {
            let c = config(&Cli::parse_from([&["umarete"], args].concat()), ElectionMethod::Tournament);
            [c.murder, c.kidnapping, c.gambling, c.prostitution, c.slavers, c.tolls, c.mercenaries, c.embezzlement, c.brewing, c.feud_parties]
        };
        assert_eq!(on(&[]), [true; 10]);
        assert_eq!(on(&["--no-crime"]), [false, false, false, false, true, true, false, false, true, false]);
        assert_eq!(on(&["--no-trade"]), [true, true, true, true, false, false, true, true, true, true]);
        for (k, flag) in ["--no-murder", "--no-kidnapping", "--no-gambling", "--no-prostitution", "--no-slavers", "--no-tolls", "--no-mercenaries", "--no-embezzlement", "--no-brewing", "--no-feud-parties"].into_iter().enumerate() {
            assert_eq!(on(&[flag]), std::array::from_fn(|i| i != k), "{flag}");
        }
    }

    #[test]
    fn bodies_and_minds_can_be_switched_off() {
        // Every switch of the table in `world.rs`, then two written out by hand.
        let on = |args: &[&str]| {
            let c = config(&Cli::parse_from([&["umarete"], args].concat()), ElectionMethod::Tournament);
            let mut all: Vec<bool> = c.table_switches().into_iter().map(|(_, on)| on).collect();
            all.extend([c.dietary_genes, c.many_gods]);
            all
        };
        let names: Vec<&str> = Config::default().table_switches().into_iter().map(|(name, _)| name).collect();
        let flags: Vec<String> = names.iter().map(|n| format!("--no-{}", n.replace('_', "-"))).chain(["--no-dietary-genes".to_string(), "--no-many-gods".to_string()]).collect();
        assert!(flags.len() > 100, "{}", flags.len());
        assert!(on(&[]).iter().all(|&x| x));
        for (k, flag) in flags.iter().enumerate() {
            assert_eq!(on(&[flag]), (0..flags.len()).map(|i| i != k).collect::<Vec<_>>(), "{flag}");
        }
        let genes = names.len();
        assert_eq!(on(&["--no-nutrition"]), (0..flags.len()).map(|i| i != genes).collect::<Vec<_>>());
        // The table is kept in order of name, so that switches added side by side land apart.
        assert!(names.windows(2).all(|p| p[0] < p[1]), "{names:?}");
    }

    #[test]
    fn the_end_of_the_world_has_to_be_asked_for_and_needs_disasters() {
        let on = |args: &[&str]| {
            let cfg = config(&Cli::parse_from([&["umarete"], args].concat()), ElectionMethod::Tournament);
            (cfg.disasters, cfg.apocalyptic)
        };
        assert_eq!((on(&[]), on(&["--apocalyptic"])), ((true, false), (true, true)));
        assert_eq!((on(&["--no-disasters"]), on(&["--no-disasters", "--apocalyptic"])), ((false, false), (false, false)));
    }

    #[test]
    fn metal_tools_can_be_switched_off_and_need_mining() {
        let on = |args: &[&str]| config(&Cli::parse_from([&["umarete"], args].concat()), ElectionMethod::Tournament).metal_tools;
        assert!(on(&[]) && on(&["--no-horses"]) && !on(&["--no-metal-tools"]) && !on(&["--no-mining"]));
    }

    #[test]
    fn horses_and_hierarchy_can_be_switched_off() {
        let on = |args: &[&str]| {
            let cfg = config(&Cli::parse_from([&["umarete"], args].concat()), ElectionMethod::Tournament);
            (cfg.horses, cfg.hierarchy)
        };
        assert_eq!([on(&[]), on(&["--no-horses"]), on(&["--no-hierarchy"])], [(true, true), (false, true), (true, false)]);
        assert_eq!([on(&["--no-husbandry"]), on(&["--no-specialists"])], [(false, true), (true, false)], "nor without what they build on");
    }

    #[test]
    fn trade_and_bandits_can_be_switched_off() {
        let on = |args: &[&str]| {
            let cfg = config(&Cli::parse_from([&["umarete"], args].concat()), ElectionMethod::Tournament);
            (cfg.trade, cfg.bandits)
        };
        assert_eq!((on(&[]), on(&["--no-urbanisation"])), ((true, true), (true, true)));
        assert_eq!((on(&["--no-bandits"]), on(&["--no-outcasts"])), ((true, false), (true, false)));
        assert_eq!((on(&["--no-trade"]), on(&["--no-camps"])), ((false, false), (false, false)));
    }

    fn args(line: &str) -> Vec<String> {
        line.split(' ').map(String::from).collect()
    }

    #[test]
    fn saved_settings_cannot_name_files() {
        for flag in ["--acts", "--load-world", "--save-world", "--csv", "--chronicle"] {
            for sep in [" ", "="] {
                assert!(read_world(&format!("settings --grid 6 {flag}{sep}file")).is_err());
            }
        }
        let cli = Cli::parse_from(args("umarete --load-world old --load-world=w.txt"));
        assert_eq!(cli.load_world, Some(PathBuf::from("w.txt")));
    }

    #[test]
    fn a_world_is_written_down_without_where_its_output_goes() {
        let argv = args("umarete --grid 6 --csv out.csv --seed 9 --acts=acts.txt --no-progress --years 20 --chronicle h.html --save-world w.txt --no-crime");
        assert_eq!(settings(&argv).unwrap(), args("--grid 6 --years 20 --no-crime"));
        assert!(settings(&["umarete".into(), "--policy=a b".into()]).is_err());
    }

    #[test]
    fn a_saved_world_runs_again_as_it_was_and_what_is_given_now_goes_over_it() {
        let first = args("umarete --grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2 --years 10 --seed 4");
        let commands = god::read("y2 drought all years 2\ny4 strike chief 0\ny5 strangers 8 at 0,0\ny6 teach tribe 1 cordage").unwrap();
        let saved = god::Saved { settings: settings(&first).unwrap(), seed: 4, commands: commands.clone() };
        let again = read_world(&saved.write()).unwrap();
        let argv = merged(&args("umarete --load-world w.txt --csv out.csv"), &again);
        assert_eq!(argv, args("umarete --grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2 --years 10 --seed 4 --csv out.csv"));
        let run = |argv: &[String], commands: &[god::Command]| {
            let cli = Cli::parse_from(argv);
            let mut w = World::new(config(&cli, ElectionMethod::Tournament), cli.seed);
            god::ordain(&mut w, commands);
            w.run();
            (w.fingerprint(), w.chronicle.len(), w.god.deeds.clone())
        };
        assert_eq!(run(&argv, &again.commands), run(&first, &commands));
        // Anything given now counts for more than what was written down.
        let longer = Cli::parse_from(merged(&args("umarete --years 30 --load-world=w.txt --seed 5"), &again));
        assert_eq!((longer.years, longer.seed, longer.grid), (30, 5, Some(6)));
    }
}
