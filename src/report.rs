//! Text reports and CSV output.

use crate::levant;
use crate::interest::{self, Lender};
use crate::market;
use crate::coin;
use crate::pricefix;
use crate::luxury::{self, Luxury};
use crate::reputation;
use crate::speculation;
use crate::statecraft;
use crate::temple_politics;
use crate::companies;
use crate::piracy;
use crate::sieges;
use crate::arms;
use crate::hosts;
use crate::letters;
use crate::civic;
use crate::distinct;
use crate::ships;
use crate::cloth;
use crate::nomads;
use crate::better_farming;
use crate::earthworks;
use crate::homes;
use crate::crops::{self, Crop};
use crate::disasters::{self, Kind};
use crate::eras::{self, Era};
use crate::imitation;
use crate::ancestors;
use crate::bandits;
use crate::belief;
use crate::bondage;
use crate::camp;
use crate::climate;
use crate::culture;
use crate::genes::{self, Gene, Trait};
use crate::guilds::{self, GuildKind};
use crate::diet;
use crate::digestion;
use crate::herds;
use crate::kidnap;
use crate::land::{self, Terrain};
use crate::mining::{self, Deposit};
use crate::murder;
use crate::nobility;
use crate::politics::{ElectionMethod, Policy};
use crate::sim::{DeathCause, Sim, ages};
use crate::skills;
use crate::slavers;
use crate::specialists::{self, Role};
use crate::steel;
use crate::tech::{self, Tech};
use crate::tools;
use crate::urban::{self, Tier};
use crate::warbands;
use crate::wild;
use crate::vice;
use crate::violence::FeudEnd;
use crate::world::{Ending, Founder, World};
use std::collections::BTreeMap;
use std::io::{self, Write};

fn pct(part: u32, whole: u32) -> f32 {
    if whole == 0 { 0.0 } else { 100.0 * part as f32 / whole as f32 }
}

fn mean_years(months: &[u32]) -> f32 {
    if months.is_empty() { 0.0 } else { months.iter().sum::<u32>() as f32 / months.len() as f32 / 12.0 }
}

/// So many of something, by its name for one.
fn some(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// The iron weapons' part of a heavy gear count, left out without the later techniques.
fn iron_built(advanced_tech: bool, built: u32) -> String {
    if advanced_tech { format!(", {built} iron weapons") } else { String::new() }
}

/// Full report for a single run, in the spirit of the original.
pub fn print_run(world: &World) {
    let s = &world.stats;
    let living: Vec<_> = world.population().collect();
    let dead: u32 = s.deaths.iter().sum();

    println!("============================");
    println!("{} years have passed ({} election, seed {}).", world.month / 12, world.cfg.election.name(), world.seed);
    if let Some(line) = crate::starts::summary(world) {
        println!("{line}");
    }
    println!("There are {} sims still alive, in {} tribe(s).", living.len(), world.landed().count());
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
        println!("(dimorphism is carried by both sexes but expressed only in men, as extra strength)");
        if world.cfg.random_ambition {
            println!("(ambition is drawn at random for each person as a 4-roll bell, not inherited)");
        }
    }
    print_makeup(std::slice::from_ref(world));
    print_digestion(std::slice::from_ref(world));
    print_imitation(std::slice::from_ref(world));
    print_lessons(std::slice::from_ref(world));
    print_affairs(std::slice::from_ref(world));
    print_pits(std::slice::from_ref(world));
    print_crops(std::slice::from_ref(world));
    print_disasters(std::slice::from_ref(world));
    print_eras(std::slice::from_ref(world));
    print_homes(std::slice::from_ref(world));
    print_earthworks(std::slice::from_ref(world));
    print_inheritance(std::slice::from_ref(world));
    print_scars(std::slice::from_ref(world));
    print_better_farming(std::slice::from_ref(world));
    print_distinct(std::slice::from_ref(world));
    print_nomads(std::slice::from_ref(world));
    print_cloth(std::slice::from_ref(world));
    print_ships(std::slice::from_ref(world));
    print_civic(std::slice::from_ref(world));
    print_letters(std::slice::from_ref(world));
    print_arms(std::slice::from_ref(world));
    print_sieges(std::slice::from_ref(world));
    print_ravages(std::slice::from_ref(world));
    if let Some(line) = crate::banking::summary(std::slice::from_ref(world)) {
        println!("{line}");
    }
    if let Some(line) = crate::bards::summary(std::slice::from_ref(world)) {
        println!("{line}");
    }
    print_hosts(std::slice::from_ref(world));
    print_piracy(std::slice::from_ref(world));
    if let Some(line) = crate::naval::summary(std::slice::from_ref(world)) {
        println!("{line}");
    }
    print_companies(std::slice::from_ref(world));
    print_statecraft(std::slice::from_ref(world));
    print_temple(std::slice::from_ref(world));
    crate::realms::report(std::slice::from_ref(world));
    crate::satraps::report(std::slice::from_ref(world));
    crate::socii::report(std::slice::from_ref(world));
    print_reputation(std::slice::from_ref(world));
    print_purses(std::slice::from_ref(world));
    print_wares(std::slice::from_ref(world));
    crate::money::print(std::slice::from_ref(world));
    crate::ores::print(std::slice::from_ref(world));
    crate::household::print(std::slice::from_ref(world));
    crate::salvage::print(std::slice::from_ref(world));
    print_interest(std::slice::from_ref(world));
    print_speculation(std::slice::from_ref(world));
    print_pricefix(std::slice::from_ref(world));
    print_luxuries(std::slice::from_ref(world));
    if let Some(line) = crate::servants::summary(std::slice::from_ref(world)) {
        println!("{line}");
    }

    let years = s.yearly.iter().filter(|y| y.population > 0).count().max(1) as f32;
    let avg = |f: &dyn Fn(&crate::world::YearSnapshot) -> f32| s.yearly.iter().filter(|y| y.population > 0).map(f).sum::<f32>() / years;
    println!("--------FOOD-----------------");
    println!(
        "In an average month: {:.0}% of adults hungry and {:.0}% with full reserves; population at {:.0}% of what the land feeds",
        100.0 * avg(&|y| y.hungry),
        100.0 * avg(&|y| y.well_fed),
        100.0 * avg(&|y| y.crowding)
    );

    if s.born_deaths > 0 {
        println!("--------LIFE EXPECTANCY------");
        if let Some(e0) = crate::world::life_table(&s.deaths_by_age, &s.years_by_age) {
            println!("Life expectancy at birth, from deaths and years lived at each age over the run: {e0:.1} years.");
        }
        println!("Average age at death: {:.1} years.", s.lifespan_total as f32 / s.born_deaths as f32 / 12.0);
    }
    if dead > 0 {
        println!("--------CAUSE OF DEATH-------");
        for cause in DeathCause::ALL.into_iter().filter(|&c| (c != DeathCause::MineAccident || crate::mining::on(world)) && (c != DeathCause::Murder || murder::on(world) || kidnap::on(world)) && (c != DeathCause::Disaster || world.cfg.disasters) && (c != DeathCause::Drowned || ships::on(world)) && c != DeathCause::Departed && (c != DeathCause::Struck || s.deaths[c as usize] > 0) && (c != DeathCause::Exposed || crate::families::on(world)) && (c != DeathCause::Sacrificed || crate::sacrifice::on(world)) && (c != DeathCause::Witch || crate::witchcraft::on(world))) {
            let label = if cause == DeathCause::Disaster && world.cfg.apocalyptic { "Killed by floods, fires, earthquakes, eruptions and tsunamis" } else { cause.label() };
            println!("{label}: {}", s.deaths[cause as usize]);
        }
    }

    println!("--------POLITICS-------------");
    let reigns = world.all_reigns();
    let tribe_months: u32 = s.policy_months.iter().sum();
    println!("Time without a chief: {:.0}% of tribe-months", pct(s.chiefless_months, tribe_months));
    println!(
        "Claims for leadership: {} (accepted by consent: {}, won by force: {}, defeated: {}, backed down: {})",
        s.claims,
        s.claims_accepted,
        s.claims_won,
        s.claims - s.claims_accepted - s.claims_won - s.claims_backed_down,
        s.claims_backed_down
    );
    println!("Chiefs who died in office: succeeded by custom {}, left no heir {}", s.successions, s.lapses);
    println!(
        "Chiefs: {} (took the seat by force: {}, deposed by someone with no following: {})",
        reigns.len(),
        s.successful_challenges + s.defiant_won - s.depositions,
        s.depositions
    );
    println!("Average reign: {:.1} years, longest: {:.1} years", mean_years(&reigns), reigns.iter().max().copied().unwrap_or(0) as f32 / 12.0);
    if world.cfg.epithets {
        let ((rulers, of_rulers), (others, of_others)) = crate::epithets::shares(world);
        let best = crate::epithets::best_known(world, 6);
        println!(
            "Epithets: {rulers} of {of_rulers} who ruled ({:.0}%) and {others} of {of_others} others born ({:.2}%) earned one{}",
            pct(rulers as u32, of_rulers as u32),
            100.0 * others as f64 / of_others.max(1) as f64,
            if best.is_empty() { String::new() } else { format!("; among them {}", best.join(", ")) }
        );
    }
    println!(
        "Challenges: {} ({:.0}% succeeded, {} accepted without a fight, {:.1} allies joined per fight)",
        s.challenges,
        pct(s.successful_challenges, s.challenges),
        s.challenges_accepted,
        s.allies_in_challenges as f32 / (s.challenges - s.challenges_accepted).max(1) as f32
    );
    println!("Lone challenges (no one rallied): {} ({} succeeded)", s.lone_challenges, s.lone_successes);
    println!(
        "Tribute to chiefs: {:.0} food paid ({:.0}% of what was asked), {:.0} given back to the hungry; {:.0}% of heads defiant in a month",
        s.tribute_paid,
        if s.tribute_asked > 0.0 { 100.0 * s.tribute_paid / s.tribute_asked } else { 0.0 },
        s.relief,
        pct(s.tribute_defied, s.tribute_months)
    );
    println!(
        "Hungry children: {:.0} food from their parents' reserves; patrons asked {} times, {:.0}% gave ({:.0} food), {} refusals; orphans taken in {} times",
        s.fed_by_parents,
        s.appeals,
        pct(s.appeals_fed, s.appeals),
        s.appeal_food,
        s.appeals_refused,
        s.orphans_taken_in
    );
    println!(
        "Defiant heads confronted: {} bought off, {} beaten and made clients, {} took the seat",
        s.defiant_bought_off, s.defiant_beaten, s.defiant_won
    );
    println!("Concessions won by factions: {} over food, {} over customs", s.concessions, s.custom_concessions);
    println!(
        "Network lending: {:.0} food lent, {:.0} lost to defaults ({:.0}%); marriage alliances formed: {}",
        s.lent,
        s.defaulted,
        if s.lent > 0.0 { 100.0 * s.defaulted / s.lent } else { 0.0 },
        s.alliances_formed
    );
    println!(
        "Factions that split off: {} ({} migrated to open land); tribes died out or conquered: {}",
        s.splits, s.migrations, s.tribes_extinct
    );
    let lieutenants_per_network =
        if s.network_months > 0 { s.lieutenant_months as f32 / s.network_months as f32 } else { 0.0 };
    let following_size =
        if s.lieutenant_months > 0 { s.lieutenant_followers as f32 / s.lieutenant_months as f32 } else { 0.0 };
    println!(
        "Lieutenants: {:.2} per network, {:.1} in their following on average; {:.0}% of lieutenant-months restless; deepest network {} levels",
        lieutenants_per_network,
        following_size,
        pct(s.restless_lieutenant_months, s.lieutenant_months),
        s.deepest_network
    );
    println!(
        "Lieutenant moves: {} defected to rivals, {} broke away; {} people moved in all",
        s.lieutenant_defections, s.lieutenant_breakaways, s.lieutenant_followers_moved
    );
    println!(
        "Takeovers inside networks: {} tried ({} accepted without a fight, {} won in a fight)",
        s.takeovers, s.takeovers_accepted, s.takeovers_won
    );
    println!(
        "Exiles: networks: {} forgiven, {} thrown out; tribes: {} forgiven, {} thrown out; {} new tribes founded",
        s.takeovers_forgiven, s.takeovers_thrown_out, s.challenges_forgiven, s.challenges_thrown_out, s.exile_tribes
    );
    println!(
        "Heirs: {} successions contested to the last; {} new chiefs refused, drawing {} more leaders and households away with those who left",
        s.contested_successions, s.chiefs_refused, s.drawn_away
    );
    println!("Failing bands that joined a neighbour: {} ({} people)", s.bands_joined, s.joiners);
    let wild: usize = world.tribes.iter().filter(|t| t.outcast.is_some()).map(|t| world.tribe_population(t).count()).sum();
    println!(
        "Outcasts: {} exiles went into the wild with {} who chose to go along ({:.1} living there in an average month, {wild} now); {} lost to the wild, caught on others' land {} times, {} bands met; {} people let in somewhere, {} of them at home; {} bands took land and became a people",
        s.cast_out_alone,
        s.shared_exile,
        s.outcast_months as f32 / world.month.max(1) as f32,
        s.lost_in_the_wild,
        s.outcasts_caught,
        s.bands_met,
        s.outcasts_let_in,
        s.outcasts_home,
        s.outcasts_settled
    );
    println!(
        "Presses on bosses: {} tried ({} gave in, {} bought off, {} refused)",
        s.presses, s.presses_gave_in, s.presses_bought_off, s.presses_refused
    );
    println!("Inheritances: {} networks passed to their strongest client", s.inheritances);
    println!("Patron prestige accrued: {:.1}", s.patron_prestige);
    println!("Ransoms: {} captives bought back for {:.1} food", s.ransoms, s.ransom_food);

    if crate::families::on(world) {
        println!("{}", crate::families::line(world));
    }
    print_crime(world);

    println!("--------BETWEEN TRIBES-------");
    println!("Land claimed by expanding tribes: {} parcels", s.expansions);
    println!(
        "Raids: {} ({} succeeded), {} captives taken, {:.0} food carried off",
        s.raids, s.raids_won, s.captives, s.loot
    );
    println!(
        "Captives: {} girls and women ({} married to a raider), {} boys and men; on a captor's death {} passed to an heir, {} went free",
        s.female_captives,
        s.captive_wives,
        s.captives - s.female_captives,
        s.captives_inherited,
        s.captives_freed
    );
    println!("Goods carried off in raids: {} units", s.goods_looted);
    println!("Fights over land: {} ({} parcels taken)", s.land_fights, s.land_fights_won);
    println!("Wars of conquest: {} won, {} failed", s.conquests, s.conquests_failed);
    let [m, w, c] = s.massacred;
    println!("Killed in the camp after raids: {m} men, {w} women, {c} children ({} tribes wiped out)", s.tribes_wiped_out);
    let fate = |k: usize| format!("{} of {}", s.conquest_spared[k], s.conquest_spared[k] + s.conquest_killed[k]);
    println!(
        "Spared at a conquest: {} men, {} women, {} children; {} women taken as wives",
        fate(0),
        fate(1),
        fate(2),
        s.conquest_wives
    );
    println!(
        "Kinship in war: average relatedness of attacked tribes {:.2}; {:.0}% of attacks on close kin tribes; {} people saved by a relative",
        if s.attacks > 0 { s.attack_relatedness / s.attacks as f32 } else { 0.0 },
        pct(s.attacks_on_kin, s.attacks),
        s.saved_by_kin
    );
    println!(
        "Marriages across tribes: {}; sims who fled hunger to a neighbour: {} ({} households turned away)",
        s.intermarriages, s.emigrants, s.refused
    );
    let partners: usize = living.iter().map(|s| s.gift_partners.len()).sum::<usize>() / 2;
    println!(
        "Gift partners across tribes: {} pacts made ({} with kin left behind), {} now, {} broken by a refusal",
        s.gift_partnerships, s.kin_partnerships, partners, s.gift_partnerships_broken
    );
    println!(
        "Hungry sims fed by a partner: {} times, {:.0} food, carried {:.1} parcels on average; {} of those were repaying an earlier gift",
        s.famine_help,
        s.famine_food,
        if s.famine_food > 0.0 { s.famine_distance / s.famine_food } else { 0.0 },
        s.famine_help_returned
    );
    let hostile = world.relations.values().filter(|&&r| r < -0.2).count();
    let friendly = world.relations.values().filter(|&&r| r > 0.2).count();
    println!("Relations now: {hostile} hostile pairs, {friendly} friendly pairs");

    println!("--------MARRIAGE-------------");
    let men: Vec<&&Sim> = living.iter().filter(|s| s.is_adult() && !s.is_female()).collect();
    let married: Vec<&&&Sim> = men.iter().filter(|s| s.partner.is_some()).collect();
    let poly = married.iter().filter(|s| !s.wives.is_empty()).count() as u32;
    let most = married.iter().map(|s| 1 + s.wives.len()).max().unwrap_or(0);
    println!(
        "Adult men now: {:.0}% married, {:.0}% of those with more than one wife (most: {}); {:.0}% unmarried",
        pct(married.len() as u32, men.len() as u32),
        pct(poly, married.len() as u32),
        most,
        pct((men.len() - married.len()) as u32, men.len() as u32)
    );
    println!(
        "Women who married as a co-wife over the run: {} (most wives any man had at once: {})",
        s.co_wives, s.most_wives
    );
    if let (Some(wild), Some(last)) = (&world.land.wild, s.yearly.last()) {
        println!("--------WILD FOOD------------");
        let total = s.wild_food.iter().sum::<f64>().max(1.0);
        let held = |c: &usize| world.land.owner[*c] != crate::land::NO_OWNER;
        let parcels: Vec<usize> = (0..world.land.len()).filter(held).collect();
        for (k, name) in wild::NAMES.iter().enumerate() {
            let low = parcels.iter().filter(|&&c| wild.stock[c][k] < 0.25).count() as u32;
            println!(
                "{:<20} {:>3.0}% of wild food over the run; stocks at {:>3.0}% now, below a quarter on {:.0}% of the land held",
                name,
                100.0 * s.wild_food[k] / total,
                100.0 * last.stocks[k],
                pct(low, parcels.len() as u32)
            );
        }
        println!("Wild grain put into granaries: {:.0}", s.wild_grain);
        println!("Parcels burned under control: {} ({} escapes)", s.fires_set, s.fires_escaped);
    }
    if world.cfg.camps {
        println!("--------CAMPS----------------");
        let stay = |k: usize| s.camp_months[k] as f32 / 12.0 / s.camp_moves[k].max(1) as f32;
        println!(
            "Camps moved {} times, staying {:.1} years at a time on rich parcels and {:.1} on poor ones; {:.0} food left behind for want of hands to carry it",
            s.camp_moves[0] + s.camp_moves[1],
            stay(1),
            stay(0),
            s.left_behind
        );
        print_moves(std::slice::from_ref(world));
        if let Some(last) = s.yearly.last() {
            println!("Camps split {} times and joined {} times; a tribe has {:.1} camps now, and {:.0}% of tribes of 50 or more have several", s.camp_partings, s.camp_joinings, last.camps, 100.0 * last.spread);
        }
        if world.cfg.herding_camps && world.cfg.husbandry {
            println!("Households went off from a farming camp to herd on poorer ground {} times, and their people took {} parcels for them", s.herders_parted, s.herders_claimed);
        }
        println!("Camp heads defied {} judgments from another camp, {} were beaten down for it, and {} camps left to be tribes of their own", s.judgments_defied, s.defiance_crushed, s.camps_left);
    }
    if world.cfg.restraint {
        println!("Adults spent {:.0}% of their foraging time at it, and rested the rest", 100.0 * s.worked / s.adult_turns.max(1) as f64);
    }
    if world.cfg.war_prep {
        let [fw, fl] = s.farm_war;
        println!(
            "Heavy commissions: {} for patrons themselves, {} for clients ({} food paid from stores)",
            s.heavy_commissions[0], s.heavy_commissions[1], s.heavy_commission_food
        );
        if world.cfg.camps {
            let (camps, fortified, mean, on_farm, elsewhere) = camp_forts(world);
            println!(
                "Fortifications: {fortified}/{camps} camps palisaded (avg {mean:.2}); farming camps avg {on_farm:.2} vs {elsewhere:.2} elsewhere; {:.1}% of adult-months on walls (farmers {:.1}%, foragers {:.1}%); defenders behind half-built or better walls won {} of {} battles ({:.0}%)",
                100.0 * s.fort_time / s.adult_turns.max(1) as f64,
                100.0 * s.farmer_fort / s.farmer_turns.max(1) as f64,
                100.0 * s.forager_fort / s.forager_turns.max(1) as f64,
                s.fort_defender_wins,
                s.fort_battles,
                pct(s.fort_defender_wins, s.fort_battles)
            );
        }
        println!(
            "War prep: farmers {:.0}% free ({:.1}% crafting, {:.1}% training, {:.2} heavy gear each) vs foragers {:.0}% free ({:.1}% crafting, {:.1}% training, {:.2} heavy gear each); built {} shields, {} armor, {} bronze weapons{}",
            100.0 * s.farmer_free / s.farmer_turns.max(1) as f64,
            100.0 * s.farmer_craft / s.farmer_turns.max(1) as f64,
            100.0 * s.farmer_train / s.farmer_turns.max(1) as f64,
            s.farmer_heavy as f64 / s.farmer_turns.max(1) as f64,
            100.0 * s.forager_free / s.forager_turns.max(1) as f64,
            100.0 * s.forager_craft / s.forager_turns.max(1) as f64,
            100.0 * s.forager_train / s.forager_turns.max(1) as f64,
            s.forager_heavy as f64 / s.forager_turns.max(1) as f64,
            s.heavy_built[0], s.heavy_built[1], s.heavy_built[2],
            iron_built(world.cfg.advanced_tech, s.heavy_built[3]),
        );
        let [bw, bl] = s.farm_battles;
        let bn = (bw + bl).max(1) as f64;
        println!(
            "Battles (>=20% farming gap): more-farming side won {} of {} ({:.0}%), avg fighter power {:.0} vs {:.0}",
            bw,
            bw + bl,
            pct(bw, bw + bl),
            s.farm_power[0] / bn,
            s.farm_power[1] / bn
        );
        println!(
            "Land fights and conquests between tribes differing in farming: more-farming side won {} of {} ({:.0}%)",
            fw,
            fw + fl,
            pct(fw, fw + fl)
        );
    } else if s.farm_war[0] + s.farm_war[1] > 0 {
        let [fw, fl] = s.farm_war;
        let [bw, bl] = s.farm_battles;
        let bn = (bw + bl).max(1) as f64;
        println!(
            "Battles (>=20% farming gap): more-farming side won {} of {} ({:.0}%), avg fighter power {:.0} vs {:.0}",
            bw,
            bw + bl,
            pct(bw, bw + bl),
            s.farm_power[0] / bn,
            s.farm_power[1] / bn
        );
        println!(
            "Land fights and conquests between tribes differing in farming: more-farming side won {} of {} ({:.0}%)",
            fw,
            fw + fl,
            pct(fw, fw + fl)
        );
    }
    if world.cfg.restraint {
        println!(
            "Poaching: {} trips onto a neighbour's land, {} of them let in, {} caught ({} died of it); {:.0} food brought back",
            s.poach_trips, s.let_in, s.poachers_caught, s.poachers_killed, s.poached
        );
    }
    println!("--------FARMING--------------");
    match &s.first_farm {
        Some((year, tribe)) => println!("First field sown in year {year}, by the {tribe}."),
        None => println!("Nobody has farmed."),
    }
    if let (Some(last), Some(_)) = (s.yearly.last(), &s.first_farm) {
        let mut held: Vec<u32> = living.iter().map(|s| s.fields.iter().map(|f| f.plots).sum()).filter(|&n| n > 0).collect();
        held.sort_unstable();
        println!(
            "Last year: {:.0}% of food was farmed and {:.0}% of adults lived off fields; {} households hold {} plots (median {}, most {}), {:.0} food in their granaries",
            100.0 * last.farmed,
            100.0 * last.farmers,
            held.len(),
            held.iter().sum::<u32>(),
            held.get(held.len() / 2).copied().unwrap_or(0),
            held.last().copied().unwrap_or(0),
            living.iter().map(|s| s.grain).sum::<f32>()
        );
        println!("Over the run: {:.0} food harvested and {:.0} foraged; {:.0} sown again; {} plots cleared, {} passed to an heir", s.crops, s.foraged, s.seed_sown, s.plots_cleared, s.plots_inherited);
        println!(
            "Seed: an average plot feeds {:.2} people now, against {:.2} from wild seed; better seed was given away {} times",
            last.seed,
            crate::farm::WILD_SEED,
            s.seed_gifts
        );
    }
    print_soil(std::slice::from_ref(world));
    if world.cfg.husbandry {
        print_herds(world);
        if world.cfg.horses {
            println!("{}", horses_line(world));
        }
    }
    println!("--------SKILLS---------------");
    print_skills(std::slice::from_ref(world));
    print_ancestors(std::slice::from_ref(world));
    if world.cfg.disease {
        println!("--------SICKNESS-------------");
        print_epidemics(std::slice::from_ref(world));
    }
    if world.cfg.nutrition {
        println!("--------WAYS OF LIFE---------");
        print_ways(std::slice::from_ref(world));
    }
    if world.cfg.terrain {
        println!("--------TERRAIN--------------");
        print_terrain(world);
    }
    println!("--------TECHNOLOGY-----------");
    let adults: Vec<&&Sim> = living.iter().filter(|s| s.is_adult()).collect();
    println!(
        "Months spent tinkering: {}; inventions: {}",
        s.tinkering,
        s.inventions.iter().sum::<u32>()
    );
    let held: Vec<String> = tech::Artifact::ALL
        .iter()
        .filter(|&&a| (world.cfg.advanced_tech || a != tech::Artifact::IronWeapon) && (a != tech::Artifact::CopperWeapon || crate::mining::on(world)) && (a != tech::Artifact::Chariot || world.cfg.horses) && (a != tech::Artifact::SteelWeapon || steel::on(world)) && (!a.is_tool() || tools::on(world)) && (a != tech::Artifact::SteelTools || steel::on(world)) && (!a.tech().is_arms() || arms::on(world)))
        .map(|&a| format!("{} {}", living.iter().map(|s| s.goods[a as usize] as u32).sum::<u32>(), a.name()))
        .collect();
    println!(
        "Goods built: {} ({} worn out); held: {}",
        s.goods_built,
        s.goods_worn,
        held.join(", ")
    );
    println!("Commissions: {} goods made for payers ({} food in wages)", s.commissions, s.commission_wages);
    println!("{:<20}{:>9}{:>14}{:>8}  first invented", "technique", "invented", "adults know", "tribes");
    for t in Tech::ALL.into_iter().filter(|&t| (world.cfg.advanced_tech || !t.is_advanced()) && (world.cfg.terrain || !t.needs_water()) && (world.cfg.guilds || t != Tech::Coinage) && (!matches!(t, Tech::Copperworking | Tech::Saltmaking) || crate::mining::on(world)) && (world.cfg.horses || !t.needs_horses()) && (t != Tech::Steelworking || steel::on(world)) && (t != Tech::Brewing || crate::brewing::on(world)) && (!matches!(t, Tech::Dairying | Tech::CropRotation | Tech::HeavyPlow) || better_farming::on(world)) && (!matches!(t, Tech::Weaving | Tech::Dyeing) || cloth::on(world)) && (!matches!(t, Tech::Sailing | Tech::Shipbuilding) || ships::on(world)) && (!t.is_civic() || civic::on(world)) && (!t.is_arms() || arms::on(world))) {
        let knowers = adults.iter().filter(|s| tech::knows(s.knows, t)).count() as u32;
        let tribes = world
            .tribes
            .iter()
            .filter(|tr| tr.members.iter().any(|&id| world.sim(id).alive && tech::knows(world.sim(id).knows, t)))
            .count();
        let first = match &s.first_invented[t as usize] {
            Some((year, who, tribe)) => format!("year {year}, by {who} of the {tribe}"),
            None => "-".into(),
        };
        println!(
            "{:<20}{:>9}{:>13.0}%{:>8}  {}",
            t.name(),
            s.inventions[t as usize],
            pct(knowers, adults.len() as u32),
            tribes,
            first
        );
    }
    println!(
        "Taught to kin: {}, within networks: {}, to others in the tribe: {}, to other tribes: {}; learned by children from parents: {}, by working the fields: {}, by apprentices: {}",
        s.taught[0], s.taught[1], s.taught[2], s.taught[3], s.child_learned, s.field_learned, s.apprenticeships
    );

    let total_months: u32 = s.policy_months.iter().sum();
    let mix: Vec<String> =
        Policy::ALL.iter().map(|p| format!("{} {:.0}%", p.name(), pct(s.policy_months[*p as usize], total_months))).collect();
    println!("Chiefs' food policy over time (tribe-months; merit when there is no chief): {}", mix.join(", "));

    print_founders(world);
    print_lineage(world);

    println!("--------TRIBES---------------");
    let parcels = world.land.len() as f32;
    let mut tribes: Vec<_> = world.landed().collect();
    tribes.sort_by_key(|t| std::cmp::Reverse(t.members.len()));
    for t in tribes {
        let pop = world.tribe_population(t).count();
        let (factions, largest) = faction_sizes(world, t);
        let chief = match t.chief {
            Some(c) => {
                let c = world.sim(c);
                format!(
                    "chief {} (age {}, amb {:.0}, gen {:.0}, kin {:.0}) for {:.1}y",
                    c.name,
                    c.age / 12,
                    c.t(Trait::Ambition),
                    c.t(Trait::Generosity),
                    c.t(Trait::KinPreference),
                    (world.month - t.chief_since) as f32 / 12.0
                )
            }
            None => "no chief".into(),
        };
        // Members' own views of the customs, on average (adults).
        let adults: Vec<&Sim> = world.tribe_population(t).filter(|s| s.is_adult()).collect();
        let views: culture::Customs =
            std::array::from_fn(|k| {
                if adults.is_empty() {
                    t.customs[k]
                } else {
                    adults.iter().map(|s| s.norms[k]).sum::<f32>() / adults.len() as f32
                }
            });
        // Custom, then the members' average view of it.
        let customs: Vec<String> =
            (0..customs_held(world.cfg.hierarchy)).map(|k| format!("{} {:.2} ({:.2})", culture::NAMES[k], t.customs[k], views[k])).collect();
        let customs = customs.join("  ");
        let known = t.members.iter().fold(0, |k: tech::Knowledge, &id| if world.sim(id).alive { k | world.sim(id).knows } else { k });
        let scale = if world.cfg.terrain && !t.cells.is_empty() {
            let area = t.cells.len() as f32 * world.land.parcel_km2();
            format!(" ({area:.0} km², {:.2}/km²)", pop as f32 / area)
        } else {
            String::new()
        };
        // Eteocypriot is longer than any other family's name.
        let wide = if world.cfg.levant { 11 } else { 10 };
        println!(
            "{:<13} {:<wide$} pop {:>5}  land {:>2} parcels ({:>3.0}%){scale} cap {:>5.0}  cohesion {:.2}  {}  techs {}  {:<9} {} factions (largest {}), {} alliances  {}",
            t.name,
            t.language.name(),
            pop,
            t.cells.len(),
            100.0 * t.cells.len() as f32 / parcels,
            world.land.capacity_of(&t.cells),
            t.cohesion,
            customs,
            known.count_ones(),
            t.policy.name(),
            factions,
            largest,
            t.alliances.len(),
            chief
        );
        let known_for = distinct::known_for(world, t);
        if !known_for.is_empty() {
            println!("{:<13} known for {}", "", distinct::in_words(known_for.into_iter()));
        }
        if world.cfg.specialists {
            let doing = |role| world.tribe_population(t).filter(|s| s.alive && s.role == Some(role)).count();
            println!(
                "{:<13} {}, {:.1} food put by per person over the past year; {}, {}, {} and {}; inequality in stores (Gini) {:.2}",
                "",
                if t.chiefdom { "a chiefdom" } else { "no chiefdom" },
                t.surplus,
                some(doing(Role::Smith), "smith"),
                some(doing(Role::Fighter), "fighter"),
                some(doing(Role::Priest), "priest"),
                some(doing(Role::Scribe), "scribe"),
                specialists::tribe_gini(world, &t.members)
            );
        }
        if world.cfg.writing {
            let fields = || world.tribe_population(t).filter(|s| s.alive).flat_map(|s| &s.fields);
            let plots = |titled: bool| fields().filter(|f| f.titled == titled).map(|f| f.plots).sum::<u32>();
            let (titled, untitled) = (plots(true), plots(false));
            if t.records > 0.0 || titled + untitled > 0 {
                println!(
                    "{:<13} records {:.0}%; {titled} titled and {untitled} untitled plot{}",
                    "",
                    100.0 * t.records,
                    if untitled == 1 { "" } else { "s" }
                );
            }
        }
        if world.cfg.urbanisation {
            println!("{:<13} {}", "", settlement_line(world, t));
        }
        if world.cfg.belief {
            println!("{:<13} {}", "", faith_line(world, t));
        }
        if let Some(line) = rank_line(world, t) {
            println!("{:<13} {line}", "");
        }
        if world.cfg.warbands {
            println!("{:<13} {}", "", warband_line(world, t));
        }
        if world.cfg.bondage {
            println!("{:<13} {}", "", bondage_line(world, t));
        }
        if world.cfg.tongues {
            println!("{:<13} {}", "", tongue_line(world, t));
        }
        if world.cfg.trade {
            println!("{:<13} {}", "", trade_line(world, t));
        }
        if guilds::on(world) {
            println!("{:<13} {}", "", guild_line(world, t));
        }
        if mining::on(world)
            && let Some(line) = mine_line(world, t)
        {
            println!("{:<13} {line}", "");
        }
        if tools::on(world)
            && let Some(line) = tribe_tools_line(world, t)
        {
            println!("{:<13} {line}", "");
        }
    }
    // Bands of outcasts hold no land, so they are not among the tribes above.
    if world.cfg.bandits {
        for (t, h) in bandit_bands(world) {
            println!("{:<13} {}", t.name, hideout_line(world, t, h));
        }
    }
    crate::demography::print(world);
    print_acts_of_god(world);
}

