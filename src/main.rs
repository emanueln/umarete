//! umarete: a simulation of life, adaptation and reproduction.

mod combat;
mod culture;
mod exchange;
mod food;
mod genes;
mod intertribal;
mod land;
mod life;
mod marriage;
mod names;
mod politics;
mod report;
mod sim;
mod social;
mod tech;
mod world;

use clap::{Parser, ValueEnum};
use politics::{ElectionMethod, Policy};
use rayon::prelude::*;
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use std::time::Instant;
use world::{Config, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum ElectionArg {
    Tournament,
    Elder,
    Vote,
    Hereditary,
    /// Run every method and compare them.
    All,
}

#[derive(Parser, Debug)]
#[command(version, about = "A simulation of life, adaptation and reproduction.")]
struct Cli {
    /// Carrying capacity of the whole biome in an average year.
    #[arg(long, default_value_t = 300.0)]
    capacity: f32,
    /// The land is a grid x grid square of parcels of varying fertility.
    #[arg(long, default_value_t = 8)]
    grid: usize,
    /// Number of founding sims.
    #[arg(long, default_value_t = 20)]
    population: u32,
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
    /// Per-allele mutation chance at conception.
    #[arg(long, default_value_t = 0.01)]
    mutation_rate: f64,
    /// Share of the food store that spoils each month.
    #[arg(long, default_value_t = 0.05)]
    spoilage: f32,
    /// Write the yearly time series of every run to this CSV file.
    #[arg(long)]
    csv: Option<PathBuf>,
}

fn main() -> std::io::Result<()> {
    let cli = Cli::parse();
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
            let cfg = Config {
                capacity: cli.capacity,
                grid: cli.grid,
                starting_population: cli.population,
                years: cli.years,
                election,
                forced_policy: cli.policy,
                challenges: !cli.no_challenges,
                mutation_rate: cli.mutation_rate,
                spoilage: cli.spoilage,
            };
            (0..cli.runs as u64).map(move |i| (cfg.clone(), cli.seed + i))
        })
        .collect();

    let started = Instant::now();
    let worlds: Vec<World> = jobs
        .into_par_iter()
        .map(|(cfg, seed)| {
            let mut world = World::new(cfg, seed);
            world.run();
            world
        })
        .collect();
    let elapsed = started.elapsed();

    if worlds.len() == 1 {
        report::print_run(&worlds[0]);
    } else {
        report::print_comparison(&worlds);
    }
    let sim_count: usize = worlds.iter().map(|w| w.sims.len()).sum();
    eprintln!("\n{} run(s), {} sims total, in {:.2?}", worlds.len(), sim_count, elapsed);

    if let Some(path) = cli.csv {
        let mut out = BufWriter::new(File::create(&path)?);
        report::write_csv(&worlds, &mut out)?;
        eprintln!("Wrote yearly time series to {}", path.display());
    }
    Ok(())
}
