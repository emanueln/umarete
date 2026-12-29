//! The world: a grid of land parcels held by tribes, stepped month by month.

use crate::levant;
use crate::worth;
use crate::market;
use crate::money;
use crate::density;
use crate::reputation;
use crate::speculation;
use crate::statecraft;
use crate::{heresies, temple_politics};
use crate::companies;
use crate::copper;
use crate::piracy;
use crate::kept;
use crate::watched::Watched;
use crate::sieges;
use crate::arms;
use crate::letters;
use crate::civic;
use crate::distinct;
use crate::ships;
use crate::cloth;
use crate::coin;
use crate::pricefix;
use crate::publicworks;
use crate::luxury;
use crate::offmap;
use crate::ores;
use crate::patronage;
use crate::ventures;
use crate::nomads;
use crate::better_farming;
use crate::earthworks;
use crate::homes;
use crate::genes::{self, Gene, Genome, Trait};
use crate::names::{self, Language};
use crate::politics::{ElectionMethod, Policy};
use crate::sim::{DeathCause, Sex, Sim, SimId, ages};
use crate::violence;
use crate::land::{self, Land, NO_OWNER, Outfit};
use crate::tech::{self, Tech};
use crate::guard;
use crate::{affairs, ancestors, avengers, bandits, belief, bondage, brewing, camp, climate, court, crime, crops, culture, diet, digestion, disasters, disease, dunning, eras, exchange, farm, food, guilds, herds, imitation, interest, intertribal, kidnap, lessons, life, mercenaries, mining, missions, murder, nobility, pantheon, physique, pits, politics, recourse, servants, slavers, specialists, steel, tabs, taverns, tolls, tongue, tools, trade, urban, vice, warbands, wild, writing};
use std::collections::HashMap;
use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

/// How many founding tribes a world can have, which a real place may (see `starts`).
pub const MAX_FOUNDING_TRIBES: usize = 8;
/// Elsewhere there is one per corner of the land at most.
pub const CORNERS: usize = 4;
const WILD_STREAM: u64 = 0x5eed_1a4d;
const DISEASE_STREAM: u64 = 0x5eed_111e;
const LACTASE_STREAM: u64 = 0x5eed_3111;
const DIET_STREAM: u64 = 0x5eed_d1e7;
const RESTRAINT_STREAM: u64 = 0x5eed_2e57;
const ANCESTOR_STREAM: u64 = 0x5eed_dead;
const HERD_STREAM: u64 = 0x5eed_4e2d;
const SPECIALIST_STREAM: u64 = 0x5eed_5bec;
const BELIEF_STREAM: u64 = 0x5eed_be11;
const WRITING_STREAM: u64 = 0x5eed_c1a9;
const URBAN_STREAM: u64 = 0x5eed_c17e;
const ADVANCED_STREAM: u64 = 0x5eed_ad7c;
const WARBAND_STREAM: u64 = 0x5eed_ba2d;
const BONDAGE_STREAM: u64 = 0x5eed_b0bd;
const CASTE_STREAM: u64 = 0x5eed_ca57;
const TONGUE_STREAM: u64 = 0x5eed_70e5;
const TRADE_STREAM: u64 = 0x5eed_72ad;
const TERRAIN_STREAM: u64 = 0x5eed_7e44;
const GUILD_STREAM: u64 = 0x5eed_901d;
const MINING_STREAM: u64 = 0x5eed_c0b7;
const HORSES_STREAM: u64 = 0x5eed_4025;
const NOBILITY_STREAM: u64 = 0x5eed_0b1e;
const TOOLS_STREAM: u64 = 0x5eed_7001;
const VICE_STREAM: u64 = 0x5eed_71ce;
const CLIMATE_STREAM: u64 = 0x5eed_c01d;
const REPUTATION_STREAM: u64 = 0x5eed_9e90;
const SPECULATION_STREAM: u64 = 0x5eed_59ec;
const FEUD_STREAM: u64 = 0x5eed_fe0d;
const INTEREST_STREAM: u64 = 0x5eed_0542;
const REALMS_STREAM: u64 = 0x5eed_cea7;
const STATECRAFT_STREAM: u64 = 0x5eed_57a7;
const TEMPLE_STREAM: u64 = 0x5eed_7e3b;
const COMPANIES_STREAM: u64 = 0x5eed_c09a;
const PIRACY_STREAM: u64 = 0x5eed_9a1e;
const SIEGES_STREAM: u64 = 0x5eed_51e6;
const ARMS_STREAM: u64 = 0x5eed_a295;
const LETTERS_STREAM: u64 = 0x5eed_5c01;
const CIVIC_STREAM: u64 = 0x5eed_c171;
const DISTINCT_STREAM: u64 = 0x5eed_d1ff;
const SHIPS_STREAM: u64 = 0x5eed_5417;
const CLOTH_STREAM: u64 = 0x5eed_c107;
const BETTER_FARMING_STREAM: u64 = 0x5eed_da1e;
const HOMES_STREAM: u64 = 0x5eed_0f7e;
const DISASTERS_STREAM: u64 = 0x5eed_d154;
const CROPS_STREAM: u64 = 0x5eed_c409;
const PITS_STREAM: u64 = 0x5eed_9175;
const AFFAIRS_STREAM: u64 = 0x5eed_1a5e;
const IMITATION_STREAM: u64 = 0x5eed_c0b1;
const PHYSIQUE_STREAM: u64 = 0x5eed_b0d7;
const DIGESTION_STREAM: u64 = 0x5eed_9a57;
const PATRONAGE_STREAM: u64 = 0x5eed_9a7e;
const PRICEFIX_STREAM: u64 = 0x5eed_c495;
const LUXURY_STREAM: u64 = 0x5eed_6e35;
const SERVANTS_STREAM: u64 = 0x5eed_5e7f;
const VENTURES_STREAM: u64 = 0x5eed_4e47;
const OFFMAP_STREAM: u64 = 0x5eed_0ff5;
const PUBLIC_WORKS_STREAM: u64 = 0x5eed_ba75;
const LEVANT_STREAM: u64 = 0x5eed_c7b5;
const PANTHEON_STREAM: u64 = 0x5eed_60d5;
const MISSIONS_STREAM: u64 = 0x5eed_a905;
const HERESIES_STREAM: u64 = 0x5eed_4e45;
const ACADEMIES_STREAM: u64 = 0x5eed_acad;
const HOUSEHOLD_STREAM: u64 = 0x5eed_4ea7;
const ROLES_STREAM: u64 = 0x5eed_6a11;
const LIFETIMES_STREAM: u64 = 0x6c69_6665_7469_6d65;
const MANORS_STREAM: u64 = 0x6d61_6e6f_7273;
const GUARDS_STREAM: u64 = 0x6775_6172_6473;
const RECOURSE_STREAM: u64 = 0x5eed_a99e;
const POLITIES_STREAM: u64 = 0x5eed_9011;
const CIVIL_STREAM: u64 = 0x5eed_c1f1;
const AMBITION_STREAM: u64 = 0x5eed_a3b1;
const SALVAGE_STREAM: u64 = 0x5eed_5a1f;
pub(crate) const EPITHETS_STREAM: u64 = 0x5eed_e917;
const ADVENTURERS_STREAM: u64 = 0x5eed_ad7e;
const BANKING_STREAM: u64 = 0x5eed_ba4c;
const SPIES_STREAM: u64 = 0x5eed_5b1e;
pub(crate) const BARDS_STREAM: u64 = 0x5eed_ba7d;
const HOSTS_STREAM: u64 = 0x5eed_4057;
const RAVAGES_STREAM: u64 = 0x5eed_f471;
const ARMIES_STREAM: u64 = 0x5eed_a4ae;
const LEGITIMACY_STREAM: u64 = 0x5eed_1e91;
const ALLIANCES_STREAM: u64 = 0x5eed_a11e;
const PEASANTS_STREAM: u64 = 0x5eed_9ea5;
const BREAKDOWN_STREAM: u64 = 0x5eed_b7ea;
const HERDERS_STREAM: u64 = 0x5eed_4e7d;
const FAMILIES_STREAM: u64 = 0x5eed_fa31;
const CORVEE_STREAM: u64 = 0x5eed_c0e7;
const SPECIATION_STREAM: u64 = 0x5eed_d1a1;
const SATRAPS_STREAM: u64 = 0x5eed_5a7a;
const NAVAL_STREAM: u64 = 0x5eed_4a7a;
const GOD_STREAM: u64 = 0x5eed_a0c7;
const LATIFUNDIA_STREAM: u64 = 0x5eed_1a71;
const HEIRSHIP_STREAM: u64 = 0x5eed_4e14;
const DESCENT_STREAM: u64 = 0x5eed_de5c;
const COURTS_STREAM: u64 = 0x5eed_c047;
const SACRIFICE_STREAM: u64 = 0x5eed_5ac4;
const PROCEDURE_STREAM: u64 = 0x5eed_9c0d;
const WRONGS_STREAM: u64 = 0x5eed_3a0e;
const SECESSION_STREAM: u64 = 0x5eed_5ece;
const BREAKAWAY_STREAM: u64 = 0x5eed_b4ea;
const HONORS_STREAM: u64 = 0x5eed_4090;
const AGRARIAN_STREAM: u64 = 0x5eed_a94a;
const SOCII_STREAM: u64 = 0x5eed_50c1;
const SUBMISSION_STREAM: u64 = 0x5eed_5b0d;
const GENERALS_STREAM: u64 = 0x5eed_9e4a;
const WITCHCRAFT_STREAM: u64 = 0x5eed_3a1c;
const AFTERLIFE_STREAM: u64 = 0x5eed_af7e;
const ASCETICS_STREAM: u64 = 0x5eed_a5c7;
const CHARITY_STREAM: u64 = 0x5eed_c4a7;
const OMENS_STREAM: u64 = 0x5eed_0e15;
const OATHS_STREAM: u64 = 0x5eed_0a75;
const CITIZENS_STREAM: u64 = 0x5eed_0c17;
const COLONIES_STREAM: u64 = 0x5eed_c010;
const SEA_PEOPLES_STREAM: u64 = 0x5eed_5ea9;

/// The switches of newer systems, one to a line in order of name: each is on in the usual world and off in
/// `Config::bare()` and `Config::plain()`, with a `--no-...` flag on the command line whose help is the text
/// after the names. A new system's switch goes here, and nowhere else, so that switches added side by side
/// don't collide. Switches with other defaults, or flags that turn off more than one thing, are written out
/// in `Config` and in `main.rs`.
#[macro_export]
macro_rules! switches {
    ($callback:ident ! { $($args:tt)* }) => {
        $callback! { $($args)* ;
            /// Food a camp cannot carry stays on the ground, to be hauled home,
            /// taken over, scavenged or left to rot (needs `household_stores`).
            abandoned_granaries no_abandoned_granaries "Food a camp cannot carry vanishes, instead of lying where it was left for anyone to fetch.";
            /// Schools of physic, law and philosophy in towns with a library and patrons (see `academies`). Needs `letters`.
            academies no_academies "No schools of physic, law or philosophy in towns, nor physicians, jurists and doubters taught at one.";
            /// Whether unmarried, ambitious men strike out as adventurers (see `adventurers`).
            adventurers no_adventurers "Unmarried men never strike out as adventurers or sail for fortune.";
            /// Whether people differ in how faithful they are, marriages break, and a child's
            /// father may be another man than its mother's husband (see `affairs`).
            affairs no_affairs "Everybody is faithful, marriages last, and every child is its father's.";
            /// Whether each faith holds a view of what becomes of the dead, which makes fighters braver, holds back
            /// thieves, fills graves and has rulers build great tombs (see `afterlife`). Needs belief.
            afterlife no_afterlife "No faith holds a view of what becomes of the dead: nobody fights harder for a hall of the brave or fears judgement, graves get what custom gives them, and no ruler builds a great tomb.";
            /// Whether nobody lives past `ages::MAX`, even with a herbalist, a roof or servants to ease old age (see `life::aging_stage`).
            age_cap no_age_cap "Let a herbalist, a roof or servants carry someone on past the last age";
            /// Whether rulers strike lasting bargains with the temple, the great houses and the guilds, and
            /// those groups stand together against a ruler or the nobles (see `alliances`). Needs statecraft.
            alliances no_alliances "Nobody strikes a lasting bargain with the ruler or stands together against them: no altar and throne, no houses sworn for exemptions, no charters, and every group goes its own way.";
            /// Whether people come to composite bows, armor of metal, cavalry and siege engines (see
            /// `arms`). Needs the advanced techniques and war gear.
            arms no_arms "No composite bows, armor of bronze or mail, cavalry or siege engines.";
            /// Whether a people of `PEOPLE` grown-ups or more can keep the fewest soldiers an army needs, though one
            /// soldier to every `ADULTS_EACH` would leave them short (see `armies::affords`).
            army_floor no_army_floor "A people needs 48 grown-ups for an army, not the 40 its rule names, since it keeps one soldier to eight";
            /// Whether the devout may leave family and work for a life of prayer, and gather into orders that hold land
            /// (see `ascetics`). Needs belief.
            ascetics no_ascetics "Nobody leaves family and work for a life of prayer, and there are no religious orders.";
            /// Light coin, moneychangers and bills of exchange.
            banking no_banking "No alloyed coin, deposit banks or bills of exchange.";
            /// Poets who make songs of what their people lived through, are kept at court and mock
            /// cruel chiefs (see `bards`).
            bards no_bards "No poets: no songs of battles, feuds and rulers, no court poets and no satire.";
            /// Once every tribe has had its month, people still know who feeds them, and go by the ways of
            /// their own people: when they fall ill, rob or sell slaves abroad, or go after someone there for
            /// revenge (see `World::own_people`).
            belonging no_belonging "Once every people has had its month, nobody knows who feeds them or goes by their own people's ways: when they fall ill, rob or sell slaves abroad, or go there for revenge.";
            /// Whether people work out how to make cheese, change crops, plant orchards and forge
            /// heavy plows (see `better_farming`). Without, milk keeps by itself.
            better_farming no_better_farming "Nobody works out dairying, crop rotation or the heavy plow, or plants an orchard, and milk keeps by itself.";
            /// Whether blight strikes crops, the more of one kind stand together (see `crops`).
            blight no_blight "Crops never fall to blight.";
            /// Whether a spouse held in bondage stays with their holder when the rest of the household moves to another people, as an owned child does (see `intertribal::household`).
            bonds_hold no_bonds_hold "Let a spouse held in bondage go off with their household to another people, which frees them";
            /// Whether those who would leave a large people have to fight for it (see `breakaway`). Needs `civil_war`.
            breakaway_wars no_breakaway_wars "Whoever is too weak to take the seat of a large people walks out of it with everyone who would rather have them, and nobody stops them";
            /// Whether a people whose seat falls empty between close rivals in hard times goes years without
            /// anybody whose word carries, while strongmen fight over it (see `breakdown`).
            breakdown no_breakdown "An empty seat is always filled at once: no years of strife between strongmen.";
            /// Whether a hungry household spares half the herd it wants to breed from, and even when
            /// starving keeps the few a herd starts with (see `herds::BREEDERS`).
            breeding_stock no_breeding_stock "Hungry households eat their herds down to the last animal.";
            /// Whether faiths may come to teach that the faithful owe the hungry a share of what they have (see `charity`).
            /// Needs belief.
            charity no_charity "No faith makes giving to the poor a duty: nobody gives to the hungry for it, patrons lend as they would, and temples give out no more.";
            /// Whether those of a town with fields or coin count as citizens, meet in assembly once a year,
            /// choose two magistrates, say whether they would go to war and go by their own means (see
            /// `citizens`). Needs settlements.
            citizens no_citizens "Nobody is a citizen: no assemblies, no magistrates, and wars and hosts go as the ruler wills.";
            /// Whether people come to kilns, weights, written law, the alphabet, clerks, paved
            /// roads and aqueducts (see `civic`). Needs the advanced techniques.
            civic no_civic "No kilns, weights and measures, written law, alphabet, clerks, paved roads or aqueducts.";
            /// Whether a people goes to war with itself over who rules it, those put out of a seat come back
            /// for it, and whoever wins one may have the last ruler put to death (see `civil`).
            civil_war no_civil_war "Nobody goes to war with their own people over a seat: rivals fight it out in a day, those who lost one never come back for it, and whoever wins lets them live.";
            /// Whether it is colder in the north and up in the mountains, and warmer in the
            /// south, and people are made for one or the other (see `climate`).
            climate no_climate "It is as warm in the north as in the south, everybody is made for it alike, and children cost as much to raise anywhere.";
            /// Whether weaving is a craft of its own, flax is grown, and cloth is woven, dyed and
            /// traded (see `cloth`). Without, whoever knows sheep makes woollens.
            cloth no_cloth "Nobody has to work out weaving, and no cloth is woven to sell, or dyed.";
            /// Ships from afar look for copperworkers or sailors on the open coast.
            coastal_readiness no_coastal_readiness "Foreign ships find the island on the old 60–160 year clock instead of looking for copperworkers or sailors.";
            /// Whether people would rather have coin than food, chiefs among them, buy bread with it and
            /// share out what their guilds don't need (see `coin`).
            coin_first no_coin_first "People would as soon have food as coin: chiefs take tribute and tolls in food, the hungry can't buy bread, and guilds sit on their chests.";
            /// Whether a people that went over the sea from another keeps a bond with it: friendlier
            /// relations, help in war, and a bond that cools with time, distance and change (see `colonies`).
            colonies no_colonies "A people that went over the sea owes the one it left nothing more than any other.";
            /// Whether chiefs take foreign warbands into their pay for years (see `companies`). Needs
            /// mercenaries and warbands.
            companies no_companies "No foreign warbands in the pay of chiefs.";
            /// A ruler of a settled people may call farmers up between harvest and sowing to build a wall,
            /// a public work or ditches, fed out of the ruler's store (see `corvee`).
            corvee no_corvee "No ruler calls farmers up to work: walls, temples and ditches are built only by those who want them.";
            /// Whether elders, the temple and the ruler's judges compete to hear thefts and violence, and whoever
            /// loses may appeal to a higher bench (see `courts`).
            courts no_courts "Whoever is the nearest boss above both sides judges every theft and beating: no elders, priests or royal judges hear cases, and nobody appeals.";
            /// Whether farmers grow tubers and pulses besides grain (see `crops`). Without, every
            /// field is sown with grain.
            crop_diversity no_crop_diversity "Farmers grow nothing but grain.";
            /// Whether herds on overgrazed ground shrink only to what the grass feeds, crowded camps start
            /// no new herds, and herding households find open ground further afield (see `herds::produce`, `camp::herders_part`).
            crowded_herds no_crowded_herds "When the grass runs short, households cull their herds right down to a few animals.";
            /// A king has more to rule with than a chief, and when most of a people are against
            /// its ruler it is the ruler who goes (see `crowns`).
            crowns no_crowns "A king has no more to rule with than a chief, and even most of a people would sooner leave than turn a ruler out";
            /// Whether those who died this month, before their tribe has buried them, are left out of the meal, the month's ageing and every head count, instead of eating and being counted until then (see `food`, `life`).
            dead_at_rest no_dead_at_rest "Let those killed earlier in the month go on eating, ageing and being counted until their tribe buries them";
            /// Whether a coin buys more where there are few of them, which draws merchants there (see `coin`).
            dear_coin no_dear_coin "A coin is worth the same everywhere, however few of them there are.";
            /// Whether the land gets about as full as it was in every age: old sicknesses grow milder, fewer small
            /// children die, and fields take up less room and bring in more (see `density`).
            density no_density "Epidemics keep the land as empty as they used to: a fifth of what it held in the Neolithic and after.";
            /// Whether the seat goes through sons where land does, people think the less of a woman to lead
            /// there, and a widow minds the seat for a child too young to rule (see `descent`).
            descent no_descent "The seat goes to the eldest child, son or daughter alike, and nobody minds whether whoever they would back to lead is a man or a woman.";
            /// Whether long droughts, floods, sunless years, earthquakes and wildfires strike (see
            /// `disasters`).
            disasters no_disasters "No long droughts, floods, sunless years, earthquakes or wildfires.";
            /// Whether people keep a mind of their own, and peoples set themselves apart from
            /// each other (see `distinct`).
            distinct no_distinct "Everyone goes along with those they live with to the last, and peoples don't mind being just like their neighbours.";
            /// The great hold more slaves and concubines, the well off take slaves into the
            /// house and hire the poor as servants (see `servants`).
            domestic_staff no_domestic_staff "Nobody keeps house slaves or hires servants, and the great hold no more slaves than anyone else.";
            /// Whether ditches and terraces have to be dug and kept up, and slopes lose their soil
            /// (see `earthworks`). Without, whoever knows irrigation has it for nothing.
            earthworks no_earthworks "Whoever knows irrigation has it without digging a ditch, and fields on a slope keep their soil.";
            /// Whether people take whatever they think that others will take from them in turn, so that something may come to be money
            /// long before there are coins, and coins only spread as far as people take them (see `money`).
            emergent_money no_emergent_money "Nobody takes salt, silver, cloth or sheep only to pass them on, and as soon as someone knows coinage all their people take coins.";
            /// Whether provinces can earn citizenship by service in war.
            enfranchisement no_enfranchisement "Provincials never ask for citizenship and all towns use the same property test.";
            /// Whether people earn nicknames by what they do, which the chronicle and the page call them
            /// by afterwards. Only colour (see `epithets`).
            epithets no_epithets "Nobody earns a nickname by their deeds";
            /// Whether whoever the dead owed is paid before their coin goes to their next of kin, however
            /// distant, or their chief (see `coin`).
            estates no_estates "What the dead owed is lost, and so is the coin of those without a spouse, a child or a chief.";
            /// Whether a woman conceives with exactly the month's chance, not one point less, and a chance under one in a hundred can still come true (see `life::reproduction_stage`).
            even_odds no_even_odds "Roll conception on a whole-number die that falls one point short and never gives a chance under one in a hundred";
            /// Whether a province judges the dues it pays by what its people have, rather than a month of food being the worst
            /// there is (see `realms`).
            fair_dues no_fair_dues "A province resents dues of a month of food a head as much as the loss of all it has";
            /// Whether people resent a ruler's tribute by the share it is of what they bring in, and not
            /// by how much food it comes to (see `food::relieve`).
            fair_tribute no_fair_tribute "People resent tribute by how much food it comes to, so the better the harvest the angrier they are at the same share";
            /// Mothers who can't feed another child may leave a newborn to die, and those with no child
            /// of their own take in orphans (see `families`).
            family_size no_family_size "Every child born is raised, and nobody takes in an orphan as their own.";
            /// Whether priests come over the sea and stay to preach the god of their realm (see `missions`). Needs `offmap` and `many_gods`.
            foreign_priests no_foreign_priests "No priest comes over the sea to stay and preach the god of their land.";
            /// Whether prices go as high and as low as people take them, with no limit but a chief's decree, and food that is given in
            /// payment is worth what it is to whoever gets it (see `worth`).
            free_prices no_free_prices "Prices have a floor and a ceiling, and a month of food is worth the same to whoever is paid in it, however much of it they have.";
            /// Whether leading a host is an art learned in battle, rulers give the command to whoever they
            /// trust to win, and the better-led side fights harder (see `generals`).
            generals no_generals "Nobody is better at leading a host than anyone else, and rulers lead their own wars.";
            /// Whether nobles need the means to live like it, and get the seats (see `gentry`).
            gentry no_gentry "A noble name costs nothing to keep up, and commoners govern as often as nobles.";
            /// Only those near the head of a noble house stay noble, and houses hold land of
            /// the ruler (see `peerage`).
            great_houses no_great_houses "Leave every descendant of a noble house noble, and houses without land of their own";
            /// Whether rulers are watched over, whoever kills one is hunted, and those who can't
            /// hold on go in time (see `guards`).
            guards no_guards "Rulers have no more people around them than anybody, nobody hunts whoever kills one, and none of them goes before they have to";
            /// Whether a household that lives much by its herds may leave a crowded farming camp for poorer
            /// ground nearby with better grass, and its people take that ground (see `camp::herders_part`).
            herding_camps no_herding_camps "Households with herds stay in their farming camps, whatever the grass is like on poorer ground nearby.";
            /// Whether those who live by their herds drive them off when raiders fall on their camp, instead of standing to fight and losing them (see `intertribal`).
            herds_flee no_herds_flee "Herders stand and fight for their animals when raiders come, and lose them with the rest of the camp.";
            /// Whether people who settle down build houses, live in them, leave, sell and let
            /// them, and lose them to fire (see `homes`).
            homes no_homes "Nobody builds a house: everyone lives in tents and shelters.";
            /// Whether rulers keep officers at court, victors ask to come home in triumph, and peoples hold some
            /// for the first among them (see `honors`). Triumphs need `generals`.
            honors no_honors "No officers at court, no triumphs, and nobody is honored for life.";
            /// Whether great houses have estates of their own, apart from the crown (see `demesne`).
            house_estates no_house_estates "Great houses have nothing of their own but what the crown gives them and what they put by while they rule.";
            /// Whether each household keeps its own store of food.
            household_stores no_household_stores "Whole followings eat from their patron's store, with no hearths, camp granaries or customs of sharing.";
            /// Whether people take after those they live with, some after what most of them hold
            /// and some after whoever does best (see `imitation`).
            imitation no_imitation "People take their views from their parents and whoever they follow, never from the others they live with.";
            /// Peoples come to customs of their own for who gets a dead farmer's land: shared out or kept
            /// whole, by sons only or by all children, with dowries for daughters (see `inheritance`).
            inheritance no_inheritance "Every estate goes whole to the eldest child, son or daughter alike, among every people.";
            /// Whether those who lend ask for what coin is worth where they live and for the risk they take, and people with
            /// coin to spare lend it to their neighbours (see `interest`).
            interest_rates no_interest_rates "Innkeepers want the same of everyone they lend to, merchant houses want nothing for waiting, and nobody lends coin to a neighbour.";
            /// Whether ditches still save their share of a crop in a drought so bad that nothing grows without them (see `earthworks::felt`).
            irrigated_drought no_irrigated_drought "In a drought bad enough to kill every crop, watered fields fail with the rest instead of keeping what their ditches save";
            /// Whether a people never gives up a parcel some of them are camped on when it shifts its land at the year's turn (see `intertribal::expand_and_shift`).
            keep_camp no_keep_camp "Let a people give up the parcel some of them are camped on when it shifts its land";
            /// Whether a leader of most of a people who keeps their oath to its ruler goes alone, and the others may find
            /// somebody else to follow (see `crowns`).
            kept_oaths no_kept_oaths "When whoever leads most of a people won't break their oath to its ruler, they all leave together";
            /// Whether heads of others who stand behind whoever turns a ruler out follow the new one from then on, as they would have
            /// had they all left (see `crowns`).
            kingmakers no_kingmakers "Those who raise somebody to the seat with their people go on as rivals the next day";
            /// Whether people who speak otherwise than their ruler only leave with somebody near them, who has as many behind them
            /// as they have themselves (see `tongue::separatists`).
            known_leaders no_known_leaders "Anybody who speaks another tongue than the ruler can lead away everyone aggrieved who speaks it, from every camp, however few follow them";
            /// Whether rents, the price of land and the anger of the poor go by how many have no land, and rulers settle
            /// veterans (see `agrarian`).
            land_hunger no_land_hunger "Every lord asks a third of the harvest however many are without land, lords have the first choice of what is sold, and veterans are given none.";
            /// Whether a people works out writing, masonry, written law, the alphabet and clerks only once they are in the age these belong to (see `eras`).
            late_letters no_late_letters "Writing, masonry, written law, the alphabet and clerks can be worked out before a people has the metal of their age.";
            /// Whether the grasping great put the bound to all the land they can tend, and the poor want land and debts struck off (see `latifundia`).
            latifundia no_latifundia "The great want no more land than keeps their house, put the bound to no more than feeds it, and nobody strikes off debts or gives away land.";
            /// Someone who takes up a craft or arms at another's table also leaves the mine for the rest of the month, so no one is away more than a whole month.
            leave_the_mine no_leave_the_mine "Let a new specialist go on counting a month's free work at the mine as well as their service";
            /// Whether a people holds its ruler's right to the seat more or less, as priests, years, a line and
            /// hard times have it, and acts on it (see `legitimacy`). Needs statecraft.
            legitimacy no_legitimacy "Every ruler's right is held alike: priests declare nobody chosen, nobody is written into an older line, and rulers are tried as often however they came to the seat.";
            /// Whether chiefs change how food is shared out by how it went, instead of always
            /// doing as they were born to (see `lessons`).
            lessons no_lessons "Chiefs share out food as they were born to, however badly it goes.";
            /// Whether peoples that write keep libraries, scripture, treaties and a history (see
            /// `letters`). Needs writing.
            letters no_letters "Writing is for ledgers: no libraries, scripture, treaties, counts of heads, debts struck off or annals.";
            /// The island is something like Cyprus long ago: its peoples and the realms beyond the sea are those of the
            /// eastern Mediterranean, by their tongues, names, gods and ways, and there is much copper in its hills (see `levant`).
            levant no_levant "The peoples of the island and beyond the sea are of no particular place, instead of the eastern Mediterranean, and there is no more copper in the hills than elsewhere, nor do ships come for it.";
            /// Whether farmers go to war between harvest and sowing, and are missed at home (see `levies`).
            levies no_levies "Farmers go to war at any time of year, and nobody misses them.";
            /// Whether women have as many children as they used to, and the old live on for a while (see `lifetimes`).
            lifetimes no_lifetimes "Farmers' wives have ten children each, and hardly anyone lives past sixty.";
            /// Whether a widow sees to her fields and stores as soon as her husband is dead, and a merchant house shares out what it made
            /// among its living members alone (see `farm::household`, `guilds::reckon`).
            living_estates no_living_estates "Until a dead man is buried his widow can't touch their fields and grain, and merchant houses pay the dead their share";
            /// Whether tribute waits for a living chief, instead of going to one who fell earlier in the month (see `tribute::pay`).
            living_lord no_living_lord "Send tribute to an overlord's chief who fell earlier in the month";
            /// Whether only living tenants are turned off a lord's land for the bound, so the month's dead aren't counted as
            /// displaced (see `latifundia::turn_out`).
            living_tenants no_living_tenants "Tenants killed earlier in the month can still be turned off a lord's land and counted as displaced";
            /// Whether a lord who puts the bound to all they can tend reckons the plots they want from their own camp, as
            /// every other household does, and not from wherever the last household's reckoning left off (see `latifundia::tends`).
            lords_camp no_lords_camp "A lord who works the bound reckons the plots they want from whatever camp was last looked at";
            /// Whether people make fine things that nobody needs, and the great and the rich buy them for show (see `luxury`).
            luxuries no_luxuries "Nobody makes jewelry or gathers amber, furs, incense, spices or fine wine, and the rich have nothing to show for their coin.";
            /// Whether a noble is somebody others work for (see `manors`).
            manors no_manors "Nobles needn't have anybody work for them, and rulers give them no dues.";
            /// Whether grass grows richer where crops do poorly, so herds have the better of fields up in the
            /// hills and mountains and out in the desert (see `herds::MARGINAL`).
            marginal_grass no_marginal_grass "Grass grows no richer in hills, mountains and desert, where crops do poorly.";
            /// Whether coastal towns build harbours and lighthouses, fleets of rival peoples meet at sea, and a
            /// besieger's galleys close a town's harbour (see `naval`). Needs ships.
            naval_war no_naval_war "No harbours or lighthouses, no battles between fleets, and no blockades of a besieged harbour.";
            /// Whether peoples who live by their herds roam the steppe with them, and trade and
            /// raid for the rest (see `nomads`). Needs husbandry and camps.
            nomads no_nomads "Herders live like everybody else: none of them roams further, trades in animals or raids for want of grass.";
            /// Whether the free grown-ups of a people swear to each new ruler, and keep or break their word
            /// when somebody tries for the seat or most of them would turn the ruler out (see `oaths`).
            oaths no_oaths "Nobody swears to a ruler: whoever comes to a fight for the seat comes as they would.";
            /// There are lands beyond the sea: ships come from there with tin, which the island has none of, and fine
            /// things; so do raiders and corsairs; and some of the islanders leave for good (see `offmap`).
            offmap no_offmap "There is nothing beyond the sea: no foreign ships, no raiders or corsairs from afar, nobody sails away, and what tin there is lies under the island's own hills.";
            /// Whether leaders ask the gods before a war, a move, the sowing or on taking the seat, heed bad omens,
            /// and go to oracle shrines that grow from temples (see `omens`). Needs belief.
            omens no_omens "Nobody asks the gods before acting: no omens, seers or oracle shrines.";
            /// Whether only galleys that can row to a town keep its harbour shut, the same galleys that fight when those inside row out (see `naval::closes`).
            one_reach no_one_reach "Use the old blockade rules and siege annals";
            /// Whether a school's new master is never someone studying at another school (see `academies::master`).
            one_school no_one_school "Let a school take as its master someone still studying at another school";
            /// Whether a herd asks less work on ground that bears crops poorly, where it grazes far and wide
            /// with nobody minding it at every turn (see `herds::OPEN_RANGE`).
            open_range no_open_range "Every animal asks as much work on poor ground as on the plains.";
            /// Whether orphans go where those who took them in go (see `camp::settle_members`).
            orphans_follow no_orphans_follow "Orphans stay behind when those who took them in move to another camp";
            /// Whether every measure of metal and salt is somebody's, and people dig, buy, sell and pay with their own, instead of
            /// all of a people's lying on one pile (see `ores`). Needs mining and `emergent_money`.
            own_metal no_own_metal "All the metal and salt of a people lies on one pile that belongs to nobody, and people are sent to dig for it.";
            /// Whether everyone who answers to nobody in a camp that defies the chief decides for themself whether to leave with its head (see `crime::break_away`).
            own_minds no_own_minds "When the head of a camp has defied the chief once too often, everybody else there leaves the people too, whoever they would rather have";
            /// Whether each god is for something, and each people knows a pantheon of them that it turns to by what it needs (see `roles`). Needs `many_gods`.
            pantheons no_pantheons "No god is for anything in particular, each people starts with one, and any two may be seen as one.";
            /// Whether peoples who live by their herds count grass, not only wild food and fields, when they choose land (see `land::appeal`).
            pasture_appeal no_pasture_appeal "Herding peoples weigh land only by its wild food and fields, as others do, so pasture never draws them anywhere.";
            /// The well-off spend what they have on feasts, horses, gifts, weddings and the
            /// dead (see `patronage`).
            patronage no_patronage "The well-off give no feasts, buy no horses to show, give no gifts to temples or scribes, pay no price or dowry at weddings and bury nothing with their dead.";
            /// Whether commoners who have had enough of hunger, dues, rents and debts rise together against
            /// their lords (see `peasants`).
            peasant_revolts no_peasant_revolts "Commoners never rise together against their lords: the bitter fight one noble or leave.";
            /// Whether people differ in how long they can keep going and how sparing their
            /// bodies are with food, and heavy work takes more of it (see `physique`).
            physique no_physique "Nobody can keep going longer than others or is more sparing with food, and heavy work takes no more food than an idle month.";
            /// Whether galleys take ships at sea, and whole peoples take to it (see `piracy`). Needs ships
            /// and war gear.
            piracy no_piracy "No pirates, and no peoples who take to the sea.";
            /// Whether food is kept in pits in the ground and in pots that hold only so much and
            /// break (see `pits`), instead of keeping better the more people know how to make pots.
            pits no_pits "Nobody keeps food underground, and pots are as good as knowing how to make them.";
            /// Whether how a seat is filled and who rules grow out of how people live: customs of
            /// succession that change, and rule turning into other rule (see `polities`). Without
            /// statecraft, customs of succession still change.
            polities no_polities "A people fills its seat as it was founded to, priests need no temple, and a rule that is ended or not given up leaves only a chief. (With only --no-statecraft, customs of succession still change.)";
            /// Whether chiefs may fix the price of grain at their markets in a famine (see `pricefix`).
            price_fixing no_price_fixing "Chiefs never fix the price of grain at their markets.";
            /// Whether what a ruler holds for the seat stays with it, and only what is their own goes to their kin (see `privy`).
            privy no_privy "What the seat has and what is the ruler's own are one, and rulers put nothing by for their kin.";
            /// Whether cases are decided by oaths before the gods, oath-helpers, ordeals and the weighing of witnesses,
            /// each people by its own drifting custom, and the accused may find sanctuary at an altar (see `procedure`).
            procedure no_procedure "A judge weighs only what there is to show: no oaths, oath-helpers or ordeals, every witness counts alike, and nobody finds sanctuary at an altar.";
            /// Whether the harm done limits the sentence for theft.
            proportional_punishment no_proportional_punishment "Let even small thefts draw the full punishment of custom.";
            /// Holdings need food put by, and slavers need somewhere to trade.
            provisioned_bondage no_provisioned_bondage "Use the old rules for slaveholding and slaver rings.";
            /// The great of a town have baths, arenas, forums and temples built for everybody (see `publicworks`).
            public_works no_public_works "Nobody has baths, arenas, forums or great temples built for their town, and there are no games or pilgrims.";
            /// Whether each person's ambition is drawn at random instead of inherited from their parents.
            random_ambition no_random_ambition "Ambition is inherited from parents like every other trait instead of drawn at random.";
            /// Whether each kind of thing has a price of its own at each market, by who wants it and who has it (see `market`).
            real_prices no_real_prices "Things go for what it takes to make them, and all of them get dearer or cheaper together.";
            /// Chiefs rule from a seat. Distant provinces can go their own way (see `realms`).
            realms no_realms "No seats of power, provinces or reckoning of what it costs to leave.";
            /// Whether keepers can answer a ruler who would shut their house: heed a warning, buy
            /// leave, send gifts, find a patron, hide goods, be heard, riot, appeal or go (see `recourse`).
            recourse no_recourse "A ruler who would shut a tavern or a house for games just does, and takes a flat share of all its keeper has: no warnings, licences, gifts, patrons, hearings, riots or appeals.";
            /// Whether sellers have a name for sound or bad wares, which travels, and whether they
            /// can cheat at all (see `reputation`).
            reputation no_reputation "Nobody cheats a buyer, and nobody keeps count of who is honest: no names, boycotts or written complaints.";
            /// Whether being rich enough for a great house goes by the neighbours: the best-off tenth of a people, not a fixed store (see `homes`).
            rich_by_neighbours no_rich_by_neighbours "Anybody with 14 months of food put by is rich enough for a great house, however well off their neighbours are.";
            /// People with idle coin stake it on merchant houses' voyages and pay captains
            /// to raid, for a share of what comes back (see `ventures`).
            risk_capital no_risk_capital "Nobody stakes coin on another's voyage, raid or bandit hunt.";
            /// Whether a standing army marches, and spares farmers the call, only in the ruler's own wars, not in a rival
            /// leader's (see `armies::call_up`).
            rulers_army no_rulers_army "A standing army follows any leader's war party, and spares farmers the call in a rival's wars too";
            /// Whether herders give animals to the gods, the devout bury metal as offerings, and those bound to a great
            /// ruler may be killed to go with them into death (see `sacrifice`). Needs belief.
            sacrifice no_sacrifice "Nobody gives a beast or buries metal to the gods, and nobody is killed at a ruler's funeral.";
            /// Governors who hold back dues, keep a following and may march on the seat, and grain
            /// sent from the provinces to feed a large one (see `satraps`).
            satraps no_satraps "Governors keep only what the custom allows and no following of their own, and no grain is sent from the provinces to feed a seat.";
            /// Salt in watered fields, soil washed off bare slopes and woods that come back only as
            /// far as their soil (see `scars`).
            scars no_scars "The land heals from everything: no salt in watered fields, no soil washed off bare slopes, and woods always grow back.";
            /// Whether the great waves of peoples from beyond the sea grow with the coast they come to, keep together
            /// and keep the towns they take (see `sea_peoples`). Needs `offmap`.
            sea_peoples no_sea_peoples "Great waves from beyond the sea come in a few ships each, one by one, and take some land by the beach at most.";
            /// Whether a ruler may buy off a following or fight to keep it (see `secession`).
            secession no_secession "Let discontented factions go without a word from the ruler.";
            /// Servants, craft guilds and gangs need what makes them possible: lasting
            /// houses and stores, and busy settlements (see `settled`).
            settled_trades no_settled_trades "Foragers hire servants, form guilds and gather gangs as readily as townspeople";
            /// Whether provinces ruled mildly come to be like the rest of the realm over a few generations (see `realms`).
            settling_in no_settling_in "A province far from the seat thinks of itself as another people for good, however well it is ruled";
            /// Whether people work out sails and build ships (see `ships`). Needs terrain, camps
            /// and cloth. Without, boats are all there is.
            ships no_ships "Boats never get a sail, and nobody builds ships.";
            /// Whether whoever would conquer a people behind walls of stone measures their host against those who could drive it
            /// off from outside, and not against the walls (see `sieges`).
            siege_sense no_siege_sense "Rulers weigh a siege as if they had to go over the walls on the first day";
            /// Whether captains of a people besieging or besieged stay home from raiding while the siege lasts, as their chiefs do (see `warbands::raid_stage`).
            siege_truce no_siege_truce "Let captains go raiding while their people besiege a town or are besieged";
            /// Whether towns have walls of stone, which take a siege to get into (see `sieges`). Needs
            /// war gear and camps.
            sieges no_sieges "No walls of stone and no sieges.";
            /// Whether whoever is played is asked each month about what needs an answer: a faithless spouse, someone
            /// ill or hungry, a grudge, a proposal (see `living::moments`). Changes nothing unless a life is lived.
            situations no_situations "Whoever is played is never asked what to do about what happened that month, and leaves or forgives a faithless spouse by nature";
            /// Count a hundred small coins to the unit of account in the tales and displays.
            small_change no_small_change "Count money in the old large coins instead of a hundred small ones to each.";
            /// Whether households sailing out to found a colony are asked only in the camp they sail from, and no more
            /// than a quarter of its grown people go (see `colonies::party`).
            small_colonies no_small_colonies "Whoever leads a sailing takes their whole following, from every camp, however many that is";
            /// Whether a governor may send fighters in place of food.
            soldier_dues no_soldier_dues "Provinces owe food alone, never soldiers.";
            /// Whether peoples long apart from others of their tongue or faith come to
            /// speak a tongue and keep a church of their own (see `speciation`).
            speciation no_speciation "Keep every tongue and faith as it began: peoples long apart from others of their own never come to speak a tongue or keep a church of their own.";
            /// Whether merchant houses and rich people buy grain when it is cheap to sell it when it is
            /// dear, and whether the hungry hold it against them (see `speculation`). Needs guilds.
            speculation no_speculation "Nobody buys grain when it is cheap to sell it when it is dear: no hoards or granary riots.";
            /// Whether chiefs and bosses pay people to tell them what is said (see `spies`).
            spies no_spies "Nobody pays anyone to tell them what is said: no spies abroad or informants at home.";
            /// Whether rulers who keep rolls and pay in coin may keep soldiers all year round (see `armies`).
            standing_armies no_standing_armies "No ruler keeps soldiers all year round: whoever fights in a war turns out for it.";
            /// Whether big peoples come to be ruled by kings, councils, merchants, priests or leagues of
            /// camps, with governors, royal marriages, hostages and leagues of peoples (see `statecraft`).
            statecraft no_statecraft "Peoples are ruled by chiefs, however many they are: no kings, councils, merchant republics or temples, no governors, royal marriages, hostages or leagues.";
            /// Whether followers of somebody who leaves a people only go too if the one they follow lives near them (see
            /// `social::going_along`).
            stay_home no_stay_home "Whoever leaves a people takes everyone who follows them, and everyone who follows those, from every camp however far off";
            /// Whether only peoples who keep stores, from fields or herds, hold war captives as slaves; foragers take theirs in (see `bondage`).
            stores_for_slaves no_stores_for_slaves "Foragers hold war captives as slaves as readily as farmers and herders.";
            /// Whether ambitious rulers demand tribute of weaker neighbours, friends or not, and may go to war if refused
            /// (see `submission`). Needs tributaries.
            submission no_submission "No ruler demands tribute out of the blue: it is asked only of those about to be attacked anyway.";
            /// Whether techniques belong to ages, each open only to those who know most of the one
            /// before, and come about five times as fast as they did (see `eras`).
            tech_eras no_tech_eras "Techniques of any age can be worked out in any order by whoever knows what they build on, and some of them within decades.";
            /// Whether temples, rulers and noble houses quarrel over what each has: gifts to priests,
            /// taxes and seizures, rulers put out of the temple and priests torn between house and calling
            /// (see `temple_politics`). Needs statecraft and belief.
            temple_politics no_temple_politics "Temples, rulers and noble houses leave each other be: no gifts to quarrel over, no temple taxes or seizures, nobody put out of the temple and no priest torn between the two.";
            /// Whether people work land that belongs to the great, for a share (see `tenants`).
            tenants no_tenants "Everybody works land of their own: nobody pays a lord a share of the harvest.";
            /// Whether herds are driven a step further, onto other grass, in the months when their own runs short (see `herds`).
            transhumance no_transhumance "Herds graze only around their camp the year round, and die off when its grass fails in the lean months.";
            /// Whether only the assemblies of peoples who are still there are counted as sitting (see `citizens::year`).
            true_standing no_true_standing "Go on counting the assemblies of peoples who have died out";
            /// Whether a debt can cost anyone some years of work, and bands bring home all they can use (see `unfree`).
            unfree no_unfree "The married aren't held for debts, those who are soon work them off, and raiders bring home a few captives at most.";
            /// Island preachers and quarrels that divide an established faith. Needs belief.
            universal_faiths no_universal_faiths "No preachers from one island people to another, nor rival branches over doctrine.";
            /// Peaceful village splits need a crowded camp with open country nearby.
            village_frontier no_village_frontier "Use the old rules for when a crowded village splits off.";
            /// Fields, food and sickness in the path of an army (see `ravages`).
            war_ravages no_war_ravages "Wars do not waste fields, draw campaign rations or bring sickness home.";
            /// Whether institutions support larger hosts and their arms change battle deaths.
            war_scale no_war_scale "Keep the old muster, retainer and battle casualty rules.";
            /// Whether those struck by a death, a failed harvest or a herd that died off blame someone for it as a witch,
            /// who may be cleared, driven out or killed (see `witchcraft`). Needs crime.
            witchcraft no_witchcraft "Nobody blames a death or a loss on witchcraft: no accusations, nobody driven out or killed as a witch.";
            /// Whether only peoples who border on each other can be bound by tribute, since the bond lapses between any others (see `tribute`).
            within_reach no_within_reach "Peoples beaten by raiders from far off promise them tribute too, leave whoever they paid before, and pay nobody by the next month.";
            /// Whether debts, broken marriages, speaking against the gods and plotting against the ruler come before a judge,
            /// each people punishes wrongs in its own drifting way and by rank, and a theft is weighed by what was taken (see `wrongs`).
            wrongs no_wrongs "Only thefts, violence, adultery and quarrels over fields come before a judge, and every people punishes alike: pay it back, a beating, exile or death as the harshness of custom rises.";
        }
    };
}