/// What a god was asked to do, and what of it was refused and why. Nothing if nothing was asked.
fn print_acts_of_god(world: &World) {
    let (deeds, waiting) = (&world.god.deeds, world.god.waiting());
    if deeds.is_empty() && waiting == 0 {
        return;
    }
    println!("--------ACTS OF GOD----------");
    let refused = deeds.iter().filter(|d| d.refused.is_some()).count();
    println!("{} done, {refused} refused, {waiting} not reached", deeds.len() - refused);
    for d in deeds {
        match &d.refused {
            None => println!("  {}", d.command),
            Some(why) => println!("  {}: refused, as {why}", d.command),
        }
    }
}

/// Where the living camp, by the ground there, and how thick they are on it. The
/// last two rows overlap the others.
fn print_terrain(world: &World) {
    let land = &world.land;
    let living: Vec<&Sim> = world.population().collect();
    let ways = world.cfg.nutrition;
    print!("{:<11}{:>7}{:>6}{:>10}{:>10}", "", "people", "%", "area km²", "per km²");
    if ways {
        for name in diet::WAY_NAMES {
            print!("{name:>11}");
        }
    }
    println!();
    let row = |name: &str, on: &dyn Fn(usize) -> bool| {
        let area = (0..land.len()).filter(|&c| on(c)).count() as f32 * land.parcel_km2();
        let here: Vec<&&Sim> = living.iter().filter(|s| s.camp != camp::NO_CAMP && on(s.camp)).collect();
        print!(
            "{name:<11}{:>7}{:>5.0}%{area:>10.0}{:>10.2}",
            here.len(),
            pct(here.len() as u32, living.len() as u32),
            if area > 0.0 { here.len() as f32 / area } else { 0.0 }
        );
        if ways {
            for way in 0..diet::WAYS {
                print!("{:>11}", here.iter().filter(|s| s.way as usize == way).count());
            }
        }
        println!();
    };
    for ground in Terrain::ALL.into_iter().filter(|&g| g != Terrain::Sea) {
        row(ground.name(), &|c| land.terrain[c] == ground);
    }
    row("riverbank", &|c| land.has_river(c));
    row("island", &|c| land.is_island(c));
}

/// What came of the lie of the land, and what people have built on it.
fn terrain_line(world: &World) -> String {
    let land = &world.land;
    let t = &world.stats.terrain;
    let dry = (0..land.len()).filter(|&c| !land.is_sea(c)).count();
    let contact = t.first_contact_year.map(|y| format!(", island and mainland first met in year {y}")).unwrap_or_default();
    let standing = land.bridge_edge.iter().map(|e| e.count_ones()).sum::<u32>() / 2;
    let working = (0..land.len()).filter(|&c| urban::mill_runs(world, c)).count();
    format!(
        "Terrain: a map of {:.0} km² ({:.0} km² of it land); {}{contact}; {} built, {standing} standing; {} built, {working} working; {} in the mountains without warm clothes",
        land.len() as f32 * land.parcel_km2(),
        dry as f32 * land.parcel_km2(),
        some(t.sea_crossings as usize, "sea crossing"),
        some(t.bridges_built as usize, "bridge"),
        some(t.mills_built as usize, "water mill"),
        some(t.mountain_cold_months as usize, "person-month")
    )
}

/// The markets on a tribe's land this month, and the roads and tracks across it.
fn trade_line(world: &World, tribe: &crate::world::Tribe) -> String {
    let markets = world.markets.iter().filter(|m| tribe.cells.contains(&m.cell)).count();
    let worn = |least: f32| tribe.cells.iter().filter(|&&c| world.land.road[c] >= least).count();
    let roads = worn(land::ROAD);
    format!(
        "{}; {} and {} across its land",
        some(markets, "market"),
        some(roads, "road parcel"),
        some(worn(land::TRACK) - roads, "track parcel")
    )
}

/// Murders for gain, people carried off, vices, and the trade in slaves.
fn underworld(world: &World) {
    let s = &world.stats;
    if murder::on(world) {
        let m = &s.murder;
        let why: Vec<String> = murder::MOTIVE_NAMES.iter().zip(m.done).filter(|x| x.1 > 0).map(|(name, n)| format!("{n} {name}")).collect();
        println!(
            "Murders: {} of {} tries came off{}; {} by poison, {} of chiefs. {} tries were by someone sent or paid to, {} of them from a gang. {} murderers died trying; the right one was convicted of {}, someone else of {}, and {} were never solved; {} who were behind one were given away",
            m.done.iter().sum::<u32>(),
            m.tried,
            if why.is_empty() { String::new() } else { format!(" ({})", why.join(", ")) },
            m.poisoned,
            m.chiefs,
            m.hired,
            m.by_gangs,
            m.killed_in_defence,
            m.solved,
            m.wrong,
            m.unsolved,
            m.given_away
        );
    }
    if kidnap::on(world) {
        let k = &s.kidnap;
        println!(
            "Kidnappings: {} held for a ransom, {} of them children and {} by outcasts, and {} carried off to be sold; {} tries were seen. {} were ransomed for {:.0} food, {} freed by their people ({} beaten off), {} got away, {} let go, {} sold and {} killed; {} still held. People sold went for {:.0} food",
            k.taken,
            k.children,
            k.by_bands,
            k.snatched,
            k.seen,
            k.ransomed,
            k.ransom,
            k.rescued,
            k.beaten_off,
            k.fled,
            k.let_go,
            k.sold,
            k.killed,
            world.hostages.len(),
            k.price
        );
    }
    let v = &s.vice;
    let now = |trade| vice::kept(world, trade);
    if world.cfg.gambling && world.cfg.crime {
        println!(
            "Games: {} played for {:.0} food; {} cheats caught, {} people ruined, {} beaten and {} bound for what they owed; {} houses opened, {} shut by a chief, {} now",
            v.games,
            v.staked,
            v.cheats,
            v.ruined,
            v.beaten,
            v.bound,
            v.opened[0],
            v.shut[0],
            now(vice::Trade::Gaming)
        );
    }
    if world.cfg.prostitution && world.cfg.crime {
        println!(
            "Company for sale: {} people took it up and {} slaves were made to ({} bought for it), {} do now; {} visits paid {:.0} food, {:.0} of it kept by innkeepers; {} children born of it, {} sicknesses caught, {} hurt by a client, {} whipped",
            v.took_up,
            v.put_to_it + v.bought,
            v.bought,
            world.population().filter(|x| x.sells_company).count(),
            v.visits,
            v.paid,
            v.kept_by_houses,
            v.children,
            v.infected,
            v.hurt,
            v.whipped
        );
    }
    if slavers::on(world) {
        let t = &s.slavers;
        let active = guilds::count(world).0[GuildKind::Slaver as usize];
        let summary = if t.rings_formed > 0 {
            let live_rings = world.guilds.iter().filter(|g| g.ended.is_none() && g.kind == GuildKind::Slaver && g.ring).count();
            format!("{} proto-rings, {} grew into guilds; {active} still active, {live_rings} of them rings, {} outlawed", t.rings_formed, t.upgraded, t.outlawed)
        } else {
            format!("{active} still active, {} outlawed", t.outlawed)
        };
        println!(
            "Slavers: {} formed ({summary}); they bought {} people, caught {} in {} hunts ({} hunters killed) and sold {} for {:.0} food, {} of them to innkeepers",
            some(s.guilds.slaver_formed as usize, "guild"),
            t.bought,
            t.caught,
            t.hunts,
            t.lost,
            t.sold,
            t.sales,
            t.to_taverns
        );
    }
    if crate::brewing::on(world) {
        let t = &s.taverns;
        println!(
            "Taverns: {} opened, {} shut by a chief, {} now; {} months of evenings, {} of them on credit, paid {:.0} food; {} brawls, {} quarrels made up",
            v.opened[1],
            v.shut[1],
            now(vice::Trade::Tavern),
            t.evenings,
            t.on_credit,
            t.paid,
            t.brawls,
            t.made_up
        );
        let t = &s.tabs;
        println!(
            "Tabs: innkeepers sold {:.0} food for coin and lent {:.0}, to the hungry {} times and as seed {} times; they put {:.0} interest on it and got {:.0} back, {:.0} of it from the debtors' patrons; for what people couldn't pay they took {} plots and {} people, {} more were let off, and {} tabs for {:.0} food were never paid; one was owed {:.0}",
            t.sold, t.lent, t.meals, t.seed, t.interest, t.repaid, t.vouched, t.plots, t.bound, t.let_off, t.written_off, t.lost, t.most
        );
        let t = &s.dunning;
        println!(
            "Debts: {} innkeepers took on a gang and {} used their own people, who called on debtors {} times, got {:.0} food out of them and gave {} a beating; {} debtors were taken before a judge, and {} told to pay, {:.0} food at once",
            t.hired, t.own, t.calls, t.wrung, t.beaten, t.pleas, t.granted, t.ordered
        );
        let t = &s.brewing;
        println!(
            "Beer: {:.0} food was brewed and {:.0} of it sold abroad; chiefs gave {} feasts to {} guests, {} of them in lean years, and asked {} chiefs of friends",
            t.brewed, t.sold, t.feasts, t.guests, t.lean, t.friends
        );
    }
    if world.cfg.recourse {
        let t = &s.recourse;
        let (middle, most) = t.middle_and_most();
        println!(
            "Before a ruler shuts a house: {} warnings, after which {} shut their own door and {} gave up selling company; {} licences for {:.0} food, {} thrown out; {} gifts worth {:.0}, {} of them found out; {} patrons had {:.0}; {} keepers hid goods",
            t.warnings, t.closed.iter().sum::<u32>(), t.mended, t.licences, t.fees, t.revoked, t.gifts, t.given, t.exposed, t.patrons, t.shares, t.hid
        );
        println!(
            "When one does: {} hearings and {} let off; {} houses shut with goods taken, {} of them for less than the flat share, {:.0} food in the middle and {:.0} at most; {:.0} kept out of sight, {} hoards found; {} riots, {} drove off the collectors and {} were beaten; {} appeals, {} heard and {:.0} food given back; {} left, {} went on in secret and {} of those were found",
            t.hearings, t.acquitted, t.seized.iter().sum::<u32>(), t.reduced, middle, most, t.kept, t.found, t.riots, t.driven_off, t.beaten, t.appeals, t.won, t.returned, t.fled, t.secret, t.unmasked
        );
    }
    if crate::patronage::on(world) {
        println!("{}", crate::patronage::line(world, &s.patronage));
    }
    if crate::academies::on(world) {
        println!("{}", crate::academies::line(world));
    }
    if crate::ventures::on(world) {
        println!("{}", crate::ventures::line(world, &s.ventures));
    }
    if crate::sea_peoples::on(world) && world.stats.sea_peoples.fleets > 0 {
        println!("{}", crate::sea_peoples::line(world));
    }
    if let Some(line) = crate::offmap::summary(std::slice::from_ref(world)) {
        println!("{line}");
    }
    if let Some(line) = crate::copper::summary(std::slice::from_ref(world)) {
        println!("{line}");
    }
    if let Some(line) = crate::publicworks::summary(std::slice::from_ref(world)) {
        println!("{line}");
    }
    if crate::tolls::on(world) {
        let t = &s.tolls;
        println!(
            "Tolls: {} chiefs took {:.0} food from {} journeys; {} went around them ({} with a gang's help, for {:.0} food) and saved {:.0} food, {} were caught and lost {:.0}: {:+.0} for all of them together",
            t.chiefs, t.taken, t.paid, t.smuggled, t.guided, t.cuts, t.saved, t.caught, t.seized, t.saved - t.cuts - t.seized
        );
    }
    if crate::mercenaries::on(world) {
        let t = &s.mercenaries;
        println!(
            "Mercenaries: bands were hired {} times to attack and {} to defend, {} of them gangs from home, for {:.0} food; {} fighters came, {} died, and their side won {} times; {} took the pay and never came",
            t.attacks, t.defences, t.gangs, t.pay, t.fighters, t.dead, t.won, t.betrayals
        );
    }
    if crate::court::on(world) {
        let t = &s.court;
        let chief_note = if t.chief_times > 0 || t.chief_found > 0 {
            format!("; {} times a chief put by {:.0} food from the common granary (came out {} times)", t.chief_times, t.chief_taken, t.chief_found)
        } else {
            String::new()
        };
        println!(
            "Thieves at court: {} people stole from their chief, {} times and {:.0} food in all; it came out {} times: {} were convicted, {} fled, {} got off, and {} times someone else paid for it{chief_note}",
            t.thieves, t.times, t.taken, t.found_out, t.convicted, t.fled, t.let_off, t.framed
        );
    }
}

/// The guilds, orders and houses whose masters live in a tribe, and the coin its people hold.
fn guild_line(world: &World, tribe: &crate::world::Tribe) -> String {
    let seated: Vec<_> = world.guilds.iter().filter(|g| g.ended.is_none() && g.tribe == tribe.id).collect();
    let coin: f32 = world.tribe_population(tribe).filter(|s| s.alive).map(|s| s.coin).sum();
    let guilds = if seated.is_empty() {
        "no guilds".to_string()
    } else {
        let kind = |k| seated.iter().filter(|g| g.kind == k).count();
        format!(
            "{} craft, {} scribal, {} merchant ({}, {:.1} coin in coffers)",
            kind(GuildKind::Craft),
            kind(GuildKind::Scribal),
            kind(GuildKind::Merchant),
            some(seated.iter().map(|g| g.members.len()).sum(), "member"),
            world.coins(seated.iter().map(|g| g.coffer).sum::<f32>())
        )
    };
    let slavers = seated.iter().filter(|g| g.kind == GuildKind::Slaver).count();
    let guilds = if slavers > 0 { format!("{guilds}, {} of slavers among them", some(slavers, "guild")) } else { guilds };
    let coin = world.coins(coin);
    if coin < 0.05 { guilds } else { format!("{guilds}; its people hold {coin:.1} coin") }
}

/// The mines on a tribe's land that were worked this month, and the ore and salt
/// it has put by. `None` if it has neither a mine that was ever opened nor any stock.
fn mine_line(world: &World, tribe: &crate::world::Tribe) -> Option<String> {
    let held: Vec<_> = world.land.mines.iter().filter(|m| m.opened.is_some() && (!m.exhausted || mining::lasts(world) && m.miners + m.slaves > 0) && world.land.owner[m.cell] == tribe.id).collect();
    let mines: Vec<String> = Deposit::ALL
        .into_iter()
        .filter_map(|kind| {
            let n = held.iter().filter(|m| m.kind == kind && m.miners + m.slaves > 0).count();
            (n > 0).then(|| format!("{n} {}", kind.name()))
        })
        .collect();
    let stock = mining::stock(world, tribe);
    let stock: Vec<String> = Deposit::ALL
        .into_iter()
        .zip(["Cu", "Sn", "Fe", "Ag", "salt"])
        .filter_map(|(kind, short)| {
            let have = stock[kind as usize];
            (have >= 0.05).then(|| if have < 1.0 { format!("{have:.1} {short}") } else { format!("{have:.0} {short}") })
        })
        .collect();
    if held.is_empty() && stock.is_empty() {
        return None;
    }
    let mines = if mines.is_empty() { "none worked".to_string() } else { mines.join(", ") };
    let stock = if stock.is_empty() { "nothing".to_string() } else { stock.join(", ") };
    Some(format!("mines: {mines}; stock: {stock}"))
}

/// Ore and salt, by name, leaving out what there is none of.
fn ores(amounts: mining::Ores) -> String {
    let each: Vec<String> = Deposit::ALL
        .into_iter()
        .filter(|&k| amounts[k as usize] >= 0.5)
        .map(|k| format!("{:.0} {}", amounts[k as usize], k.name()))
        .collect();
    if each.is_empty() { "nothing".to_string() } else { each.join(", ") }
}

/// What was dug, what was made of it, and what it cost.
fn mining_line(world: &World) -> String {
    let t = &world.stats.mining;
    let active = world.land.mines.iter().filter(|m| m.miners + m.slaves > 0).count();
    let opened: u32 = t.opened.iter().sum();
    format!(
        "Mining: {} opened of {} there were ({active} worked now, {} exhausted); dug {}; traded {}; looted {}; {}, {} and {} forged, {:.0} woods' worth of charcoal burned; {:.0} silver and {:.0} copper coin minted; {:.0} bound and {:.0} free miner-months, {} bound and {} free killed, {} of several at once; {} salted",
        some(opened as usize, "mine"),
        some(t.placed.iter().sum::<u32>() as usize, "deposit"),
        t.exhausted,
        ores(t.mined),
        ores(t.traded),
        ores(t.looted),
        some(t.copper_weapons as usize, "copper weapon"),
        some(t.bronze_weapons as usize, "bronze weapon"),
        some(t.iron_weapons as usize, "iron weapon"),
        t.charcoal_burned,
        world.coins(t.silver_coins_minted),
        world.coins(t.copper_coins_minted),
        t.slave_months,
        t.free_months,
        t.bound_deaths,
        t.free_deaths,
        some(t.collapses as usize, "collapse"),
        some(t.salted_months as usize, "tribe-month")
    ) + &if mining::lasts(world) { format!("; {} of it poor ore, and {} melted down again", ores(t.poor), ores(t.scrapped)) } else { String::new() }
}

/// How the metals followed one another: when each first went into a weapon, how
/// many were made, and who holds them now.
fn arms_line(world: &World) -> String {
    let (held, armed) = steel::held(world);
    let first = world.stats.steel.first_forged;
    let made = world.stats.mining.weapons();
    let each = (0..steel::METALS.len()).map(|k| {
        let name = steel::METALS[k].name();
        first[k].map_or_else(|| format!("no {name}"), |year| format!("{} {name} from year {year} on, {} held now", made[k], held[k]))
    });
    format!("Arms: {}; {:.0}% of the grown-ups hold one", each.collect::<Vec<_>>().join("; "), 100.0 * armed)
}

/// So many of each tier of tools, leaving out those there are none of.
fn sets(n: tools::PerTier) -> String {
    let each: Vec<String> = tools::TIERS.iter().zip(n).filter(|x| x.1 > 0).map(|(t, n)| format!("{n} {}", t.name)).collect();
    if each.is_empty() { "none".to_string() } else { each.join(", ") }
}

/// Metal tools made over the run, who has them, and what they were good for.
fn tools_line(world: &World) -> String {
    let t = &world.stats.tools;
    let [farmers, miners] = tools::equipped(world);
    format!(
        "Metal tools: {} forged ({} by smiths), {} worn out and {} sold; held now: {}, by {:.0}% of farming households and {:.0}% of miners; {:.0} food more from the fields and {:.0} ore more from the mines",
        sets(t.forged),
        t.by_smiths,
        sets(t.worn),
        sets(t.sold),
        sets(tools::count(world.population())),
        100.0 * farmers,
        100.0 * miners,
        t.grain,
        t.ore
    )
}

/// The metal tools a tribe has, if any.
fn tribe_tools_line(world: &World, tribe: &crate::world::Tribe) -> Option<String> {
    let held = tools::count(world.tribe_population(tribe));
    (held.iter().sum::<u32>() > 0).then(|| format!("metal tools: {}", sets(held)))
}

/// The bands of outcasts with people in them who live off the roads.
fn bandit_bands(world: &World) -> impl Iterator<Item = (&crate::world::Tribe, &bandits::Hideout)> {
    world
        .tribes
        .iter()
        .filter(|t| world.tribe_population(t).next().is_some())
        .filter_map(|t| Some((t, t.hideout.as_ref()?)))
}

/// Where a band hides, what it has taken, and whose wing it is under.
fn hideout_line(world: &World, tribe: &crate::world::Tribe, h: &bandits::Hideout) -> String {
    let boss = h
        .shelter_boss
        .map(|c| &world.crews[c as usize])
        .filter(|c| c.run && c.ended.is_none() && world.sim(c.leader).alive)
        .map(|c| format!("; sheltered by {}", world.sim(c.leader).name))
        .unwrap_or_default();
    let ground = if world.cfg.terrain { format!(" ({})", world.land.terrain[h.cell].name()) } else { String::new() };
    format!(
        "bandits, pop {}, hiding on parcel {}{ground}; {:.0} food taken, {}, {}{boss}",
        world.tribe_population(tribe).count(),
        h.cell,
        h.takings,
        some(h.ambushes as usize, "ambush").replace("ambushs", "ambushes"),
        some(h.tolls as usize, "toll")
    )
}

/// A tribe's villages and towns, and the waste and drains where its people camp.
fn settlement_line(world: &World, tribe: &crate::world::Tribe) -> String {
    let settlements = |tier| tribe.cells.iter().filter(|&&c| urban::tier(world, c) == tier).count();
    let homes = world.tribe_population(tribe).filter(|s| s.alive && s.camp != camp::NO_CAMP);
    let (filth, sanitation, n) = homes.fold((0.0, 0.0, 0u32), |(f, d, n), s| {
        (f + world.land.filth[s.camp], d + urban::sanitation(world, s.camp), n + 1)
    });
    let people = n.max(1) as f32;
    format!(
        "{}, {}; filth at its camps {:.1}, sanitation {:.0}%",
        some(settlements(Tier::Village), "village"),
        some(settlements(Tier::Town), "town"),
        filth / people,
        100.0 * sanitation / people
    )
}

