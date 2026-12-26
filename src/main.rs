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
use umarete::{arrivals, chronicle, god, report};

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
    #[arg(long, default_value_t = 4, value_parser = clap::value_parser!(u32).range(1..=world::MAX_FOUNDING_TRIBES as i64))]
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
    /// Let even small thefts draw the full punishment of custom.
    #[arg(long)]
    no_proportional_punishment: bool,
    /// Use the old rules for slaveholding and slaver rings.
    #[arg(long)]
    no_provisioned_bondage: bool,
    /// Keep every tongue and faith as it began: peoples long apart from others
    /// of their own never come to speak a tongue or keep a church of their own.
    #[arg(long)]
    no_speciation: bool,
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
    /// The well-off give no feasts, buy no horses to show, give no gifts to temples or
    /// scribes, pay no price or dowry at weddings and bury nothing with their dead.
    #[arg(long)]
    no_patronage: bool,
    /// Nobody stakes coin on another's voyage, raid or bandit hunt.
    #[arg(long)]
    no_risk_capital: bool,
    /// It is as warm in the north as in the south, everybody is made for it alike, and
    /// children cost as much to raise anywhere.
    #[arg(long)]
    no_climate: bool,
    /// Nobody can keep going longer than others or is more sparing with food, and
    /// heavy work takes no more food than an idle month.
    #[arg(long)]
    no_physique: bool,
    /// Everybody gets as much out of grain and takes beer as well as everybody else.
    /// Without nutrition they do anyway.
    #[arg(long)]
    no_dietary_genes: bool,
    /// People take their views from their parents and whoever they follow, never from
    /// the others they live with.
    #[arg(long)]
    no_imitation: bool,
    /// Chiefs share out food as they were born to, however badly it goes.
    #[arg(long)]
    no_lessons: bool,
    /// Everybody is faithful, marriages last, and every child is its father's.
    #[arg(long)]
    no_affairs: bool,
    /// Nobody keeps food underground, and pots are as good as knowing how to make them.
    #[arg(long)]
    no_pits: bool,
    /// Farmers grow nothing but grain.
    #[arg(long)]
    no_crop_diversity: bool,
    /// Crops never fall to blight.
    #[arg(long)]
    no_blight: bool,
    /// No long droughts, floods, sunless years, earthquakes or wildfires.
    #[arg(long)]
    no_disasters: bool,
    /// Disasters are far worse and come far more often: volcanoes erupt, tsunamis sweep the coasts,
    /// and rivers drown whole valleys. Does nothing with --no-disasters.
    #[arg(long)]
    apocalyptic: bool,
    /// Techniques of any age can be worked out in any order by whoever knows what they
    /// build on, and some of them within decades.
    #[arg(long)]
    no_tech_eras: bool,
    /// How many times as soon people work things out: 2 for a history in half the years.
    #[arg(long, default_value_t = 1.0, value_name = "TIMES", value_parser = times)]
    tech_pace: f64,
    /// Nobody builds a house: everyone lives in tents and shelters.
    #[arg(long)]
    no_homes: bool,
    /// Whoever knows irrigation has it without digging a ditch, and fields on a slope
    /// keep their soil.
    #[arg(long)]
    no_earthworks: bool,
    /// Nobody works out dairying, crop rotation or the heavy plow, or plants an orchard,
    /// and milk keeps by itself.
    #[arg(long)]
    no_better_farming: bool,
    /// Herders live like everybody else: none of them roams further, trades in animals
    /// or raids for want of grass.
    #[arg(long)]
    no_nomads: bool,
    /// Nobody has to work out weaving, and no cloth is woven to sell, or dyed.
    #[arg(long)]
    no_cloth: bool,
    /// Boats never get a sail, and nobody builds ships.
    #[arg(long)]
    no_ships: bool,
    /// Everyone goes along with those they live with to the last, and peoples don't mind
    /// being just like their neighbours.
    #[arg(long)]
    no_distinct: bool,
    /// No kilns, weights and measures, written law, alphabet, clerks, paved roads or
    /// aqueducts.
    #[arg(long)]
    no_civic: bool,
    /// Writing is for ledgers: no libraries, scripture, treaties, counts of heads,
    /// debts struck off or annals.
    #[arg(long)]
    no_letters: bool,
    /// No composite bows, armor of bronze or mail, cavalry or siege engines.
    #[arg(long)]
    no_arms: bool,
    /// No walls of stone and no sieges.
    #[arg(long)]
    no_sieges: bool,
    /// No pirates, and no peoples who take to the sea.
    #[arg(long)]
    no_piracy: bool,
    /// No harbours or lighthouses, no battles between fleets, and no blockades of a besieged harbour.
    #[arg(long)]
    no_naval_war: bool,
    /// No foreign warbands in the pay of chiefs.
    #[arg(long)]
    no_companies: bool,
    /// There is nothing beyond the sea: no foreign ships, no raiders or corsairs from afar, nobody
    /// sails away, and what tin there is lies under the island's own hills.
    #[arg(long)]
    no_offmap: bool,
    /// Foreign ships find the island on the old 60–160 year clock instead of looking for copperworkers or sailors.
    #[arg(long)]
    no_coastal_readiness: bool,
    /// Nobody has baths, arenas, forums or great temples built for their town, and there are no games or pilgrims.
    #[arg(long)]
    no_public_works: bool,
    /// Once every people has had its month, nobody knows who feeds them or goes by their own people's
    /// ways: when they fall ill, rob or sell slaves abroad, or go there for revenge.
    #[arg(long)]
    no_belonging: bool,
    /// The peoples of the island and beyond the sea are of no particular place, instead of the eastern Mediterranean, and
    /// there is no more copper in the hills than elsewhere, nor do ships come for it.
    #[arg(long)]
    no_levant: bool,
    /// Everybody has one god and no other, and no two cults ever become one.
    #[arg(long)]
    no_many_gods: bool,
    /// No priest comes over the sea to stay and preach the god of their land.
    #[arg(long)]
    no_foreign_priests: bool,
    /// No god is for anything in particular, each people starts with one, and any two may be seen as one.
    #[arg(long)]
    no_pantheons: bool,
    /// Whole followings eat from their patron's store, with no hearths, camp granaries or customs of sharing.
    #[arg(long)]
    no_household_stores: bool,
    /// Food a camp cannot carry vanishes, instead of lying where it was left for anyone to fetch.
    #[arg(long)]
    no_abandoned_granaries: bool,
    /// Foragers hire servants, form guilds and gather gangs as readily as townspeople
    #[arg(long)]
    no_settled_trades: bool,
    /// Leave every descendant of a noble house noble, and houses without land of their own
    #[arg(long)]
    no_great_houses: bool,
    /// A king has no more to rule with than a chief, and even most of a people would sooner leave than turn a ruler out
    #[arg(long)]
    no_crowns: bool,
    /// Rulers have no more people around them than anybody, nobody hunts whoever kills one, and none of them goes before they have to
    #[arg(long)]
    no_guards: bool,
    /// Farmers' wives have ten children each, and hardly anyone lives past sixty.
    #[arg(long)]
    no_lifetimes: bool,
    /// The married aren't held for debts, those who are soon work them off, and raiders bring
    /// home a few captives at most.
    #[arg(long)]
    no_unfree: bool,
    /// Everybody works land of their own: nobody pays a lord a share of the harvest.
    #[arg(long)]
    no_tenants: bool,
    /// A noble name costs nothing to keep up, and commoners govern as often as nobles.
    #[arg(long)]
    no_gentry: bool,
    /// Nobles needn't have anybody work for them, and rulers give them no dues.
    #[arg(long)]
    no_manors: bool,
    /// What the seat has and what is the ruler's own are one, and rulers put nothing by for their kin.
    #[arg(long)]
    no_privy: bool,
    /// Great houses have nothing of their own but what the crown gives them and what they put by while they rule.
    #[arg(long)]
    no_house_estates: bool,
    /// The great want no more land than keeps their house, put the bound to no more than feeds it, and nobody strikes off debts or gives away land.
    #[arg(long)]
    no_latifundia: bool,
    /// Farmers go to war at any time of year, and nobody misses them.
    #[arg(long)]
    no_levies: bool,
    /// No ruler keeps soldiers all year round: whoever fights in a war turns out for it.
    #[arg(long)]
    no_standing_armies: bool,
    /// Peoples are ruled by chiefs, however many they are: no kings, councils, merchant
    /// republics or temples, no governors, royal marriages, hostages or leagues.
    #[arg(long)]
    no_statecraft: bool,
    /// Temples, rulers and noble houses leave each other be: no gifts to quarrel over, no
    /// temple taxes or seizures, nobody put out of the temple and no priest torn between the two.
    #[arg(long)]
    no_temple_politics: bool,
    /// No preachers from one island people to another, nor rival branches over doctrine.
    #[arg(long)]
    no_universal_faiths: bool,
    /// No schools of physic, law or philosophy in towns, nor physicians, jurists and doubters taught at one.
    #[arg(long)]
    no_academies: bool,
    /// A people fills its seat as it was founded to, priests need no temple, and a rule that is
    /// ended or not given up leaves only a chief. (With only --no-statecraft, customs of
    /// succession still change.)
    #[arg(long)]
    no_polities: bool,
    /// Nobody goes to war with their own people over a seat: rivals fight it out in a day, those
    /// who lost one never come back for it, and whoever wins lets them live.
    #[arg(long)]
    no_civil_war: bool,
    /// Ambition is inherited from parents like every other trait instead of drawn at random.
    #[arg(long)]
    no_random_ambition: bool,

    /// Nobody earns a nickname by their deeds
    #[arg(long)]
    no_epithets: bool,
    /// Unmarried men never strike out as adventurers or sail for fortune.
    #[arg(long)]
    no_adventurers: bool,
    /// Writing, masonry, written law, the alphabet and clerks can be worked out before a people has the metal of their age.
    #[arg(long)]
    no_late_letters: bool,
    /// Anybody with 14 months of food put by is rich enough for a great house, however well off their neighbours are.
    #[arg(long)]
    no_rich_by_neighbours: bool,
    /// Foragers hold war captives as slaves as readily as farmers and herders.
    #[arg(long)]
    no_stores_for_slaves: bool,
    /// Herding peoples weigh land only by its wild food and fields, as others do, so pasture never draws them anywhere.
    #[arg(long)]
    no_pasture_appeal: bool,
    /// Herders stand and fight for their animals when raiders come, and lose them with the rest of the camp.
    #[arg(long)]
    no_herds_flee: bool,
    /// Herds graze only around their camp the year round, and die off when its grass fails in the lean months.
    #[arg(long)]
    no_transhumance: bool,
    /// Let a new specialist go on counting a month's free work at the mine as well as their service
    #[arg(long)]
    no_leave_the_mine: bool,
    /// Roll conception on a whole-number die that falls one point short and never gives a chance under one in a hundred
    #[arg(long)]
    no_even_odds: bool,
    /// Let a herbalist, a roof or servants carry someone on past the last age
    #[arg(long)]
    no_age_cap: bool,
    /// Let those killed earlier in the month go on eating, ageing and being counted until their tribe buries them
    #[arg(long)]
    no_dead_at_rest: bool,
    /// Let a people give up the parcel some of them are camped on when it shifts its land
    #[arg(long)]
    no_keep_camp: bool,
    /// Send tribute to an overlord's chief who fell earlier in the month
    #[arg(long)]
    no_living_lord: bool,
    /// Let captains go raiding while their people besiege a town or are besieged
    #[arg(long)]
    no_siege_truce: bool,
    /// Let a spouse held in bondage go off with their household to another people, which frees them
    #[arg(long)]
    no_bonds_hold: bool,
    /// Use the old blockade rules and siege annals
    #[arg(long)]
    no_one_reach: bool,
    /// Wars do not waste fields, draw campaign rations or bring sickness home.
    #[arg(long)]
    no_war_ravages: bool,
    /// No alloyed coin, deposit banks or bills of exchange.
    #[arg(long)]
    no_banking: bool,
    /// Nobody pays anyone to tell them what is said: no spies abroad or informants at home.
    #[arg(long)]
    no_spies: bool,
    /// No poets: no songs of battles, feuds and rulers, no court poets and no satire.
    #[arg(long)]
    no_bards: bool,
    /// Keep the old muster, retainer and battle casualty rules.
    #[arg(long)]
    no_war_scale: bool,
    /// No seats of power, provinces or reckoning of what it costs to leave.
    #[arg(long)]
    no_realms: bool,
    /// Governors keep only what the custom allows and no following of their own, and no grain is
    /// sent from the provinces to feed a seat.
    #[arg(long)]
    no_satraps: bool,
    /// Use the old rules for when a crowded village splits off.
    #[arg(long)]
    no_village_frontier: bool,
    /// Nobody cheats a buyer, and nobody keeps count of who is honest: no names, boycotts
    /// or written complaints.
    #[arg(long)]
    no_reputation: bool,
    /// What the dead owed is lost, and so is the coin of those without a spouse, a child or a chief.
    #[arg(long)]
    no_estates: bool,
    /// A ruler who would shut a tavern or a house for games just does, and takes a flat share of all
    /// its keeper has: no warnings, licences, gifts, patrons, hearings, riots or appeals.
    #[arg(long)]
    no_recourse: bool,
    /// People would as soon have food as coin: chiefs take tribute and tolls in food, the hungry
    /// can't buy bread, and guilds sit on their chests.
    #[arg(long)]
    no_coin_first: bool,
    /// A coin is worth the same everywhere, however few of them there are.
    #[arg(long)]
    no_dear_coin: bool,
    /// Things go for what it takes to make them, and all of them get dearer or cheaper together.
    #[arg(long)]
    no_real_prices: bool,
    /// Prices have a floor and a ceiling, and a month of food is worth the same to whoever is paid in it, however
    /// much of it they have.
    #[arg(long)]
    no_free_prices: bool,
    /// Nobody takes salt, silver, cloth or sheep only to pass them on, and as soon as someone knows coinage all their people take
    /// coins.
    #[arg(long)]
    no_emergent_money: bool,
    /// All the metal and salt of a people lies on one pile that belongs to nobody, and people are sent to dig for it.
    #[arg(long)]
    no_own_metal: bool,
    /// Innkeepers want the same of everyone they lend to, merchant houses want nothing for waiting,
    /// and nobody lends coin to a neighbour.
    #[arg(long)]
    no_interest_rates: bool,
    /// Nobody buys grain when it is cheap to sell it when it is dear: no hoards or granary riots.
    #[arg(long)]
    no_speculation: bool,
    /// Chiefs never fix the price of grain at their markets.
    #[arg(long)]
    no_price_fixing: bool,
    /// Nobody makes jewelry or gathers amber, furs, incense, spices or fine wine, and the rich have nothing to
    /// show for their coin.
    #[arg(long)]
    no_luxuries: bool,
    /// Nobody keeps house slaves or hires servants, and the great hold no more
    /// slaves than anyone else.
    #[arg(long)]
    no_domestic_staff: bool,
    /// Epidemics keep the land as empty as they used to: a fifth of what it held in the
    /// Neolithic and after.
    #[arg(long)]
    no_density: bool,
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
}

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