/// Lays out `Config` with every switch of the table as a field, and `config_literal!` to build one.
macro_rules! config_with_switches {
    ($d:tt ; $(#[$sm:meta])* pub struct Config { $($fields:tt)* } ; $( $(#[$m:meta])* $name:ident $no:ident $cli:literal; )* ) => {
        $(#[$sm])*
        pub struct Config {
            $($fields)*
            $( $(#[$m])* pub $name: bool, )*
        }

        /// A `Config` with the fields given and every switch of the table set to `on`.
        macro_rules! config_literal {
            ($d on:expr; $d ($d rest:tt)*) => {
                Config { $d ($d rest)* $( $name: $d on, )* }
            };
        }

        impl Config {
            /// Every switch of the table, by name, and whether it is on.
            pub fn table_switches(&self) -> Vec<(&'static str, bool)> {
                vec![$( (stringify!($name), self.$name) ),*]
            }

            /// The same world with every switch of the table on or off.
            pub fn with_table(mut self, on: bool) -> Self {
                $( self.$name = on; )*
                self
            }
        }
    };
}

switches!(config_with_switches! { $ ; #[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// Carrying capacity of the whole biome in an average year.
    pub capacity: f32,
    /// The land is `grid` x `grid` parcels.
    pub grid: usize,
    /// Kilometres across the map.
    pub across_km: f32,
    pub founding_tribes: u32,
    /// Founding sims in each founding tribe.
    pub starting_population: u32,
    pub years: u32,
    /// The founding tribe's succession custom. Tribes that split off inherit it.
    pub election: ElectionMethod,
    /// Force a distribution policy instead of letting the chief decide.
    pub forced_policy: Option<Policy>,
    pub challenges: bool,
    /// Whether people steal (see `crime`).
    pub crime: bool,
    pub mutation_rate: f64,
    /// Fraction of the communal food store that rots each month.
    pub spoilage: f32,
    /// Whether farming can be invented.
    pub farming: bool,
    /// How many of the founding tribes arrive as farmers, with fields, seed and
    /// grain (see `farm::start_farming`). Needs farming.
    pub farming_tribes: u32,
    /// How many arrive with herds instead (see `nomads::start_herding`). Needs nomads.
    pub pastoral_tribes: u32,
    /// The age that those with fields or herds arrive from (see `arrivals`). From the Stone
    /// Age they have only what those two say.
    pub start_era: crate::eras::Era,
    /// The real place where the world begins, by its name, instead of an island nobody has heard of (see `starts`).
    /// `starts::Start::settle` sets the rest that goes with it.
    pub start: Option<&'static str>,
    /// Whether wild food shrinks with use (see `wild`).
    pub depletion: bool,
    /// Whether tribes camp on one parcel and walk from it (see `camp`).
    pub camps: bool,
    /// Whether people stop when they have enough, and what follows (see `rest`).
    pub restraint: bool,
    /// Whether people train for war in their free time and can invent/build
    /// labor-intensive war gear (see `rest`, `tech`).
    pub war_prep: bool,
    /// Whether controlled fire can be invented (see `wild`).
    pub fire: bool,
    /// Whether animals can be tamed and herded (see `herds`).
    pub husbandry: bool,
    /// Whether it matters how rich food is, and not just how much (see `diet`).
    pub nutrition: bool,
    /// Whether people fall ill (see `disease`).
    pub disease: bool,
    /// Whether adults who can digest milk get more out of it (see `herds`).
    pub lactase: bool,
    /// Whether cropping wears out the soil (see `farm`).
    pub soil: bool,
    /// Whether practice makes people better at their work (see `skills`).
    pub skills: bool,
    /// Whether the dead matter to the living (see `ancestors`).
    pub ancestors: bool,
    /// Whether big tribes hold together less well, every leader has a favourite
    /// to be the next chief, and those who don't get theirs may leave (see `heirs`).
    pub breakups: bool,
    /// Whether a band too small to go on may join a neighbour.
    pub joining: bool,
    /// Whether exiles nobody takes in live on in the wild (see `outcasts`). Needs camps.
    pub outcasts: bool,
    /// Whether people steal together (see `crews`). Needs crime.
    pub crews: bool,
    /// Whether heads of networks order thefts and live off others (see `bosses`). Needs crews.
    pub bosses: bool,
    /// Whether people band together against a boss (see `crackdown`). Needs bosses.
    pub crackdowns: bool,
    /// Whether gangs fight each other (see `turf`). Needs bosses.
    pub turf: bool,
    /// Whether tribes pay stronger ones for peace (see `tribute`).
    pub tributaries: bool,
    /// Whether chiefs need a surplus to lead, rank passes to children, and some
    /// people live by a craft or by arms (see `specialists`).
    pub specialists: bool,
    /// Whether people hold faiths, with taboos, rites, priests and monuments
    /// (see `belief`).
    pub belief: bool,
    /// Whether writing can be invented, and what follows from it: scribes,
    /// ledgers and titles to land (see `writing`).
    pub writing: bool,
    /// Whether camps grow into villages and towns, with what crowding does for
    /// ideas and sickness, and drains against the waste (see `urban`). Needs camps.
    pub urbanisation: bool,
    /// Whether pottery, irrigation, the plow, masonry, the wheel, the calendar,
    /// physic and ironworking can be invented (see `tech::Tech::is_advanced`).
    pub advanced_tech: bool,
    /// Whether fighters swear themselves to captains, and what follows (see
    /// `warbands`).
    pub warbands: bool,
    /// Whether people can be owned, or bound by a debt or a fine, with what
    /// follows for work, families and peace (see `bondage`). Without it a raid's
    /// captives are bound for ten years, and that is all.
    pub bondage: bool,
    /// Whether the learned crafts (see `tech::Tech::is_learned`) stay with a few,
    /// who pass them on to apprentices, instead of spreading like any other.
    pub castes: bool,
    /// Whether everyone has a mother tongue, which conquered people keep for a
    /// while and may break away over (see `tongue`).
    pub tongues: bool,
    /// Whether camps barter, over roads that their feet wear into the land, and
    /// whoever carries anything abroad has to walk there (see `trade`). Needs camps.
    pub trade: bool,
    /// Whether outcasts and people with nothing to lose lie in wait along the
    /// roads (see `bandits`). Needs trade and outcasts.
    pub bandits: bool,
    /// Whether the map is one of hexes with seas, rivers, mountains and so on
    /// (see `terrain`), or of plain squares; and whether boats can be invented.
    pub terrain: bool,
    /// Whether coins can be invented, prices differ from market to market, and
    /// craftsmen, scribes and merchants band together (see `guilds`). Needs trade.
    pub guilds: bool,
    /// Whether there is ore and salt in the ground, which metal, coins and a store
    /// that keeps are made from, and what digging it takes (see `mining`). Needs
    /// terrain, fire and wild food that runs out.
    pub mining: bool,
    /// Whether horses can be tamed, to ride, to carry and to draw chariots (see
    /// `herds`). Needs husbandry.
    pub horses: bool,
    /// Whether peoples differ in how far some are born above others, and what
    /// follows: noble houses here, and tribes of equals there (see `nobility`).
    /// Needs specialists.
    pub hierarchy: bool,
    /// Whether iron starts out worse than bronze, but cheaper, and is only bettered
    /// once someone works out steel (see `steel`). Needs mining and advanced
    /// techniques.
    pub steel: bool,
    /// Whether people work with tools of metal that wear out, and what follows for
    /// fields, mines and building (see `tools`), instead of being the better for
    /// knowing iron. Needs mining.
    pub metal_tools: bool,
    /// Whether worn-out metal is melted down, and poor ore is still dug once the best
    /// of a mine is gone (see `mining`), so that metal never runs out. Needs mining.
    pub lasting_metal: bool,
    /// Whether some kill in secret for what they stand to gain, or pay someone to
    /// (see `murder`). Needs crime.
    pub murder: bool,
    /// Whether gangs and bandits carry people off for a ransom, or to sell them
    /// (see `kidnap`). Needs crime.
    pub kidnapping: bool,
    /// Whether people play for stakes, some can't stop, and gaming houses live off
    /// them (see `vice`). Needs crime.
    pub gambling: bool,
    /// Whether grown people in want sell their company in villages and towns, and
    /// taverns are brothels as well (see `vice`). Needs crime.
    pub prostitution: bool,
    /// Whether there are guilds that buy, hunt and sell slaves (see `slavers`).
    /// Needs bondage and guilds.
    pub slavers: bool,
    /// Whether chiefs take a toll of the trade over their land, and some smuggle past
    /// them (see `tolls`). Needs trade.
    pub tolls: bool,
    /// Whether bandits, outcasts and gangs can be paid to fight in other people's
    /// wars (see `mercenaries`). Needs crews.
    pub mercenaries: bool,
    /// Whether those at a chief's court steal from them (see `court`). Needs crime.
    pub embezzlement: bool,
    /// Whether people brew beer and drink it in taverns (see `taverns`). Comes to
    /// nothing without advanced techniques.
    pub brewing: bool,
    /// Whether people worship several gods, each with a share of their devotion, and come to see two cults as one, but for the
    /// few faiths that allow no other (see `pantheon`). Needs `belief`.
    pub many_gods: bool,
    /// Whether people differ in how much they get out of grain and how well they take
    /// beer (see `digestion`). Needs nutrition.
    pub dietary_genes: bool,
    /// Whether they are far worse and come far more often, and volcanoes and tsunamis with them
    /// (see `disasters`). Needs disasters. Not so in the usual world.
    pub apocalyptic: bool,
    /// How many times as soon people work things out as they otherwise would: 1 for the usual pace.
    pub tech_pace: f64,
    /// Whether kin go together for whoever has killed too many who came for them alone, or
    /// think better of it (see `avengers`). Needs crime.
    pub feud_parties: bool,
} });

#[derive(Clone, Debug)]
pub struct Tribe {
    pub id: u32,
    pub name: String,
    /// Land parcels held.
    pub cells: Vec<usize>,
    /// For a band that just split off: (parent tribe id, parcels to settle).
    pub founding: Option<(u32, usize)>,
    /// Living members, including the unborn.
    pub members: Vec<SimId>,
    /// How many people the wild food on the tribe's land feeds this year.
    pub territory: f32,
    /// Share of its foraging time the tribe gives to watching its land.
    pub guard: f32,
    /// Camp heads who have set aside enough of the chief's word to leave.
    pub breakaway: Vec<SimId>,
    /// Someone who had most of the tribe behind them this month, and how many (see `crowns`).
    pub risen: Option<(SimId, u32)>,
    /// Heads of others who stood behind them for it (see `crowns`).
    pub raised_by: Vec<SimId>,
    /// The camp whose walking times apply to what is being worked out now.
    pub camp: usize,
    /// What an hour of work has brought in lately from each wild source.
    pub returns: [f32; wild::SOURCES],
    /// How a successor is picked when a chief dies and leaves an heir.
    pub election: ElectionMethod,
    pub chief: Option<SimId>,
    pub chief_since: u32,
    /// The most recent chief, used for hereditary succession.
    pub last_chief: Option<SimId>,
    pub policy: Policy,
    /// How households share food among themselves, whoever sits as chief.
    pub sharing: Policy,
    pub(crate) granaries: std::collections::BTreeMap<usize, crate::granary::Granary>,
    /// Until this month the chief shares food equally, having given in to a faction.
    pub concession_until: u32,
    /// The late chief's heir, awaiting confirmation by the tribe's custom.
    pub seat_heir: Option<SimId>,
    /// The ruler and the person they asked their following to support.
    pub(crate) wish: Option<(SimId, SimId)>,
    /// Faction leaders bound by a marriage between their networks.
    pub alliances: Vec<(SimId, SimId)>,
    /// Group solidarity (Ibn Khaldun's asabiyyah), 0..1, measured each month
    /// from the tribe's social structure (see `social::cohesion`).
    pub cohesion: f32,
    /// The chief someone new took over from last month, if the tribe has yet
    /// to show whether it follows them (see `heirs`).
    pub replaced: Option<SimId>,
    /// Set for a band of outcasts, which holds no land: its `cells` are only
    /// the ground it uses.
    pub outcast: Option<crate::outcasts::Outcast>,
    /// Where a band of outcasts that lives off the roads hides, and what it gets
    /// up to there; and until when one that was driven off lies low (see `bandits`).
    pub hideout: Option<bandits::Hideout>,
    pub lying_low: u32,
    /// Until when people talk of how well this band of outcasts lives.
    pub fed_until: u32,
    /// Food put by per person, averaged over about a year, and whether the
    /// tribe lives under a chief (see `specialists`).
    pub surplus: f32,
    pub chiefdom: bool,
    /// Months in a row that a chief with no lasting hold on the tribe has had
    /// too little put by.
    pub lean_months: u16,
    /// The tribe it pays tribute to (see `tribute`).
    pub pays_to: Option<crate::tribute::Bond>,
    /// The faith most of its adults hold (0 for none), and the parcels sacred to
    /// it that they keep off, both as of the start of the tribe's month; and the
    /// month until which their last rite binds them, and the faith it was held
    /// in (see `belief`).
    pub faith: u32,
    /// All they worship between them, with the mean share of each, the most first, as of then too (see `pantheon`).
    pub gods: Vec<(u32, f32)>,
    /// The gods it knows and keeps the feasts of, whether or not anyone is given to them (see `roles`).
    pub pantheon: Vec<crate::roles::Known>,
    /// The feasts of its year (see `calendar`).
    pub calendar: Vec<crate::calendar::Kept>,
    pub groves: Vec<usize>,
    pub rite_until: u32,
    pub rite_faith: u32,
    /// How complete and up to date the tribe's written records are, 0 to 1
    /// (see `writing`). Bands that split off start without any.
    pub records: f32,
    /// Copper, tin, iron, silver and salt the tribe has put by, by
    /// `mining::Deposit`; and whether it had salt enough for its food this month
    /// (see `mining`).
    pub resources: mining::Ores,
    pub salted: bool,
    /// The tribe's own small language, which its names are made from.
    pub language: Language,
    /// The tribe's customs (see `culture`). A daughter tribe starts with the
    /// customs its founding network wanted.
    pub customs: culture::Customs,
    /// Each adult man's standing (rank 0..1, see `marriage::standing`),
    /// worked out once at the start of the tribe's month.
    pub standing: std::collections::HashMap<SimId, f32>,
    /// Mean share of each founding tribe's ancestry among living, born
    /// members. Cached at the start of the tribe's month for relatedness.
    pub mean_ancestry: [f32; MAX_FOUNDING_TRIBES],
    /// Mean kin preference (0..1) of the tribe's living adults. Cached at the
    /// start of the tribe's month for war customs.
    pub mean_kin_preference: f32,
    /// How warm its land is on average, and what would suit its grown-ups best, in
    /// degrees (see `climate`). Cached likewise.
    pub warmth: f32,
    pub comfort: f32,
    /// Share of its grown-ups who know each technique, as they see it around them (see
    /// `imitation`).
    pub practice: [f32; Tech::COUNT],
    /// Its kilns, weights, law and clerks, and what it paves next (see `civic`).
    pub arts: civic::Arts,
    /// Whether it fights with cavalry and siege engines (see `arms`).
    pub arsenal: arms::Arsenal,
    /// The month until which it lives by raiding over the sea (see `piracy`).
    pub afloat_until: u32,
    /// How it is ruled (see `statecraft`).
    pub state: statecraft::State,
    /// Where its temple, ruler and houses stand with each other (see `temple_politics`).
    pub clergy: temple_politics::Standing,
    /// How it was ruled when last counted (see `polities`).
    pub ruled_as: statecraft::Regime,
    /// A rule that was ended since the houses last had their chance at it (see `polities`).
    pub ended: Option<crate::statecraft::Regime>,
    /// The war it has with itself, and the month until which it is too tired of the last for another (see `civil`).
    pub civil_war: Option<crate::civil::CivilWar>,
    pub war_weary: u32,
    pub realm: crate::realms::Realm,
    /// How long it has kept records, and when it was last counted (see `letters`).
    pub annals: letters::Annals,
    /// What it has been through under each way of sharing food (see `lessons`).
    pub lessons: lessons::Lessons,
    /// How well it remembers the last disaster, 0 to 1, and the month until which people
    /// wonder what they did wrong (see `disasters`).
    pub memory: f32,
    pub shaken_until: u32,
    /// The age it lives in, the latest it ever reached and when it did, and how likely it
    /// is to work out something of each, next to a people with all it takes (see `eras`).
    pub era: eras::Era,
    pub reached: eras::Era,
    pub reached_at: u32,
    pub gates: [f64; eras::ERAS],
    /// Houses that want work this month: where they are and whose (see `homes`).
    pub sites: Vec<(u32, SimId)>,
    /// Whether it lives by its herds and goes where the grass is, and how far along it is
    /// from one to the other, 0 to 1 (see `nomads`).
    pub nomads: bool,
    pub roams: f32,
}

impl Config {
    /// Which tongues there are: those of the place where the world begins, of the eastern Mediterranean, or of nowhere
    /// in particular.
    pub fn spoken(&self) -> names::Tongues {
        match crate::starts::of(self) {
            Some(start) if self.levant => start.tongues(),
            _ => self.levant.into(),
        }
    }
}

impl Config {
    /// The least a test needs: one tribe of twenty on a small map, which may
    /// farm and use fire, with everything else switched off.
    #[cfg(test)]
    pub(crate) fn bare() -> Self {
        config_literal!(false;
            capacity: 100.0,
            grid: 4,
            across_km: 96.0,
            founding_tribes: 1,
            starting_population: 20,
            years: 0,
            election: ElectionMethod::Tournament,
            forced_policy: None,
            challenges: false,
            crime: false,
            mutation_rate: 0.01,
            spoilage: 0.05,
            farming: true,
            farming_tribes: 0,
            pastoral_tribes: 0,
            start_era: crate::eras::Era::Stone,
            start: None,
            depletion: false,
            camps: false,
            restraint: false,
            war_prep: false,
            fire: true,
            husbandry: false,
            nutrition: false,
            disease: false,
            lactase: false,
            soil: false,
            skills: false,
            ancestors: false,
            breakups: false,
            joining: false,
            outcasts: false,
            crews: false,
            bosses: false,
            crackdowns: false,
            turf: false,
            tributaries: false,
            specialists: false,
            belief: false,
            writing: false,
            urbanisation: false,
            advanced_tech: false,
            warbands: false,
            bondage: false,
            castes: false,
            tongues: false,
            trade: false,
            bandits: false,
            terrain: false,
            guilds: false,
            mining: false,
            horses: false,
            hierarchy: false,
            steel: false,
            metal_tools: false,
            lasting_metal: false,
            murder: false,
            kidnapping: false,
            gambling: false,
            prostitution: false,
            slavers: false,
            tolls: false,
            mercenaries: false,
            embezzlement: false,
            brewing: false,
            many_gods: false,
            dietary_genes: false,
            apocalyptic: false,
            tech_pace: 1.0,
            feud_parties: false,
        )
    }
}

impl Config {
    /// The usual world on a map of plain squares, which many tests lay out by hand,
    /// with no horses on all those plains, nobody born above anyone else, and one
    /// climate and one kind of body for all.
    #[cfg(test)]
    pub(crate) fn flat() -> Self {
        Config { terrain: false, grid: 12, horses: false, hierarchy: false, ..Config::default().plain() }
    }

    /// The same without any of what goes on in the shadows, or in taverns, and with
    /// one climate and one kind of body for all: worlds as they were before.
    #[cfg(test)]
    pub(crate) fn lawful(self) -> Self {
        Config { murder: false, kidnapping: false, gambling: false, prostitution: false, slavers: false, tolls: false, mercenaries: false, embezzlement: false, brewing: false, ..self.plain() }
    }

    /// The same with one climate and one kind of body for all, for tests that count on
    /// what happens in a world they know.
    #[cfg(test)]
    pub(crate) fn plain(self) -> Self {
        Config { dietary_genes: false, apocalyptic: false, feud_parties: false, many_gods: false, ..self }.with_table(false)
    }
}

/// The usual world.
impl Default for Config {
    fn default() -> Self {
        config_literal!(true;
            capacity: 675.0,
            grid: 18,
            across_km: 96.0,
            founding_tribes: 4,
            starting_population: 20,
            years: 100,
            election: ElectionMethod::Tournament,
            forced_policy: None,
            challenges: true,
            crime: true,
            mutation_rate: 0.01,
            spoilage: 0.05,
            farming: true,
            farming_tribes: 0,
            pastoral_tribes: 0,
            start_era: crate::eras::Era::Stone,
            start: None,
            depletion: true,
            camps: true,
            restraint: true,
            war_prep: true,
            fire: true,
            husbandry: true,
            nutrition: true,
            disease: true,
            lactase: true,
            skills: true,
            soil: true,
            ancestors: true,
            breakups: true,
            joining: true,
            outcasts: true,
            crews: true,
            bosses: true,
            crackdowns: true,
            turf: true,
            tributaries: true,
            specialists: true,
            belief: true,
            writing: true,
            urbanisation: true,
            advanced_tech: true,
            warbands: true,
            bondage: true,
            castes: true,
            tongues: true,
            trade: true,
            bandits: true,
            terrain: true,
            guilds: true,
            mining: true,
            horses: true,
            hierarchy: true,
            steel: true,
            metal_tools: true,
            lasting_metal: true,
            murder: true,
            kidnapping: true,
            gambling: true,
            prostitution: true,
            slavers: true,
            tolls: true,
            mercenaries: true,
            embezzlement: true,
            brewing: true,
            many_gods: true,
            dietary_genes: true,
            apocalyptic: false,
            tech_pace: 1.0,
            feud_parties: true,
        )
    }
}

impl Tribe {
    pub fn new(id: u32, election: ElectionMethod) -> Self {
        Tribe {
            id,
            name: String::new(),
            cells: Vec::new(),
            founding: None,
            members: Vec::new(),
            territory: 0.0,
            guard: 0.0,
            breakaway: Vec::new(),
            risen: None,
            raised_by: Vec::new(),
            camp: camp::NO_CAMP,
            returns: [1.0; wild::SOURCES],
            election,
            chief: None,
            chief_since: 0,
            last_chief: None,
            policy: Policy::Merit,
            sharing: Policy::Merit,
            granaries: Default::default(),
            concession_until: 0,
            seat_heir: None,
            wish: None,
            alliances: Vec::new(),
            cohesion: 0.5,
            replaced: None,
            outcast: None,
            hideout: None,
            lying_low: 0,
            fed_until: 0,
            surplus: 0.0,
            chiefdom: false,
            lean_months: 0,
            pays_to: None,
            faith: belief::NO_FAITH,
            gods: Vec::new(),
            pantheon: Vec::new(),
            calendar: Vec::new(),
            groves: Vec::new(),
            rite_until: 0,
            rite_faith: belief::NO_FAITH,
            records: 0.0,
            resources: mining::NO_ORE,
            salted: false,
            language: Language::default(),
            customs: Default::default(),
            standing: Default::default(),
            mean_ancestry: [0.0; MAX_FOUNDING_TRIBES],
            mean_kin_preference: 0.0,
            warmth: climate::MILD,
            comfort: climate::MILD,
            practice: [0.0; Tech::COUNT],
            arts: civic::Arts::default(),
            arsenal: arms::Arsenal::default(),
            afloat_until: 0,
            state: Default::default(),
            clergy: Default::default(),
            ruled_as: Default::default(),
            ended: None,
            civil_war: None,
            war_weary: 0,
            realm: Default::default(),
            annals: letters::Annals::default(),
            lessons: lessons::Lessons::default(),
            memory: 0.0,
            shaken_until: 0,
            era: eras::Era::Stone,
            reached: eras::Era::Stone,
            reached_at: 0,
            gates: [1.0; eras::ERAS],
            sites: Vec::new(),
            nomads: false,
            roams: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct YearSnapshot {
    pub year: u32,
    pub population: usize,
    /// Square kilometres the tribes hold, and people to each of them; the living
    /// who camp on an island and by a river, adults who know how to build boats,
    /// and the bridges and water mills that stand. All 0 where terrain is off.
    pub area_km2: f32,
    pub density_km2: f32,
    pub pop_island: u32,
    pub pop_river: u32,
    pub boat_adults: u32,
    pub bridges: u32,
    pub mills: u32,
    /// Buyers cheated so far, those who found out, complaints written down, peoples who gave up buying from someone,
    /// people thrown out of guilds, debts never paid, and the mean name of merchant houses, -1 to 1.
    pub frauds: u32,
    pub frauds_found: u32,
    pub complaints: u32,
    pub boycotts: u32,
    pub expelled: u32,
    pub defaults: u32,
    pub house_name: f32,
    /// Hoards of grain held now, months of food in them, bought and sold so far, and granary riots.
    pub hoards: u32,
    pub hoarded: f32,
    pub grain_bought: f32,
    pub grain_sold: f32,
    pub grain_riots: u32,
    /// Domestic staff (see `servants`).
    pub domestic: servants::Counts,
    /// People by work and standing (see `demography`).
    pub demography: crate::demography::Yearly,
    pub tribes: usize,
    pub food_store: f32,
    /// Policy of the largest tribe.
    pub policy: Policy,
    pub trait_means: [f32; Trait::COUNT],
    /// Each founding tribe's share of the living, by tribe line and by ancestry (see `World::founder_shares`).
    pub founder_shares: Vec<(f32, f32)>,
    /// Share of the year's food that was farmed, and of adults working fields.
    pub farmed: f32,
    pub farmers: f32,
    /// Camp moves this year, per tribe.
    pub moves: f32,
    /// Camps per tribe, and share of tribes of 50 or more with several.
    pub camps: f32,
    pub spread: f32,
    /// Share of the month adults worked at foraging, food per person per
    /// month, and people per unit of capacity of the land held.
    pub work: f32,
    pub food: f32,
    pub density: f32,
    /// Restraint of tribes on better and on poorer land than average, and
    /// fights and conquests so far lost by the more and the less restrained.
    pub restraint_rich: f32,
    pub restraint_poor: f32,
    /// Share of foraging time on watch, averaged over people, and of the
    /// year's wild food taken on other tribes' land.
    pub guard: f32,
    pub poached: f32,
    /// Food per person-month, share of adults hungry, and wild food left, in
    /// tribes with much land per person and with little.
    pub by_land: [[f32; 3]; 2],
    pub from_restrained: u32,
    pub from_unrestrained: u32,
    /// Animals of each kind kept, share of the year's food from them and that
    /// was their milk, and of adults in households with a herd.
    pub herds: herds::Herd,
    pub herded: f32,
    pub milked: f32,
    /// Share of people born able to drink milk all their lives, and of those in
    /// households with a herd.
    pub lactase: f32,
    pub lactase_herders: f32,
    /// How skilled adults are at each kind of work, on average.
    pub skills: crate::skills::Skills,
    /// Mean condition of the soil in fields, and plots of old fields at rest.
    pub soil: f32,
    pub resting: u32,
    /// How deep people's roots go in the ground they camp on, on average.
    pub roots: f32,
    pub herders: f32,
    /// Deaths of everyday sickness and in epidemics so far. How well people's diets keep them, and how tall adults grew, next to
    /// people who never lacked good food.
    pub sick_deaths: u32,
    pub epidemic_deaths: u32,
    pub nourished: f32,
    pub stature: f32,
    /// Quality of the seed in the fields, per plot; 0 with no fields.
    pub seed: f32,
    /// How full each wild source is on land that tribes hold.
    pub stocks: [f32; wild::SOURCES],
    /// Techniques known per adult, on average.
    pub techs: f32,
    /// Share of adults in food debt, and share with full reserves, averaged over the year's months.
    pub hungry: f32,
    pub well_fed: f32,
    /// Population over what the tribes' land feeds this year.
    pub crowding: f32,
    /// Customs, averaged over tribes weighted by population.
    pub customs: culture::Customs,
    /// Mean strength of adult men over that of adult women.
    pub strength_ratio: f32,
    /// Share of married men with more than one wife, and of adult men with none.
    pub polygynous_men: f32,
    pub unmarried_men: f32,
    /// Food put by per person: the mean over tribes weighted by people, and the
    /// most of any tribe. How many tribes have enough of it for a chief.
    pub surplus_mean: f32,
    pub surplus_max: f32,
    pub chiefdoms: u32,
    /// People living by a craft, and by arms.
    pub smiths: u32,
    pub fighters: u32,
    /// And by leading rites; and finished monuments still standing.
    pub priests: u32,
    pub monuments: u32,
    /// People living by keeping records, how complete those are (the mean over
    /// tribes weighted by people), and plots held with and without a title.
    pub scribes: u32,
    pub records_mean: f32,
    pub titled_plots: u32,
    pub untitled_plots: u32,
    /// How unequally food is held inside tribes, 0 to 1, weighted by people.
    pub gini: f32,
    /// Villages and towns; and the waste where people live, in person-months,
    /// and how far they have the drains they need, 0 to 1, for the average
    /// person in a tribe with land (see `urban`).
    pub villages: u32,
    pub towns: u32,
    pub filth_mean: f32,
    pub sanitation_mean: f32,
    /// Warbands, the people sworn to them, and tribes whose chief leads one.
    pub warbands: u32,
    pub warband_warriors: u32,
    pub warchiefs: u32,
    /// People owned, people working off a debt or a fine, and women kept as
    /// concubines, who count among the owned too (see `bondage`).
    pub slaves: u32,
    pub indentured: u32,
    pub concubines: u32,
    /// Share of the people of tribes with land whose mother tongue is not their
    /// tribe's, tribes where that is a tenth of them or more; and so far, people
    /// who took up their tribe's tongue and peoples who left over theirs. All 0
    /// without tongues.
    pub minority_share: f32,
    pub mixed_tribes: u32,
    pub assimilated: u32,
    pub ethnic_splits: u32,
    /// Markets this month, parcels with a road, and journeys to barter so far
    /// (see `trade`); and bands living off the roads and the people in them
    /// (see `bandits`). All 0 when those are off.
    pub markets: u32,
    pub roads: u32,
    pub trade_trips: u32,
    pub bandit_bands: u32,
    pub bandits_pop: u32,
    /// Craft guilds, orders of scribes and merchant houses, the people in them,
    /// the coin people and guilds hold, and tribes that use it (see `guilds`).
    pub craft_guilds: u32,
    pub scribal_orders: u32,
    pub merchant_houses: u32,
    pub guild_members: u32,
    pub coin: f32,
    pub coin_tribes: u32,
    /// Mines worked this month; ore and salt dug so far, and deaths in the
    /// mines so far (see `mining`). All 0 without mining.
    pub active_mines: u32,
    pub copper_mined: f32,
    pub tin_mined: f32,
    pub iron_mined: f32,
    pub silver_mined: f32,
    pub salt_mined: f32,
    pub mine_deaths: u32,
    /// Chariots people have (the horses are in `herds`). Then the noble houses there
    /// are and the living who belong to one, the custom of rank averaged over
    /// tribes, and how many hold all equal or go by blood (see `nobility`). All 0
    /// where there are no horses, or no views on rank.
    pub chariots: u32,
    pub noble_houses: u32,
    pub nobles: u32,
    pub noble_lands: usize,
    /// Over the run so far: quarrels of houses with temples, goods carried off and rulers put out.
    pub temple_quarrels: u32,
    /// Customs of succession that have changed, kings made by someone who would not go, and
    /// houses that took over from a rule that was ended, so far (see `polities`).
    pub polities: [u32; 3],
    /// Wars of peoples with themselves, those who died of them, and claimants who came back for a
    /// seat, so far (see `civil`).
    pub civil: [u32; 3],
    pub temple_seized: f64,
    pub temple_seized_coin: f64,
    pub temple_bans: u32,
    pub mean_hierarchy: f32,
    pub egalitarian_tribes: u32,
    pub aristocratic_tribes: u32,
    /// Weapons of each of `steel::METALS` made over the run so far, and held now,
    /// and the share of the grown-ups who hold any.
    pub metal_forged: [u32; 4],
    pub metal_held: [u32; 4],
    pub armed: f32,
    /// Sets of metal tools made so far and held now, by tier (see `tools`), and the
    /// share of farming households, and of miners, with any at hand.
    pub tools_forged: tools::PerTier,
    pub tools_held: tools::PerTier,
    pub tooled: [f32; 2],
    /// Murders and kidnappings so far, people held for a ransom now, food's worth
    /// staked at games so far, houses kept for games, and people who sell their
    /// company.
    pub murders: u32,
    pub kidnapped: u32,
    pub hostages: u32,
    pub staked: f32,
    pub gaming_houses: u32,
    pub company_workers: u32,
    pub slaver_guilds: u32,
    /// So far: food's worth taken in tolls, journeys that smuggled past one, times a
    /// band was hired to fight, and food's worth stolen from chiefs by their court.
    pub tolls: f32,
    pub smuggled: u32,
    pub hired_bands: u32,
    pub embezzled: f32,
    /// Taverns now, and evenings spent in them so far.
    pub taverns: u32,
    pub evenings: u32,
    /// So far: warnings rulers gave keepers, houses shut with something taken after a
    /// hearing, what was taken and what was given back. Now: houses that pay for leave to stay open.
    pub warnings: u32,
    pub licensed: u32,
    pub seizures: u32,
    pub seized: f32,
    pub given_back: f32,
    /// Feasts and food lent by those who keep taverns so far, and what they are owed
    /// now.
    pub feasts: u32,
    pub tavern_loans: f32,
    pub owed_to_taverns: f32,
    /// The going rate for a loan on average over all markets, what neighbours had lent each other so far and are owed now,
    /// and all loans that were never paid back and people nobody would lend to so far (see `interest`).
    pub interest_rate: f32,
    pub neighbours_lent: f32,
    pub owed_to_neighbours: f32,
    pub unpaid_loans: u32,
    pub refused_loans: u32,
    /// Avengers who fell going alone, parties of them, and times too few came, so far (see `avengers`).
    pub fell_alone: u32,
    pub avenging_parties: u32,
    pub avengers_waited: u32,
    /// How warm it is where people live, in degrees, how far most are made for the
    /// cold, and how many degrees they are from what suits them, on average; and the
    /// food burnt on that, and on keeping children warm, so far (see `climate`).
    pub warmth: f32,
    pub hardiness: f32,
    pub ill_suited: f32,
    pub climate_food: f32,
    /// How long people keep going and how sparing their bodies are, on average, and
    /// food burnt on heavy work so far (see `physique`).
    pub endurance: f32,
    pub thrift: f32,
    pub work_food: f32,
    /// How much people get out of starch, and those who live by farming, and how well
    /// people take beer, on average (see `digestion`).
    pub starch: f32,
    pub starch_farmers: f32,
    pub tolerance: f32,
    /// How far people go along with what most do, on average, and how far apart views
    /// are inside a tribe and between tribes (see `imitation`).
    pub conformity: f32,
    pub views_within: f32,
    pub views_between: f32,
    /// How many times a chief has changed how food is shared out so far, and what share
    /// of their time chiefs went against their nature in it (see `lessons`).
    pub sharing_changes: u32,
    pub against_nature: f32,
    /// How faithful people are by nature, affairs going on, the share of children whose
    /// father isn't who he thinks he is, and marriages broken and children disowned so
    /// far (see `affairs`).
    pub fidelity: f32,
    pub lovers: u32,
    pub not_his: f32,
    pub broken_marriages: u32,
    pub disowned: u32,
    /// Pits people keep food in, and the shares of all the food put by that are in them
    /// and in pots (see `pits`).
    pub storage_pits: u32,
    pub underground: f32,
    pub potted: f32,
    /// Shares of all fields under grain, tubers and pulses, and parcels struck by blight
    /// so far (see `crops`).
    pub crop_shares: [f32; crops::KINDS],
    pub blighted: u32,
    /// Share of what grows on all land that drought and a dim sun took this year,
    /// disasters so far and those they killed there and then, and how well people
    /// remember one, 0 to 1 (see `disasters`).
    pub drought: f32,
    pub disasters: u32,
    pub disaster_deaths: u32,
    pub eruptions: u32,
    pub tsunamis: u32,
    pub remembered: f32,
    /// People of each age, and the latest age any people lives in (see `eras`).
    pub by_era: [u32; eras::ERAS],
    pub latest_era: u32,
    /// Share of people with a roof over their heads, how well it shelters them, 0 to 1, and
    /// the houses of each make (see `homes`).
    pub housed: f32,
    pub roof: f32,
    pub houses: [u32; homes::MAKES],
    /// Share of all plots that ditches water, and of those on slopes that are terraced
    /// (see `earthworks`).
    pub watered: f32,
    pub terraced: f32,
    /// Who makes cheese, changes crops, plows deep and grows trees (see `better_farming`).
    pub farming: better_farming::Stock,
    /// Nomad peoples, how many they are, and their camps (see `nomads`).
    pub nomads: [u32; 3],
    /// Share of people dressed in cloth, and how many go in finery (see `cloth`).
    pub cloth: (f32, u32),
    /// Ships afloat, by hull (see `ships`).
    pub ships: [u32; ships::HULLS],
    /// Harbours, lighthouses, battles at sea and blockades (see `naval`).
    pub naval: crate::naval::Year,
    /// Peoples under written law and run by clerks, paved parcels and aqueducts (see `civic`).
    pub civic: civic::Stock,
    /// Libraries, treaties and scriptures (see `letters`).
    pub letters: letters::Stock,
    /// Composite bows, armor of metal, and peoples with cavalry and engines (see `arms`).
    pub arms: arms::Stock,
    /// Walls of stone, and towns shut in (see `sieges`).
    pub sieges: sieges::Stock,
    /// Active grain price caps now, decrees so far, and grain held back, sold on the sly or seized (see `pricefix`).
    pub price_caps: u32,
    /// What the well-off had spent by this year, and the horses they keep (see `patronage`).
    pub patronage: patronage::Year,
    /// What had been staked on others by this year (see `ventures`).
    pub ventures: ventures::Year,
    /// What had come over the sea and gone over it by this year (see `offmap`).
    pub offmap: offmap::Year,
    /// The copper that had gone there by this year (see `copper`).
    pub copper: copper::Year,
    /// How far apart prices were, and what people had been paid in by this year (see `worth`).
    pub worth: worth::Year,
    /// What people had been paid in besides food by this year, and what peoples pay in (see `money`).
    pub money: money::Year,
    /// Who digs and for whom, and who has the metal (see `ores`).
    pub ores: ores::Year,
    pub household: crate::household::Year,
    /// Whom people worship beside the god they hold first (see `pantheon`).
    pub pantheon: pantheon::Year,
    /// Priests from beyond the sea, and who worships what they brought (see `missions`).
    pub missions: missions::Year,
    pub heresies: heresies::Tally,
    /// Schools, and the physicians and jurists they taught (see `academies`).
    pub academies: crate::academies::Year,
    /// Tongues and faiths held by peoples with land, and how many grew out of others (see `speciation`).
    pub speciation: crate::speciation::Year,
    /// What gods there are, and who knows which (see `roles`).
    pub roles: crate::roles::Year,
    pub realms: crate::realms::Year,
    pub satraps: crate::satraps::Tally,
    /// Baths, arenas, forums and temples (see `publicworks`).
    pub public_works: publicworks::Year,
    pub price_decrees: u32,
    pub grain_held_back: f32,
    pub grain_sly: f32,
    pub grain_seized: f32,
    /// Fine things made and sold so far, the coin paid for them, and who has any now (see `luxury`).
    pub luxury: luxury::Stock,
    /// Bachelor adventurer expeditions (see `adventurers`).
    pub adventurers: crate::adventurers::Year,
    pub ravages: crate::ravages::Tally,
    pub banking: crate::banking::Tally,
    pub bards: crate::bards::Tally,
    pub hosts: crate::hosts::Tally,
    /// Soldiers kept all year round (see `armies`).
    pub armies: crate::armies::Year,
    /// Cases before each bench, appeals and the ruler's judges (see `courts`).
    pub courts: crate::courts::Year,
    /// Beasts and metal given to the gods, and those killed at rulers' funerals (see `sacrifice`).
    pub sacrifice: crate::sacrifice::Year,
    /// Oaths, ordeals and sanctuary, and how far peoples go by each way of deciding a case (see `procedure`).
    pub procedure: crate::procedure::Year,
    /// Newer kinds of case, the forms sentences take, and how far the law leans toward the rich (see `wrongs`).
    pub wrongs: crate::wrongs::Year,
    /// Misfortunes, accusations of witchcraft and what came of them (see `witchcraft`).
    pub witchcraft: crate::witchcraft::Year,
    /// What the living hold of the afterlife, and great tombs (see `afterlife`).
    pub afterlife: crate::afterlife::Year,
    /// Ascetics and their orders (see `ascetics`).
    pub ascetics: crate::ascetics::Year,
    /// Faiths that teach charity, and what was given for it (see `charity`).
    pub charity: crate::charity::Year,
    /// Omens read, plans put off and oracle shrines (see `omens`).
    pub omens: crate::omens::Year,
    /// Women among the rulers seated (see `descent`).
    pub descent: crate::descent::Year,
    /// Oaths standing, kept and broken (see `oaths`).
    pub oaths: crate::oaths::Year,
    /// Assemblies sitting, their citizens and those who went to war (see `citizens`).
    pub citizens: crate::citizens::Year,
    /// Colonies and their mother peoples (see `colonies`).
    pub colonies: crate::colonies::Year,
    /// Fleets of great waves and the towns they took (see `sea_peoples`).
    pub sea_peoples: crate::sea_peoples::Year,
    /// Who leads hosts, and how well (see `generals`).
    pub generals: crate::generals::Year,
    /// Officers at court, triumphs and honors for life (see `honors`).
    pub honors: crate::honors::Year,
    pub secession: crate::secession::Year,
    /// Those who meant to leave large peoples, so far (see `breakaway`).
    pub breakaway: crate::breakaway::Tally,
    /// How much land is wanted, and what lords ask for it (see `agrarian`).
    pub agrarian: crate::agrarian::Year,
    /// Demands for tribute out of the blue, and what came of them (see `submission`).
    pub submission: crate::submission::Year,
    pub socii: crate::socii::Year,
    /// How far peoples hold their rulers' right (see `legitimacy`).
    pub legitimacy: crate::legitimacy::Year,
    /// Bargains of power in force (see `alliances`).
    pub alliances: crate::alliances::Year,
    /// Risings of the commons (see `peasants`).
    pub peasants: crate::peasants::Year,
    /// Years without anybody whose word carries (see `breakdown`).
    pub breakdown: crate::breakdown::Year,
    /// Informants, and what came of what they told (see `spies`).
    pub spies: crate::spies::Year,
    /// How peoples pass on their land (see `inheritance`).
    pub inheritance: crate::inheritance::Year,
    /// Salt in the fields and ground lost (see `scars`).
    pub scars: crate::scars::Year,
    /// Newborns not raised and orphans taken in (see `families`).
    pub families: crate::families::Year,
    /// Farmers at the ruler's work (see `corvee`).
    pub corvee: crate::corvee::Year,
}

/// Ages counted apart for life expectancy: the first year, the next four, then five years at a time,
/// and all from 80 on.
pub const AGE_BANDS: usize = 18;

/// The band of someone this many months old, counted from conception.
pub fn age_band(age: u32) -> usize {
    let years = age.saturating_sub(ages::BIRTH) / 12;
    match years {
        0 => 0,
        1..=4 => 1,
        _ => (2 + (years as usize - 5) / 5).min(AGE_BANDS - 1),
    }
}

/// Life expectancy at birth from deaths and years lived by age, as demographers reckon it: what a
/// child born now would live if it died at each age as people did over the run.
pub fn life_table(deaths: &[u32; AGE_BANDS], years: &[f64; AGE_BANDS]) -> Option<f64> {
    let (mut alive, mut e0) = (1.0f64, 0.0);
    for b in 0..AGE_BANDS {
        let width = match b { 0 => 1.0, 1 => 4.0, _ => 5.0 };
        if years[b] <= 0.0 {
            return None;
        }
        let m = deaths[b] as f64 / years[b];
        if b == AGE_BANDS - 1 {
            return (m > 0.0).then(|| e0 + alive / m);
        }
        let q = (width * m / (1.0 + width * m / 2.0)).min(1.0);
        let next = alive * (1.0 - q);
        e0 += width * (alive + next) / 2.0;
        if next == 0.0 { return Some(e0); }
        alive = next;
    }
    Some(e0)
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub hosts: crate::hosts::Tally,
    pub deaths: [u32; DeathCause::COUNT],
    pub births: u32,
    /// Lifespans (months) of sims who died after being born.
    pub lifespan_total: u64,
    pub born_deaths: u32,
    /// Deaths of the born, and years lived by the born, by age (see `life_table`): for life
    /// expectancy that a growing or shrinking people doesn't skew.
    pub deaths_by_age: [u32; AGE_BANDS],
    pub years_by_age: [f64; AGE_BANDS],
    /// Claims for leadership by networks in a chiefless tribe.
    pub claims: u32,
    /// Claims nobody resisted: leadership by consent.
    pub claims_accepted: u32,
    /// Claims that beat a counter-coalition: leadership by force.
    pub claims_won: u32,
    /// Claims abandoned before fighting a stronger counter-coalition.
    pub claims_backed_down: u32,
    /// Chiefs succeeded by custom after leaving an heir.
    pub successions: u32,
    /// Chiefs whose death left no heir for the seat.
    pub lapses: u32,
    /// Months tribes spent without a chief.
    pub chiefless_months: u32,
    pub challenges: u32,
    /// Challenges won by the challenger, who then took the seat.
    pub successful_challenges: u32,
    /// Chiefs brought down by someone nobody follows, leaving the seat empty.
    pub depositions: u32,
    /// Food chiefs asked other networks for, what they got, and what they gave
    /// back to the hungry.
    pub tribute_asked: f32,
    pub tribute_paid: f32,
    pub relief: f32,
    /// Food parents gave starving children from their own reserves.
    pub fed_by_parents: f32,
    /// Orphans without relatives taken in by a patron or the chief.
    pub orphans_taken_in: u32,
    /// Hungry children whose parents asked a patron with food to spare, how
    /// many got some, single refusals, and the food given.
    pub appeals: u32,
    pub appeals_fed: u32,
    pub appeals_refused: u32,
    pub appeal_food: f32,
    /// Head-months of paying less than half of what was asked, out of all
    /// head-months under a chief.
    pub tribute_defied: u32,
    pub tribute_months: u32,
    /// Defiant heads the chief bought off, beat in a fight, or lost the seat to.
    pub defiant_bought_off: u32,
    pub defiant_beaten: u32,
    pub defiant_won: u32,
    /// Challenges for the seat the chief's people accepted without a fight.
    pub challenges_accepted: u32,
    /// Challenges by someone nobody rallied behind.
    pub lone_challenges: u32,
    pub lone_successes: u32,
    /// Allies who joined either side, summed over all challenges.
    pub allies_in_challenges: u32,
    /// Times a chief gave in to a faction and shared food equally for a while.
    pub concessions: u32,
    /// Times a chief moved customs towards a pressing network.
    pub custom_concessions: u32,
    /// Food lent from network stores, and lost to defaults.
    pub lent: f32,
    pub defaulted: f32,
    /// Adult-months and thefts, by how harshly the tribe punishes: mild, middling, harsh.
    pub adult_months: [u32; 3],
    pub thefts: [u32; 3],
    /// Thefts of food from a store, the food taken, and thefts of artifacts.
    pub food_thefts: u32,
    pub food_stolen: f32,
    /// Of those, grain from a household's granary.
    pub grain_thefts: u32,
    pub grain_stolen: f32,
    /// And crops cut in the field before the harvest.
    pub crop_thefts: u32,
    pub crops_stolen: f32,
    /// Attacks over a grudge inside a tribe and the lives they took, by how
    /// harshly the tribe punishes; and across tribes.
    pub attacks_at_home: [u32; 3],
    pub killings: [u32; 3],
    pub attacks_abroad: u32,
    pub killings_abroad: u32,
    /// Those attacks that were revenge for blood, and killings nobody was
    /// ever accused of.
    pub vengeance: u32,
    /// Families that moved camp, and that left the tribe, to get out of a feud.
    pub feud_moves: u32,
    pub feud_splits: u32,
    pub unsolved: u32,
    /// Adult-months in tribes without and with a chief.
    pub chief_months: [u64; 2],
    pub goods_thefts: u32,
    /// Thefts someone saw, and of those, the ones they kept quiet about.
    pub thefts_seen: u32,
    pub thefts_hushed_up: u32,
    /// Accusations, those against someone innocent, and who judged them.
    pub accusations: u32,
    pub false_accusations: u32,
    pub judged_by_patron: u32,
    pub judged_by_chief: u32,
    pub without_judge: u32,
    /// Times a stronger victim without a judge took back what they had lost.
    pub taken_back: u32,
    pub convictions: u32,
    pub wrongful_convictions: u32,
    /// Sentences beyond paying back, and the food paid back.
    pub beatings: u32,
    pub cast_out: u32,
    pub exiled: u32,
    pub executions: u32,
    pub wrongful_executions: u32,
    pub restitution: f32,
    /// Exiles another tribe took in, and those who died alone.
    pub exiles_taken_in: u32,
    pub exiles_lost: u32,
    /// Marriages that allied two factions.
    pub alliances_formed: u32,
    /// Factions that left to found their own tribe.
    pub splits: u32,
    /// Lieutenant-months: sub-network leaders, summed over the run.
    pub lieutenant_months: u32,
    /// Adults in those lieutenants' followings, summed over the run.
    pub lieutenant_followers: u32,
    /// Lieutenant-months with grievance above `network::RESTLESS_THRESHOLD`.
    pub restless_lieutenant_months: u32,
    /// Lieutenants who left for a rival network.
    pub lieutenant_defections: u32,
    /// Lieutenants who broke away as heads of their own network.
    pub lieutenant_breakaways: u32,
    /// Adults in lieutenants' followings carried along on either move.
    pub lieutenant_followers_moved: u32,
    /// Lieutenants who pressed their patron for food or customs.
    pub presses: u32,
    /// Presses where the patron gave in to the lieutenant's demands.
    pub presses_gave_in: u32,
    /// Presses where the patron bought off a dangerous lieutenant with food.
    pub presses_bought_off: u32,
    /// Presses where the patron refused and made the lieutenant angrier.
    pub presses_refused: u32,
    /// Lieutenants who tried to take over their patron.
    pub takeovers: u32,
    /// Takeovers decided without a fight because the patron's people were discontent.
    pub takeovers_accepted: u32,
    /// Takeovers won in a fight.
    pub takeovers_won: u32,
    /// Failed takeover challengers forgiven by their patron.
    pub takeovers_forgiven: u32,
    /// Failed takeover challengers thrown out of their network.
    pub takeovers_thrown_out: u32,
    /// Failed chief challengers forgiven by the chief.
    pub challenges_forgiven: u32,
    /// Failed chief challengers thrown out of the chief's network or the tribe.
    pub challenges_thrown_out: u32,
    /// New tribes founded by challengers thrown out at the chief level.
    pub exile_tribes: u32,
    /// Successions with a rival who had backing to the last.
    pub contested_successions: u32,
    /// New chiefs whom some refused, leaving to found a new tribe, and leaders
    /// and households from other networks drawn along with them.
    pub chiefs_refused: u32,
    pub drawn_away: u32,
    /// Failing bands that joined a neighbour, and their people.
    pub bands_joined: u32,
    pub joiners: u32,
    /// Exiles who went into the wild, and those who chose to go with them.
    pub cast_out_alone: u32,
    pub shared_exile: u32,
    /// Person-months lived as outcasts, and what became of them: lost to the
    /// wild, caught by whoever held the land, bands that met, people let in
    /// somewhere, of those at home, and bands that became a people.
    pub outcast_months: u32,
    pub lost_in_the_wild: u32,
    pub outcasts_caught: u32,
    pub bands_met: u32,
    pub outcasts_let_in: u32,
    pub outcasts_home: u32,
    pub outcasts_settled: u32,
    /// Thefts by more than one, those who took part, and the food they took.
    pub crew_jobs: u32,
    pub crew_hands: u32,
    pub crew_food: f32,
    /// Person-months spent in a crew, and members who took its leader for patron.
    pub crew_months: u32,
    pub crew_sworn: u32,
    /// Convicts who named their mates or kept quiet, and trials where the judge
    /// was one of the crew.
    pub crews_betrayed: u32,
    pub kept_silent: u32,
    pub looked_away: u32,
    /// Outcasts' thefts from the tribes: tried, caught, killed over it, food taken.
    pub prowls: u32,
    pub prowlers_caught: u32,
    pub prowlers_killed: u32,
    pub prowl_food: f32,
    /// People who ran off to live with outcasts.
    pub ran_off: u32,
    /// What bosses got up to.
    pub bosses: crate::bosses::Tally,
    pub crackdowns: crate::crackdown::Tally,
    pub turf: crate::turf::Tally,
    pub tribute: crate::tribute::Tally,
    pub specialists: crate::specialists::Tally,
    pub belief: crate::belief::Tally,
    pub pantheon: crate::pantheon::Tally,
    pub missions: crate::missions::Tally,
    pub heresies: heresies::Tally,
    pub academies: crate::academies::Tally,
    pub speciation: crate::speciation::Tally,
    pub spies: crate::spies::Tally,
    pub roles: crate::roles::Tally,
    pub writing: crate::writing::Tally,
    pub urban: crate::urban::Tally,
    pub warbands: crate::warbands::Tally,
    pub adventurers: crate::adventurers::Tally,
    pub bondage: crate::bondage::Tally,
    pub tongues: tongue::Tally,
    pub trade: trade::Tally,
    pub bandits: bandits::Tally,
    pub terrain: crate::terrain::Tally,
    pub guilds: guilds::Tally,
    pub mining: mining::Tally,
    pub steel: steel::Tally,
    /// What came of horses, and of rank by blood (see `herds`, `nobility`).
    pub nobility: nobility::Tally,
    /// Metal tools made, worn out and sold (see `tools`).
    pub tools: tools::Tally,
    /// Murders for gain, people carried off, vices and the slavers' trade.
    pub murder: murder::Tally,
    /// Kin who went together to avenge someone, and those who thought better of it.
    pub avengers: avengers::Tally,
    pub kidnap: kidnap::Tally,
    pub vice: vice::Tally,
    pub slavers: slavers::Tally,
    /// Tolls and smugglers, bands for hire, and thieves at court.
    pub tolls: tolls::Tally,
    pub mercenaries: mercenaries::Tally,
    pub court: court::Tally,
    /// What keepers did about rulers who would shut their houses (see `recourse`).
    pub recourse: recourse::Tally,
    pub taverns: taverns::Tally,
    pub brewing: brewing::Tally,
    pub patronage: patronage::Tally,
    pub ventures: ventures::Tally,
    pub offmap: offmap::Tally,
    pub copper: copper::Tally,
    pub worth: worth::Tally,
    pub money: money::Tally,
    pub ores: ores::Tally,
    pub household: crate::household::Tally,
    pub salvage: crate::salvage::Tally,
    pub public_works: publicworks::Tally,
    pub climate: climate::Tally,
    pub reputation: reputation::Tally,
    pub coin: coin::Tally,
    pub market: market::Tally,
    pub interest: interest::Tally,
    pub speculation: speculation::Tally,
    pub servants: servants::Tally,
    pub pricefix: pricefix::Tally,
    pub luxury: luxury::Tally,
    pub statecraft: statecraft::Tally,
    pub temple: temple_politics::Tally,
    pub polities: crate::polities::Tally,
    pub civil: crate::civil::Tally,
    pub realms: crate::realms::Tally,
    pub satraps: crate::satraps::Tally,
    pub crowns: crate::crowns::Tally,
    pub guards: crate::guards::Tally,
    /// Debtors who came to be owned (see `unfree`).
    pub owned_for_debt: u32,
    pub tenants: crate::tenants::Tally,
    pub levies: crate::levies::Tally,
    pub inheritance: crate::inheritance::Tally,
    pub families: crate::families::Tally,
    pub corvee: crate::corvee::Tally,
    pub armies: crate::armies::Tally,
    pub courts: crate::courts::Tally,
    pub procedure: crate::procedure::Tally,
    pub wrongs: crate::wrongs::Tally,
    pub sacrifice: crate::sacrifice::Tally,
    pub witchcraft: crate::witchcraft::Tally,
    pub afterlife: crate::afterlife::Tally,
    pub ascetics: crate::ascetics::Tally,
    pub charity: crate::charity::Tally,
    pub omens: crate::omens::Tally,
    pub descent: crate::descent::Tally,
    pub oaths: crate::oaths::Tally,
    pub citizens: crate::citizens::Tally,
    pub colonies: crate::colonies::Tally,
    pub sea_peoples: crate::sea_peoples::Tally,
    pub generals: crate::generals::Tally,
    pub honors: crate::honors::Tally,
    pub secession: crate::secession::Tally,
    pub breakaway: crate::breakaway::Tally,
    pub agrarian: crate::agrarian::Tally,
    pub submission: crate::submission::Tally,
    pub socii: crate::socii::Tally,
    pub legitimacy: crate::legitimacy::Tally,
    pub alliances: crate::alliances::Tally,
    pub peasants: crate::peasants::Tally,
    pub breakdown: crate::breakdown::Tally,
    pub manors: crate::manors::Tally,
    pub privy: crate::privy::Tally,
    pub demesne: crate::demesne::Tally,
    pub latifundia: crate::latifundia::Tally,
    pub companies: companies::Tally,
    pub piracy: piracy::Tally,
    pub naval: crate::naval::Tally,
    pub sieges: sieges::Tally,
    pub arms: arms::Tally,
    pub letters: letters::Tally,
    pub civic: civic::Tally,
    pub distinct: distinct::Tally,
    pub ships: ships::Tally,
    pub cloth: cloth::Tally,
    pub nomads: nomads::Tally,
    pub better_farming: better_farming::Tally,
    pub earthworks: earthworks::Tally,
    pub scars: crate::scars::Tally,
    pub homes: homes::Tally,
    pub eras: eras::Tally,
    pub disasters: disasters::Tally,
    pub crop_kinds: crops::Tally,
    pub pits: pits::Tally,
    pub affairs: affairs::Tally,
    pub lessons: lessons::Tally,
    pub imitation: imitation::Tally,
    pub physique: physique::Tally,
    pub digestion: digestion::Tally,
    pub tabs: tabs::Tally,
    pub dunning: dunning::Tally,
    /// Network-months of networks with at least two adults.
    pub network_months: u32,
    /// Networks that passed to the dead head's strongest client.
    pub inheritances: u32,
    /// Prestige granted for the free clients patrons kept, summed over the run.
    pub patron_prestige: f32,
    /// Deepest patronage chain in levels (a root with direct clients is 2).
    pub deepest_network: u32,
    /// Split-off bands that settled open land rather than carving up the old.
    pub migrations: u32,
    pub tribes_extinct: u32,
    pub expansions: u32,
    pub raids: u32,
    pub raids_won: u32,
    pub land_fights: u32,
    pub land_fights_won: u32,
    pub captives: u32,
    /// Of the captives, girls and women, and women married to a man of the war party.
    pub female_captives: u32,
    pub captive_wives: u32,
    /// Captives whose captor died: passed to an heir, or set free.
    pub captives_inherited: u32,
    pub captives_freed: u32,
    /// Captives bought back from their holders, and the food their rescuers paid.
    pub ransoms: u32,
    pub ransom_food: f32,
    pub loot: f32,
    pub conquests: u32,
    pub conquests_failed: u32,
    /// Men, women and children killed after a won raid; and at a conquest,
    /// how many were killed and how many spared.
    pub massacred: [u32; 3],
    pub conquest_killed: [u32; 3],
    pub conquest_spared: [u32; 3],
    /// Women of a conquered tribe taken as wives by the conquerors.
    pub conquest_wives: u32,
    /// Tribes a raid wiped out to the last member.
    pub tribes_wiped_out: u32,
    /// Attacks of any kind (raids, land fights, conquests), and the sum of
    /// the attacker-defender relatedness over them.
    pub attacks: u32,
    pub attack_relatedness: f32,
    /// Attacks on a tribe whose relatedness to the attacker exceeds 0.5.
    pub attacks_on_kin: u32,
    /// People about to be killed in a massacre or conquest who were spared by
    /// a close relative among the attackers.
    pub saved_by_kin: u32,
    /// Sims who moved to another tribe with their households, fleeing hunger.
    pub emigrants: u32,
    pub refused: u32,
    pub intermarriages: u32,
    /// Women who married as a co-wife, and the most wives any man has had at once.
    pub co_wives: u32,
    pub most_wives: u32,
    /// Sim-months spent tinkering, inventions per technique, and the year each was first invented.
    pub tinkering: u32,
    pub inventions: tech::PerTech<u32>,
    /// For each technique, its first invention: (year, inventor, tribe).
    pub first_invented: tech::PerTech<Option<(u32, String, String)>>,
    /// Techniques taught, by bond (see `tech::Bond`), and picked up by children from parents.
    pub taught: [u32; 4],
    pub child_learned: u32,
    /// Learned crafts that apprentices took over from a master.
    pub apprenticeships: u32,
    /// Techniques picked up by working a household's fields.
    pub field_learned: u32,
    /// Food foraged and harvested over the run, plots cleared and inherited,
    /// and the first tribe to sow a field, with the year.
    pub foraged: f64,
    /// Months camps have spent on poor and on rich land, moves made from each,
    /// and food left behind for want of hands to carry it.
    pub camp_months: [u32; 2],
    pub camp_moves: [u32; 2],
    pub left_behind: f64,
    /// Months of foraging time the adults have taken, and adult months.
    pub worked: f64,
    pub adult_turns: u64,
    /// Trips onto a neighbour's land, those let in, caught and killed, and
    /// food brought back.
    pub poach_trips: u32,
    pub let_in: u32,
    pub poachers_caught: u32,
    pub poachers_killed: u32,
    pub poached: f64,
    /// For tribes with much land per person and with little: person-months,
    /// food brought in, adults hungry and adult-months, and wild food left.
    pub by_land: [[f64; 5]; 2],
    /// Share of their time adults had free after foraging and farming, and how
    /// much went into heavy war crafting and training for war (overall, and for
    /// farmers vs foragers).
    pub free_time: f64,
    pub craft_time: f64,
    pub train_time: f64,
    pub farmer_turns: u64,
    pub farmer_free: f64,
    pub farmer_craft: f64,
    pub farmer_train: f64,
    pub farmer_fort: f64,
    pub farmer_heavy: u64,
    pub forager_turns: u64,
    pub forager_free: f64,
    pub forager_craft: f64,
    pub forager_train: f64,
    pub forager_fort: f64,
    pub forager_heavy: u64,
    /// Work-months spent on camp palisades, and battles where defenders had a
    /// half-built or better palisade and won.
    pub fort_time: f64,
    pub fort_battles: u32,
    pub fort_defender_wins: u32,
    /// Heavy war gear completed over the run: shields, armor, bronze and iron weapons.
    pub heavy_built: [u32; 4],
    /// Land fights and conquests where one side farmed more: [more_farming_won, less_farming_won].
    pub farm_war: [u32; 2],
    /// All battles (raids, land fights, conquests) where farmer share differed by >= 20%:
    /// [more_farming_won, less_farming_won].
    pub farm_battles: [u32; 2],
    /// Equal-numbered combat power sum in those battles: [more_farming_avg_power, less_farming_avg_power].
    pub farm_power: [f64; 2],
    /// Parcels won in fights and tribes conquered, by whether the losers were
    /// the more restrained.
    pub from_restrained: u32,
    pub from_unrestrained: u32,
    /// Times a camp split, and times one joined another.
    pub camp_partings: u32,
    /// Households that left a farming camp to herd on poorer ground, and parcels their people took for them.
    pub herders_parted: u32,
    pub herders_claimed: u32,
    pub camp_joinings: u32,
    /// Months in which a camp stayed only for its dead; food that went into
    /// graves; parcels taken from people with a claim to them, and won back.
    pub stayed_by_graves: u32,
    pub grave_goods: f64,
    pub homeland_lost: u32,
    pub homeland_won: u32,
    /// Judgments a camp head defied, defiance beaten down, and camps that left.
    pub judgments_defied: u32,
    pub defiance_crushed: u32,
    pub camps_left: u32,
    /// Controlled burns set, and of those the ones that escaped to a neighbour.
    pub fires_set: u32,
    pub fires_escaped: u32,
    /// Food taken from each wild source, and wild grain stored.
    pub wild_food: [f64; wild::SOURCES],
    pub wild_grain: f64,
    pub crops: f64,
    /// Grain sown, and times someone was given better seed.
    pub seed_sown: f64,
    pub seed_gifts: u32,
    /// Animals slaughtered and lost for want of pasture, and the meat and milk, by kind.
    pub slaughtered: [f64; herds::SPECIES],
    pub starved_animals: [f64; herds::SPECIES],
    pub meat: [f64; herds::SPECIES],
    pub milk: [f64; herds::SPECIES],
    /// The part of that milk that only those who can drink it fresh got.
    pub fresh_milk: f64,
    /// Time spent on each kind of work, and that times the skill of who did it.
    /// Plots households had at sowing time, over the years, and how many of them they gave up for better
    /// ground elsewhere: without dung, and with it.
    pub plots_planned: [u32; 2],
    pub plots_moved: [u32; 2],
    pub practice: [(f64, f64); crate::skills::COUNT],
    /// Times a healer from outside the household was paid.
    pub healers_paid: u32,
    /// Crops that dung added, and garments' worth of wool shorn.
    pub manured: f64,
    pub wool: f64,
    pub woollens: u32,
    /// Herds started by taming wild animals or with a gift, and those that
    /// passed to an heir; and the first tribe to keep one, with the year.
    pub herds_tamed: u32,
    pub herds_given: u32,
    pub herds_inherited: u32,
    /// Animals stolen from their own people, and driven off in raids, with how
    /// many raids brought some home.
    pub animal_thefts: u32,
    /// How people fared by how they got their food (see `diet`).
    pub ways: [diet::Way; diet::ROWS],
    pub animals_stolen: f32,
    pub animals_raided: [f64; herds::SPECIES],
    pub herd_raids: u32,
    /// Months spent by camps that only forage, have a few fields, get over half
    /// their food from fields, or have more than a month of meat on the hoof,
    /// and how often they moved.
    pub camp_kinds: [(u32, u32); 4],
    pub first_herd: Option<(u32, String)>,
    pub plots_cleared: u32,
    pub plots_inherited: u32,
    pub first_farm: Option<(u32, String)>,
    /// Artifacts made over the run, and units worn out with use.
    pub goods_built: u32,
    pub goods_worn: u32,
    /// Artifact units carried off in successful raids.
    pub goods_looted: u32,
    /// Artifact units passed to an estate heir or kin at death.
    pub goods_inherited: u32,
    /// Artifacts commissioned from craftsmen, and food paid to them in wages.
    pub commissions: u32,
    pub commission_wages: f32,
    /// Heavy war artifacts commissioned by patrons for themselves and for
    /// clients, and food paid from patrons' stores for them.
    pub heavy_commissions: [u32; 2],
    pub heavy_commission_food: f32,
    /// Gift partnerships formed across tribes, broken by a refusal to help,
    /// and the times (and food) a partner fed someone hungry.
    pub gift_partnerships: u32,
    pub gift_partnerships_broken: u32,
    /// Of the pacts, those kept with kin left behind; of the help, that given by a partner who owed the asker.
    pub kin_partnerships: u32,
    pub famine_help_returned: u32,
    pub famine_help: u32,
    pub famine_food: f32,
    /// Food given times the distance it travelled, in parcels.
    pub famine_distance: f32,
    /// Completed reign lengths in months.
    pub reigns: Vec<u32>,
    /// Tribe-months under each policy.
    pub policy_months: [u32; Policy::COUNT],
    pub yearly: Vec<YearSnapshot>,
}

/// What a founding tribe was like at the start.
#[derive(Clone, Debug)]
pub struct Founder {
    pub name: String,
    pub family: &'static str,
    pub customs: culture::Customs,
    pub trait_means: [f32; Trait::COUNT],
    /// The same for traits outside the genome.
    pub gene_means: [f32; Gene::COUNT],
}

/// What sort of moment a chronicle event records, for filtering the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChronicleKind {
    Leadership,
    /// Killings, executions and exile inside a tribe.
    Blood,
    /// Vendettas, and how they ended.
    Feud,
    /// Inventions and other firsts.
    Discovery,
    /// Tribes founded, split and ended.
    Tribe,
    War,
    /// Epidemics, blight and disasters.
    Sickness,
    /// What someone running the world did to it (see `god`).
    God,
}

impl ChronicleKind {
    pub fn name(self) -> &'static str {
        match self {
            ChronicleKind::Leadership => "Chiefs",
            ChronicleKind::Blood => "Killings",
            ChronicleKind::Feud => "Feuds",
            ChronicleKind::Discovery => "Discoveries",
            ChronicleKind::Tribe => "Peoples",
            ChronicleKind::War => "War",
            ChronicleKind::Sickness => "Sickness",
            ChronicleKind::God => "Acts of god",
        }
    }
}

/// What a tribe attacks another for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aim {
    Raid,
    Land,
    Conquest,
}

/// Where a battle was fought, for the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Battle {
    pub aim: Aim,
    /// The parcel the attackers set out from, and the one they fell on.
    pub from: usize,
    pub at: usize,
    pub against: u32,
    pub won: bool,
}

/// One notable moment of the run.
#[derive(Clone, Debug)]
pub struct ChronicleEvent {
    pub month: u32,
    pub kind: ChronicleKind,
    /// How much it matters: 3 shaped the world, 2 a tribe, 1 a
    /// family, and 0 is only counted.
    pub rank: u8,
    /// The tribe it belongs to.
    pub tribe: u32,
    /// What happened. People and tribes appear as `{p12}` and `{t3}` (see
    /// `person` and `people`), never by name: many share one.
    pub text: String,
    /// Those who fell, when a fight cost several lives.
    pub fallen: Vec<SimId>,
    /// The feud it was part of (an index into `World::feuds`).
    pub feud: Option<usize>,
    /// The battle it tells of, if it is known where that was.
    pub battle: Option<Battle>,
}

/// How a chronicle text refers to someone, and to a tribe.
pub fn person(id: SimId) -> String {
    format!("{{p{id}}}")
}

pub fn people(tribe: u32) -> String {
    format!("{{t{tribe}}}")
}

#[derive(Clone, Copy, Debug)]
pub enum Ending {
    DiedOut,
    /// Conquered by this tribe: its land and any survivors taken over.
    Conquered(u32),
    /// Too few to go on, they joined this tribe.
    Joined(u32),
    /// Killed to the last member in a raid by this tribe.
    WipedOut(u32),
}

/// One tribe in the family tree of every tribe that ever lived.
#[derive(Clone, Debug)]
pub struct Branch {
    pub id: u32,
    pub name: String,
    pub parent: Option<u32>,
    /// The founding tribe it descends from (an index into `World::founders`).
    pub root: usize,
    pub founded: u32,
    pub founders: usize,
    /// Peak population.
    pub peak: usize,
    /// When it ended (month), and how.
    pub ended: Option<(u32, Ending)>,
    /// People at the end of each year it lived through, from its first.
    pub history: Vec<u32>,
}

pub struct World {
    pub cfg: Config,
    pub seed: u64,
    pub rng: ChaCha8Rng,
    /// Draws for the restraint custom, kept apart from the rest.
    pub restraint_rng: ChaCha8Rng,
    /// Draws for taming and herding, so that a run is the same with and
    /// without them until someone invents it.
    pub herd_rng: ChaCha8Rng,
    /// Draws for taking people on as specialists, kept apart in the same way.
    pub specialist_rng: ChaCha8Rng,
    /// Draws for the taste for rich food, kept apart in the same way.
    pub diet_rng: ChaCha8Rng,
    /// And for views on the dead.
    pub ancestor_rng: ChaCha8Rng,
    /// And for everything about faiths.
    pub belief_rng: ChaCha8Rng,
    /// And for writing, and quarrels over land.
    pub writing_rng: ChaCha8Rng,
    /// And for working out how to keep settlements clean.
    pub urban_rng: ChaCha8Rng,
    /// And for working out the advanced techniques.
    pub advanced_rng: ChaCha8Rng,
    /// And for everything warbands decide among themselves.
    pub warband_rng: ChaCha8Rng,
    /// And for who is bound, sold, freed or runs away.
    pub bondage_rng: ChaCha8Rng,
    /// And for who is taken on as an apprentice, and what comes of it.
    pub caste_rng: ChaCha8Rng,
    /// And for everything about who speaks what.
    pub tongue_rng: ChaCha8Rng,
    /// And for barter, roads and those who lie in wait along them.
    pub trade_rng: ChaCha8Rng,
    /// And for the lie of the land.
    pub terrain_rng: ChaCha8Rng,
    /// And for working out coins, and everything guilds and merchants decide.
    pub guild_rng: ChaCha8Rng,
    /// And for what lies in the ground, who learns to use it, and who dies getting it out.
    pub mining_rng: ChaCha8Rng,
    /// And for whoever tames, rides, trades and fights with horses.
    pub horses_rng: ChaCha8Rng,
    /// And for views on rank, and everything noble houses do.
    pub nobility_rng: ChaCha8Rng,
    /// And for which of the small are lost.
    pub lifetimes_rng: ChaCha8Rng,
    /// And for what rulers give to nobles and take back.
    pub manors_rng: ChaCha8Rng,
    /// And for the hunt for whoever kills a ruler, and rulers who go in time.
    pub guards_rng: ChaCha8Rng,
    /// And for who gets metal tools, and when they wear out or are carried off.
    pub tools_rng: ChaCha8Rng,
    /// And for murders, kidnappings, games and what else goes on after dark.
    pub vice_rng: ChaCha8Rng,
    /// Founding lines that have met across a strait.
    met_at_sea: Vec<(usize, usize)>,
    /// Where people met to barter this month, the stretches of road that were
    /// travelled, and who met whom on those journeys.
    pub markets: Vec<trade::Market>,
    pub recent_routes: Vec<trade::RouteSegment>,
    /// What has been written down and where, and the peace that peoples have sworn (see
    /// `letters`).
    pub libraries: Vec<letters::Library>,
    /// Towns that a host has sat down in front of (see `sieges`).
    pub sieges: Vec<sieges::Siege>,
    /// Who was taken at sea this month, and when a people last took to it (see `piracy`).
    pub prisoners: Vec<piracy::Prisoner>,
    pub last_wave: Option<u32>,
    /// Warbands in the pay of another people (see `companies`).
    pub companies: Vec<companies::Company>,
    /// Marriages and hostages between ruling families, and leagues of peoples (see `statecraft`).
    pub ties: Vec<statecraft::Tie>,
    pub alliances: Vec<statecraft::Alliance>,
    /// What is said of whom, and where (see `reputation`).
    pub names: std::collections::BTreeMap<reputation::Who, reputation::Name>,
    pub treaties: Vec<letters::Treaty>,
    /// Every ship afloat or on the stocks, and which coasts lie open to each other over the
    /// sea (see `ships`). Empty where there are none to build.
    pub ships: Vec<ships::Ship>,
    pub(crate) lanes: Vec<Vec<(usize, u8)>>,
    pub trade_contacts: Vec<(SimId, SimId)>,
    /// Tolls and ambushes of the past year, oldest first.
    pub recent_ambushes: Vec<bandits::AmbushEvent>,
    /// How each tongue was last spoken by a people of its own: the families,
    /// then any that grew out of them (see `speciation`).
    pub dialects: Vec<Option<Language>>,
    /// Everyone who is bound, in the order it happened to them.
    pub bound: Vec<SimId>,
    pub(crate) holdings: bondage::Holdings,
    /// Land that has just passed to an heir, until it is settled whether anyone
    /// contests it.
    pub estates: Vec<writing::Estate>,
    /// Who works whose land (see `tenants`).
    pub leases: Vec<crate::tenants::Lease>,
    /// Families whose dues belong to a noble, and what households had of others (see `manors`).
    pub fiefs: Vec<crate::manors::Fief>,
    pub livings: std::collections::BTreeMap<SimId, crate::manors::Living>,
    /// How much of a ruler's coin is their own, and what empty seats have, by tribe (see `privy`).
    pub purses: std::collections::BTreeMap<SimId, f32>,
    pub vaults: std::collections::BTreeMap<u32, crate::privy::Vault>,
    /// What is known of each noble house, by its place in `noble_houses` (see `demesne`).
    pub house_books: std::collections::BTreeMap<u32, crate::demesne::Book>,
    /// Households left without land by the great, and since when (see `latifundia`).
    pub displaced: std::collections::BTreeMap<SimId, u32>,
    /// Farmers who are out with a host, and until when (see `levies`).
    pub levied: std::collections::BTreeMap<SimId, u32>,
    /// How each people passes on its land, by tribe id (see `inheritance`).
    pub heirship: std::collections::BTreeMap<u32, crate::inheritance::Custom>,
    pub heirship_rng: ChaCha8Rng,
    /// Who will not fight for a woman where power goes through fathers (see `descent`).
    pub descent_rng: ChaCha8Rng,
    /// Soldiers kept all year round, by the people they serve (see `armies`).
    pub armies: Vec<crate::armies::Army>,
    pub armies_rng: ChaCha8Rng,
    /// Who has led a host and how well, and whom each ruler gives the command to (see `generals`).
    pub generals: crate::generals::Generals,
    pub generals_rng: ChaCha8Rng,
    /// Who sits at court beside each ruler, and who was given what (see `honors`).
    pub honors: crate::honors::State,
    pub honors_rng: ChaCha8Rng,
    pub secession_rng: ChaCha8Rng,
    /// Whether a ruler lets people leave, and whether they dare to go all the same (see `breakaway`).
    pub breakaway_rng: ChaCha8Rng,
    /// How much each people wants for land (see `agrarian`).
    pub agrarian: crate::agrarian::State,
    pub agrarian_rng: ChaCha8Rng,
    /// Who demanded tribute of whom, and what still waits for an answer (see `submission`).
    pub submission: crate::submission::State,
    pub socii_rng: ChaCha8Rng,
    pub submission_rng: ChaCha8Rng,
    /// How far each people holds its ruler's right, by tribe id (see `legitimacy`).
    pub rights: std::collections::BTreeMap<u32, crate::legitimacy::Right>,
    pub legitimacy_rng: ChaCha8Rng,
    /// Bargains between rulers and the temple, houses and guilds, and among those against the ruler (see `alliances`).
    pub pacts: Vec<crate::alliances::Pact>,
    pub alliances_rng: ChaCha8Rng,
    /// Commoners risen against their lords, and what stays after (see `peasants`).
    pub risings: Vec<crate::peasants::Rising>,
    pub peasants: crate::peasants::Books,
    pub peasants_rng: ChaCha8Rng,
    /// Peoples in which nobody's word carries (see `breakdown`).
    pub breakdowns: Vec<crate::breakdown::Breakdown>,
    pub breakdown_rng: ChaCha8Rng,
    /// Which households of a farming camp go off to herd on poorer ground (see `camp::herders_part`).
    pub herders_rng: ChaCha8Rng,
    pub families_rng: ChaCha8Rng,
    /// Orphans taken in, and who took them in (see `families`).
    pub adopted: std::collections::BTreeMap<SimId, SimId>,
    /// Who sits in judgement among each people (see `courts`).
    pub courts: std::collections::BTreeMap<u32, crate::courts::Court>,
    pub courts_rng: ChaCha8Rng,
    /// Each people's way of deciding a case, and what its ruler holds against its temple (see `procedure`).
    pub procedure: crate::procedure::State,
    pub procedure_rng: ChaCha8Rng,
    /// How each people punishes wrongs (see `wrongs`).
    pub wrongs: crate::wrongs::State,
    pub wrongs_rng: ChaCha8Rng,
    /// Hoards of offerings, and the funerals at which people followed a ruler (see `sacrifice`).
    pub sacrifice: crate::sacrifice::State,
    pub sacrifice_rng: ChaCha8Rng,
    /// Misfortunes not yet blamed on anyone, and how frightened each people is (see `witchcraft`).
    pub witchcraft: crate::witchcraft::State,
    pub witchcraft_rng: ChaCha8Rng,
    /// What each faith holds of the afterlife, and rulers' tombs (see `afterlife`).
    pub afterlife: crate::afterlife::State,
    pub afterlife_rng: ChaCha8Rng,
    /// Ascetics, their orders and how far each faith prizes the life (see `ascetics`).
    pub ascetics: crate::ascetics::State,
    pub ascetics_rng: ChaCha8Rng,
    /// Faiths that teach charity (see `charity`).
    pub charity: crate::charity::State,
    pub charity_rng: ChaCha8Rng,
    /// Temples known for their answers, and how much heart each people goes to war with (see `omens`).
    pub omens: crate::omens::State,
    pub omens_rng: ChaCha8Rng,
    /// Who has sworn to which ruler (see `oaths`).
    pub oaths: crate::oaths::State,
    pub oaths_rng: ChaCha8Rng,
    /// The citizens of each people, and who has served as magistrate (see `citizens`).
    pub citizens: crate::citizens::State,
    pub citizens_rng: ChaCha8Rng,
    /// Peoples that went over the sea and their mother peoples (see `colonies`).
    pub colonies: crate::colonies::State,
    pub colonies_rng: ChaCha8Rng,
    /// Those a great wave has ashore (see `sea_peoples`).
    pub sea_peoples: crate::sea_peoples::State,
    pub sea_peoples_rng: ChaCha8Rng,
    pub corvee_rng: ChaCha8Rng,
    /// Farmers called up to the ruler's work (see `corvee`).
    pub corvee: crate::corvee::Corvee,
    /// Every faith there has been. Faith `n` is at `n - 1`.
    pub faiths: Vec<belief::FaithInfo>,
    /// Until which month those of a faith remember that a tribe defiled what they
    /// hold sacred, by faith and tribe.
    pub holy_wrath: std::collections::BTreeMap<(u32, u32), u32>,
    /// Draws for sickness, likewise; every sickness that has passed between
    /// people, and each time one went around.
    pub disease_rng: ChaCha8Rng,
    /// Draws for who can drink milk, likewise.
    pub lactase_rng: ChaCha8Rng,
    /// Draws for what climate people are made for, and for endurance and thrift.
    pub climate_rng: ChaCha8Rng,
    /// Who cheats, who finds out and what comes of it (see `reputation`).
    pub reputation_rng: ChaCha8Rng,
    /// Who buys grain to sell dear, their hunches, and who breaks their granaries open (see `speculation`).
    pub speculation_rng: ChaCha8Rng,
    /// Whom a household takes on, and when it buys for the house (see `servants`).
    pub servants_rng: ChaCha8Rng,
    /// Who serves whom (see `servants`).
    pub servants: servants::Book,
    /// Who comes along to avenge someone, and how it goes (see `avengers`).
    pub feud_rng: ChaCha8Rng,
    /// Who asks their neighbours for a loan, and whether a judge hears those who lent it (see `interest`).
    pub interest_rng: ChaCha8Rng,
    /// Who rules how, and who swears what to whom (see `statecraft`).
    pub statecraft_rng: ChaCha8Rng,
    /// Who gives to the temple, who quarrels with it and what rulers do about it (see `temple_politics`).
    pub temple_rng: ChaCha8Rng,
    /// When a people comes to fill its seat in a new way (see `polities`).
    pub polities_rng: ChaCha8Rng,
    /// Who takes which side when a people is at war with itself, and how that goes (see `civil`).
    pub civil_rng: ChaCha8Rng,
    /// Those who say a seat is theirs, in the order they came to.
    pub claimants: Vec<crate::civil::Claimant>,
    /// Random ambition drawn for each person when `cfg.random_ambition` is set.
    pub ambition_rng: ChaCha8Rng,
    /// Draws for who comes upon food left on the ground, and what comes of it.
    pub salvage_rng: ChaCha8Rng,
    /// Food nobody looks after, by parcel (see `salvage`).
    pub(crate) abandoned_granaries: std::collections::BTreeMap<usize, crate::salvage::AbandonedGranary>,
    /// And for which deeds are remembered in a name, the names, and what is counted towards them
    /// (see `epithets`).
    pub epithets_rng: ChaCha8Rng,
    pub epithets: std::collections::BTreeMap<SimId, crate::epithets::EpithetEntry>,
    pub epithet_tallies: std::collections::BTreeMap<SimId, crate::epithets::Tally>,
    /// Draws for bachelor adventurers (see `adventurers`).
    pub adventurers_rng: ChaCha8Rng,
    pub adventurers: crate::adventurers::State,
    pub ravages: crate::ravages::State,
    pub(crate) hosts_rng: ChaCha8Rng,
    pub ravages_rng: ChaCha8Rng,
    /// The commands this world was given, and the draws its acts of god take (see `god`).
    pub god: crate::god::Hand,
    /// The god someone plays, if anyone does (see `godhood`).
    pub godhood: Option<crate::godhood::Godhood>,
    pub(crate) god_rng: ChaCha8Rng,
    /// The life someone lives here, if anyone does (see `living`), and its own numbers.
    pub living: Option<crate::living::Living>,
    pub(crate) living_rng: ChaCha8Rng,
    pub banking: crate::banking::State,
    pub banking_rng: ChaCha8Rng,
    /// Who sells what they hear, and to whom (see `spies`).
    pub spies: crate::spies::State,
    pub spies_rng: ChaCha8Rng,
    pub bards: crate::bards::State,
    pub bards_rng: ChaCha8Rng,
    pub realms_rng: ChaCha8Rng,
    /// Draws for what governors do with their posts (see `satraps`).
    pub satraps_rng: ChaCha8Rng,
    /// Warnings, gifts, hearings and whatever else comes between a ruler and a house (see `recourse`).
    pub recourse_rng: ChaCha8Rng,
    pub recourse: recourse::State,
    /// Who takes a company into their pay, and what it does without (see `companies`).
    pub companies_rng: ChaCha8Rng,
    /// Who meets pirates, and which people takes to the sea (see `piracy`).
    pub piracy_rng: ChaCha8Rng,
    /// Who builds harbours, and which fleets meet at sea (see `naval`).
    pub naval_rng: ChaCha8Rng,
    pub naval: crate::naval::State,
    /// How sieges go (see `sieges`).
    pub sieges_rng: ChaCha8Rng,
    /// Who works out better ways to fight (see `arms`).
    pub arms_rng: ChaCha8Rng,
    /// What people write down, and what becomes of it (see `letters`).
    pub letters_rng: ChaCha8Rng,
    /// Who has the law written down, and who works out what towns are built with (see `civic`).
    pub civic_rng: ChaCha8Rng,
    /// What bent people are born with, and what peoples make a point of (see `distinct`).
    pub distinct_rng: ChaCha8Rng,
    /// What comes of ships, on the stocks and at sea (see `ships`).
    pub ships_rng: ChaCha8Rng,
    /// Who works out weaving and dyeing (see `cloth`).
    pub cloth_rng: ChaCha8Rng,
    /// Cheese, orchards and what else makes for better farming (see `better_farming`).
    pub better_farming_rng: ChaCha8Rng,
    /// Houses: who builds, who moves in, and what burns (see `homes`).
    pub homes_rng: ChaCha8Rng,
    /// Draws for disasters.
    pub disasters_rng: ChaCha8Rng,
    /// Droughts and what else hangs over the world, or struck lately.
    pub skies: disasters::Skies,
    /// Draws for what is sown, and for blight.
    pub crops_rng: ChaCha8Rng,
    /// Where blight is, or was this season.
    pub blights: Vec<crops::Blight>,
    /// Draws for what becomes of food in the ground.
    pub pits_rng: ChaCha8Rng,
    /// Draws for fidelity, affairs, and what comes of them.
    pub affairs_rng: ChaCha8Rng,
    /// Draws for how far people go along with others.
    pub imitation_rng: ChaCha8Rng,
    pub physique_rng: ChaCha8Rng,
    /// Draws for how people take starch and beer.
    pub digestion_rng: ChaCha8Rng,
    /// Draws for grain price decrees, sly sales and seizures (see `pricefix`).
    pub pricefix_rng: ChaCha8Rng,
    /// Where fine things are to be found, and who goes looking for them (see `luxury`).
    pub luxury_rng: ChaCha8Rng,
    /// Draws for how the well-off spend, and what they are remembered for.
    pub patronage_rng: ChaCha8Rng,
    pub patronage: patronage::State,
    pub ventures_rng: ChaCha8Rng,
    pub ventures: ventures::State,
    /// The world beyond the sea, and its own random numbers (see `offmap`).
    pub offmap_rng: ChaCha8Rng,
    pub offmap: offmap::State,
    /// What people know of those who come for copper (see `copper`).
    pub copper: copper::State,
    /// What the great had built for everybody.
    pub public_works_rng: ChaCha8Rng,
    /// Which cults the peoples of the eastern Mediterranean take up (see `levant`).
    pub levant_rng: ChaCha8Rng,
    /// Whom people take up beside the god they hold first, and what is on the way to become one (see `pantheon`).
    pub pantheon_rng: ChaCha8Rng,
    pub pantheon: pantheon::State,
    /// Priests who came over the sea, and how they fare (see `missions`).
    pub missions_rng: ChaCha8Rng,
    pub missions: missions::State,
    pub heresies_rng: ChaCha8Rng,
    pub heresies: heresies::State,
    /// Schools in towns, and who was taught at one (see `academies`).
    pub academies_rng: ChaCha8Rng,
    pub academies: crate::academies::State,
    /// Who has drifted how far from others of their tongue and faith (see `speciation`).
    pub speciation_rng: ChaCha8Rng,
    pub speciation: crate::speciation::State,
    /// What gods are for, and how they are related (see `roles`).
    pub roles_rng: ChaCha8Rng,
    /// Draws for rulers who strike off debts and give land away (see `latifundia`).
    pub latifundia_rng: ChaCha8Rng,
    /// How each founding people shares food.
    pub household_rng: ChaCha8Rng,
    pub roles: crate::roles::State,
    pub public_works: publicworks::State,
    pub strains: Vec<disease::Strain>,
    pub outbreaks: Vec<disease::Outbreak>,
    /// Everyone there has ever been. This and what tribes, land, crews and warbands there are
    /// count their changes, for what is worked out from them (see `kept`).
    pub sims: Watched<Vec<Sim>>,
    /// The tribe being stepped. Stages operate on it; between steps it is an
    /// empty placeholder and every tribe lives in `tribes`.
    pub tribe: Watched<Tribe>,
    pub tribes: Watched<Vec<Tribe>>,
    pub land: Watched<Land>,
    /// Relations between pairs of tribes (by id, smaller first): -1 hostile to +1 friendly.
    pub relations: HashMap<(u32, u32), f32>,
    /// Tribes founded this month, added once every tribe has been stepped.
    pub new_tribes: Vec<Tribe>,
    pub next_tribe_id: u32,
    /// People a chief drove out this month, with their old tribe's id.
    pub exiles: Vec<(SimId, u32)>,
    /// Specialists let go this month who may find a place in another tribe,
    /// with the tribe they were let go in and what they did there.
    pub(crate) seeking_work: Vec<(u32, SimId, specialists::Role)>,
    /// Every tribe ever founded, in order of founding.
    pub lineage: Vec<Branch>,
    /// Bands of outcasts, by the people that drove them out.
    pub strays: std::collections::HashMap<u32, u32>,
    /// Every thieving crew there has been.
    pub crews: Watched<Vec<crate::crews::Crew>>,
    /// Every warband there has been.
    pub warbands: Watched<Vec<crate::warbands::Warband>>,
    /// Every guild, order and merchant house there has been.
    pub guilds: Vec<guilds::Guild>,
    /// Months in a row each craft guild has been where none could last (see `settled`).
    pub thin_guilds: std::collections::BTreeMap<usize, u16>,
    /// People held for a ransom right now.
    pub hostages: Vec<kidnap::Hostage>,
    /// Every gaming house and tavern there has been.
    pub houses: Vec<vice::House>,
    /// About what each tribe's chief took in tolls over the last year, and what those
    /// at court have had of a chief without anyone knowing.
    pub toll_takings: std::collections::BTreeMap<u32, f32>,
    pub skimmed: std::collections::BTreeMap<SimId, court::Skim>,
    /// When each tribe last had a feast (see `brewing`), and what people owe those who
    /// keep taverns (see `tabs`).
    pub feasts: std::collections::BTreeMap<u32, u32>,
    pub tabs: Vec<tabs::Tab>,
    pub(crate) food_loans: std::collections::BTreeMap<SimId, std::collections::BTreeMap<SimId, f32>>,
    /// Every noble house there has been.
    pub noble_houses: Vec<nobility::NobleHouse>,
    /// What things go for at each market, next to what they usually do.
    pub prices: std::collections::BTreeMap<usize, trade::Prices>,
    /// What each kind of thing goes for at each market, and the market each camp goes by (see `market`).
    pub rates: std::collections::BTreeMap<usize, market::Rates>,
    pub market_of: std::collections::BTreeMap<usize, usize>,
    /// What loans cost at each market, and who owes a neighbour what (see `interest`).
    pub credit: interest::Book,
    /// Grain bought to sell when it is dear, and what grain has gone for at each market (see `speculation`).
    pub hoards: Vec<speculation::Hoard>,
    pub grain_past: std::collections::BTreeMap<usize, speculation::Past>,
    /// Standing grain price caps, by tribe id (see `pricefix`).
    pub price_caps: std::collections::BTreeMap<u32, pricefix::Decree>,
    /// Where fine things come from, and who has any (see `luxury`).
    pub treasures: luxury::Treasures,
    /// Starvation deaths this month by tribe id, cleared at the end of each month (see `pricefix`).
    pub(crate) starved_this_month: std::collections::BTreeMap<u32, u32>,
    /// The founding tribes, and the year two of their lines first shared a border.
    pub founders: Vec<Founder>,
    pub first_contact: Option<u32>,
    pub month: u32,
    pub stats: Stats,
    /// Notable events of the run, in the order they happened (see `report::write_chronicle`).
    pub chronicle: Vec<ChronicleEvent>,
    /// Blood feuds, in the order they began (see `violence`), and the one being
    /// fought right now, with the side that struck.
    pub feuds: Vec<violence::Feud>,
    pub feud_now: Option<(usize, usize)>,
    /// How many who came for them over blood each has killed.
    pub felled: std::collections::BTreeMap<SimId, u32>,
    /// Every reign: the tribe, the chief, and the months it began and ended.
    pub reigns: Vec<(u32, SimId, u32, Option<u32>)>,
    /// Who held each parcel at the end of each year.
    pub borders: Vec<Vec<u32>>,
    /// (tribe, technique) pairs already chronicled as that tribe's first invention.
    invented_by_tribe: std::collections::HashSet<(u32, usize)>,
    /// Tribes whose first controlled burn has been chronicled.
    burned_by_tribe: std::collections::HashSet<u32>,
    /// Tribes whose first village and first town have been chronicled.
    settled_by_tribe: std::collections::HashSet<(u32, urban::Tier)>,
    /// Scratch SimId -> position table, reused across stages to avoid
    /// rebuilding a hash map every month. Entries must be reset after use.
    pub index_scratch: Vec<u32>,
    /// What the active tribe is known to know (see `World::lore`), and whether a month is under way.
    lore: std::cell::Cell<Option<tech::Knowledge>>,
    stepping: bool,
    /// What each tribe amounts to in a war, and how often `tribe` had been changed when it was last swapped.
    pub(crate) kept: kept::Kept,
    /// What was worked out this month about who eats from which store (see `worth`).
    pub(crate) worth: std::cell::RefCell<worth::Known>,
    /// What houses, land, horses and evenings go for where they are (see `worth`).
    pub(crate) asked: worth::Asked,
    /// What people saw others take, and what each people was paid in lately (see `money`).
    pub(crate) money: money::State,
    /// Who has a use for how much metal, and what was asked for in vain (see `ores`).
    pub(crate) ores: ores::State,
    swapped_at: u64,
    /// Sums over this year's months of the share of adults hungry and well fed.
    year_hunger: (f32, f32),
    /// Food foraged and harvested up to the last yearly record.
    food_recorded: (f64, f64),
    herds_recorded: (f64, f64),
    /// Camp moves counted up to the last yearly snapshot.
    moves_recorded: u32,
    land_recorded: (f64, [[f64; 5]; 2]),
    work_recorded: (f64, u64),
}

impl World {
    pub fn new(cfg: Config, seed: u64) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let mut terrain_rng = ChaCha8Rng::seed_from_u64(seed ^ TERRAIN_STREAM);
        let place = crate::starts::of(&cfg);
        let mut land = if let Some(place) = place {
            place.land(density::wild(&cfg), &mut rng)
        } else if cfg.terrain {
            Land::with_terrain(cfg.grid.max(1), density::wild(&cfg), &mut rng, &mut terrain_rng)
        } else {
            Land::new(cfg.grid.max(1), cfg.capacity, &mut rng)
        };
        land.parcel_meters = cfg.across_km * 1000.0 / land.side as f32;
        if cfg.density && cfg.terrain {
            land.intensify(density::INTENSIVE);
        }
        if cfg.depletion {
            // Its own random numbers, so that the rest of the world starts out the same.
            land.stock_wild(&mut ChaCha8Rng::seed_from_u64(seed ^ WILD_STREAM));
        }
        let mut climate_rng = ChaCha8Rng::seed_from_u64(seed ^ CLIMATE_STREAM);
        if cfg.climate {
            land.set_climate(&mut climate_rng);
        }
        nomads::dry_out(&cfg, &mut land);
        if cfg.marginal_grass && cfg.husbandry {
            land.fertility.enrich(crate::herds::MARGINAL);
        }
        let mut world = World {
            seed,
            rng,
            restraint_rng: ChaCha8Rng::seed_from_u64(seed ^ RESTRAINT_STREAM),
            herd_rng: ChaCha8Rng::seed_from_u64(seed ^ HERD_STREAM),
            specialist_rng: ChaCha8Rng::seed_from_u64(seed ^ SPECIALIST_STREAM),
            diet_rng: ChaCha8Rng::seed_from_u64(seed ^ DIET_STREAM),
            ancestor_rng: ChaCha8Rng::seed_from_u64(seed ^ ANCESTOR_STREAM),
            belief_rng: ChaCha8Rng::seed_from_u64(seed ^ BELIEF_STREAM),
            writing_rng: ChaCha8Rng::seed_from_u64(seed ^ WRITING_STREAM),
            urban_rng: ChaCha8Rng::seed_from_u64(seed ^ URBAN_STREAM),
            advanced_rng: ChaCha8Rng::seed_from_u64(seed ^ ADVANCED_STREAM),
            warband_rng: ChaCha8Rng::seed_from_u64(seed ^ WARBAND_STREAM),
            bondage_rng: ChaCha8Rng::seed_from_u64(seed ^ BONDAGE_STREAM),
            caste_rng: ChaCha8Rng::seed_from_u64(seed ^ CASTE_STREAM),
            tongue_rng: ChaCha8Rng::seed_from_u64(seed ^ TONGUE_STREAM),
            trade_rng: ChaCha8Rng::seed_from_u64(seed ^ TRADE_STREAM),
            terrain_rng,
            guild_rng: ChaCha8Rng::seed_from_u64(seed ^ GUILD_STREAM),
            mining_rng: ChaCha8Rng::seed_from_u64(seed ^ MINING_STREAM),
            horses_rng: ChaCha8Rng::seed_from_u64(seed ^ HORSES_STREAM),
            nobility_rng: ChaCha8Rng::seed_from_u64(seed ^ NOBILITY_STREAM),
            lifetimes_rng: ChaCha8Rng::seed_from_u64(seed ^ LIFETIMES_STREAM),
            manors_rng: ChaCha8Rng::seed_from_u64(seed ^ MANORS_STREAM),
            guards_rng: ChaCha8Rng::seed_from_u64(seed ^ GUARDS_STREAM),
            tools_rng: ChaCha8Rng::seed_from_u64(seed ^ TOOLS_STREAM),
            vice_rng: ChaCha8Rng::seed_from_u64(seed ^ VICE_STREAM),
            hostages: Vec::new(),
            houses: Vec::new(),
            toll_takings: Default::default(),
            skimmed: Default::default(),
            feasts: Default::default(),
            tabs: Vec::new(),
            food_loans: Default::default(),
            met_at_sea: Vec::new(),
            markets: Vec::new(),
            recent_routes: Vec::new(),
            libraries: Vec::new(),
            sieges: Vec::new(),
            prisoners: Vec::new(),
            last_wave: None,
            companies: Vec::new(),
            armies: Vec::new(),
            armies_rng: ChaCha8Rng::seed_from_u64(seed ^ ARMIES_STREAM),
            generals: Default::default(),
            generals_rng: ChaCha8Rng::seed_from_u64(seed ^ GENERALS_STREAM),
            honors: Default::default(),
            honors_rng: ChaCha8Rng::seed_from_u64(seed ^ HONORS_STREAM),
            secession_rng: ChaCha8Rng::seed_from_u64(seed ^ SECESSION_STREAM),
            breakaway_rng: ChaCha8Rng::seed_from_u64(seed ^ BREAKAWAY_STREAM),
            agrarian: Default::default(),
            agrarian_rng: ChaCha8Rng::seed_from_u64(seed ^ AGRARIAN_STREAM),
            submission: Default::default(),
            socii_rng: ChaCha8Rng::seed_from_u64(seed ^ SOCII_STREAM),
            submission_rng: ChaCha8Rng::seed_from_u64(seed ^ SUBMISSION_STREAM),
            rights: Default::default(),
            legitimacy_rng: ChaCha8Rng::seed_from_u64(seed ^ LEGITIMACY_STREAM),
            pacts: Vec::new(),
            alliances_rng: ChaCha8Rng::seed_from_u64(seed ^ ALLIANCES_STREAM),
            risings: Vec::new(),
            peasants: Default::default(),
            peasants_rng: ChaCha8Rng::seed_from_u64(seed ^ PEASANTS_STREAM),
            breakdowns: Vec::new(),
            breakdown_rng: ChaCha8Rng::seed_from_u64(seed ^ BREAKDOWN_STREAM),
            herders_rng: ChaCha8Rng::seed_from_u64(seed ^ HERDERS_STREAM),
            families_rng: ChaCha8Rng::seed_from_u64(seed ^ FAMILIES_STREAM),
            adopted: Default::default(),
            courts: Default::default(),
            courts_rng: ChaCha8Rng::seed_from_u64(seed ^ COURTS_STREAM),
            procedure: Default::default(),
            procedure_rng: ChaCha8Rng::seed_from_u64(seed ^ PROCEDURE_STREAM),
            wrongs: Default::default(),
            wrongs_rng: ChaCha8Rng::seed_from_u64(seed ^ WRONGS_STREAM),
            sacrifice: Default::default(),
            sacrifice_rng: ChaCha8Rng::seed_from_u64(seed ^ SACRIFICE_STREAM),
            witchcraft: Default::default(),
            witchcraft_rng: ChaCha8Rng::seed_from_u64(seed ^ WITCHCRAFT_STREAM),
            afterlife: Default::default(),
            afterlife_rng: ChaCha8Rng::seed_from_u64(seed ^ AFTERLIFE_STREAM),
            ascetics: Default::default(),
            ascetics_rng: ChaCha8Rng::seed_from_u64(seed ^ ASCETICS_STREAM),
            charity: Default::default(),
            charity_rng: ChaCha8Rng::seed_from_u64(seed ^ CHARITY_STREAM),
            omens: Default::default(),
            omens_rng: ChaCha8Rng::seed_from_u64(seed ^ OMENS_STREAM),
            oaths: Default::default(),
            oaths_rng: ChaCha8Rng::seed_from_u64(seed ^ OATHS_STREAM),
            citizens: Default::default(),
            citizens_rng: ChaCha8Rng::seed_from_u64(seed ^ CITIZENS_STREAM),
            colonies: Default::default(),
            colonies_rng: ChaCha8Rng::seed_from_u64(seed ^ COLONIES_STREAM),
            sea_peoples: Default::default(),
            sea_peoples_rng: ChaCha8Rng::seed_from_u64(seed ^ SEA_PEOPLES_STREAM),
            corvee_rng: ChaCha8Rng::seed_from_u64(seed ^ CORVEE_STREAM),
            corvee: Default::default(),
            ties: Vec::new(),
            alliances: Vec::new(),
            names: Default::default(),
            treaties: Vec::new(),
            ships: Vec::new(),
            lanes: if ships::able(&cfg) { ships::lanes(&land) } else { Vec::new() },
            trade_contacts: Vec::new(),
            recent_ambushes: Vec::new(),
            dialects: vec![None; names::FAMILY_COUNT],
            bound: Vec::new(),
            holdings: Default::default(),
            estates: Vec::new(),
            leases: Vec::new(),
            levied: Default::default(),
            heirship: Default::default(),
            heirship_rng: ChaCha8Rng::seed_from_u64(seed ^ HEIRSHIP_STREAM),
            descent_rng: ChaCha8Rng::seed_from_u64(seed ^ DESCENT_STREAM),
            fiefs: Vec::new(),
            livings: Default::default(),
            purses: Default::default(),
            vaults: Default::default(),
            house_books: Default::default(),
            displaced: Default::default(),
            faiths: Vec::new(),
            holy_wrath: Default::default(),
            disease_rng: ChaCha8Rng::seed_from_u64(seed ^ DISEASE_STREAM),
            lactase_rng: ChaCha8Rng::seed_from_u64(seed ^ LACTASE_STREAM),
            climate_rng,
            reputation_rng: ChaCha8Rng::seed_from_u64(seed ^ REPUTATION_STREAM),
            speculation_rng: ChaCha8Rng::seed_from_u64(seed ^ SPECULATION_STREAM),
            servants_rng: ChaCha8Rng::seed_from_u64(seed ^ SERVANTS_STREAM),
            servants: Default::default(),
            feud_rng: ChaCha8Rng::seed_from_u64(seed ^ FEUD_STREAM),
            interest_rng: ChaCha8Rng::seed_from_u64(seed ^ INTEREST_STREAM),
            realms_rng: ChaCha8Rng::seed_from_u64(seed ^ REALMS_STREAM),
            satraps_rng: ChaCha8Rng::seed_from_u64(seed ^ SATRAPS_STREAM),
            recourse_rng: ChaCha8Rng::seed_from_u64(seed ^ RECOURSE_STREAM),
            recourse: Default::default(),
            statecraft_rng: ChaCha8Rng::seed_from_u64(seed ^ STATECRAFT_STREAM),
            temple_rng: ChaCha8Rng::seed_from_u64(seed ^ TEMPLE_STREAM),
            polities_rng: ChaCha8Rng::seed_from_u64(seed ^ POLITIES_STREAM),
            civil_rng: ChaCha8Rng::seed_from_u64(seed ^ CIVIL_STREAM),
            claimants: Vec::new(),
            ambition_rng: ChaCha8Rng::seed_from_u64(seed ^ AMBITION_STREAM),
            salvage_rng: ChaCha8Rng::seed_from_u64(seed ^ SALVAGE_STREAM),
            abandoned_granaries: Default::default(),
            epithets_rng: ChaCha8Rng::seed_from_u64(seed ^ EPITHETS_STREAM),
            ravages_rng: ChaCha8Rng::seed_from_u64(seed ^ RAVAGES_STREAM),
            god: Default::default(),
            godhood: None,
            god_rng: ChaCha8Rng::seed_from_u64(seed ^ GOD_STREAM),
            living: None,
            living_rng: ChaCha8Rng::seed_from_u64(seed ^ crate::living::STREAM),
            ravages: Default::default(),
            banking: Default::default(),
            banking_rng: ChaCha8Rng::seed_from_u64(seed ^ BANKING_STREAM),
            spies: Default::default(),
            spies_rng: ChaCha8Rng::seed_from_u64(seed ^ SPIES_STREAM),
            bards: Default::default(),
            bards_rng: ChaCha8Rng::seed_from_u64(seed ^ BARDS_STREAM),
            hosts_rng: ChaCha8Rng::seed_from_u64(seed ^ HOSTS_STREAM),
            epithets: Default::default(),
            adventurers_rng: ChaCha8Rng::seed_from_u64(seed ^ ADVENTURERS_STREAM),
            adventurers: Default::default(),
            epithet_tallies: Default::default(),
            companies_rng: ChaCha8Rng::seed_from_u64(seed ^ COMPANIES_STREAM),
            piracy_rng: ChaCha8Rng::seed_from_u64(seed ^ PIRACY_STREAM),
            naval_rng: ChaCha8Rng::seed_from_u64(seed ^ NAVAL_STREAM),
            naval: Default::default(),
            sieges_rng: ChaCha8Rng::seed_from_u64(seed ^ SIEGES_STREAM),
            arms_rng: ChaCha8Rng::seed_from_u64(seed ^ ARMS_STREAM),
            letters_rng: ChaCha8Rng::seed_from_u64(seed ^ LETTERS_STREAM),
            civic_rng: ChaCha8Rng::seed_from_u64(seed ^ CIVIC_STREAM),
            distinct_rng: ChaCha8Rng::seed_from_u64(seed ^ DISTINCT_STREAM),
            ships_rng: ChaCha8Rng::seed_from_u64(seed ^ SHIPS_STREAM),
            cloth_rng: ChaCha8Rng::seed_from_u64(seed ^ CLOTH_STREAM),
            better_farming_rng: ChaCha8Rng::seed_from_u64(seed ^ BETTER_FARMING_STREAM),
            homes_rng: ChaCha8Rng::seed_from_u64(seed ^ HOMES_STREAM),
            disasters_rng: ChaCha8Rng::seed_from_u64(seed ^ DISASTERS_STREAM),
            skies: Default::default(),
            crops_rng: ChaCha8Rng::seed_from_u64(seed ^ CROPS_STREAM),
            blights: Vec::new(),
            pits_rng: ChaCha8Rng::seed_from_u64(seed ^ PITS_STREAM),
            affairs_rng: ChaCha8Rng::seed_from_u64(seed ^ AFFAIRS_STREAM),
            imitation_rng: ChaCha8Rng::seed_from_u64(seed ^ IMITATION_STREAM),
            physique_rng: ChaCha8Rng::seed_from_u64(seed ^ PHYSIQUE_STREAM),
            digestion_rng: ChaCha8Rng::seed_from_u64(seed ^ DIGESTION_STREAM),
            pricefix_rng: ChaCha8Rng::seed_from_u64(seed ^ PRICEFIX_STREAM),
            luxury_rng: ChaCha8Rng::seed_from_u64(seed ^ LUXURY_STREAM),
            patronage_rng: ChaCha8Rng::seed_from_u64(seed ^ PATRONAGE_STREAM),
            patronage: Default::default(),
            ventures_rng: ChaCha8Rng::seed_from_u64(seed ^ VENTURES_STREAM),
            ventures: Default::default(),
            offmap_rng: ChaCha8Rng::seed_from_u64(seed ^ OFFMAP_STREAM),
            offmap: Default::default(),
            copper: Default::default(),
            public_works_rng: ChaCha8Rng::seed_from_u64(seed ^ PUBLIC_WORKS_STREAM),
            levant_rng: ChaCha8Rng::seed_from_u64(seed ^ LEVANT_STREAM),
            pantheon_rng: ChaCha8Rng::seed_from_u64(seed ^ PANTHEON_STREAM),
            pantheon: Default::default(),
            missions_rng: ChaCha8Rng::seed_from_u64(seed ^ MISSIONS_STREAM),
            missions: Default::default(),
            heresies_rng: ChaCha8Rng::seed_from_u64(seed ^ HERESIES_STREAM),
            heresies: Default::default(),
            academies_rng: ChaCha8Rng::seed_from_u64(seed ^ ACADEMIES_STREAM),
            academies: Default::default(),
            speciation_rng: ChaCha8Rng::seed_from_u64(seed ^ SPECIATION_STREAM),
            speciation: Default::default(),
            household_rng: ChaCha8Rng::seed_from_u64(seed ^ HOUSEHOLD_STREAM),
            roles_rng: ChaCha8Rng::seed_from_u64(seed ^ ROLES_STREAM),
            latifundia_rng: ChaCha8Rng::seed_from_u64(seed ^ LATIFUNDIA_STREAM),
            roles: Default::default(),
            public_works: Default::default(),
            strains: Vec::new(),
            outbreaks: Vec::new(),
            sims: Vec::new().into(),
            tribe: Tribe::new(u32::MAX, cfg.election).into(),
            tribes: Vec::new().into(),
            land: land.into(),
            relations: HashMap::new(),
            new_tribes: Vec::new(),
            next_tribe_id: 1,
            exiles: Vec::new(),
            seeking_work: Vec::new(),
            lineage: Vec::new(),
            strays: Default::default(),
            crews: Vec::new().into(),
            warbands: Vec::new().into(),
            guilds: Vec::new(),
            thin_guilds: Default::default(),
            noble_houses: Vec::new(),
            prices: Default::default(),
            rates: Default::default(),
            market_of: Default::default(),
            credit: Default::default(),
            hoards: Vec::new(),
            grain_past: Default::default(),
            price_caps: Default::default(),
            treasures: Default::default(),
            starved_this_month: Default::default(),
            founders: Vec::new(),
            first_contact: None,
            month: 0,
            stats: Stats::default(),
            chronicle: Vec::new(),
            feuds: Vec::new(),
            feud_now: None,
            felled: Default::default(),
            borders: Vec::new(),
            reigns: Vec::new(),
            invented_by_tribe: Default::default(),
            burned_by_tribe: Default::default(),
            settled_by_tribe: Default::default(),
            index_scratch: Vec::new(),
            lore: Default::default(),
            stepping: false,
            kept: Default::default(),
            worth: Default::default(),
            asked: Default::default(),
            money: Default::default(),
            ores: Default::default(),
            swapped_at: 0,
            year_hunger: (0.0, 0.0),
            food_recorded: (0.0, 0.0),
            herds_recorded: (0.0, 0.0),
            moves_recorded: 0,
            land_recorded: (0.0, [[0.0; 5]; 2]),
            work_recorded: (0.0, 0),
            cfg,
        };
        mining::lay_down(&mut world);
        luxury::lay_down(&mut world);
        let starts = place.map_or_else(|| world.land.starting_parcels((world.cfg.founding_tribes.max(1) as usize).min(CORNERS)), |p| p.seats());
        let mut founding = Vec::new();
        for (t, &start) in starts.iter().enumerate() {
            let mut tribe = world.found_tribe(t as u32, &founding);
            world.claim(&mut tribe, start);
            climate::found(&mut world, &tribe.members, start);
            physique::found(&mut world, &tribe.members);
            digestion::found(&mut world, &tribe.members);
            imitation::found(&mut world, &tribe.members);
            affairs::found(&mut world, &tribe.members);
            founding.push(tribe);
        }
        for (tribe, home) in founding.iter_mut().zip(place.iter().flat_map(|p| p.homes())) {
            for &c in home {
                world.claim(tribe, c);
            }
        }
        // Each settles enough land around its first parcel to feed itself with
        // room to spare, taking turns so that none is boxed in by the order.
        let wanted = world.cfg.starting_population as f32 * 1.5;
        let bare = Outfit { boats: false, warm: false, farms: false, grazes: false, comfort: None };
        loop {
            let mut claimed = false;
            for tribe in &mut founding {
                if world.land.capacity_of(&tribe.cells) < wanted
                    && let Some(&next) = world.land.open_frontier(&tribe.cells, bare).first()
                {
                    world.claim(tribe, next);
                    claimed = true;
                }
            }
            if !claimed {
                break;
            }
        }
        world.next_tribe_id = founding.len() as u32;
        for mut tribe in founding {
            tribe.territory = world.land.capacity_of(&tribe.cells);
            let (mean_ancestry, mean_kin_preference) = world.tribe_means(&tribe.members);
            tribe.mean_ancestry = mean_ancestry;
            tribe.mean_kin_preference = mean_kin_preference;
            climate::measure(&world, &mut tribe);
            world.record_branch(&tribe, None);
            world.record_founder(&tribe);
            world.tribes.push(tribe);
        }
        earthworks::break_ground(&mut world);
        crate::scars::lay(&mut world);
        if world.cfg.farming {
            for t in 0..world.tribes.len().min(world.cfg.farming_tribes as usize) {
                farm::start_farming(&mut world, t);
            }
        }
        if nomads::on(&world) {
            // Those who sow come first, and the rest are as they would be.
            let sowing = if world.cfg.farming { world.cfg.farming_tribes as usize } else { 0 };
            for t in (sowing..world.tribes.len()).take(world.cfg.pastoral_tribes as usize) {
                nomads::start_herding(&mut world, t);
            }
        }
        if crate::arrivals::on(&world.cfg) {
            for t in 0..world.tribes.len() {
                let fields = world.cfg.farming && t < world.cfg.farming_tribes as usize;
                if fields || world.tribes[t].nomads {
                    crate::arrivals::arrive(&mut world, t);
                }
            }
        }
        world
    }

    /// A founding tribe with random customs, a language family of its own and
    /// young adult members. It holds no land yet.
    fn found_tribe(&mut self, id: u32, others: &[Tribe]) -> Tribe {
        let mut tribe = Tribe::new(id, self.cfg.election);
        tribe.sharing = crate::household::custom(self);
        let taken: Vec<usize> = others.iter().map(|t| t.language.family).collect();
        let settled = crate::starts::of(&self.cfg).and_then(|s| s.people(id as usize));
        // The first of them were always here, and speak the island's own tongue.
        tribe.language = if let Some((tongue, _)) = settled {
            Language::of_family(self.cfg.spoken(), tongue, &mut self.rng)
        } else if self.cfg.levant && taken.is_empty() {
            Language::of_family(true, names::ETEOCYPRIOT, &mut self.rng)
        } else {
            Language::random_other(self.cfg.spoken(), &taken, &mut self.rng)
        };
        for v in &mut tribe.customs[..culture::RESTRAINT] {
            *v = self.rng.gen_range(0.0..=1.0);
        }
        if self.cfg.restraint {
            tribe.customs[culture::RESTRAINT] = self.restraint_rng.gen_range(0.0..=1.0);
        }
        if self.cfg.nutrition {
            tribe.customs[culture::RICH_FOOD] = self.diet_rng.gen_range(0.0..=1.0);
        }
        if self.cfg.ancestors {
            tribe.customs[culture::ANCESTORS] = self.ancestor_rng.gen_range(0.0..=1.0);
        }
        // Before their faith, which may teach something about it.
        if self.cfg.bondage {
            tribe.customs[culture::HEREDITARY] = self.bondage_rng.gen_range(0.0..=1.0);
        }
        if self.cfg.hierarchy {
            tribe.customs[culture::HIERARCHY] = self.nobility_rng.gen_range(0.0..=1.0);
        }
        if self.cfg.belief {
            for k in [culture::TABOO, culture::FAITH] {
                tribe.customs[k] = self.belief_rng.gen_range(0.0..=1.0);
            }
        }
        if self.cfg.levant {
            levant::lean(levant::lore(self), &mut tribe.customs, tribe.language.family);
        }
        if self.cfg.belief {
            tribe.faith = belief::found(self, id, tribe.customs, None);
            levant::take_cult(self, tribe.faith, tribe.language.family, &tribe.customs, None, None);
            pantheon::begins(self, tribe.faith, pantheon::Origin::Old, id);
            crate::roles::found(self, &mut tribe);
        }
        tribe.name = match settled {
            Some((_, Some(name))) => name.to_string(),
            _ => self.name_tribe(&tribe.language),
        };
        tongue::remember(self, &tribe.language);
        // Founders are named in their tribe's language, so it stands in as the active tribe.
        std::mem::swap(&mut *self.tribe, &mut tribe);
        let lactase = self.lactase_rng.gen_range(0.0..genes::FOUNDING_LACTASE);
        for _ in 0..self.cfg.starting_population {
            let genome = Genome::founder(&mut self.rng);
            let sim = self.add_sim(genome, None, None, ages::ADULT);
            self.sims[sim as usize].ancestry[id as usize] = 1.0;
            self.sims[sim as usize].lactase = std::array::from_fn(|_| self.lactase_rng.gen_bool(lactase));
            self.tribe.members.push(sim);
        }
        std::mem::swap(&mut *self.tribe, &mut tribe);
        crate::roles::devote(self, &mut tribe);
        tribe
    }

    fn record_founder(&mut self, tribe: &Tribe) {
        let n = tribe.members.len().max(1) as f32;
        let trait_means = Trait::ALL.map(|t| tribe.members.iter().map(|&id| self.sim(id).t(t)).sum::<f32>() / n);
        self.founders.push(Founder {
            name: tribe.name.clone(),
            family: tribe.language.family_name(),
            customs: tribe.customs,
            trait_means,
            gene_means: Gene::ALL.map(|g| genes::mean(tribe.members.iter().map(|&id| self.sim(id)), g)),
        });
    }

    /// Which founding tribe a tribe descends from (an index into `founders`).
    pub fn root_of(&self, id: u32) -> Option<usize> {
        self.lineage.binary_search_by_key(&id, |b| b.id).ok().map(|i| self.lineage[i].root)
    }

    /// For each founding tribe: the share of the living in tribes descended
    /// from it, and its share of the living's ancestry. The two differ when
    /// people change tribes: refugees, spouses, captives and the conquered.
    pub fn founder_shares(&self) -> Vec<(f32, f32)> {
        let mut shares = vec![(0.0f32, 0.0f32); self.founders.len()];
        let mut n = 0.0f32;
        for tribe in &self.tribes {
            let root = self.root_of(tribe.id);
            for sim in self.tribe_population(tribe) {
                n += 1.0;
                // Those who came over the sea descend from none of them.
                if let Some(r) = root.filter(|&r| r < self.founders.len()) {
                    shares[r].0 += 1.0;
                }
                for (share, a) in shares.iter_mut().zip(sim.ancestry) {
                    share.1 += a;
                }
            }
        }
        shares.into_iter().map(|(line, blood)| (line / n.max(1.0), blood / n.max(1.0))).collect()
    }

    /// Share of the living in tribes descended from peoples who came over the
    /// sea, and share of everyone's ancestry that came from beyond the sea.
    /// Outcast bands have no tribe root and are not counted as overseas lines.
    pub fn overseas_share(&self) -> (f32, f32) {
        let (mut line, mut blood, mut n) = (0.0f32, 0.0f32, 0.0f32);
        for tribe in &self.tribes {
            let foreign = self.root_of(tribe.id).is_some_and(|r| r >= self.founders.len());
            for sim in self.tribe_population(tribe) {
                n += 1.0;
                if foreign {
                    line += 1.0;
                }
                let foreign_blood = 1.0 - sim.ancestry.iter().sum::<f32>();
                if foreign_blood > 1e-5 {
                    blood += foreign_blood;
                }
            }
        }
        (line / n.max(1.0), blood / n.max(1.0))
    }

    /// The tribe with an id, wherever it is right now.
    fn tribe_by_id(&self, id: u32) -> Option<&Tribe> {
        std::iter::once(&*self.tribe).chain(&self.tribes).find(|t| t.id == id)
    }

    /// Ids of tribes holding parcels next to `cells`, which tribe `own` holds or
    /// uses; and those across a strait, if either side has boats to cross it.
    pub fn neighbouring_tribes(&self, cells: &[usize], own: u32) -> Vec<u32> {
        let mut ids = self.land.neighbouring_tribes(cells, own);
        if !self.cfg.terrain {
            return ids;
        }
        let mut over_sea: Vec<u32> = cells.iter().flat_map(|&c| &self.land.sea_links[c]).map(|&(c, _)| self.land.owner[c]).collect();
        over_sea.sort_unstable();
        over_sea.dedup();
        over_sea.retain(|&o| o != NO_OWNER && o != own && !ids.contains(&o));
        if over_sea.is_empty() {
            return ids;
        }
        let sails = |id: u32| self.tribe_by_id(id).is_some_and(|t| tech::sails(self, t));
        let ours = sails(own);
        ids.extend(over_sea.into_iter().filter(|&o| ours || sails(o)));
        ids.sort_unstable();
        ids
    }

    /// Whether people of tribe `a` can get to tribe `b`: on foot, or in boats of
    /// their own. Both go by their places in `tribes`.
    pub(crate) fn can_reach(&self, a: usize, b: usize) -> bool {
        self.land.joined(&self.tribes[a].cells, &self.tribes[b].cells) || tech::has_boats(self, a)
    }

    /// Whether either can get to the other.
    pub(crate) fn in_touch(&self, a: usize, b: usize) -> bool {
        self.can_reach(a, b) || tech::has_boats(self, b)
    }

    /// Note founding lines that meet across a strait for the first time, one of
    /// them on an island and the other on the mainland.
    fn note_landfall(&mut self) {
        if !self.cfg.terrain {
            return;
        }
        let mut met = Vec::new();
        for t in self.landed().filter(|t| !t.cells.is_empty() && t.cells.iter().all(|&c| self.land.is_island(c))) {
            for other in self.neighbouring_tribes(&t.cells, t.id) {
                let mainland = self.tribe_by_id(other).is_some_and(|o| o.cells.iter().any(|&c| !self.land.is_island(c)));
                let (Some(x), Some(y)) = (self.root_of(t.id), self.root_of(other)) else { continue };
                let pair = (x.min(y), x.max(y));
                if x != y && mainland && !self.met_at_sea.contains(&pair) && met.iter().all(|m: &(_, _, _)| m.2 != pair) {
                    met.push((t.id, other, pair));
                }
            }
        }
        for (islanders, others, pair) in met {
            self.met_at_sea.push(pair);
            self.stats.terrain.first_contacts += 1;
            let first = self.stats.terrain.first_contact_year.is_none();
            self.stats.terrain.first_contact_year.get_or_insert(self.month / 12);
            let text = format!("Boats crossed the strait, and the {} of the island and the {} met", people(islanders), people(others));
            self.chronicle(ChronicleKind::Discovery, if first { 3 } else { 2 }, islanders, text);
        }
    }

    /// Note the first year two founding lines hold land side by side.
    fn note_contact(&mut self) {
        if self.first_contact.is_some() || self.founders.len() < 2 {
            return;
        }
        let mut met: Option<(u32, u32)> = None;
        for t in &self.tribes {
            let root = self.root_of(t.id);
            if let Some(&other) = self
                .neighbouring_tribes(&t.cells, t.id)
                .iter()
                .find(|&&o| self.root_of(o) != root)
            {
                met = Some((t.id, other));
                break;
            }
        }
        if let Some((a, b)) = met {
            self.first_contact = Some(self.month / 12);
            let text = format!("The {} and the {} met: two founding lines on one border", people(a), people(b));
            self.chronicle(ChronicleKind::Tribe, 3, a, text);
        }
    }

    /// A new tribe name in `language`, unlike any tribe's now living.
    pub fn name_tribe(&mut self, language: &Language) -> String {
        for _ in 0..20 {
            let name = language.tribe_name(&mut self.rng);
            let taken = self.tribes.iter().chain(&self.new_tribes).chain([&*self.tribe]).any(|t| t.name == name);
            if !taken {
                return name;
            }
        }
        language.tribe_name(&mut self.rng)
    }

    /// What a tongue is called: its family's name, or for one that grew out of
    /// a family (see `speciation`) its own.
    pub fn tongue_name(&self, tongue: usize) -> &str {
        match self.dialects.get(tongue) {
            Some(Some(lang)) if tongue >= names::FAMILY_COUNT => lang.name(),
            _ => names::family_name_of(self.cfg.spoken(), tongue),
        }
    }

    /// A family's language as it is spoken here: by the active tribe, or failing
    /// that by the last people of its own.
    pub fn dialect(&mut self, family: usize) -> Language {
        // Between tribes' turns only a placeholder is active, and speaks nothing.
        if self.tribe.id != u32::MAX && self.tribe.language.family == family {
            return self.tribe.language.clone();
        }
        if self.dialects[family].is_none() {
            self.dialects[family] = Some(Language::of_family(self.cfg.spoken(), family, &mut self.tongue_rng));
        }
        self.dialects[family].clone().expect("just made")
    }

    pub fn claim(&mut self, tribe: &mut Tribe, cell: usize) {
        self.land.owner[cell] = tribe.id;
        tribe.cells.push(cell);
    }

    pub fn relation(&self, a: u32, b: u32) -> f32 {
        self.relations.get(&(a.min(b), a.max(b))).copied().unwrap_or(0.0)
    }

    pub fn shift_relation(&mut self, a: u32, b: u32, delta: f32) {
        let r = self.relations.entry((a.min(b), a.max(b))).or_insert(0.0);
        *r = (*r + delta).clamp(-1.0, 1.0);
    }

    pub fn tribe_index(&self, id: u32) -> Option<usize> {
        self.tribes.iter().position(|t| t.id == id)
    }

    pub fn add_sim(&mut self, genome: Genome, mother: Option<SimId>, father: Option<SimId>, age: u32) -> SimId {
        let id = self.sims.len() as SimId;
        let bent = distinct::born(self);
        let parents: Vec<&Sim> = [mother, father].into_iter().flatten().map(|p| &self.sims[p as usize]).collect();
        let mut traits = genome.phenotype();
        let own = [
            (&[culture::RESTRAINT][..], self.cfg.restraint.then_some(&mut self.restraint_rng)),
            (&[culture::RICH_FOOD], self.cfg.nutrition.then_some(&mut self.diet_rng)),
            (&[culture::ANCESTORS], self.cfg.ancestors.then_some(&mut self.ancestor_rng)),
            (&[culture::TABOO, culture::FAITH], self.cfg.belief.then_some(&mut self.belief_rng)),
            (&[culture::HEREDITARY], self.cfg.bondage.then_some(&mut self.bondage_rng)),
            (&[culture::HIERARCHY], self.cfg.hierarchy.then_some(&mut self.nobility_rng)),
        ];
        let norms = culture::inherited(&parents, culture::of(&self.tribe), traits[Trait::Tradition], &mut self.rng, own);
        let faith = if self.cfg.belief { belief::inherited(&parents, self.tribe.faith, &mut self.belief_rng) } else { belief::NO_FAITH };
        // A father may have died before what he believed became one with something else.
        let faith = pantheon::now(self, faith);
        let others = pantheon::passed_on(self, &parents, faith, belief::weight);
        // The unborn live off their mother.
        let diet = mother.map_or(1.0, |m| self.sims[m as usize].diet);
        let way = mother.map_or(1, |m| self.sims[m as usize].way);
        let sources = mother.map_or([0.0; diet::SOURCES], |m| self.sims[m as usize].sources);
        let ancestry = std::array::from_fn(|k| {
            parents.iter().map(|p| p.ancestry[k]).sum::<f32>() / parents.len().max(1) as f32
        });
        let female = self.rng.gen_bool(0.5);
        traits.express_sex(female);
        if self.cfg.random_ambition {
            traits.set_ambition(crate::genes::draw_ambition(&mut self.ambition_rng));
        }
        let lactase = match (mother, father) {
            (Some(m), Some(f)) => [m, f].map(|p| self.sims[p as usize].lactase[crate::maths::pick(&mut self.lactase_rng, 2)]),
            (Some(m), None) => [self.sims[m as usize].lactase[crate::maths::pick(&mut self.lactase_rng, 2)], false],
            _ => [false; 2],
        };
        let mother_tongue = if self.cfg.tongues { tongue::inherited(self, mother, father) } else { 0 };
        let name = if self.cfg.tongues && mother_tongue as usize != self.tribe.language.family {
            self.dialect(mother_tongue as usize).person_name(female, &mut self.tongue_rng)
        } else {
            self.tribe.language.person_name(female, &mut self.rng)
        };
        let name = if self.cfg.start.is_some() {
            names::attested(self.cfg.spoken(), if self.cfg.tongues { mother_tongue as usize } else { self.tribe.language.family }, female, name)
        } else {
            name
        };
        self.sims.push(Sim {
            id,
            lactase,
            makeup: genes::Makeup::default(),
            name,
            sex: if female { Sex::Female } else { Sex::Male },
            traits,
            genome,
            mother,
            father,
            sire: father,
            lover: None,
            strains: Default::default(),
            larder: Default::default(),
            blighted: 0.0,
            pits: Vec::new(),
            pots: 0.0,
            homes: Vec::new(),
            hearth: None,
            roof: 0.0,
            digs: None,
            cheese: 0.0,
            cloth: [0.0; 2],
            finery: 0.0,
            grove: None,
            plants: None,
            partner: None,
            wives: Vec::new(),
            patron: None,
            grievance: 0.0,
            gratitude: 0.0,
            pays: 1.0,
            camp: camp::NO_CAMP,
            moving: 0.0,
            ate: 0.0,
            defied: 0.0,
            taken: 0.0,
            patron_taken: 0.0,
            rank: 0.0,
            role: None,
            service: 0.0,
            retainer_of: None,
            jobs: 0,
            crafted: 0.0,
            prestige: 0.0,
            store: 0.0,
            coin: 0.0,
            purse: Default::default(),
            debt: 0.0,
            credit: 0.5,
            infamy: 0.0,
            thefts: 0,
            convictions: 0,
            grudges: Vec::new(),
            crew: None,
            last_job: 0,
            warband: None,
            guild: None,
            noble_house: None,
            glory: 0.0,
            battles: 0,
            protector: None,
            attacks: 0,
            kills: 0,
            tribe: self.tribe.id,
            beaten_until: 0,
            ill_until: 0,
            sick: None,
            immune: Vec::new(),
            bound_until: 0,
            captured_from: None,
            bond: None,
            holds: 0,
            concubine_of: None,
            concubines: Vec::new(),
            settled_until: 0,
            knows: 0,
            goods: [0; tech::Artifact::COUNT],
            wool: 0.0,
            tinkering: false,
            farming: 0.0,
            herding: 0.0,
            mining: 0.0,
            mined_until: 0,
            free_time: 0.0,
            skills: crate::skills::at_first(self.cfg.skills, age),
            made: 0,
            habit: 0.0,
            marker: None,
            sells_company: false,
            thirst: 0.0,
            beer: 0.0,
            project: None,
            fields: Vec::new(),
            grain: 0.0,
            herd: [0.0; herds::SPECIES],
            seed: 0.0,
            foraged: 0.0,
            brought: 0.0,
            wild_fare: diet::ENOUGH,
            store_fare: diet::ENOUGH,
            diet,
            stature: 1.0,
            sources,
            way,
            labour: 1.0,
            sits_out: false,
            resting: None,
            gift_partners: Vec::new(),
            norms,
            bent,
            faith,
            others,
            vow: None,
            tongue: mother_tongue,
            ancestry,
            children: Vec::new(),
            carrying: None,
            age,
            alive: true,
            death: None,
            died: 0,
            starvation: 0.0,
            grieving_until: 0,
        });
        id
    }

    pub fn sim(&self, id: SimId) -> &Sim {
        &self.sims[id as usize]
    }

    pub fn sim_mut(&mut self, id: SimId) -> &mut Sim {
        &mut self.sims[id as usize]
    }

    /// The same for what someone has, owes or feels: anything but whether they live, how old they are, where they camp, which tribe is
    /// theirs, and whom they are married to, follow, belong to or come of. Those who eat at a hearth still do (see `kept`).
    pub(crate) fn holdings_mut(&mut self, id: SimId) -> &mut Sim {
        &mut self.sims.slightly()[id as usize]
    }

    /// Whether a month is under way.
    pub(crate) fn is_stepping(&self) -> bool {
        self.stepping
    }

    /// How often anything has changed that `kept` goes by.
    pub(crate) fn changes(&self) -> u64 {
        self.sims.changes() + self.tribes.changes() + self.land.changes() + self.crews.changes() + self.warbands.changes() + self.month as u64
    }

    /// How often anything has changed that says whose hearth someone eats at.
    pub(crate) fn upheavals(&self) -> u64 {
        self.sims.upheavals() + self.month as u64
    }

    /// Someone learns something.
    pub fn learn(&mut self, id: SimId, what: tech::Knowledge) {
        self.lore.set(None);
        self.sims[id as usize].knows |= what;
    }

    /// Someone grew up in the active tribe, or left it.
    pub(crate) fn forget_lore(&mut self) {
        self.lore.set(None);
    }

    /// What the living grown-ups of the active tribe know between them. It is asked for
    /// every plot anyone weighs up, so it is kept until someone in the tribe learns
    /// something, dies, grows up or leaves.
    pub fn lore(&self) -> tech::Knowledge {
        let ask = || self.tribe.members.iter().map(|&id| self.sim(id)).filter(|s| s.alive && s.is_adult()).fold(0, |all, s| all | s.knows);
        match self.lore.get() {
            Some(lore) => {
                debug_assert_eq!(lore, ask(), "what the {} know was not kept up to date", self.tribe.name);
                lore
            }
            None => {
                let lore = ask();
                // Only kept during a month: anything may be changed between them.
                self.lore.set(self.stepping.then_some(lore));
                lore
            }
        }
    }

    /// Record a notable moment for the chronicle page.
    pub fn chronicle(&mut self, kind: ChronicleKind, rank: u8, tribe: u32, text: String) {
        self.chronicle.push(ChronicleEvent { month: self.month, kind, rank, tribe, text, fallen: Vec::new(), feud: None, battle: None });
    }

    /// Whether this tribe's invention of a technique is chronicled as its first.
    /// Returns true the first time each (tribe, technique) is asked about.
    pub fn chronicle_invention(&mut self, tribe: u32, tech: usize) -> bool {
        self.invented_by_tribe.insert((tribe, tech))
    }

    /// Whether this tribe's first controlled burn has been chronicled yet.
    pub fn chronicle_first_burn(&mut self, tribe: u32) -> bool {
        self.burned_by_tribe.insert(tribe)
    }

    /// Whether this tribe's first settlement of a size has been chronicled yet.
    pub fn chronicle_settlement(&mut self, tribe: u32, tier: urban::Tier) -> bool {
        self.settled_by_tribe.insert((tribe, tier))
    }

    /// The tribe a sim belongs to right now, the active one included.
    pub fn tribe_of_sim(&self, id: SimId) -> Option<u32> {
        std::iter::once(&*self.tribe).chain(&self.tribes).find(|t| t.members.contains(&id)).map(|t| t.id)
    }

    pub fn kill(&mut self, id: SimId, cause: DeathCause) {
        self.kill_by(id, cause, None, None);
    }

    /// Kill a sim, naming who did it when the death is a violent or punished
    /// one: those deaths are chronicled. `context` finishes the sentence "X
    /// killed Y ..." with the occasion. The dead's kin hold it against the killer.
    pub fn kill_by(&mut self, id: SimId, cause: DeathCause, killer: Option<SimId>, context: Option<String>) {
        self.kill_with_campaign(id, cause, killer, context, None);
    }

    pub(crate) fn kill_in_battle(&mut self, id: SimId, context: String, side: Option<crate::ravages::CampaignSide>) {
        self.kill_with_campaign(id, DeathCause::Raid, None, Some(context), side);
    }

    fn kill_with_campaign(&mut self, id: SimId, cause: DeathCause, killer: Option<SimId>, context: Option<String>, side: Option<crate::ravages::CampaignSide>) {
        let sim = &mut self.sims[id as usize];
        if !sim.alive {
            return;
        }
        self.lore.set(None);
        sim.alive = false;
        if let Some(l) = &mut self.living { crate::living::died(l, id); }
        sim.death = Some(cause);
        sim.died = self.month;
        self.stats.deaths[cause as usize] += 1;
        lessons::died(self, id, cause);
        pricefix::died(self, id, cause);
        crate::epithets::died(self, id, cause, killer);
        if crate::ravages::on(self) {
            crate::ravages::died(self, id, cause, side);
        }
        let row = diet::row(self, id);
        let sim = &mut self.sims[id as usize];
        if sim.is_born() {
            self.stats.born_deaths += 1;
            let way = &mut self.stats.ways[row];
            if sim.is_adult() {
                way.adult_deaths += 1;
            } else {
                way.child_deaths += 1;
            }
            self.stats.lifespan_total += sim.age as u64;
            self.stats.deaths_by_age[age_band(sim.age)] += 1;
        }
        let tail = context.map_or_else(String::new, |c| format!(" {c}"));
        let dead = person(id);
        let (kind, text) = match (cause, killer.map(person)) {
            (DeathCause::Challenge, Some(k)) => (ChronicleKind::Blood, format!("{k} killed {dead} in a fight over who leads{tail}")),
            (DeathCause::Challenge, None) => (ChronicleKind::Blood, format!("{dead} died in a fight over who leads{tail}")),
            (DeathCause::Punishment, Some(k)) => (ChronicleKind::Blood, format!("{k} had {dead} put to death{tail}")),
            (DeathCause::Punishment, None) => (ChronicleKind::Blood, format!("{dead} died{tail}")),
            (DeathCause::Violence | DeathCause::Murder, Some(k)) => (ChronicleKind::Blood, format!("{k} killed {dead}{tail}")),
            (DeathCause::Violence | DeathCause::Murder, None) => (ChronicleKind::Blood, format!("{dead} was found killed{tail}")),
            (DeathCause::Raid | DeathCause::Massacre, Some(k)) => (ChronicleKind::War, format!("{k} killed {dead}{tail}")),
            (DeathCause::Raid | DeathCause::Massacre, None) => (ChronicleKind::War, format!("{dead} was killed{tail}")),
            (DeathCause::Witch, Some(k)) => (ChronicleKind::Blood, format!("{k} killed {dead} as a witch{}{tail}", if tail.is_empty() { "" } else { "," })),
            _ => return,
        };
        let tribe = self.tribe_of_sim(id).unwrap_or(self.tribe.id);
        // Exiles who find no home are many, and die unseen.
        let rank = (cause != DeathCause::Punishment || killer.is_some()) as u8;
        self.chronicle(kind, rank, tribe, text);
        self.chronicle.last_mut().expect("just added").fallen.push(id);
        if let Some(k) = killer {
            self.sim_mut(k).kills += 1;
            violence::mourn(self, id, k, cause);
        }
    }

    /// Fold the deaths chronicled since `mark` into the event that follows them.
    pub fn chronicle_battle(&mut self, mark: usize, kind: ChronicleKind, rank: u8, tribe: u32, text: String, battle: Option<Battle>) {
        let fallen = self.chronicle.drain(mark..).flat_map(|e| e.fallen).collect();
        self.chronicle(kind, rank, tribe, text);
        let event = self.chronicle.last_mut().expect("just added");
        (event.fallen, event.battle) = (fallen, battle);
    }

    /// Living, born members of a tribe.
    pub fn tribe_population<'a>(&'a self, tribe: &'a Tribe) -> impl Iterator<Item = &'a Sim> + 'a {
        tribe.members.iter().map(|&id| self.sim(id)).filter(move |s| s.is_born() && (s.alive || !self.cfg.dead_at_rest))
    }

    /// Living, born sims in every tribe.
    pub fn population(&self) -> impl Iterator<Item = &Sim> {
        self.tribes.iter().flat_map(|t| self.tribe_population(t))
    }

    pub fn is_extinct(&self) -> bool {
        self.tribes.is_empty()
    }

    /// Whether a trait outside the genome counts for anything.
    pub fn counts(&self, gene: Gene) -> bool {
        match gene {
            Gene::Hardiness => self.cfg.climate,
            Gene::Endurance | Gene::Thrift => self.cfg.physique,
            Gene::Starch | Gene::Tolerance => self.cfg.dietary_genes,
            Gene::Conformity => self.cfg.imitation,
            Gene::Fidelity => self.cfg.affairs,
        }
    }

    /// The random numbers a trait outside the genome is drawn from, unless what it is
    /// for is switched off.
    pub(crate) fn draws_for(&mut self, gene: Gene) -> Option<&mut ChaCha8Rng> {
        let counts = self.counts(gene);
        let rng = match gene {
            Gene::Hardiness => &mut self.climate_rng,
            Gene::Endurance | Gene::Thrift => &mut self.physique_rng,
            Gene::Starch | Gene::Tolerance => &mut self.digestion_rng,
            Gene::Conformity => &mut self.imitation_rng,
            Gene::Fidelity => &mut self.affairs_rng,
        };
        counts.then_some(rng)
    }

    /// Make tribe `t` the active one (used by tests and stages).
    pub fn activate(&mut self, t: usize) {
        self.lore.set(None);
        // Tribes come out and go back without counting as changed, unless something was in between.
        if self.tribe.changes() != self.swapped_at {
            self.swapped_at = self.tribe.changes();
            self.tribes.touch();
        }
        std::mem::swap(self.tribe.quietly(), &mut self.tribes.quietly()[t]);
    }

    /// Whether it is no tribe's month: all of them are in `tribes`, and `tribe` is only a
    /// placeholder with nobody in it.
    pub(crate) fn between_months(&self) -> bool {
        self.tribe.id == u32::MAX
    }

    /// The tribe whose month it is, or between tribes' months the one someone lives in.
    pub(crate) fn tribe_around(&self, id: SimId) -> &Tribe {
        let home = || self.tribe_index(self.sim(id).tribe).map(|t| &self.tribes[t]);
        if self.between_months() { home().unwrap_or(&self.tribe) } else { &self.tribe }
    }

    /// Whose ways someone goes by: those of the tribe around them. Without `Config::belonging` they
    /// have none of their own between tribes' months.
    pub(crate) fn own_people(&self, id: SimId) -> &Tribe {
        if self.cfg.belonging { self.tribe_around(id) } else { &self.tribe }
    }

    /// Mean ancestry and mean adult kin preference (0..1) of the living, born
    /// members in `members`, for caching on `Tribe` (see `mean_ancestry` and
    /// `mean_kin_preference`).
    pub fn tribe_means(&self, members: &[SimId]) -> ([f32; MAX_FOUNDING_TRIBES], f32) {
        let mut ancestry = [0.0f32; MAX_FOUNDING_TRIBES];
        let mut n = 0.0f32;
        for &id in members {
            let s = self.sim(id);
            if !s.alive || !s.is_born() {
                continue;
            }
            n += 1.0;
            for (sum, share) in ancestry.iter_mut().zip(s.ancestry) {
                *sum += share;
            }
        }
        if n > 0.0 {
            for sum in &mut ancestry {
                *sum /= n;
            }
        }
        let (mut kin, mut adults) = (0.0f32, 0.0f32);
        for &id in members {
            let s = self.sim(id);
            if s.alive && s.is_adult() {
                kin += s.t(Trait::KinPreference) / 100.0;
                adults += 1.0;
            }
        }
        (ancestry, if adults > 0.0 { kin / adults } else { 0.0 })
    }

    pub fn step_month(&mut self) {
        // Whatever a god was asked to do before this month, between months.
        if crate::god::on(self) {
            crate::god::between(self);
        }
        if self.living.is_some() { crate::living::nightfall(self); }
        if self.godhood.is_some() {
            crate::godhood::dawn(self);
        }
        self.stepping = true;
        // Count each month lived, even for children who never see a year end.
        let mut months = [0u32; AGE_BANDS];
        for s in self.population() {
            months[age_band(s.age)] += 1;
        }
        for (years, n) in self.stats.years_by_age.iter_mut().zip(months) {
            *years += n as f64 / 12.0;
        }
        bondage::count_held(self);
        if self.month.is_multiple_of(12) {
            self.land.new_year(&mut self.rng);
            disasters::new_year(self);
            earthworks::new_year(self);
            crate::inheritance::new_year(self);
            crate::scars::new_year(self);
            if crate::god::on(self) {
                crate::god::new_year(self);
            }
            crate::families::new_year(self);
            crate::afterlife::new_year(self);
            crate::ascetics::new_year(self);
            crate::charity::new_year(self);
            crate::colonies::new_year(self);
        }
        farm::survey(self);
        crate::levies::month(self);
        if crate::ravages::on(self) {
            crate::ravages::dawn(self);
        }
        herds::survey(self);
        wild::regrow(&mut self.land);
        guard::survey(self);
        trade::dawn(self);
        mining::dawn(self);
        money::dawn(self);
        ores::dawn(self);
        for t in 0..self.tribes.len() {
            self.activate(t);
            for i in 0..self.tribe.members.len() {
                let id = self.tribe.members[i];
                self.sims[id as usize].tribe = self.tribe.id;
            }
            self.tribe.territory = self.land.wild_capacity(&self.tribe.cells);
            self.tribe.standing =
                crate::marriage::standing(self, &self.tribe.members, self.tribe.chief).into_iter().collect();
            let (mean_ancestry, mean_kin_preference) = self.tribe_means(&self.tribe.members);
            self.tribe.mean_ancestry = mean_ancestry;
            self.tribe.mean_kin_preference = mean_kin_preference;
            climate::month(self);
            belief::tribe_month(self);
            tongue::month(self);
            life::set_labour(self);
            civic::month(self);
            politics::politics_stage(self);
            crate::latifundia::month(self);
            belief::reform_stage(self);
            belief::persecution_stage(self);
            missions::tribe_month(self);
            specialists::manage_retainers(self);
            writing::month(self);
            letters::tribe_month(self);
            arms::month(self);
            warbands::month(self);
            interest::month(self);
            guilds::month(self);
            bondage::month(self);
            servants::month(self);
            nobility::month(self);
            eras::month(self);
            tech::tech_stage(self);
            crate::courts::tribe_month(self);
            crate::procedure::tribe_month(self);
            crate::wrongs::tribe_month(self);
            // Thieves strike before sowing, so a household plans with the grain it
            // still has, and nobody works a field after being put to death.
            crime::crime_stage(self);
            violence::violence_stage(self);
            crate::witchcraft::tribe_month(self);
            murder::month(self);
            vice::month(self);
            affairs::month(self);
            court::month(self);
            camp::camp_stage(self);
            homes::month(self);
            earthworks::month(self);
            crate::corvee::month(self);
            crate::afterlife::tribe_month(self);
            crate::ascetics::tribe_month(self);
            crate::charity::tribe_month(self);
            better_farming::month(self);
            cloth::month(self);
            luxury::month(self);
            nomads::month(self);
            wild::burn_stage(self);
            mining::month(self);
            money::month(self);
            farm::farm_stage(self);
            herds::herd_stage(self);
            food::food_stage(self);
            pits::month(self);
            speculation::tribe_month(self);
            bondage::debt_stage(self);
            self.note_land();
            life::handle_deaths(self);
            life::reproduction_stage(self);
            life::mating_stage(self);
            life::aging_stage(self);
            life::handle_deaths(self);
            self.activate(t);
        }
        crops::month(self);
        distinct::month(self);
        civic::weather(self);
        letters::month(self);
        if heresies::on(self) {
            heresies::between_peoples(self);
        }
        crate::speciation::year(self);
        if crate::spies::on(self) {
            crate::spies::month(self);
        }
        intertribal::intertribal_stage(self);
        crate::civil::abroad(self);
        ancestors::month(self);
        belief::month(self);
        tech::share_abroad(self);
        exchange::exchange_stage(self);
        violence::blood_stage(self);
        let founded = std::mem::take(&mut self.new_tribes);
        for tribe in founded {
            self.settle(tribe);
        }
        // Before those with nobody left are struck off.
        bandits::month(self);
        kidnap::month(self);
        slavers::month(self);
        disasters::month(self);
        crate::realms::month(self);
        crate::colonies::sail(self);
        crate::satraps::month(self);
        self.remove_extinct_tribes();
        crate::salvage::abandoned_month(self);
        // Once every tribe that parted this month has its place.
        nobility::dissent(self);
        crate::armies::month(self);
        crate::peasants::month(self);
        crate::breakdown::month(self);
        warbands::upkeep(self);
        guilds::upkeep(self);
        bondage::upkeep(self);
        crate::tenants::upkeep(self);
        crate::manors::upkeep(self);
        crate::privy::upkeep(self);
        servants::upkeep(self);
        nobility::upkeep(self);
        crate::demesne::upkeep(self);
        crate::latifundia::upkeep(self);
        court::upkeep(self);
        brewing::upkeep(self);
        patronage::month(self);
        publicworks::month(self);
        tolls::month(self);
        // Everyone is where they will be, and carriers may bring back a sickness.
        ships::month(self);
        trade::month(self);
        interest::markets(self);
        if crate::banking::on(self) {
            crate::banking::month(self);
        }
        money::dusk(self);
        speculation::month(self);
        pricefix::month(self);
        piracy::month(self);
        if crate::naval::on(self) {
            crate::naval::month(self);
        }
        missions::month(self);
        if heresies::on(self) {
            heresies::month(self);
        }
        if crate::academies::on(self) {
            crate::academies::month(self);
        }
        if crate::bards::on(self) {
            crate::bards::month(self);
        }
        offmap::month(self);
        urban::month(self);
        urban::weather_mills(self);
        homes::fires(self);
        earthworks::weather(self);
        if crate::ravages::on(self) {
            crate::ravages::hunger(self);
        }
        disease::disease_stage(self);
        if crate::ravages::on(self) {
            crate::ravages::month(self);
        }
        if crate::generals::on(self) {
            crate::generals::month(self);
        }
        crate::honors::month(self);
        let adults: Vec<f32> = self.population().filter(|s| s.is_adult()).map(|s| s.starvation).collect();
        let n = adults.len().max(1) as f32;
        self.year_hunger.0 += adults.iter().filter(|&&x| x > 0.0).count() as f32 / n;
        self.year_hunger.1 += adults.iter().filter(|&&x| x <= -0.9).count() as f32 / n;
        self.month += 1;
        self.lore.set(None);
        self.stepping = false;
    }

    /// Record how the active tribe fared this month, by how much land each of
    /// its people has: under 0.7 people per unit of capacity, or over 0.9.
    fn note_land(&mut self) {
        let held: f32 = self.tribe.cells.iter().map(|&c| self.land.fertility[c] * self.land.parcel_capacity).sum();
        let born: Vec<&Sim> = self.tribe.members.iter().map(|&id| self.sim(id)).filter(|s| s.alive && s.is_born()).collect();
        let crowding = born.len() as f32 / held.max(0.01);
        let band = match crowding {
            c if c < 0.7 => 0,
            c if c > 0.9 => 1,
            _ => return,
        };
        let adults = born.iter().filter(|s| s.is_adult()).count() as f64;
        let hungry = born.iter().filter(|s| s.is_adult() && s.starvation > 0.0).count() as f64;
        let food: f64 = born.iter().map(|s| s.ate as f64).sum();
        let left: f32 = self.tribe.cells.iter().map(|&c| self.land.health(c)).sum::<f32>() / self.tribe.cells.len().max(1) as f32;
        let n = born.len() as f64;
        for (sum, x) in self.stats.by_land[band].iter_mut().zip([n, food, hungry, adults, left as f64 * n]) {
            *sum += x;
        }
    }

    /// A band that split off settles open land near its old home if there is
    /// any (migration); otherwise it carves its share out of the old territory.
    pub(crate) fn settle(&mut self, mut tribe: Tribe) {
        let Some((parent_id, wanted)) = tribe.founding.take() else {
            self.record_branch(&tribe, None);
            self.tribes.push(tribe);
            return;
        };
        let parent = self.tribe_index(parent_id);
        if let Some(outcast) = parent.and_then(|p| self.tribes[p].outcast) {
            // Outcasts who part have no land to share out.
            tribe.outcast = Some(outcast);
            tribe.cells = parent.map(|p| self.tribes[p].cells.clone()).unwrap_or_default();
            self.strays.insert(tribe.id, outcast.from);
            self.tribes.push(tribe);
            return;
        }
        self.record_branch(&tribe, Some(parent_id));
        if tribe.cells.is_empty() {
            distinct::part(self, &mut tribe, parent_id);
        }
        mining::share_out(self, parent, &mut tribe);
        ancestors::share(self, parent_id, tribe.id);
        crate::procedure::inherit(self, parent_id, tribe.id);
        crate::wrongs::inherit(self, parent_id, tribe.id);
        let near: Vec<usize> = parent.map(|p| self.tribes[p].cells.clone()).unwrap_or_default();
        let outfit = parent.map_or(tech::outfit(self, &tribe), |p| tech::outfit(self, &self.tribes[p]));
        let mut holy = Vec::new();
        if self.cfg.realms && let Some(p) = parent {
            holy = crate::realms::allot(self, p, &mut tribe, wanted, outfit);
        } else {
            let open = self.land.open_land_near(&near, wanted, outfit);
            if open.len() == wanted {
                self.stats.migrations += 1;
            }
            for &c in &open {
                self.claim(&mut tribe, c);
            }
        }
        if let Some(p) = parent {
            // Carve the rest from the parent's parcels nearest the new band (or
            // from its edge), always leaving the parent at least one. It parts
            // with what it holds sacred only when it has nothing else to give.
            while !self.cfg.realms && tribe.cells.len() < wanted && self.tribes[p].cells.len() > 1 {
                let parent_cells = &self.tribes[p].cells;
                let sacred = |i: &usize| belief::holds(self, &self.tribes[p], parent_cells[*i]);
                let mut choice: Vec<usize> = (0..parent_cells.len()).filter(|i| !sacred(i)).collect();
                let no_other = choice.is_empty();
                if no_other {
                    choice.extend(0..parent_cells.len());
                }
                let beside = |i: usize, near: &dyn Fn(usize) -> bool| self.land.neighbours(parent_cells[i]).into_iter().any(near);
                let pick = choice
                    .iter()
                    .copied()
                    .find(|&i| beside(i, &|n| tribe.cells.contains(&n)))
                    .or_else(|| choice.iter().copied().find(|&i| beside(i, &|n| self.land.owner[n] != parent_id)))
                    .unwrap_or(choice[0]);
                let c = self.tribes[p].cells.swap_remove(pick);
                if no_other {
                    holy.push(c);
                }
                self.claim(&mut tribe, c);
            }
            let pair = (parent_id.min(tribe.id), parent_id.max(tribe.id));
            // Those who fought their way out are enemies already.
            let at_odds = self.cfg.tongues || self.cfg.civil_war || self.cfg.secession;
            if !at_odds || !self.relations.contains_key(&pair) {
                self.relations.insert(pair, 0.0);
            }
            let spoken = self.tribes[p].language.family;
            tongue::tell_revival(self, tribe.id, tribe.language.family, parent_id, spoken);
        }
        // What stands on the ground they were given is theirs too.
        if self.cfg.household_stores && let Some(p) = parent {
            let land = tribe.cells.clone();
            crate::granary::transfer(&mut self.tribes[p], &mut tribe, |c| land.contains(&c));
        }
        if !near.is_empty() && !tribe.cells.is_empty() && !self.land.joined(&near, &tribe.cells) {
            self.stats.terrain.sea_crossings += 1;
        }
        tribe.territory = self.land.capacity_of(&tribe.cells);
        self.tribes.push(tribe);
        let new = self.tribes.len() - 1;
        if let Some(p) = parent.filter(|&p| pantheon::between(self, &self.tribes[p], &self.tribes[new]) < 1.0) {
            for c in holy {
                belief::taken(self, new, p, c);
            }
        }
    }

    /// A band of outcasts has land now, and a name: tribe `t` joins the lineage.
    pub fn found_people(&mut self, t: usize, from: u32) {
        let mut tribe = std::mem::replace(&mut self.tribes[t], Tribe::new(u32::MAX, self.cfg.election));
        self.record_branch(&tribe, Some(from));
        let n = self.tribe_population(&tribe).count();
        let text = format!("{n} outcasts, once of the {}, became the {}", people(from), people(tribe.id));
        self.chronicle.last_mut().expect("just added").text = text;
        distinct::part(self, &mut tribe, from);
        self.tribes[t] = tribe;
    }

    /// People from beyond the sea have land here now: tribe `t` joins the lineage, as a line of its own or as one that comes of `from`.
    pub(crate) fn arrive(&mut self, t: usize, from: Option<u32>) {
        let mut tribe = std::mem::replace(&mut self.tribes[t], Tribe::new(u32::MAX, self.cfg.election));
        (tribe.mean_ancestry, tribe.mean_kin_preference) = self.tribe_means(&tribe.members);
        climate::measure(self, &mut tribe);
        self.record_branch(&tribe, from);
        self.tribes[t] = tribe;
    }

    /// The tribe an event belongs to: for a band of outcasts that never became
    /// a people, those who drove it out.
    pub fn known_tribe(&self, id: u32) -> u32 {
        if self.root_of(id).is_some() { id } else { self.strays.get(&id).copied().unwrap_or(id) }
    }

    /// The tribes that hold land: all but the bands of outcasts.
    pub fn landed(&self) -> impl Iterator<Item = &Tribe> {
        self.tribes.iter().filter(|t| t.outcast.is_none())
    }

    fn record_branch(&mut self, tribe: &Tribe, parent: Option<u32>) {
        let root = parent.and_then(|p| self.root_of(p)).unwrap_or(tribe.id as usize);
        // A band of outcasts has had its id for a while.
        let at = self.lineage.partition_point(|b| b.id < tribe.id);
        self.lineage.insert(at, Branch {
            root,
            id: tribe.id,
            name: tribe.name.clone(),
            parent,
            founded: self.month,
            founders: tribe.members.len(),
            peak: tribe.members.len(),
            ended: None,
            history: Vec::new(),
        });
        let (this, n) = (people(tribe.id), tribe.members.len());
        // It is news to the whole land when a good part of it goes, and at first whoever comes.
        let known = parent.is_none() || n * 8 >= self.population().count();
        let text = match parent {
            Some(p) => format!("{n} people left the {} and became the {this}", people(p)),
            None => format!("The {this} came to this land, {n} strong"),
        };
        self.chronicle(ChronicleKind::Tribe, 2 + known as u8, tribe.id, text);
    }

    pub fn branch_mut(&mut self, id: u32) -> Option<&mut Branch> {
        // Ids are handed out in order, so the lineage is sorted by id.
        self.lineage.binary_search_by_key(&id, |b| b.id).ok().map(|i| &mut self.lineage[i])
    }

    /// An empty tribe's land returns to the wild, open to anyone.
    fn remove_extinct_tribes(&mut self) {
        let month = self.month;
        for t in 0..self.tribes.len() {
            let (id, n) = (self.tribes[t].id, self.tribes[t].members.len());
            let died_out = {
                let b = self.branch_mut(id);
                b.and_then(|b| {
                    b.peak = b.peak.max(n);
                    if n == 0 && b.ended.is_none() {
                        b.ended = Some((month, Ending::DiedOut));
                        Some(format!("The {} died out. They had once been {}", people(id), b.peak))
                    } else {
                        None
                    }
                })
            };
            if let Some(text) = died_out {
                self.chronicle(ChronicleKind::Tribe, 3, id, text);
            }
        }
        // Bands of outcasts leave no land and no name behind.
        let strays: Vec<Tribe> = self.tribes.extract_if(.., |t| t.outcast.is_some() && t.members.is_empty()).collect();
        for t in self.tribes.iter().filter(|t| t.members.is_empty()) {
            for &c in &t.cells {
                self.land.owner[c] = NO_OWNER;
            }
        }
        if self.cfg.tongues {
            let last: Vec<_> = self.tribes.iter().filter(|t| t.members.is_empty()).map(|t| t.language.clone()).collect();
            last.iter().for_each(|language| tongue::remember(self, language));
        }
        // What the last of them had put by stays where they laid it.
        if crate::salvage::on(self) {
            let left: Vec<(u32, usize, f32)> = self.tribes.iter().chain(&strays).filter(|t| t.members.is_empty())
                .flat_map(|t| t.granaries.iter().map(|(&c, g)| (t.id, c, g.food))).collect();
            left.into_iter().for_each(|(id, c, food)| crate::salvage::leave(self, id, c, food));
        }
        let gone: Vec<u32> = self.tribes.iter().chain(&strays).filter(|t| t.members.is_empty()).map(|t| t.id).collect();
        let before = self.tribes.len();
        self.tribes.retain(|t| !t.members.is_empty());
        self.relations.retain(|(a, b), _| !gone.contains(a) && !gone.contains(b));
        self.stats.tribes_extinct += (before - self.tribes.len()) as u32;
    }

    pub fn run(&mut self) {
        self.run_while(|_| true);
    }

    /// As `run`, but asks at the end of each year whether to go on, so that a
    /// run cut short leaves no year half lived.
    pub fn run_while(&mut self, mut go_on: impl FnMut(&World) -> bool) {
        for _ in 0..12 * self.cfg.years {
            self.step();
            if self.month.is_multiple_of(12) && (!go_on(self) || self.is_extinct()) {
                break;
            }
        }
    }

    /// One month, and the record of the year if it was the last.
    pub fn step(&mut self) {
        self.step_month();
        if self.month.is_multiple_of(12) {
            crate::epithets::year(self);
            crate::generals::year(self);
            crate::honors::year(self);
            crate::agrarian::year(self);
            crate::submission::year(self);
            self.record_year();
        }
        if self.godhood.is_some() {
            crate::godhood::month(self);
        }
        if self.living.is_some() {
            crate::living::month(self);
        }
    }

    /// A number that differs between any two worlds not in exactly the same
    /// state, near enough: to check that one seed gives one world everywhere.
    pub fn fingerprint(&self) -> u32 {
        let mut h = self.month;
        for s in self.population() {
            for v in [s.id, s.age, s.camp as u32, s.store.to_bits(), s.starvation.to_bits()] {
                h = (h ^ v).wrapping_mul(0x0100_0193);
            }
        }
        if self.cfg.household_stores {
            let mut mix = |v: u32| h = (h ^ v).wrapping_mul(0x0100_0193);
            for t in self.tribes.iter().chain([&*self.tribe]) {
                [t.id, t.sharing as u32].into_iter().for_each(&mut mix);
                for (&cell, g) in &t.granaries {
                    [t.id, cell as u32, g.keeper, g.food.to_bits()].into_iter().for_each(&mut mix);
                }
            }
            for (&debtor, loans) in &self.food_loans {
                for (&lender, owed) in loans {
                    [debtor, lender, owed.to_bits()].into_iter().for_each(&mut mix);
                }
            }
        }
        for (&cell, a) in &self.abandoned_granaries {
            for v in [cell as u32, a.tribe, a.holder, a.food.to_bits(), a.month, a.passed as u32] {
                h = (h ^ v).wrapping_mul(0x0100_0193);
            }
        }
        if self.cfg.epithets {
            for (&id, e) in &self.epithets {
                for (name, since) in e.all() {
                    [id, name as u32, since].into_iter().for_each(|v| h = (h ^ v).wrapping_mul(0x0100_0193));
                }
            }
        }
        if self.cfg.war_ravages {
            let mut mix = |v: u32| h = (h ^ v).wrapping_mul(0x0100_0193);
            self.ravages.fingerprint(&mut mix);
            for s in self.population() {
                for (i, f) in s.fields.iter().enumerate() {
                    if let Some(month) = f.sow_again {
                        [s.id, i as u32, month].into_iter().for_each(&mut mix);
                    }
                }
            }
        }
        if self.cfg.banking {
            let mut mix = |v: u32| h = (h ^ v).wrapping_mul(0x0100_0193);
            self.banking.fingerprint(&mut mix);
            let draws = self.banking_rng.get_word_pos();
            if draws > 0 {
                (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
            }
        }
        if heresies::on(self) {
            heresies::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::armies::on(self) {
            crate::armies::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::courts::on(self) {
            crate::courts::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::procedure::on(self) {
            crate::procedure::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::wrongs::on(self) {
            crate::wrongs::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::sacrifice::on(self) {
            crate::sacrifice::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::witchcraft::on(self) {
            crate::witchcraft::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::afterlife::on(self) {
            crate::afterlife::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::ascetics::on(self) {
            crate::ascetics::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::charity::on(self) {
            crate::charity::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::omens::on(self) {
            crate::omens::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::descent::on(self) {
            let draws = self.descent_rng.get_word_pos();
            (0..128).step_by(32).for_each(|i| h = (h ^ (draws >> i) as u32).wrapping_mul(0x0100_0193));
        }
        if crate::oaths::on(self) {
            crate::oaths::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::citizens::on(self) {
            crate::citizens::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::colonies::on(self) {
            crate::colonies::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::sea_peoples::on(self) {
            crate::sea_peoples::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::generals::on(self) {
            crate::generals::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if self.cfg.secession {
            crate::secession::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::breakaway::on(self) {
            crate::breakaway::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::honors::on(self) {
            crate::honors::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::agrarian::on(self) {
            crate::agrarian::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::socii::on(self) {
            crate::socii::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::submission::on(self) {
            crate::submission::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::legitimacy::on(self) {
            crate::legitimacy::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::alliances::on(self) {
            crate::alliances::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::peasants::on(self) {
            crate::peasants::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::breakdown::on(self) {
            crate::breakdown::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::academies::on(self) {
            crate::academies::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::satraps::on(self) {
            let mut mix = |v: u32| h = (h ^ v).wrapping_mul(0x0100_0193);
            let t = self.stats.satraps;
            [t.sworn, t.marches, t.shipments, t.robbed, t.cut, (t.came as f32).to_bits()].into_iter().for_each(&mut mix);
            let draws = self.satraps_rng.get_word_pos();
            (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
        }
        if crate::naval::on(self) {
            crate::naval::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::spies::on(self) {
            crate::spies::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::bards::on(self) {
            crate::bards::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
        }
        if crate::speciation::on(self) {
            crate::speciation::fingerprint(self, |v| h = (h ^ v).wrapping_mul(0x0100_0193));
            let draws = self.speciation_rng.get_word_pos();
            (0..128).step_by(32).for_each(|i| h = (h ^ (draws >> i) as u32).wrapping_mul(0x0100_0193));
        }
        h
    }

    pub(crate) fn record_year(&mut self) {
        self.note_contact();
        self.note_landfall();
        self.borders.push(self.land.owner.clone());
        for t in 0..self.tribes.len() {
            let n = self.tribe_population(&self.tribes[t]).count() as u32;
            let id = self.tribes[t].id;
            if let Some(b) = self.branch_mut(id) {
                b.history.push(n);
            }
        }
        let founder_shares = self.founder_shares();
        let (warmth, hardiness, ill_suited) = climate::of_all(self);
        let (_, by_era) = eras::spread(self);
        let [plots, watered, sloping, terraced] = earthworks::of(self, 0..self.land.len());
        let homes::Stock { housed, roof, houses } = homes::of_all(self);
        let (drought, disasters, disaster_deaths, remembered) = disasters::of_all(self);
        let [endurance, thrift, starch, tolerance] = [Gene::Endurance, Gene::Thrift, Gene::Starch, Gene::Tolerance].map(|g| genes::mean(self.population(), g));
        let (hoarded, hoards) = if speculation::on(self) { speculation::now(self) } else { (0.0, 0) };
        let (views_within, views_between) = if self.cfg.imitation { imitation::spread(self) } else { (0.0, 0.0) };
        let (storage_pits, underground, potted) = if self.cfg.pits { pits::now(self) } else { (0, 0.0, 0.0) };
        let (lovers, not_his) = if self.cfg.affairs { affairs::now(self) } else { (0, 0.0) };
        let starch_farmers = genes::mean(self.population().filter(|s| s.way == digestion::FARMERS), Gene::Starch);
        let (owed_to_neighbours, interest_rate) = interest::now(self);
        let mut sums = [0.0f32; Trait::COUNT];
        let mut n = 0usize;
        for sim in self.population() {
            for t in Trait::ALL {
                sums[t as usize] += sim.t(t);
            }
            n += 1;
        }
        let trait_means = sums.map(|s| if n > 0 { s / n as f32 } else { 0.0 });
        let adults: Vec<_> = self.population().filter(|s| s.is_adult()).collect();
        let techs = adults.iter().map(|s| s.knows.count_ones()).sum::<u32>() as f32 / adults.len().max(1) as f32;
        let (hungry, well_fed) = (self.year_hunger.0 / 12.0, self.year_hunger.1 / 12.0);
        let capacity: f32 = self.landed().map(|t| self.land.capacity_of(&t.cells)).sum();
        let crowding = n as f32 / capacity.max(1.0);
        let pops: Vec<f32> = self.tribes.iter().map(|t| self.tribe_population(t).count() as f32).collect();
        let weighted = |f: &dyn Fn(&Tribe) -> f32| {
            self.tribes.iter().zip(&pops).map(|(t, p)| f(t) * p).sum::<f32>() / pops.iter().sum::<f32>().max(1.0)
        };
        let customs = std::array::from_fn(|k| weighted(&|t| t.customs[k]));
        let mean_strength = |female: bool| {
            let xs: Vec<f32> = adults.iter().filter(|s| s.is_female() == female).map(|s| s.t(Trait::Strength)).collect();
            xs.iter().sum::<f32>() / xs.len().max(1) as f32
        };
        let strength_ratio = mean_strength(false) / mean_strength(true).max(1.0);
        let stature = adults.iter().map(|s| s.stature).sum::<f32>() / adults.len().max(1) as f32;
        let skills = std::array::from_fn(|k| adults.iter().map(|s| s.skills[k]).sum::<f32>() / adults.len().max(1) as f32);
        let men: Vec<_> = adults.iter().filter(|s| !s.is_female()).collect();
        let married: Vec<_> = men.iter().filter(|s| s.partner.is_some()).collect();
        let polygynous_men = married.iter().filter(|s| !s.wives.is_empty()).count() as f32 / married.len().max(1) as f32;
        let unmarried_men = (men.len() - married.len()) as f32 / men.len().max(1) as f32;
        let farmers = adults.iter().filter(|s| !s.fields.is_empty() || s.partner.is_some_and(|p| !self.sim(p).fields.is_empty())).count();
        let farmers = farmers as f32 / adults.len().max(1) as f32;
        let wild = (self.stats.foraged - self.food_recorded.0) as f32;
        let crops = (self.stats.crops - self.food_recorded.1) as f32;
        let from_herds: (f64, f64) = (self.stats.meat.iter().sum(), self.stats.milk.iter().sum());
        let milk = (from_herds.1 - self.herds_recorded.1) as f32;
        let herds_food = (from_herds.0 - self.herds_recorded.0) as f32 + milk;
        let farmed = crops / (wild + crops + herds_food).max(1.0);
        let herded = herds_food / (wild + crops + herds_food).max(1.0);
        let milked = milk / (wild + crops + herds_food).max(1.0);
        let keeps = |s: &Sim| herds::has_any(&s.herd);
        let herders = adults.iter().filter(|s| keeps(s) || s.partner.is_some_and(|p| keeps(self.sim(p)))).count();
        let herders = herders as f32 / adults.len().max(1) as f32;
        let herds = std::array::from_fn(|k| self.population().map(|s| s.herd[k]).sum());
        let sown: Vec<(f32, f32)> =
            self.population().flat_map(|s| &s.fields).map(|f| (f.plots as f32, f.plots as f32 * f.seed)).collect();
        let seed = sown.iter().map(|x| x.1).sum::<f32>() / sown.iter().map(|x| x.0).sum::<f32>().max(1.0);
        let mut stocks = [1.0; wild::SOURCES];
        if let Some(w) = &self.land.wild {
            let held: Vec<usize> = self.landed().flat_map(|t| t.cells.iter().copied()).collect();
            stocks = std::array::from_fn(|k| held.iter().map(|&c| w.stock[c][k]).sum::<f32>() / held.len().max(1) as f32);
        }
        let food = (wild + crops + herds_food) / 12.0 / n.max(1) as f32;
        let work = ((self.stats.worked - self.work_recorded.0) / (self.stats.adult_turns - self.work_recorded.1).max(1) as f64) as f32;
        self.work_recorded = (self.stats.worked, self.stats.adult_turns);
        let held: f32 = self.landed().flat_map(|t| &t.cells).map(|&c| self.land.fertility[c] * self.land.parcel_capacity).sum();
        let density = n as f32 / held.max(1.0);
        let restraint_on = |rich: bool| {
            let (mut sum, mut people) = (0.0f32, 0.0f32);
            for t in &self.tribes {
                let fertility = t.cells.iter().map(|&c| self.land.fertility[c]).sum::<f32>() / t.cells.len().max(1) as f32;
                if (fertility >= 1.0) == rich {
                    sum += t.customs[culture::RESTRAINT] * t.members.len() as f32;
                    people += t.members.len() as f32;
                }
            }
            sum / people.max(1.0)
        };
        let (restraint_rich, restraint_poor) = (restraint_on(true), restraint_on(false));
        let guard = self.tribes.iter().map(|t| t.guard * t.members.len() as f32).sum::<f32>()
            / self.tribes.iter().map(|t| t.members.len()).sum::<usize>().max(1) as f32;
        let poached = ((self.stats.poached - self.land_recorded.0) as f32 / wild.max(1.0)).min(1.0);
        let by_land = std::array::from_fn(|b| {
            let [people, food, hungry, adults, left]: [f64; 5] = std::array::from_fn(|k| self.stats.by_land[b][k] - self.land_recorded.1[b][k]);
            [(food / people.max(1.0)) as f32, (hungry / adults.max(1.0)) as f32, (left / people.max(1.0)) as f32]
        });
        self.land_recorded = (self.stats.poached, self.stats.by_land);
        self.food_recorded = (self.stats.foraged, self.stats.crops);
        self.herds_recorded = from_herds;
        let all_moves = self.stats.camp_moves[0] + self.stats.camp_moves[1];
        let moves = (all_moves - self.moves_recorded) as f32 / self.landed().count().max(1) as f32;
        self.moves_recorded = all_moves;
        let counts: Vec<(usize, usize)> = self
            .landed()
            .map(|t| {
                let mut camps: Vec<usize> = t.members.iter().map(|&id| self.sim(id)).filter(|s| s.alive && s.is_born()).map(|s| s.camp).collect();
                let people = camps.len();
                camps.sort_unstable();
                camps.dedup();
                (people, camps.len())
            })
            .collect();
        let camps = counts.iter().map(|x| x.1).sum::<usize>() as f32 / counts.len().max(1) as f32;
        let large: Vec<_> = counts.iter().filter(|x| x.0 >= 50).collect();
        let spread = large.iter().filter(|x| x.1 >= 2).count() as f32 / large.len().max(1) as f32;
        let largest = self.tribes.iter().max_by_key(|t| t.members.len());
        // Outcasts and the dead live under no chief, whatever they had put by.
        let living: Vec<(&Tribe, f32)> =
            self.landed().map(|t| (t, self.tribe_population(t).count() as f32)).filter(|x| x.1 > 0.0).collect();
        let by_people = |f: &dyn Fn(&Tribe) -> f32| {
            living.iter().map(|&(t, p)| f(t) * p).sum::<f32>() / living.iter().map(|x| x.1).sum::<f32>().max(1.0)
        };
        let gini = by_people(&|t| specialists::tribe_gini(self, &t.members));
        let surplus_mean = by_people(&|t| t.surplus);
        let surplus_max = living.iter().map(|x| x.0.surplus).fold(0.0, f32::max);
        let chiefdoms = living.iter().filter(|x| x.0.chiefdom).count() as u32;
        let doing = |role| self.population().filter(|s| s.role == Some(role)).count() as u32;
        let (smiths, fighters) = (doing(specialists::Role::Smith), doing(specialists::Role::Fighter));
        let priests = doing(specialists::Role::Priest);
        let scribes = doing(specialists::Role::Scribe);
        let records_mean = by_people(&|t| t.records);
        let plots_held = |titled: bool| {
            let fields = living.iter().flat_map(|x| self.tribe_population(x.0)).flat_map(|s| &s.fields);
            fields.filter(|f| f.titled == titled).map(|f| f.plots).sum::<u32>()
        };
        let (titled_plots, untitled_plots) = (plots_held(true), plots_held(false));
        let settlements = |tier| self.landed().flat_map(|t| &t.cells).filter(|&&c| urban::tier(self, c) == tier).count() as u32;
        let (villages, towns) = (settlements(urban::Tier::Village), settlements(urban::Tier::Town));
        let lived_in = |f: &dyn Fn(usize) -> f32| {
            let homes = living.iter().flat_map(|x| self.tribe_population(x.0)).filter(|s| s.camp != camp::NO_CAMP);
            let (sum, n) = homes.fold((0.0, 0u32), |(sum, n), s| (sum + f(s.camp), n + 1));
            sum / n.max(1) as f32
        };
        let filth_mean = lived_in(&|c| self.land.filth[c]);
        let sanitation_mean = lived_in(&|c| urban::sanitation(self, c));
        let monuments = self.land.monument.iter().flatten().filter(|m| m.raised).count() as u32;
        let (warbands, warband_warriors, warchiefs) = warbands::count(self);
        let (slaves, indentured, concubines) = bondage::count(self);
        let (minority_share, mixed_tribes) = tongue::count(self);
        let roads = self.land.road.iter().filter(|&&r| r >= land::ROAD).count() as u32;
        let bands = self.tribes.iter().filter(|t| t.hideout.is_some()).map(|t| self.tribe_population(t).count()).filter(|&n| n > 0);
        let (bandit_bands, bandits_pop) = bands.fold((0, 0), |(b, p), n| (b + 1, p + n as u32));
        let ([craft_guilds, scribal_orders, merchant_houses, slaver_guilds], guild_members) = guilds::count(self);
        let (coin, coin_tribes) = guilds::money(self);
        let active_mines = self.land.mines.iter().filter(|m| m.miners + m.slaves > 0).count() as u32;
        let [copper_mined, tin_mined, iron_mined, silver_mined, salt_mined] = self.stats.mining.mined;
        let mine_deaths = self.stats.mining.bound_deaths + self.stats.mining.free_deaths;
        let (mut area_km2, mut density_km2) = (0.0, 0.0);
        let (mut pop_island, mut pop_river, mut boat_adults, mut bridges, mut mills) = (0, 0, 0, 0, 0);
        if self.cfg.terrain {
            area_km2 = self.landed().map(|t| t.cells.len()).sum::<usize>() as f32 * self.land.parcel_km2();
            density_km2 = if area_km2 > 0.0 { n as f32 / area_km2 } else { 0.0 };
            for s in self.population() {
                if s.camp != camp::NO_CAMP {
                    pop_island += self.land.is_island(s.camp) as u32;
                    pop_river += self.land.has_river(s.camp) as u32;
                }
                boat_adults += (s.is_adult() && tech::knows(s.knows, tech::Tech::Boats)) as u32;
            }
            // Each bridge is marked on the parcels at both of its ends.
            bridges = self.land.bridge_edge.iter().map(|e| e.count_ones()).sum::<u32>() / 2;
            mills = (0..self.land.len()).filter(|&c| urban::mill_runs(self, c)).count() as u32;
        }
        let chariots = self.population().map(|s| s.goods[tech::Artifact::Chariot as usize] as u32).sum();
        // With no views on rank, every tribe would pass for one of equals.
        let (mean_hierarchy, egalitarian_tribes, aristocratic_tribes) =
            if self.cfg.hierarchy { nobility::count(self) } else { (0.0, 0, 0) };
        let noble_houses = self.noble_houses.iter().filter(|h| h.ended.is_none()).count() as u32;
        let nobles = self.population().filter(|s| s.noble_house.is_some()).count() as u32;
        let (metal_held, armed) = steel::held(self);
        let tools_held = tools::count(self.population());
        let tooled = if tools::on(self) { tools::equipped(self) } else { [0.0; 2] };
        let demography = crate::demography::yearly(self);
        self.stats.yearly.push(YearSnapshot {
            demography,
            metal_forged: self.stats.mining.weapons(),
            metal_held,
            armed,
            year: self.month / 12,
            population: n,
            area_km2,
            density_km2,
            pop_island,
            pop_river,
            boat_adults,
            bridges,
            mills,
            herds,
            herded,
            milked,
            lactase: genes::carriers(self.population()),
            lactase_herders: genes::carriers(self.population().filter(|s| herds::lives_with_herd(self, s))),
            herders,
            sick_deaths: self.stats.deaths[DeathCause::Sickness as usize],
            epidemic_deaths: self.stats.deaths[DeathCause::Epidemic as usize],
            nourished: self.population().map(|s| diet::nourished(s.diet)).sum::<f32>() / n.max(1) as f32,
            stature,
            skills,
            soil: farm::soil_of(self.population().flat_map(|s| &s.fields)),
            resting: self.land.resting.iter().flatten().map(|r| r.plots).sum(),
            roots: self.population().map(|s| ancestors::depth(self, s.tribe, s.camp)).sum::<f32>() / n.max(1) as f32,
            tribes: self.landed().count(),
            food_store: self.sims.iter().filter(|s| s.alive).map(|s| s.store).sum::<f32>() + self.vaults.values().map(|v| v.food).sum::<f32>(),
            policy: largest.map(|t| t.policy).unwrap_or(Policy::Merit),
            trait_means,
            founder_shares,
            farmed,
            farmers,
            seed,
            stocks,
            moves,
            camps,
            spread,
            work,
            food,
            density,
            restraint_rich,
            restraint_poor,
            from_restrained: self.stats.from_restrained,
            from_unrestrained: self.stats.from_unrestrained,
            guard,
            poached,
            by_land,
            techs,
            hungry,
            well_fed,
            crowding,
            customs,
            strength_ratio,
            polygynous_men,
            unmarried_men,
            surplus_mean,
            surplus_max,
            chiefdoms,
            smiths,
            fighters,
            priests,
            monuments,
            scribes,
            records_mean,
            titled_plots,
            untitled_plots,
            gini,
            villages,
            towns,
            filth_mean,
            sanitation_mean,
            warbands,
            warband_warriors,
            warchiefs,
            slaves,
            indentured,
            concubines,
            minority_share,
            mixed_tribes,
            assimilated: self.stats.tongues.assimilated,
            ethnic_splits: self.stats.tongues.ethnic_splits,
            markets: self.markets.len() as u32,
            roads,
            trade_trips: self.stats.trade.trips,
            bandit_bands,
            bandits_pop,
            craft_guilds,
            scribal_orders,
            merchant_houses,
            guild_members,
            coin,
            coin_tribes,
            active_mines,
            copper_mined,
            tin_mined,
            iron_mined,
            silver_mined,
            salt_mined,
            mine_deaths,
            chariots,
            noble_houses,
            nobles,
            noble_lands: crate::peerage::lands(self),
            temple_quarrels: self.stats.temple.quarrels.iter().sum(),
            polities: [self.stats.polities.customs.iter().sum(), self.stats.polities.kept_on, self.stats.polities.houses_after],
            civil: [self.stats.civil.begun.iter().sum(), self.stats.civil.deaths, self.stats.civil.counter_coups],
            temple_seized: self.stats.temple.seized,
            temple_seized_coin: self.stats.temple.seized_coin,
            temple_bans: self.stats.temple.bans,
            mean_hierarchy,
            egalitarian_tribes,
            aristocratic_tribes,
            tools_forged: self.stats.tools.forged,
            tools_held,
            tooled,
            frauds: self.stats.reputation.cheated,
            frauds_found: self.stats.reputation.found,
            complaints: self.stats.reputation.complaints,
            boycotts: self.stats.reputation.boycotts,
            expelled: self.stats.reputation.expelled,
            defaults: self.stats.reputation.defaults,
            house_name: reputation::of_houses(self),
            hoards,
            hoarded,
            grain_bought: self.stats.speculation.bought as f32,
            grain_sold: self.stats.speculation.sold as f32,
            grain_riots: self.stats.speculation.riots,
            domestic: servants::counts(self),
            murders: self.stats.deaths[DeathCause::Murder as usize],
            kidnapped: self.stats.kidnap.taken + self.stats.kidnap.snatched,
            hostages: self.hostages.len() as u32,
            staked: self.stats.vice.staked,
            gaming_houses: vice::kept(self, vice::Trade::Gaming),
            company_workers: self.population().filter(|s| s.sells_company).count() as u32,
            slaver_guilds,
            tolls: self.stats.tolls.taken,
            smuggled: self.stats.tolls.smuggled,
            hired_bands: self.stats.mercenaries.attacks + self.stats.mercenaries.defences,
            embezzled: self.stats.court.taken,
            taverns: vice::kept(self, vice::Trade::Tavern),
            evenings: self.stats.taverns.evenings,
            warnings: self.stats.recourse.warnings,
            licensed: self.recourse.cases.iter().filter(|(h, c)| c.licence.is_some() && self.houses[**h].closed.is_none()).count() as u32,
            seizures: self.stats.recourse.seized.iter().sum(),
            seized: self.stats.recourse.taken.iter().sum(),
            given_back: self.stats.recourse.returned,
            warmth,
            hardiness,
            ill_suited,
            climate_food: (self.stats.climate.ill_suited + self.stats.climate.children) as f32,
            endurance,
            thrift,
            starch,
            starch_farmers,
            tolerance,
            conformity: genes::mean(self.population(), Gene::Conformity),
            views_within,
            views_between,
            fidelity: genes::mean(self.population(), Gene::Fidelity),
            lovers,
            not_his,
            broken_marriages: self.stats.affairs.left + self.stats.affairs.drifted,
            disowned: self.stats.affairs.disowned + self.stats.affairs.disowned_own,
            crop_shares: crops::shares(self),
            blighted: self.stats.crop_kinds.struck.iter().sum(),
            drought,
            disasters,
            disaster_deaths,
            eruptions: self.stats.disasters.struck[disasters::Kind::Volcano as usize],
            tsunamis: self.stats.disasters.struck[disasters::Kind::Tsunami as usize],
            remembered,
            by_era,
            housed,
            roof,
            houses,
            watered: watered / plots.max(1.0),
            terraced: terraced / sloping.max(1.0),
            farming: better_farming::of(self, self.tribes.iter()),
            nomads: nomads::count(self),
            cloth: cloth::of(self, self.tribes.iter()),
            ships: ships::of_all(self),
            naval: crate::naval::year(self),
            civic: civic::of_all(self),
            letters: letters::of_all(self),
            arms: arms::of_all(self),
            sieges: sieges::of_all(self),
            price_caps: pricefix::active_count(self),
            patronage: patronage::year(self),
            ventures: ventures::year(self),
            offmap: offmap::year(self),
            copper: copper::year(self),
            worth: worth::year(self),
            money: money::year(self),
            ores: ores::year(self),
            household: crate::household::year(self),
            pantheon: pantheon::year(self),
            missions: missions::year(self),
            heresies: if heresies::on(self) { self.stats.heresies } else { heresies::Tally::default() },
            academies: crate::academies::year(self),
            speciation: crate::speciation::of_year(self),
            roles: crate::roles::year(self),
            realms: crate::realms::year(self),
            satraps: self.stats.satraps,
            public_works: publicworks::year(self),
            price_decrees: self.stats.pricefix.decrees,
            grain_held_back: self.stats.pricefix.held_back,
            grain_sly: self.stats.pricefix.sly_sold,
            grain_seized: self.stats.pricefix.seized,
            luxury: luxury::now(self),
            adventurers: crate::adventurers::year(self),
            ravages: self.ravages.tally,
            banking: crate::banking::year(self),
            spies: crate::spies::year(self),
            bards: crate::bards::year(self),
            hosts: self.stats.hosts,
            armies: crate::armies::year(self),
            generals: crate::generals::year_row(self),
            honors: crate::honors::year_row(self),
            secession: self.stats.secession,
            breakaway: self.stats.breakaway,
            agrarian: crate::agrarian::year_row(self),
            submission: crate::submission::year_row(self),
            socii: crate::socii::year(self),
            legitimacy: crate::legitimacy::year(self),
            alliances: crate::alliances::year(self),
            peasants: crate::peasants::year(self),
            breakdown: crate::breakdown::year(self),
            inheritance: crate::inheritance::year(self),
            scars: crate::scars::year(self),
            families: crate::families::year(self),
            courts: crate::courts::year(self),
            procedure: crate::procedure::year(self),
            wrongs: crate::wrongs::year(self),
            sacrifice: crate::sacrifice::year(self),
            witchcraft: crate::witchcraft::year(self),
            afterlife: crate::afterlife::year(self),
            ascetics: crate::ascetics::year(self),
            charity: crate::charity::year(self),
            omens: crate::omens::year(self),
            descent: crate::descent::year(self),
            oaths: crate::oaths::year(self),
            citizens: crate::citizens::year(self),
            colonies: crate::colonies::year(self),
            sea_peoples: crate::sea_peoples::year(self),
            corvee: crate::corvee::year(self),
            latest_era: by_era.iter().rposition(|&n| n > 0).unwrap_or(0) as u32,
            storage_pits,
            underground,
            potted,
            sharing_changes: self.stats.lessons.changes.iter().sum(),
            against_nature: self.stats.lessons.against_nature as f32 / self.stats.lessons.months.max(1) as f32,
            work_food: self.stats.physique.food() as f32,
            feasts: self.stats.brewing.feasts,
            tavern_loans: self.stats.tabs.lent,
            fell_alone: self.stats.avengers.fell_alone,
            avenging_parties: self.stats.avengers.parties,
            avengers_waited: self.stats.avengers.waited,
            owed_to_taverns: self.tabs.iter().fold(0.0, |all, t| all + t.owed),
            interest_rate,
            neighbours_lent: self.stats.interest.lent[interest::Lender::Neighbour as usize] as f32,
            owed_to_neighbours,
            unpaid_loans: self.stats.interest.defaults.iter().sum(),
            refused_loans: self.stats.interest.refused.iter().sum(),
        });
        self.year_hunger = (0.0, 0.0);
    }

    /// Completed reigns plus those of sitting chiefs, counted as ending now.
    pub fn all_reigns(&self) -> Vec<u32> {
        let mut reigns = self.stats.reigns.clone();
        reigns.extend(self.tribes.iter().filter(|t| t.chief.is_some()).map(|t| self.month - t.chief_since));
        reigns
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_switch_of_the_table_is_off_in_bare_and_plain_worlds_and_on_in_the_usual_one() {
        assert!(Config::bare().table_switches().iter().all(|(_, on)| !on));
        assert!(Config::default().plain().table_switches().iter().all(|(_, on)| !on));
        assert!(Config::default().table_switches().iter().all(|(_, on)| *on));
        assert!(Config::default().table_switches().len() >= 99);
    }

    #[test]
    fn a_life_table_gives_the_expected_years() {
        // Everyone dies at 2% a year, whatever their age: about 50 years to live.
        let years = [1000.0; AGE_BANDS];
        let deaths = [20; AGE_BANDS];
        let e0 = life_table(&deaths, &years).expect("years lived");
        assert!((45.0..52.0).contains(&e0), "{e0}");
        let mut gap = years;
        gap[3] = 0.0;
        assert_eq!(life_table(&deaths, &gap), None);
        assert_eq!(life_table(&[0; AGE_BANDS], &years), None);
        assert_eq!(life_table(&[0; AGE_BANDS], &[0.0; AGE_BANDS]), None);
        assert_eq!((age_band(ages::BIRTH), age_band(ages::BIRTH + 12), age_band(ages::BIRTH + 5 * 12), age_band(ages::MAX)), (0, 1, 2, AGE_BANDS - 1));
    }

    fn world(founding_tribes: u32, grid: usize) -> World {
        let cfg = Config { capacity: 300.0, grid, founding_tribes, challenges: true, ..Config::bare() };
        World::new(cfg, 5)
    }

    #[test]
    fn founding_tribes_start_apart_with_their_own_language_and_land() {
        for n in 2..=4 {
            let w = world(n, 8);
            assert_eq!(w.tribes.len(), n as usize);
            let mut corners: Vec<(bool, bool)> = w.tribes.iter().map(|t| (t.cells[0] % 8 >= 4, t.cells[0] / 8 >= 4)).collect();
            corners.sort_unstable();
            corners.dedup();
            assert_eq!(corners.len(), n as usize, "one per corner");
            let mut families: Vec<usize> = w.tribes.iter().map(|t| t.language.family).collect();
            families.sort_unstable();
            families.dedup();
            assert_eq!(families.len(), n as usize);
            for t in &w.tribes {
                assert_eq!(t.members.len(), 20);
                assert!(t.cells.iter().all(|&c| w.land.owner[c] == t.id));
            }
        }
        assert_eq!(world(4, 2).tribes.len(), 4, "even the smallest map has four corners");
        assert_eq!(world(4, 1).tribes.len(), 1, "a single parcel holds one tribe");
    }

    #[test]
    fn founder_shares_follow_tribes_and_ancestry() {
        let mut w = world(2, 8);
        assert_eq!(w.founder_shares(), vec![(0.5, 0.5), (0.5, 0.5)]);
        // Someone moves over: the tribe line changes, their ancestry doesn't.
        let mover = w.tribes[1].members.pop().expect("members");
        w.tribes[0].members.push(mover);
        assert_eq!(w.founder_shares(), vec![(0.525, 0.5), (0.475, 0.5)]);
        let g = w.sims[mover as usize].genome.clone();
        let local = w.tribes[0].members[0];
        let child = w.add_sim(g, Some(local), Some(mover), 0);
        assert_eq!(w.sims[child as usize].ancestry, [0.5, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn overseas_share_counts_foreign_lines_and_ancestry_without_counting_outcasts() {
        let mut w = world(2, 8);
        assert_eq!(w.overseas_share(), (0.0, 0.0));
        // An outcast band has no tribe root and must not count as an overseas line.
        let mut outcasts = Tribe::new(w.next_tribe_id, w.cfg.election);
        w.next_tribe_id += 1;
        outcasts.outcast = Some(crate::outcasts::Outcast { from: w.tribes[0].id, judge: None });
        let outcast = w.tribes[0].members.pop().expect("member");
        w.sim_mut(outcast).tribe = outcasts.id;
        outcasts.members.push(outcast);
        w.tribes.push(outcasts);
        assert_eq!(w.overseas_share(), (0.0, 0.0));

        // A settled foreign people starts with a root beyond the initial founders and zero founder ancestry.
        let mut strangers = Tribe::new(w.next_tribe_id, w.cfg.election);
        w.next_tribe_id += 1;
        let g = w.sims[0].genome.clone();
        let newcomer = w.add_sim(g.clone(), None, None, ages::ADULT);
        w.sim_mut(newcomer).tribe = strangers.id;
        w.sim_mut(newcomer).ancestry = [0.0; MAX_FOUNDING_TRIBES];
        strangers.members.push(newcomer);
        w.tribes.push(strangers);
        let at = w.tribes.len() - 1;
        w.arrive(at, None);

        // One mixed-ancestry child in the foreign tribe carries half founder, half overseas ancestry.
        let local = w.tribes[0].members[0];
        let mixed = w.add_sim(g, Some(local), Some(newcomer), ages::BIRTH);
        w.sim_mut(mixed).tribe = w.tribes[at].id;
        w.tribes[at].members.push(mixed);

        let total = 42.0f32;
        let (line, blood) = w.overseas_share();
        assert!((line - 2.0 / total).abs() < 1e-6, "line={line}");
        assert!((blood - 1.5 / total).abs() < 1e-6, "blood={blood}");
    }

    #[test]
    fn the_chronicle_names_killers_and_folds_a_battles_dead_into_it() {
        let mut w = world(2, 8);
        // One arrival per founding tribe, at month 0.
        assert_eq!(w.chronicle.iter().filter(|e| e.kind == ChronicleKind::Tribe).count(), 2);
        w.activate(0);
        let m = w.tribe.members.clone();
        w.kill_by(m[1], DeathCause::Challenge, Some(m[0]), None);
        let ev = w.chronicle.last().expect("a death");
        assert_eq!((ev.kind, &ev.fallen[..]), (ChronicleKind::Blood, &m[1..2]));
        assert!(ev.text.starts_with(&format!("{} killed {}", person(m[0]), person(m[1]))), "{}", ev.text);
        // Dying of old age is nobody's news.
        let before = w.chronicle.len();
        w.kill(m[2], DeathCause::OldAge);
        assert_eq!(w.chronicle.len(), before);
        w.kill_by(m[3], DeathCause::Raid, None, None);
        w.kill_by(m[4], DeathCause::Raid, None, None);
        w.chronicle_battle(before, ChronicleKind::War, 2, 0, "A battle".into(), None);
        assert_eq!(w.chronicle.len(), before + 1);
        assert_eq!(w.chronicle[before].fallen, &m[3..5]);
    }

    #[test]
    fn random_ambition_ignores_parents_and_spreads_wide() {
        let cfg = Config { starting_population: 4, random_ambition: true, ..Config::bare() };
        let mut w = World::new(cfg, 7);
        let (m, f) = (w.tribes[0].members[0], w.tribes[0].members[1]);
        w.sim_mut(m).traits.set(Trait::Ambition, 10.0);
        w.sim_mut(f).traits.set(Trait::Ambition, 10.0);
        let mut vals = Vec::new();
        for _ in 0..200 {
            let g = Genome::inherit(&w.sims[m as usize].genome, &w.sims[f as usize].genome, 0.0, &mut w.rng);
            let c = w.add_sim(g, Some(m), Some(f), 0);
            vals.push(w.sim(c).t(Trait::Ambition));
        }
        let mean = vals.iter().sum::<f32>() / vals.len() as f32;
        let var = vals.iter().map(|&v| (v - mean) * (v - mean)).sum::<f32>() / vals.len() as f32;
        let sd = var.sqrt();
        assert!((mean - 50.5).abs() < 4.0, "expected mean near 50.5, got {mean:.1}");
        assert!((10.0..20.0).contains(&sd), "expected bell-shaped sd in 10..20, got {sd:.1}");
    }

    #[test]
    fn no_random_ambition_draws_zero_from_ambition_rng() {
        let cfg = Config { starting_population: 10, random_ambition: false, ..Config::bare() };
        let mut w = World::new(cfg, 11);
        assert_eq!(w.ambition_rng.get_word_pos(), 0);
        let (m, f) = (w.tribes[0].members[0], w.tribes[0].members[1]);
        let g = Genome::inherit(&w.sims[m as usize].genome, &w.sims[f as usize].genome, 0.0, &mut w.rng);
        w.add_sim(g, Some(m), Some(f), 0);
        assert_eq!(w.ambition_rng.get_word_pos(), 0);
    }

    #[test]
    fn random_ambition_is_deterministic() {
        let run = || {
            let cfg = Config { starting_population: 12, random_ambition: true, ..Config::bare() };
            let mut w = World::new(cfg, 19);
            for _ in 0..12 {
                w.step();
            }
            (w.fingerprint(), w.sims.iter().map(|s| s.t(Trait::Ambition)).collect::<Vec<_>>())
        };
        assert_eq!(run(), run());
    }
}