/// What a tribe holds sacred, and what stands on its land in that or another name.
fn faith_line(world: &World, tribe: &crate::world::Tribe) -> String {
    let faith = match world.faiths.iter().find(|f| f.id == tribe.faith) {
        Some(f) => {
            let cult = crate::heresies::name(world, f.id).or_else(|| levant::cult_name(world, f.id)).map_or_else(String::new, |c| format!(", {},", if crate::pantheon::on(world) { crate::pantheon::name(world, f.id) } else { c }));
            format!("faith{cult} keeps off {}, teaches {}", f.taboo.name(), belief::describe_tenets(f))
        }
        None => "no faith".into(),
    };
    let monuments = tribe.cells.iter().filter(|&&c| world.land.monument[c].is_some_and(|m| m.raised)).count();
    let groves = tribe.cells.iter().filter(|&&c| world.land.sacred[c].is_some()).count();
    let beside = crate::pantheon::beside(world, tribe);
    format!("{faith}{beside}; {}, {}", some(monuments, "monument"), some(groves, "sacred grove"))
}

/// A tribe's warbands, and whether its chief is captain of one.
fn warband_line(world: &World, tribe: &crate::world::Tribe) -> String {
    let bands: Vec<_> = world.warbands.iter().filter(|b| b.ended.is_none() && world.sim(b.captain).tribe == tribe.id).collect();
    if bands.is_empty() {
        return "no warbands".into();
    }
    let warriors = bands.iter().flat_map(|b| &b.members).filter(|&&m| world.sim(m).alive).count();
    let cohesion = bands.iter().map(|b| b.cohesion).sum::<f32>() / bands.len() as f32;
    let chief = match tribe.chief {
        Some(c) if warbands::led_by(world, c).is_some() => "; the chief leads a warband",
        Some(_) => "; the chief leads no warband",
        None => "",
    };
    format!(
        "{} ({}, average cohesion {:.0}%){chief}",
        some(bands.len(), "warband"),
        some(warriors, "warrior"),
        100.0 * cohesion
    )
}

/// What a tribe holds of rank and the noble houses in it, and what it has in its
/// stables. Nothing to say where there is neither.
fn rank_line(world: &World, tribe: &crate::world::Tribe) -> Option<String> {
    let mut parts = Vec::new();
    if world.cfg.hierarchy {
        let held = tribe.customs[culture::HIERARCHY];
        let order = if held >= nobility::ARISTOCRATIC {
            "aristocratic"
        } else if held <= nobility::EGALITARIAN {
            "egalitarian"
        } else {
            "mixed"
        };
        let houses: Vec<_> = world.noble_houses.iter().filter(|h| h.ended.is_none() && h.tribe == tribe.id).collect();
        let mut part = format!("{order} ({held:.2})");
        if !houses.is_empty() {
            part += &format!(", {}", some(houses.len(), "noble house"));
            let equites = houses.iter().filter(|h| h.equites()).count();
            if equites > 0 {
                part += &format!(" ({equites} equites)");
            }
        }
        parts.push(part);
    }
    if world.cfg.horses {
        let horses = world.tribe_population(tribe).filter(|s| s.alive).map(|s| s.herd[herds::HORSES]).sum::<f32>() as usize;
        let chariots: usize = world.tribe_population(tribe).filter(|s| s.alive).map(|s| s.goods[tech::Artifact::Chariot as usize] as usize).sum();
        if horses + chariots > 0 {
            parts.push(format!("{}, {}", some(horses, "horse"), some(chariots, "chariot")));
        }
    }
    (!parts.is_empty()).then(|| parts.join("; "))
}

/// What came of horses over the run.
fn horses_line(world: &World) -> String {
    let t = &world.stats.nobility;
    let Some(first) = t.first_horses else {
        return "Horses: nobody tamed any".into();
    };
    format!(
        "Horses: {} caught wild (the first in year {}), {} alive at most and {:.0} now; {} built; {} ridden into, {} with chariots; {} further off than anyone could walk; {} with horses to carry the load",
        t.horses_tamed,
        first / 12,
        t.horses_peak,
        world.population().map(|s| s.herd[herds::HORSES]).sum::<f32>().floor(),
        some(t.chariots_built as usize, "chariot"),
        some(t.mounted_battles as usize, "battle"),
        t.chariot_battles,
        some(t.far_raids as usize, "raid"),
        some(t.caravans as usize, "trading journey")
    )
}

/// What came of rank by blood over the run.
fn nobility_line(world: &World) -> String {
    let t = &world.stats.nobility;
    let mounted = if world.cfg.horses { format!(", {} of them on horseback", t.equites) } else { String::new() };
    let nobles = world.population().filter(|s| s.noble_house.is_some() && s.is_adult()).count();
    format!(
        "Nobility: {} founded ({} now, {} ended), with {} living in them{mounted}; {} between nobles, {} a noble took the chief's seat; tribes were aristocratic for {} tribe-months and egalitarian for {}; equals called a chief to account {} and put {} down; {} between commoners and nobles; {} found refuge among equals",
        some(t.houses_formed as usize, "noble house"),
        t.houses_active,
        t.houses_extinct,
        some(nobles, "grown noble"),
        some(t.noble_marriages as usize, "marriage"),
        some(t.noble_chiefs as usize, "time"),
        t.aristocratic_months,
        t.egalitarian_months,
        some(t.leveled as usize, "time"),
        t.depositions,
        some(t.clashes as usize, "fight"),
        if t.sanctuary == 1 { "1 person".to_string() } else { format!("{} people", t.sanctuary) }
    )
}

/// Who in a tribe is owned or working something off, and the concubines among them.
fn bondage_line(world: &World, tribe: &crate::world::Tribe) -> String {
    let held = || world.tribe_population(tribe).filter(|s| s.alive && s.is_born() && s.bond.is_some());
    let slaves = held().filter(|s| bondage::is_slave(s)).count();
    let indentured = held().count() - slaves;
    let concubines = held().filter(|s| s.concubine_of.is_some()).count();
    let mut parts = Vec::new();
    if slaves > 0 {
        let kept = if concubines > 0 { format!(" ({})", some(concubines, "concubine")) } else { String::new() };
        parts.push(format!("{}{kept}", some(slaves, "slave")));
    }
    if indentured > 0 {
        parts.push(format!("{indentured} indentured"));
    }
    if parts.is_empty() {
        return "none bound".into();
    }
    format!("bondage: {}", parts.join(", "))
}

/// What those in a tribe who do not speak its language speak instead.
fn tongue_line(world: &World, tribe: &crate::world::Tribe) -> String {
    let mut speakers = vec![0u32; world.dialects.len()];
    for s in world.tribe_population(tribe).filter(|s| s.alive && s.is_born()) {
        speakers[s.tongue as usize] += 1;
    }
    let all = speakers.iter().sum();
    let mut minorities: Vec<(usize, u32)> = speakers.into_iter().enumerate().filter(|&(f, n)| n > 0 && f != tribe.language.family).collect();
    if minorities.is_empty() {
        return "one tongue".into();
    }
    minorities.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
    let parts: Vec<String> = minorities
        .into_iter()
        .map(|(f, n)| {
            let share = pct(n, all);
            let share = if share < 0.5 { "<1".to_string() } else { format!("{share:.0}") };
            format!("{share}% {}", world.tongue_name(f))
        })
        .collect();
    format!("minority tongues: {}", parts.join(", "))
}

/// How often camps move, by how they live.
fn print_moves(worlds: &[World]) {
    let kinds: Vec<String> = ["foraging camps", "camps with a few fields", "camps living off fields", "camps with herds"]
        .iter()
        .enumerate()
        .filter_map(|(k, name)| {
            let sum = |f: fn(&(u32, u32)) -> u32| worlds.iter().map(|w| f(&w.stats.camp_kinds[k])).sum::<u32>() as f32;
            let (months, moves) = (sum(|x| x.0), sum(|x| x.1));
            (months > 0.0).then(|| format!("{name} {:.2} times a year", 12.0 * moves / months))
        })
        .collect();
    println!("How often camps move: {}", kinds.join(", "));
}

/// Epidemics over whole runs.
fn print_epidemics(worlds: &[World]) {
    let all: Vec<_> = worlds.iter().flat_map(|w| &w.outbreaks).collect();
    let spread: Vec<_> = all.iter().filter(|o| o.cases >= 10).collect();
    let years = worlds.iter().map(|w| w.month).sum::<u32>() as f32 / 12.0;
    let deaths = |c: DeathCause| worlds.iter().map(|w| w.stats.deaths[c as usize]).sum::<u32>();
    println!("Died of everyday sickness: {}; in epidemics: {}", deaths(DeathCause::Sickness), deaths(DeathCause::Epidemic));
    let animal: Vec<_> = all.iter().filter(|o| !matches!(o.source, crate::disease::Source::Siege(_))).collect();
    let animal_spread = animal.iter().filter(|o| o.cases >= 10).count();
    println!(
        "A sickness jumped from animals {} times ({} from herds); {} times it reached 10 people or more, {:.1} a century",
        animal.len(),
        animal.iter().filter(|o| o.source == crate::disease::Source::Herds).count(),
        animal_spread,
        100.0 * animal_spread as f32 / years.max(1.0)
    );
    let siege = all.len() - animal.len();
    if siege > 0 {
        let large = spread.len() - animal_spread;
        println!("Camp fever began at {siege} siege{} and reached 10 people or more {large} time{}",
            if siege == 1 { "" } else { "s" }, if large == 1 { "" } else { "s" });
    }
    if let Some(worst) = all.iter().max_by_key(|o| o.deaths).filter(|o| o.deaths > 0) {
        let n = spread.len().max(1) as f32;
        let outbreaks = if siege > 0 { "Outbreaks with at least 10 cases" } else { "Those" };
        println!(
            "{outbreaks} lasted {:.0} months on average, reached {:.1} tribes and killed {:.0} of {:.0} who caught them; the worst killed {} in {} tribes",
            spread.iter().map(|o| o.end.unwrap_or(o.start) - o.start + 1).sum::<u32>() as f32 / n,
            spread.iter().map(|o| o.tribes.len()).sum::<usize>() as f32 / n,
            spread.iter().map(|o| o.deaths).sum::<u32>() as f32 / n,
            spread.iter().map(|o| o.cases).sum::<u32>() as f32 / n,
            worst.deaths,
            worst.tribes.len()
        );
    }
}

/// How people fared by how they got their food, over whole runs.
fn print_ways(worlds: &[World]) {
    let mut ways = [diet::Way::default(); diet::ROWS];
    for w in worlds {
        ways.iter_mut().zip(&w.stats.ways).for_each(|(sum, w)| sum.add(w));
    }
    let everyone: f64 = ways.iter().map(|w| w.months).sum();
    println!(
        "{:<11}{:>7}{:>9}{:>8}{:>8}{:>8}{:>9}{:>9}{:>8}{:>11}{:>11}{:>8}{:>7}{:>10}",
        "", "people", "stores", "grain", "herds", "body", "hungry", "diet", "size", "child dth", "adult dth", "births", "ill", "sick dth"
    );
    for (name, w) in diet::ROW_NAMES.iter().zip(&ways) {
        if w.months < 1.0 {
            continue;
        }
        let each = |x: f64| x / w.months;
        let yearly = |n: u32, months: f64| 12_000.0 * n as f64 / months.max(1.0);
        println!(
            "{name:<11}{:>6.0}%{:>9.1}{:>8.1}{:>8.1}{:>8.1}{:>8.0}%{:>8.0}%{:>7.0}%{:>11.1}{:>11.1}{:>8.0}{:>7.0}{:>10.1}",
            100.0 * w.months / everyone,
            each(w.store),
            each(w.grain),
            each(w.hoof),
            each(w.body),
            100.0 * each(w.hungry),
            100.0 * each(w.nourished),
            100.0 * w.stature / w.adult_months.max(1.0),
            yearly(w.child_deaths, w.child_months),
            yearly(w.adult_deaths, w.adult_months),
            yearly(w.births, w.fertile_months),
            yearly(w.ill, w.months),
            yearly(w.sick_deaths, w.months)
        );
    }
    println!("Stores (their network's), grain, meat on the hoof and fat are in months of food per person; diet is how well it keeps them and size how adults grew, next to people who never lack rich food; deaths, births, bouts of illness and deaths of them are per 1,000 a year (births: of women who could bear). Farmers and herders get a third of their food or more that way; hunters eat more game than plants.");
}

fn print_herds(world: &World) {
    let s = &world.stats;
    println!("--------HERDING--------------");
    let species = if world.cfg.horses { herds::SPECIES } else { herds::HORSES };
    let Some((year, tribe)) = &s.first_herd else {
        println!("Nobody has kept animals.");
        return;
    };
    println!("First herd tamed in year {year}, by the {tribe}.");
    let Some(last) = s.yearly.last() else { return };
    let kept: Vec<String> = herds::NAMES[..species].iter().zip(last.herds).map(|(name, n)| format!("{n:.0} {name}")).collect();
    let keepers = world.population().filter(|s| herds::has_any(&s.herd)).count();
    println!(
        "Last year: {:.0}% of food came from herds ({:.0}% was milk) and {:.0}% of adults lived with one; {} households keep {}",
        100.0 * last.herded,
        100.0 * last.milked,
        100.0 * last.herders,
        keepers,
        kept.join(if world.cfg.horses { ", " } else { " and " })
    );
    println!(
        "Over the run: {} herds tamed, {} started with a gift, {} passed to an heir",
        s.herds_tamed, s.herds_given, s.herds_inherited
    );
    let raided: Vec<String> = herds::NAMES[..species].iter().zip(s.animals_raided).map(|(name, n)| format!("{n:.0} {name}")).collect();
    let raided = raided.join(if world.cfg.horses { ", " } else { " and " });
    println!("{} raids drove off {raided}; thieves took {:.0} animals", s.herd_raids, s.animals_stolen);
    for (k, name) in herds::NAMES[..species].iter().enumerate() {
        println!(
            "  {name}: {:.0} food in milk; {:.0} slaughtered for {:.0} food, {:.0} lost for want of pasture",
            s.milk[k], s.slaughtered[k], s.meat[k], s.starved_animals[k]
        );
    }
    print_wool_and_dung(std::slice::from_ref(world));
    print_lactase(std::slice::from_ref(world));
}

/// What herds bring besides food, over whole runs.
fn print_wool_and_dung(worlds: &[World]) {
    let sum = |f: fn(&World) -> f64| worlds.iter().map(f).sum::<f64>();
    let dunged = worlds.iter().flat_map(|w| w.population()).flat_map(|s| &s.fields).filter(|f| f.dunged()).map(|f| f.plots).sum::<u32>();
    let plots = worlds.iter().flat_map(|w| w.population()).flat_map(|s| &s.fields).map(|f| f.plots).sum::<u32>();
    // Where soil wears out, dung keeps it up instead (see `print_soil`).
    let added = 100.0 * sum(|w| w.stats.manured) / sum(|w| w.stats.crops).max(1e-9);
    let added = if worlds.iter().any(|w| w.cfg.soil) { String::new() } else { format!("Dung added {added:.1}% to all harvests, and ") };
    println!(
        "{added}{dunged} of {plots} plots are dunged now; wool was shorn for {:.0} garments and {:.0} were made, worn by {:.0}% of people now",
        sum(|w| w.stats.wool),
        sum(|w| w.stats.woollens as f64),
        100.0 * sum(|w| w.population().filter(|s| tech::has(&s.goods, tech::Artifact::Woollens)).count() as f64)
            / sum(|w| w.population().count() as f64).max(1.0)
    );
}

/// How good people are at each kind of work, over whole runs.
fn print_skills(worlds: &[World]) {
    let tenth = worlds.iter().map(skills::busiest_tenth).sum::<f32>() / worlds.len().max(1) as f32;
    println!("The busiest tenth of living craftsmen made {:.0}% of their goods", 100.0 * tenth);
    if !worlds.iter().any(|w| w.cfg.skills) {
        return;
    }
    println!("Healers were paid to nurse others {} times", worlds.iter().map(|w| w.stats.healers_paid).sum::<u32>());
    println!("Skill, 0 to 100, of adults now (\"at work\": of those who did the work over the run, by time spent):");
    println!("{:<12}{:>9}{:>9}{:>9}{:>9}{:>9}{:>12}{:>9}", "", "17-25", "25-35", "35-50", "50+", "all", "best tenth", "at work");
    for (k, name) in skills::NAMES.iter().enumerate() {
        let at = |from: u32, to: u32| {
            let mut xs: Vec<f32> = worlds.iter().flat_map(|w| w.population()).filter(|s| s.age >= from && s.age < to).map(|s| s.skills[k]).collect();
            xs.sort_unstable_by(|a, b| b.total_cmp(a));
            xs
        };
        let mean = |xs: &[f32]| 100.0 * xs.iter().sum::<f32>() / xs.len().max(1) as f32;
        print!("{name:<12}");
        for (from, to) in [(ages::ADULT, 309), (309, 429), (429, 609), (609, u32::MAX), (ages::ADULT, u32::MAX)] {
            print!("{:>9.0}", mean(&at(from, to)));
        }
        let all = at(ages::ADULT, u32::MAX);
        print!("{:>12.0}", mean(&all[..all.len().div_ceil(10)]));
        let (time, done): (f64, f64) = worlds.iter().map(|w| w.stats.practice[k]).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
        if time > 0.0 { println!("{:>9.0}", 100.0 * done / time) } else { println!("{:>9}", "-") }
    }
}

/// How worn the fields are, over whole runs.
fn print_soil(worlds: &[World]) {
    if !worlds.iter().any(|w| w.cfg.soil && w.stats.first_farm.is_some()) {
        return;
    }
    let fields = |dunged: bool| worlds.iter().flat_map(|w| w.population()).flat_map(|s| &s.fields).filter(move |f| f.dunged() == dunged);
    let left = |k: usize| {
        let sum = |f: fn(&World) -> [u32; 2]| worlds.iter().map(|w| f(w)[k] as f64).sum::<f64>();
        100.0 * sum(|w| w.stats.plots_moved) / sum(|w| w.stats.plots_planned).max(1.0)
    };
    let plots = |dunged: bool| fields(dunged).map(|f| f.plots).sum::<u32>();
    println!(
        "Soil, 0 worn out to 100 fresh: {:.0} in {} plots without dung, {:.0} in {} with it. {} old plots lie resting. Each year {:.0}% of plots without dung were left for better ground, and {:.0}% of those with it",
        100.0 * crate::farm::soil_of(fields(false)),
        plots(false),
        100.0 * crate::farm::soil_of(fields(true)),
        plots(true),
        worlds.iter().flat_map(|w| w.land.resting.iter().flatten()).map(|r| r.plots).sum::<u32>(),
        left(0),
        left(1)
    );
}

/// How deep people's roots go, and what the dead made them do.
fn print_ancestors(worlds: &[World]) {
    if !worlds.iter().any(|w| w.cfg.ancestors && w.cfg.camps) {
        return;
    }
    // Whether each camp lives mostly off fields, and how deep its roots go.
    let mut camps: Vec<(bool, f32)> = Vec::new();
    for w in worlds {
        for t in &w.tribes {
            let mut at: BTreeMap<usize, (u32, u32)> = BTreeMap::new();
            for s in w.tribe_population(t) {
                let c = at.entry(s.camp).or_default();
                c.0 += 1;
                c.1 += (diet::WAY_NAMES[s.way as usize] == "farmers") as u32;
            }
            camps.extend(at.iter().map(|(&cell, &(n, farmers))| (2 * farmers > n, ancestors::depth(w, t.id, cell))));
        }
    }
    let roots = |farming: bool| {
        let of: Vec<f32> = camps.iter().filter(|c| c.0 == farming).map(|c| c.1).collect();
        format!("{:.0} at {} camps", 100.0 * of.iter().sum::<f32>() / of.len().max(1) as f32, of.len())
    };
    let sum = |f: &dyn Fn(&World) -> f64| worlds.iter().map(f).sum::<f64>();
    println!(
        "Ancestors: roots, 0 none to 100 as deep as they go: {} living mostly off fields, {} living otherwise. In {:.1}% of months a camp stayed only for its graves; {:.0} food was buried. Ancestral ground was taken {} times and won back {} times",
        roots(true),
        roots(false),
        100.0 * sum(&|w| w.stats.stayed_by_graves as f64) / sum(&|w| w.stats.camp_months.iter().sum::<u32>() as f64).max(1.0),
        sum(&|w| w.stats.grave_goods),
        sum(&|w| w.stats.homeland_lost as f64),
        sum(&|w| w.stats.homeland_won as f64)
    );
}

/// Who can drink milk as an adult, at the start and now, over whole runs.
fn print_lactase(worlds: &[World]) {
    if !worlds.iter().any(|w| w.cfg.lactase) {
        return;
    }
    let founders = || worlds.iter().flat_map(|w| &w.sims).filter(|s| s.mother.is_none());
    let living = |herding: bool| worlds.iter().flat_map(move |w| w.population().filter(move |s| herds::lives_with_herd(w, s) == herding));
    println!(
        "Able to drink milk all their lives: {:.0}% of founders; now {:.0}% of people with a herd and {:.0}% of the rest. Drinking it fresh added {:.0} food",
        100.0 * genes::carriers(founders()),
        100.0 * genes::carriers(living(true)),
        100.0 * genes::carriers(living(false)),
        worlds.iter().map(|w| w.stats.fresh_milk).sum::<f64>()
    );
}

/// What climate people are made for, how long they keep going and how sparing they
/// are with food, at the start and now, over whole runs.
fn print_makeup(worlds: &[World]) {
    let mean = |people: &mut dyn Iterator<Item = &Sim>, of: &dyn Fn(&Sim) -> f32| {
        let (n, sum) = people.fold((0, 0.0), |(n, sum), s| (n + 1, sum + of(s)));
        sum / n.max(1) as f32
    };
    let founders = || worlds.iter().flat_map(|w| &w.sims).filter(|s| s.mother.is_none());
    let living = || worlds.iter().flat_map(|w| w.population());
    let sum = |f: &dyn Fn(&World) -> f64| worlds.iter().map(f).sum::<f64>();
    let eaten = sum(&|w| w.stats.foraged + w.stats.crops).max(1.0);
    if worlds.iter().any(|w| w.cfg.climate) {
        println!(
            "Climate: made for the cold {:.0} of 100 among founders, {:.0} now. It cost {:.0} food where people were not made for it ({:.1}% of what was foraged and grown) and {:.0} to keep children warm ({:.1}%)",
            mean(&mut founders(), &|s| s.makeup.of(Gene::Hardiness)),
            mean(&mut living(), &|s| s.makeup.of(Gene::Hardiness)),
            sum(&|w| w.stats.climate.ill_suited),
            100.0 * sum(&|w| w.stats.climate.ill_suited) / eaten,
            sum(&|w| w.stats.climate.children),
            100.0 * sum(&|w| w.stats.climate.children) / eaten
        );
        let ends: Vec<_> = worlds.iter().filter_map(climate::ends).collect();
        if !ends.is_empty() {
            let of = |end: usize| {
                let n = ends.len() as f32;
                (ends.iter().map(|e| e[end].0).sum::<f32>() / n, ends.iter().map(|e| e[end].1).sum::<f32>() / n)
            };
            let (cold, warm) = (of(0), of(1));
            println!(
                "The third of people in the coldest country, {:.0} degrees over the year: {:.0}; the third in the warmest, {:.0} degrees: {:.0}",
                cold.0, cold.1, warm.0, warm.1
            );
        }
    }
    if worlds.iter().any(|w| w.cfg.physique) {
        println!(
            "Endurance {:.0} among founders, {:.0} now; thrift {:.0} and {:.0}",
            mean(&mut founders(), &|s| s.makeup.of(Gene::Endurance)),
            mean(&mut living(), &|s| s.makeup.of(Gene::Endurance)),
            mean(&mut founders(), &|s| s.makeup.of(Gene::Thrift)),
            mean(&mut living(), &|s| s.makeup.of(Gene::Thrift))
        );
        println!(
            "Food burnt on heavy work: {:.0} on hunting big game, {:.0} in the fields, {:.0} with herds, {:.0} in mines and {:.0} on walls ({:.1}% of what was foraged and grown)",
            sum(&|w| w.stats.physique.hunting),
            sum(&|w| w.stats.physique.fields),
            sum(&|w| w.stats.physique.herds),
            sum(&|w| w.stats.physique.mines),
            sum(&|w| w.stats.physique.walls),
            100.0 * sum(&|w| w.stats.physique.food()) / eaten
        );
    }
}

/// How people take starch and beer, at the start and now, over whole runs.
fn print_digestion(worlds: &[World]) {
    if !worlds.iter().any(|w| w.cfg.dietary_genes) {
        return;
    }
    let founders = || worlds.iter().flat_map(|w| &w.sims).filter(|s| s.mother.is_none());
    let living = |farming: bool| worlds.iter().flat_map(move |w| w.population().filter(move |s| (s.way == digestion::FARMERS) == farming));
    let everyone = || worlds.iter().flat_map(|w| w.population());
    let sum = |f: &dyn Fn(&World) -> f64| worlds.iter().map(f).sum::<f64>();
    println!(
        "Made for starch {:.0} of 100 among founders; now {:.0} among farmers and {:.0} among the rest, which spared {:.0} food. Takes beer well: {:.0} among founders, {:.0} now; it made {:.0} ill, and {:.0} died",
        genes::mean(founders(), Gene::Starch),
        genes::mean(living(true), Gene::Starch),
        genes::mean(living(false), Gene::Starch),
        sum(&|w| w.stats.digestion.starch),
        genes::mean(founders(), Gene::Tolerance),
        genes::mean(everyone(), Gene::Tolerance),
        sum(&|w| w.stats.digestion.ill as f64),
        sum(&|w| w.stats.digestion.died as f64)
    );
}

/// Who people took their views from, and how far apart they are, over whole runs.
fn print_imitation(worlds: &[World]) {
    if !worlds.iter().any(|w| w.cfg.imitation) {
        return;
    }
    let founders = || worlds.iter().flat_map(|w| &w.sims).filter(|s| s.mother.is_none());
    let sum = |f: &dyn Fn(&World) -> f64| worlds.iter().map(f).sum::<f64>();
    let spreads: Vec<(f32, f32)> = worlds.iter().filter(|w| !w.is_extinct()).map(imitation::spread).collect();
    let n = spreads.len().max(1) as f32;
    let moved = sum(&|w| w.stats.imitation.majority + w.stats.imitation.model).max(1e-9);
    println!(
        "Going along with others: {:.0} of 100 among founders, {:.0} now. Of what people copied from those they live with, {:.0}% was what most held and {:.0}% what the most esteemed did. Views differ by {:.2} within a tribe and {:.2} between tribes",
        genes::mean(founders(), Gene::Conformity),
        genes::mean(worlds.iter().flat_map(|w| w.population()), Gene::Conformity),
        100.0 * sum(&|w| w.stats.imitation.majority) / moved,
        100.0 * sum(&|w| w.stats.imitation.model) / moved,
        spreads.iter().map(|x| x.0).sum::<f32>() / n,
        spreads.iter().map(|x| x.1).sum::<f32>() / n
    );
}

/// What keeps people from thinking alike, over whole runs.
fn print_distinct(worlds: &[World]) {
    if !worlds.iter().any(|w| w.cfg.distinct) {
        return;
    }
    let sum = |f: &dyn Fn(&distinct::Tally) -> f64| worlds.iter().map(|w| f(&w.stats.distinct)).sum::<f64>();
    let peoples: Vec<bool> = worlds.iter().flat_map(|w| w.landed().map(|t| !distinct::known_for(w, t).is_empty())).collect();
    println!(
        "Standing apart: {} bands made a point of living unlike those they left, by {:.2} in all each; peoples made more of what sets them apart from a neighbour {} times, by {:.3}. {} of {} peoples are known for something, and {:.0}% of people see some custom very differently from their tribe",
        sum(&|t| t.parted as f64),
        sum(&|t| t.broke) / sum(&|t| t.parted as f64).max(1.0),
        sum(&|t| t.contrasts as f64),
        sum(&|t| t.apart) / sum(&|t| t.contrasts as f64).max(1.0),
        peoples.iter().filter(|&&k| k).count(),
        peoples.len(),
        100.0 * worlds.iter().map(distinct::odd_ones).sum::<f32>() / worlds.len().max(1) as f32
    );
}

