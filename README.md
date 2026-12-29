# umarete

A simulation of life, adaptation and reproduction.

Sims carry Mendelian genes, forage, learn to farm, pair up, have children and die. Tribes choose
chiefs through inheritance and custom, heads feed their
networks and pay the chief tribute, or refuse it, and ambitious sims fight for the seat.
Where horses run, people tame them to ride, to draw chariots and to carry loads.
Some tribes come to have noble houses that marry one another and lead; others are
societies of equals that pull overbearing chiefs down and shelter runaways.
The best fighters gather warbands that drill, raid and share the spoils, and can carry
their captain to the chief's seat.
War captives become slaves, debtors and thieves work off what they owe, and some slave women
are kept as concubines; the bound may be sold, freed, run away or revolt.
Conquered and captured people keep their own tongue for a while, resent foreign
rule, and may break away and bring their language back.
Writing, metalwork, masonry, the calendar and physic stay with a few masters and their
apprentices, who serve the whole tribe.
Copper, iron, silver and salt lie in a few places and run out. The hills are full of copper, which ships come for from beyond the sea, and tin comes with them,
as do raiders and corsairs; smelting strips the
woods for charcoal, coins are struck from real metal and salt keeps food. Slaves and
convicts are sent down the mines first, where shafts fall in and drive them to run or revolt.
Early iron is worse than bronze but cheap, so it arms the many while the great keep their
bronze, until some smith works out steel.
Smiths make tools of copper, bronze and iron for farmers, miners and builders, which
bring in more grain and ore, open up heavy forest ground, and wear out.
Camps barter food for tools, garments, wool and cloth, their porters wear tracks into roads where
markets grow, and highwaymen lie in wait to take a toll or the whole load.
In time coins are struck and each market has its own prices; craftsmen form guilds, scribes
orders that reach across borders, and the rich merchant houses that buy cheap and sell dear.
The land is a hex map about the size of Cyprus, with plains, forest, hills,
mountains, desert and sea, rivers along the hex edges and an island or two across
a strait. People invent boats to cross it, then sails and ships, build bridges over the
rivers and water mills beside them. Later come written law, clerks, paved roads and aqueducts, and in towns baths, arenas, forums and great temples.
The island is something like Cyprus long ago: its peoples speak tongues after those of the Bronze
Age eastern Mediterranean, take up the old cults of their gods, turn to the storm god for rain and to another in
childbirth until two storm gods pass for one, and trade with and fear lands like
Ugarit, Kemet and Keftiu.
Run it many times and watch which individual and cultural traits win out.

See [DESIGN.md](DESIGN.md) for how the simulation works.

## Getting started

### Prerequisites

