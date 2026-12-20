//! Text reports and CSV output.

use crate::genes::Trait;
use crate::politics::{ElectionMethod, Policy};
use crate::sim::{DeathCause, Sim};
use crate::world::World;
use std::io::{self, Write};

fn pct(part: u32, whole: u32) -> f32 {
    if whole == 0 { 0.0 } else { 100.0 * part as f32 / whole as f32 }
}

fn mean_years(months: &[u32]) -> f32 {
    if months.is_empty() { 0.0 } else { months.iter().sum::<u32>() as f32 / months.len() as f32 / 12.0 }
}

/// Full report for a single run, in the spirit of the original.
pub fn print_run(world: &World) {
    let s = &world.stats;
    let living: Vec<_> = world.population().collect();
    let dead: u32 = s.deaths.iter().sum();

    println!("============================");
    println!("{}: {} years have passed ({} election, seed {}).", world.tribe.name, world.month / 12, world.cfg.election.name(), world.seed);
    println!("There are {} sims still alive.", living.len());
    println!("There are {} dead sims. {} births.", dead, s.births);

    println!("--------AVERAGE AGE----------");
    if living.is_empty() {
        println!("Everyone is dead. No average age.");
    } else {
        let avg = living.iter().map(|s| s.age as f32).sum::<f32>() / living.len() as f32 / 12.0;
        println!("Average age of living sims: {avg:.1}");
    }

    println!("--------GENETICS-------------");
    let (females, males): (Vec<&Sim>, Vec<&Sim>) = living.iter().copied().partition(|s| s.is_female());
    if females.is_empty() || males.is_empty() {
        println!("One sex has died out. Genetic analysis not performed.");
    } else {
        println!("{:<20}{:>8}{:>8}", "trait", "male", "female");
        for t in Trait::ALL {
            let m = males.iter().map(|s| s.t(t)).sum::<f32>() / males.len() as f32;
            let f = females.iter().map(|s| s.t(t)).sum::<f32>() / females.len() as f32;
            println!("{:<20}{:>8.1}{:>8.1}", t.name(), m, f);
        }
    }

    if s.born_deaths > 0 {
        println!("--------LIFE EXPECTANCY------");
        println!("Average life expectancy (at birth) is {:.1} years.", s.lifespan_total as f32 / s.born_deaths as f32 / 12.0);
    }
    if dead > 0 {
        println!("--------CAUSE OF DEATH-------");
        for cause in DeathCause::ALL {
            println!("{}: {}", cause.label(), s.deaths[cause as usize]);
        }
    }

    println!("--------POLITICS-------------");
    let reigns = world.all_reigns();
    println!("Chiefs: {} (elected after a death: {}, took the seat by challenge: {})", reigns.len(), s.elections, s.successful_challenges);
    println!("Average reign: {:.1} years, longest: {:.1} years", mean_years(&reigns), reigns.iter().max().copied().unwrap_or(0) as f32 / 12.0);
    println!(
        "Challenges: {} ({:.0}% succeeded, {:.1} allies joined per fight)",
        s.challenges,
        pct(s.successful_challenges, s.challenges),
        if s.challenges > 0 { s.allies_in_challenges as f32 / s.challenges as f32 } else { 0.0 }
    );
    match world.tribe.chief {
        Some(c) => {
            let chief = world.sim(c);
            println!(
                "Current chief: {} (age {}, strength {:.0}, ambition {:.0}, generosity {:.0}), ruling for {:.1} years",
                chief.name,
                chief.age / 12,
                chief.t(Trait::Strength),
                chief.t(Trait::Ambition),
                chief.t(Trait::Generosity),
                (world.month - world.tribe.chief_since) as f32 / 12.0
            );
        }
        None => println!("The tribe has no chief."),
    }
    let total_months: u32 = s.policy_months.iter().sum();
    let mix: Vec<String> =
        Policy::ALL.iter().map(|p| format!("{} {:.0}%", p.name(), pct(s.policy_months[*p as usize], total_months))).collect();
    println!("Food policy over time: {}", mix.join(", "));
}