/// Affairs, broken marriages, and children whose father isn't who he thinks he is.
fn print_affairs(worlds: &[World]) {
    if !worlds.iter().any(|w| w.cfg.affairs) {
        return;
    }
    let sum = |f: &dyn Fn(&crate::affairs::Tally) -> u32| worlds.iter().map(|w| f(&w.stats.affairs)).sum::<u32>();
    let founders = || worlds.iter().flat_map(|w| &w.sims).filter(|s| s.mother.is_none());
    println!(
        "Fidelity: {:.0} of 100 among founders, {:.0} now. Affairs: {}, of which {} came out, {} more were seen and hushed up, and {} imagined. Brought before a judge {} times: {} guilty ({} of nothing), {} with nobody to judge. Marriages broken over it: {}, that ended by themselves: {}; lovers wed: {}",
        genes::mean(founders(), Gene::Fidelity),
        genes::mean(worlds.iter().flat_map(|w| w.population()), Gene::Fidelity),
        sum(&|t| t.begun),
        sum(&|t| t.out),
        sum(&|t| t.hushed),
        sum(&|t| t.imagined),
        sum(&|t| t.tried),
        sum(&|t| t.guilty),
        sum(&|t| t.wronged),
        sum(&|t| t.no_judge),
        sum(&|t| t.left),
        sum(&|t| t.drifted),
        sum(&|t| t.wed)
    );
    println!(
        "Married women's children by a lover: {} of {} ({:.1}%). Disowned: {} who were another's and {} who were the man's own, {} of them by chiefs",
        sum(&|t| t.by_lover),
        sum(&|t| t.conceived),
        pct(sum(&|t| t.by_lover), sum(&|t| t.conceived)),
        sum(&|t| t.disowned),
        sum(&|t| t.disowned_own),
        sum(&|t| t.by_chiefs)
    );
}

/// When each age began, how long peoples spent in it, and who lives in which.
fn print_eras(worlds: &[World]) {
    let of: Vec<&World> = worlds.iter().filter(|w| w.cfg.tech_eras).collect();
    if of.is_empty() {
        return;
    }
    let began: Vec<String> = Era::ALL[1..]
        .iter()
        .map(|&e| {
            let mut years: Vec<u32> = of.iter().filter_map(|w| w.stats.eras.first[e as usize].as_ref()).map(|f| f.0).collect();
            years.sort_unstable();
            match (years.len(), worlds) {
                (0, _) => format!("{} never", e.name()),
                (_, [w]) => format!("{} in year {}, with the {}", e.name(), years[0], w.stats.eras.first[e as usize].as_ref().expect("just seen").1),
                (n, _) => format!("{} in year {} (middle of {n} worlds)", e.name(), years[n / 2]),
            }
        })
        .collect();
    let spent: Vec<String> = Era::ALL
        .iter()
        .filter_map(|&e| {
            let sum = |f: &dyn Fn(&eras::Tally) -> u32| of.iter().map(|w| f(&w.stats.eras)).sum::<u32>();
            let through = sum(&|t| t.through[e as usize]);
            (through > 0).then(|| format!("{} {:.0} years ({through})", e.name(), sum(&|t| t.years[e as usize]) as f32 / through as f32))
        })
        .collect();
    let mut tribes = [0; eras::ERAS];
    for w in &of {
        tribes.iter_mut().zip(eras::spread(w).0).for_each(|(sum, n)| *sum += n);
    }
    let live: Vec<String> = Era::ALL.iter().map(|&e| format!("{} {}", tribes[e as usize], e.name())).collect();
    println!("Ages began: {}. Peoples that went on to the next spent in the {}. Peoples now: {}", began.join("; "), if spent.is_empty() { "one before: none did".into() } else { spent.join(", ") }, live.join(", "));
}

/// The houses people built, and what became of them.
fn print_homes(worlds: &[World]) {
    if !worlds.iter().any(homes::on) {
        return;
    }
    let count = |f: &dyn Fn(&homes::Tally) -> u32| worlds.iter().map(|w| f(&w.stats.homes)).sum::<u32>();
    let sum = |f: &dyn Fn(&homes::Tally) -> f64| worlds.iter().map(|w| f(&w.stats.homes)).sum::<f64>();
    let living: Vec<homes::Stock> = worlds.iter().filter(|w| !w.is_extinct()).map(homes::of_all).collect();
    let mean = |f: &dyn Fn(&homes::Stock) -> f32| living.iter().map(f).sum::<f32>() / living.len().max(1) as f32;
    let made: Vec<String> = homes::Make::ALL
        .iter()
        .map(|&m| {
            let i = m as usize;
            format!("{} {}s ({} now)", count(&|t| t.built[i]), m.name(), living.iter().map(|x| x.houses[i]).sum::<u32>())
        })
        .collect();
    println!(
        "Houses: {} built, {} of them great ones, in {:.0} months of work, {:.0} of it hired for {:.0} food. {:.0}% of people live in one, which shelters them {:.0}% as well as can be",
        made.join(", "),
        count(&|t| t.great),
        sum(&|t| t.work),
        sum(&|t| t.hired),
        sum(&|t| t.wages),
        100.0 * mean(&|x| x.housed),
        100.0 * mean(&|x| x.roof)
    );
    println!(
        "Houses that changed hands: {} left to heirs, {} sold for {:.0} food, {} taken by whoever moved in; let for {} household-months at {:.0}. {} fell down and {} were left unfinished. {} fires from a hearth burned {} and {} lit by raiders burned {}, {} at most in one; {} died in them",
        count(&|t| t.inherited),
        count(&|t| t.sold),
        sum(&|t| t.paid),
        count(&|t| t.taken),
        count(&|t| t.let_out),
        sum(&|t| t.rent),
        count(&|t| t.ruined),
        count(&|t| t.unfinished),
        count(&|t| t.fires[0]),
        count(&|t| t.burned[0]),
        count(&|t| t.fires[1]),
        count(&|t| t.burned[1]),
        worlds.iter().map(|w| w.stats.homes.worst).max().unwrap_or(0),
        count(&|t| t.dead)
    );
}

/// What people dug for their fields, and what fell in again.
fn print_earthworks(worlds: &[World]) {
    if !worlds.iter().any(earthworks::on) {
        return;
    }
    let sum = |f: &dyn Fn(&earthworks::Tally) -> f64| worlds.iter().map(|w| f(&w.stats.earthworks)).sum::<f64>();
    let mut plots = [0.0; 4];
    for w in worlds {
        plots.iter_mut().zip(earthworks::of(w, 0..w.land.len())).for_each(|(sum, n)| *sum += n);
    }
    println!(
        "Ditches: {:.0} months of work, parcels watered {:.0} times and lost to silt {:.0}; {:.0}% of plots have water led to them now. Terraces: {:.0} months, slopes levelled {:.0} times and slid down {:.0}; {:.0}% of the {:.0} plots on slopes have them now",
        sum(&|t| t.work[0]),
        sum(&|t| t.made[0] as f64),
        sum(&|t| t.lost[0] as f64),
        100.0 * plots[1] / plots[0].max(1.0),
        sum(&|t| t.work[1]),
        sum(&|t| t.made[1] as f64),
        sum(&|t| t.lost[1] as f64),
        100.0 * plots[3] / plots[2].max(1.0),
        plots[2]
    );
}

/// How peoples pass on their land, world by world.
fn print_inheritance(worlds: &[World]) {
    for w in worlds.iter().filter(|w| crate::inheritance::on(w)) {
        println!("{}", crate::inheritance::line(w));
    }
}

/// Salt in the fields and ground lost, world by world.
fn print_scars(worlds: &[World]) {
    for w in worlds.iter().filter(|w| crate::scars::on(w)) {
        println!("{}", crate::scars::line(w));
    }
}

/// Cheese, changing crops, trees and heavy plows.
fn print_better_farming(worlds: &[World]) {
    if !worlds.iter().any(better_farming::on) {
        return;
    }
    let sum = |f: &dyn Fn(&better_farming::Tally) -> f64| worlds.iter().map(|w| f(&w.stats.better_farming)).sum::<f64>();
    let living: Vec<better_farming::Stock> = worlds.iter().filter(|w| !w.is_extinct()).map(|w| better_farming::of(w, w.tribes.iter())).collect();
    let mean = |f: &dyn Fn(&better_farming::Stock) -> f32| living.iter().map(f).sum::<f32>() / living.len().max(1) as f32;
    println!(
        "Dairying: {:.0}% of households with animals make cheese now, which kept {:.0} food from going sour and put {:.0} by. Crop rotation: {:.0}% of plots are farmed by people who change crops. Orchards: {:.0} plots now, of {:.0} planted, {:.0} lots gone wild; {:.0} food in fruit and {:.0} jars of wine. Heavy plows work {:.0}% of plots",
        100.0 * mean(&|s| s.dairies),
        sum(&|t| t.cheese),
        sum(&|t| t.put_by),
        100.0 * mean(&|s| s.rotated),
        mean(&|s| s.orchards),
        sum(&|t| t.planted),
        sum(&|t| t.lost as f64),
        sum(&|t| t.fruit),
        sum(&|t| t.wine),
        100.0 * mean(&|s| s.heavy)
    );
}

/// Peoples of the steppe, and what they had of their neighbours.
fn print_nomads(worlds: &[World]) {
    if !worlds.iter().any(nomads::on) {
        return;
    }
    let sum = |f: &dyn Fn(&nomads::Tally) -> f64| worlds.iter().map(|w| f(&w.stats.nomads)).sum::<f64>();
    let now = worlds.iter().map(nomads::count).fold([0; 3], |sum, n| std::array::from_fn(|k| sum[k] + n[k]));
    println!(
        "Nomads: {} peoples now, {} people in {} camps; peoples took to it {:.0} times and settled down {:.0} times. They raided {:.0} times, {:.0} of them for want of grass, and won {:.0}; sold {:.0} goats and sheep, {:.0} cattle and {:.0} horses, and paid for {:.0} food's worth in animals",
        now[0],
        now[1],
        now[2],
        sum(&|t| t.took_up as f64),
        sum(&|t| t.settled as f64),
        sum(&|t| t.raids as f64),
        sum(&|t| t.parched as f64),
        sum(&|t| t.won as f64),
        sum(&|t| t.sold[0]),
        sum(&|t| t.sold[1]),
        sum(&|t| t.sold[2]),
        sum(&|t| t.paid)
    );
}

/// What was woven, where it went, and who wears it.
fn print_cloth(worlds: &[World]) {
    if !worlds.iter().any(cloth::on) {
        return;
    }
    let sum = |f: &dyn Fn(&cloth::Tally) -> f64| worlds.iter().map(|w| f(&w.stats.cloth)).sum::<f64>();
    let living: Vec<(f32, u32)> = worlds.iter().filter(|w| !w.is_extinct()).map(|w| cloth::of(w, w.tribes.iter())).collect();
    println!(
        "Cloth: {:.0} bolts woven and {:.0} dyed, with flax for {:.0}; {:.0} plain and {:.0} dyed went to other camps, and {:.0} dyed were worn or sold at home. {:.0}% of people are dressed in cloth now, and {} go in finery",
        sum(&|t| t.woven),
        sum(&|t| t.dyed),
        sum(&|t| t.flax),
        sum(&|t| t.traded[0] as f64),
        sum(&|t| t.traded[1] as f64),
        sum(&|t| t.at_home as f64),
        100.0 * living.iter().map(|c| c.0).sum::<f32>() / living.len().max(1) as f32,
        living.iter().map(|c| c.1).sum::<u32>()
    );
}

/// What floats, what it carried, and what went down.
fn print_ships(worlds: &[World]) {
    if !worlds.iter().any(ships::on) {
        return;
    }
    let sum = |f: &dyn Fn(&ships::Tally) -> f64| worlds.iter().map(|w| f(&w.stats.ships)).sum::<f64>();
    let now = worlds.iter().map(ships::of_all).fold([0; ships::HULLS], |sum, n| std::array::from_fn(|k| sum[k] + n[k]));
    let each = |f: &dyn Fn(&ships::Tally) -> [u32; ships::HULLS]| std::array::from_fn::<f64, { ships::HULLS }, _>(|k| sum(&|t| f(t)[k] as f64));
    let (built, voyages) = (each(&|t| t.built), each(&|t| t.voyages));
    println!(
        "Ships: {} boats with a sail, {} merchantmen and {} galleys now, of {:.0}, {:.0} and {:.0} built. Boats with a sail made {:.0} voyages and merchantmen {:.0}, with {:.0} food's worth in all; {:.0} ships went down and {:.0} people with them. {:.0} parcels were settled that nobody could have paddled to, and galleys made {:.0} raids over the sea",
        now[0],
        now[1],
        now[2],
        built[0],
        built[1],
        built[2],
        voyages[0],
        voyages[1],
        sum(&|t| t.carried),
        sum(&|t| t.wrecks as f64),
        sum(&|t| t.drowned as f64),
        sum(&|t| t.settled as f64),
        sum(&|t| t.raids as f64)
    );
}

/// What towns and states are built with, over whole runs.
fn print_civic(worlds: &[World]) {
    if !worlds.iter().any(civic::on) {
        return;
    }
    let sum = |f: &dyn Fn(&civic::Tally) -> f64| worlds.iter().map(|w| f(&w.stats.civic)).sum::<f64>();
    let now: Vec<civic::Stock> = worlds.iter().map(civic::of_all).collect();
    let all = |f: fn(&civic::Stock) -> u32| now.iter().map(f).sum::<u32>();
    println!(
        "Law and stone: {} peoples live by a written law now and {} are run by clerks; laws were written down {:.0} times and lost {:.0}, with {:.0} cases heard under them and {:.0} feuds paid off. {} parcels are paved and {} towns have an aqueduct, of {:.0} and {:.0} built with {:.0} months of work, for {:.0} of which a chief gave the food",
        all(|s| s.laws),
        all(|s| s.clerks),
        sum(&|t| t.laws as f64),
        sum(&|t| t.lapsed as f64),
        sum(&|t| t.heard as f64),
        sum(&|t| t.settled as f64),
        all(|s| s.paved),
        all(|s| s.aqueducts),
        sum(&|t| t.paved as f64),
        sum(&|t| t.aqueducts as f64),
        sum(&|t| t.work),
        sum(&|t| t.fed / crate::rest::TRAIN_FOOD as f64)
    );
}

/// What was written down, and what became of it, over whole runs.
fn print_letters(worlds: &[World]) {
    if !worlds.iter().any(letters::on) {
        return;
    }
    let sum = |f: &dyn Fn(&letters::Tally) -> f64| worlds.iter().map(|w| f(&w.stats.letters)).sum::<f64>();
    let now: Vec<letters::Stock> = worlds.iter().map(letters::of_all).collect();
    let all = |f: fn(&letters::Stock) -> u32| now.iter().map(f).sum::<u32>();
    println!(
        "Scrolls: {} libraries now of {:.0} started; {:.0} burned, {:.0} were carried off and {:.0} rotted. {:.0} crafts were written down and {:.0} read up again after they were lost. {} of {:.0} faiths with a scripture have followers, and traders won over {:.0} people to theirs",
        all(|s| s.libraries),
        sum(&|t| t.libraries as f64),
        sum(&|t| t.burned as f64),
        sum(&|t| t.looted as f64),
        sum(&|t| t.rotted as f64),
        sum(&|t| t.copied as f64),
        sum(&|t| t.revived as f64),
        all(|s| s.scriptures),
        sum(&|t| t.scriptures as f64),
        sum(&|t| t.on_the_road as f64)
    );
    println!(
        "Treaties: {} in force of {:.0} sworn; {:.0} were broken and {:.0} outlived both who swore them. Clerks counted heads {:.0} times, and new chiefs struck off debts {:.0} times, {:.0} months of food",
        all(|s| s.treaties),
        sum(&|t| t.treaties as f64),
        sum(&|t| t.broken as f64),
        sum(&|t| t.outlived as f64),
        sum(&|t| t.counts as f64),
        sum(&|t| t.jubilees as f64),
        sum(&|t| t.forgiven)
    );
}

/// What people fought with in later ages, over whole runs.
fn print_arms(worlds: &[World]) {
    if !worlds.iter().any(arms::on) {
        return;
    }
    let sum = |f: &dyn Fn(&arms::Tally) -> u32| worlds.iter().map(|w| f(&w.stats.arms)).sum::<u32>();
    let now: Vec<arms::Stock> = worlds.iter().map(arms::of_all).collect();
    let all = |f: fn(&arms::Stock) -> u32| now.iter().map(f).sum::<u32>();
    println!(
        "War gear: {} composite bows now of {} made, {} suits of bronze armor of {} and {} coats of mail of {}. {} peoples have cavalry, which fought in {} battles, {} of them on the side that won, and {} have siege engines, which were brought before a wall {} times and broke it {} times",
        all(|s| s.bows),
        sum(&|t| t.bows),
        all(|s| s.plate),
        sum(&|t| t.plate),
        all(|s| s.mail),
        sum(&|t| t.mail),
        all(|s| s.cavalry),
        sum(&|t| t.charges),
        sum(&|t| t.charges_won),
        all(|s| s.engines),
        sum(&|t| t.engines),
        sum(&|t| t.breached)
    );
}

/// Walls of stone, and what came of those who sat down in front of them, over whole runs.
fn print_sieges(worlds: &[World]) {
    if !worlds.iter().any(sieges::on) {
        return;
    }
    let sum = |f: &dyn Fn(&sieges::Tally) -> f64| worlds.iter().map(|w| f(&w.stats.sieges)).sum::<f64>();
    let now: Vec<sieges::Stock> = worlds.iter().map(sieges::of_all).collect();
    let each = |f: &dyn Fn(&sieges::Tally) -> u32| sum(&|t| f(t) as f64);
    println!(
        "Sieges: {} towns have a wall of stone now, of {:.0} built; {:.0} sieges laid, {:.0} of them for the spoils, {:.1} months each. {:.0} towns were stormed, {:.0} betrayed from inside and {:.0} starved out; {:.0} paid to be left alone ({:.0} food), {:.0} broke out and {:.0} hosts gave up. {:.0} storms and {:.0} sallies were beaten back, {:.0} died of camp fever and {:.0} food was eaten out of stores",
        now.iter().map(|s| s.walls).sum::<u32>(),
        each(&|t| t.walls),
        each(&|t| t.laid),
        each(&|t| t.for_spoils),
        each(&|t| t.months) / each(&|t| t.laid).max(1.0),
        each(&|t| t.stormed),
        each(&|t| t.betrayed),
        each(&|t| t.starved),
        each(&|t| t.ransomed),
        sum(&|t| t.ransom),
        each(&|t| t.broken),
        each(&|t| t.given_up),
        each(&|t| t.held),
        each(&|t| t.sallies_lost),
        each(&|t| t.fever),
        sum(&|t| t.eaten)
    );
}

fn print_hosts(worlds: &[World]) {
    let mut tallies = worlds.iter().filter(|w| hosts::on(w)).map(|w| &w.stats.hosts).peekable();
    if tallies.peek().is_none() {
        return;
    }
    let (mut battles, mut fighters, mut largest, mut lethal, mut deaths, mut royal) = (0u64, 0, 0, 0.0, 0u64, 0);
    for t in tallies {
        battles += u64::from(t.battles);
        fighters += t.fighters;
        largest = largest.max(t.largest);
        lethal += t.lethality;
        deaths += u64::from(t.deaths);
        royal = royal.max(t.royal_fighters);
    }
    let mean = fighters as f64 / (2 * battles).max(1) as f64;
    let lethal = lethal / fighters.max(1) as f64;
    println!("Hosts: {battles} battles, {mean:.1} fighters per side on average (largest {largest}); {deaths} fell (average lethality multiplier {lethal:.2}); at most {royal} fighters at one chief's table");
}

fn print_ravages(worlds: &[World]) {
    use crate::ravages::{self, Losses, Tally};
    let runs: Vec<_> = worlds.iter().filter(|w| ravages::on(w)).collect();
    if runs.is_empty() {
        return;
    }
    let count = |f: fn(Tally) -> u32| runs.iter().map(|w| u64::from(f(w.ravages.tally))).sum::<u64>();
    let food = |f: fn(Tally) -> f64| runs.iter().map(|w| f(w.ravages.tally)).sum::<f64>();
    println!("War ravages: {} plots wasted and {} sowings disrupted. Armies ate {:.1} months of food, {:.1} of it foraged, and went short by {:.1}",
        count(|t| t.plots_wasted), count(|t| t.sowings_disrupted), food(|t| t.army_rations), food(|t| t.foraged), food(|t| t.short));
    let fevers = count(|t| t.camp_fevers);
    println!("  {} caught sickness on campaign, {} at sieges and {} from people seeking shelter. {fevers} outbreak{} of camp fever began",
        count(|t| t.war_infections), count(|t| t.camp_infections), count(|t| t.refugee_infections), if fevers == 1 { "" } else { "s" });
    println!("  Battle, hunger and sickness deaths (each with its rate per 1,000 person-years)");
    for (i, name) in ["Attackers", "Defenders", "Peoples at peace"].into_iter().enumerate() {
        let n = runs.iter().map(|w| w.ravages.tally.losses[i]).fold(Losses::default(), |mut a, b| {
            a.months += b.months;
            a.battle += b.battle;
            a.hunger += b.hunger;
            a.sickness += b.sickness;
            a.campaign_months += b.campaign_months;
            a.campaign_hunger += b.campaign_hunger;
            a.campaign_sickness += b.campaign_sickness;
            a.siege_months += b.siege_months;
            a.siege_hunger += b.siege_hunger;
            a.siege_sickness += b.siege_sickness;
            a
        });
        let [battle, hunger, sick] = n.rates();
        println!("  {name}: {} ({battle:.2}) battle, {} ({hunger:.2}) hunger, {} ({sick:.2}) sickness",
            n.battle, n.hunger, n.sickness);
        if n.campaign_months > 0 {
            println!("    In the campaign month: {} hunger and {} sickness deaths", n.campaign_hunger, n.campaign_sickness);
        }
        if n.siege_months > 0 {
            println!("    While shut in or camped outside: {} hunger and {} sickness deaths", n.siege_hunger, n.siege_sickness);
        }
    }
    println!("  Hunger and sickness after a war cover the next two years. Campaign and siege months are counted separately");
}

/// What galleys did to others at sea, over whole runs.
fn print_piracy(worlds: &[World]) {
    if !worlds.iter().any(piracy::on) {
        return;
    }
    let sum = |f: &dyn Fn(&piracy::Tally) -> f64| worlds.iter().map(|w| f(&w.stats.piracy)).sum::<f64>();
    let each = |f: &dyn Fn(&piracy::Tally) -> u32| sum(&|t| f(t) as f64);
    println!(
        "Pirates: galleys came upon {:.0} ships and boats and took {:.0}, with {:.0} food's worth in them, {:.0} hulls and {:.0} captives; {:.0} got away or fought them off, and {:.0} died. {:.0} times a people took to the sea, {:.0} of whose raids came over it, and they conquered {:.0} peoples there; {} are at it now",
        each(&|t| t.chases),
        each(&|t| t.taken),
        sum(&|t| t.loot),
        each(&|t| t.prizes),
        each(&|t| t.captives),
        each(&|t| t.escaped),
        each(&|t| t.dead),
        each(&|t| t.waves),
        each(&|t| t.landings),
        each(&|t| t.conquests),
        worlds.iter().map(piracy::of_all).sum::<u32>()
    );
}

/// Foreign warbands in the pay of chiefs, and how that ended, over whole runs.
fn print_companies(worlds: &[World]) {
    if !worlds.iter().any(companies::on) {
        return;
    }
    let sum = |f: &dyn Fn(&companies::Tally) -> f64| worlds.iter().map(|w| f(&w.stats.companies)).sum::<f64>();
    let each = |f: &dyn Fn(&companies::Tally) -> u32| sum(&|t| f(t) as f64);
    println!(
        "Companies: {:.0} foreign warbands taken into pay with {:.0} fighters, {} serving now; {:.0} food's worth paid over {:.0} months, {:.0} of them unpaid. {:.0} captains took the seat and {:.0} failed to, {:.0} companies robbed the town, {:.0} left and {:.0} were given land",
        each(&|t| t.hired),
        each(&|t| t.men),
        worlds.iter().map(companies::of_all).sum::<u32>(),
        sum(&|t| t.pay),
        each(&|t| t.months),
        each(&|t| t.unpaid),
        each(&|t| t.seized),
        each(&|t| t.failed),
        each(&|t| t.robbed),
        each(&|t| t.left),
        each(&|t| t.settled)
    );
}

/// How peoples were ruled, and what tied them to each other, over whole runs.
fn print_statecraft(worlds: &[World]) {
    if !worlds.iter().any(statecraft::on) {
        return;
    }
    let sum = |f: &dyn Fn(&statecraft::Tally) -> f64| worlds.iter().map(|w| f(&w.stats.statecraft)).sum::<f64>();
    let each = |f: &dyn Fn(&statecraft::Tally) -> u32| sum(&|t| f(t) as f64);
    let now = worlds.iter().map(statecraft::count).fold([0; 6], |a, b| std::array::from_fn(|k| a[k] + b[k]));
    let ways: Vec<String> = statecraft::Regime::ALL
        .iter()
        .enumerate()
        .skip(1)
        .map(|(k, r)| format!("{} {:.0} times ({} now, {:.0} years on average)", r.name(), each(&|t| t.begun[k]), now[k], each(&|t| t.months[k]) / 12.0 / each(&|t| t.begun[k]).max(1.0)))
        .collect();
    println!(
        "Rule: {}. {:.0} rulers were chosen by custom and {:.0} times one had another term; {:.0} children came into a seat that was minded for them and {:.0} were kept out of it, {:.0} wouldn't go when their term was up, {:.0} times it all ended by force and {:.0} times for want of people or food",
        ways.join(", "),
        each(&|t| t.chosen),
        each(&|t| t.again),
        each(&|t| t.of_age),
        each(&|t| t.usurped),
        each(&|t| t.stayed),
        each(&|t| t.overthrown),
        each(&|t| t.faded)
    );
    println!(
        "Provinces: {:.0} governors sent, who collected {:.0} food and kept {:.0} of it; {:.0} went their own way",
        each(&|t| t.governors),
        sum(&|t| t.collected),
        sum(&|t| t.skimmed),
        each(&|t| t.revolts)
    );
    println!(
        "Between rulers: {:.0} royal marriages; {:.0} hostages, {:.0} of whom came home and {:.0} were killed; {:.0} leagues of peoples, joined {:.0} times, which sent {:.0} fighters to {:.0} battles. {:.0} leagues came to an end",
        each(&|t| t.marriages),
        each(&|t| t.hostages),
        each(&|t| t.returned),
        each(&|t| t.killed),
        each(&|t| t.leagues),
        each(&|t| t.joined),
        each(&|t| t.helpers),
        each(&|t| t.defended),
        each(&|t| t.dissolved)
    );
}

/// What temples, rulers and noble houses did to each other, over whole runs.
fn print_temple(worlds: &[World]) {
    if worlds.iter().any(temple_politics::on) {
        println!("{}", temple_politics::line(worlds));
    }
    if worlds.iter().any(crate::polities::on) {
        println!("{}", crate::polities::line(worlds));
    }
    if worlds.iter().any(crate::civil::on) {
        println!("{}", crate::civil::line(worlds));
    }
}