/// The world to load, if one is asked for.
fn saved_world(given: &[String]) -> Result<Option<god::Saved>, String> {
    let at = given.iter().position(|a| a == "--load-world" || a.starts_with("--load-world="));
    let Some(path) = at.and_then(|i| given[i].strip_prefix("--load-world=").map(String::from).or_else(|| given.get(i + 1).cloned())) else { return Ok(None) };
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
    god::Saved::read(&text).map(Some).map_err(|e| format!("{path}: {e}"))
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
    Config {
        capacity: cli.capacity,
        grid: cli.grid.unwrap_or(if cli.no_terrain { 12 } else { 18 }),
        founding_tribes: cli.tribes,
        starting_population: cli.population.unwrap_or(arrivals::PEOPLE[cli.start_age as usize]),
        years: cli.years,
        election,
        forced_policy: cli.policy,
        challenges: !cli.no_challenges,
        crime: !cli.no_crime,
        proportional_punishment: !cli.no_proportional_punishment,
        provisioned_bondage: !cli.no_provisioned_bondage,
        speciation: !cli.no_speciation,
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
        patronage: !cli.no_patronage,
        risk_capital: !cli.no_risk_capital,
        climate: !cli.no_climate,
        physique: !cli.no_physique,
        dietary_genes: !cli.no_dietary_genes && !cli.no_nutrition,
        imitation: !cli.no_imitation,
        lessons: !cli.no_lessons,
        affairs: !cli.no_affairs,
        pits: !cli.no_pits,
        crop_diversity: !cli.no_crop_diversity,
        blight: !cli.no_blight,
        disasters: !cli.no_disasters,
        apocalyptic: cli.apocalyptic && !cli.no_disasters,
        tech_eras: !cli.no_tech_eras,
        tech_pace: cli.tech_pace,
        homes: !cli.no_homes,
        earthworks: !cli.no_earthworks,
        better_farming: !cli.no_better_farming,
        nomads: !cli.no_nomads,
        cloth: !cli.no_cloth,
        ships: !cli.no_ships,
        distinct: !cli.no_distinct,
        civic: !cli.no_civic,
        letters: !cli.no_letters,
        arms: !cli.no_arms,
        sieges: !cli.no_sieges,
        piracy: !cli.no_piracy,
        naval_war: !cli.no_naval_war,
        companies: !cli.no_companies,
        offmap: !cli.no_offmap,
        coastal_readiness: !cli.no_coastal_readiness,
        public_works: !cli.no_public_works,
        belonging: !cli.no_belonging,
        levant: !cli.no_levant,
        statecraft: !cli.no_statecraft,
        polities: !cli.no_polities,
        civil_war: !cli.no_civil_war,
        random_ambition: !cli.no_random_ambition,
        adventurers: !cli.no_adventurers,
        late_letters: !cli.no_late_letters,
        rich_by_neighbours: !cli.no_rich_by_neighbours,
        stores_for_slaves: !cli.no_stores_for_slaves,
        pasture_appeal: !cli.no_pasture_appeal,
        herds_flee: !cli.no_herds_flee,
        transhumance: !cli.no_transhumance,
        leave_the_mine: !cli.no_leave_the_mine,
        even_odds: !cli.no_even_odds,
        age_cap: !cli.no_age_cap,
        dead_at_rest: !cli.no_dead_at_rest,
        keep_camp: !cli.no_keep_camp,
        living_lord: !cli.no_living_lord,
        siege_truce: !cli.no_siege_truce,
        bonds_hold: !cli.no_bonds_hold,
        one_reach: !cli.no_one_reach,
        epithets: !cli.no_epithets,
        war_ravages: !cli.no_war_ravages,
        banking: !cli.no_banking,
        spies: !cli.no_spies,
        bards: !cli.no_bards,
        war_scale: !cli.no_war_scale,
        temple_politics: !cli.no_temple_politics,
        universal_faiths: !cli.no_universal_faiths,
        academies: !cli.no_academies,
        realms: !cli.no_realms,
        satraps: !cli.no_satraps,
        village_frontier: !cli.no_village_frontier,
        reputation: !cli.no_reputation,
        estates: !cli.no_estates,
        recourse: !cli.no_recourse,
        coin_first: !cli.no_coin_first,
        dear_coin: !cli.no_dear_coin,
        real_prices: !cli.no_real_prices,
        free_prices: !cli.no_free_prices,
        emergent_money: !cli.no_emergent_money,
        own_metal: !cli.no_own_metal,
        many_gods: !cli.no_many_gods && !cli.no_belief,
        foreign_priests: !cli.no_foreign_priests,
        pantheons: !cli.no_pantheons,
        household_stores: !cli.no_household_stores,
        abandoned_granaries: !cli.no_abandoned_granaries,
        settled_trades: !cli.no_settled_trades,
        great_houses: !cli.no_great_houses,
        crowns: !cli.no_crowns,
        guards: !cli.no_guards,
        lifetimes: !cli.no_lifetimes,
        unfree: !cli.no_unfree,
        tenants: !cli.no_tenants,
        gentry: !cli.no_gentry,
        manors: !cli.no_manors,
        privy: !cli.no_privy,
        house_estates: !cli.no_house_estates,
        latifundia: !cli.no_latifundia,
        levies: !cli.no_levies,
        standing_armies: !cli.no_standing_armies,
        interest_rates: !cli.no_interest_rates,
        speculation: !cli.no_speculation,
        price_fixing: !cli.no_price_fixing,
        luxuries: !cli.no_luxuries,
        domestic_staff: !cli.no_domestic_staff,
        density: !cli.no_density,
        feud_parties: !cli.no_feud_parties && !cli.no_crime,
        across_km: cli.across,
        turf: !cli.no_turf && !cli.no_bosses && !cli.no_crews && !cli.no_crime,
    }
}