Rust (stable). With [mise](https://mise.jdx.dev): `mise install` in this folder.
Otherwise install it with [rustup](https://rustup.rs).

### Running

```
cargo run --release
```

This starts four founding tribes of 20 hunter-gatherers, each with its own language and customs, far apart on an 18×18 hex map, runs 100 years and prints a report.

While it runs, a line comes on stderr every hundred years, and every ten seconds when those are slow: the year, the living, the tribes, the latest age reached and roughly how long is left. Ctrl-C (or `kill`) ends the run with the year it is in, and the report, `--csv` and `--chronicle` are still written for the years run; with several runs, those not yet begun are left out. A second Ctrl-C stops at once. This is on Unix only. GNU `timeout` signals twice, which counts as a second Ctrl-C: use `timeout --foreground -s INT`. If you pipe the report into another program, Ctrl-C reaches that too, so send it to a file instead.

Useful options:

```
cargo run --release -- --help

# A bigger world for longer
cargo run --release -- --capacity 3000 --grid 16 --population 50 --years 2000

# Long runs say how they are getting on, on stderr; this keeps them quiet
cargo run --release -- --years 2000 --no-progress

# The land is --grid parcels to a side (18, or 12 with --no-terrain)

# Two founding tribes far apart, or a single one
cargo run --release -- --tribes 2 --years 500
cargo run --release -- --tribes 1 --grid 8 --capacity 300 --years 500

# Start half or all founding tribes already farming
cargo run --release -- --farming-tribes 2
cargo run --release -- --farming-tribes 4

# Begin in a later age: neolithic, copper, bronze or iron. All farm, unless --farming-tribes
# says how many do, and the rest are foragers of the Stone Age
cargo run --release -- --start-age bronze
cargo run --release -- --start-age iron --farming-tribes 2

# Begin at a real place and time: Greece and the Aegean in 1700 BC, with Minoans on Crete, Mycenaeans in the
# Argolid and Thessaly, and Luwians in Anatolia (see Historical starts in DESIGN.md for how to write another)
cargo run --release -- --start greece --years 150

# Or Italy in 750 BC, in the first years of Rome, with Etruscans, Umbrians, Samnites, Greeks, Phoenicians and others
cargo run --release -- --start italy --years 150

# Two founding tribes that farm and two that arrive with their herds
cargo run --release -- --farming-tribes 2 --pastoral-tribes 2

# Which founding tribes win? 200 runs, with what the winners had in common
cargo run --release -- --runs 200 --years 500

# Compare every election method, 100 runs each (in parallel), saving yearly data
cargo run --release -- --election all --runs 100 --years 500 --csv runs.csv

# Write the run as a history to read in a browser: a map to replay year by year, peoples through time, annals, feuds and lives
cargo run --release -- --years 500 --chronicle chronicle.html

# Step into the world: acts of god from a file, each done before the month it names (see Acts of god below)
cargo run --release -- --years 300 --acts acts.txt --chronicle chronicle.html

# Write a world down as its settings, seed and acts, and run it again from that
cargo run --release -- --years 300 --seed 7 --acts acts.txt --save-world world.txt
cargo run --release -- --load-world world.txt --years 500

# A flat grid of squares: no seas, rivers, mountains, boats or water mills
cargo run --release -- --no-terrain

# Experiments: force a food policy, turn off challenges or theft, or keep everyone foraging
cargo run --release -- --policy need --no-challenges
cargo run --release -- --runs 50 --no-crime
cargo run --release -- --no-farming
cargo run --release -- --no-fire
cargo run --release -- --no-husbandry

# Let even a small theft, a beating or adultery draw the full punishment of custom
cargo run --release -- --no-proportional-punishment

# Grass grows no richer in hills, mountains and desert, where crops do poorly
cargo run --release -- --no-marginal-grass

# Households with herds stay in their farming camps, whatever the grass is like on poorer ground nearby
cargo run --release -- --no-herding-camps

# Every animal asks as much work on poor ground as on the plains
cargo run --release -- --no-open-range

# When the grass runs short, households cull their herds right down to a few animals
cargo run --release -- --no-crowded-herds

# Hungry households eat their herds down to the last animal
cargo run --release -- --no-breeding-stock

# No horses: no riders, chariots or pack horses (also off with --no-husbandry)
cargo run --release -- --no-horses

# No views on rank of birth: no noble houses or tribes of equals (also off with --no-specialists)
cargo run --release -- --no-hierarchy

# Food is only an amount: no difference between living on meat and on grain
cargo run --release -- --no-nutrition

# Fields that never wear out
cargo run --release -- --no-soil

# Nobody gets better at their work by doing it
cargo run --release -- --no-skills

# The dead are forgotten: nobody is tied to where they lie
cargo run --release -- --no-ancestors

# Nothing is sacred: no faiths, taboos, rites, priests or monuments
cargo run --release -- --no-belief

# Nobody works out how to write: no scribes, ledgers or titles to land
cargo run --release -- --no-writing

# No pottery, irrigation, plow, masonry, wheel, calendar, physic or ironworking
cargo run --release -- --no-advanced-tech

# Writing, metalwork, masonry, the calendar and physic spread like any other technique
cargo run --release -- --no-castes

# Nobody swears themselves to a captain: no warbands, their raids, or captains who rise to be chief
cargo run --release -- --no-warbands

# Nobody is owned or bound for a debt or a fine: raiders' captives serve ten years, and
# there are no concubines, slave trade, runaways or revolts
cargo run --release -- --no-bondage

# Restore the old slaveholding and slaver ring rules
cargo run --release -- --no-provisioned-bondage

# Nobody pays anyone to tell them what is said: no spies abroad, no informants for
# bosses or chiefs, no warnings, gates opened from inside or crafts carried off
cargo run --release -- --no-spies

# Foragers hold war captives as slaves as readily as farmers and herders
cargo run --release -- --no-stores-for-slaves

# Nobody has a mother tongue of their own: no minorities, no grievance over
# foreign rule, and no breaking away over language
cargo run --release -- --no-tongues

# Every tongue and faith stays as it began: peoples long cut off from others of
# their own never come to speak a daughter tongue or keep a regional church
cargo run --release -- --no-speciation

# No barter, roads or markets, and whatever is carried abroad gets there by itself
cargo run --release -- --no-trade

# Nobody lies in wait along the roads
cargo run --release -- --no-bandits

# No coins or local prices, and no craft guilds, scribal orders or merchant houses
cargo run --release -- --no-guilds

# No ore, charcoal or salt and nobody down a mine: metal takes only work and food
cargo run --release -- --no-mining

# Iron beats bronze from the first day, at a higher price, and nobody works out steel
cargo run --release -- --no-steel

# No metal tools: knowing iron is as good as having any (also off with --no-mining)
cargo run --release -- --no-metal-tools

# Mines run out for good and worn-out weapons are lost, so in the end there is no metal
cargo run --release -- --no-lasting-metal

# Custom alone picks the next chief, nobody leaves over it, and big tribes hold
# together as well as small ones
cargo run --release -- --no-breakups

# Bands too small to go on never join a neighbour
cargo run --release -- --no-joining

# Exiles nobody takes in die at once instead of living on in the wild
cargo run --release -- --no-outcasts

# Everyone steals alone, and outcasts don't rob camps
cargo run --release -- --no-crews

# Heads of networks don't order thefts or take food for protection
cargo run --release -- --no-bosses

# Nobody bands together against a boss
cargo run --release -- --no-crackdowns

# Gangs leave each other alone
cargo run --release -- --no-turf

# No murder for gain, no kidnapping for ransom or sale (also off with --no-crime)
cargo run --release -- --no-murder --no-kidnapping

# No games for stakes, and no company for sale in taverns or elsewhere (also off with --no-crime)
cargo run --release -- --no-gambling --no-prostitution

# No slavers' guilds, no tolls or smuggling, no hired bands, and nobody steals at court
cargo run --release -- --no-slavers --no-tolls --no-mercenaries --no-embezzlement

# No beer: no taverns or credit from their keepers, and no feasts (also off with --no-advanced-tech)
cargo run --release -- --no-brewing

# A ruler who would shut a tavern or a house for games just does, and takes a flat share: no warnings,
# licences, gifts, patrons, hearings, riots or appeals
cargo run --release -- --no-recourse

# The well-off give no private feasts, buy no horses for show, give nothing to temples or
# scribes, pay no bride price or dowry and bury nothing with their dead
cargo run --release -- --no-patronage

# Nobody stakes coin on a merchant house's voyage, or pays for another's raid or bandit hunt
cargo run --release -- --no-risk-capital

# As warm in the north as in the south, and everybody made for it alike
cargo run --release -- --no-climate

# Nobody keeps going longer or is more sparing with food than others, and heavy work
# takes no extra food
cargo run --release -- --no-physique

# Everybody gets as much out of grain, and takes beer as well (also off with --no-nutrition)
cargo run --release -- --no-dietary-genes

# People copy nobody's views but their parents' and their patron's
cargo run --release -- --no-imitation

# Everyone goes along to the last, and peoples grow alike over the centuries
cargo run --release -- --no-distinct

# Chiefs share out food as they were born to, however badly it goes
cargo run --release -- --no-lessons

# Everybody is faithful, marriages last, and every child is its father's
cargo run --release -- --no-affairs

# Nobody keeps food underground, and pots hold as much as anyone likes
cargo run --release -- --no-pits

# Farmers grow nothing but grain, or crops never fall to blight
cargo run --release -- --no-crop-diversity
cargo run --release -- --no-blight

# No long droughts, floods, sunless years, earthquakes or wildfires
cargo run --release -- --no-disasters

# Far worse disasters, far more often: erupting volcanoes, tsunamis, drowned valleys and great earthquakes
cargo run --release -- --apocalyptic

# No ages: people may come to iron before pottery, or before they farm
cargo run --release -- --no-tech-eras

# People work things out twice as soon: from the first fields to iron and coins in a thousand years
cargo run --release -- --farming-tribes 4 --years 1000 --tech-pace 2

# Nobody builds a house: everyone lives in tents and shelters
cargo run --release -- --no-homes

# Irrigation without digging a ditch, and fields on slopes that keep their soil
cargo run --release -- --no-earthworks

# Nobody makes cheese, changes crops, plants orchards or forges heavy plows
cargo run --release -- --no-better-farming

# No steppe, and nobody who roams it
cargo run --release -- --no-nomads

# Whoever knows sheep makes woollens, and nobody weaves or dyes cloth to sell
cargo run --release -- --no-cloth

# Boats and nothing better: no sails, merchantmen or galleys
cargo run --release -- --no-ships

# No kilns, weights, written law, alphabet, clerks, paved roads or aqueducts
cargo run --release -- --no-civic

# Writing is for ledgers: no libraries, scripture, treaties, counts of heads or annals
cargo run --release -- --no-letters

# No composite bows, armor of bronze or mail, cavalry or siege engines
cargo run --release -- --no-arms

# Rulers weigh a siege as if they had to go over the walls on the first day
cargo run --release -- --no-siege-sense

# Every war is over in a day: no stone walls and no sieges
cargo run --release -- --no-sieges

# Galleys don't prey on other ships, and no people takes to the sea
cargo run --release -- --no-piracy

# No harbours or lighthouses, no battles between fleets, and a besieger's galleys shut a harbour wherever they lie
cargo run --release -- --no-naval-war

# The island is alone in the world: no ships, corsairs or raiders from beyond the sea, nobody sails away, and tin is dug at home
cargo run --release -- --no-offmap

# Great waves of peoples from beyond the sea come in a few ships each, one by one, and take some land by the beach at most
cargo run --release -- --no-sea-peoples

# A people that went over the sea owes the one it left nothing: no crowded camp sends households
# over the water to found a colony, and colonies keep no bond with their mother people
cargo run --release -- --no-colonies

# Whoever leads a sailing takes their whole following, from every camp, not just a quarter of the camp they sail from
cargo run --release -- --no-small-colonies

# Let foreign ships find the island after 60 to 160 years, regardless of copperworking or sailing on its coast
cargo run --release -- --no-coastal-readiness

# Nobody has baths, arenas, forums or great temples built for their town: no games and no pilgrims
cargo run --release -- --no-public-works

# Abroad and when they fall ill, people are on their own: nobody knows who feeds them or goes by their own people's ways
cargo run --release -- --no-belonging

# Peoples of no particular place, instead of the tongues, names, gods, ways and lands of the eastern Mediterranean long ago; and
# no hills full of copper, nor ships that come for it
cargo run --release -- --no-levant

# Everybody has one god and no other, and no two cults ever become one
cargo run --release -- --no-many-gods

# Whole followings eat from their patron's store: no food kept at each hearth, no camp granaries and no lasting customs of sharing
cargo run --release -- --no-household-stores

# Food a camp cannot carry is gone. Without this it lies where it was left, rotting fast, until its
# people haul it home, newcomers have it, or the hungry carry it off
cargo run --release -- --no-abandoned-granaries

# No god is for anything in particular, and each people starts with a single one instead of a pantheon (it needs belief and many gods)
cargo run --release -- --no-pantheons

# Foragers hire servants, form craft guilds and gather gangs as readily as townspeople: none of the three
# then needs a lasting house, stores that keep or a busy settlement
cargo run --release -- --no-settled-trades

# Every descendant of a noble house stays noble for ever, there is room for a house to every 18 grown-ups,
# and houses hold no land of the ruler (it needs hierarchy)
cargo run --release -- --no-great-houses

# A king has no more to rule with than a chief, and even most of a people would sooner walk out than
# turn their ruler out
cargo run --release -- --no-crowns

# A ruler neither sends food nor marches after a following that means to leave
cargo run --release -- --no-secession

# Rulers have no more people around them than anybody, whoever murders one is seldom looked for, and
# nobody gives up a seat before they have to
cargo run --release -- --no-guards

# Farmers' wives have a child as often as they can until their middle forties, and few live past sixty
cargo run --release -- --no-lifetimes

# The married aren't held for debts, those who are soon work them off, and raiders bring home few captives
cargo run --release -- --no-unfree

# Everybody works land of their own: nobody pays a lord a share of the harvest
cargo run --release -- --no-tenants

# A noble name costs nothing to keep up, and commoners rule and govern as readily as nobles (it needs hierarchy)
cargo run --release -- --no-gentry

# Nobles needn't have anybody work for them, and rulers give them no dues (it needs gentry)
cargo run --release -- --no-manors

# Rulers put nothing by for kin from the seat's coin or the camp granary (privy needs hierarchy)
cargo run --release -- --no-privy

# Great houses buy no land of their own to let, and lose none when thrown out (it needs hierarchy and tenants)
cargo run --release -- --no-house-estates

# The grasping great put the bound to no more land than feeds them, turn no tenants out, and nobody
# votes or fights over land and debts or strikes them off (latifundia needs house estates)
cargo run --release -- --no-latifundia

# Farmers go to war at any time of year, and nobody misses them at home
cargo run --release -- --no-levies

# No ruler keeps soldiers all year round: whoever fights in a war turns out for it
cargo run --release -- --no-standing-armies

# Turn off field damage, campaign rations, sickness carried by armies and war aftermath tallies
cargo run --release -- --no-war-ravages

# Keep the old muster, retainer and battle casualty rules
cargo run --release -- --no-war-scale

# No priests who come over the sea with the god of their land and stay to preach it (they need the world beyond the sea, belief and many gods)
cargo run --release -- --no-foreign-priests

# No island-born missions, doctrinal branches, or disputes between those branches
cargo run --release -- --no-universal-faiths

# No schools of physic, law or philosophy in towns with a library and patrons, nor the physicians, jurists and doubters they teach
cargo run --release -- --no-academies

# No foreign warbands in the pay of chiefs
cargo run --release -- --no-companies

# Only chiefs: no kings, councils, merchant republics, temples or leagues, and no governors, royal marriages or hostages
cargo run --release -- --no-statecraft

# Temples, rulers and nobles leave each other be: no temple taxes or seizures, nobody put out of the
# temple or buying its blessing, no priest torn between a great house and their calling
cargo run --release -- --no-temple-politics

# The seat is filled as it was founded to be, priests need no temple or records to rule, and a
# rule that is ended or not given up leaves only a chief. With only --no-statecraft, how the seat
# is filled still changes with how people live
cargo run --release -- --no-polities

# Nobody goes to war with their own people over a seat: rivals settle it in a day, those who lost one
# never come back for it, whoever wins lets them live, and plotters know all about the guards
cargo run --release -- --no-civil-war

# Ambition is inherited from parents like every other trait instead of drawn at random for each person
cargo run --release -- --no-random-ambition

# Nobody is called anything but their name: no nicknames earned by deeds, such as the Conqueror,
# the Old or the Kinslayer, in the chronicle, the report or the live view
cargo run --release -- --no-epithets

# No poets: nobody makes songs of battles, feuds or rulers, keeps a poet at court, or mocks a chief in verse
cargo run --release -- --no-bards

# Unmarried, ambitious men never strike out as adventurers to settle, seize land, conquer a seat,
# or sail over the horizon for fortune, and kings take no extra wives beyond ordinary standing
cargo run --release -- --no-adventurers

# Writing, masonry, written law, the alphabet and clerks can come before a people has the metal of their age
cargo run --release -- --no-late-letters

# Anybody with 14 months of food put by is rich enough for a great house, however well off their neighbours are
cargo run --release -- --no-rich-by-neighbours

# Herding peoples weigh land only by its wild food and fields, so pasture never draws them anywhere
cargo run --release -- --no-pasture-appeal

# Herders stand and fight for their animals when raiders come, and lose them with the rest of the camp
cargo run --release -- --no-herds-flee

# Herds graze only around their camp the year round, and die off when its grass fails in the lean months
cargo run --release -- --no-transhumance

# A free miner taken on as a smith, priest or scribe keeps the month's mine time on top of the service
cargo run --release -- --no-leave-the-mine

# Conception is rolled on a whole-number die that falls one point short and never gives a chance under one in a hundred
cargo run --release -- --no-even-odds

# A herbalist, a roof or servants can carry someone on past the last age
cargo run --release -- --no-age-cap

# Those killed earlier in the month still eat, age and are counted until their tribe buries them
cargo run --release -- --no-dead-at-rest

# A people can give up the parcel some of them are camped on when it shifts its land
cargo run --release -- --no-keep-camp

# Tribute goes to an overlord's chief who fell earlier in the month
cargo run --release -- --no-living-lord

# Captains go raiding while their people besiege a town or are besieged
cargo run --release -- --no-siege-truce

# A spouse held in bondage goes with their household to another people, which frees them
cargo run --release -- --no-bonds-hold

# Restore the old siege annals and let uncrewed or short-range galleys shut a harbour
cargo run --release -- --no-one-reach

# A people needs 48 grown-ups for a standing army, not the 40 its rule names
cargo run --release -- --no-army-floor

# A standing army follows any leader's war party, and spares farmers the call in a rival's wars too
cargo run --release -- --no-rulers-army

# A lord who works the bound reckons the plots they want from whatever camp was last looked at
cargo run --release -- --no-lords-camp

# Tenants killed earlier in the month can still be turned off a lord's land and counted as displaced
cargo run --release -- --no-living-tenants

# A school can take as its master someone still studying at another school
cargo run --release -- --no-one-school

# No seats of power or subject peoples. Bands part as readily among farmers as among hunters.
cargo run --release -- --no-realms

# Use the old village split rule, which counts the whole people and can split settled land.
cargo run --release -- --no-village-frontier

# Governors keep only their customary share and buy no following of their own, never march on the
# seat, and no grain is sent from the provinces to feed a large seat
cargo run --release -- --no-satraps

# Every estate goes whole to the eldest child, son or daughter alike: no shared farms, no land kept
# for sons and no dowries
cargo run --release -- --no-inheritance

# The land heals from everything: no salt in watered fields, no soil washed off bare slopes, and
# woods always grow back
cargo run --release -- --no-scars

# Every child born is raised, and nobody takes in an orphan as their own
cargo run --release -- --no-family-size

# Whoever is the nearest boss above both sides judges every theft and beating: no elders, priests or
# royal judges hear cases, and nobody appeals
cargo run --release -- --no-courts

# A judge weighs only what there is to show: no oaths, oath-helpers or ordeals, every witness counts
# alike, and nobody finds sanctuary at an altar
cargo run --release -- --no-procedure

# Nobody gives a beast or buries metal to the gods, and nobody is killed at a ruler's funeral
cargo run --release -- --no-sacrifice

# Only thefts, violence, adultery and quarrels over fields come before a judge, and every people
# punishes alike: pay it back, a beating, exile or death as the harshness of custom rises
cargo run --release -- --no-wrongs

# Nobody blames a death, a failed harvest or a dead herd on witchcraft: no accusations, nobody driven out or killed as a witch
cargo run --release -- --no-witchcraft

# No faith holds a view of what becomes of the dead: nobody fights harder for a hall of the brave or
# fears judgement, graves get what custom gives them, and no ruler builds a great tomb
cargo run --release -- --no-afterlife

# Nobody leaves family and work for a life of prayer, and there are no religious orders
cargo run --release -- --no-ascetics

# No faith makes giving to the poor a duty: nobody gives to the hungry for it, patrons lend as they
# would, and temples give out no more
cargo run --release -- --no-charity

# Nobody asks the gods before a war, a move, the sowing or on taking the seat: no omens, seers or oracle shrines
cargo run --release -- --no-omens

# In a drought that kills every crop, watered fields fail with the rest
cargo run --release -- --no-irrigated-drought

# A widow can't touch her husband's fields and grain until he is buried, and merchant houses pay their dead a share
cargo run --release -- --no-living-estates

# A province resents a month of food a head as much as the loss of all it has
cargo run --release -- --no-fair-dues

# Those who raise somebody to the seat with their people go on as rivals the next day
cargo run --release -- --no-kingmakers

# Anybody may walk out of a large people without a civil war over it
cargo run --release -- --no-breakaway-wars

# When a camp has defied the chief once too often, everybody there leaves, whoever they would rather have
cargo run --release -- --no-own-minds

# Whoever leaves a people takes everyone under them from every camp, however far off
cargo run --release -- --no-stay-home

# Anybody who speaks another tongue than the ruler can lead away everyone who speaks it, however few follow them
cargo run --release -- --no-known-leaders

# People resent a ruler's tribute by how much food it comes to, not by the share it is of what they bring in
cargo run --release -- --no-fair-tribute

# Provinces far from the seat go on being another people however well they are ruled
cargo run --release -- --no-settling-in

# Governors send food as before and never call fighters in its place
cargo run --release -- --no-soldier-dues

# Service earns no citizenship and the same property test applies in every town from the start
cargo run --release -- --no-enfranchisement

# When whoever leads most of a people won't break their oath to its ruler, they all leave together
cargo run --release -- --no-kept-oaths

# Orphans stay behind when those who took them in move to another camp
cargo run --release -- --no-orphans-follow

# The CSV goes on counting the assemblies of peoples who have died out
cargo run --release -- --no-true-standing

# Nobody is better at leading a host than anyone else, and rulers lead their own wars
cargo run --release -- --no-generals

# No officers at court beside a ruler, no triumphs, and nobody is honored for life
cargo run --release -- --no-honors

# Lords ask a third of the harvest however many have no land, and have the first choice of what is
# sold; the landless are no angrier for it, and rulers give veterans none
cargo run --release -- --no-land-hunger

# Peoples beaten by raiders from far off promise them tribute too, and leave whoever they paid before
cargo run --release -- --no-within-reach

# No ruler demands tribute of a weaker neighbour out of the blue: it is asked only of those about to be attacked anyway
cargo run --release -- --no-submission

# Nobody is a citizen: no assemblies, no magistrates, and wars and hosts go as the ruler wills
cargo run --release -- --no-citizens

# Every ruler's right is held alike: priests declare nobody chosen by the gods, nobody is written
# into an older line, and rulers are tried as often however they came to the seat
cargo run --release -- --no-legitimacy

# The seat goes to the eldest child, son or daughter alike, nobody minds whether whoever they would
# back to lead is a man or a woman, and a widow minds the seat for her child no sooner than anyone
cargo run --release -- --no-descent

# Nobody swears to a ruler: whoever comes to a fight for the seat comes as they would, and the
# leaders of most of a people turn a ruler out however they had sworn
cargo run --release -- --no-oaths

# Nobody strikes a lasting bargain with the ruler or stands together against them: no altar and
# throne, no great houses sworn for exemptions, no charters for guilds
cargo run --release -- --no-alliances

# Commoners never rise together against their lords: the bitter fight one noble or leave
cargo run --release -- --no-peasant-revolts

# An empty seat is always filled at once: no years of strife between strongmen
cargo run --release -- --no-breakdown

# No ruler calls farmers up to work: walls, temples and ditches are built only by those who want them
cargo run --release -- --no-corvee

# Nobody sells bad wares or keeps count of who is honest: no names, boycotts or written complaints
cargo run --release -- --no-reputation

# The dead's debts are lost, and so is the coin of those without a spouse, a child or a chief
cargo run --release -- --no-estates

# People would as soon have food as coin, chiefs too, and guilds sit on their chests
cargo run --release -- --no-coin-first

# A coin is worth the same everywhere, however few of them there are
cargo run --release -- --no-dear-coin

# Count money in the old large coins. The chronicle, report and live view
# normally show 100 small coins per old coin. CSV keeps the old unit.
cargo run --release -- --no-small-change

# All goods get dearer and cheaper together, whoever wants them and whoever has them
cargo run --release -- --no-real-prices

# No price goes above or below what it was once allowed to, and a month of food is as good a payment to someone with a full granary as to the hungry
cargo run --release -- --no-free-prices

# Nobody takes anything but food for what they sell until someone knows coinage, and then the whole people takes coin
cargo run --release -- --no-emergent-money

# Metal and salt belong to nobody in particular: each people has one pile, sends some of its own to dig for it, and makes things out of it for whoever pays the smith
cargo run --release -- --no-own-metal

# Innkeepers want the same of everyone who borrows, merchant houses want nothing for waiting, and nobody lends coin to a neighbour
cargo run --release -- --no-interest-rates

# Coin keeps its full value at the mint, and there are no deposit banks, moneychangers or bills of exchange
cargo run --release -- --no-banking

# Nobody buys grain when it is cheap to sell it when it is dear: no hoards or granary riots
cargo run --release -- --no-speculation

# Chiefs never fix the price of grain at their markets, in coin or (before coinage) in salt, silver and the like
cargo run --release -- --no-price-fixing

# No jewelry, amber, furs, incense, spices, fine wine or glass for the rich to spend their coin on
cargo run --release -- --no-luxuries

# Nobody keeps house slaves or hires servants, and the great hold no more slaves than anyone else
cargo run --release -- --no-domestic-staff

# The land stays as empty as it used to: old sicknesses never get milder and fields take up more room
cargo run --release -- --no-density

# Avengers keep coming for a killer one at a time, however many have died of it
cargo run --release -- --no-feud-parties

# A small, quick world with parcels of the usual size
cargo run --release -- --grid 6 --across 32 --capacity 75 --tribes 2

# No tribe pays another for peace, or fights for it
cargo run --release -- --no-tributaries

# Chiefs need no surplus, nobody is born to rank, and everyone finds their own food
cargo run --release -- --no-specialists

# Being able to drink milk as an adult brings nothing
cargo run --release -- --no-lactase

# Nobody falls ill
cargo run --release -- --no-disease

# Camps never grow into villages and towns, and nobody digs drains
cargo run --release -- --no-urbanisation

# Wild food that never runs out
cargo run --release -- --no-depletion

# People work all month however much they have
cargo run --release -- --no-restraint

# Keep each tribe together, foraging all its land alike, instead of in camps
cargo run --release -- --no-camps
```

### Acts of god

`--acts FILE` gives a world a list of things to do to it, one to a line, each done between
months, before the month it names, and nothing else reaches into it. Blank lines and anything after
`#` are passed over. A line is `WHEN ACT ...`, where `WHEN` is a month counted from the start (`130`
or `m130`) or a year (`y10`, the same as `120`):

```
y10 drought tribe 2 years 3   # a drought over the land the people numbered 2 hold then
y12 plenty all                # a year of plenty over all the land (years 1 if not given)
y12 drought near 4,5 years 2  # over the country within 3 parcels of column 4, row 5
y20 strike person 1534        # strike someone down
y20 strike chief 0            # strike down whoever leads people 0 then
y21 heal person 88            # cure someone of sickness and wounds
y30 teach person 88 pottery   # teach someone a technique, by its name
y30 teach tribe 2 the plow    # every grown-up of a people who knows what it builds on
y40 strangers 20 at 4,5       # 2 to 200 strangers come to open land and become a people
```

**Live a life** on the page lets you choose one of the people there and spend up to twenty days
of each month as you please. Save the story to play it back. The same commands go in `--acts FILE`.
The numbers are those of people alive then, of a people for a raid or a move across the border,
or of a god for worship. The page shows what you can do where you live. A farmer must remember
to sow in season. You can work on a house, tend a herd, make goods and trade with your neighbours.

**Walk around your camp**, on the same page, puts you on the ground among your neighbours. Move a
square at a time with the arrow keys or W A S D, or press the square, person or place you want to go
to. E speaks to whoever is near, + and - bring the camp closer or farther, and Escape goes back.

In a story, `do visit 42` walks to the camp on parcel 42. The days pay for both ways. Use
`do return` to come home, or stay until the month turns. Among another people you can talk,
give food, buy, sell or fight. Where the two peoples are enemies you may be set upon.
A house opens to its own, to close kin among your people, or if a grown person there holds
you in enough regard. Looking inside costs nothing.

`do fight 8` settles a quarrel at once. With `do challenge 8` the same day buys the whole
fight, blow by blow. Use `do strike` for an even blow, `do heavy` to risk a harder one and
`do guard` to catch your breath. A heavy blow leaves you open. Either of you may die.
Use `do yield` to take a beating and live. Once they go down, choose `do spare` or `do kill`.
Letting the month turn with the fight unsettled counts as yielding.

A child can give only food of their own. A feast waits until there is enough food to be had.
Your story tells you when followers leave and where a sudden loss of food can be traced.
Before you go for the seat, see who is likely to stand with you. Others who follow the same
patron may take your side. **World** shows who pays tribute and how many peoples are left
to win, even beyond your reach.

In the seat, open **Your rule** under **Deeds**. Decide how to share food, set dues at home
and tribute abroad, answer those who hold back and call people up to work. Where custom
allows, you can name the person you want to follow you. In a story these orders read
`do share need`, `do dues 10`, `do tribute 5`, `do buy-off 8`, `do face 8`, `do ignore 8`,
`do call`, `do heir 8` and `do heir nobody` to take back your choice.

A ruler can give these orders under **Deeds** without spending a day.

- **Standing army** — `do raise army` calls for volunteers. Pay falls due every month.
  Once the soldiers are paid, `do disband army` sends them home.
- **Soldiers for hire** — `do hire soldiers` sends for a band on your next attack.
  Use `do cancel hire` before you march. Nothing has been paid yet. The odds under **World**
  count the band available today. Some may have joined the levy by then or take the pay and stay home.
  With `do hire company` the fighters bring their families and draw pay for years.
- **Grain market** — `do cap grain` in a dearth and `do lift cap` once the decree has run its term.
- **Other faiths** — `do persecute` and `do stop persecution`.
- **The temple** — `do give temple`, `do ask blessing`, `do tax temple`, `do exempt temple`
  and `do seize temple`. If the priests put you out, `do penance` to be taken in again.

Under **Over the sea**, a ruler can try once at year's end to send households to found a
colony (`do sail`). A colony's ruler can end the bond with the mother people (`do break away`).

Under **Your standing**, put yourself forward for magistrate with `do stand`. Set your vote
on war for the next assembly with `do vote yes` or `do vote no`. To withhold your word when
a new ruler next asks for it, use `do refuse oath`. To swear to the present ruler, use `do swear`.
If sworn to a captain or ruler, `do refuse march` to stay behind next time you are called.
You risk your good name, your place in the band and your oath. Use `do march` to change your mind.

Under **Captivity**, `do escape` to try to get away once this month. If free and starving,
`do sell myself` under **Home and land** to take food now at the price of your freedom.

Up to two things a month ask for an answer, and time stops for them. Your wife may have been
with another man, a child may be ill or someone who follows you may be going hungry. A suitor may
ask, two of your neighbours may quarrel, or a friend may offer to teach you something. Each comes with
what you could do about it and what happens if you let the month pass. Someone in need whom you
leave to it will think less of you. When you go hungry yourself, `do beg 8` asks for a month's food.
In a quarrel `do mend 8 12` asks person 8 to make peace with 12, and `do back 8 12` takes 8's side.
With `--no-situations` nobody asks, and you leave or forgive a faithless spouse by nature.

When somebody is accused before you, the month stops and the case waits under **Cases to hear**.
This includes appeals, tavern debts, whether a house must close, claims for goods taken
and accusations of witchcraft. The two buttons say what a ruling means for each of these.
Find them guilty, order them only to give back what was taken, or let them go: `do guilty 1`,
`do repay 1`, `do acquit 1`. Leave it and it goes by custom next month, as all cases will if you
say so with `do hear custom` (`do hear myself` to go back). Under **World** a ruler can swear
peace with a neighbour, break it, free a people from tribute, stop paying it, or marry their kin
to another ruler's: `do peace 3`, `do breach 3`, `do free 3`, `do defy 3`, `do match 3 12 40`.
Offers from abroad wait a month for your answer, or `do decline peace 3` and `do decline match 3`.

```
y5 live 12
y5 do talk 8
y5 do gift 8 2       # two months of food
m61 do learn 8 pottery
m62 do hone hunting
m63 do work little
m64 do pray 1
m65 do tend 8        # if they are ill
y20 do demand 2      # tribute from a people, once you are chief
m64 do offer 1
m65 do make bows
m66 do buy 8 food
m67 live nobody
```

Or play one of their gods, who is prayed to and pays for every answer out of its power (see Playing a
god in `DESIGN.md`). These are what the page writes down when you do so there:

```
y5 play 8            # be the god numbered 8 from now on; 0 stops
m69 answer 41        # give person 41 what they pray to you for
m69 instead 41       # or give the other answer about the hunt, love, a first child or the chief
m69 console 41       # or send them a dream instead
m69 trade 41         # or take their life for the one they beg for
m80 humble 52        # lay whoever wronged person 52 low for a while
m80 avenge 52        # or strike them down
y9 sign 2 bad        # for a year the signs people 2 reads are bad (or good)
y9 bless 2           # a year of plenty over their land
y30 challenge storm  # contend for storm, sun, grain, love, war, healing, crafts, sea, wild or dead
```

A hunter can ask for game and come away with a steadier hand. A man turned away may catch
her eye or turn his thoughts elsewhere. A couple hoping for a child may find food put by instead.
And the glory a rival asks for can go to the chief. The page gives the price of each answer.
In 30 years apiece as 40 gods of foragers, passing illnesses fell from 33% of the prayers shown
when time stopped to 16% (see `DESIGN.md`).

People and peoples go by the numbers the chronicle gives them (`{p1534}`, `{t2}`). A drought or
year of plenty lasts the rest of the year it falls in and then as many more as it has years less
one. An act that makes no sense is refused with the reason, on stderr and in the report: the dead,
the unborn, anyone or any people that never was or is gone, the sick who are well, a technique
someone knows already or lacks what it builds on (or that a world without it can't have), strangers
on land that is held, on the sea or off the map. With no acts, a world is the same as without
`--acts`. `--save-world FILE` writes the settings it was given (not where its output goes), its seed
and its acts, as text; `--load-world FILE` runs it again, and whatever else is given goes over what
the file says, with any `--acts` after its own. The form `--load-world=FILE` works too. A saved
world cannot tell the next run which files to read or write.

## Watch it live

```sh
rustup target add wasm32-unknown-unknown   # once
./live.sh                                  # writes target/live.html
```

Open `target/live.html` in a browser: the simulation runs inside the page. Play,
pause, step or change speed, and click a people or a parcel to see more. The **Chronicle**
tab tells the history of the world so far, and dragging along the line of years at the foot of
the page looks back at it. World 7
there is the same world as `--seed 7` here with the usual settings. The lists beside it start a
world with farmers or herders instead, on a small or large land, or with research at another pace,
and the box makes it apocalyptic; the line at the foot gives the same world's command line.

**Play a god** makes you one of the gods people worship there. Time stops when somebody prays to you for something
grave, and you choose how to answer. *Save this story* writes the game down for `--load-world`.

`--chronicle FILE.html` writes the same page for a finished run, with nothing to build first.

Runs are reproducible: the same `--seed` gives the same result.

### Tests

```
cargo test
```

The original 2019 Python version is kept in [`legacy/`](legacy/).

## Contributing

Please read [CONTRIBUTING.md](CONTRIBUTING.md) for details on the process for submitting pull requests.

## Authors

* **Emanuel Neves** - *Owner* - [emanueln](https://github.com/emanueln)

See also the list of [contributors](https://github.com/emanueln/umarete/graphs/contributors) who participated in this project.

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details