/// Where coin went when its owner died, and who took it instead of food.
fn print_purses(worlds: &[World]) {
    if !worlds.iter().any(|w| coin::estates(w) || coin::first(w)) {
        return;
    }
    let sum = |f: &dyn Fn(&coin::Tally) -> f32| worlds.iter().map(|w| f(&w.stats.coin) as f64).sum::<f64>();
    println!(
        "Purses: {:.0} months of food owed by the dead was paid out of what they left; of their coin {:.0} went to kin who weren't their spouse or children, {:.0} to their chief and {:.0} to others of theirs. Chiefs had {:.0} of tribute and {:.0} of tolls in coin; the hungry bought {:.0} months of bread, and guilds shared out {:.0} coin",
        sum(&|t| t.debts_paid),
        crate::coin::reported(worlds, sum(&|t| t.to_kin)),
        crate::coin::reported(worlds, sum(&|t| t.to_chiefs)),
        crate::coin::reported(worlds, sum(&|t| t.to_others)),
        crate::coin::reported(worlds, sum(&|t| t.tribute)),
        crate::coin::reported(worlds, sum(&|t| t.tolls)),
        sum(&|t| t.bread),
        crate::coin::reported(worlds, sum(&|t| t.shared_out))
    );
    // Where a coin goes furthest now, and where least.
    for w in worlds.iter().filter(|w| coin::dear(w)) {
        let known = |m: &crate::trade::Market| {
            let t = w.tribe_index(m.tribe).map(|t| &w.tribes[t]).filter(|t| guilds::tribe_has_coinage(w, t))?;
            Some((w.prices.get(&m.cell)?.coin, t.name.as_str()))
        };
        let mut all: Vec<(f32, &str)> = w.markets.iter().filter_map(known).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        if let (Some(low), Some(high)) = (all.first(), all.last()) {
            if w.cfg.small_change {
                println!("  100 coins buy {:.1} months of food where the {} trade and {:.1} where the {} do", high.0, high.1, low.0, low.1);
                continue;
            }
            println!("  A coin buys {:.1} months of food where the {} trade and {:.1} where the {} do", high.0, high.1, low.0, low.1);
        }
    }
}

/// What is dearest and cheapest at the end, next to the usual, and what differs most from one
/// market to another.
fn print_wares(worlds: &[World]) {
    let free = crate::worth::line(worlds);
    if !worlds.iter().any(market::on) {
        if let Some(line) = free {
            println!("Prices{}", line.replacen(';', ":", 1));
        }
        return;
    }
    let sum = |f: &dyn Fn(&market::Tally) -> u32| worlds.iter().map(|w| f(&w.stats.market) as u64).sum::<u64>();
    println!("Prices: people went without something {} times as it was too dear, and wouldn't make something {} times for what it would fetch{}", sum(&|t| t.too_dear), sum(&|t| t.not_worth_it), free.unwrap_or_default());
    for w in worlds.iter().filter(|w| market::on(w) && !w.rates.is_empty()) {
        // The mean, the least and the most each goes for, but for what nobody ever trades in.
        let mut all: Vec<(f32, f32, f32, usize)> = (0..market::WARES)
            .map(|k| {
                let at = || w.rates.values().map(|r| r[k]);
                (at().sum::<f32>() / w.rates.len() as f32, at().fold(f32::MAX, f32::min), at().fold(0.0, f32::max), k)
            })
            .filter(|x| x.2 > 1.05 || x.1 < 0.95)
            .collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        let told = |x: &(f32, f32, f32, usize)| format!("{} {:.1} ({:.1} to {:.1})", market::name(x.3), x.0, x.1, x.2);
        let list = |xs: Vec<&(f32, f32, f32, usize)>| xs.into_iter().map(told).collect::<Vec<_>>().join(", ");
        println!("  Next to the usual, dearest at {} markets: {}; cheapest: {}", w.rates.len(), list(all.iter().take(5).collect()), list(all.iter().rev().take(5).collect()));
    }
}

/// What loans cost, whom they were made to, and what came of them.
fn print_interest(worlds: &[World]) {
    if !worlds.iter().any(interest::on) {
        return;
    }
    let sum = |f: &dyn Fn(&interest::Tally) -> f64| worlds.iter().filter(|w| interest::on(w)).map(|w| f(&w.stats.interest)).sum::<f64>();
    let each = |f: &dyn Fn(&interest::Tally) -> u32| sum(&|t| f(t) as f64);
    let mean = |f: &dyn Fn(&interest::Tally) -> (u32, f64)| match sum(&|t| f(t).0 as f64) {
        0.0 => "-".to_string(),
        n => format!("{:.0}%", 100.0 * sum(&|t| f(t).1) / n),
    };
    let who = [(Lender::Tavern, "innkeepers"), (Lender::House, "merchant houses"), (Lender::Neighbour, "neighbours")];
    let told = who.map(|(k, name)| {
        let k = k as usize;
        // Innkeepers also write off tabs, which are not counted as loans.
        let unpaid = if k == Lender::Tavern as usize { "debts and tabs written off" } else { "defaults" };
        // The innkeeper lends food. The other two lend coin.
        let amount = |v| if k == Lender::Tavern as usize { v } else { coin::reported(worlds, v) };
        format!("{name} made {:.0} loans of {:.0} in all, put {:.0} on top and never saw {:.0} again ({:.0} {unpaid})", each(&|t| t.loans[k]), amount(sum(&|t| t.lent[k])), amount(sum(&|t| t.interest[k])), amount(sum(&|t| t.lost[k])), each(&|t| t.defaults[k]))
    });
    let spread = |k: usize| {
        let (asked, refused) = (each(&|t| t.by_name[k].0), each(&|t| t.refused[k]));
        format!("{} ({:.0} of it for the risk, and {:.1}% of {:.0} refused)", mean(&|t| (t.by_name[k].0, t.by_name[k].1)), 100.0 * sum(&|t| t.by_name[k].2) / asked.max(1.0), 100.0 * refused / (asked + refused).max(1.0), asked + refused)
    };
    println!("Interest: {}", told.join("; "));
    let lowest = worlds.iter().map(|w| w.stats.interest.lowest).filter(|&r| r > 0.0).fold(f32::MAX, f32::min);
    println!(
        "  A safe loan cost {} a year where coins were scarce, {} where they weren't and {} where there were many. Lenders asked for {} of those with a good name, {} of those with none and {} of those with a bad one, and got from {:.0}% to {:.0}%; {:.0} found it too dear",
        mean(&|t| t.by_coin[0]),
        mean(&|t| t.by_coin[1]),
        mean(&|t| t.by_coin[2]),
        spread(0),
        spread(1),
        spread(2),
        if lowest < f32::MAX { 100.0 * lowest } else { 0.0 },
        100.0 * worlds.iter().map(|w| w.stats.interest.highest).fold(0.0, f32::max),
        each(&|t| t.too_dear)
    );
    println!(
        "  Neighbours lent {:.0} times for bread, {:.0} times to those who couldn't wait and {:.0} times to merchant houses; {:.0} times a judge made someone pay, and those they follow paid {:.0} for them; {:.0} died or went off owing something, {:.0} plots and {:.0} people were taken for what they owed and {:.0} more let off; one lender was owed {:.0}",
        each(&|t| t.why[0]),
        each(&|t| t.why[1]),
        each(&|t| t.why[2]),
        each(&|t| t.ordered),
        coin::reported(worlds, sum(&|t| t.vouched)),
        each(&|t| t.gone),
        each(&|t| t.plots),
        each(&|t| t.bound),
        each(&|t| t.let_off),
        worlds.iter().map(|w| w.coins(w.stats.interest.most)).fold(0.0, f64::max)
    );
    // Where nobody has ever had a coin, what one buys says nothing.
    for w in worlds.iter().filter(|w| interest::on(w) && w.stats.guilds.coin_minted + w.stats.guilds.coin_traded > 0.0) {
        let mut all: Vec<(f32, f32)> = w.credit.rates.iter().filter_map(|(m, &r)| Some((r, w.prices.get(m)?.coin))).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        if let (Some(low), Some(high)) = (all.first(), all.last()) {
            if w.cfg.small_change {
                println!("  Now a safe loan costs from {:.0}% where 100 coins buy {:.1} months of food to {:.0}% where they buy {:.1}", 100.0 * low.0, low.1, 100.0 * high.0, high.1);
                continue;
            }
            println!("  Now a safe loan costs from {:.0}% where a coin buys {:.1} months of food to {:.0}% where it buys {:.1}", 100.0 * low.0, low.1, 100.0 * high.0, high.1);
        }
    }
}

/// Grain bought to sell when it was dear, and what came of it.
fn print_speculation(worlds: &[World]) {
    if !worlds.iter().any(speculation::on) {
        return;
    }
    let sum = |f: &dyn Fn(&speculation::Tally) -> f64| worlds.iter().map(|w| f(&w.stats.speculation)).sum::<f64>();
    let each = |f: &dyn Fn(&speculation::Tally) -> u32| worlds.iter().map(|w| f(&w.stats.speculation)).sum::<u32>();
    let most = worlds.iter().map(|w| w.stats.speculation.most).fold(0.0f32, f32::max);
    let bought = sum(&|t| t.bought);
    let sold = sum(&|t| t.sold);
    if bought == 0.0 && sold == 0.0 {
        println!("Hoards: none");
        return;
    }
    println!(
        "Hoards: {bought:.0} months of grain bought for {:.0} coin and {sold:.0} sold for {:.0} ({:.0} while dear, {:.0} to the hungry, {:.0} taken abroad); {:.0} given away and {:.0} eaten by their own (largest {most:.0})",
        crate::coin::reported(worlds, sum(&|t| t.spent)),
        crate::coin::reported(worlds, sum(&|t| t.earned)),
        sum(&|t| t.when_dear),
        sum(&|t| t.to_hungry),
        sum(&|t| t.abroad),
        sum(&|t| t.given),
        sum(&|t| t.own)
    );
    println!(
        "  {:.0} spoiled, {:.0} stolen ({} thefts), {:.0} carried off in {}/{} granary riots ({} killed), {:.0} raided, {:.0} burned or lost on the road, {:.0} left to others; {} hoards ended in gain ({:.0} coin) and {} in loss ({:.0} coin), {} hungry-months of hatred",
        sum(&|t| t.spoiled),
        sum(&|t| t.stolen),
        each(&|t| t.thefts),
        sum(&|t| t.broken),
        each(&|t| t.opened),
        each(&|t| t.riots),
        each(&|t| t.dead),
        sum(&|t| t.raided),
        sum(&|t| t.burned),
        sum(&|t| t.left) + sum(&|t| t.seized),
        each(&|t| t.gained.0),
        crate::coin::reported(worlds, sum(&|t| t.gained.1)),
        each(&|t| t.lost.0),
        -crate::coin::reported(worlds, sum(&|t| t.lost.1)),
        each(&|t| t.hated)
    );
}

/// Fine things made, who bought them and for what, and who has any now.
fn print_luxuries(worlds: &[World]) {
    if !worlds.iter().any(luxury::on) {
        return;
    }
    let sum = |f: &dyn Fn(&luxury::Tally) -> f64| worlds.iter().map(|w| f(&w.stats.luxury)).sum::<f64>();
    let each = |f: &dyn Fn(&luxury::Tally) -> u32| worlds.iter().map(|w| f(&w.stats.luxury) as u64).sum::<u64>();
    let sold = |k: usize| sum(&|t| t.sold[k].iter().sum());
    let made: Vec<String> = Luxury::ALL.into_iter().map(|k| (k, sum(&|t| t.made[k as usize]))).filter(|x| x.1 >= 0.5).map(|(k, n)| format!("{} {n:.0}", k.name())).collect();
    if made.is_empty() {
        println!("Luxuries: none");
        return;
    }
    println!(
        "Luxuries: {} made; {:.0} sold at home, {:.0} to other camps and {:.0} by merchant houses, for {:.0} coin and {:.0} months of food; bought by chiefs {} times, nobles {}, masters {} and others {}",
        made.join(", "),
        sold(0),
        sold(1),
        sold(2),
        crate::coin::reported(worlds, sum(&|t| t.coin)),
        sum(&|t| t.food),
        each(&|t| t.buyers[0]),
        each(&|t| t.buyers[1]),
        each(&|t| t.buyers[2]),
        each(&|t| t.buyers[3])
    );
    let now = worlds.iter().map(luxury::now).fold((0, 0.0), |all, n| (all.0 + n.holders, all.1 + n.worth));
    println!(
        "  {} caravans with nothing else, {} of them further than they go for other wares, and {:.0} coin made on what houses sold; {:.1} silver and {:.1} copper worked, {:.0} coin melted down, {:.0} things laid in graves; {} people have any now, worth {:.0}",
        each(&|t| t.caravans),
        each(&|t| t.far),
        crate::coin::reported(worlds, sum(&|t| t.margin)),
        sum(&|t| t.silver),
        sum(&|t| t.copper),
        crate::coin::reported(worlds, sum(&|t| t.melted)),
        sum(&|t| t.buried),
        now.0,
        now.1
    );
}

/// Grain price caps decreed by chiefs in dearths, and what became of them.
fn print_pricefix(worlds: &[World]) {
    if !worlds.iter().any(pricefix::on) {
        return;
    }
    let each = |f: &dyn Fn(&pricefix::Tally) -> u32| worlds.iter().map(|w| f(&w.stats.pricefix) as u64).sum::<u64>();
    let sum = |f: &dyn Fn(&pricefix::Tally) -> f32| worlds.iter().map(|w| f(&w.stats.pricefix) as f64).sum::<f64>();
    let decrees = each(&|t| t.decrees);
    let lifted = each(&|t| t.lifted);
    let months = each(&|t| t.months);
    let active: u32 = worlds.iter().map(pricefix::active_count).sum();
    let avg_dur = if decrees > 0 { months as f64 / decrees as f64 } else { 0.0 };
    println!(
        "Price caps: {decrees} decreed ({} before coinage, {lifted} lifted, {active} now, {avg_dur:.0} months on average); {:.0} months of grain sold at the cap ({:.0} from chiefs' stores), {:.0} held back, {:.0} sold on the sly and {:.0} carried abroad; {} caught ({:.0} seized, {} beaten); buyers {} legal, {} sly, {} empty-handed",
        each(&|t| t.uncoined_decrees),
        sum(&|t| t.legal_sold),
        sum(&|t| t.chief_sold),
        sum(&|t| t.held_back),
        sum(&|t| t.sly_sold),
        sum(&|t| t.carried_abroad),
        each(&|t| t.caught),
        sum(&|t| t.seized),
        each(&|t| t.beatings),
        each(&|t| t.buyers_legal),
        each(&|t| t.buyers_sly),
        each(&|t| t.buyers_empty),
    );
    let dm0 = each(&|t| t.dearth_months[0]);
    let dm1 = each(&|t| t.dearth_months[1]);
    if dm0 > 0 || dm1 > 0 {
        let rate = |k: usize| {
            let pop: u64 = worlds.iter().map(|w| w.stats.pricefix.dearth_people[k]).sum();
            let deaths = each(&|t| t.dearth_deaths[k]);
            if pop > 0 { 1000.0 * deaths as f64 / pop as f64 } else { 0.0 }
        };
        let gran_pop: u64 = worlds.iter().map(|w| w.stats.pricefix.granary_people).sum();
        let gran_deaths = each(&|t| t.granary_deaths);
        let gran_m = each(&|t| t.granary_months);
        let gran = if gran_m > 0 && gran_pop > 0 {
            format!("; {:.2}/1,000 in {gran_m} capped dearth-months where the chief sold from their own store", 1000.0 * gran_deaths as f64 / gran_pop as f64)
        } else {
            String::new()
        };
        println!(
            "  Starvation in dearths: {:.2}/1,000 person-months without a cap ({dm0} tribe-months) vs {:.2}/1,000 under a cap ({dm1} tribe-months){gran}",
            rate(0),
            rate(1)
        );
    }
}

/// Who was honest and who wasn't, and what it got them, over whole runs.
fn print_reputation(worlds: &[World]) {
    if !worlds.iter().any(reputation::on) {
        return;
    }
    let sum = |f: &dyn Fn(&reputation::Tally) -> f64| worlds.iter().map(|w| f(&w.stats.reputation)).sum::<f64>();
    let each = |f: &dyn Fn(&reputation::Tally) -> u32| sum(&|t| f(t) as f64);
    println!(
        "Names: {:.0} deals, in {:.0} of which the buyer was cheated ({:.0} by merchant houses), out of {:.0} months of food in all; the beer was watered on {:.0} evenings. {:.0} times it was found out: {:.0} times it was made good, {:.0} times a chief made them, and {:.0} times they brushed it off, {:.0} of them with contempt",
        each(&|t| t.deals),
        each(&|t| t.cheated),
        each(&|t| t.by_houses),
        sum(&|t| t.kept),
        each(&|t| t.watered),
        each(&|t| t.found),
        each(&|t| t.made_good),
        each(&|t| t.ordered),
        each(&|t| t.brushed_off),
        each(&|t| t.scorned)
    );
    let mean = |x: &dyn Fn(&reputation::Tally) -> (u32, f64)| sum(&|t| x(t).1) / each(&|t| x(t).0).max(1.0);
    let told = |w: &World| {
        let (who, house, wares) = w.stats.reputation.worst?;
        Some(format!(" (at most {} against one: {}{}, for {wares})", w.stats.reputation.most, w.sim(who).name, if house { ", head of a merchant house" } else { "" }))
    };
    let worst = worlds.iter().max_by_key(|w| w.stats.reputation.most).and_then(told).unwrap_or_default();
    println!(
        "  {:.0} complaints were written down{worst}; {:.0} times a people stopped buying from someone, guilds fined {:.0} and threw out {:.0}, and {:.0} never paid their debts. {:.0} caravans of houses with a good name made {:.2} each, and {:.0} of those with a bad one {:.2}",
        each(&|t| t.complaints),
        each(&|t| t.boycotts),
        each(&|t| t.fined),
        each(&|t| t.expelled),
        each(&|t| t.defaults),
        each(&|t| t.good.0),
        mean(&|t| t.good),
        each(&|t| t.bad.0),
        mean(&|t| t.bad)
    );
}

/// What struck, and who was still there after it.
fn print_disasters(worlds: &[World]) {
    if !worlds.iter().any(|w| w.cfg.disasters) {
        return;
    }
    let count = |f: &dyn Fn(&disasters::Tally) -> u32| worlds.iter().map(|w| f(&w.stats.disasters)).sum::<u32>();
    let sum = |f: &dyn Fn(&disasters::Tally) -> f64| worlds.iter().map(|w| f(&w.stats.disasters)).sum::<f64>();
    let apocalyptic = worlds.iter().any(|w| w.cfg.apocalyptic);
    let kinds: Vec<String> = Kind::ALL
        .into_iter()
        .filter(|k| worlds.iter().any(|w| k.comes(&w.cfg)))
        .map(|k| {
            let i = k as usize;
            let dead = count(&|t| t.dead[i]);
            let killed = if dead > 0 { format!(", {dead} killed") } else { String::new() };
            format!("{} {} ({} on people{killed})", count(&|t| t.struck[i]), k.name(), count(&|t| t.on_people[i]))
        })
        .collect();
    println!(
        "Disasters: {}. Droughts lasted {} years in all. Lost to the rest: {:.0} months of food, the crops of {:.0} plots, {:.0} animals{} and {} bridges. Prophets heard after one: {}",
        kinds.join(", "),
        count(&|t| t.dry_years),
        sum(&|t| t.food),
        sum(&|t| t.plots),
        sum(&|t| t.animals),
        if apocalyptic { format!(", {} ships", count(&|t| t.ships)) } else { String::new() },
        count(&|t| t.bridges),
        count(&|t| t.prophets)
    );
    let fared = |of: &dyn Fn(usize, usize) -> bool| {
        let over = |f: &dyn Fn(&disasters::Tally, usize, usize) -> f64| (0..2).flat_map(|i| (0..2).map(move |j| (i, j))).filter(|&(i, j)| of(i, j)).map(|(i, j)| sum(&|t| f(t, i, j))).sum::<f64>();
        let n = over(&|t, i, j| t.caught[i][j] as f64);
        format!("{n:.0}, {:.0}% lasted, with {:.0}% of their people", 100.0 * over(&|t, i, j| t.lasted[i][j] as f64) / n.max(1.0), 100.0 * over(&|t, i, j| t.left[i][j]) / n.max(1.0))
    };
    println!(
        "Peoples caught in a drought, with more put by than most: {}; with less: {}; with open land near where it was half as bad: {}; without: {}",
        fared(&|i, _| i == 1),
        fared(&|i, _| i == 0),
        fared(&|_, j| j == 1),
        fared(&|_, j| j == 0)
    );
}

/// What was sown, and what blight took.
fn print_crops(worlds: &[World]) {
    if !worlds.iter().any(|w| w.cfg.crop_diversity || w.cfg.blight) {
        return;
    }
    let count = |f: &dyn Fn(&crops::Tally) -> u32| worlds.iter().map(|w| f(&w.stats.crop_kinds)).sum::<u32>();
    let food = |f: &dyn Fn(&crops::Tally) -> f64| worlds.iter().map(|w| f(&w.stats.crop_kinds)).sum::<f64>();
    let (sown, reaped) = (count(&|t| t.sown.iter().sum()), food(&|t| t.reaped.iter().sum()));
    let kinds: Vec<String> = Crop::ALL
        .iter()
        .map(|&k| {
            let i = k as usize;
            let (plots, got, lost) = (count(&|t| t.sown[i]), food(&|t| t.reaped[i]), food(&|t| t.lost[i]));
            format!(
                "{} {:.0}% of plots and {:.0}% of the harvest, {} outbreaks took {:.1}%",
                k.name(),
                pct(plots, sown),
                100.0 * got / reaped.max(1.0),
                count(&|t| t.struck[i]),
                100.0 * lost / (got + lost).max(1.0)
            )
        })
        .collect();
    let each = |i: usize| 100.0 * food(&|t| t.share[i]) / count(&|t| t.hit[i]).max(1) as f64;
    println!(
        "Crops: {}. Blight spread {} times and ruined a people's year {} times. A household it hit lost {:.0}% of what it had sown if that was all of one kind, {:.0}% if not. Seed of other crops given: {}, wild ones tried: {}",
        kinds.join("; "),
        count(&|t| t.spread),
        count(&|t| t.disasters),
        each(0),
        each(1),
        count(&|t| t.gifts),
        count(&|t| t.tried)
    );
}

/// Food in the ground and in pots, and what became of it.
fn print_pits(worlds: &[World]) {
    if !worlds.iter().any(|w| w.cfg.pits) {
        return;
    }
    let count = |f: &dyn Fn(&crate::pits::Tally) -> u32| worlds.iter().map(|w| f(&w.stats.pits)).sum::<u32>();
    let food = |f: &dyn Fn(&crate::pits::Tally) -> f64| worlds.iter().map(|w| f(&w.stats.pits)).sum::<f64>();
    println!(
        "Storage pits: {} dug, {} fell in and {} filled with water, where {:.0} food rotted. They kept {:.0} from spoiling, and pots {:.0}. Left in them by those who moved on: {:.0}, dug out again {:.0}, found by others {:.0}. Raiders found {} of {} and thieves {} of {}. Pots made for {:.0} food, for {:.0} broken",
        count(&|t| t.dug),
        count(&|t| t.fell_in),
        count(&|t| t.flooded),
        food(&|t| t.rotted),
        food(&|t| t.kept[0]),
        food(&|t| t.kept[1]),
        food(&|t| t.left),
        food(&|t| t.back),
        food(&|t| t.found),
        count(&|t| t.raiders[0]),
        count(&|t| t.raiders[0] + t.raiders[1]),
        count(&|t| t.thieves[0]),
        count(&|t| t.thieves[0] + t.thieves[1]),
        food(&|t| t.pots),
        food(&|t| t.broken)
    );
}

/// How ways of sharing food turned out, and what chiefs made of it.
fn print_lessons(worlds: &[World]) {
    if !worlds.iter().any(|w| w.cfg.lessons) {
        return;
    }
    let sum = |f: &dyn Fn(&crate::lessons::Tally) -> f64| worlds.iter().map(|w| f(&w.stats.lessons)).sum::<f64>();
    let over: [f64; 3] = std::array::from_fn(|k| sum(&|t| t.changes[k] as f64));
    println!(
        "Chiefs changed how food is shared {:.0} times: {:.0} over everybody's hunger, {:.0} over their kin's, {:.0} for being stood up to. {:.0} came to the seat knowing better than to do as they leaned. {:.0}% of their time was spent against their nature",
        over.iter().sum::<f64>(),
        over[0],
        over[1],
        over[2],
        sum(&|t| t.forewarned as f64),
        100.0 * sum(&|t| t.against_nature as f64) / sum(&|t| t.months as f64).max(1.0)
    );
    let ways: Vec<String> = Policy::ALL
        .iter()
        .map(|&p| {
            let p = p as usize;
            let years = sum(&|t| t.years[p] as f64);
            let like = |k: usize| sum(&|t| t.like[p][k]) / years.max(1.0);
            format!("{} {years:.0} years, {:.2} {:.2} {:.2}, taken up {:.0} times", Policy::ALL[p].name(), like(0), like(1), like(2), sum(&|t| t.to[p] as f64))
        })
        .collect();
    println!("Years under each way, and how bad they were for everybody's hunger, the chief's kin's and the chief's seat: {}", ways.join("; "));
}

/// Number of factions with at least two adults, and the size of the largest.
fn faction_sizes(world: &World, tribe: &crate::world::Tribe) -> (usize, usize) {
    let mut sizes: std::collections::HashMap<u32, usize> = std::collections::HashMap::new();
    for &id in &tribe.members {
        let s = world.sim(id);
        if !s.is_adult() {
            continue;
        }
        let mut top = id;
        let mut steps = 0;
        while let Some(p) = world.sim(top).patron {
            top = p;
            steps += 1;
            if steps > tribe.members.len() {
                break;
            }
        }
        *sizes.entry(top).or_default() += 1;
    }
    let real: Vec<usize> = sizes.into_values().filter(|&n| n >= 2).collect();
    (real.len(), real.iter().max().copied().unwrap_or(0))
}