fn main() -> std::io::Result<()> {
    let given: Vec<String> = std::env::args().collect();
    let saved = saved_world(&given).unwrap_or_else(|e| give_up(e));
    let argv = saved.as_ref().map_or_else(|| given.clone(), |s| merged(&given, s));
    let cli = Cli::parse_from(&argv);
    let mut commands = saved.map_or_else(Vec::new, |s| s.commands);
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
        let on = |args: &[&str]| {
            let c = config(&Cli::parse_from([&["umarete"], args].concat()), ElectionMethod::Tournament);
            [c.climate, c.physique, c.dietary_genes, c.imitation, c.lessons, c.affairs, c.pits, c.crop_diversity, c.blight, c.disasters, c.tech_eras, c.homes, c.earthworks, c.better_farming, c.nomads, c.cloth, c.ships, c.distinct, c.civic, c.letters, c.arms, c.sieges, c.piracy, c.companies, c.statecraft, c.reputation, c.density, c.estates, c.coin_first, c.dear_coin, c.real_prices, c.interest_rates, c.speculation, c.price_fixing, c.luxuries, c.domestic_staff, c.patronage, c.risk_capital, c.offmap, c.coastal_readiness, c.public_works, c.belonging, c.levant, c.free_prices, c.many_gods, c.emergent_money, c.own_metal, c.foreign_priests, c.pantheons, c.settled_trades, c.realms, c.village_frontier, c.great_houses, c.crowns, c.lifetimes, c.unfree, c.tenants, c.gentry, c.levies, c.manors, c.household_stores, c.privy, c.guards, c.recourse, c.temple_politics, c.polities, c.civil_war, c.random_ambition, c.abandoned_granaries, c.epithets, c.adventurers, c.war_ravages, c.war_scale, c.universal_faiths, c.banking, c.proportional_punishment, c.provisioned_bondage, c.late_letters, c.rich_by_neighbours, c.stores_for_slaves, c.pasture_appeal, c.herds_flee, c.transhumance, c.leave_the_mine, c.house_estates, c.spies, c.bards, c.naval_war, c.satraps, c.speciation, c.academies, c.dead_at_rest, c.age_cap, c.even_odds, c.bonds_hold, c.siege_truce, c.living_lord, c.keep_camp, c.one_reach, c.latifundia, c.standing_armies]
        };
        assert_eq!(on(&[]), [true; 101]);
        for (k, flag) in ["--no-climate", "--no-physique", "--no-dietary-genes", "--no-imitation", "--no-lessons", "--no-affairs", "--no-pits", "--no-crop-diversity", "--no-blight", "--no-disasters", "--no-tech-eras", "--no-homes", "--no-earthworks", "--no-better-farming", "--no-nomads", "--no-cloth", "--no-ships", "--no-distinct", "--no-civic", "--no-letters", "--no-arms", "--no-sieges", "--no-piracy", "--no-companies", "--no-statecraft", "--no-reputation", "--no-density", "--no-estates", "--no-coin-first", "--no-dear-coin", "--no-real-prices", "--no-interest-rates", "--no-speculation", "--no-price-fixing", "--no-luxuries", "--no-domestic-staff", "--no-patronage", "--no-risk-capital", "--no-offmap", "--no-coastal-readiness", "--no-public-works", "--no-belonging", "--no-levant", "--no-free-prices", "--no-many-gods", "--no-emergent-money", "--no-own-metal", "--no-foreign-priests", "--no-pantheons", "--no-settled-trades", "--no-realms", "--no-village-frontier", "--no-great-houses", "--no-crowns", "--no-lifetimes", "--no-unfree", "--no-tenants", "--no-gentry", "--no-levies", "--no-manors", "--no-household-stores", "--no-privy", "--no-guards", "--no-recourse", "--no-temple-politics", "--no-polities", "--no-civil-war", "--no-random-ambition", "--no-abandoned-granaries", "--no-epithets", "--no-adventurers", "--no-war-ravages", "--no-war-scale", "--no-universal-faiths", "--no-banking", "--no-proportional-punishment", "--no-provisioned-bondage", "--no-late-letters", "--no-rich-by-neighbours", "--no-stores-for-slaves", "--no-pasture-appeal", "--no-herds-flee", "--no-transhumance", "--no-leave-the-mine", "--no-house-estates", "--no-spies", "--no-bards", "--no-naval-war", "--no-satraps", "--no-speciation", "--no-academies", "--no-dead-at-rest", "--no-age-cap", "--no-even-odds", "--no-bonds-hold", "--no-siege-truce", "--no-living-lord", "--no-keep-camp", "--no-one-reach", "--no-latifundia", "--no-standing-armies"].into_iter().enumerate() {
            assert_eq!(on(&[flag]), std::array::from_fn(|i| i != k), "{flag}");
        }
        assert_eq!(on(&["--no-nutrition"]), std::array::from_fn(|i| i != 2));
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
        let again = god::Saved::read(&saved.write()).unwrap();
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