/// One row per election method, averaged over its runs.
pub fn print_comparison(worlds: &[World]) {
    println!("Averages over {} runs per election method:\n", worlds.len() / methods_in(worlds).len().max(1));
    print!("{:<12}{:>9}{:>8}{:>8}{:>10}{:>8}", "election", "survived", "pop", "reign_y", "chal_won", "lifeexp");
    for t in Trait::ALL {
        print!("{:>7}", short(t));
    }
    println!();
    for method in methods_in(worlds) {
        let runs: Vec<&World> = worlds.iter().filter(|w| w.cfg.election == method).collect();
        let n = runs.len() as f32;
        let alive: Vec<&&World> = runs.iter().filter(|w| !w.is_extinct()).collect();
        let pop = runs.iter().map(|w| w.population().count() as f32).sum::<f32>() / n;
        let reigns: Vec<u32> = runs.iter().flat_map(|w| w.all_reigns()).collect();
        let (chal, won) = runs.iter().fold((0, 0), |(c, s), w| (c + w.stats.challenges, s + w.stats.successful_challenges));
        let (life, deaths) = runs.iter().fold((0u64, 0u32), |(l, d), w| (l + w.stats.lifespan_total, d + w.stats.born_deaths));
        print!(
            "{:<12}{:>8.0}%{:>8.1}{:>8.1}{:>9.0}%{:>8.1}",
            method.name(),
            100.0 * alive.len() as f32 / n,
            pop,
            mean_years(&reigns),
            pct(won, chal),
            if deaths > 0 { life as f32 / deaths as f32 / 12.0 } else { 0.0 }
        );
        for t in Trait::ALL {
            let (sum, count) = alive.iter().filter_map(|w| w.stats.yearly.last()).filter(|y| y.population > 0).fold(
                (0.0, 0),
                |(s, c), y| (s + y.trait_means[t as usize], c + 1),
            );
            print!("{:>7.1}", if count > 0 { sum / count as f32 } else { f32::NAN });
        }
        println!();
    }
    println!("\nTrait columns are final means in surviving tribes (founders start at ~50).");
    println!("Policy mix (share of months):");
    for method in methods_in(worlds) {
        let mut months = [0u32; Policy::COUNT];
        for w in worlds.iter().filter(|w| w.cfg.election == method) {
            for p in Policy::ALL {
                months[p as usize] += w.stats.policy_months[p as usize];
            }
        }
        let total = months.iter().sum();
        let mix: Vec<String> = Policy::ALL.iter().map(|p| format!("{} {:.0}%", p.name(), pct(months[*p as usize], total))).collect();
        println!("  {:<12}{}", method.name(), mix.join(", "));
    }
}

fn methods_in(worlds: &[World]) -> Vec<ElectionMethod> {
    ElectionMethod::ALL.into_iter().filter(|m| worlds.iter().any(|w| w.cfg.election == *m)).collect()
}

fn short(t: Trait) -> &'static str {
    match t {
        Trait::FoodSkill => "food",
        Trait::Attractiveness => "attr",
        Trait::Libido => "libido",
        Trait::Strength => "str",
        Trait::Dexterity => "dex",
        Trait::Constitution => "con",
        Trait::Ambition => "amb",
        Trait::Generosity => "gen",
        Trait::Loyalty => "loyal",
        Trait::ParentalInvestment => "parent",
        Trait::Fertility => "fert",
    }
}

/// Yearly time series for every run, for analysis in Python, R, a spreadsheet...
pub fn write_csv(worlds: &[World], out: &mut impl Write) -> io::Result<()> {
    write!(out, "election,seed,year,population,food_store,policy,chief")?;
    for t in Trait::ALL {
        write!(out, ",{}", t.name())?;
    }
    writeln!(out)?;
    for w in worlds {
        for y in &w.stats.yearly {
            write!(
                out,
                "{},{},{},{},{:.3},{},{}",
                w.cfg.election.name(),
                w.seed,
                y.year,
                y.population,
                y.food_store,
                y.policy.name(),
                y.chief.map(|c| c.to_string()).unwrap_or_default()
            )?;
            for m in y.trait_means {
                write!(out, ",{m:.2}")?;
            }
            writeln!(out)?;
        }
    }
    Ok(())
}