/// One row per election method, averaged over its runs.
pub fn print_comparison(worlds: &[World]) {
    println!("Averages over {} runs per election method:\n", worlds.len() / methods_in(worlds).len().max(1));
    print!("{:<12}{:>9}{:>8}{:>7}{:>7}{:>8}{:>10}{:>8}{:>7}{:>7}{:>6}{:>6}{:>6}{:>6}", "election", "survived", "pop", "tribes", "splits", "reign_y", "chal_won", "lifeexp", "farmed", "herded", "tech", "polyg", "div", "m/f");
    print!("{:>7}{:>7}{:>7}{:>7}{:>7}{:>7}{:>7}{:>7}{:>7}", "feroc", "sp_men", "sp_wom", "sp_chi", "innov", "harsh", "restr", "rich_f", "ancest");
    print!("{:>7}{:>7}", "taboo", "faith");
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
        let tribes = runs.iter().map(|w| w.landed().count() as f32).sum::<f32>() / n;
        let splits = runs.iter().map(|w| w.stats.splits as f32).sum::<f32>() / n;
        let finals: Vec<_> = alive.iter().filter_map(|w| w.stats.yearly.last()).collect();
        let techs = finals.iter().map(|y| y.techs).sum::<f32>() / finals.len().max(1) as f32;
        let mean = |f: &dyn Fn(&&crate::world::YearSnapshot) -> f32| finals.iter().map(f).sum::<f32>() / finals.len().max(1) as f32;
        let (polyg, div, ratio) = (mean(&|y| y.customs[culture::POLYGYNY]), mean(&|y| y.customs[culture::DIVISION]), mean(&|y| y.strength_ratio));
        print!(
            "{:<12}{:>8.0}%{:>8.1}{:>7.1}{:>7.1}{:>8.1}{:>9.0}%{:>8.1}{:>6.0}%{:>6.0}%{:>6.1}{:>6.2}{:>6.2}{:>6.2}",
            method.name(),
            100.0 * alive.len() as f32 / n,
            pop,
            tribes,
            splits,
            mean_years(&reigns),
            pct(won, chal),
            if deaths > 0 { life as f32 / deaths as f32 / 12.0 } else { 0.0 },
            100.0 * mean(&|y| y.farmed),
            100.0 * mean(&|y| y.herded),
            techs,
            polyg,
            div,
            ratio
        );
        for k in culture::FEROCITY..customs_held(worlds.iter().any(|w| w.cfg.hierarchy)) {
            print!("{:>7.2}", mean(&|y| y.customs[k]));
        }
        for t in Trait::ALL {
            let (sum, count) = alive.iter().filter_map(|w| w.stats.yearly.last()).filter(|y| y.population > 0).fold(
                (0.0, 0),
                |(s, c), y| (s + y.trait_means[t as usize], c + 1),
            );
            print!("{:>7.1}", if count > 0 { sum / count as f32 } else { f32::NAN });
        }
        println!();
    }
    let advanced = worlds.iter().any(|w| w.cfg.advanced_tech);
    let sea = worlds.iter().any(|w| w.cfg.terrain);
    let techs = Tech::ALL.into_iter().filter(|&t| (advanced || !t.is_advanced()) && (sea || !t.needs_water()) && (t != Tech::Coinage || worlds.iter().any(|w| w.cfg.guilds)) && (!matches!(t, Tech::Copperworking | Tech::Saltmaking) || worlds.iter().any(crate::mining::on)) && (!t.needs_horses() || worlds.iter().any(|w| w.cfg.horses)) && (t != Tech::Steelworking || worlds.iter().any(steel::on)) && (t != Tech::Brewing || worlds.iter().any(crate::brewing::on)) && (!matches!(t, Tech::Dairying | Tech::CropRotation | Tech::HeavyPlow) || worlds.iter().any(better_farming::on)) && (!matches!(t, Tech::Weaving | Tech::Dyeing) || worlds.iter().any(cloth::on)) && (!matches!(t, Tech::Sailing | Tech::Shipbuilding) || worlds.iter().any(ships::on)) && (!t.is_civic() || worlds.iter().any(civic::on)) && (!t.is_arms() || worlds.iter().any(arms::on))).count();
    println!("\nTrait columns are final means in surviving tribes (founders start at ~50); farmed is the share of last year's food from fields, herded that from herds; tech is techniques known per adult (of {}); polyg and div are the polygyny and division-of-labour customs (0 to 1, by population); m/f is men's strength over women's; feroc is ferocity in war, sp_men, sp_wom and sp_chi the share of beaten men, women and children spared, innov is the innovation custom and harsh the harshness of punishment, restr is restraint and rich_f the taste for rich food and ancest the honour paid to the dead, taboo how strictly taboos are kept and faith how devout people are (0 to 1, by population).", techs);
    if worlds.iter().any(|w| w.cfg.camps) {
        print_moves(worlds);
    }
    if worlds.iter().any(|w| w.stats.first_herd.is_some()) {
        print_wool_and_dung(worlds);
        print_lactase(worlds);
    }
    print_makeup(worlds);
    print_digestion(worlds);
    print_imitation(worlds);
    print_lessons(worlds);
    print_affairs(worlds);
    print_pits(worlds);
    print_crops(worlds);
    print_disasters(worlds);
    print_eras(worlds);
    print_homes(worlds);
    print_earthworks(worlds);
    print_inheritance(worlds);
    print_scars(worlds);
    print_better_farming(worlds);
    print_distinct(worlds);
    print_nomads(worlds);
    print_cloth(worlds);
    print_ships(worlds);
    print_civic(worlds);
    print_letters(worlds);
    print_arms(worlds);
    print_sieges(worlds);
    print_ravages(worlds);
    if let Some(line) = crate::banking::summary(worlds) {
        println!("{line}");
    }
    if let Some(line) = crate::bards::summary(worlds) {
        println!("{line}");
    }
    print_hosts(worlds);
    print_piracy(worlds);
    if let Some(line) = crate::naval::summary(worlds) {
        println!("{line}");
    }
    print_companies(worlds);
    print_statecraft(worlds);
    print_temple(worlds);
    crate::realms::report(worlds);
    crate::satraps::report(worlds);
    crate::socii::report(worlds);
    print_reputation(worlds);
    print_purses(worlds);
    print_wares(worlds);
    crate::money::print(worlds);
    crate::ores::print(worlds);
    crate::household::print(worlds);
    crate::salvage::print(worlds);
    print_interest(worlds);
    print_speculation(worlds);
    print_pricefix(worlds);
    print_luxuries(worlds);
    if let Some(line) = crate::servants::summary(worlds) {
        println!("{line}");
    }
    if let Some(line) = crate::offmap::summary(worlds) {
        println!("{line}");
    }
    if let Some(line) = crate::copper::summary(worlds) {
        println!("{line}");
    }
    if let Some(line) = crate::publicworks::summary(worlds) {
        println!("{line}");
    }
    print_soil(worlds);
    print_skills(worlds);
    print_ancestors(worlds);
    if worlds.iter().any(|w| w.cfg.disease) {
        println!("Sickness:");
        print_epidemics(worlds);
    }
    if worlds.iter().any(|w| w.cfg.nutrition) {
        println!("Ways of life:");
        print_ways(worlds);
    }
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
    let sum = |f: &dyn Fn(&crate::world::Stats) -> u32| worlds.iter().map(|w| f(&w.stats)).sum::<u32>();
    let convictions = sum(&|s| s.convictions);
    println!(
        "Crime: {:.1} thefts a year per 100 adults; {:.0}% ended in a conviction, {:.0}% of convictions wrongful",
        thefts_per_100(sum(&|s| s.food_thefts + s.goods_thefts), sum(&|s| s.adult_months.iter().sum())),
        pct(convictions, sum(&|s| s.food_thefts + s.goods_thefts)),
        pct(sum(&|s| s.wrongful_convictions), convictions)
    );
    let rates = [0, 1, 2].map(|k| thefts_per_100(sum(&|s| s.thefts[k]), sum(&|s| s.adult_months[k])));
    println!("Thefts a year per 100 adults in mild tribes {:.1}, middling {:.1}, harsh {:.1}", rates[0], rates[1], rates[2]);
    let by_band = |f: &dyn Fn(&crate::world::Stats, usize) -> u32| {
        [0, 1, 2].map(|k| thefts_per_100(sum(&|s| f(s, k)), sum(&|s| s.adult_months[k])))
    };
    let (attacks, killings) = (by_band(&|s, k| s.attacks_at_home[k]), by_band(&|s, k| s.killings[k]));
    println!(
        "Attacks over a grudge a year per 100 adults in mild tribes {:.2}, middling {:.2}, harsh {:.2}; killings {:.3}, {:.3}, {:.3}",
        attacks[0], attacks[1], attacks[2], killings[0], killings[1], killings[2]
    );
    let feuds = |chiefless: bool| {
        let began = worlds.iter().flat_map(|w| &w.feuds).filter(|f| f.answered() && f.chiefless == chiefless).count();
        let years = worlds.iter().map(|w| w.stats.chief_months[!chiefless as usize]).sum::<u64>() as f32 / 12_000.0;
        began as f32 / years.max(0.001)
    };
    println!("Feuds begun a year per 1,000 adults: {:.2} under a chief, {:.2} without one", feuds(false), feuds(true));
    let tempers: Vec<String> = TEMPERS
        .iter()
        .map(|&(label, of)| {
            let (n, kids) = family_size(worlds, of);
            format!("{label} {kids:.2} ({n:.0})")
        })
        .collect();
    println!("Children who grew up, by whether they ever attacked anyone: {}", tempers.join(", "));
    let lives: Vec<(f32, f32)> = PAST.iter().map(|&(_, of)| family_size(worlds, of)).collect();
    let lives: Vec<String> = PAST.iter().zip(lives).map(|((label, _), (n, kids))| format!("{label} {kids:.2} ({n:.0})")).collect();
    println!("Children who grew up, for people who reached {SETTLED_AGE}: {}", lives.join(", "));
    let sum64 = |f: &dyn Fn(&crate::world::Stats) -> f64| worlds.iter().map(|w| f(&w.stats)).sum::<f64>();
    let sumu64 = |f: &dyn Fn(&crate::world::Stats) -> u64| worlds.iter().map(|w| f(&w.stats)).sum::<u64>();
    let (fw, fl) = (sum(&|s| s.farm_war[0]), sum(&|s| s.farm_war[1]));
    let (bw, bl) = (sum(&|s| s.farm_battles[0]), sum(&|s| s.farm_battles[1]));
    let bn = (bw + bl).max(1) as f64;
    let (ft, gt) = (sumu64(&|s| s.farmer_turns).max(1) as f64, sumu64(&|s| s.forager_turns).max(1) as f64);
    println!(
        "War & farming: land fights/conquests won by more-farming side {fw} of {} ({:.0}%); all battles (>=20% gap) {bw} of {} ({:.0}%), avg fighter power {:.0} vs {:.0}; built {} shields, {} armor, {} bronze weapons{}; heavy commissions {} self / {} clients",
        fw + fl,
        pct(fw, fw + fl),
        bw + bl,
        pct(bw, bw + bl),
        sum64(&|s| s.farm_power[0]) / bn,
        sum64(&|s| s.farm_power[1]) / bn,
        sum(&|s| s.heavy_built[0]),
        sum(&|s| s.heavy_built[1]),
        sum(&|s| s.heavy_built[2]),
        iron_built(worlds.iter().any(|w| w.cfg.advanced_tech), sum(&|s| s.heavy_built[3])),
        sum(&|s| s.heavy_commissions[0]),
        sum(&|s| s.heavy_commissions[1]),
    );
    println!(
        "Free time: farmers {:.1}% free ({:.2}% craft, {:.2}% train, {:.2}% palisades, {:.3} heavy gear) vs foragers {:.1}% free ({:.2}% craft, {:.2}% train, {:.2}% palisades, {:.3} heavy gear)",
        100.0 * sum64(&|s| s.farmer_free) / ft,
        100.0 * sum64(&|s| s.farmer_craft) / ft,
        100.0 * sum64(&|s| s.farmer_train) / ft,
        100.0 * sum64(&|s| s.farmer_fort) / ft,
        sumu64(&|s| s.farmer_heavy) as f64 / ft,
        100.0 * sum64(&|s| s.forager_free) / gt,
        100.0 * sum64(&|s| s.forager_craft) / gt,
        100.0 * sum64(&|s| s.forager_train) / gt,
        100.0 * sum64(&|s| s.forager_fort) / gt,
        sumu64(&|s| s.forager_heavy) as f64 / gt,
    );
    let fort_battles = sum(&|s| s.fort_battles);
    let fort_wins = sum(&|s| s.fort_defender_wins);
    let (mut forts, mut fortified, mut fort_sum, mut fort_farm, mut farm_n, mut fort_other, mut other_n) = (0u32, 0u32, 0.0f32, 0.0f32, 0u32, 0.0f32, 0u32);
    for w in worlds {
        let (c, f, m, farm, other) = camp_forts(w);
        forts += c as u32;
        fortified += f as u32;
        fort_sum += m * c as f32;
        // Recover farm/other averages by weighting their counts only where present.
        let (nf, no) = camp_kinds(w);
        fort_farm += farm * nf as f32;
        farm_n += nf as u32;
        fort_other += other * no as f32;
        other_n += no as u32;
    }
    println!(
        "Fortifications: {fortified}/{forts} camps palisaded (avg {:.2}); farming camps avg {:.2} vs {:.2} elsewhere; defenders behind half-built or better walls won {fort_wins} of {fort_battles} battles ({:.0}%)",
        fort_sum / forts.max(1) as f32,
        fort_farm / farm_n.max(1) as f32,
        fort_other / other_n.max(1) as f32,
        pct(fort_wins, fort_battles)
    );
    print_winners(worlds);
}

/// Occupied camps, how many are at least half palisaded, average palisade
/// strength, and averages at camps whose adults farm and at the rest.
fn camp_forts(world: &World) -> (usize, usize, f32, f32, f32) {
    let mut camps: std::collections::BTreeMap<usize, bool> = Default::default();
    for t in &world.tribes {
        for &id in &t.members {
            let s = world.sim(id);
            if !s.alive || !s.is_born() || s.camp == camp::NO_CAMP {
                continue;
            }
            let farming = s.is_adult() && (!s.fields.is_empty() || s.partner.is_some_and(|p| !world.sim(p).fields.is_empty()));
            *camps.entry(s.camp).or_insert(false) |= farming;
        }
    }
    let (mut fortified, mut sum, mut farm, mut farm_n, mut other, mut other_n) = (0usize, 0.0f32, 0.0f32, 0usize, 0.0f32, 0usize);
    for (&c, &is_farm) in &camps {
        let f = camp::fort(world, c);
        sum += f;
        if f >= 0.5 {
            fortified += 1;
        }
        if is_farm {
            farm += f;
            farm_n += 1;
        } else {
            other += f;
            other_n += 1;
        }
    }
    let n = camps.len();
    (n, fortified, sum / n.max(1) as f32, farm / farm_n.max(1) as f32, other / other_n.max(1) as f32)
}

/// Number of farming and non-farming occupied camps.
fn camp_kinds(world: &World) -> (usize, usize) {
    let mut camps: std::collections::BTreeMap<usize, bool> = Default::default();
    for t in &world.tribes {
        for &id in &t.members {
            let s = world.sim(id);
            if !s.alive || !s.is_born() || s.camp == camp::NO_CAMP {
                continue;
            }
            let farming = s.is_adult() && (!s.fields.is_empty() || s.partner.is_some_and(|p| !world.sim(p).fields.is_empty()));
            *camps.entry(s.camp).or_insert(false) |= farming;
        }
    }
    camps.values().fold((0, 0), |(f, o), &farm| if farm { (f + 1, o) } else { (f, o + 1) })
}

fn thefts_per_100(thefts: u32, adult_months: u32) -> f32 {
    1200.0 * thefts as f32 / adult_months.max(1) as f32
}

fn print_crime(world: &World) {
    let s = &world.stats;
    let thefts = s.food_thefts + s.goods_thefts;
    println!("--------CRIME----------------");
    println!(
        "Thefts: {} of food ({:.0} in all; {} from granaries, {:.0} of grain; {} from fields before the harvest, {:.0} of crops; {} of animals, {:.0} head), {} of tools and clothes; {:.1} a year per 100 adults",
        s.food_thefts,
        s.food_stolen,
        s.grain_thefts,
        s.grain_stolen,
        s.crop_thefts,
        s.crops_stolen,
        s.animal_thefts,
        s.animals_stolen,
        s.goods_thefts,
        thefts_per_100(thefts, s.adult_months.iter().sum())
    );
    println!("Seen by someone: {:.0}%; the witness kept quiet in {:.0}% of those", pct(s.thefts_seen, thefts), pct(s.thefts_hushed_up, s.thefts_seen));
    println!(
        "Accusations: {} ({:.0}% false); judged by a patron {}, by a chief {}, by nobody {} (the victim took it back {} times)",
        s.accusations,
        pct(s.false_accusations, s.accusations),
        s.judged_by_patron,
        s.judged_by_chief,
        s.without_judge,
        s.taken_back
    );
    println!(
        "Convictions: {} ({:.0}% wrongful); {:.0} food paid back, {} beaten, {} thrown out of a network, {} exiled ({} taken in elsewhere, {} died alone), {} executed ({} of them innocent)",
        s.convictions,
        pct(s.wrongful_convictions, s.convictions),
        s.restitution,
        s.beatings,
        s.cast_out,
        s.exiled,
        s.exiles_taken_in,
        s.exiles_lost,
        s.executions,
        s.wrongful_executions
    );
    if crate::courts::on(world) {
        println!("{}", crate::courts::line(world));
    }
    if crate::procedure::on(world) {
        println!("{}", crate::procedure::line(world));
    }
    if crate::wrongs::on(world) {
        println!("{}", crate::wrongs::line(world));
    }
    if world.cfg.crews {
        let lasted: Vec<u32> = world.crews.iter().map(|c| c.ended.unwrap_or(world.month) - c.founded).collect();
        let n = world.crews.len().max(1) as f32;
        println!(
            "Crews: {} formed, {} still at it; {:.1} people at most and {:.1} years on average, and {:.1} in one in an average month. They did {} of the thefts, {:.1} hands to a job, for {:.0} food",
            world.crews.len(),
            world.crews.iter().filter(|c| c.ended.is_none()).count(),
            world.crews.iter().map(|c| c.peak as f32).sum::<f32>() / n,
            lasted.iter().sum::<u32>() as f32 / 12.0 / n,
            s.crew_months as f32 / world.month.max(1) as f32,
            s.crew_jobs,
            s.crew_hands as f32 / s.crew_jobs.max(1) as f32,
            s.crew_food
        );
        println!(
            "Of those caught, {} named their mates and {} kept quiet; {} came before a judge who was one of them; {} took the leader for their patron",
            s.crews_betrayed, s.kept_silent, s.looked_away, s.crew_sworn
        );
        println!(
            "Outcasts tried to rob a camp {} times, for {:.0} food; caught {} times, {} of them killed; {} people ran off to join them",
            s.prowls, s.prowl_food, s.prowlers_caught, s.prowlers_killed, s.ran_off
        );
    }
    if world.cfg.bosses {
        let b = &s.bosses;
        let gangs: Vec<_> = world.crews.iter().filter(|c| c.run).collect();
        println!(
            "Bosses: {} gangs, {} still going, {} people in the biggest; {} passed to a new boss. They ordered {} thefts at home and {} from other tribes ({} caught) for {:.0} food; {} victims were warned",
            gangs.len(),
            gangs.iter().filter(|c| c.ended.is_none()).count(),
            gangs.iter().map(|c| c.peak).max().unwrap_or(0),
            b.inherited,
            b.jobs,
            b.abroad,
            b.caught_abroad,
            b.food,
            b.warned
        );
        println!(
            "They asked {} people for a share: {} gave in, {} were beaten; {:.0} food paid, by {:.1} people in an average month. Their people gave them away {} times, {} convicted",
            b.demands,
            b.gave_in,
            b.beaten,
            b.dues,
            b.paying as f32 / world.month.max(1) as f32,
            b.named,
            b.convicted
        );
    }
    underworld(world);
    if world.cfg.crackdowns {
        let k = &s.crackdowns;
        println!(
            "Crackdowns on gangs: {} ({} led by the chief, {} against a chief), {} broke one up, {} of them without a fight; {} bosses put to death, {} driven out, {} let off with a beating; {} bosses who held out became chief; {} others died",
            k.called, k.by_chief, k.against_chief, k.won, k.gave_in, k.killed, k.driven_out, k.let_off, k.seized, k.fallen
        );
    }
    if crate::spies::on(world) {
        println!("{}", crate::spies::line(world));
    }
    if world.cfg.tributaries {
        let t = &s.tribute;
        println!(
            "Tribute between tribes: {} demands before an attack, {} gave in, and {} more after they were beaten ({} had paid someone else); {:.0} food sent in {:.0} tribe-years; {} refused to go on, {} slipped away; overlords helped to defend one {} times with {} people; {} paid one overlord at most",
            t.asked, t.gave_in, t.after_defeat, t.changed_hands, t.food, t.months as f32 / 12.0, t.defied, t.slipped_away, t.defended, t.helpers, t.most
        );
        println!(
            "  Calls to fight for an overlord: {} answered, {} refused; {} people sent to attack and {} to defend, {:.0} food in spoils",
            t.answered, t.refused, t.levied_attack, t.levied_defence, t.spoils
        );
    }
    if world.cfg.specialists {
        let t = &s.specialists;
        let years = s.yearly.len().max(1) as f32;
        let (chiefdoms, tribe_years) = s.yearly.iter().fold((0, 0), |(c, n), y| (c + y.chiefdoms, n + y.tribes as u32));
        println!(
            "Chiefdoms: {} formed and {} fell apart; tribes lived as chiefdoms {:.0}% of the time; inequality in stores (Gini) {:.2} on average",
            t.chiefdoms_formed,
            t.chiefdoms_lapsed,
            pct(chiefdoms, tribe_years),
            s.yearly.iter().map(|y| y.gini).sum::<f32>() / years
        );
        println!(
            "Specialists: {}, {}, {} and {} taken on; {} let go when the food ran low and {} for other reasons; {} moved to serve a neighbour; {:.0} food paid to them; smiths made {} light and {} heavy goods; {:.0} prestige to those who keep them",
            some(t.smiths_hired as usize, "smith"),
            some(t.fighters_hired as usize, "fighter"),
            some(t.priests_hired as usize, "priest"),
            some(t.scribes_hired as usize, "scribe"),
            t.shock_collapses,
            t.let_go,
            t.migrated,
            t.wages,
            t.light_made,
            t.heavy_made,
            t.court_prestige
        );
    }
    if crate::guards::on(world) {
        println!("{}", crate::guards::line(world));
    }
    if crate::legitimacy::on(world) {
        println!("{}", crate::legitimacy::line(world));
    }
    if crate::descent::on(world) {
        println!("{}", crate::descent::line(world));
    }
    if crate::oaths::on(world) {
        println!("{}", crate::oaths::line(world));
    }
    if crate::citizens::on(world) {
        println!("{}", crate::citizens::line(world));
    }
    if crate::colonies::on(world) {
        println!("{}", crate::colonies::line(world));
    }
    if crate::alliances::on(world) {
        println!("{}", crate::alliances::line(world));
    }
    if world.cfg.hierarchy && world.cfg.specialists {
        println!("{}", nobility_line(world));
        if crate::peerage::on(world) {
            println!("{}", crate::peerage::line(world));
        }
        if crate::crowns::on(world) {
            println!("{}", crate::crowns::line(world));
        }
        if crate::tenants::on(world) {
            println!("{}", crate::tenants::line(world));
        }
        if world.cfg.unfree && world.cfg.bondage {
            println!("Owned for debt: {} who could never have paid it off", s.owned_for_debt);
        }
        if crate::gentry::on(world) {
            println!("Noble names: {} who ruled or governed came to be held for noble, and {} had nothing left to live like one", s.nobility.raised, s.nobility.poor);
        }
        if crate::manors::on(world) {
            println!("{}", crate::manors::line(world));
        }
        if crate::privy::on(world) {
            println!("{}", crate::privy::line(world));
        }
        if crate::demesne::on(world) {
            println!("{}", crate::demesne::line(world));
        }
        if crate::latifundia::on(world) {
            println!("{}", crate::latifundia::line(world));
        }
        if crate::levies::on(world) {
            println!("{}", crate::levies::line(world));
        }
        if crate::corvee::on(world) {
            println!("{}", crate::corvee::line(world));
        }
        if crate::armies::on(world) {
            println!("{}", crate::armies::line(world));
        }
        if crate::generals::on(world) {
            println!("{}", crate::generals::line(world));
        }
        if world.cfg.secession {
            println!("{}", crate::secession::line(world));
        }
        if crate::breakaway::on(world) {
            println!("{}", crate::breakaway::line(world));
        }
        if crate::honors::on(world) {
            println!("{}", crate::honors::line(world));
        }
        if crate::agrarian::on(world) {
            println!("{}", crate::agrarian::line(world));
        }
        if crate::submission::on(world) {
            println!("{}", crate::submission::line(world));
        }
        if crate::peasants::on(world) {
            println!("{}", crate::peasants::line(world));
        }
        if crate::breakdown::on(world) {
            println!("{}", crate::breakdown::line(world));
        }
    }
    if world.cfg.urbanisation {
        let u = &s.urban;
        let years = s.yearly.len().max(1) as f32;
        println!(
            "Settlements: {} and {} arose; at most {} and {} at once; drains built {}; on average filth {:.1} and sanitation {:.0}%",
            some(u.villages_risen as usize, "village"),
            some(u.towns_risen as usize, "town"),
            some(u.peak_villages as usize, "village"),
            some(u.peak_towns as usize, "town"),
            some(u.sanitation_built as usize, "time"),
            s.yearly.iter().map(|y| y.filth_mean).sum::<f32>() / years,
            100.0 * s.yearly.iter().map(|y| y.sanitation_mean).sum::<f32>() / years
        );
    }
    if world.cfg.writing {
        let w = &s.writing;
        println!(
            "Writing: {} recorded and {} lapsed; {} of {} for {:.0} food; land disputes ({} over estates, {} encroachments): {} over recorded holdings ({} upheld) and {} over unrecorded ({} upheld); {:.0} food of debt recovered and {:.0} paid in land tax",
            some(w.titles_recorded as usize, "title"),
            w.titles_lapsed,
            some(w.sales as usize, "land sale"),
            some(w.plots_sold as usize, "plot"),
            w.sale_food,
            w.estates_contested,
            w.encroachments,
            w.disputes_by_record,
            w.upheld_by_record,
            w.disputes_unrecorded,
            w.upheld_unrecorded,
            w.debt_recovered,
            w.land_tax
        );
    }
    if world.cfg.belief {
        let b = &s.belief;
        let held: std::collections::BTreeSet<u32> = world.population().map(|s| s.faith).filter(|&f| f != belief::NO_FAITH).collect();
        let neighbours = if crate::heresies::on(world) {
            let preached = s.heresies.converted_abroad;
            format!("{} through neighbours and {preached} through island preachers", b.spread_abroad - preached)
        } else {
            format!("{} through neighbours", b.spread_abroad)
        };
        println!(
            "Belief: {} built, {} taken by the same faith and {} desecrated by another; {} held, {:.0} food sacrificed and {:.0} eaten at them; {} changed faith at home and {neighbours}; {} by bands that left, {} from within and {} of the freed and outcast, {} still held; {} of other faiths leaned on, {} gave in; {} brokered by priests; {} set aside",
            some(b.monuments_built as usize, "monument"),
            b.monuments_captured,
            b.desecrated,
            some(b.rituals as usize, "rite"),
            b.offerings,
            b.feast_food,
            b.conversions,
            some(b.schisms as usize, "schism"),
            some(b.reforms as usize, "reform"),
            some(b.liberation_faiths as usize, "faith"),
            some(held.len(), "faith"),
            if b.persecutions == 1 { "1 person".to_string() } else { format!("{} people", b.persecutions) },
            b.forced_conversions,
            some(b.truces_brokered as usize, "truce"),
            some(b.groves_set as usize, "sacred grove")
        );
        if let Some(line) = crate::pantheon::line(world) {
            println!("{line}");
        }
        if let Some(line) = crate::roles::line(world) {
            println!("{line}");
        }
        if let Some(line) = crate::calendar::line(world) {
            println!("{line}");
        }
        if let Some(line) = crate::missions::line(world) {
            println!("{line}");
        }
        if crate::heresies::on(world) {
            println!("{}", crate::heresies::line(world));
        }
        if crate::sacrifice::on(world) {
            println!("{}", crate::sacrifice::line(world));
        }
        if crate::afterlife::on(world) {
            println!("{}", crate::afterlife::line(world));
        }
        if crate::ascetics::on(world) {
            println!("{}", crate::ascetics::line(world));
        }
        if crate::charity::on(world) {
            println!("{}", crate::charity::line(world));
        }
        if crate::omens::on(world) {
            println!("{}", crate::omens::line(world));
        }
    }
    if crate::speciation::on(world) {
        println!("{}", crate::speciation::line(world));
    }
    if world.cfg.warbands {
        let w = &s.warbands;
        println!(
            "Warbands: {} formed, {} still together, {} at most in one; {} and {} over who leads; captains led {} and warbands carried off {:.0} food; {} a captain became chief, {} by beating the one before; a warband captain ruled in {:.0}% of the months tribes had a chief",
            w.formed,
            world.warbands.iter().filter(|b| b.ended.is_none()).count(),
            some(w.peak_size as usize, "warrior"),
            some(w.captain_successions as usize, "captain succession"),
            some(w.internal_duels as usize, "duel"),
            some(w.warband_raids as usize, "raid"),
            w.warband_spoils,
            some(w.warband_chiefs as usize, "time"),
            w.warband_coups,
            pct(w.warchief_months, w.chief_months)
        );
    }
    if crate::adventurers::on(world) {
        println!("{}", crate::adventurers::line(world));
    }
    if guilds::on(world) {
        let g = &s.guilds;
        let ([craft, scribal, merchant, _], members) = guilds::count(world);
        println!(
            "Guilds: {} formed ({craft} still active), {} ({scribal} still active) and {} ({merchant} still active), {} in them now; {:.0} paid in dues and {:.0} food given to their hungry; {}, {}; {} learned across borders within an order; {} hired, {} bought from bandits; {} of a house became chief; {} with bosses",
            some(g.craft_formed as usize, "craft guild"),
            some(g.scribal_formed as usize, "scribal order"),
            some(g.merchant_formed as usize, "merchant house"),
            if members == 1 { "1 person".to_string() } else { format!("{members} people") },
            g.guild_dues,
            g.aid,
            some(g.strikes as usize, "strike"),
            some(g.migrations as usize, "walkout"),
            some(g.order_shares as usize, "craft"),
            some(g.guards_hired as usize, "guard"),
            some(g.house_passages as usize, "safe passage"),
            some(g.patrician_chiefs as usize, "head"),
            some(g.boss_clashes as usize, "clash").replace("clashs", "clashes")
        );
    }
    if world.cfg.bondage {
        let b = &s.bondage;
        println!(
            "Bondage: {} enslaved in war, {} bound for debt, {} who sold themselves and {} held for a fine; {} taken, who bore {} born free; {} between slaves, and {} born into bondage; {} sold at home and {} abroad for {:.0} food",
            b.enslaved_war,
            b.debt_bound,
            b.self_indentured,
            b.penal_bound,
            some(b.concubines_taken as usize, "concubine"),
            if b.concubine_births == 1 { "1 child".to_string() } else { format!("{} children", b.concubine_births) },
            some(b.slave_marriages as usize, "marriage"),
            if b.born_bound == 1 { "1 child".to_string() } else { format!("{} children", b.born_bound) },
            b.sold_home,
            b.sold_abroad,
            b.sale_food
        );
        if world.cfg.stores_for_slaves {
            println!("  Taken in: {} war captives became their captors' own, among peoples who keep no stores", b.taken_in);
        }
        println!(
            "  Freed: {} who worked off what they owed, {} set free by their holder and {} on his death as the mother of his child; {} got away home and {} into the wild, {} were caught; {}, {} of them won, {} by founding a tribe, {} dead",
            b.freed_debt,
            b.freed_manumitted,
            b.freed_widowed,
            b.escapes_home,
            b.escapes_wild,
            b.escapes_caught,
            some(b.revolts as usize, "revolt"),
            b.revolts_won,
            b.revolts_freed_tribes,
            b.revolt_deaths
        );
    }
    if world.cfg.tongues {
        let t = &s.tongues;
        println!(
            "Tongues: {} took up their tribe's tongue and {} of foreign speech grew up with it; {} left over their speech; {}, {} of them won; {} went over to their chief's tongue and {} took up another than the one they came from",
            if t.assimilated == 1 { "1 person".to_string() } else { format!("{} people", t.assimilated) },
            if t.raised_in_majority == 1 { "1 child".to_string() } else { format!("{} children", t.raised_in_majority) },
            if t.ethnic_splits == 1 { "1 people".to_string() } else { format!("{} peoples", t.ethnic_splits) },
            some(t.uprisings as usize, "uprising"),
            t.uprisings_won,
            some(t.language_shifts as usize, "tribe"),
            some(t.revivals as usize, "new tribe")
        );
    }
    if world.cfg.trade {
        let t = &s.trade;
        println!(
            "Trade: {} to barter ({} abroad, {} at a market) and {} of gifts, tribute or slaves; {:.0} food paid for {} goods and {:.0} wool, {:.0} food lost on the way; at most {} and {} at once, {} with a track or better now; {} took the long way round, {} were called off and {} went escorted; {} caught sickness on the way",
            some(t.trips as usize, "trip"),
            t.abroad,
            t.at_market,
            some(t.shipments as usize, "shipment"),
            t.food_traded,
            t.goods_traded,
            t.wool_traded,
            t.food_lost,
            some(t.markets_peak as usize, "market"),
            some(t.roads_peak as usize, "road parcel"),
            some(t.tracks_active as usize, "parcel"),
            t.detours,
            t.halted,
            t.escorted,
            if t.disease_carried == 1 { "1 person".to_string() } else { format!("{} people", t.disease_carried) }
        );
    }
    if guilds::on(world) {
        let g = &s.guilds;
        let (coin, coin_tribes) = guilds::money(world);
        let coin = world.coins(coin);
        println!(
            "Money: {:.0} coin minted, {:.0} changed hands, {:.0} taken by force, {:.0} buried with the heirless; {} by merchant houses, {:.0} profit; {:.0} lent and {:.0} never repaid; {coin:.0} in circulation now, among {}",
            world.coins(g.coin_minted),
            world.coins(g.coin_traded),
            world.coins(g.coin_looted),
            world.coins(g.coin_buried),
            some(g.arbitrage_trips as usize, "trading journey"),
            world.coins(g.arbitrage_profit),
            world.coins(g.lent),
            world.coins(g.bad_debts),
            some(coin_tribes as usize, "tribe")
        );
    }
    if world.cfg.bandits {
        let b = &s.bandits;
        println!(
            "Bandits: {} formed, {} still active, {} at most at once; recruits: {} for want of land, {} after a failed harvest, {} thieves; {} paid ({:.0} food); {}, {} won, {} dead, {:.0} food and {} goods looted; {} cleared, {} to clear one failed; {} bought ({:.0} food); bosses sheltered bands {} and took {:.0} food, {} over the road; {} settled on land, {} took over villages",
            some(b.bands_formed as usize, "band"),
            bandit_bands(world).count(),
            b.bands_peak,
            b.recruits_landless,
            b.recruits_failed_harvest,
            b.recruits_thieves,
            some(b.tolls_paid as usize, "toll"),
            b.toll_food,
            some(b.ambushes as usize, "ambush").replace("ambushs", "ambushes"),
            b.ambushes_won,
            b.ambush_deaths,
            b.loot_food,
            b.loot_goods,
            some(b.cleared as usize, "hideout"),
            some(b.clear_failed as usize, "attempt"),
            some(b.safe_conducts as usize, "safe-conduct"),
            b.safe_conduct_food,
            some(b.boss_shelters as usize, "time"),
            b.boss_cut,
            some(b.boss_fights as usize, "turf fight"),
            b.settled,
            b.takeovers
        );
    }
    if world.cfg.terrain {
        println!("{}", terrain_line(world));
    }
    if mining::on(world) {
        println!("{}", mining_line(world));
    }
    if steel::on(world) {
        println!("{}", arms_line(world));
    }
    if tools::on(world) {
        println!("{}", tools_line(world));
    }
    if world.cfg.turf {
        let t = &s.turf;
        println!(
            "Turf wars: {} fights, {} of them between tribes, {} won by whoever began it; {} bosses killed, {} bowed to the winner and brought {} people; {} who paid changed hands; {} others died",
            t.fights, t.abroad, t.won, t.killed, t.bowed, t.swallowed, t.taken, t.fallen
        );
    }
    let lives: Vec<String> = PAST
        .iter()
        .map(|&(label, of)| {
            let (n, kids) = family_size(std::slice::from_ref(world), of);
            format!("{label} {kids:.2} ({n:.0} people)")
        })
        .collect();
    println!("Children who grew up, for people who reached {SETTLED_AGE}: {}", lives.join(", "));
    print_violence(world);
}

/// Attacks and killings over grudges, and the feuds they grew into.
fn print_violence(world: &World) {
    let s = &world.stats;
    let bands = ["mild", "middling", "harsh"];
    let by_band: Vec<String> = (0..3)
        .filter(|&b| s.adult_months[b] > 0)
        .map(|b| {
            format!(
                "{} in {} tribes ({:.1} and {:.2} a year per 100 adults)",
                s.killings[b],
                bands[b],
                thefts_per_100(s.attacks_at_home[b], s.adult_months[b]),
                thefts_per_100(s.killings[b], s.adult_months[b])
            )
        })
        .collect();
    println!(
        "Attacks over a grudge: {} inside tribes, {} across borders; {} of them were revenge for blood",
        s.attacks_at_home.iter().sum::<u32>(),
        s.attacks_abroad,
        s.vengeance
    );
    println!(
        "Killed in them: {}, and {} across borders; nobody was ever blamed for {}",
        by_band.join(", "),
        s.killings_abroad,
        s.unsolved
    );
    let feuds: Vec<_> = world.feuds.iter().filter(|f| f.answered()).collect();
    if !feuds.is_empty() {
        let n = feuds.len() as f32;
        let years = feuds.iter().map(|f| f.ended.map_or(world.month, |e| e.0) - f.started).sum::<u32>() as f32 / 12.0 / n;
        let deaths: Vec<u32> = feuds.iter().map(|f| f.deaths.iter().sum()).collect();
        let ended = |how: fn(FeudEnd) -> bool| feuds.iter().filter(|f| f.ended.is_some_and(|e| how(e.1))).count();
        let rate = |chief: usize| {
            let began = feuds.iter().filter(|f| f.chiefless != (chief == 1)).count();
            began as f32 / (s.chief_months[chief].max(1) as f32 / 12.0 / 1000.0)
        };
        println!(
            "Feuds: {} acts of revenge were answered and became one, lasting {years:.1} years and costing {:.1} lives on average (most: {}); {} between tribes",
            feuds.len(),
            deaths.iter().sum::<u32>() as f32 / n,
            deaths.iter().max().unwrap_or(&0),
            feuds.iter().filter(|f| f.tribes[0] != f.tribes[1]).count()
        );
        println!(
            "They ended by a shared boss {}, by blood money {}, by moving apart {}, by being forgotten {}; begun per 1,000 adults a year {:.2} under a chief, {:.2} without one",
            ended(|e| matches!(e, FeudEnd::Settled(_))),
            ended(|e| e == FeudEnd::Paid),
            ended(|e| e == FeudEnd::Apart),
            ended(|e| e == FeudEnd::Faded),
            rate(1),
            rate(0)
        );
    }
    if world.cfg.feud_parties && world.cfg.crime {
        let a = &s.avengers;
        println!(
            "Avengers: {} fell going for someone alone, and nobody killed more than {} of them. {} parties of {:.1} people (at most {}) went instead, against {:.1} who stood against each (at most {}): {} won, killing {} they came for and {} beside them, and {} avengers fell. {} times there were too few to go: a judge ended it {} times, blood money {}, {} had it done for pay, and {} waited",
            a.fell_alone,
            world.felled.values().max().unwrap_or(&0),
            a.parties,
            a.people as f32 / a.parties.max(1) as f32,
            a.largest,
            a.stood as f32 / a.parties.max(1) as f32,
            a.most_stood,
            a.won,
            a.killed,
            a.beside,
            a.fell_together,
            a.too_few,
            a.judged,
            a.paid,
            a.hired,
            a.waited
        );
    }
    println!("To get out of a feud, {} families moved camp and {} left their tribe", s.feud_moves, s.feud_splits);
    if crate::witchcraft::on(world) {
        println!("{}", crate::witchcraft::line(world));
    }
    let lives: Vec<String> = TEMPERS
        .iter()
        .map(|&(label, of)| {
            let (n, kids) = family_size(std::slice::from_ref(world), of);
            format!("{label} {kids:.2} ({n:.0} people)")
        })
        .collect();
    println!("Children who grew up, by whether they ever attacked anyone: {}", lives.join(", "));
}

const TEMPERS: [Past; 2] = [("never", |s| s.attacks == 0), ("did", |s| s.attacks > 0)];

/// Age in years by which most people have had their children. Families are
/// compared only among those who reached it, since a long life gives more
/// time both to steal and to raise children.
const SETTLED_AGE: u32 = 45;

/// A label and who it covers.
type Past = (&'static str, fn(&Sim) -> bool);

const PAST: [Past; 3] = [
    ("never stole", |s| s.thefts == 0),
    ("stole unpunished", |s| s.thefts > 0 && s.convictions == 0),
    ("stole and were convicted", |s| s.thefts > 0 && s.convictions > 0),
];

/// How many people of a kind died past `SETTLED_AGE`, and how many of their
/// children grew up on average.
fn family_size(worlds: &[World], of: fn(&Sim) -> bool) -> (f32, f32) {
    let (mut people, mut grown) = (0u32, 0usize);
    for w in worlds {
        for s in w.sims.iter().filter(|s| !s.alive && s.age >= SETTLED_AGE * 12 && of(s)) {
            people += 1;
            grown += s.children.iter().filter(|&&c| w.sim(c).is_adult()).count();
        }
    }
    (people as f32, grown as f32 / people.max(1) as f32)
}

fn methods_in(worlds: &[World]) -> Vec<ElectionMethod> {
    ElectionMethod::ALL.into_iter().filter(|m| worlds.iter().any(|w| w.cfg.election == *m)).collect()
}

fn short(t: Trait) -> &'static str {
    match t {
        Trait::Intelligence => "intel",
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
        Trait::KinPreference => "kin",
        Trait::Inventiveness => "inv",
        Trait::Tradition => "trad",
        Trait::Dimorphism => "dimor",
    }
}

/// How many of the customs there are to tell of: the last is on rank.
fn customs_held(hierarchy: bool) -> usize {
    if hierarchy { culture::COUNT } else { culture::HIERARCHY }
}

/// Yearly time series for every run, for analysis in Python, R, a spreadsheet...
pub fn write_csv(worlds: &[World], out: &mut impl Write) -> io::Result<()> {
    write!(out, "election,seed,year,population,tribes,food_store,policy,techs,hungry,well_fed,crowding,strength_ratio,polygynous_men,unmarried_men,farmed,farmers,seed_quality,big_game,small_game,plants,moves,camps,large_in_several,work,food_per_head,density,restraint_rich,restraint_poor,from_restrained,from_unrestrained,guard,poached,food_sparse,hungry_sparse,stock_sparse,food_crowded,hungry_crowded,stock_crowded")?;
    let held = customs_held(worlds.iter().any(|w| w.cfg.hierarchy));
    for name in &culture::NAMES[..held] {
        write!(out, ",{name}")?;
    }
    for t in Trait::ALL {
        write!(out, ",{}", t.name())?;
    }
    let founders = worlds.iter().map(|w| w.founders.len()).max().unwrap_or(0);
    for k in 1..=founders {
        write!(out, ",line_{k},ancestry_{k}")?;
    }
    for name in ["herded", "milked", "herders", "goats", "cattle", "nourished", "stature", "sick_deaths", "epidemic_deaths", "lactase", "lactase_herders"] {
        write!(out, ",{name}")?;
    }
    for name in skills::NAMES {
        write!(out, ",skill_{name}")?;
    }
    write!(out, ",soil,resting,roots,surplus_mean,surplus_max,chiefdoms,smiths,fighters,gini,priests,monuments,scribes,records_mean,titled_plots,untitled_plots,villages,towns,filth_mean,sanitation_mean,warbands,warband_warriors,warchiefs,slaves,indentured,concubines,minority_share,mixed_tribes,assimilated,ethnic_splits,markets,roads,trade_trips,bandit_bands,bandits_pop,area_km2,density_km2,pop_island,pop_river,boat_adults,bridges,mills")?;
    let coined = worlds.iter().any(|w| w.cfg.guilds);
    if coined {
        write!(out, ",craft_guilds,scribal_orders,merchant_houses,guild_members,coin,coin_tribes")?;
    }
    let named = worlds.iter().any(|w| w.cfg.reputation);
    if named {
        write!(out, ",frauds,frauds_found,complaints,boycotts,expelled,defaults,house_name")?;
    }
    let hoards = worlds.iter().any(speculation::on);
    if hoards {
        write!(out, ",hoards,hoarded,grain_bought,grain_sold,grain_riots")?;
    }
    let mined = worlds.iter().any(|w| w.cfg.mining);
    if mined {
        write!(out, ",active_mines,copper_mined,tin_mined,iron_mined,silver_mined,salt_mined,mine_deaths")?;
    }
    let mounted = worlds.iter().any(|w| w.cfg.horses);
    if mounted {
        write!(out, ",horses,chariots")?;
    }
    let ranked = worlds.iter().any(|w| w.cfg.hierarchy);
    if ranked {
        write!(out, ",noble_houses,nobles,mean_hierarchy,egalitarian_tribes,aristocratic_tribes")?;
    }
    let landed = worlds.iter().any(crate::peerage::on);
    if landed {
        write!(out, ",noble_lands")?;
    }
    let templed = worlds.iter().any(temple_politics::on);
    if templed {
        write!(out, ",temple_quarrels,temple_seized,temple_seized_coin,temple_bans")?;
    }
    let mixed = worlds.iter().any(crate::polities::on);
    if mixed {
        write!(out, ",customs_changed,kings_kept_on,houses_took_over")?;
    }
    let divided = worlds.iter().any(crate::civil::on);
    if divided {
        write!(out, ",civil_wars,civil_war_deaths,counter_coups")?;
    }
    let steeled = worlds.iter().any(|w| w.cfg.steel);
    if steeled {
        write!(out, ",copper_forged,bronze_forged,iron_forged,steel_forged,copper_held,bronze_held,iron_held,steel_held,armed")?;
    }
    let tooled = worlds.iter().any(|w| w.cfg.metal_tools);
    if tooled {
        for t in tools::TIERS {
            write!(out, ",{0}_tools_forged,{0}_tools_held", t.name)?;
        }
        write!(out, ",tooled_farmers,tooled_miners")?;
    }
    let shady = worlds.iter().any(|w| w.cfg.murder || w.cfg.kidnapping || w.cfg.gambling || w.cfg.prostitution || w.cfg.slavers);
    if shady {
        write!(out, ",murders,kidnapped,hostages,staked,gaming_houses,company_workers,slaver_guilds,tolls,smuggled,hired_bands,embezzled,taverns,evenings,feasts,tavern_loans,owed_to_taverns")?;
    }
    let pleading = worlds.iter().any(|w| w.cfg.recourse);
    if pleading {
        write!(out, ",keeper_warnings,licensed_houses,houses_seized,food_seized,food_given_back")?;
    }
    let feuding = worlds.iter().any(|w| w.cfg.feud_parties);
    if feuding {
        write!(out, ",avengers_fell_alone,avenging_parties,avengers_waited")?;
    }
    let (varied, bodily) = (worlds.iter().any(|w| w.cfg.climate), worlds.iter().any(|w| w.cfg.physique));
    if varied {
        write!(out, ",warmth,hardiness,ill_suited,climate_food")?;
    }
    if bodily {
        write!(out, ",endurance,thrift,work_food")?;
    }
    let copies = worlds.iter().any(|w| w.cfg.imitation);
    if copies {
        write!(out, ",conformity,views_within,views_between")?;
    }
    let learns = worlds.iter().any(|w| w.cfg.lessons);
    if learns {
        write!(out, ",sharing_changes,against_nature")?;
    }
    let strays = worlds.iter().any(|w| w.cfg.affairs);
    if strays {
        write!(out, ",fidelity,lovers,not_his,broken_marriages,disowned")?;
    }
    let digs = worlds.iter().any(|w| w.cfg.pits);
    if digs {
        write!(out, ",storage_pits,underground,potted")?;
    }
    let grows = worlds.iter().any(|w| w.cfg.crop_diversity || w.cfg.blight);
    if grows {
        write!(out, ",grain_share,tuber_share,pulse_share,blighted")?;
    }
    let struck = worlds.iter().any(|w| w.cfg.disasters);
    if struck {
        write!(out, ",drought,disasters,disaster_deaths,remembered")?;
    }
    let apocalyptic = worlds.iter().any(|w| w.cfg.apocalyptic);
    if apocalyptic {
        write!(out, ",eruptions,tsunamis")?;
    }
    let aged = worlds.iter().any(|w| w.cfg.tech_eras);
    if aged {
        write!(out, ",latest_era,stone_age,neolithic,copper_age,bronze_age,iron_age")?;
    }
    let housed = worlds.iter().any(homes::on);
    if housed {
        write!(out, ",housed,roof,huts,timber_houses,stone_houses")?;
    }
    let dug = worlds.iter().any(earthworks::on);
    if dug {
        write!(out, ",watered,terraced")?;
    }
    let heirship = worlds.iter().any(crate::inheritance::on);
    if heirship {
        write!(out, "{}", crate::inheritance::CSV_HEAD)?;
    }
    let scarred = worlds.iter().any(crate::scars::on);
    if scarred {
        write!(out, "{}", crate::scars::CSV_HEAD)?;
    }
    let families = worlds.iter().any(crate::families::on);
    if families {
        write!(out, "{}", crate::families::CSV_HEAD)?;
    }
    let corvee = worlds.iter().any(crate::corvee::on);
    if corvee {
        write!(out, "{}", crate::corvee::CSV_HEAD)?;
    }
    let farms_better = worlds.iter().any(better_farming::on);
    if farms_better {
        write!(out, ",dairies,rotated,heavy_plows,orchards")?;
    }
    let roams = worlds.iter().any(nomads::on);
    if roams {
        write!(out, ",nomad_tribes,nomads,nomad_camps")?;
    }
    let weaves = worlds.iter().any(cloth::on);
    if weaves {
        write!(out, ",in_cloth,in_finery")?;
    }
    let sails = worlds.iter().any(ships::on);
    if sails {
        write!(out, ",sailing_boats,merchantmen,galleys")?;
    }
    let civil = worlds.iter().any(civic::on);
    if civil {
        write!(out, ",written_laws,clerks,paved,aqueducts")?;
    }
    let scrolls = worlds.iter().any(letters::on);
    if scrolls {
        write!(out, ",libraries,treaties,scriptures")?;
    }
    let armed = worlds.iter().any(arms::on);
    if armed {
        write!(out, ",composite_bows,bronze_armor,mail,cavalry,engines")?;
    }
    let walled = worlds.iter().any(sieges::on);
    if walled {
        write!(out, ",stone_walls,sieges")?;
    }
    let digests = worlds.iter().any(|w| w.cfg.dietary_genes);
    if digests {
        write!(out, ",starch,starch_farmers,tolerance")?;
    }
    let lends = worlds.iter().any(interest::on);
    if lends {
        write!(out, ",interest_rate,neighbours_lent,owed_to_neighbours,unpaid_loans,refused_loans")?;
    }
    let capped = worlds.iter().any(pricefix::on);
    if capped {
        write!(out, ",price_caps,price_decrees,grain_held_back,grain_sly,grain_seized")?;
    }
    let fine = worlds.iter().any(luxury::on);
    if fine {
        write!(out, ",luxuries_made,luxuries_sold,luxury_coin,luxury_holders,luxury_worth")?;
    }
    let staffed = worlds.iter().any(crate::servants::on);
    if staffed {
        write!(out, ",house_slaves,servants,rulers_slaves,servant_coin")?;
    }
    let patrons = worlds.iter().any(crate::patronage::on);
    if patrons {
        write!(out, "{}", crate::patronage::CSV_HEAD)?;
    }
    let schools = worlds.iter().any(crate::academies::on);
    if schools {
        write!(out, "{}", crate::academies::CSV_HEAD)?;
    }
    let risked = worlds.iter().any(crate::ventures::on);
    if risked {
        write!(out, "{}", crate::ventures::CSV_HEAD)?;
    }
    let beyond = worlds.iter().any(crate::offmap::on);
    if beyond {
        write!(out, "{}", crate::offmap::CSV_HEAD)?;
    }
    let built = worlds.iter().any(crate::publicworks::on);
    if built {
        write!(out, "{}", crate::publicworks::CSV_HEAD)?;
    }
    let copper = worlds.iter().any(crate::copper::on);
    if copper {
        write!(out, "{}", crate::copper::CSV_HEAD)?;
    }
    let free = worlds.iter().any(crate::worth::on);
    if free {
        write!(out, "{}", crate::worth::CSV_HEAD)?;
    }
    let several = worlds.iter().any(crate::pantheon::on);
    if several {
        write!(out, "{}", crate::pantheon::CSV_HEAD)?;
    }
    let ordered = worlds.iter().any(crate::roles::on);
    if ordered {
        write!(out, "{}", crate::roles::CSV_HEAD)?;
        write!(out, "{}", crate::calendar::CSV_HEAD)?;
    }
    let preached = worlds.iter().any(crate::missions::on);
    if preached {
        write!(out, "{}", crate::missions::CSV_HEAD)?;
    }
    let offered = worlds.iter().any(crate::sacrifice::on);
    if offered {
        write!(out, "{}", crate::sacrifice::CSV_HEAD)?;
    }
    let bewitched = worlds.iter().any(crate::witchcraft::on);
    if bewitched {
        write!(out, "{}", crate::witchcraft::CSV_HEAD)?;
    }
    let hereafter = worlds.iter().any(crate::afterlife::on);
    if hereafter {
        write!(out, "{}", crate::afterlife::CSV_HEAD)?;
    }
    let withdrawn = worlds.iter().any(crate::ascetics::on);
    if withdrawn {
        write!(out, "{}", crate::ascetics::CSV_HEAD)?;
    }
    let giving = worlds.iter().any(crate::charity::on);
    if giving {
        write!(out, "{}", crate::charity::CSV_HEAD)?;
    }
    let asked = worlds.iter().any(crate::omens::on);
    if asked {
        write!(out, "{}", crate::omens::CSV_HEAD)?;
    }
    let assembled = worlds.iter().any(crate::citizens::on);
    if assembled {
        write!(out, "{}", crate::citizens::CSV_HEAD)?;
    }
    let waves = worlds.iter().any(crate::sea_peoples::on);
    if waves {
        write!(out, "{}", crate::sea_peoples::CSV_HEAD)?;
    }
    let schisms = worlds.iter().any(crate::heresies::on);
    if schisms {
        write!(out, "{}", crate::heresies::CSV_HEAD)?;
    }
    let harbours = worlds.iter().any(crate::naval::on);
    if harbours {
        write!(out, "{}", crate::naval::CSV_HEAD)?;
    }
    let speciated = worlds.iter().any(crate::speciation::on);
    if speciated {
        write!(out, "{}", crate::speciation::CSV_HEAD)?;
    }
    let paid = worlds.iter().any(crate::money::on);
    if paid {
        write!(out, "{}", crate::money::CSV_HEAD)?;
    }
    let households = worlds.iter().any(|w| w.cfg.household_stores);
    if households {
        write!(out, "{}", crate::household::CSV_HEAD)?;
    }
    let realms = worlds.iter().any(|w| w.cfg.realms);
    if realms {
        write!(out, ",largest_realm_land,largest_realm_people,pieces_per_realm,provinces,province_revolts")?;
    }
    let satraps = worlds.iter().any(crate::satraps::on);
    if satraps {
        write!(out, "{}", crate::satraps::CSV_HEAD)?;
    }
    let owned = worlds.iter().any(crate::ores::on);
    if owned {
        write!(out, "{}", crate::ores::CSV_HEAD)?;
    }
    let ranks = worlds.iter().any(crate::demography::on);
    if ranks {
        write!(out, "{}", crate::demography::CSV_HEAD)?;
    }
    let roving = worlds.iter().any(crate::adventurers::on);
    if roving {
        write!(out, "{}", crate::adventurers::CSV_HEAD)?;
    }
    let ravaged = worlds.iter().any(crate::ravages::on);
    if ravaged {
        write!(out, "{}", crate::ravages::CSV_HEAD)?;
    }
    let banking = worlds.iter().any(crate::banking::on);
    if banking {
        write!(out, "{}", crate::banking::CSV_HEAD)?;
    }
    let standing = worlds.iter().any(crate::armies::on);
    if standing {
        write!(out, "{}", crate::armies::CSV_HEAD)?;
    }
    let courts = worlds.iter().any(crate::courts::on);
    if courts {
        write!(out, "{}", crate::courts::CSV_HEAD)?;
    }
    let procedure = worlds.iter().any(crate::procedure::on);
    if procedure {
        write!(out, "{}", crate::procedure::CSV_HEAD)?;
    }
    let wrongs = worlds.iter().any(crate::wrongs::on);
    if wrongs {
        write!(out, "{}", crate::wrongs::CSV_HEAD)?;
    }
    let generals = worlds.iter().any(crate::generals::on);
    if generals {
        write!(out, "{}", crate::generals::CSV_HEAD)?;
    }
    let secession = worlds.iter().any(|w| w.cfg.secession);
    if secession {
        write!(out, "{}", crate::secession::CSV_HEAD)?;
    }
    let breakaway = worlds.iter().any(crate::breakaway::on);
    if breakaway {
        write!(out, "{}", crate::breakaway::CSV_HEAD)?;
    }
    let settling = worlds.iter().any(|w| w.cfg.settling_in);
    if settling {
        write!(out, ",provinces_settled")?;
    }
    let honors = worlds.iter().any(crate::honors::on);
    if honors {
        write!(out, "{}", crate::honors::CSV_HEAD)?;
    }
    let agrarian = worlds.iter().any(crate::agrarian::on);
    if agrarian {
        write!(out, "{}", crate::agrarian::CSV_HEAD)?;
    }
    let socii = worlds.iter().any(crate::socii::on);
    if socii {
        write!(out, "{}", crate::socii::CSV_HEAD)?;
    }
    let submission = worlds.iter().any(crate::submission::on);
    if submission {
        write!(out, "{}", crate::submission::CSV_HEAD)?;
    }
    let rights = worlds.iter().any(crate::legitimacy::on);
    if rights {
        write!(out, "{}", crate::legitimacy::CSV_HEAD)?;
    }
    let lines = worlds.iter().any(crate::descent::on);
    if lines {
        write!(out, "{}", crate::descent::CSV_HEAD)?;
    }
    let sworn = worlds.iter().any(crate::oaths::on);
    if sworn {
        write!(out, "{}", crate::oaths::CSV_HEAD)?;
    }
    let bonds = worlds.iter().any(crate::colonies::on);
    if bonds {
        write!(out, "{}", crate::colonies::CSV_HEAD)?;
    }
    let pacts = worlds.iter().any(crate::alliances::on);
    if pacts {
        write!(out, "{}", crate::alliances::CSV_HEAD)?;
    }
    let hosts = worlds.iter().any(hosts::on);
    if hosts {
        write!(out, ",host_battles,host_size_mean,host_largest,host_lethality_mean,host_battle_deaths,host_royal_fighters_peak")?;
    }
    let spied = worlds.iter().any(crate::spies::on);
    if spied {
        write!(out, "{}", crate::spies::CSV_HEAD)?;
    }
    let bards = worlds.iter().any(crate::bards::on);
    if bards {
        write!(out, "{}", crate::bards::CSV_HEAD)?;
    }
    let risen = worlds.iter().any(crate::peasants::on);
    if risen {
        write!(out, "{}", crate::peasants::CSV_HEAD)?;
    }
    let strife = worlds.iter().any(crate::breakdown::on);
    if strife {
        write!(out, "{}", crate::breakdown::CSV_HEAD)?;
    }
    writeln!(out)?;
    for w in worlds {
        for y in &w.stats.yearly {
            write!(
                out,
                "{},{},{},{},{},{:.3},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}",
                w.cfg.election.name(),
                w.seed,
                y.year,
                y.population,
                y.tribes,
                y.food_store,
                y.policy.name(),
                y.techs,
                y.hungry,
                y.well_fed,
                y.crowding,
                y.strength_ratio,
                y.polygynous_men,
                y.unmarried_men,
                y.farmed,
                y.farmers,
                y.seed,
                y.stocks[0],
                y.stocks[1],
                y.stocks[2],
                y.moves,
                y.camps,
                y.spread,
                y.work,
                y.food,
                y.density,
                y.restraint_rich,
                y.restraint_poor,
                y.from_restrained,
                y.from_unrestrained,
                y.guard,
                y.poached,
                y.by_land[0][0],
                y.by_land[0][1],
                y.by_land[0][2],
                y.by_land[1][0],
                y.by_land[1][1],
                y.by_land[1][2]
            )?;
            for v in &y.customs[..held] {
                write!(out, ",{v:.3}")?;
            }
            for m in y.trait_means {
                write!(out, ",{m:.2}")?;
            }
            for k in 0..founders {
                let (line, blood) = y.founder_shares.get(k).copied().unwrap_or((0.0, 0.0));
                write!(out, ",{line:.3},{blood:.3}")?;
            }
            write!(out, ",{:.3},{:.3},{:.3},{:.1},{:.1},{:.3},{:.3},{},{},{:.3},{:.3}", y.herded, y.milked, y.herders, y.herds[0], y.herds[1], y.nourished, y.stature, y.sick_deaths, y.epidemic_deaths, y.lactase, y.lactase_herders)?;
            for v in y.skills {
                write!(out, ",{v:.3}")?;
            }
            write!(out, ",{:.3},{},{:.3}", y.soil, y.resting, y.roots)?;
            write!(out, ",{:.3},{:.3},{},{},{},{:.3}", y.surplus_mean, y.surplus_max, y.chiefdoms, y.smiths, y.fighters, y.gini)?;
            write!(out, ",{},{}", y.priests, y.monuments)?;
            write!(out, ",{},{:.3},{},{}", y.scribes, y.records_mean, y.titled_plots, y.untitled_plots)?;
            write!(out, ",{},{},{:.3},{:.3}", y.villages, y.towns, y.filth_mean, y.sanitation_mean)?;
            write!(out, ",{},{},{}", y.warbands, y.warband_warriors, y.warchiefs)?;
            write!(out, ",{},{},{}", y.slaves, y.indentured, y.concubines)?;
            write!(out, ",{:.3},{},{},{}", y.minority_share, y.mixed_tribes, y.assimilated, y.ethnic_splits)?;
            write!(out, ",{},{},{},{},{}", y.markets, y.roads, y.trade_trips, y.bandit_bands, y.bandits_pop)?;
            write!(out, ",{:.1},{:.3},{},{},{}", y.area_km2, y.density_km2, y.pop_island, y.pop_river, y.boat_adults)?;
            write!(out, ",{},{}", y.bridges, y.mills)?;
            if coined {
                write!(out, ",{},{},{},{},{:.3},{}", y.craft_guilds, y.scribal_orders, y.merchant_houses, y.guild_members, y.coin, y.coin_tribes)?;
            }
            if named {
                write!(out, ",{},{},{},{},{},{},{:.3}", y.frauds, y.frauds_found, y.complaints, y.boycotts, y.expelled, y.defaults, y.house_name)?;
            }
            if hoards {
                write!(out, ",{},{:.1},{:.1},{:.1},{}", y.hoards, y.hoarded, y.grain_bought, y.grain_sold, y.grain_riots)?;
            }
            if mined {
                write!(out, ",{},{:.2},{:.2},{:.2},{:.2},{:.2},{}", y.active_mines, y.copper_mined, y.tin_mined, y.iron_mined, y.silver_mined, y.salt_mined, y.mine_deaths)?;
            }
            if mounted {
                write!(out, ",{:.1},{}", y.herds[herds::HORSES], y.chariots)?;
            }
            if ranked {
                write!(out, ",{},{},{:.3},{},{}", y.noble_houses, y.nobles, y.mean_hierarchy, y.egalitarian_tribes, y.aristocratic_tribes)?;
            }
            if landed {
                write!(out, ",{}", y.noble_lands)?;
            }
            if templed {
                write!(out, ",{},{:.1},{:.1},{}", y.temple_quarrels, y.temple_seized, y.temple_seized_coin, y.temple_bans)?;
            }
            if mixed {
                write!(out, ",{},{},{}", y.polities[0], y.polities[1], y.polities[2])?;
            }
            if divided {
                write!(out, ",{},{},{}", y.civil[0], y.civil[1], y.civil[2])?;
            }
            if steeled {
                for n in y.metal_forged.iter().chain(&y.metal_held) {
                    write!(out, ",{n}")?;
                }
                write!(out, ",{:.3}", y.armed)?;
            }
            if tooled {
                for (forged, held) in y.tools_forged.iter().zip(y.tools_held) {
                    write!(out, ",{forged},{held}")?;
                }
                write!(out, ",{:.3},{:.3}", y.tooled[0], y.tooled[1])?;
            }
            if shady {
                write!(out, ",{},{},{},{:.1},{},{},{}", y.murders, y.kidnapped, y.hostages, y.staked, y.gaming_houses, y.company_workers, y.slaver_guilds)?;
                write!(out, ",{:.1},{},{},{:.1},{},{},{},{:.1},{:.1}", y.tolls, y.smuggled, y.hired_bands, y.embezzled, y.taverns, y.evenings, y.feasts, y.tavern_loans, y.owed_to_taverns)?;
            }
            if pleading {
                write!(out, ",{},{},{},{:.1},{:.1}", y.warnings, y.licensed, y.seizures, y.seized, y.given_back)?;
            }
            if feuding {
                write!(out, ",{},{},{}", y.fell_alone, y.avenging_parties, y.avengers_waited)?;
            }
            if varied {
                write!(out, ",{:.2},{:.2},{:.3},{:.1}", y.warmth, y.hardiness, y.ill_suited, y.climate_food)?;
            }
            if bodily {
                write!(out, ",{:.2},{:.2},{:.1}", y.endurance, y.thrift, y.work_food)?;
            }
            if copies {
                write!(out, ",{:.2},{:.4},{:.4}", y.conformity, y.views_within, y.views_between)?;
            }
            if learns {
                write!(out, ",{},{:.3}", y.sharing_changes, y.against_nature)?;
            }
            if strays {
                write!(out, ",{:.2},{},{:.4},{},{}", y.fidelity, y.lovers, y.not_his, y.broken_marriages, y.disowned)?;
            }
            if digs {
                write!(out, ",{},{:.3},{:.3}", y.storage_pits, y.underground, y.potted)?;
            }
            if grows {
                let [grain, tubers, pulses] = y.crop_shares;
                write!(out, ",{grain:.3},{tubers:.3},{pulses:.3},{}", y.blighted)?;
            }
            if struck {
                write!(out, ",{:.3},{},{},{:.3}", y.drought, y.disasters, y.disaster_deaths, y.remembered)?;
            }
            if apocalyptic {
                write!(out, ",{},{}", y.eruptions, y.tsunamis)?;
            }
            if aged {
                let [stone, neolithic, copper, bronze, iron] = y.by_era;
                write!(out, ",{},{stone},{neolithic},{copper},{bronze},{iron}", y.latest_era)?;
            }
            if housed {
                let [huts, timber, stone] = y.houses;
                write!(out, ",{:.3},{:.3},{huts},{timber},{stone}", y.housed, y.roof)?;
            }
            if dug {
                write!(out, ",{:.3},{:.3}", y.watered, y.terraced)?;
            }
            if heirship {
                write!(out, "{}", y.inheritance.csv())?;
            }
            if scarred {
                write!(out, "{}", y.scars.csv())?;
            }
            if families {
                write!(out, "{}", y.families.csv())?;
            }
            if corvee {
                write!(out, "{}", y.corvee.csv())?;
            }
            if farms_better {
                let f = &y.farming;
                write!(out, ",{:.3},{:.3},{:.3},{:.1}", f.dairies, f.rotated, f.heavy, f.orchards)?;
            }
            if roams {
                write!(out, ",{},{},{}", y.nomads[0], y.nomads[1], y.nomads[2])?;
            }
            if weaves {
                write!(out, ",{:.3},{}", y.cloth.0, y.cloth.1)?;
            }
            if sails {
                write!(out, ",{},{},{}", y.ships[0], y.ships[1], y.ships[2])?;
            }
            if civil {
                write!(out, ",{},{},{},{}", y.civic.laws, y.civic.clerks, y.civic.paved, y.civic.aqueducts)?;
            }
            if scrolls {
                write!(out, ",{},{},{}", y.letters.libraries, y.letters.treaties, y.letters.scriptures)?;
            }
            if armed {
                write!(out, ",{},{},{},{},{}", y.arms.bows, y.arms.plate, y.arms.mail, y.arms.cavalry, y.arms.engines)?;
            }
            if walled {
                write!(out, ",{},{}", y.sieges.walls, y.sieges.sieges)?;
            }
            if digests {
                write!(out, ",{:.2},{:.2},{:.2}", y.starch, y.starch_farmers, y.tolerance)?;
            }
            if lends {
                write!(out, ",{:.3},{:.1},{:.1},{},{}", y.interest_rate, y.neighbours_lent, y.owed_to_neighbours, y.unpaid_loans, y.refused_loans)?;
            }
            if capped {
                write!(out, ",{},{},{:.1},{:.1},{:.1}", y.price_caps, y.price_decrees, y.grain_held_back, y.grain_sly, y.grain_seized)?;
            }
            if fine {
                write!(out, ",{:.0},{:.0},{:.0},{},{:.0}", y.luxury.made, y.luxury.sold, y.luxury.coin, y.luxury.holders, y.luxury.worth)?;
            }
            if staffed {
                write!(out, ",{},{},{},{:.1}", y.domestic.house_slaves, y.domestic.servants, y.domestic.rulers_slaves, y.domestic.coin_paid)?;
            }
            if patrons {
                write!(out, "{}", y.patronage.csv())?;
            }
            if schools {
                write!(out, "{}", y.academies.csv())?;
            }
            if risked {
                write!(out, "{}", y.ventures.csv())?;
            }
            if beyond {
                write!(out, "{}", y.offmap.csv())?;
            }
            if built {
                write!(out, "{}", y.public_works.csv())?;
            }
            if copper {
                write!(out, "{}", y.copper.csv())?;
            }
            if free {
                write!(out, "{}", y.worth.csv())?;
            }
            if several {
                write!(out, "{}", y.pantheon.csv())?;
            }
            if ordered {
                write!(out, "{}", y.roles.csv())?;
                write!(out, "{}", y.roles.feasts.csv())?;
            }
            if preached {
                write!(out, "{}", y.missions.csv())?;
            }
            if offered {
                write!(out, "{}", y.sacrifice.csv())?;
            }
            if bewitched {
                write!(out, "{}", y.witchcraft.csv())?;
            }
            if hereafter {
                write!(out, "{}", y.afterlife.csv())?;
            }
            if withdrawn {
                write!(out, "{}", y.ascetics.csv())?;
            }
            if giving {
                write!(out, "{}", y.charity.csv())?;
            }
            if asked {
                write!(out, "{}", y.omens.csv())?;
            }
            if assembled {
                write!(out, "{}", y.citizens.csv())?;
            }
            if waves {
                write!(out, "{}", y.sea_peoples.csv())?;
            }
            if schisms {
                write!(out, "{}", y.heresies.csv())?;
            }
            if harbours {
                write!(out, "{}", y.naval.csv())?;
            }
            if speciated {
                write!(out, "{}", y.speciation.csv())?;
            }
            if paid {
                write!(out, "{}", y.money.csv())?;
            }
            if households {
                write!(out, "{}", y.household.csv())?;
            }
            if realms {
                let r = &y.realms;
                write!(out, ",{:.5},{:.5},{:.3},{},{}", r.land, r.people, r.pieces, r.provinces, r.revolts)?;
            }
            if satraps {
                write!(out, "{}", y.satraps.csv())?;
            }
            if owned {
                write!(out, "{}", y.ores.csv())?;
            }
            if ranks {
                write!(out, "{}", y.demography.csv())?;
            }
            if roving {
                write!(out, "{}", y.adventurers.csv())?;
            }
            if ravaged {
                y.ravages.csv(out)?;
            }
            if banking {
                y.banking.csv(out)?;
            }
            if standing {
                write!(out, "{}", y.armies.csv())?;
            }
            if courts {
                write!(out, "{}", y.courts.csv())?;
            }
            if procedure {
                write!(out, "{}", y.procedure.csv())?;
            }
            if wrongs {
                write!(out, "{}", y.wrongs.csv())?;
            }
            if generals {
                write!(out, "{}", y.generals.csv())?;
            }
            if secession {
                write!(out, "{}", y.secession.csv())?;
            }
            if breakaway {
                write!(out, "{}", y.breakaway.csv())?;
            }
            if settling {
                write!(out, ",{}", y.realms.settled)?;
            }
            if honors {
                write!(out, "{}", y.honors.csv())?;
            }
            if agrarian {
                write!(out, "{}", y.agrarian.csv())?;
            }
            if socii {
                write!(out, "{}", y.socii.csv())?;
            }
            if submission {
                write!(out, "{}", y.submission.csv())?;
            }
            if rights {
                write!(out, "{}", y.legitimacy.csv())?;
            }
            if lines {
                write!(out, "{}", y.descent.csv())?;
            }
            if sworn {
                write!(out, "{}", y.oaths.csv())?;
            }
            if bonds {
                write!(out, "{}", y.colonies.csv())?;
            }
            if pacts {
                write!(out, "{}", y.alliances.csv())?;
            }
            if hosts {
                let t = &y.hosts;
                let mean = t.fighters as f64 / (2 * u64::from(t.battles)).max(1) as f64;
                let lethal = t.lethality / t.fighters.max(1) as f64;
                write!(out, ",{},{mean:.3},{},{lethal:.3},{},{}", t.battles, t.largest, t.deaths, t.royal_fighters)?;
            }
            if spied {
                write!(out, "{}", y.spies.csv())?;
            }
            if bards {
                y.bards.csv(out)?;
            }
            if risen {
                write!(out, "{}", y.peasants.csv())?;
            }
            if strife {
                write!(out, "{}", y.breakdown.csv())?;
            }
            writeln!(out)?;
        }
    }
    Ok(())
}

/// The founding tribes: what they started as, and what is left of them.
fn print_founders(world: &World) {
    // Check overseas share before returning early so single-founder worlds still show newcomers.
    let overseas = world.overseas_share();
    let has_overseas = overseas.0 > 0.0 || overseas.1 > 0.0;
    if world.founders.len() < 2 && !has_overseas {
        return;
    }
    println!("--------FOUNDING TRIBES------");
    if world.founders.len() >= 2 {
        match world.first_contact {
            Some(y) => println!("Two founding lines first shared a border in year {y}."),
            None => println!("The founding lines never met."),
        }
    }
    println!("Living in its line of tribes, share of everyone's ancestry, and the customs it started with:");
    // Eteocypriot is longer than any other family's name.
    let wide = if world.cfg.levant { 11 } else { 10 };
    for (f, (line, blood)) in world.founders.iter().zip(world.founder_shares()) {
        let customs: Vec<String> = culture::NAMES[..customs_held(world.cfg.hierarchy)].iter().zip(f.customs).map(|(n, v)| format!("{n} {v:.2}")).collect();
        println!("{:<13} {:<wide$} line {:>3.0}%  ancestry {:>3.0}%  {}", f.name, f.family, 100.0 * line, 100.0 * blood, customs.join("  "));
    }
    if has_overseas {
        println!("{:<13} {:<wide$} line {:>3.0}%  ancestry {:>3.0}%", "From the sea", "", 100.0 * overseas.0, 100.0 * overseas.1);
    }
    let genes: Vec<Gene> = Gene::ALL.into_iter().filter(|&g| world.counts(g)).collect();
    if genes.is_empty() {
        return;
    }
    println!("What their bodies were made for at the start, and are in its line of tribes now:");
    for (root, f) in world.founders.iter().enumerate() {
        let line = || world.tribes.iter().filter(move |t| world.root_of(t.id) == Some(root)).flat_map(|t| world.tribe_population(t));
        let any = line().next().is_some();
        let told: Vec<String> = genes.iter().map(|&g| format!("{} {:.0}{}", g.name(), f.gene_means[g as usize], if any { format!(" > {:.0}", genes::mean(line(), g)) } else { String::new() })).collect();
        println!("{:<13} {}", f.name, told.join("  "));
    }
}

/// Across runs with several founding tribes: did tribes that started higher in
/// a custom or trait than their rivals leave more descendants?
fn print_winners(worlds: &[World]) {
    let runs: Vec<&World> = worlds.iter().filter(|w| w.founders.len() > 1 && !w.is_extinct()).collect();
    // Each world adds one free comparison per founding tribe beyond the first.
    let free: usize = runs.iter().map(|w| w.founders.len() - 1).sum();
    if free < 10 {
        return;
    }
    let shares: Vec<Vec<(f32, f32)>> = runs.iter().map(|w| w.founder_shares()).collect();
    let met: Vec<u32> = runs.iter().filter_map(|w| w.first_contact).collect();
    let single = |pick: fn(&(f32, f32)) -> f32| shares.iter().filter(|s| s.iter().any(|x| pick(x) > 0.99)).count() as u32;
    let n = runs.len() as u32;
    println!("\nFounding tribes ({n} surviving runs):");
    println!(
        "Lines met in {:.0}% of runs, in year {:.0} on average. One tribe line was the only one left in {:.0}% of runs; one tribe's ancestry in {:.0}%.",
        pct(met.len() as u32, n),
        met.iter().sum::<u32>() as f32 / met.len().max(1) as f32,
        pct(single(|x| x.0), n),
        pct(single(|x| x.1), n)
    );
    // Correlation, within worlds, of a founding value with the final share.
    let correlate = |value: &dyn Fn(&Founder) -> f32, pick: fn(&(f32, f32)) -> f32| {
        let (mut xy, mut xx, mut yy) = (0.0f32, 0.0f32, 0.0f32);
        for (w, s) in runs.iter().zip(&shares) {
            let k = s.len() as f32;
            let mx = w.founders.iter().map(value).sum::<f32>() / k;
            let my = s.iter().map(pick).sum::<f32>() / k;
            for (f, share) in w.founders.iter().zip(s) {
                let (dx, dy) = (value(f) - mx, pick(share) - my);
                xy += dx * dy;
                xx += dx * dx;
                yy += dy * dy;
            }
        }
        if xx > 0.0 && yy > 0.0 { xy / (xx * yy).sqrt() } else { 0.0 }
    };
    let noise = 1.0 / (free as f32).sqrt();
    println!("Correlation of a founding tribe's starting value with its final share (chance alone gives about +-{noise:.2}; * is over 3 times that):");
    println!("{:<20}{:>10}{:>10}", "", "line", "ancestry");
    let row = |name: &str, value: &dyn Fn(&Founder) -> f32| {
        let mark = |r: f32| if r.abs() > 3.0 * noise { "*" } else { " " };
        let (line, blood) = (correlate(value, |x| x.0), correlate(value, |x| x.1));
        println!("{name:<20}{line:>+9.2}{}{blood:>+9.2}{}", mark(line), mark(blood));
    };
    for (k, name) in culture::NAMES[..customs_held(worlds.iter().any(|w| w.cfg.hierarchy))].iter().enumerate() {
        row(name, &|f| f.customs[k]);
    }
    for t in Trait::ALL {
        row(t.name(), &|f| f.trait_means[t as usize]);
    }
    for g in Gene::ALL.into_iter().filter(|&g| worlds.iter().any(|w| w.counts(g))) {
        row(g.name(), &|f| f.gene_means[g as usize]);
    }
}

/// Most lines of the family tree to print.
const TREE_LINES: usize = 40;

/// The family tree of tribes: which branches live on, which were cut off.
fn print_lineage(world: &World) {
    use std::collections::HashMap;
    let lineage = &world.lineage;
    if lineage.is_empty() {
        return;
    }
    let pop: HashMap<u32, usize> = world.tribes.iter().map(|t| (t.id, t.members.len())).collect();
    let mut children: HashMap<u32, Vec<usize>> = HashMap::new();
    for (i, b) in lineage.iter().enumerate() {
        if let Some(p) = b.parent {
            children.entry(p).or_default().push(i);
        }
    }
    // Living population descended from (and including) each branch, and the
    // size of each subtree; children come after parents, so walk backwards.
    let mut living = vec![0usize; lineage.len()];
    let mut size = vec![1usize; lineage.len()];
    let index: HashMap<u32, usize> = lineage.iter().enumerate().map(|(i, b)| (b.id, i)).collect();
    for i in (0..lineage.len()).rev() {
        living[i] += pop.get(&lineage[i].id).copied().unwrap_or(0);
        if let Some(&p) = lineage[i].parent.and_then(|p| index.get(&p)) {
            living[p] += living[i];
            size[p] += size[i];
        }
    }
    let died = lineage.iter().filter(|b| matches!(b.ended, Some((_, Ending::DiedOut)))).count();
    let conquered = lineage.iter().filter(|b| matches!(b.ended, Some((_, Ending::Conquered(_))))).count();
    // A branch cut off: its whole line is gone while its parent's lives on.
    let cut: Vec<usize> = (0..lineage.len())
        .filter(|&i| living[i] == 0 && lineage[i].parent.and_then(|p| index.get(&p)).is_some_and(|&p| living[p] > 0))
        .collect();
    let cut_tribes: usize = cut.iter().map(|&i| size[i]).sum();
    println!("--------LINEAGE--------------");
    println!(
        "Tribes ever: {}; living {}, died out {}, conquered {}, wiped out {}. Branches cut off: {} (taking {} tribes with them)",
        lineage.len(),
        world.landed().count(),
        died,
        conquered,
        world.stats.tribes_wiped_out,
        cut.len(),
        cut_tribes
    );
    let mut tree = Tree { lineage, children: &children, living: &living, size: &size, pop: &pop, total: pop.values().sum::<usize>().max(1), lines: 0 };
    let mut roots: Vec<usize> = (0..lineage.len()).filter(|&i| lineage[i].parent.is_none()).collect();
    roots.sort_by_key(|&i| std::cmp::Reverse(living[i]));
    for &i in &roots {
        tree.walk(i, 0);
    }
    let lines = tree.lines;
    if lines >= TREE_LINES {
        println!("  ... ({} tribes in all)", lineage.len());
    }
}

struct Tree<'a> {
    lineage: &'a [crate::world::Branch],
    children: &'a std::collections::HashMap<u32, Vec<usize>>,
    living: &'a [usize],
    size: &'a [usize],
    pop: &'a std::collections::HashMap<u32, usize>,
    total: usize,
    lines: usize,
}

impl Tree<'_> {
    /// How a tribe ended: "conquered by X in year Y" or "died out in year Y".
    fn ending(&self, b: &crate::world::Branch) -> String {
        match b.ended {
            Some((m, how)) => {
                let name = |by: u32| self.lineage.iter().find(|x| x.id == by).map_or("?", |x| x.name.as_str());
                let how = match how {
                    Ending::DiedOut => "died out".to_string(),
                    Ending::Conquered(by) => format!("conquered by {}", name(by)),
                    Ending::Joined(by) => format!("joined {}", name(by)),
                    Ending::WipedOut(by) => format!("wiped out by {}", name(by)),
                };
                format!("{how} in year {}", m / 12)
            }
            None => "gone".to_string(),
        }
    }

    fn walk(&mut self, i: usize, depth: usize) {
        if self.lines >= TREE_LINES {
            return;
        }
        self.lines += 1;
        let b = &self.lineage[i];
        let indent = "  ".repeat(depth);
        if self.living[i] == 0 {
            let more = match self.size[i] - 1 {
                0 => String::new(),
                1 => "; its 1 daughter tribe is gone too".to_string(),
                n => format!("; its {n} daughter tribes are gone too"),
            };
            println!("{indent}x {} (year {}, peak {}): {}{more}", b.name, b.founded / 12, b.peak, self.ending(b));
            return;
        }
        let now = self.pop.get(&b.id).map_or_else(|| self.ending(b), |n| format!("pop {n}"));
        println!(
            "{indent}+ {} (year {}, {} founders, peak {}, {now}): line holds {:.0}% of the living",
            b.name,
            b.founded / 12,
            b.founders,
            b.peak,
            100.0 * self.living[i] as f32 / self.total as f32
        );
        let mut kids = self.children.get(&b.id).cloned().unwrap_or_default();
        kids.sort_by_key(|&k| std::cmp::Reverse(self.living[k]));
        for k in kids {
            self.walk(k, depth + 1);
        }
    }
}
