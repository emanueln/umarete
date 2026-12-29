# Design

The goal: let individual traits (genes) and cultural traits (how a tribe is run)
compete, and run the simulation long and often enough to see which ones win.

All ages are in **months**. A sim is created at conception, born at 9, forages
from 69 (~6 years), and is an adult at 201 (~17). From 40 years, the monthly
chance of dying of old age rises exponentially, more slowly with high
constitution and faster with high fertility. Nobody lives past 90. Mothers can
die in childbirth (about 2%, lower with constitution).

## Genes

Fifteen traits:

| Trait | Effect |
| --- | --- |
| `intelligence` | Knowing the land and what it offers (all foraging effort, and aptitude at small game and plants); how fast practice builds skill (0.5x to 1.5x); picking up techniques from others; keeping records; being taken on as an apprentice; with `inventiveness`, the odds that tinkering ends in a breakthrough |
| `attractiveness` | Mate choice; appeal in votes |
| `libido` | Lowers how picky a sim is about partners; the couple's libido raises the chance to conceive |
| `strength` | Hunting (more food); duel damage; combat power. Costs food (metabolism) |
| `dexterity` | Hunting (more food); duel roll bonus; combat power |
| `constitution` | Survives more food debt, ages slower, safer childbirth; duel health and stamina; combat power. Costs food (metabolism) |
| `ambition` | Above 50: can lead and challenge. Drives challenges and kin-first chiefs. By default drawn as the mean of 4 uniform rolls (`1..=100`, mean 50.5, SD ~14.3) on `World::ambition_rng` for each person rather than inherited (`--no-random-ambition` restores Mendelian inheritance) |
| `generosity` | Patrons share surplus with clients; appeal as a patron and in votes; a generous chief shares by need or equally |
| `loyalty` | Turning out for one's patron and relatives; sticking with a patron; dues to a patron |
| `parental_investment` | Food held back for one's own children; spacing between births |
| `fertility` | Chance to conceive (0.5x to 1.5x), but a faster-ageing body |
| `kin_preference` | Favour relatives as patrons, in votes, in fights and in sharing; kin-first chiefs; less teaching of outsiders and less welcome for refugees; a kin-centred tribe attacks related tribes less, and fights them more gently and strangers more fiercely, and a relative among the attackers may save a defeated person |
| `inventiveness` | How often a sim tinkers (time and food) and, averaged with `intelligence`, the tiny chance of inventing a technique: original breakthroughs, not learning what others know |
| `tradition` | How closely a child's views of the customs keep to their parents': at 0 they stray by up to ±0.3, at 100 not at all |
| `dimorphism` | Expressed only in men: +0.4 strength per point. Women carry and pass it on |

Apart from these, a single gene decides who can drink milk as an adult (see Herding),
and some more traits lie outside the genome, so that they can draw their own random
numbers and be switched off without a trace. They are made up and handed down the
same way (`genes::Polygene`), and everyone is a middling 50 where they are off:

| Trait | Effect |
| --- | --- |
| `hardiness` | The climate a body is made for: 26 °C over the year at 0, 14 at 50, 2 at 100. Far from it people eat more, have fewer children and die of sickness more (see Warm and cold country) |
| `endurance` | Less time lost to walking, more big game, more done in a field, less food burnt on heavy work, and fresher after a march, with no more strength in a fight. Starves sooner (see What bodies can do) |
| `thrift` | Burns less food and survives more food debt, but conceives less readily and likes it warmer (see What bodies can do) |
| `starch` | How much someone gets out of grain (see What guts are made for) |
| `tolerance` | How well someone takes beer (see What guts are made for) |
| `conformity` | Taking after most people around, at 100, or whoever does best, at 0 (see Taking after others) |
| `fidelity` | Staying with whoever one married: fewer affairs, and marriages that last (see Affairs and doubtful fathers) |

The report has the mean of each among the founders of every people and in the tribes
that descend from it.

**Random ambition**: By default (`--no-random-ambition` restores Mendelian
inheritance), each person's `ambition` is drawn once in `World::add_sim` from
`World::ambition_rng` as the mean of four uniform `1..=100` rolls (mean 50.5,
SD ~14.3, matching a 4-locus trait's spread without letting selection push it
down). An earlier single uniform draw (SD ~28.9) put too many people in the
extreme tail. Offmap arrivals whose sex is flipped keep the ambition already
drawn. Over 4 small 400-year worlds (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2 --tech-pace 2`, seeds 1–4):

| Seed | Mode | Pop | Ambition | Challenges | Contested | Duels / coups | Rule by force | `stayed` / `kept_on` |
| ---: | --- | ---: | ---: | --- | ---: | --- | ---: | --- |
| 1 | off | 4,307 | 33.26 | 61 (70%) | 13 | 42 / 44 | 10 | 0 / 0 |
| 1 | on | 4,947 | 50.49 | 170 (72%) | 32 | 344 / 119 | 55 | 3 / 1 |
| 2 | off | 4,354 | 34.83 | 39 (77%) | 10 | 24 / 30 | 20 | 0 / 0 |
| 2 | on | 356 | 50.35 | 41 (78%) | 20 | 80 / 31 | 0 | 0 / 0 |
| 3 | off | 3,651 | 50.23 | 47 (57%) | 12 | 170 / 25 | 4 | 0 / 0 |
| 3 | on | 2,511 | 50.44 | 66 (67%) | 18 | 176 / 42 | 2 | 0 / 0 |
| 4 | off | 1,663 | 47.06 | 85 (68%) | 18 | 146 / 60 | 7 | 0 / 0 |
| 4 | on | 1,508 | 50.18 | 34 (71%) | 6 | 93 / 22 | 1 | 0 / 0 |

Each trait is controlled by 4 genes with two alleles each (one from each parent).
The trait value is the sum of the alleles, scaled to 0–100. A child gets one
random allele per gene from each parent, and each allele has a small chance to
mutate (`--mutation-rate`).

**Sex differences**: `dimorphism` genes are sex-limited: men express them as
extra strength (`strength + 0.4 × dimorphism`, up to 150), women carry them
silently. Founders start with dimorphism around 60, so men start about 25
points stronger (humans were already a dimorphic species), and the gap can
grow or shrink under selection. Extra strength costs men food (metabolism).
In runs men end about 1.6 times as strong as women on average.

The Python version gave children the *average* of their parents' genes. That
blending wipes out variation within a few generations, which is why every sim
ended up with identical stats. Mendelian inheritance keeps variation alive.

## A land grid

Everyone starts out as a hunter-gatherer; farming has to be invented (see Farming).

The land is `--grid` × `--grid` parcels: hexes with terrain on them (see
Terrain, hex map and rivers), or with `--no-terrain` plain squares. Each parcel has a
**fertility** (smoothed noise, so good and poor land come in patches, normalised
so the average parcel of land is 1) and each year a **weather** factor. Weather comes
in regions about 4 parcels across: each year draws a regional anomaly of up to
±35% (a coarse random field, interpolated) plus ±10% local noise, and 40% of
last year's anomaly carries over, so dry years can follow each other (for droughts that
last much longer see Disasters). Nearby
parcels share their good and bad years; distant regions mostly don't. A parcel feeds `fertility × weather × capacity / parcels` people
that year, and a tribe's territory is the sum over the parcels it holds, so
food really does come from the land. `--capacity` is what the whole grid feeds
in an average year.

Each founding tribe settles a fertile parcel and enough land around it to feed
1.5 times their number. After that:

- A **crowded** tribe (more people than 80% of its territory feeds) claims the
  best open parcel on its border.
- Once a year a tribe may **shift its range**: give up its poorest parcel for a
  clearly better open one on its border.
- A faction that **splits off** strikes out for open land nearby if there is any
  (a migration), or else carves a share of the parent's parcels in proportion to
  its numbers. Relations between the two start at neutral.
- A tribe that dies out leaves its parcels open.

## Terrain, hex map and rivers

**The grid.** By default the map is `--grid` × `--grid` pointy-top hexes, odd
rows shifted half a hex to the right (odd-r), 18 to a side if not given. It is
96,000 m across unless `--across` says otherwise, about the size of Cyprus, so a hex is as many metres as that over `grid`
wide (`parcel_meters`; 5.3 km at 18) and covers `width² × 0.866` km² (about
24.6). Each has six neighbours. Steps between parcels (`Land::distance`) are the
shortest way over land (`land_dist`): the sea is out of reach, and so is
anything on the far side of it. `hex_distance` is the count as the crow flies.
`--no-terrain` gives the flat map of squares from before, 12 × 12 if `--grid` is
not given, with no sea, rivers, mountains, boats or water mills.

**Making a map** (`terrain.rs`) draws from its own random stream
(`TERRAIN_STREAM`). The sea covers about 23% of the map. Of the land about 10%
is mountain, 10% desert, 14% hills, 22.5% forest and the rest plains. A ridge
with a pass or two of hills crosses the middle of the mainland, the desert lies
in its rain shadow, and woods grow in clusters. A map 12 to 15 to a side has one
island in a corner, and one of 16 or more has one or two, each of at least 16
parcels, behind a strait one parcel wide and here and there two. Smaller maps
have none. Up to 100 maps are tried for one with every share
within 2.1 points, 9% to 17% of the land on a river, and no land cut off but the
islands; maps under 12 take the first.

**Capacity.** `--capacity` is shared over the land alone: the sea has no
fertility, wild food or grass. Riverbanks are 1.1x as fertile, before fertility
is normalised to average 1 over the land. Wild food is rescaled too, so the kind
of ground moves it around without changing the map's total. Crops and pasture
are not rescaled.

| Ground | Wild food: big game / small game and fish / plants | Crops | Pasture: goats / cattle | Step | Defence |
| --- | --- | --- | --- | --- | --- |
| plains | 1 / 1 / 1 | 1.15 | 1.2 / 1.2 | 1 | 1 |
| forest | 1.35 / 1 / 1.3 | 0.85 | 1 / 1 | 1 | 1 |
| hills | 1.1 / 1 / 0.85 | 0.75 | 1.2 / 1.2 | 1.2 | 1.15 |
| mountain | 0.85 / 0.85 / 0.4 | 0.2 | 1.1 / 1.1 | 1.8 | 1.3 |
| desert | 0.45 / 0.45 / 0.3 | 0.25 (0.85 on a river) | 1.3 / 0.5 | 1.6 | 1 |
| sea | none | none | none | 1.2, in boats only | |

The wild food figures are multipliers on the parcel's mix before rescaling.
Small game and fish are 1.4x as plentiful on a coast, or else 1.35x on a river.
Wild grain is 1.4x as likely to rank among the quarter of land parcels that have
it on a river, or else 1.2x on the plains. Grass in the mountains swings ±90%
with the seasons.

**Farming** is more intensive than on squares. A plot takes the place of a
quarter as much wild food (`HEX_PER_PLOT`: 0.0625 people, not 0.25) and yields
1.3x as much (`HEX_HARVEST`). Up to 75% of a plains hex can be cleared, and of a
forest, hills or desert hex on a river; elsewhere 60%.

**Rivers** run along the edges between hexes, not through them (`river_edge`),
from the hills or mountains down to the sea: one on the mainland, or with a 75%
chance two on a map of 16 or more. A parcel with a river on any side is a
riverbank:

- it is 1.1x as fertile, and its crops yield another 1.45x (a desert there
  counts as 0.85 first);
- it has more fish (above), and only 85% of the waste left there stays;
- a step along the bank costs at most 0.65, or 0.55 with boats, and a load loses
  0.75x as much;
- wading across adds 0.45 to a step and makes a load lose 1.25x as much;
- defenders are 1.25x as strong (`RIVER_LINE`) if every shortest way to them
  ends by wading. A bridge or a way round by dry land or sea takes this away.

**Bridges** (`bridge_edge`) need trade to be on. Each month a tribe with a grown
member who knows fortifications, or with a mason, looks for the busiest river
edge by its land that has at least a track on one bank and no bridge on either
(two tracks before one), among those for which three fit, unstarved adults are
camped within 2 steps. They build it with a 6% chance (9% with a mason), at 0.2 months of food each. A step over a
bridge costs at most 0.85 and loses the usual amount. A bridge on land nobody
owns, with little wear on both banks (under 0.05), falls with a chance of 1 in
60 a month, half that if a tribe with a mason holds land beside it.

**Water mills** take the advanced technique of the same name (see Technology),
so `--no-advanced-tech` or `--no-camps` leaves them out. Someone camped on a
riverbank whose tribe knows how gives up to 30% of their free time to the mill
there, if they are fed well enough to train and are not a specialist, bound or
an outcast. It takes 8 work-months (fewer with a mason), at the same food cost
per month as training. A finished mill takes 0.05 of a month to keep up. It
stops as soon as a month passes without that, and loses 0.008 a month (half on
land of a tribe with a mason) until seen to; below 0.25, finishing it again
counts as building a new one. A household camped by a working mill needs 0.75x
the labour for its plots and gets 1.2x the grain.

**Boats** are a technique that only exists on a terrain map. A tribe **sails**
when at least 2 of its adults, and at least 15% of them, know it. With boats,
people cross 1 or 2 parcels of sea from coast to coast (`sea_links`), to another
landmass or a long way round: they claim land there (rated 0.8x), trade, raid,
fight and intermarry, and camps count the way over water if it is shorter. No
way by boat, for goods or for camps (`boat_distance`), crosses more than 2
parcels of sea in a row. Tribes facing each other across a strait are neighbours
if either sails. Trade, attacks and claims need boats of one's own; tribute owed
over the sea waits for them. But either side's boats ferry people: when one
sails, migrants, brides, exiles and specialists cross to or from the other. A
war party also needs boats if there is sea between the camp its leader sets out
from and where it strikes, whatever other land the tribe holds. In a tribe
without boats nobody moves camp over the water to follow a patron, spouse, holder
or parent, except a child with its mother, or someone ferried to a tribe that
has no land on their side. Sickness passes between gift partners in tribes on
opposite shores only while one of the two sails. When an island people and the
mainland are first in touch this way, the annals record that the founding lines
have met.

**The mountains are cold.** Someone camped there with no garment eats 1.18x as
much (`MOUNTAIN_COLD`), or by how far they are made for the cold where the climate
matters (see Warm and cold country). Unless 40% of a tribe's adults are clothed, mountain
ground looks a quarter as good to it for claims and camps. A tribe also weighs
how good new ground is for crops once those with fields to their name number at
least 20% of its adults.

**High ground.** Defenders fight 1.15x as well in the hills and 1.3x in the
mountains, on top of home advantage, palisades and any river line. In a fight
for one parcel it is that parcel's ground that counts. Those caught
in an ambush get no such help.

**Founding.** Tribes never start on sea or mountain, and in a desert only by a
river. They take good ground far apart, and with three or more tribes one starts
on an island that has at least 16 parcels, if there is one.

`World::stats.terrain` counts journeys, attacks, claims, settling bands and
freed peoples that went over the sea, first contacts and the year of the first,
person-months of mountain cold, and bridges and mills built. The report has a
**Terrain** section (the living by the ground they camp on, with its area,
density and ways of life, riverbanks and islands besides) and a summary line with
the map's size and these counts, and the bridges standing and mills working.

## Warm and cold country

**How warm it is** (`climate.rs`). The top of the map is north. Every parcel has a
temperature over the year (`Land::warmth`): 14 °C in the middle row, 8 less in the
northernmost and 8 more in the southernmost, plus some smoothed noise. A coast feels
three quarters of that. On top, mountains are 6 colder, hills 2 colder and deserts 4
hotter. The seasons swing 3% further for every degree colder than 14 and less where
it is warmer, between 0.6 and 1.4 of the usual ±30%, about the same yearly average.
It changes nothing about what land yields over a year.

**What suits people.** `hardiness` puts what suits someone between 26 and 2 °C.
Nobody feels the first 2 degrees off, and a garment makes up for 5 more of cold,
though for no heat. A child is dressed if its mother is. For every degree beyond that:

- they eat 2.5% more, up to 30% (`BURDEN`)
- a woman is 3% less likely to conceive, down to half (`BARREN`)
- a sickness is 12% likelier to kill them (`FRAIL`)

This replaces the fixed cost of living in the mountains without warm clothes.

**Children** lose heat faster whatever they are made for. Until they are grown up they eat
2.5% more for every degree their country is colder than 14 °C (5 degrees less if
dressed), and 1% for every degree hotter than 22. That is reckoned apart from what
doesn't suit them (`climate::Toll`), and grown-ups pay none of it.

**Founders** are made for the parcel their people start on, give or take 25 points,
and children get their genes from both parents. In tests, peoples made for 20 °C
who are moved to 8 °C come out about 6 points hardier after 250 years, and those who
stay put don't change.

**Where people go.** A tribe looking for new ground, or a camp for somewhere to move,
values a parcel less the worse it suits its average grown-up (`Land::shelter`), down
to a little under half. Those made for the cold don't mind the mountains even
without clothes.

The report says how far founders and the living are made for the cold, what it cost
in food, and how those in the coldest and the warmest country differ. The live view
gives a parcel's temperature. The CSV has `warmth`, `hardiness` and `ill_suited`
(degrees off, beyond what is not felt), averaged over the living, and `climate_food`
so far. `--no-climate` turns all of it off: the same worlds as before there was any.

## Disasters

An ordinary bad year passes. Now and then something larger strikes (`disasters.rs`):

| | How often | Where | What it does |
| --- | --- | --- | --- |
| **Long drought** | once in 200 years | a circle over a fifth to nearly half of the map's width each way from its middle | takes 35 to 65% of what grows in the middle and less towards the edge, for 5 to 30 years |
| **Volcanic winter** | once in 500 years | everywhere | takes 35 to 60% of what grows, half of that the next year and a quarter the year after |
| **Flood** | up to 0.4% a month for each parcel by a river, in the wettest year | along the river | takes up to 90% of the crops, half of the stores and a quarter of the animals; wrecks bridges and mills, drowns people |
| **Wildfire** | up to 0.12% a month for each parcel of grass, 1.4 times that for woods, in the driest year | plains and forest | takes 80% of the crops, a quarter of the stores and half a palisade; the ground regrows as after any fire (see Wild food that runs out) |
| **Earthquake** | once in 110 years | 12 times as likely in mountains and 6 times in hills as elsewhere | ruins walls, drains, mills, monuments, bridges and mines; kills people |

**Droughts** are laid over the year's weather, so everything that goes by weather feels
them: crops, pasture, plants and game. Each year of one is 0.55 to 1.25 times as bad as
the next. Rivers run lower every year it lasts, by up to a fifth. Ditches keep 60% of the
harm of a dry year off a field, but only as long as there is water in them: after six
years or so in the middle of a drought they keep off next to nothing. Half of what is
missing comes back in each year after it. Against a dim sun ditches don't help at all.

**Floods** come when the year is more than 10% better than usual, and run on to the next
parcel along the river with up to 60%. How high they rise decides what they take. The
lower half of them leave **silt**, which makes good a quarter of what is wrong with the
soil. **Wildfires** need a year 25% worse than usual. They spread to the next parcel by
how dry it is, seldom over a river, and not to ground that has burned lately.
**Earthquakes** are mostly weak. A strong one is felt six parcels away. Where it is worst
12% of the people of a town die, 4% of those of a village and hardly anyone in a camp, and
up to 30% of those who are down a mine there.

**What people do about it** is what they do about hunger from any other cause: they move,
steal, raid, run up debts, stop paying tribute, turn on their chief, split up or die out.
Two things are added. A people that was struck **remembers** it, by how bad it was, and
its daughter peoples do too. It aims for up to twice the food put by (see Enough), sows
up to 25% more and keeps back up to two more months of grain. Half of that is gone after 20 years.
And for two years people ask what they did wrong: prophets are heard even where
the tribe holds together well, and three times as often.

Over 40 worlds of 250 years, 91% of the peoples caught in a long drought with more put by
than most were still there at its end, and 58% of the others; 86% of those with somewhere to
go, and 65% of those without. About as many people live in the first 200 years with
disasters as without. Worlds that fill up feel them more: over 1,500 years seven worlds held about
17% fewer people than the same ones without, and as many of them went hungry. Each had some 7
long droughts, 3 sunless years and 13 earthquakes, and none of them died out.

The annals name the peoples a drought finds in its way and tell when it is over. The live
view tints land in a drought, hangs a haze over a year without a summer and marks what
was struck. The report counts all of it and tells how peoples caught in a drought fared,
by whether they had more put by than most and whether there was open land within four parcels where it was less than half as bad. The CSV has
`drought` (share of what grows that is lost to drought and a dim sun, over all land),
`disasters` and `disaster_deaths` so far, and `remembered`. `--no-disasters` turns all of
it off: the same worlds as before there were any.

### Apocalyptic worlds

`--apocalyptic` makes a world in which all of this is far worse and comes far more often, with
two things more to fear, and with whole peoples setting out over the sea after the worst of it (see The world
beyond the sea). It is off in the usual world, which is the same to the last bit
as before there were apocalyptic ones: nothing more is drawn, reported or written to the
CSV. With `--no-disasters` it does nothing.

| | How often | What is different |
| --- | --- | --- |
| **Long drought** | once in 70 years, not 200 | reaches a quarter to half of the map's width; takes 45 to 75% in its middle |
| **Volcanic winter** | once in 500 years by itself, and after an eruption | takes 45 to 70%, and fades over five years: 100, 70, 45, 25 and 10% of that |
| **Flood** | 5 times as often | runs on along the river with up to 95%; drowns up to 25% where it is highest, not 5% |
| **Wildfire** | 2.5 times as often | catches the next parcel with up to 75%, not 55%; kills 2.5%, not 1% |
| **Earthquake** | once in 35 years, not 110 | felt up to 9 parcels away, not 6; breaks 1.4 times as much, up to 95%, and aqueducts too; kills up to 1% in a camp, 10% in a village, 25% in a town and 42% down a mine |
| **Eruption** | once in 130 years | see below |
| **Tsunami** | after a strong quake by the sea, and once in 150 years out of nowhere | see below |

**Valleys fill.** A flood that rises to 0.6 or more of the worst leaves the river. It gets to
each parcel of low ground next to the ones it runs along with 70%, with 60% of its force. Lesser
ones keep to their banks and leave silt, as anywhere.

**Eruptions** come from a mountain, or from a hill where there are no mountains, or from any land
at all where there is neither. Everything within 3 to 4.5 parcels is buried, the nearest worst: crops,
90% of the stores, 70% of the animals, walls, drains, mills, aqueducts, monuments, bridges, ditches,
and houses with the stores in them. Up to 60% of the people at its foot die. Wild food there is burned
and buried, and up to 80% of the soil and of the orchards is lost. Soil mends as any worn soil
does, by rest and dung. From the next year on the ash hides the sun from the whole world, by as much
as the eruption was large, unless there is worse in the air already.

**Tsunamis** follow a quake that is felt with 0.4 or more on a coast, 45% of the time, from where it is
felt most. Others come from a quake out at sea that nobody felt. A wave runs 4.5 to 7.5 parcels along
the shore and is lower the further it gets. On low ground 45% of it is left a parcel further in, and
70% up a river; two parcels in is as far as it goes, and hills stop it. It smashes the
ships that lie there, takes up to 95% of the crops, 85% of the stores and 60% of the animals, drowns up to 35%
of the people, and leaves salt that ruins up to half of the soil.

The same eight small worlds (`--grid 8 --across 42.7 --capacity 133 --farming-tribes 4`, seeds 1 to 8)
over 400 years, on average for each:

| | usual | apocalyptic |
| --- | --- | --- |
| Droughts, sunless years | 2.6, 0.6 | 6.1, 3.6 |
| Floods, wildfires | 4.9, 4.0 | 18.0, 22.1 |
| Earthquakes | 3.9 | 13.0 |
| Eruptions, tsunamis | none | 2.9, 5.9 |
| Killed there and then (least and most) | 57 (17 to 113) | 1,252 (779 to 1,795) |
| of those by quakes, waves, eruptions, floods, fires | 55, 0, 0, 1, 1 | 727, 230, 188, 84, 23 |
| People after 100, 200, 300 and 400 years | 609, 1,141, 1,221, 1,900 | 456, 671, 876, 1,230 |
| Worst fall in numbers within 15 years | 50% (35 to 65%) | 77% (52 to 92%) |
| Worlds that lasted | 8 of 8 | 8 of 8 |

Hunger after a harvest that never came takes its share on top of those killed there and then. One world
fell from hundreds to 81 people by the year 200 and had 440 again 200 years later.

Two full-size worlds of farmers (seeds 7 and 11, 400 years) had some 77 floods, 12 earthquakes, 5 or 6 eruptions
and 3 or 7 tsunamis each. These killed 778 and 2,273 people, not 89 and 22. 4,934 and 6,162 people lived there
at the end, not 8,604 and 14,069. The worst 15 years took 53% and 67% of them, not 22% and 37%. Six small worlds that began
as foragers all lasted 250 years, though the worst 15 years took a third to two thirds of their people.

The map draws a burning mountain with ash round it, and a wave on each parcel the sea came
over, for a year. The report counts both, and the ships lost. The CSV has `eruptions` and
`tsunamis` so far, in apocalyptic worlds only. The live view can be asked for one, and they
are seen in what `--chronicle` writes.

## Wild food that runs out

A parcel's wild food is made up of **big game**, **small game and fish**, and
**plants**, about 30%, 25% and 45% on average, in a mix that varies from place to place. Each
source has a stock, from 0 to 1, that shrinks with what is taken and grows back:

| Source | Growth a month when scarce | On offer when untouched |
| --- | --- | --- |
| big game | 2.5% | 3.5x what it can keep giving |
| small game and fish | 8% | 9x |
| plants | 20% | 8x |

A stock yields the most when about half full, and then what a parcel gives adds up to its
`fertility x weather` as above. Taken below that, it gives less for years:
plants recover in a couple of years, herds in decades. 1% of the difference between
neighbouring parcels wanders across each month. A tribe on
depleted land counts as more crowded, and range shifts, claims and fights over
land go by what a parcel is worth now.

**Picked over**: the ripe plants and small game around a camp run out within
weeks, long before the stocks do. Taking a whole month's offer from a parcel
strips it, a part strips that much of what was left, and 15% of what is missing
is back each month. So people never find the full 8 or 9 times day to day, but
a camp that moves to fresh ground does. Big game has only its slow stock.

**Splitting the month**: everyone divides their foraging time between the three by
the square of how well each has paid lately, times how good they are at it, times
custom. Strength and dexterity help with big game, dexterity and intelligence with
small game, intelligence with plants. Division of labour turns men towards big game
and women towards plants. Each tool serves one source, where it helps twice as
much as listed under Technology: spear-throwers and bows for big game, nets and
cordage for small game, grinding stones for plants. So better hunters and better
weapons bring in more, until the herds are gone.

**Wild grain** grows on a quarter of the parcels and makes up half the plant food
there. In the three months it is ripe, adults who know the grinding stone put it in their own
granary, where it lasts like harvested grain (see Farming) and can serve as wild
seed. Farming households eat theirs fresh, to keep it out of their seed.

`--no-depletion` turns all this off: the land then yields the same however hard it is
foraged, as described under Food.

## Camps

A tribe lives in one or more camps, each on one of its parcels. Everyone
belongs to one: children camp with whoever raises them, wives with their
husbands, and a newcomer with their patron, parents or the chief.

**Foraging**: people live off the ground around their own camp. A parcel is
about 5 km across (8 km with `--no-terrain`), so gatherers and trappers work mostly the one they camp on
(a parcel 1 step out draws them 0.3 times as much, 2 steps 0.05 times, further
not at all), while hunters stay out overnight and range up to 3 steps (0.7, 0.4
and 0.2 times). The ground around a camp is soon picked over, and camps near each other
get in each other's way.

**Walking** costs time. The land's yield already allows for ordinary walking,
so a camp on evenly good ground loses nothing. One whose surroundings are worn
out loses the difference. A field more than 2 steps from camp gets less tending
the further it is.

**Splitting**: a camp with more people than the ground at and next to it feeds
may split (20% a month outside the good season). A lieutenant leads their
followers, spouses and if need be close kin, at most half the adults, to a spot
away from the other camps. They stay in the tribe with the same patron.

**Gathering**: in the fat season the tribe gathers. Camps that fit on one
parcel's ground may join, and people of different camps meet freely. Any time
of year, a camp of fewer than 3 adults joins the nearest one.

**Moving**: once a month a camp's head compares what it can expect to eat here,
wild food in reach, less what the tribe's other camps take of it, and crops,
with parcels up to 3 steps away that no other camp is on.
It moves if another looks at least 5% better and the gain over six months beats
what moving costs: 7% of a month's foraging (2 days) for each step, and whatever food
and grain people can't carry (3 each, less room for their goods). A camp that
can expect 1.3 times what it needs doesn't look further. Nobody decides to
settle. Plenty, nearby fields and large stores each make moving not worth it.
In 48 runs of 300 years foraging camps move about 1.3 times a year, those
with a few fields 0.6 times, and those that get over half their food from
fields once in 20 years or more. Moving keeps about as many people alive as
foraging the whole territory evenly did, and leaves more wild food standing.

**Distance**:

- A camp shares food among its own: each follows the furthest of their patrons
  who camps with them, and the chief's relief reaches the chief's camp.
- Tribute is harder to collect the further off a camp is (divided by 1.1 for
  each step past the first).
- A raid falls on one camp, the best stocked, animals included. Outside the good season those
  elsewhere turn out less, the further off the fewer.
- Thieves, witnesses, suspects and teachers are found within 2 steps. Matches
  are mostly within a camp (a man meets women elsewhere 10% of months), and
  outside the good season so are challenges to a boss.
- Patrons can be chosen anywhere in the tribe, and farmers anywhere are asked
  for advice and seed: people met at the gathering.

**The chief's reach**: the chief judges people in every camp. When a punishment
(beating, exile or death) comes from another camp, the head of the accused's
camp may set it aside, more readily when far off, strong or aggrieved. What was
taken goes back regardless. The judge may fight it out, if ambitious enough and
stronger. A head who has set aside enough of the chief's word lately (about
three beatings' worth) leads their following out of the tribe as a new one, if at
least 4 adults go and 4 stay.

**Each head decides for themself** (`--no-own-minds`, `crime::sides_with`). Others in that camp who answer to nobody there
go too only if they would sooner have its head than the chief, by the lights of those who refuse a new chief: how they like
each, and a grievance of their own. Before, all of them left unasked. In 32 histories of Italy (seeds 1 to 32, 128 to 150 years)
19,068 of the 148,147 heads asked in peoples of 1,000 and more were willing, counting each every time. Camps left peoples of 200
grown and more 31 times with it and 35 without, and took 9,702 people rather than 23,085. It has shown no effect on
how large realms get: over the last 25 years the largest people held 37% with it and 40% without (p 0.41). Nor do fewer
people leave by all ways together (6.8 in 1,000 a year against 6.3, p 0.45).

**Fortifications**: a camp whose people know fortifications can raise a
palisade on its parcel in free time. At full strength it adds 30% to the
defending fighters' power when their camp is raided, and in fights over land
or conquests according to where the defenders are camped. A camp that moves
leaves its palisade behind on the old parcel, and the wall weathers away
without upkeep. Farming camps, with more free time and fields that hold them
in place, fortify sooner and more strongly.

`--no-camps` keeps each tribe together and forages its whole territory alike,
and leaves out camp palisades, for comparison.
Without camps there is no trade, and so no bandits either (see Trade, roads and
markets).

A camp that stays put and grows becomes a village, then a town, which changes
how readily it splits and moves and how high its walls can go (see Settlements).

## Settlements

Nobody founds a town. A parcel's settlement is a **camp**, a **village** or a
**town**, counted once a month after every tribe has had its turn, from everyone
camped there, children included, of any tribe but outcasts.

A camp is **settled** if at least a third of its adults live in households with
fields or grain (their own or a partner's), or its wall is at half a palisade or
more, or a finished monument stands on the parcel.

| Change | When |
| --- | --- |
| camp → village | settled, with 25 people or more |
| village → town | settled, with 50 or more |
| town → village | fewer than 38, or no longer settled |
| village → camp | fewer than 18, or no longer settled |

It goes a step a month at most, except that with fewer than 18 people a town is
a camp again at once. The gap between growing and shrinking keeps a settlement
from flickering. A people's first village and first town are chronicled.

**Holding together**:

| | camp | settled camp | village | town |
| --- | --- | --- | --- | --- |
| people before some split off, next to what the ground feeds (see Camps) | 1x | 1.25x | 1.5x | 2x |
| how much better another spot must look to move | 5% | 5% | 57.5% | 110% |

The same room counts when camps join at the gathering: together they may number
80% of it. The bar for moving is the usual 1.05 times what is at home, times 1,
1.5 or 2.

**What living together brings**:

| | camp | village | town |
| --- | --- | --- | --- |
| chance to tinker, to teach and for a child's lesson | 1x | 1.4x | 2x |
| strongest wall, next to a palisade | 1 | 1.4 | 2 |
| grain lost to spoilage | 1x | 0.8x | 0.65x |
| other stores lost | 1x | 0.85x | 0.75x |

- **Walls**: past a full palisade, each further palisade's worth takes 8
  work-months instead of 4. Defenders gain 30% per palisade, so 42% behind the
  best village wall and 60% (1.6x) behind the best town wall. A wall stronger
  than a palisade weathers 0.5% a month, half as fast. A settlement that shrinks
  gets no more from its wall than its new size can man.
- **Town workshops**: a smith in a town makes up to 4 light things a month
  instead of 3 and gets 20% further with heavy gear. Each town a tribe holds
  also adds one to the specialists it has the people for (see Specialists); what
  each employer can keep and feed is unchanged.

A camp on a village or town parcel is also a **market**, as is one on a road
(see Trade, roads and markets).

**Waste** is the filth of Sickness. Where more than 20 people of a tribe camp
together, each leaves `1 + (n - 20) / 30` times as much, so twice as much at 50
and the pile grows faster than the camp. Only those tied to the spot leave any.
Fouled ground has a **foulness** of `filth / (filth + 150)`, 0 to 1, which:

- raises the chance of everyday illness, by up to 6% a month as anywhere;
- makes everyday sickness up to 1.75 times as deadly;
- takes up to 25% of foraging, as clean water and firewood are further off.

Crowding also helps epidemics: within a village someone ill passes it on 1.3
times as readily, within a town 1.6 times.

**Sanitation** (drains, wells and latrines) is a technique that needs granaries,
thought of only by those who live in a village or town (see Technology). A
settlement's drains run from 0 to 1. At full they take away 95% of
the effective filth (in illness, deaths and foraging), and 70% of the extra
spread of epidemics. The waste itself piles up as before.

Those who know it give 30% of their free time, after any monument work, to the
drains of the parcel they camp on: in a village or town, or in a camp with at
least 60 person-months of filth. From nothing to full takes 6 work-months in a
camp, 8 in a village and 14 in a town, and each work-month costs 0.12 food, so
only those with 0.15 months or more in reserve dig. Specialists,
outcasts and those sitting out fights don't. Drains silt up by 0.8% of the whole
a month and stay on the parcel when people move on.

The report gives each tribe its villages, towns, filth and sanitation, and sums
up how many arose over the run. `--csv` adds `villages`, `towns`, `filth_mean`
and `sanitation_mean` (the last two over people in camps).

`--no-urbanisation` keeps every camp a camp: no extra room or walls, no crowding,
no sanitation. `--no-camps` does the same. `--no-disease` leaves settlements in
place and waste still piles up and cuts foraging, but nobody falls ill of it.
Working out sanitation draws its own random numbers.

Settlements are also engines of invention, since people there tinker more often.
The boost doesn't count again in the odds of working anything out. Masons make
walls and drains quicker to build and slower to decay (see Technology).

### Houses

People who have settled down (see above) build houses (`homes.rs`):

| | Takes | Shelters | Falls down untended in |
| --- | --- | --- | --- |
| **hut** of wattle and daub | nothing but hands | 40% | 5 years |
| **house of timber or mudbrick** | someone who knows fortifications or pottery | 75% | 17 years |
| **house of stone** | a mason | 100% | 44 years |

For six people that is 1, 4 and 12 months of work. A **household** lives together: a couple, their
children, those they own, and grown sons and daughters until they marry or have a house
themselves. It gives 40% of its free time to building and mending, better builders and guildsmen getting on
faster. With two months of food to spare, in store or in coin, it also
**hires neighbours**, who give half of theirs for 0.7 months of food per month of work, and their guild has its dues
of it. Those with four months put by pay for better than they know how to build. Chiefs
and nobles with that much, and anyone with 14 who is also among the best-off tenth of the households of their
people building that month (rounding up and including ties), build two and a half times as large: from room for 12 on
that is a **great house**, which adds to its owner's name. Rich goes by the neighbours, since where every
farmer's granary is full a full one is nothing grand: with four farming tribes (seed 1, 450 years) great houses
went from 4,610 of 11,976 timber and stone houses built (38%) to 2,575 of 14,405 (18%). `--no-rich-by-neighbours`
counts anybody with 14 months as rich.

**A roof** counts for what the house shelters, its condition and whether there is room
for everyone. At best it makes up for 6 degrees of cold (see Warm and cold country),
takes 30% off the danger of a sickness to small children and the old and 10% to
others, and 15% off the danger of old age. But a house can't be moved, so what it is worth
counts against leaving a camp, and an empty one falls down three times as fast.

**Who has it.** Houses go to whoever inherits the fields. Someone with more of them than
they live in sells to a household without one that can pay, or else lets it for 2% of what it
is worth a month. Where nobody keeps records, people without a house also just move into one,
soonest if its owner lives elsewhere.

**Fire.** A hearth sets a house alight about once in 550 years, four times as often in the
driest. From there it goes to the others, the more of them stand close: with ten in one
place each hut catches with a chance of about a quarter, timber less and stone hardly ever. Wells
and drains take off up to 40%. Those who lose their house lose 40% of what was in it, and some
of them their lives. **Raiders** set fire to the houses they plunder three times in ten, half
that behind a wall. What earthquakes, floods and wildfires do to stores they do to houses
half again as hard.

Over 500 years in five worlds 80% of people lived in a house. For most of that time they
were huts and later on mostly timber; a stone house takes a mason and years of
wages, and only one world in five had any by then. More than half the work was done for a wage. Fires from a
hearth took five to nine houses each and 36 at most. About 10% fewer people lived in those worlds than in the same ones
without houses: fewer children die, but the work takes food, and people stay longer
where the land around them has little left.

The report counts houses built, sold, let, taken, burned and fallen down. The CSV has `housed` (the share of
people with a roof), `roof` (how good it is) and the number of `huts`, `timber_houses` and
`stone_houses`; the live view shows them for each people. `--no-homes` turns it all off: the
same worlds as before there were houses.

## Enough

People don't forage all month if they needn't. Those who share food (a network
where it pools its food, otherwise a household) aim for this month's needs and a
fifth more, plus a third of whatever they are short of having four months put by
(less if they have more), grossed up for tribute. Each works the share of the
month that would bring that in, at what a full month has lately yielded them in
this season, and never less than a fifth. Anyone hungry, and they all work the
whole month. Ground that isn't worked keeps its stocks.

What is remembered as foraged is what a full month would have brought, so
resting isn't taken for want when deciding whether to farm.

**Restraint** is a custom like the others, 0 to 1: held by each person, passed
on with some drift, pulled about by patrons and the ruling network, and argued
over. A restrained tribe wants spare land: it counts itself crowded, when
claiming open land or fighting for a neighbour's, from 80% of what its land
feeds at no restraint down to 40% at full. It also puts up to 2 more years
between births. Once all the land is claimed, only fighting can add to a
tribe's share.

**Poaching**: a hungry adult may forage on a neighbouring tribe's parcel within
3 steps of camp, more readily the hungrier they are, the fuller the parcel is
next to home and the thinner its watch. The trip takes half the month, and what
they bring back comes out of that parcel's stock.

**Guarding**: a tribe that loses food to outsiders gives some of its foraging
time to watching, up to a fifth, and stands down as the losses stop. The watch
on a parcel is thinner the more parcels each adult has to cover and the further
it is from a camp. A poacher who is caught is driven off with nothing, sometimes
dies in the fight (more where the tribe is fierce), and relations sour. Friendly
tribes and close kin are let in. Nobody takes revenge. Poaching needs wild food
that runs out, so `--no-depletion` has none.

`--no-restraint` keeps everyone working all month, leaves the custom out and
keeps people on their own land.

**Free time and war**: after foraging, farming and tinkering, whatever share of
the month an adult has left is free time. Adults with at least 0.15 months in
reserve put it first into building any heavy war gear they know how to make
(shields, armor, bronze weapons; see Technology), drawing the food cost from
reserves as they work. An unfinished project paused when busy or hungry fades
by 2% a month. **Patron commissions** of heavy gear work like those for tools:
an adult with food to spare can pay a craftsman in their household or network
from their store to build a shield, suit of armor or bronze weapon for them
or for a client who knows how to use it. The price covers materials, upkeep
and a wage of 0.1 food per work-month; the craftsman spends free time on the
commission instead of their own gear, and the finished item goes to its
recipient. Any free time left goes into the camp's **palisade**: an adult who
knows fortifications gives half of it to raising the wall on their camp parcel
until it is full (4 work-months), and the wall weathers away by 1% a month.
Then **training for war** (driven by
the tribe's ferocity, the hostility of its neighbours, the adult's ambition or
loyalty, and whether custom has them fight), costing 0.12 food per full month
of practice. Training builds martial skill (0 to 1), adding up to 80% combat
power and +3 on duel rolls, and fades by 1.5% a month without practice. Adults
and parents with free time also pass on techniques more often (up to 4x as
often with a full month free), which keeps later crafts alive.

`--no-war-prep` leaves out the heavy war technologies and fortifications,
patron commissions of heavy gear, training for war and free-time teaching, for
comparison.

## Skill

Everyone has a skill from 0 to 1 at **hunting, gathering, farming, herding,
crafting, healing** and **fighting**. Fighting is built by training for war, as
above. The others grow with the time spent on them: a full month teaches 1/60 of
what is left to learn (1/15 for crafts and healing, which are done now and then),
from 0.5x to 1.5x of that by intelligence. All of them fade by 1/240 a month.
Children learn from the age they start foraging, faster the better a parent is at
it, and help with their parents' fields and herds. Founders start out as usual
foragers and know nothing of the rest.

What skill does is counted against the **usual** skill of those who do the work,
measured over runs, so it changes who brings in what and not how much there is:

| Skill | Usual | From novice to master |
| --- | --- | --- |
| hunting | 0.58 | 0.65x to 1.25x effort on game |
| gathering | 0.51 | 0.69x to 1.29x effort on plants |
| farming | 0.42 | 0.79x to 1.29x harvest |
| herding | 0.32 | 0.87x to 1.27x milk and wool; fewer strays, up to usual care |
| crafting | 0.32 | 0.74x to 1.54x chance to finish something, speed on heavy gear, wages; less material wasted |
| healing | 0.22 | 0.78x to 1.78x of the danger a healer takes away |

**Who does what**: foragers lean to what they are good at, next to what custom
asks. In a household, those better at farming or herding spend more of the time it takes (by the
4th power of how well they do it). Whoever wants something made asks the best
craftsman among their patron, clients, parents, children and those who follow the
same patron; the price is fixed, but the better the craftsman, the more of it is
wages. A sick person with no healer at home calls the best in camp, for 0.1 food
from their network's store. A household weighing whether to farm or herd goes by its best
adult, and beginners count on closing half the gap to usual skill.

`intelligence` is the born talent for foraging that practice adds to.
Most people do a bit of everything. Only where someone has food enough to feed
another do a few live by a craft or by arms alone (see Specialists). `--no-skills`
leaves only fighting to practice. Skill draws no random numbers of its own.

## Farming

A household that knows **cultivation** may clear plots on its tribe's land. An
average plot costs the wild food of 0.25 people. Sown with wild seed it feeds 0.3 in
an average year; with the best seed, 1.2.
Up to 60% of a parcel can be cleared. (On a terrain map plots, yields, the
cleared share and the effect of the ground differ, and a water mill helps: see
Terrain, hex map and rivers.) Crops need good soil and good weather more
than wild food does: yield goes by fertility to the power 1.5, and a dry year
cuts crops 1.5 times as deep.

**Whether to farm** is each household's own choice, made once a year before
sowing. It weighs what a plot would bring against the food its time in the fields
would cost, judged by what the household's foraging has actually been bringing in:
time it rests or stands watch costs no food. If the plot comes out ahead, it aims
to grow 1.2 times all it needs, short or not, clearing at most 2 new ones a year.
If not, it clears nothing. A household that has plots keeps them for as long as
they pay. Farming spreads from where land is crowded and fertile.

**The farming year** runs 8 months from sowing, so that the harvest comes in just
before the local lean season. A growing plot takes a quarter of one adult's
month, taken out of foraging, up to three quarters of anyone's time. Neglected
crops (a new baby, tinkering, a death) yield less.

**Seed**: sowing a plot takes 0.8 food in seed, out of the household's own grain.
Households without grain gather wild seed out of what they can spare from their reserves,
so the hungriest can't start. Short of seed, a household sows thinly and reaps
less, and one that finds none by the end of sowing gives its fields up. Before
rationing, seed is set aside: enough for bare fields, or, with no crop in the
ground, two plots' worth of any seed better than wild, even in years nothing is
sown. It is kept dry, so it doesn't spoil, and is eaten only if one of the adults
is more than a month's food in debt. A son or daughter who comes of age takes
the same amount (at most half of what there is) from a parent's household.

Seed gets better by being sown and saved: each harvest moves its quality 1.5% of
the way to the best. The quality belongs to the grain, so it passes on with it, mixing by
weight: to a spouse, an heir, a raider. Before sowing, a farmer may also ask a
relative, a gift partner or someone in the tribe for a share of better seed, which they give as
they are generous. A household whose grain is all eaten or stolen starts over
with wild seed. So early farming pays only on fertile, crowded land; where it
takes hold it grows over the centuries.

**Grain** goes into the household's own granary, not the network's store. It is
eaten in even monthly rations until the next harvest, with a little kept back.
If any of the family is hungry, they take all they need from it. The ration, like
the milk and meat of a herd, is split between the household's adults and children by need. It
joins what each gathered that month, so it is shared, taxed and stored like any other food. Grain spoils like other stores (`--spoilage`), or at
1% a month where someone in the household knows **granaries**. Raiders carry
grain off along with the stores, to their leader's own granary.

**Fields belong to the household** that works them. When their holder dies they
go, with the grain, to the partner if there are children still to raise, else to
the eldest adult child, the partner, or the patron. Where the tribe keeps records,
a field has a title: it can lie fallow for one sowing season without being lost,
and be sold for food (see Writing and property). Plots on land that changes
hands, or that their holder moves away from, go back to the wild. A tribe doesn't
abandon a farmed parcel when it shifts its range, and what its fields yield
counts towards how many people its land feeds.

**Learning**: spouses and children over 6 pick up what the household knows by
working alongside (3% a month). Before sowing, a household that would gain by
farming, sowing that farmer's seed, asks up to three of the tribe's farmers a month to show
them, who agree as with any teaching (see Technology). They are shown how to grind
the grain too.

**More people**: grain feeds small children, and nobody has to carry them from camp
to camp. So the larger the share of a mother's food that comes from fields, the sooner
she weans a baby and wants another: up to twice as soon where all of it does. The
custom of restraint, which spaces births to spare the wild, counts for less by the
same share. Farmers eat worse, fall ill more and lose more small children, but have
enough more of them to outgrow foragers. Over 1,000 years farming comes to about three
quarters of all food, and numbers double.

**Soil** wears out. Each plot has a condition from 1 (fresh) to 0 (worn out),
and yields 1.32x to 0.52x by it; the yields above are those of soil at 0.6. A
crop takes 20% of what is left, a year of rest gives back 10% of what is
missing, and enough dung (see Herding) keeps a plot cropped every year at about
0.8. Households judge a plot by how it will do over the next four crops. Before
sowing they leave up to 2 of their most worn plots a year for ground that would bring 1.2
times as much. That counts towards the 2 new plots a year.

Old fields rest where they are, whoever worked them, and stay as worn as they were left
until they recover. They take 5 years to grow wild food like the land
around them. People clear ground never farmed first, then the old field that has recovered best.
The 0.6 was picked so that wear by itself made farming neither more nor less common.
`--no-soil` turns it off: fields never wear out, dung adds up to 50%, and
old fields are wild land at once.

### Ditches and terraces

Knowing how to lead water isn't enough: somebody has to dig (`earthworks.rs`). Ditches and
terraces belong to a parcel, and serve as many of its plots as they were dug for, whoever
works them.

| | Takes, a plot | Falls in | Does |
| --- | --- | --- | --- |
| **ditches** (someone in the tribe knows irrigation) | 2 months | 2% a month | up to 25% more in any year, and up to 70% of the harm of a dry one kept off |
| **terraces** (irrigation or masonry) | 5 months | 0.5% a month | 40% more in hills, 3.5 times as much in mountains, and no more soil lost than on the flat |

By a river ditches do all of that, next to a parcel with one 70% of it, and elsewhere, where
there is only rain to catch, a quarter. In a desert near a river water is worth
160% instead of 25%. After years of drought a river has little to give (see Disasters).

**Slopes** lose soil: a crop wears out the ground 1.4 times as fast in hills and twice as fast in mountains, less the
more of it is terraced.

**Nobody is told to dig.** Each month a household weighs what more ditches or terraces would add to its
harvest against the time to make them, spread over ten years, and to keep them up. It goes by
how far the last years there fell short of a usual one, so people dig sooner where it
has been dry. Whoever thinks it worth it gives 40% of their free time, a quarter
faster where there is a chiefdom to call people together. The time to keep up what is there counts
when a household asks whether a field pays at all: 0.48 months a year for a
watered plot, 0.3 for a terraced one.

Untended ditches are gone after some six years, terraces after 27. When terraces slide,
half the soil of the fields goes with them. Floods wash ditches out as far as they
do the crops, and earthquakes bring down up to 60% of the terraces.

In worlds of 500 years (seeds 1–5) some 1,400 people live at the end with earthworks and 1,160 without,
though that differs more from world to world than with them. Irrigation comes around year 350, and spreads fast once it does: a century later 80–95% of all plots
that can be watered by a river or from one next door are, and most fields on slopes are
terraced. In one world in three nobody has led water anywhere after 800 years, though people who build in stone
may terrace all the same. Where there are ditches, about one parcel is lost to silt for each that is
still in use, mostly after its people have moved on.

The annals tell of the first of each, and of those that are lost. The report counts the work,
the parcels and what is left; the CSV has `watered` (the share of all plots) and `terraced`
(of those on slopes), and the live view shows them for each people. With `--no-earthworks`
irrigation takes no digging and slopes keep their soil: the same worlds as before.

### Inheritance

Without customs of their own every estate goes whole to the eldest child, son or daughter alike, or to a
partner left with children to raise (`farm::heir`). With them (`inheritance.rs`) each people has two:

- **Sharing** (0 to 1): how often an estate is shared out among all grown, free children at home,
  plot by plot as evenly as whole plots allow (nobody gets less than a whole plot), against going
  whole to the eldest. Each year it drifts 5% toward the share of household heads with two or more
  children who would share: those whose children would each be left, share and open ground
  together, with three quarters of what a household of their people usually works. Open ground is
  the room left to clear in the people's range for each farming household, counted for less where it
  is poorer than what they work or a long walk from camp. Where blood is everything (`hierarchy` 1)
  it drifts toward sharing only half as far. A people starts out sharing.
- **Land to sons** (0 to 1): how often land goes to sons only, where there are sons and daughters,
  and each daughter gets a dowry of half a son's share of the grain instead. It drifts toward half
  of how far the people splits work by sex (`division`), and the rest of the way by the share of its
  farmers who plow with oxen.

When a farmer dies the estate is shared out with a chance halfway between the custom and the dying
head's own reckoning (1 if shares and open ground would keep the younger children, 0 if not), and
land goes to sons with a chance of that custom, both rolled on their own stream. So peoples sit at
mixed customs and households of one people do it both ways. A partner left with children to raise
keeps everything, as before. The first heir takes on the leases, dues, pits and records with their
share.

Before, a head weighed only the share against half the usual farm, counting young children too, and
the custom was a threshold: with farms of 2 to 4 plots it fell below one half and hardly an estate
was shared again. Its report counted estates by the heirs they went to, but with estates of grain
alone among them. In a small world of about 400 years (seed 4) that read 9 shared and 153 kept
whole; in an 80-year Iron Age start (seed 3), none shared and 32 kept whole.

Now, in the same small world over 400 years, 138 estates with land had more than one grown child at
home, and 46 of them were divided (131 plots to younger ones). 11 were a single plot; of the other
127, 23 of 33 were divided while land was still open to clear and 23 of 94 once it had run short.
The custom of sharing sits near 0.7 for 250 years, falls to 0.17 by year 350 as farms fill the good
ground near camp, and is back at 0.27 by year 400 (a usual farm of 3.5 plots, 0.2 more open for
each); two peoples mostly share and two mostly leave it to the eldest child. Land to sons is 0.32
and 82 daughters were dowered. In the Iron Age start, with 37 plots open for each household, 8 of
the 15 estates were divided (3 were a single plot, so 8 of 12), and peoples are at a custom of
sharing of 0.89 and land to sons of 0.47: eight mostly share among all children and three among
sons. The report gives these counts and the usual farm and open ground; the CSV has `heirs_split`
and `land_to_sons`. With `--no-inheritance` every estate goes whole to the eldest: the same worlds
as before.

### Scars on the land

Most harm to the land heals: worn soil with rest and dung, stripped woods and grazed grass in a
few years. Some doesn't, or not in a lifetime (`scars.rs`). Nothing here draws a random number.

- **Salt.** Each year water led to a parcel's fields brings salt: 0.6% of what it can hold where all
  its plots are watered from a river and it is as dry and hot as it gets, less by how much of it is
  watered, how much water there is to lead (as for ditches) and how dry it is (desert 1, steppe 0.8,
  plains 0.35, hills 0.2, woods and mountains 0.05), times the sun (nothing below 10°, usual at 18°,
  twice that at 26°). Rain washes out 1% of it in a usual year; a ditch whose last field is gone
  brings none. Salt takes up to 75% of a crop. Nobody knows why; they farm the field while it pays.
- **Soil washed away.** Where a parcel lies all bare, the rain carries off 0.2% a year in hills and
  0.4% in mountains (0.002% on the flat) of what its ground has above 40% of what it was, times the
  year's rain: the thinner the soil, the less goes. Bare is the share of it cleared for fields
  beyond half of it, and not terraced (fields with hedge and scrub between them hold their soil);
  half of it while charcoal burners have left its woods stripped and thin, until scrub is back; and
  up to half where herds graze past what the grass can stand. Ground less than a tenth bare counts
  as covered, and the rain carries none of it off. Meanwhile a thousandth of what it has lost
  forms again each year, bare or not, so each parcel settles where the two balance. A hill
  cleared bare and never terraced loses 28% of its ground in 400 years and settles at 40%, a
  mountain at 48%; a hill half under fields and grazed half again past its grass at 20%; a field on
  the flat, grazed hard, at 1.1%; terraced or covered ground at nothing (over 3,000 years, the test
  `the_land_settles_over_millennia`). What is lost is the parcel's fertility itself, for crops,
  grass and wild food.
- **Woods** grow back only as thick as the soil they stand in allows, next to before.

On the island the sun is mild, and salt stays low: in a 150-year Bronze Age start (seed 3) watered
fields are 1% as salty as it gets on average and 9% at worst, in a 400-year small world (seed 4)
0.3% and 1%. Bare slopes lose more, but slowly: 0.5% of all the land's ground in a small world by
year 383 (seed 1), 1.7% by year 397 (seed 4), 0.15% in the first 147 years of the Bronze Age start;
the flat loses next to nothing. Before, the same seed 4 had lost 3.4% by year 395 and was losing it faster
every decade. The island still loses a little more as new hillsides are cleared, but each parcel
settles, so it loses no more for being worked longer. The annals tell when salt comes up in a
people's fields and when a parcel loses a fifth of its ground. The report counts both, and the CSV
has `salt_watered`, `salt_worst`, `parcels_salted`, `ground_lost` and `parcels_worn`. With
`--no-scars` the land heals from everything: the same worlds as before.

### Family size

Without this every child born is raised, as far as there is food for it (`families.rs`).

- **Newborns not raised.** At a birth the mother weighs how hungry she is (her food debt next to what
  she can bear), whether another child of hers is still at the breast (under 30 months old, +0.3), and
  small children beyond the first three (+0.1 each), up to 1. The chance she leaves the newborn to die
  is 60% of that, times how little she cares for her children (1 - parental investment), and a
  daughter half as much again where all work is split by sex. Such a child dies as
  "Newborns not raised", a cause of death shown only with the switch on.
- **Orphans taken in.** Once a year each free adult of 30 to 55 with no living child and fields, or six
  months of food put by, may take in an orphan of their people under twelve whose parents are both dead
  or gone: kin first (theirs or a dead parent's), else one from the same camp. The child eats at their hearth, follows them, and
  counts as their child when the estate passes on and when it comes to marrying. If whoever took
  them in dies, someone else may the next year.

In small worlds of 350 years (seeds 4 and 5) 0.4% and 2.0% of births are not raised, more of them in
the hungrier world, about half of them daughters; 240 and 55 orphans are taken in. The report has a
line for both and the CSV `newborns_not_raised` and `orphans_taken_in` (so far). Fostering of living
parents' children is not built. With `--no-family-size` every child is raised and nobody takes in an
orphan: the same worlds as before.

### Courts

Without courts a theft or a beating comes before the nearest boss above both sides (see Crime). With them
(`courts.rs`) a case that boss would judge, other than one the victim judges themselves, may go before
another **bench**. Only thefts and violence go to court; adultery, skimming from a chief and quarrels
over land are judged as before.

| Bench | Who sits | Counts for most | How they judge | Paid |
| --- | --- | --- | --- | --- |
| **a lord** | that boss, where it isn't the ruler | everywhere alike (0.6) | as before | nothing |
| **the elders** | the oldest head of a following, 40 or older, in the accused's camp | where rank counts little (0.2 + 0.8 × (1 − hierarchy)) | 30% of the accused's infamy added to the case; 20% easier on their own camp, harder on another; sentences 0.1 milder than custom | prestige |
| **the temple** | the most devout priest of the people's gods, where a temple stands, priests rule or the ruler's devotion is 0.7 or more | by the people's faith, ×1.3 with a temple, ×1.5 under priests | believe the devout over the lukewarm (30% of the gap); 0.2 × (devotion − 0.5) harsher, and 0.1 more for blood | 0.2 food from the plaintiff |
| **the ruler's bench** | the ruler, or one of their judges, one with no tie to either side first | (0.3 + 0.7 × hierarchy), ×1.3 under a written law, +0.3 with judges who know it | a judge who was taught the law, or knows the written law, has half the leeway to favour anyone and weighs suspicion alone at 0.5 + 0.5 × evidence; any judge spares the ruler's kin by up to half for loyalty; 0.05 harsher for blood; may send a convict from the people | 0.2 food from the plaintiff, to the ruler |

**Who hears it.** Each bench is weighed by what it counts for, by its standing, by trust and by the fee. Trust is
the plaintiff's (60%) and the accused's (40%): 0.5 for a lord, 0.3 + 0.4 × loyalty for the ruler's bench, 0.3, or
0.7 from the same camp, for the elders, and devotion for the temple; a judge who is close kin or patron to one side
adds 0.4 for that side and takes 0.4 off for the other. A plaintiff with less than four fees in hand goes to the
temple or the ruler 70% less readily. A bench's standing starts at 1 and moves between 0.2 and 2: +0.01 for a
verdict that was right (the guilty convicted, the innocent let go), −0.03 for one that wasn't, +0.02 when upheld on
appeal and −0.08 when overturned, drifting back 1% a month.

**The ruler's judges.** A ruler of 40 or more free grown people takes on a first judge once their bench hears a case a
year (a running count of the last year or so), one more for every two cases beyond that, and lets the last go only when
it falls below 0.2 a year: one to every 80 grown people past the first, four at most. A judge is paid 0.2 food a month, and goes home one at a time
after six months unpaid; judges serve the seat and wait out a time with no ruler, unpaid. The ruler takes the fittest:
intelligence, half of loyalty, +2 for someone taught the law at a school, +1 for knowing the written law, +0.5 for
reading, and kin by the ruler's kin preference. Under a written law a judge must read, and once a year the ruler puts
someone taught at a school in place of an untaught judge.

**Appeals.** Whoever loses before a lord, the elders or the temple may take it up to the ruler's bench, or failing a
ruler from a lord or the elders to the temple, for 1 food, if they are free, have 2 in hand and are somebody: where
hierarchy is full only their rank counts. The chance is 50% for someone who knows they were wronged and 15% for
someone who knows they weren't, times 0.5 plus half their ambition (0 to 1). The higher bench hears it again and its word stands.

**Schools of law.** Before, a school taught physic if its master could, so a people's one school was nearly always
of physic: an Iron Age start (seed 3, 120 years) taught 77 physicians and 6 jurists, none of them alive at the end.
Where a ruler under a written law wants more judges taught the law than sit, a master who knows it now teaches law
first, and a town with a school of something else may get one of law beside it. The same start taught 85 physicians
and 48 jurists, 6 of them alive at the end; 140 judges were made, 50 of them taught at a school, and 9 sat at the
end, 3 of them taught. Of 3,084 cases, 294 went before lords, 570 before elders, 61 before priests and 2,159 before
rulers or their judges (1,915 by a judge, 1,805 by one who goes by the law); 18 of the convicted and 30 who lost their
case appealed, and 17 were overturned. Right verdicts ran 75% to 80% on every bench.

In a small world (seed 4, 399 of 400 years in the time allowed), with little written law, the elders heard 2,608 of
9,145 cases, the priests 1,295, lords 525 and rulers or their judges 4,717 (4,466 by a judge); 287 appealed and 143 won.
171 judges were made, 26 taught at a school; 22 jurists were taught, against none without courts. In seed 5 (300 years)
the temple heard most of the cases that didn't go to the ruler (247 of 516). Judges with no tie to either side spare
nobody's kin, and the ruler's bench sends convicts from the people where a lord only puts them out of a following, so more
were exiled or cast out: 373 and 138 in seed 4 against 113 and 12 without courts (342 years). Thefts a year per 100
adults came to 2.5 against 2.2 in seed 3, 2.8 against 0.8 in seed 4 (where every run with courts so far stole more)
and 0.8 against 0.9 in seed 5.

The report has a line `Courts:`, the CSV columns `court_lords` to `royal_judges_taught`. `--no-courts` turns it off;
with it the worlds are the same as before. Rolls are on `World::courts_rng`.

### Procedure

How a case is decided (`procedure.rs`). Before, a judge weighed what there was to show and who was close to whom, and
rolled the verdict. With procedure, every case heard by someone other than the victim, before a lord, a chief or any
bench of the courts, goes the way its people's custom has such things go. Each people keeps four numbers, 0 to 1, for
how far it goes by **oaths**, **oath-helpers**, **ordeals** and **witnesses**. A people's first custom is what its ways
favour, give or take 0.04; once a year each moves 8% of the way there and wanders up to 0.04 either way:

| Custom | Favoured by |
| --- | --- |
| oaths | gods of their own: 0.2 + 0.7 × faith, ×0.7 under a written law |
| helpers | (0.3 + 0.5 × cohesion), ×0.5 under a written law |
| ordeals | gods of their own: 0.6 × faith, ×0.3 under a written law, less as records grow |
| witnesses | 0.2, +0.5 under a written law, +0.3 × records |

Each false oath found out takes 0.01 off the people's oaths, and each ordeal that hurts someone takes 0.02 × their
rank off its ordeals. A people that breaks away keeps its parent's custom.

**Witnesses.** Where someone saw it, caught them at it, or it was their word against the accused's, what they say
moves the chance of a conviction toward 1 by 0.5 × witnesses × (0.5, or 1 under a written law). What someone's word
counts for is nothing for a slave and 0.35 + 0.65 × rank for the free; the gap between the witness's and the accused's,
times 0.6 × hierarchy, tips the case further either way. What was seen leaves less room for oaths: 0.55 of it less
0.35 × the witnesses' weight.

**Oaths.** With that room, the accused is put to the oath at the people's oaths. A slave may not swear, and goes to
the ordeal where custom allows. The innocent swear. The guilty refuse at 0.6 × devotion, which as good as owns it (70%
of the way to a conviction), and otherwise swear falsely. The oath takes the chance down by 0.5 × (0.5 + 0.5 × the
people's faith) × oaths; 25% of false oaths come out, which costs a name 0.35 (a debt never paid costs 0.25), and each
helper who swore beside them 0.1, and adds 30% of what is left to their infamy. Priests go by oaths 1.3 times as much, a
royal judge who goes by the law half as much.

**Oath-helpers.** Kin by their kin preference, and clients (0.6), friends with whom they trade gifts (0.4), sworn
comrades (0.6) and those of their house (0.3) by their loyalty, swear beside each side, twelve at most, and nobody
against their own kin. With n for the accused and m for the accuser the chance moves by 0.6 × helpers × room ×
(n − m) / (n + m + 2), whatever the truth. The elders go by helpers 1.3 times as much, a judge who goes by the law half.

**Ordeals.** Someone with fewer than two to swear for them goes to the ordeal at the people's ordeals (priests 1.5
times as readily, a judge who goes by the law 0.3). The guilty who fear the gods own it first at 0.4 × devotion;
otherwise it goes against them half the time, guilty or not, and 30% are hurt and slower at work for three months. The
gods' word is not appealed. The priest gains 0.03 prestige.

**Sanctuary.** Someone accused who fears a sentence of a beating or worse (the people's harshness, plus 0.25 for blood
and the record) runs to the altar at 0.15 × that × (0.5 + 0.5 × devotion), 40% as readily if innocent. A priest of
the people's gods who is not kin to the victim shelters them at (0.3 + 0.7 × devotion) × (1 − what the ruler holds
against the temple), half as readily without a temple standing. The sheltered give back what they took and 0.5 food
to the priest, and are not judged. The ruler holds each one against the temple, 0.08 and 0.16 for blood, losing 1.5% of
it a month; up to 0.3 of it weighs with a ruler deciding to tax or raid the temple (see Temple, crown and nobles).

The altar shelters nobody from a quarrel over a field, a debt or a broken marriage, nor whoever spoke
against its own gods; someone accused of plotting against the ruler may run there (see `wrongs`).

Small worlds, 300 years (seeds 1 to 4): of 5,416, 411, 6,464 and 6,352 cases 15–21% went on an oath and 2–5% to an
ordeal. Plain verdicts were right 76–81% of the time, oaths 56–69% (most who swear are guilty, and 20–25% of false
oaths came out), ordeals 52–62%. 9 to 20 were sheltered in each world, a third to over half of those who ran. Peoples' customs
ended far apart: oaths from 0.29 to 0.72 and ordeals from 0.10 to 0.40. By 600 years, with written law among most
peoples (seeds 3 and 4), witnesses had risen to 0.84 and 0.71 and ordeals fallen to 0.13 and 0.25; 13–15% of cases went
on an oath and 1.6–2.5% to an ordeal, and 279 and 171 were sheltered.

The report has a line `Procedure:`, the CSV columns `proc_oaths` to `proc_by_witness`. `--no-procedure` turns it off;
with it the worlds are the same as before. Rolls are on `World::procedure_rng`.

### Sacrifice

Food given up at rites is not all people give their gods (`sacrifice.rs`). **Beasts:** at a rite or feast every head of a household
whose herd has more than twice what it takes to start one gives the biggest kind it can spare (cattle before goats, never horses):
3% of its spare animals times its part in that god and its people's devotion, at least one by chance where that comes to less. In
a drought, a sickness, before a birth or a battle, whoever turns to a god with an animal to spare promises one with a chance of 30%
times their own devotion, and 25% when they are heard. The god gets a tenth of the meat; the rest goes into the feast (the
hungry first) or, in a hard time, round the households of the camp. The giver gains 0.75 standing per month of food in it and up to
0.1 of their devotion to that god. **Hoards:** on the same occasions anyone with a blade or armour more than one, or more than 2
measures of copper, tin or iron unworked, buries some at their people's monument or grove (else by their camp) with a chance of 5%
times their devotion, three times that for a ruler, who also does so at a rite with 3% times devotion: a third of the spare blades
and armour, at least one, and 15% of the spare metal. Tools are never given. It is gone for good (counted as lost in `ores`).
**Funerals:** when a chief dies among a people with hierarchy of 0.6 or more and devotion of 0.4 or more, some of those bound to them
may be killed and buried with them (a new cause of death). The chance is 60% times how far hierarchy is above 0.6, devotion and half
to all of the respect for the dead, times 1 for a king, 0.5 over many camps and 0.2 for a chief, and once more for each time this
people did it before (up to three). Then 50%, 35% or 25% of the bound adults, times a draw of 0.5 to 1, are
killed, concubines and house servants first, at least one and at most 8, 4 or 2. Their close kin gain 0.2 grievance.

Small worlds (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2`): seed 4 over 400 years gave 716 goats and 254
cattle to the gods (5% of the goats slaughtered and 11% of the cattle), 432 at rites and 538 in hard times, 1,237 food of meat
eaten and 1,030 standing won, and 101 offerings of metal holding 289 measures (6% of the copper dug, 184 of it from rulers). A
Bronze Age start (`--start-age bronze`, seed 3, 150 years) buried 519 of 5,443 measures dug (10%) in 158 offerings, and gave 84
animals. Retainers were killed once in six such runs, one person at one funeral. Whether it changes herd sizes or how many people live
can't be told from chance in so few runs: of five seeds at 300 years, one ended with more people than without it and four with fewer.
The report has a line `Sacrifice:`, the CSV `animals_sacrificed` to `retainers_killed`. `--no-sacrifice` turns it off; it needs belief.
Draws are on `World::sacrifice_rng`.

### Wrongs and punishments

More kinds of case, and each people's own way of punishing (`wrongs.rs`). Before, a judge heard thefts, violence,
adultery and quarrels over a field, and a sentence was one harshness, the same in form everywhere: below 0.35 the
convict only paid it back, then a beating, from 0.65 exile, from 0.9 death.

**More kinds of case.** A lender whose loan is overdue and who goes to law (see Interest) now takes the debtor before
a judge, who is shown what is written down (evidence 0.5, up to 0.95 as records and written law count); only if the
judge finds for the lender is the debtor made to pay, lose a field or be bound. Someone whose husband or wife went with
another and whom they left asks for the 3 months of food the marriage cost back (evidence 0.9 if it happened, 0.3 if
it was imagined). Each month one grown person in 150 is looked at: one of no faith among a people as devout as can be
speaks against the gods at 0.15 × doubt² × the people's faith, and the priest hears of it half the time; one as
aggrieved (grievance 0.3 and up) and ambitious as can be under a chief where rank is everything plots against them at
0.06, and is found out 40% of the time. Both are their word against the accused's (0.5). Adultery and quarrels over a
field go before the courts' benches too. Sorcery belongs with witchcraft (#263), a later hook.

**How a people punishes.** Each people keeps how far it goes by fines (0.2), beatings (0.45), maiming (0.65), selling
the convict (0.6), exile (0.75) and death (1.0), the numbers being how hard each is. A sentence is still as hard as
custom, the record, blood and the bench make it. Below 0.25 the convict only makes good what they did. Otherwise each
form no harder than the sentence plus 0.1 is weighed by the people's custom × e^(−((hardness − sentence)/0.2)²), so a
beating, exile and death need as hard a sentence as before. A quarrel over a field draws at most a fine or a beating,
a broken marriage a fine, a debt only payment. A fine is 6 × the sentence, or twice what a thief took; what can't be
paid of it or of what was taken is worked off in bondage. The maimed are the worse for it for three years, 30% more
infamous, and 4% die of it; the sold are bound for 6 months of food. Each form drifts 8% a year toward what the
people's ways favour, and wanders up to 0.04:

| Form | Favoured by |
| --- | --- |
| fines | 0.3 + 0.3 × cohesion + 0.3 under a written law |
| beatings | 0.4 + 0.3 × hierarchy |
| maiming | 0.6 × harshness × hierarchy |
| selling | where people keep slaves, 0.2 + 0.5 × hierarchy |
| exile | 0.2 + 0.5 × (1 − hierarchy) |
| death | 0.7 × harshness × (0.3 + 0.7 × hierarchy) |

**What was taken.** A theft draws at most 0.3 + 0.7 × v / (v + 12), for v months of food: a month's draws a fine or a
beating, exile wants about 12 months and death about 72. Robbing the chief is weighed as if twice as much. In master's
small worlds (300 years, seeds 1 to 3) peoples of harshness 0.6 and over exiled 51% of the thieves they convicted and
put 5% to death (the most anyone took was 16 months of food); robbing the chief ended in death 7% of the time.

**Rank.** Standing is 0 for a slave and 0.35 + 0.65 × rank for the free. A sentence moves by 0.3 × hierarchy × (the
victim's standing − 0.35), so a slave's hurt weighs less and a noble's more, and by −0.4 × the law's lean × (the
accused's standing − 0.35). The lean, −1 to 1, drifts like the forms toward −0.2 + 0.6 × hierarchy + the share of
grown people of a great house, −0.5 where a council or league rules, +0.2 under merchants and +0.1 under a king. Where
it lets someone off by 0.02 or more, a victim of lower standing gains up to 0.5 grievance; where it makes someone
answer for 0.02 or more, the convict does. Grievance is what the commons rise over (see `peasants`).

Small worlds, 300 years (seeds 1 to 4): of 3,846, 1,181, 3,757 and 2,540 convictions, no thief was put to death and
at most 0.5% were exiled; 49, 70, 24 and 36 were put to death in all (63, 23 and 24 in the first three without), 50 to 110 maimed and
22 to 71 sold. 15 to 58 were accused of speaking against the gods and 7 to 14 of plotting,
about half and two thirds of them convicted. 335 to 735 broken marriages came before a judge. Neighbours lend only
once there is coin, so no debt came to court in 300 years. By 600 years (seeds 3 and 4), 22,639 and 15,838 debts were
brought (73% and 75% found for the lender), customs had come to fines 0.70 and 0.57, and the law leaned +0.18 toward
the rich in one world (6 peoples favouring them) and −0.05 in the other (2 protecting the poor); 8,640 and 1,649
sentences were made lighter for rank, 2,047 and 2,237 harder.

The report has a line `Wrongs:`, the CSV columns `wrong_cases_new` to `wrong_privilege`. `--no-wrongs` turns it off;
with it the worlds are the same as before. Rolls are on `World::wrongs_rng`.

### Witchcraft

Nobody thinks a death or a loss just happens (`witchcraft.rs`). **Misfortune:** a grown-up's death of sickness, in an epidemic or
in childbirth, a child's death of sickness or hunger, a harvest under half an average crop, or a herd that loses 15% or more in a
month leaves someone to look for whom to blame: a parent for a child, a husband or wife (else a grown child, else a parent) for a
grown-up, the head of the household for a crop or a herd. A month later they may accuse someone of their people within reach, not
their own close kin nor the chief. Each suspect weighs 0.1, plus the heaviest grudge either way between them and the family (half as
much again for one in a feud), 0.5 for a captive, a slave or someone of other gods, up to 0.6 for age over 40 (full at 60), and up to
0.8 for a bad name (infamy and reputation). The chance of an accusation is 8% times the heaviest suspect (up to 1), times half to
all of the people's devotion, times 1 + its fear, times 1 + the share of its grown-ups who are hungry; 1.3 times under a jealous faith
and 0.6 under a written law. **Fear** keeps 85% a month; a run of misfortune over the usual adds half its excess over the usual
(the usual being a slow average, at least 0.2% of grown-ups a month), and each accusation adds 0.3, up to 3. So an epidemic or a
hungry year brings a wave. The accused is picked by weight and gains 0.15 of the way to full infamy. **Hearing:** a royal judge
where the law is written down, else the most devout priest of the people's gods, else the chief. One with a grudge may turn the blame
on that enemy (40% times ambition times lack of generosity times the grudge), winning 0.3 standing; the enemy is ruled out and
their kin resent it. Otherwise they calm it with a chance of 80% (judge), 45% (priest) or 40% (chief, times cohesion), times half to
one and a half for generosity, halved for a priest of a jealous faith, and win 0.5 standing; or rule the accused out with 30% (60% for
that priest). **The family:** the accused may pay 2 food for peace (40% times generosity). Else the grieving kill them with 35% times
0.5 + harshness, times twice their strength over both sides' (at most 2), times 1 + hunger, times 0.3 under a written law (a new
cause of death, mourned like murder, so it feeds `violence` and `avengers`); whoever heard it loses 0.5 standing. Else they drive
them out (35% times their strength, at most 1), to find a home elsewhere or go into the wild (`intertribal::exile`), and the accused
and their kin resent it. Else they only hold a grudge (0.4) against the accused.

Small worlds (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2`, 300 years): seeds 1, 2 and 3 saw 520, 84 and 756
accusations after 2,233, 669 and 3,449 misfortunes (13% to 23%), most after children's deaths; 27, 5 and 33 killed as witches (0.6%,
0.3% and 0.5% of all deaths, against 121, 80 and 210 killed over grudges); 100, 15 and 165 driven out or ruled out; priests heard most
and calmed about 45% of what they heard. The worst year saw 31, 5 and 14 accusations among one people. Seed 4 over 600 years, into the
Iron Age with written law, had 3,991 accusations after 23,890 misfortunes, 98 killed (0.3% of 35,127 deaths, against 656 over
grudges), and judges threw out 1,245 of the 1,367 they heard. The report has a line `Witchcraft:`, the CSV `misfortunes` to
`witches_killed`. `--no-witchcraft` turns it off; it needs crime. Draws are on `World::witchcraft_rng`.

### Afterlife

Every faith comes to hold one view of what becomes of the dead (`afterlife.rs`): a grey land for all, where the dead want
for what they had; a hall of the gods for those who fall bravely; a judgement of every soul by its deeds; or rebirth in
another body. At each year's turn a faith new since the last takes the view of the faith it broke with (60%), or else
one drawn by how well each fits its grown-up followers' ways on average: 0.2 + respect for the dead for the grey land,
1.2 × ferocity for the hall, (0.2 + harshness) × (0.15 + the share who know writing) for judgement, and 0.6 × (1 −
ferocity) × (1 − respect for the dead) × literacy² for rebirth. Each year after, a faith comes round to the view that
fits best with a chance of 2% times how far short the one it holds falls of it (as a share of the best), and how much it
makes of the afterlife (its hold, 0 to 1) goes a tenth of the way to the mean of its followers' devotion and respect
for the dead. A view spreads only with its faith. How strongly someone holds it is the hold times their own devotion.

What it does, for someone who holds it as strongly as can be: a host's strength in battle (raids, wars and wars over a
seat alike) is 1 + 0.4 × the mean of its fighters' hope of the hall; the chance to steal is cut by half for judgement and
by 0.3 for rebirth; what goes into the grave (`patronage` grave goods and the share of food buried in `ancestors`) is
times 1 + 1.5 × 1, 0.6, −0.3 or −0.6 for the four views (at least 0.1 of it, never more than all), and so less goes to the
heirs; a fighter goes into the grave with their best weapon with a chance of 35% × 0.5 for the grey land and × 1 for
the hall; and a grave gives its people's roots in the ground 1 + 1, 0.4, 0.2 or −0.5 times what it would (at least
0.3).

**Great tombs:** once a year a ruler over many camps whose larder holds 72 months of food may have one begun at the
seat with a chance of 6% × ambition × how strongly they hold the view times 1, 0.6, 0.3 or 0 by view: a mound of 300
months of work, or a tomb of stone of 900 where their people know masonry, twice that for a king. Whoever lives there
with free time (not a specialist, bound or starving) gives up to 0.3 of it for 0.5 food a month out of the ruler's
larder, as long as it holds 12 months; and where there is labour owed, the ruler calls farmers up to it before any
public work, after a wall (see `corvee`). The ruler gains 8 prestige when it is finished. When they die they are laid
in it if half of it stands, with 30% of their food and coin, and their people gain roots there of 15 graves times the
share that stands; otherwise it, like one whose ruler is gone, stands as it is.

Small worlds (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2`, 300 years, seeds 1 to 3): new faiths
came to the grey land 10 to 18 times and the hall 6 to 14 times, judgement 0 to 3 times and rebirth never; 1 to 4 faiths
came round to another view. At the end the grey land was held by 45%, 100% and 98% of the living, the hall by the rest.
7,000 to 27,000 more food went into graves than would have, and 156 to 567 fighters took their weapon with them. Fear of
judgement held back under one theft per run, since judgement waits for writing. In 67 to 294 battles one side was the
braver for it, and that side won 45% to 49% of them, about as often as not: the hall makes a host only some 5% to 10%
stronger where its people hold it, and they often went out against more. 1, 2 and 9 great tombs were begun, of which 0,
0 and 3 were finished, 0, 2 and 3 rulers were laid in them (half built is enough) and 6 were left as they stood; 124 to
1,268 months of paid work and 19 to 114 months of labour owed went into them. A 600-year run (seed 4, with weapons buried
at 60% instead of 35% and tombs begun at 10% instead of 6%) had 9 faiths begin with judgement, none of them for long; at the end
all its people held the hall, and 25 tombs were begun and 16 rulers laid in them. How many people live comes out
different from the run without it by chance alone: 1,846, 313 and 1,995 against 1,113, 346 and 2,280.

The report has a line `Afterlife:` (and the `Labour owed to rulers:` line a clause for tombs), the CSV the columns
`afterlife_shadow` to `grave_weapons`. `--no-afterlife` turns it off; it needs belief. Draws are on
`World::afterlife_rng`.

### Ascetics and religious orders

Some of the devout leave family and work for prayer (`ascetics.rs`). Each month a grown-up of a faith with devotion of
0.5 or more, no child still under age, no spouse unless they are 42 or older, who is not the ruler, a specialist or
bound, takes it up with a chance of 0.45% × devotion² × (0.15 + 0.85 × how far their faith prizes it) × (0.03, + 0.5
if they know writing, + 0.47 in a town or 0.15 in a village) × (1 + 0.5 for each ascetic already in their camp, at most
3 times) × (1 + 2 × the share of their people going hungry) × (1 - the square of how many of their people live it
already next to 2% of its grown-ups, or five if that is more, which is all the others can keep). An ascetic keeps a tenth of their work, sits out of
battle, marries nobody and has no children (nor does their spouse), gains 0.5 standing a year and makes three others in
their camp 0.02 more devout a year. One whose household has less than half a month of food is given half a month by
the best-off devout of their faith in their camp (who keeps at least 3), for 0.3 standing per month of food. A faith
prizes the life (0 to 1) a twentieth of the way a year towards 20 × the share of its grown-ups who live it plus their
mean devotion × (0.6 × the share who write + 0.4 × the share in towns); a new faith starts where the one it broke with
was.

**Orders:** once a year three or more ascetics of one faith in one camp with no order found one with a chance of 40%,
and every ascetic of that faith who takes it up there later joins it. It feeds a member who is short a month of food
out of its store. The devout of its faith give it 2% of what their household has beyond 12 months, times their
devotion and 0.5 + 0.5 × how far the faith prizes the life, up to what it wants (18 months of food for each member
and the cost of land for three plots each). With 6 months a member in hand it clears plots on its parcel for 8 food
each, up to three a member, while there is room; these count as cleared land nobody else can take, and yield 0.5 food
a plot a month as far as the members can work them (three plots each). It loses its land if its people lose the
parcel, and comes to an end after ten years without members or when its people are gone.

### Charity

Faiths may come to teach charity as a duty (`charity.rs`). Each year a faith that doesn't comes to with a chance of 4%
× its grown-ups' mean devotion × (0.02 + 0.98 × the mean of the shares who write and who live in towns) × (1 + 2 × the
share going hungry); a faith that broke with one that taught it keeps it with 80%. The teaching starts at 0.3 and goes
a tenth of the way a year towards its followers' mean devotion; someone holds the duty at that times their own
devotion. Each month a believer whose household holds more than 6 months gives 5% × duty of the rest to the hungry of
their camp outside the household, the hungriest first, up to a month each (it comes off their hunger), for 0.3
standing per month given. A patron feeding a hungry client gives, rather than lends, their usual share plus half the
rest times their duty (`food`). Once a year a lender forgives a starving debtor their food loan with a chance of 30% ×
duty. A temple of such a faith gives out 1 + its teaching times what it would of its stores to the hungry
(`publicworks`).

Small worlds (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2`, 300 years, seeds 1 to 3): 4, 0
and 36 people took up the life (2 of the 4 in seed 1 when many were hungry), living 41, 0 and 448 years in it; seed 3,
the only one where many came to read, had 2 orders, both outliving their founders, with 9 plots, given 1,362 food and
feeding their members 1,300. An Iron Age start (`--start-age iron`, seed 1, 250 years, with orders given up to 5% then)
had 25 ascetics and 2 orders, which both came to an end. 4, 1 and 5 faiths came to teach charity (and 2, 0 and 7 kept
it from the faith they broke with), and the 250-year Iron Age run had 9; believers gave 10 to 323 food in some 300 to
2,800 gifts, patrons gave 2 to 967 food they would have lent, and 0 to 185 debts (up to 103 food) were forgiven the
starving. The Iron Age run gave 1,723 food in 27,979 gifts. All three small worlds ended with fewer people than
without these (806, 251 and 1,370 against 1,113, 346 and 2,280); with so few ascetics and so little given that is
more likely chance than either, but three of three is worth watching.

Those runs were at a third of the chance of taking it up, when orders were next to never founded: of a people's grown-up
months 3 to 5% are lived by someone who could go, nine in ten of the rest of the devout being held by a spouse or a child.
From a Bronze Age start (`--grid 6 --across 32 --capacity 75 --tribes 4 --farming-tribes 2 --pastoral-tribes 2`, 200 years,
seeds 1, 3, 4, 7 and 31) 6, 5, 8, 9 and 12 people took it up at the old chance and founded no order; at this one 22, 36,
21, 45 and 16 did, founding 1, 2, 1, 4 and 2, and never more than 0.9% of people lived it. The limit is there for longer
runs: without it a Stone Age start (`--tribes 4 --start-age stone`, seed 12) had up to 5.1% living it by year 859; with it
at most 1.4% in 900 years (6 of 432 people), with 13 orders founded.

The report has lines `Ascetics:` and `Charity:`, the CSV the columns `ascetics` to `order_plots` and
`charitable_faiths` to `debts_forgiven`. `--no-ascetics` and `--no-charity` turn them off; both need belief. Draws
are on `World::ascetics_rng` and `World::charity_rng`.

### Living a life

With `live` one person waits for you to choose whom to wed, follow, rob or fight, and whether
to go for the seat or lead a war. A deed takes days out of their work, up to 20 of the 30 in a
month. What others think of you starts with kin, camp, following and wrongs. Time spent together
and gifts count in your favour, and the memory of them fades by 1.5% a month. A suitor waits
for an answer. Both must be eighteen and they cannot be close kin.

Your kin and your patron cannot count you in when they weigh the two sides of a quarrel.
You can still be levied, taken captive or carried along when your household moves. You
won't volunteer for pay, back a raid or hire a company on your own. Wages already owed
still come due, and if you rule, help is still sent for when someone comes to take your land.

If sworn to a captain or ruler you can refuse the next march. Only if called when
the party sets out do you leave the band, break any oath to the ruler and lose your
good name. You can take your word back up to then. Defence at home is another matter.

The starving can sell themselves for a month and a half of food. A creditor can still
call a debt in. Once a month a hostage can try to slip away, or a captive run for home,
a haven or the wild. The chance shown allows for finding a haven when that is the only
way out. A beating or death may await a runaway caught. The bound still rise together.

No one spends your savings on horses or gives away your cattle at a rite for you. If you
rule, age and fear alone won't make you yield the seat. Others can still throw you out.
With nobody played, reports, yearly figures and fingerprints held steady across three
150-year runs (seeds 3, 17 and 29). After adding the choices about marching,
judgment, captivity and hired bands, all three still matched byte for byte on
two small islands over 60 years (seeds 3 and 17), and over the first three
years in Italy (3) and Greece (17).

A ruler can ask six soldiers to serve all year and take on more as the pay allows.
They must be paid before they can be sent home. A band hired for the next attack
asks half a month's food and three tenths for each fighter still free to come.
The fee changes hands when the party sets out. Call it off before then and there
is nothing to give back. The odds count the levy and the strongest band within
reach at today's price, with the same allowance for fighting in formation as on
the march. Who turns out and who keeps their word remain to be seen.
A company brings its households and draws 0.35 per fighter each month.

When grain is dear and people are hungry, the ruler can fix the price. Once the
shortest term is up the ruler can lift it. Neither full stalls nor empty ones lift
it for you. A devout ruler of a harsh people can order persecution and call it off.
Who gets pressed and what they do about it follow the same customs as before.

A gift to the priests comes from the household. A ruler can buy a blessing when
the houses are restless, tax the priests at one percent a month, restore their
exemption or seize two fifths of what can be taken, at most once in ten years.
Penance costs half the spare food and half the coin and ends the tax.

With nobody played, all four small island runs kept the same fingerprint, report
and yearly figures as before these orders. Three ran 150 years from stone (seeds
1, 2 and 3) and one ran 120 years from iron (seed 1, fingerprint `2a8c9ff5`).

At year's end a ruler can ask a crowded camp to sail once. With 120 grown people
the chance is 40% if there is a shore worth settling and enough households can go
and stay. A colony's ruler can break the bond with the mother people at once.

A citizen may stand and settle their vote on war before the next assembly. Only the last
answer counts, once, if they are still a citizen. The odds of winning use today's voters
and rivals, drawing lots 128 times on separate dice when more than twelve stand.
You swear to a new ruler unless you have said you won't, and can swear later. Refusal leaves an oath to
the present ruler in force until the new ruler takes the seat.

Children and captives can give only food of their own. Before you give a feast the same seller
is asked what they could spare and what they would take for it. If you cannot lay out even
half the fare, you keep your five days.

You hear who stopped following you. Food on the page counts the store you eat from and the
grain you can draw on. Coming of age can leave you with a store of your own and nothing in it.
When a quarter or more disappears in a month, at least two months' food for one, the story
tells of a change of hearth or where food went. It counts such things as gifts, loans, tribute,
the common granary and rot as they happen. Meals alone pass without a word.

You can take up a god your neighbours keep, or give up one of yours while you have another.
A prayer in trouble waits on what becomes of the trouble. In quieter times it draws a little
of your devotion from your other gods. Food offered goes partly to a priest if there is one.
A priest needs a calling and someone willing and able to keep them.

A household head chooses whether to clear a plot, sow in season, try for a herd or slaughter
an animal. A house can take months of work, and so can a shield or a bronze blade, made for
yourself as a smith makes them. You can sell what you make for food or coin and buy from any of
your people within reach who has some to spare, or ask a guild to take you in. Trade with other
peoples stays with the caravans, as it is a people that sends them, not a person. A tavern
serves beer and gives people a place to play for stakes once they are eighteen.

You can tend somebody who is ill. It may take a month off the illness, more likely the better
healer you are, and you may catch it. Whether an illness kills is settled the day it begins, so
tending cannot save the dying, but if a second illness comes that month your care counts for
as much as any healer's.

Until you give standing orders, experience and temperament still guide sharing and dues.
A fixed rule or a promise of equal shares takes precedence. Where households keep stores,
their own custom can follow your example after two years in the seat. You can ask up to
30% at home. The share a head offers depends on the strength on either side, ties to you
and grievance. Asking more leaves that share unchanged, but keeping more can add to
grievance. Peoples under you owe food and grain twice a year. You can waive the payment
without giving up your claim.

When heads offer less than half, you can leave them be, buy one off with up to a month's
food or face one if your side is stronger. Defeat costs the seat. Nobody is called away
to work for you unless you give the word. You can see the work and the number who would
go for up to three months. Where followers have a say in who succeeds you, they may heed
the name you leave them if that person can still stand. Your estate goes as before.

When you sit in judgment the case waits, whether as patron, ruler, elder, priest or royal
judge. A tavern debt, the closing of a house, a claim for goods taken and an accusation
of witchcraft wait in the same way. Even an overlord may have a claim to hear from abroad.
An appeal waits for the higher judge in turn. The first bench earns or loses standing
as usual. If the gods settled it by oath or ordeal there is no verdict left to give.
You hear the evidence and the chance of conviction, and the news keeps the culprit's name quiet.
Up to four cases wait, the gravest first; the rest, and any you leave for a month, go by the
usual roll. Whatever hangs on the verdict (a gang given away, a grudge) waits for it as well.

Two rulers left to themselves have a small chance each month of swearing peace or matching their
kin. When you send to ask, you get a year of those chances at once and one answer a year. Played
from the seat in Greece, asking at the monthly chance had come to under 2% a time. A ruler who
would have agreed with yours now asks you first. Peace still needs scribes on both sides.
Your people never start a war or stop paying tribute in your name, but a captain among them
may still raid with their own warband.

A chief can ask a neighbour for tribute outright. They pay out of the same fear as when war is
about to come, and resent it if they won't. When every people that holds land pays yours, or
pays someone who does, or is gone, you are called emperor or empress. Nothing else comes with the
name. Those who pay stop when they fear you no longer, and far places still slip away.
The World tab counts even the distant peoples still to win. Outcast bands hold no land.

**What asks for an answer.** Once the month has turned, `living/moments.rs` looks for what needs a
decision and shows at most two, the gravest first: a faithless spouse, hunger at home, a suitor,
someone of the family ill, a follower or friend going hungry, an old grudge, someone who bears you
one, fighting when you are sworn to march, a fair chance at the seat, someone unmarried who would
likely have you, a quarrel between two neighbours, a leader you could follow and an offered lesson. All of it is already so in the world and no dice are thrown
to pick. The answers are deeds like any other, so a saved story plays back. Letting the month turn
is an answer too: someone ill or hungry holds you in 0.1 less regard for it. The same person
brings up the same thing again after 3 months of illness or hunger, 6 for a suitor or a war, 18 for
a grudge, a match or a lesson, 12 for a quarrel and 36 for the seat or a leader. When a spouse strays, the usual roll to forgive
or leave is not made for whoever is played, who chooses instead. Asking for food works more often
with the generous and with those who think well of you, comes out of their own store, and costs
0.05 in regard. A quarrel can be talked down (`mend`, 3 days), which ends the grudge, or you can
take a side, worth 0.15 in regard with one and as much lost with the other. In one forager's life in
world 1, from 19 to 44 with the first peaceful answer taken each time, something asked for an answer
in 80 of 300 months, mostly illnesses and quarrels. With nobody playing, or with a life lived under
`--no-situations`, small islands (seeds 3, 17 and 29 over 100 years, a life on seed 3 over 60) match
the version before in fingerprint, report and CSV.

Nobody goes easy on you. A judge weighs what you did as they would for anyone, and a chief
fights for the seat. The page tells the danger first: what a judge would likely give you, and
your chance of the seat. The page and the command ask the same question in `living.rs`. A fight
or a challenge is tried 200 times on dice of its own to give an estimate, and nobody is touched.
In trials that come to blows the page counts the allies on either side and their fighting
strength, and names the two who came most often for each. People following the same patron
may turn against that patron together. In 16 of 20 fights with four other followers of the
chief, at least one joined the challenger. The real fight is settled as any other. When you die you
can take up the life of a child or another of your family. The story is kept as commands.
With nobody playing, seeds 3 and 17 on the six by six island with two farming peoples gave
the same reports, CSV and fingerprints after 144 months as before (`7e829f88`, `2abbcdf3`).
Over 350 years, with gangs, raids, wars and worship, seeds 3, 17 and 29 gave the same reports,
CSV and fingerprints as before (`aec86034`, `fb2e9a17`, `605f765a`).

**The camp on foot.** Whoever is played can walk about their own camp, seen from above. `living/ground.rs`
says who lives there, in which house and what each does by day; `src/walk.js` lays it out, always the same
way for the same camp, and draws it with the pieces of `src/sprites.js`. It only reads: a test walks about for a year of months and the
fingerprint stays the same. The day goes round in about half an hour while the month stands still, so the hour is
only for show, and only the days spent on deeds count.

The ground is marked in squares of a pace and a half. Everybody moves one square at a time, up, down, left or
right, never aslant. A square is open if nothing stands on it and it can be walked to from the fire, so nobody
is sent where there is no way, and every door, field and temple is given the nearest open square. In made-up
camps of 56 to 1,000 people, over a whole day, nobody left the open squares; a town of 1,000 took half a
millisecond a step.

People keep to the place the hour gives them and shift only every minute or two, children a little oftener.
They do not all set out together, and no more than one in twelve are walking at once. Whoever is being walked up
to, or stands within reach of the one who is played, waits for them until it is time to sleep. In camps of 59 and 155 people
3 to 5% were walking at midday, where 22 to 30% had been before.

It is all pixel art: sixteen dots to a square, drawn on a small sheet and blown up by a whole number, so every
dot is the same size. Men and women differ in outline as well as colour. Men are broad, bare-legged in a tunic to
the knee, with short hair and often a beard. Women have long, plaited, knotted or covered hair and a wide gown to
the ground. Children, the old and rulers have their own looks. The map is inked as before and then set in dots
two points wide, and up to four from close by (`dots` in `src/map.js`), with the names written over it so that they can be read.

Every door leads to a room, if it is open to whoever is played: a bed for every two who live there, the fire in
the middle, food in jars and sacks, a chest, and the household's own goods hung on the wall. At night and when ill
people lie in their beds; in the evening some sit by their own fire. A signpost stands by each way out to another
camp. A fight blow by blow is shown a round at a time, with what is left of either's strength and breath over them.

Only those of the same camp can be spoken to. They answer from what is true of them: their health, their kin,
their trade, their gods. A grudge, or what they think of whoever rules, they tell only to someone they hold
in some regard (0.35). What can be done with them is what the lists already offered, by the same rules and at
the same cost. Children under two are carried by their mother or, without her, by someone else of the household:
in a cloth in front in their first year, on the back in their second. A hearth shows the food and goods of all who live there. Among your own people
your door and those of close kin are open. Elsewhere it takes a grown person's regard of at least 0.3.

A visit leaves the household where it was. Count a day for a level step by the trader's reckoning,
rounding up each way, and pay for both on setting out. The month brings everybody home. Where the two
peoples are at war or relations have fallen to −0.5, a local hand may strike at the visitor. The same
reckoning of nerve and strength that sends people after an enemy across the border decides it.

A challenge gives the fighters up to ten exchanges. Both start with 360 added to the health of a
duel so the blows can add up. Whoever has less left at the end goes down, the challenger on a tie.
Ambition lends the other fighter nerve. On 20 pairs of founders, seed 3, Fight gave the challenger
51.8% on average. In 10,000 bouts each, fighting as the other did won 50.77%, striking every time
52.33%, and saving heavy blows for an opening and guarding when winded 52.38%. The winner and loser
go through the same reckoning of injuries, grudges and blame as a quarrel settled at once.

### Playing a god

Somebody may be one of the gods (`godhood.rs`), from the page's **Play a god** or with the act `play`. People go on choosing whom to pray to, thanking and forsaking
as under Many gods and Pantheons; the player only hears what is asked of *their* god, and may answer. A prototype: the numbers are first guesses.

**What is different in such a world.** Whether an illness kills is otherwise settled the day someone falls ill, so whoever is there to pray gets well. Here those who
would have died lie dying until the month after next. And people who hold to the god bring it anything, as if it were a quarter as fit for that as for its own business.
Nothing else changes, and none of it draws a random number.

**Power** starts at 20, holds 100 at most and grows each month by 0.07 times the root of the god's devotion (everyone's share in it added up). **Prayers** are for
a life (save them 8, a dream 3, or the life of whoever asks for their child's, 2), a birth (3), rain (25, for everyone under that drought, or a dream that has them wait, 3) and justice over a grudge of 0.3 or
more (ease their heart 3, lay the other low for 6 months 7, strike them down 15). Someone hungry who holds to the god may ask for food (6, a month of it for all who go hungry in that camp), and those who
are ill but will get well ask too: the god can only take the credit (1). Whoever sees a wonder gives the god a further 0.2 of their devotion. Someone who dies unheard is counted, and their kin forsake the god as they would any other.
The rest are small things that pass by themselves, and earn thanks all the same. **Signs** (5) say good or bad to whatever a people asks for a year (see Omens and oracles), and **plenty** (30) blesses its land.

**Wishes.** Those who give the god at least a quarter of their devotion bring it other hopes. Someone who hunted big game that month can have
the herds restored by the camp if below 90% (3), or learn half what remains to learn of hunting (2). A suitor turned away by a woman whose eye he just fails to catch can have
a little charm with her (3), or look elsewhere (1), for a year. Neither answer makes a match. A wife and husband neither of whom has had a child can have twice the
usual chance of conceiving for a year (4), or a month's food each (2). Both must be at least eighteen, as must the suitor and the woman he courts. Someone with
ambition of 70 or more may ask for the chief's seat. Give three in prestige to the rival (3), or to the chief (1), and leave the seat to whoever can hold it.
Whoever is given what they asked holds it for a wonder (0.2), and whoever is taught or fed instead gives 0.05.

**In numbers.** The page counts all of someone's devotion as 10 points, so a wonder is worth up to 2, less the more they give already. Every answer says what it costs in power, what it brings
in devotion at once (worked out by the rules that then do it, and tested to be the same), about how much more comes later in thanks, and what it does; so does doing nothing. Killing somebody
who holds to the god costs what they gave it. After an answer the page says what changed.

**When time stops.** Each prayer weighs something (9 for a life; more from chiefs, priests and those helped before); the page stops when the weight of the gravest new one and the months since the last stop come to 14, the first time as if
10 months had gone by already. Small prayers, of a weight under 6, are shown only as far as there are fewer than three graver ones.
One parent speaks for both about a sick child. A wish takes precedence over a passing illness. At most one wish comes through a month, the kind least recently heard first.
A year passes between wishes of a kind, two for hunting or for the same person. A passing illness or small grievance from the same person waits two years too.

Over 30 years with no answers, playing each god first in some adult's devotion after the first month (40 gods, grid 12 with seed 1 and the usual land with seeds 1 and 7),
time stopped 22 to 47 times per god, up from 12 to 45. Of the prayers shown at stops, passing illnesses fell from 571 in 1,723 to 277 in 1,738.
Three gods still heard of passing illnesses at least a third of the time. There were 495 prayers for game, 55 for love, 15 for a first child
and 33 for the chief's seat, none of the last on the smaller land.

**Contests.** With a devotion of 100 points, and 100 more for each role won, and at least half its rival's, a god may contend for a role (30). For three years people ask either
god for it, and whichever is thanked more, each feast counting 3 and each wonder 3 and a twentieth of the followers, has it from then on. With fewer than 10 thanks in all it goes on for up to ten years more, and then
nobody has won. Whoever loses one they began loses all power and the last role they won. Other gods don't yet begin any.

**Who is praying** (`petitioner.rs`): each prayer shown says in a line or two what is most telling of whoever asks, and under **Their life** gives family, standing, work, nature, troubles, gods and what the
chronicle wrote of them; the same, shorter, for the child or the wrongdoer it is about. It is all read off the world, only for the five prayers shown, and nothing is made up.
Names repeat within a people, so here whoever shares theirs with somebody living is told by a parent, *Wija (Yawani's daughter)*, or else by whom they are married to, or as the elder and the younger or the first and the second.

Whom the god helped is followed: it hears when they lead a people, become its priest, or die. A god nobody knows any more is out of the game. All it does are acts, so a game run again from them gives the same world, and where nobody plays worlds are the same to the last bit.

### Omens and oracles

Leaders ask the gods before acting (`omens.rs`). **Asking:** before a war or raid they have settled on (chiefs and warband captains alike), a move of camp, the sowing (once a
year, the chief or else the most devout farming head) and on taking the seat, whoever decides asks with a chance of 95%, 15%, 70% or
80% times 0.3 + 0.7 of their devotion. The answer is a draw: good 35%, bad 25%, else nothing; where a people keeps a year of feasts
(see `calendar`), the deed's own month (war, hunt for a move, sowing, the head god's day for a seat) adds 15% to good, and the month
of the dead 15% to bad. **Readers:** the best-known oracle within 6 steps, else the people's most devout priest, else the asker
themselves, counting for 1, 0.85 and 0.6. Whoever goes to an oracle brings 5% of their household's food, at most 3, into the temple's
chest. **What comes of it:** a bad omen is heeded with 80% (100% before a war) times devotion times 1 - half their ambition times the reader's weight: a
war is called off for now, a camp stays this month, the sowing waits for the second month of sowing. A war gone into after a good omen
has up to 10% more fighting heart (times the people's devotion and the reader's weight), after a bad one up to 8% less. A good sign at
an accession adds up to 0.08 to how far the ruler's right is held (see `legitimacy`) and 1 standing, a bad one takes as much off.
**Shrines:** each answer a priest gives where the people has a standing temple of its faith adds 0.3 times the priest's devotion to that
temple's renown, and each answer the temple gives as an oracle adds 0.3; renown keeps 99% a month, and a temple over 1.2 is an oracle.
A ruler asking an oracle with three times 8 food to hand buys a good answer with 50% times ambition times lukewarmness; it comes out 30%
of the time, and the oracle keeps 40% of its renown.

Small worlds (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2`): seeds 1 and 3 over 300 years asked 496 and 414
times, mostly before sowings (418 and 330) and at accessions (52 and 66); 118 and 97 answers were bad, 28 and 35 sowings and 2 and 1
moves were put off, and 1 war of 8 was called off in seed 1 (3 were asked about in seed 3). One temple in each became an oracle,
read 49 and 21 times, taking 54 and 37 food in gifts; 3 and 1 answers were bought, 2 found out. Seed 4 over 600 years asked 1,614
times, 714 of them of oracles: 7 temples became oracles (1 still known as one at the end), took 1,260 food in 647 gifts, and sold 60
answers, 17 of which came out; 102 rulers had a good sign at their accession and 72 a bad one. Those runs
were before captains asked, and with leaders asking before a war at 60% and heeding at 80%; captains lead most raids, so
most fighting went on without a word from the gods. From a Bronze Age start (200 years, seeds 1, 3, 4, 7 and 31) 6, 7, 15, 5
and 16 wars were asked about then and 5 of the 49 called off; now 47, 17, 71, 82 and 29, with 24 of the 246 called off. The report has a line `Omens:`, the CSV
`omens_read` to `oracle_gifts`. `--no-omens` turns it off; it needs belief. Draws are on `World::omens_rng`.

### Generals

Leading a host is an art (`generals.rs`). Every battle (`intertribal::battle`, from a raid to a mutiny, and
the battles of a war over a seat) has one leader to a side; naval battles are left alone. A ruler on the field gives the command to themself or to someone of their own people
there who has led before, is close kin or a client, or leads a warband or officers a standing army. They
weigh ability (what someone knows of the art, plus up to ±0.1 for wits; seen at half by a ruler of
intelligence 0 and at 1.5 times by one of 100), trust at half weight (kin 0.3 + 0.6 × the ruler's kin
preference, a client 0.5, a comrade in the ruler's warband 0.3, plus 0.4 × loyalty) and fear at 0.8
(ambition × (victories / (victories + 4) + half their art) × (1 − 0.6 × loyalty), less for kin). Leading in
person is worth 0.5 × (0.3 + 0.7 × ambition), less 0.03 a year past 45; whoever leads already has 0.1 in hand.
With no ruler on the field their general leads, or whoever is most able.

The better-led side fights 1 + 0.3 × art as hard, before the 1.5 power the odds go by, and a beaten host
loses up to 30% fewer under a good leader. A battle of 40 or more teaches each leader 8% of what is left to
learn (a fifth of that for a skirmish of 8), times 0.5 + intelligence, 80% of it in defeat; up to six
captains and officers under them learn 30% of that and a tenth of how much better the leader is. Five
years without a battle, and age past 55, each take 5% a year. A victory brings 1.5 prestige times the odds
(0.5 to 3); between peoples, five victories may bring the Victorious and two won against more the Fox.

A general who won battles and is passed over bears the ruler a grudge (0.2 + 0.1 a victory up to six, times
0.5 + ambition). Each fighter remembers the most famous leader of their own people they fought under, and in
a war over the seat follows them as if sworn, at 0.5 + 0.5 × victories / (victories + 4). Each month a ruler's
general, or one who led for them, with two victories or more makes up their mind to go for the seat with
chance 5% × fame × (ambition − 50) / 50 × (1 − loyalty) × (1 − kin preference, for close kin) × (1 +
grievance + grudge), twice that with the standing army they command; whether anyone follows is up to
`civil::takes_up_arms`. Standing armies make officers of those who know the art too.

In a 350-year small world (seed 4) rulers gave 133 commands (33 to themselves, 22 to kin, 36 to
favourites, 42 to the most tried) and passed over 34 who had won; of 383 battles 117 were led better on
one side, which won 74 (63%), 11 of them against more. The best came to 0.57; six generals dared and one
found enough behind them for a war. In an Iron Age start (seed 3, 120 years) 91 commands, 498 battles,
221 better led on one side and won by it 119 times (54%), 9 against more; the best reached 0.66, two dared
and nobody followed them against kingdoms that big. Rulers mostly give the command to the loyal and the
unambitious, so few generals ever want the seat. The report has a line for it, and the CSV
`able_generals`, `commands_given`, `battles_better_led`, `better_led_won`, `won_outnumbered`,
`generals_rose` and `top_generalship`. With `--no-generals` nobody leads better than anyone: the same
worlds as before.

### Land hunger

What comes of it when more people would plough than there is land to plough (`agrarian.rs`). Before each sowing a
people counts the households that know how to farm and have no fields, camp by camp, against the plots still to be
cleared near enough that the walk leaves four fifths of the day (four plots to a household). The share of all households left without, over a third, is
how much land is wanted, 0 to 1.

**Rents.** Tenants used to pay 33% of the harvest whoever the lord was and however many wanted the land. Now a lord asks
0.8 to 1.3 times that by how much land is wanted, up to a quarter more or less by how much more ambitious than
generous they are, between 20% and 50%. **The market.** Great houses that find no land for sale, and tenants with the means to own
what they rent, push up what land goes for. A smallholder's food is as good as a lord's: a lord comes first only where
the seller would stay on the last of their land as a tenant. A tenant who buys gives back as many rented plots.
**Anger.** Rent weighs on a tenant by how high it is, and having no land weighs on a farmer up to 0.55 where it is wanted most.
Rebels who win share out what the lords of the place plough past four plots, two to a household without any. **Veterans.** Someone let go,
retired or paid off after five years as a soldier, who can farm and has no land, is given two plots by a ruler 20% to 90%
of the time by how generous they are, in a province if there is room and else at the edge of the people's land; a province with
veterans in it holds a little less against the ruler (3%).

**Land is seldom short.** In 11 small worlds (`--grid 6 --across 32 --capacity 75 --tribes 2`; farming for 350 years, seeds 1 to 3;
bronze and iron starts for 80, seeds 1 to 3; bronze starts of 300 people for 60, seeds 1 and 2) three wanted for it by more
than 0.05 of 1: iron seed 1 for 6 years (0.68 at most), iron seed 2 for 46 (0.51) and the 300 of seed 2 for 8 (0.33). Elsewhere
hunger, war and plague kept people from filling the land, and whoever was put off a field cleared another. So rents went down
rather than up, to 25 to 27% on average; the highest anybody asked was 43%, and it was asked in iron seed 2. Smallholders
outbid lords for up to 15 plots a world, and 28 of 40 veterans who had earned land were given some, 10 of them in a province.
Rebels shared out 10 plots among 8 households, 8 of the plots in iron seed 2. The three farming worlds had 9 risings, but none of
them ever wanted for land, so that is not the anger of the landless. In Italy (`--start italy --years 100 --seed 1`,
8,258 people by the end) land was wanted by more than 0.05 in 9 years of 100, 0.13 at most, and 34 of 48 veterans got land, 30 of them in a province. The report has a line `Land hunger:`, the CSV `land_hunger` to
`veterans_settled`. Draws are on `World::agrarian_rng`; `--no-land-hunger` turns it off.

### Honors

Who sits at court beside a ruler, and what a people gives those who did well by it (`honors.rs`).
**The court.** The ruler of any people that has a ruler and more than chiefs, with 60 free grown people or
more, looks once a year, and on taking the seat, for a steward, a marshal, a high judge and somebody to keep
what is written; the names differ by kind of rule (a kingdom's chancellor, a republic's keeper of the purse).
Each is scored by ability for the post (wits, writing, the art of war, a judge's bench) times 0.5 + the ruler's
wits, plus 0.5 × trust and 0.3 × rank × how much birth counts, less 0.6 × fear, both as for a general, and 0.15
for whoever sits there already; nobody under 0.3 in ability is taken. An officer has 0.3 months of food a
month from the ruler's stores, and after six months without it they start to go home. The court waits
through an empty seat, and the next ruler chooses again.

**What it does.** A court hears up to 10% more for its steward, 5% for its marshal, 15% for its judge and 20% for
its scribe of the quarrels that come in from afar (`realms`). The steward saves up to 30% of the dues that would be
lost on the road, and one more ambitious than generous or loyal keeps up to 15% of what arrives. The marshal
commands where the ruler isn't, after a magistrate, and the high judge goes by the law. Officers side with
the ruler who made them at 0.7 of what someone sworn would. The ambitious runner-up holds it against whoever got the
place, and anyone put out, against the ruler.

**Triumphs.** Whoever won against 25 or more, or conquered a people against 8 or more, asks to come home in triumph, at
most once in five years. Where citizens meet or a council rules it is theirs to say, else the ruler's: 0.35 + 0.4 ×
how great it was + 0.4 × trust − 0.9 × fear − 0.2 × the ruler's ambition. A triumph is worth 3 to 6 prestige and costs
the ruler a feast of up to 15% of what they have; the town lets go of 15% of its grievance, the host of 25%, and those
who marched with the general follow them the more in a war over the seat. A refusal is a grudge of 0.2 to 0.6, which
`generals::rising` weighs. **For life.** One living magistrate of two years, officer of five or victor, past 45,
may be held for the first citizen (or the companion of the crown), and where birth counts a triumph
passes to a child. All of these make people sooner back someone for the seat or a magistracy. Whoever
is played as a ruler answers for triumphs and honors themself (*Your rule*).

Six small worlds over 80 years (`--grid 6 --across 32 --capacity 75 --tribes 2`, bronze and iron starts, seeds 1 to 3) made
469 officers, who stayed 4.3 years on average for 7,216 food in pay; 158 were put out, 11 left unpaid and 92 rivals took it
ill. There were 4 triumphs, one of them a ruler's own, and 6 refusals, and 50 people were held for the first of theirs. The
largest realm held 59% of the land, as without honors (60%), and 48% of the people rather than 38%; no province rose rather
than 5. Six worlds are too few to tell that from chance. The report has a line `Honors:`, the CSV `courts_kept` to
`honored_living`, and the live view lists who is at court. Draws are on `World::honors_rng`; `--no-honors` turns it off.

### Right to rule

How far a people accepts that its ruler ought to sit in the seat is a number, 0 to 1, kept for every
ruler of a chiefdom under statecraft (`legitimacy.rs`). It starts from how they came to the seat: the
child or close kin of the last ruler with 0.2 plus 60% of what the last held, someone the custom chose
with 0.45, someone who followed a ruler dead or gone with 0.35, and someone who took the seat from a
living ruler with 0.12. Each month it moves toward where it settles, a sixtieth of the way up or a
twenty-fourth down: 0.45, plus up to 0.15 for twenty years on the seat and 0.2 for four generations of
one line (real or written), plus, times the people's devotion, 0.2 if the priests have declared the
ruler chosen, 0.1 for the temple's blessing and up to 0.05 for three temples, less 0.35 for being put
out of the temple and 0.1 for taxing it, less 0.45 times the share of grown people going short beyond
the tenth that do in any lean month. Land lost to a neighbour takes 0.05 off, land won adds 0.02, and
a broken treaty or league takes 0.06.

**Priests make it.** A ruler holding less than 0.6 may court the priests (monthly chance up to 1 in 12,
the more ambitious and the less thought of, every five years at most): they bring three tenths of what
they can spare, up to six months of food, and are declared chosen with a chance of 0.7 times the gift's
share of six months, for priests of no great calling, or the ruler's own faith, for those of a strong
one, mixed by the priests' calling. That adds 0.1 at once
and the 0.2 above, and passes to their kin. A ruler little thought of and devout also holds rites at a
temple (1.5 food, 0.03 times devotion). Priests who put a ruler out take the word back and may name the
strongest living claimant in their place. Where annals have been kept for twenty years and there is a
literate scribe, or where the ruler keeps a poet, a ruler of no line may be written or sung into the
line of someone who ruled at least thirty years before (chance 1 in 120 a month at most), which counts
as three generations.

**What it does**, all bounded and none decisive: challenges and coups for the seat are 1 + 0.8 × (0.5 −
held) times as likely (0.6 to 1.4); the share it takes to turn a ruler out (`crowns`) moves from half by
0.12 × (held − 0.5); in a war for the seat everyone leans 0.2 × (0.5 − held) to the rival, and the
devout up to 0.15 more to someone the priests named, who is half again as ready to come for it; when a
ruler dies the leaders want their close kin 0.3 × (held − 0.5) more (`heirs`).

In a small world of 350 years (seed 4) rulers held 0.48 on average over 1,229 ruler-years, 8% under
0.3 and 16% declared chosen; 37 rulers courted the priests and 20 were declared chosen, 6 had that taken
back, 7 were written or sung into an older line. Rulers turned out by someone living had held 0.42,
those who died in the seat 0.47. Against the same world without it, reigns were 8.0 years on average
instead of 6.6, with 57 challenges for the seat instead of 42 (60% won instead of 71%) and 14 civil wars
instead of 11. In a 120-year Iron Age start (seed 3) rulers held 0.43 on average, 5 of 10 who courted
the priests were declared chosen, 13 rites were held and 4 rulers were written into an older line;
those turned out had held 0.33, those who died in the seat 0.39; reigns were 5.1 years against 4.3,
with 64 challenges against 49 and 20 civil wars against 15. One seed is one history. The report has a
line `Right to rule:`, the CSV `right_rulers` to `right_rites`. `--no-legitimacy` turns it off; it needs
statecraft. Rolls are on `World::legitimacy_rng`.

### Descent

**Through fathers** (`descent.rs`). How far a people's land goes to sons only (`inheritance`'s
`sons`, or, without that custom, half of how far it splits work by sex) is how far power goes through
men. Where land goes to sons more often than not, the eldest son of the last ruler comes before his
sisters wherever custom calls for a child of the last (a kingship, a hereditary chiefdom, the backing
custom gives an heir), and in a kingship a brother or nephew of the last comes before a daughter.
**Who people want.** Whoever weighs whom they would sooner have lead (`heirs::liking`: successions,
elections, sides in a civil war) thinks the less of a woman, by 0.5 times how far land goes to sons.
**Who will fight for her.** Where power goes through fathers, each who comes to a woman's side when
she fights for the seat or her place stays out with that same chance (and is left out when a player's
odds are weighed, see `living.rs`). **A mother for the seat.** A
ruler's widow, alive, free and at home, minds a kingship for a child too young to rule before any
other kin, and a grown daughter minds it for a younger brother where sons come first.

Eight small Bronze Age worlds (6 parcels to a side, 2 farming founders, 150 years, seeds 1 to 8): of
the 404 rulers seated outside regencies, 81 were where power went through fathers, 16% of them women,
against 22% elsewhere. Overall women held 23% of reigns against 20% without it, regencies counted: only
a fifth of the seats were in such peoples, and 16 seats were minded for a child, 6 of them by the
child's mother. 35 who came to a woman's side in a fight stayed out. The report has a line `Descent:`,
the CSV `women_seated` and `rulers_seated`. `--no-descent` turns it off. Rolls are on
`World::descent_rng`, and only for a woman's side where power goes through fathers.

### Oaths

**Swearing** (`oaths.rs`). When someone takes the seat, every free grown-up of the people swears to them,
unless they hold back their word: the chance is 0.4 times ambition times disloyalty, plus half of any grudge
they bear, so a middling grown-up refuses one time in ten. An oath binds only to the ruler it was sworn to,
and only while they sit in the seat. **Keeping it.** How far an oath holds is 0.85, times 0.3 plus 0.7 of
loyalty, times 0.6 plus 0.4 of fear of the gods (the faith custom someone holds, where there is belief):
about 0.4 for someone middling. That much less often does someone sworn try for the seat, by a challenge
or a captain's coup. When somebody does, each sworn co-client who would rise with them and each sworn
follower, kin or ally called to their side keeps their word with that chance and stays out; a co-client
keeps their following out with them. Leaders of most of a people who would turn the ruler out (`crowns`)
may keep their word and go instead, into exile with their own household. The others stay, with
nobody to speak for them against the ruler until somebody else gathers a following. (With `--no-kept-oaths` they
all leave with the first, as before: two realms in Italy lost 70% of their grown people that way.) **Breaking it.** Whoever goes against the ruler they swore to all the
same has broken it, and loses 0.3 of their name where names are kept (`reputation::forsworn`). Someone whose life
is being played (`living.rs`) breaks no oath unasked, and is told what going for the seat would break; weighing
their odds asks who would keep their word without breaking anyone's.

Seven small Bronze Age worlds (6 parcels to a side, 2 farming founders, 150 years, seeds 1 to 7): the
median reign was longer with oaths in six of seven, 6.5 years on average against 3.3; challenges for the
seat succeeded 59% of the time against 67%, and there were 305 reigns against 368. Time without a chief
stayed about the same, 37% of tribe-months against 38%. In those worlds 7 to 8 of every 50 grown-ups held
back their word, and of the sworn called to rise against their ruler 38% to 53% kept it. The report has a
line `Oaths:`, the CSV `oaths_sworn` (standing now), `oaths_kept` and `oaths_broken`. `--no-oaths` turns it
off. Rolls are on `World::oaths_rng`.

### Citizens

**Who counts** (`citizens.rs`). A free grown-up of a people who lives in a town and has fields of their own
or 5 coin put by is a citizen; nobody is made one, and whoever loses their stake or leaves the town is one no
longer. **The assembly.** Where a people has 25 citizens or more, and they are a fifth of its free grown-ups,
they meet once a year in assembly, beside whatever ruler there is; after 3 years with too few it lapses.
**Magistrates.** Each year up to 12 citizens of ambition over 50 stand, every citizen backs the one they
would sooner see in it (`heirs::liking`, less 0.15 for each year someone has served), and the two most
backed serve the year. A magistrate who is with a host the ruler isn't with commands it, ahead of anyone
the ruler named (`generals`). **War.** Each citizen leans to war by 0.55, plus 0.5 of the people's
ferocity, 0.5 of their hunger and 0.4 of how far their ambition is above middling, less 0.3 if they have
fields at stake; those over one half would go. Where fewer than half would, their people starts a war
(any of the three ways in `intertribal`) at 0.2 plus 0.8 of twice that share as readily. Where half or
more would, every citizen with a shield or armor of their own goes with a host that goes out for land or
conquest, three times in four, whoever they follow. Someone whose life is being played (`living.rs`) isn't put
up for magistrate and doesn't march this way unasked; the ordinary levy may still call them.

Six small Iron Age worlds (6 parcels to a side, 2 farming founders, 120 years, seeds 1 to 6): 3 to 9
assemblies met in each, and 2 to 5 sat at the end with 207 to 463 citizens; most citizens would not go to
war at 0% to 100% of a world's assemblies (by its ferocity), magistrates led 8 to 41 hosts and 0 to 123
citizens went to war by their own means. Wars were too few in worlds this small to tell more or fewer.
People at the end were fewer with citizens in four of six worlds (on against off: 2226/1999, 2362/3113,
1369/2136, 1144/1776, 1630/2486, 2244/1420), which one seed apiece can't tell from chance. The report has a
line `Citizens:`, the CSV `assemblies`, `citizens` and `citizen_soldiers`. `--no-citizens` turns it off; it
needs settlements. Rolls are on `World::citizens_rng`.

### Bargains of power

Besides quarrelling with the ruler, the temple, the great houses and the guilds can strike lasting
bargains with them, or with each other against them (`alliances.rs`). Each is with one ruler and ends
with their time. Each month in a chiefdom under statecraft a bargain that would suit both sides is
struck with a chance of 1 in 24 when what each side wants, give or take 0.15, comes to 0.45; it lapses
when the ruler wants it less than 0.2.

- **The altar and the throne.** The ruler wants it by 0.5 times how unsure they are of their people
  (0.6 × their mean grievance, 0.4 × the houses' slights) and 0.5 times devotion, more for a devout
  ruler; the priests by how sore the houses are at them, the ruler's faith times their calling, and
  devotion. The ruler gives the temple 2% of what they can spare each month (at most 0.5); the priests
  talk away up to 3% a month of what the devout hold against the ruler, challenges for the seat are
  0.85 as likely and the people is 1.15 times as ready to go to war. A ruler who taxes the temple or
  is put out has broken it; priests unpaid for six months leave.
- **The crown and the houses.** The ruler wants it by the houses' share of grown people (in full at a
  quarter) and their slights; the heads by ambition and by how little they are slighted. The
  collectors pass the houses' people by; heads send the ruler 2% of what they can spare each month,
  their slights fade 3% a month, their people lean 0.15 to the ruler in a war for the seat, and
  challenges are 0.85 as likely. When the houses' mean slight reaches 0.8 they walk out.
- **Charters.** The ruler wants it by thrift and by what the craft guilds and merchant houses have in
  chest and larder (in full at 0.2 months of food a head); the guilds by how mild the ruler is and how
  hard the nobles press them. They pay 2% of chest and larder each month; their discontent is 0.2
  less, their people lean 0.15 to the ruler and challenges are 0.9 as likely. A strike ends it, and so
  do six months of empty chests.
- **Against the ruler.** A temple taxed or that put the ruler out, and a house slighted 0.5 or more,
  stand together if the houses' grudges against the temple sum to under 1.5 and neither has a bargain
  with the ruler: challenges are 1.3 times as likely and priests and nobles lean 0.2 to the rival. It
  ends when they fall out (grudges 2.25) or are made up with. A craft guild fed up with the nobles
  over it (0.1) and with no charter takes the commoners' side: they come to blows with nobles 1.5
  times as often, until a charter shelters the guild.

In a small world of 350 years (seed 4) 10 charters were struck, holding 10 years each on average and
paying 406 food's worth; there were 2 bargains with the temple, 1 with the houses and 4 guilds took the
commoners' side. In a 120-year Iron Age start (seed 3) there were 7 bargains with the temple (3 broken
by a ruler who taxed it), 8 with the houses (364 food of aid), 6 charters (412) and 6 guilds with the
commoners. The temple and the houses never stood together against a ruler in either: a ruler mostly
taxes the temple when the houses are sore at it, and then they are at odds. Against the same worlds
without it, reigns were 6.4 years against 6.6 and 4.7 against 4.3, with 45 challenges against 42 and 49
against 49, but each is one history. The report has a line `Bargains of power:`, the CSV `pacts_temple`
to `pacts_broken`. `--no-alliances` turns it off; it needs statecraft. Rolls are on
`World::alliances_rng`.

### Risings of the commons

Commoners can rise together against those above them (`peasants.rs`). A free grown commoner (no
noble, landlord, merchant patrician, retainer, soldier or ruler) carries what weighs on them: their
grievance up to 3 (hunger, tribute, rents, injustice and the rest build it up, see `network`), plus
each month 1 for hunger, up to 1 for what the ruler took from their people, 0.4 for renting plots of
a lord, up to 0.8 for owing six months of food and 0.6 while beaten. At 1 they are aggrieved.

- **It starts** in a camp of six or more commoners where at least 35% are aggrieved, in a people
  with a ruler, nobles or landlords: 0.8% a month times the aggrieved share squared, six times that
  with a spark and half again under a ruler who is new, absent or just lost a war. The spark is a
  lord three or more of them hold a grudge against, a preacher (faith 0.9, grievance 2, ambition
  60), a ruler in their first two years who asks 60% of the most tribute, or hunger for 40% of
  them. Someone with a following or a grudge against a lord has to go first; the aggrieved join
  with up to 70% (the angry, ambitious and disloyal sooner), and it needs four. One rising in a
  people at a time.
- **It spreads** each month to camps within two steps, 25% times the aggrieved share there, up to
  twice that in a crowded camp. Those who stop being aggrieved drift home.
- **It ends** when the ruler (or the noble with most followers, or the greatest landlord) acts. Its
  strength is everyone sworn (lords, fighters, retainers, soldiers: 90% turn out), their own
  followers (60%) and the content (25%); the rebels fight with 1.2 times theirs. A generous, mild
  ruler who fears them buys them off (up to 10% a month): debts struck off and, from a ruler, dues
  halved for ten years and two years of sharing alike. A harsh or proud one strikes (up to 12%), or
  the rebels march on the ruler's camp (up to 10%), in an ordinary battle. Put down, the leader is
  put to death with 90% times harshness and the others with 25% times its square; the people keeps
  quiet for one to sixteen years. Rebels who win kill up to twelve lords of their camps and their
  landlords (35%) or drive them to a neighbour, keep the plots they rented, owe nothing, and kill
  the ruler (20% to 60% by their leader's harshness), whose seat an ambitious leader may take; a
  ruler who lives grants the remission. Customs think 0.03 less of rank. After two years without an
  end, or below three, they go home. The kin of the dead hold it against whoever killed them.

Small worlds (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2`): seed 4 (320
years) saw three risings, the first in year 131, of at most 8 rebels in two camps: two put down,
their leaders and one other put to death after, and one won and was granted the remission. Seed 1
(300 years) saw fourteen, seven set off by preachers and six by hunger, of up to 56 rebels: three
put down, three bought off, five won (two rulers killed, and both leaders took the seat) and three
came to nothing; 15 fell and 2 were put to death after. An Iron Age start (`--start-age iron --seed
3`, 90 years) saw three, over a hated lord, a new ruler's dues and nothing in particular, of up to
30 rebels: one put down (3 fell, one put to death), one bought off with lower dues, one came to
nothing. Most aggrieved commoners are hungry clients whom nobody leads, so risings stay rare. The
report has a line `Peasant risings:`, the CSV `risings_started` to `rising_deaths`.
`--no-peasant-revolts` turns it off: the same worlds as before. Rolls are on `World::peasants_rng`.

### Breakdowns of order

A seat that falls empty is mostly filled within the month. Where it isn't, a people can go years
without anybody whose word carries (`breakdown.rs`). When the seat of a people with a chiefdom and
40 or more grown people is empty, at least two heads with nobody above them have four or more
grown followers, the second is at least 40% as strong as the first and nobody has half the people
behind them, the seat is left empty with 15% times how close they are, doubled or tripled by a war
lost (`realm.beaten_until`), hunger for 40% of the grown, or a rising that won in the last two years
(`peasants`), and a quarter of that with an heir (with an heir and good times, never).

- **While it lasts** nothing fills the seat (`politics::politics_stage` skips it). The strongmen are
  the heads with such followings. Each month, 15% of the time, one of the four strongest falls on
  the camp of the nearest other with 70% of their following against 80% of those at home, in an
  ordinary battle; a winner carries off up to 30% of the food there (2 months for each raider) and
  each direct follower of the beaten goes over with 30%, 70% if the beaten fell. No ruler means no
  tribute, tolls or paid scribes, so records go out of date of themselves. Each month up to three
  households with nobody above them flee (4% at most, by hunger) to a people next door with a ruler,
  or the hungry take to the hills.
- **Order comes back** when one strongman has half the grown people behind them, no rival is left
  or thirty years have passed: they take the seat and a new line begins. After a year, priests or
  elders where the people is ruled by a temple, council, league or merchants (or has priests, at
  40% of the rate) put a ruler back with up to 3% a month, reached after five years, and the seat is
  filled the usual way. A ruler next door twice as strong and not hostile takes the people in, 2%
  a month and more the stronger they are. After eight years rivals may go off with their following
  (2% a month), each a people of its own; with only two left that ends it.

Small worlds (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2`): seed 4 (320
years) fell into strife twice, both times when a ruler died with no clear heir, in years 122 and 312,
for 4.4 and 3.8 years: 18 raids between five and ten strongmen killed 17 and carried off 309 months
of food, 27 followers went over to the winners and six people fled to another people; both times a
strongman won out, the second one not among the strongest when it began. In seed 1 (300 years) one
breakdown ended within a month when a rival lost their following; seed 2 and an Iron Age start
(`--start-age iron --seed 3`, 90 years) had none: heirs were clear, or one head always had most of
the people. The report has a line `Breakdowns of order:`, the CSV `breakdowns_started` to
`breakdowns_ended`. `--no-breakdown` turns it off: the same worlds as before. Rolls are on
`World::breakdown_rng`.

### Labour owed to the ruler

Walls, great works and ditches are otherwise built by those who want them: patrons pay wages out of a
chest, townspeople give free time to their wall, households dig for their own fields. A chief of a
settled people may also demand the work itself (see `corvee.rs`).

**The call.** Once a year at most, in the months between harvest and sowing, a chief who has
something to build at the seat may call men up: a wall of stone round the town where there is a
palisade and a mason, a public work there that isn't finished or has worn, else ditches for the
best-watered fields that lack them once someone knows irrigation. Nobody is called for less than six
months' work. Whether the chief calls goes with their ambition. The share of households reached
is 10% by custom, up to 25% more with good records and 10% more with clerks, and never more men
than the work wants over their three months. From each household called goes the head, else a grown
son; the well-born, specialists, fighters by trade, the bound and those out with a host stay home.

**The work.** Each man works three months at 80% of a month's pace and leaves his household a fifth
of his labour; if that runs into sowing, the fields feel it. When the work is whole everyone on it
goes home. Heavy work eats half again what a man eats at rest; the chief feeds that out of whatever
their store holds beyond four months of their own household's food, and whoever isn't fed goes
hungry. Each month at the work adds 0.05 to the grievance of the highest the man follows short of
the chief, which is what turns factions against a ruler.

In a Bronze Age start (seed 3, 90 years) chiefs called 170 times, 1,191 men in all, who served
2,160 months (1.8 each, as masons finish early), 84% of them fed by the chief. Of their work 1,580
months went to public works, which finished or mended a work 108 times (most of them
works worn below 92%, some 15 months each), 70 to walls (3 finished or mended) and 78 to ditches
(one parcel watered to the last plot), next to 25,000 months households gave to ditches. In a small
world (seed 4, 260 years) nobody knew masonry or irrigation and no public work was begun, so nobody
was called.

The annals tell of the first call anywhere and of walls the called finish. The report has a line on
calls, men, months, rations and what was finished; the CSV has `corvee_serving` and `corvee_calls`.
With `--no-corvee` nobody is called up: the same worlds as before.

### Crops and blight

Fields are sown with one of three kinds of crop (`crops.rs`). What is said of yields
above goes for grain:

| | Grain | Tubers | Pulses |
| --- | --- | --- | --- |
| Food from a plot, from seed as good | 1 | 1.05 | 0.65 |
| Yield goes by fertility to the power | 1.5 | 1.0 | 1.2 |
| A dry year cuts it, next to wild food | 1.5x | 1.0x | 1.2x |
| Labour | 1 | 1.2 | 0.9 |
| Taken out of the soil | 1 | 1.1 | 0.2 |
| Spoils in store | 1x | 3x | 0.8x |
| Months to the harvest | 8 | 8 | 6 |
| Can be eaten before it, by thieves as well | 2 months | 4 months | 1 month |
| Catches blight | 1x | 1.5x | 0.6x |

So tubers are for poor soil and dry country, and pulses rest a worn field and help over
the last months before the harvest. Pulses also count in the diet as other plants do
rather than as grain (see What food is made of). All of it goes into the same granary,
which remembers how much of it is which.

Seed is kept and gets better **by kind**. A kind that isn't sown for a year loses 10% of
what makes it better than wild. A people that arrives farming has good grain, and tubers
and pulses with 60% each, a little less good. Others get seed of a kind they lack or
have poorer from kin, gift partners and others in the tribe, or by marriage and
inheritance, and the inventive now and then try out a wild one.

Each year a household gives most of its land to the kind that would bring it most for its
work, on its soil and from its seed. It keeps 12 to 20% for others that do nearly as
well, up to 60% when it remembers a blight. Pulses go on its most worn fields and tubers
on the poorest ground. After 200 years a little over half of all fields are under grain.

**Blight** lives on one kind of crop. Each month that crops stand, it breaks out on a
parcel with a chance of up to 4.5%:

`4.5% × kind × share² × √closeness × wet`

where `share` is how much of what grows on and around the parcel is of that kind,
`closeness` how much of its arable ground is under it, and `wet` goes from 0.25 in a
dry year to 1 in a wet one. It spreads to the same crop on the parcels around with up to 35% a
month. It takes 35 to 95% of the crop there, less where other crops grow: a quarter of
that where there is hardly any of it. A household loses the same share of 45% of what made its
seed of that kind better than wild, unless it has other fields of it.

So one that grows a single kind loses about 40% of all it had sown when blight comes, and
it may take a generation to breed its seed back, while one with several loses about 20%, and has blight
less often. Over 20 worlds of 200 years blight leaves about 14% fewer people than without it, but
only half as many where everybody grows nothing but grain. A people that loses 40% or more has it in its chronicle. Blight has nothing
to do with human sickness, and leaves wild food alone.

`--no-crop-diversity` leaves only grain, `--no-blight` takes the blight away, and both
together make farming what it was with one crop.

### Better farming

Three techniques come after the first fields and herds (`better_farming.rs`).

**Dairying.** Without it a household has the good only of the milk it can drink fresh, and
60% of the rest, which has gone sour. So herding pays them less, and the gene for milk matters
more: someone who has it gets 2.3 times as much out of milk as someone who hasn't, and only
1.4 times once there is cheese. Those who make cheese also put 80% of what milk is above
an average month's by while the grass is green, and eat it when there is too little. It
loses 2% a month. Hungry people keep none.

**Crop rotation.** A household that knows it sets up to 30% more of its land aside for other
crops than its best, and most of that for pulses, the more the more worn its soil. A crop
of pulses then puts back a quarter of what is missing from the soil instead of taking a little out. Where
everybody changes crops blight breaks out and spreads half as often.

**Orchards** are planted by the same people, in their free time: three months of work for a plot and no
more than three plots to a household, on a parcel it has fields on. The trees bear nothing for three years
and in full after eight.

| Ground | Trees | Fruit |
| --- | --- | --- |
| hills | vines and olives | 1.3 |
| desert, by a river | date palms | 1.3 |
| plains | fruit trees | 0.9 |
| forest | fruit trees | 0.7 |
| mountains | fruit trees | 0.5 |

That is times 1.6 food from a plot each year. A dry year harms trees half as much as wild
food. The fruit comes in two months after the grain and is kept with it, dried or pressed.
A household that can brew, and whose faith allows it, makes **wine** of half: 1.3 jars from each food, until
it has four. Wine is sold, drunk and shipped as beer is (see Beer). Trees go to whoever
inherits, and are lost when nobody has lived near them for five years.

**The heavy plow** is forged by a smith, for anyone in the tribe who plows and has two head
of cattle to draw it. Crops then do 1.3 times as well in forests, 1.6 times on the steppe (see Nomads) and 1.1 times by a river (but
not in a desert), it clears one more plot a year, and plowing takes 10% less time.

In worlds of 800 years (four farming peoples) dairying comes some decades after the first herds, and
four in five households with animals make cheese from then on. Half of the worlds have crop rotation, from
year 500 to 700, and within a few decades 90% of land there is farmed by it. The heavy plow is rare: iron comes too late. Peoples that know dairying and rotation from the start are about 11%
more numerous after 200 years (12 worlds) than those that know dairying alone. In
comparison with worlds where milk keeps by itself, people are a little fewer until
they learn to make cheese.

The report has how much of each there is, the CSV `dairies` (share of households with animals
that make cheese), `rotated`, `heavy_plows` (shares of all plots) and `orchards` (plots). `--no-better-farming`
leaves all of it out, and milk keeps for everyone. It draws its own random numbers.

Irrigation and the calendar raise yields, the plow saves field labour, pottery
saves grain (see Technology). Metal tools bring in more of it, clear more ground
a year and make heavy forest soil worth sowing (see Metal tools).

**Held labour.** A household sends the bound it holds (not concubines or
children) to its fields first, and its own people do the rest. It counts their
hands and what everyone it holds eats when planning, aims at 1.5 more plots for
each worker, and can clear one more plot a year for every two of them (see
Bondage).

`--no-farming` keeps everyone foraging, for comparison.

## Herding

A household that knows **animal husbandry** can keep **goats and sheep**,
**cattle** or **horses** (see Horses and chariots). The animals belong to the household, camp where it camps, and graze
the tribe's land at and next to it. They give milk, meat, dung, and wool from
goats and sheep.

| Kind | Food in one | Milk a month, at most | Growth a month, at most | Pasture, in goats | Share of an adult's month |
| --- | --- | --- | --- | --- | --- |
| goats and sheep | 0.5 | 0.016 | 3% | 1 | 0.7% |
| cattle | 4 | 0.06 | 1.8% | 6 | 2.8% |
| horses | 3.5 | 0.03 | 1.6% | 7 | 3.2% |

**Ground**: on a terrain map the kind of ground also changes the pasture (see
Terrain, hex map and rivers).

**Pasture**: an average parcel has grass for 90 goats per person its wild food
feeds, less in a dry year and none on cleared plots. Cattle
need good soil (pasture goes by fertility); goats hardly mind (fertility^0.3). A
herd grows in proportion to the pasture left over. Short of pasture, it loses
10% a month for each herd's worth it lacks, so a drought can kill animals the
land fed the year before.

**Grass wears down** where herds stay: ground grazed to the full loses 10% of its
grass a month, and worn ground regrows 10% of what is missing. A herd that never
leaves can live on about half of what fresh ground would feed. Grass also swings
more with the **seasons** than other food: ±60% on average ground, ±30% on the
richest, which holds water, and up to ±90% on poor ground, which is lush for a
season and then dries out.

**Milk** is counted per animal in the herd, males and young included. It falls
off as pasture runs short, before the herd itself does, and most comes in the fat
season. A herd nobody has time for gives none. Everyone can
live on it alike as cheese or yoghurt, but that loses the milk's sugar, and takes knowing
how to make it (see Better farming).

**Drinking milk**: most people stop digesting fresh milk after about 5. One gene
keeps the ability for life, and a single working copy is enough. Those who can
get 40% more food out of the milk they drink. Fresh milk doesn't keep, so only
the household that owns the animals drinks it, each member in proportion to what
they need. Such a household counts on that when it weighs herding, so herding pays
it more. Founding tribes start with 0–10% working copies. The gene costs nothing
and doesn't mutate, so without herds only chance moves it. `--no-lactase` makes it
do nothing, though it is still inherited. It draws its own random numbers.

**Dung**: a household pens its animals on its fields at night, if they are within
2 steps of camp. The animals that eat 20 goats' pasture (20 goats, or 3 or 4 head
of cattle) keep one plot rich: each month dung makes up 1/12 of what its soil lacks, which
outweighs what crops take out (see Farming). A household counts
this in when it weighs what a field would bring.

**Wool**: each goat or sheep gives 0.004 garments' worth a month (20 a garment
each year); early flocks had little wool. 2% a month is lost to moths.
Anyone who knows how to weave (see Cloth), or with `--no-cloth` anyone who knows husbandry, makes clothes of it: they dress
themself, their spouses and their children in **woollens**, which cut food need
by 11% against 7% for sewn hides and cost no other materials. What is left can
be woven for someone in their network, who pays as for other commissions, with
0.2 food of it for whoever kept the sheep. Wool does not count when a household
weighs whether to herd.

**Competition**: what herds eat, wild food loses. On fully grazed land goats
hold back big game by 40%, small game by 10% and plants by 30%; cattle hold back
big game by 80% and the others by 10%. What the herds' milk and increase feed counts
towards how many people the land feeds.

**Starting**: a household checks whether a month of herding would bring 1.1
times what a month of foraging does. If so, it may tame a few wild animals (4% a
month at most, less where big game is scarce) or ask a herder of the tribe for
some, who agrees as they are generous and shows them how if need be. Small herds
are added to in the same ways. Spouses and children over 6 pick the technique up
by helping (3% a month).

**Eating**: a household wants as many animals as it can tend (at most half its
time) or as would feed it, fewer the less herding pays. It lives off the milk, eats the increase of a
herd that size, and little from a smaller one. When hungry it slaughters more,
but bears a food debt of up to a month to spare a small herd, and keeps enough to
breed from until it owes more than that. Milk and meat are shared, taxed and stored
like anything else brought home.

**Passing on**: a wife's animals join her husband's. A child coming of age gets a
quarter of a parent's herd if that is enough to start one. The dead's animals go
to whoever would take their fields, and so do those of someone carried off.
Refugees and bands that split off take theirs along.

**Moving**: a camp choosing where to go counts what its herds would bring in at
each spot, given the grass others' herds leave there, less the animals it would
lose where there is too little, over the next 6 months. That matters to it even
with plenty to eat, since animals are savings that don't spoil. Animals walk, and
carry stores: 0.1 food for each goat and 1 for each head of cattle, on average
over the herd. Camps with herds move about as often as foragers, who also have
to follow their food.

**Theft**: someone hungry may take as many animals as it takes to still their
hunger (up to 2 months of food) and slaughter them; what is left over goes into
their network's store. Someone greedy who knows how to keep animals, and wants
more than they have, may drive off half as many as start a herd to add to their
own. A thief with animals is seen 30% more often, and an owner misses them for
sure once a fifth of the herd is gone. A convict gives back animals from their
own herd, or their worth in food. An owner who gets no justice bears a grudge,
which can end in blood (see Crime).

**Raids**: animals count towards what makes a neighbour or a camp worth raiding.
Raiders drive off up to half of a camp's animals, at most 5 food in meat (10
goats) each. The leader gets a share, and so do those raiders who know how to
keep animals or have some already.

Dung ties herding to farming: over 96 runs of 300 years, paired with the same
runs without wool and dung, about twice as much land is farmed, while population
and herding stay about the same. A quarter of plots are dunged at the end, and
people wear woollens mostly where someone keeps sheep.

**Grass draws herders.** A people a fifth of whose grown-ups get a fifth of their food or more from
their animals weighs land by its grass as well as by its game and fields (`Land::appeal`): it reaches
for hills, mountain meadows, scrub and steppe that feed nobody else, when it spreads, splits or
settles. Before this nothing drew anyone to them, and with four farming peoples (seeds 1 and 2,
300 years) the mountains held 24 and 136 people; with it they held 170 and 446. One of the two
worlds had two peoples of nomads at the end (143 people), the other none. Herders' adults still
die young, most of them in raids, which come for their animals. `--no-pasture-appeal` turns it off.

**Herds go before the raiders.** Those who get most of their food from their animals see raiders
coming from far off and drive their herds out of the way: they don't stand among the defenders of their
camp, and neither they nor their animals are there to be carried off (`--no-herds-flee` keeps them).
In two worlds of four farming peoples over 300 years the death rate of herders' grown-ups hardly moved
(150 and 180 a year for every 1,000 before, 147 and 193 after): few of them died defending a camp. Most
were outcasts in the wild, living off animals they had taken, and killed when caught on others' land.

**Transhumance.** In a month when a herd's own grass runs short, it is driven a step further, onto
whatever land there is more grass on, its people's or nobody's: up to the meadows in summer and down to the
valleys in winter (`--no-transhumance` keeps herds by their camp). What they eat there is not counted
against that land's grass. With four farming peoples over 300 years, seed 1 had 4,243 goats and sheep
at year 200 against 1,553, and 988 people in the hills and 501 in the mountains at the end against 171 and
107; seed 2 had 3,010 goats and sheep and 1,020 cattle at the end against 1,358 and 469, and 182 people in
the desert against 11. Herders' grown-ups still die at 167 and 183 a year for every 1,000.

**Outcasts are counted apart.** The report's ways of life count outcasts in the wild on a row of their
own, whatever they live on. Living off a few stolen animals put many of them among the herders, so herders
seemed to die young: in two worlds of four farming peoples over 300 years herders' grown-ups died at 167 and
183 a year for every 1,000 with outcasts among them, and 88 and 84 without; outcasts die at about 450.

The pressure this is meant to create: poor land becomes worth more to those who
can graze it, at the cost of the hunters sharing it. Each household gains by
keeping animals while the loss of game falls on everyone.

`--no-husbandry` turns it off. Taming draws its own random numbers, so runs with
and without it are the same until someone invents it.

### Nomads

Some peoples live by their herds and go where the grass is (`nomads.rs`).

**The steppe.** Plains and hills away from any river or coast, where at least 40% of the
ground around is just as dry (deserts count), are steppe: about a fifth of the land. Crops yield 45% there of what they
would elsewhere, 72% under a heavy plow (see Better farming), and there is half as much
grass again (80% more for horses). Where all the land around a camp is steppe, someone
who knows how to tame animals catches them three times as soon.

**Becoming nomads.** A people that has 2.2 food in animals or more to each person, and no more than
a quarter of a plot, becomes one after some two years. It stays one while it
has at least 0.8 food in animals and no more than 0.45 plots, and gives it up a year and a half after that is no longer so.
Outcasts never are.

| | Nomads | Others |
| --- | --- | --- |
| Herds graze | their own and unclaimed land within 2 steps of camp | their own within 1 |
| A camp goes in a month | up to 5 steps | up to 3 |
| Time to break camp and walk | 40% | 100% |
| What animals carry | 1.5 times as much | |
| To take up a field, it must bring | twice as much | |
| Riders raid over land beyond the next parcel | up to 4 steps | up to 2 |
| Drive to raid | up to 3 times, the less grass there is | |

**Trade.** A nomad with more than twice as many animals as start a herd parts with half of what is over. They sell
them on the hoof, for 1.2 times the food on them and 2.5 times for a horse, to anyone who knows how to keep them and has fewer than three times what it takes to start. And
where others pay for tools, weapons and garments with grain, they pay with goats, sheep and cattle.
Animals walk, so nobody has to carry them. Robbers drive them off.

So where fields and steppe meet people trade in good years. In a dry one the
nomads' herds go hungry first, and their riders come instead.

In worlds that begin with four farming peoples, two in three have had nomads within 250 years,
mostly one or two peoples of 20 to 160 at a time. Over 700
years all of eight such worlds had some, in 15 to 295 of the years and at most 219 people at once, and in none of them were
there any left at the end: herds do well for a while on open grass, and then the fields come.
How many people live in a world is about what it was (1,140 against 1,200 a year).
`--pastoral-tribes N` makes N of the founding peoples arrive as nomads, after those that arrive as farmers: each adult
has 12 goats and sheep, 1 head of cattle and with horses on somewhat less than one of those, knows how to
keep and milk them, and they camp on their best pasture. They last some two centuries on average before they settle, are
conquered or die out.

The report counts nomads, their raids and sales, the CSV has `nomad_tribes`, `nomads` (people) and
`nomad_camps`, and the live view shows the steppe and which peoples are nomads. `--no-nomads` turns
all of it off, the steppe with it. It draws no random numbers.

### Cloth

Weaving is a craft of its own (`cloth.rs`, `Tech::Weaving`): wool without a weaver keeps nobody
warm. It is of the first farmers' age. Nomads who found a people know it already.

**Flax.** A household where someone weaves grows flax among the grain: 0.2 garments' worth
for each plot a year, at the harvest, for 0.15 of food that would have grown there. It is
kept and used like wool. 2% a month of either, and of cloth, is lost to moths.

**Weaving.** People dress their own first. Once everybody in the household has
something woven to wear, they give up to 30% of their free time to the loom and make
**bolts** to sell, about three in a month of nothing else, faster with skill and in a guild. They stop at 3 bolts.

**Dyeing** (`Tech::Dyeing`) is of the Bronze Age. A dyer turns one plain bolt a month into a dyed one, two on
a coast, where there are sea snails for purple, for 0.2 of food each. It is worth 3 of food
instead of 1.3. Nobody is any warmer for it, but the chief, nobles, priests, the highest in rank and those with 4 coins or more want up to
2 lots of **finery**, which wears out in some five years. Those who wear it earn 0.05
of prestige a month for each. Their heirs have it after them.

**Trade.** A plain bolt becomes a garment for whoever has none woven, and
a dyed one finery. Cloth takes up a quarter of the room of other goods of its worth, and merchant
houses carry it like ore and beer (see Merchant houses). Weavers count as craftsmen, and pay
their guild its dues on what they sell.

In eight worlds of 700 years with four farming peoples somebody wove within the first century or so, and from then on
a quarter to a half of all people went in cloth. Their looms made 5,000 to 18,000 bolts, more than half of
which went to other camps. Dyeing comes only to those that get as far as bronze, three of these, and there
30 to 80 people went in finery in the end. Worlds are about as populous as without (1,170 people a year against
1,140).

The report has a line `Cloth:`, `--csv` adds `in_cloth` (share of people) and `in_finery`
(people), and the live view shows both for each people. `--no-cloth` turns all of it off, and whoever
knows sheep makes woollens. Rolls are on a stream of their own (`World::cloth_rng`).

## Horses and chariots

Horses are the third kind of animal. They are no larder but a means to fight,
raid and carry. The code is in `src/herds.rs`.

**Keeping them.** Horses breed more slowly than goats or cattle and eat more (see
the table under Herding). Good ground for them is the plains (pasture x1.4) and
hills (x1.1), poor the desert and forest (x0.6) and the mountains (x0.4). They
paw the snow off the grass, so they feel only 0.4 of the seasonal swing, and one
left unwatched strays a fifth as often as other animals. A household that can
ride counts a horse as worth 2.2 times its food when weighing whether it pays,
and a noble household 3.3 times. It wants at most 6, a noble one 14.

**Getting them.** A household needs someone who knows husbandry. Those with a
rider, if horses would pay, may, each month, ask another keeper who can spare some (6%), who agrees as
they are generous, or catch wild horses (0.6% times the share of the ground
around camp that is plains or hills). Nobles try 2.5 times as eagerly. A
household gets 2. One with no rider can be given horses by someone who rides,
who shows them how, or, very rarely (a further 2% on a catch), works it out
while catching them. Spouses and children over 6 in a household with horses and a
rider learn to ride at 4% a month.

**Working it out.** Horsemanship and chariotry can also be invented, by their own
rolls on the horse stream (`World::horses_rng`), far likelier in open country.
People there also work out cordage, the spear-thrower, husbandry and the wheel
more often. Chariotry also needs advanced techniques and war preparation (neither switched
off) and horses already in the tribe, and is likelier where copper or bronze is worked.

**Chariots** are heavy war gear: 6 months of free time and 2 food, worn out at
1/120 a month. They need a horse to draw them. Where mining is on each also takes
0.6 copper and 0.04 of charcoal (see Mining, metallurgy and salt). Building one
takes chariotry; using one takes only horsemanship, so they can be bartered or
commissioned from a smith.

**Riding into a fight.** An adult who knows horsemanship rides if there is a
horse for them: their household's, their parents', their captain's, or that of
the noble they follow. Each horse carries one. A rider who owns a chariot drives
it. Each mounted fighter's combat power is multiplied by the ground:

| Ground | Rider | Chariot |
| --- | --- | --- |
| plains, desert | x1.35 | x1.65 |
| hills | x1.20 | x1.25 |
| forest, mountains | x1.00 | x0.90 |

Where the ground is unknown it counts as plains. When at least 30% of the winning
side is mounted on ground that favours them, the dead are recorded as ridden down
by horsemen, or run down by chariots.

**Raiding further.** A war party of which at least 30% rides can raid tribes
within 3 hex steps of its own land, not only neighbours (never outcasts). Those
further tribes can only be raided, not fought over land or conquered. Captains
reckon their strength up to 30% higher for their riders. Loot grows with the
share riding: up to 65% of stores instead of 50% and 4.5 food per raider instead
of 3, and a party at least 30% mounted and 4 strong may take one captive more.

**Pack horses.** A camp with a horse carries 1.35 times as much to market, on top
of the wheel, and can go 2 steps further over land (see Trade, roads and
markets). Horses also carry 2.5 food each when a camp moves.

`--no-horses` turns all of this off, and `--no-husbandry` does too.

## What food is made of

Food differs in how much **protein and fat** it holds, next to meat: game, fish,
milk and meat from herds 1, wild plants 0.35, wild grain and crops 0.15. People
who share food eat alike: first what came in this month, then what is in store.
A store remembers how rich its food is, except that food that is stolen, given
away or paid as tribute counts as what the taker already had.

**The body** follows the diet of the last 2 years or so. A diet of 0.5 or more
wants for nothing; more does no further good. Below that, in proportion to what
is missing (all of it at 0):

- up to twice the risk of dying of old age and in childbirth;
- up to 30% less food debt survived in a famine;
- up to 1% a month of children under 5 die;
- children grow up smaller: up to 30% weaker in a fight, for good, though they
  also need up to 15% less food.

**The choice** is a custom, the **taste for rich food** (0 to 1), learned,
argued over and passed on like the others. A household goes half by its own view
and half by its tribe's custom. Nobody craves a wild food their own faith forbids
(see Belief). At 0 all food is worth the same. At 1 meat and
milk count for 1.6 times their amount, plants 0.82 and grain 0.58. That sways
how people split their time between hunting and gathering, whether fields pay,
and whether a herd does. Hunger dulls it: someone a month in debt takes whatever
fills them. People who eat poorly want the custom to value good food more.

The report compares **ways of life**: farmers and herders get a third of their
household's food or more from fields or herds, hunters more from game than from
plants, and gatherers the rest. In 48 runs of 300 years, foragers had about 2
months of food in store per person, farmers about 7 and 3 more of grain, and
herders about 8 and 11 more on the hoof.

Poor food also makes sickness deadlier (see Sickness). Left out: vitamins, and
hard-won tastes, as when people copy a tribe that looks healthier. `--no-nutrition` turns
it all off.

### What guts are made for

Milk has a gene of its own (see Herding). Two more decide what people get out of the
rest (`digestion.rs`). Founders of a people are much alike in both, and get little
out of either: a people averages 15 to 45 of 100 for `starch` and 10 to 50 for
`tolerance`, and its founders lie within 25 of that.

**Starch.** What someone gets out of it is `s × (2 − s)` for `s` from 0 to 1, so each
bit more brings less, and it is all measured against 0.3, which eats and thrives as
people did without this. It counts for the share of someone's food, over about a
year, that is grain, and a fifth of what they gather. On nothing but grain, those who
get most out of it eat 12% less than those who get least, and it is richer to them by
0.45 (it is 0.15 to everybody, and 0.5 is enough). Small children who get little out
of what they are fed are up to 1.8 times as likely to die of it, and those who get
most down to a quarter as likely. Being made for starch costs up to 4% more food
whatever people eat, which is wasted on hunters and herders.

In twenty worlds of 200 years `starch` went from 30 to 39 on average, up in 18 of them. Among
farmers those who grow up are made for it more than those who were born, and among
foragers they aren't.

**Beer.** An evening in a tavern feeds those who take it best 1.6 times as much as
others and those who take it worst 0.4 times. But it becomes a habit twice as fast for
the first. The others may be ill after it: up to 6% of the time, and 5 times that for
those who can't stay away, and with sickness on now and then one dies.

The CSV has `starch` (and `starch_farmers`, among those who live by farming) and
`tolerance`, averaged over the living. `--no-dietary-genes` turns both off, and so does
`--no-nutrition`.

## Sickness

**Everyday sickness** comes of living in one's own dirt. A camp is tied to its
spot as far as its people farm, or its stores go beyond what it can carry (fully
at twice as much). Others shift their huts within the parcel and leave the mess
behind. Each person tied down adds a month's waste to the parcel, and a tenth of
what is there goes away each month. Everyone has a 1% chance of falling ill each
month, plus up to 6% for the filth (half of that at 150 person-months). It
kills 1% of middling adults who catch it.

**Epidemics** jump from animals: a chance of 8 in a million a month for each month
of meat on the hoof someone keeps, and 3 in a million for people who live off
game. Half are sicknesses people have met before. Each new one kills 2% to 20%
of middling adults, and someone ill passes it to each person in their camp with
a chance of 5% to 40%, for a month. People in other camps of the tribe catch it
a tenth as easily, gift partners abroad a fifth, and someone from each neighbouring
tribe not on bad terms a fiftieth. Captives and refugees carry it with them.
Survivors never catch the same one again. So it burns through crowded camps and
soon runs out of people.

With trade, whoever carries something abroad or to another camp also carries
sickness. Carriers **meet** people at the other end (see Trade, roads and
markets), and if one of the pair is ill the other catches it with half the
strain's usual chance (both ways). `--no-trade` leaves this out.

**Who dies**: the danger is 3 times as great under 5, 0.7 times from 5 to 15 and
twice from 40. A strong constitution halves it and a weak one adds half; a diet
with nothing good in it multiplies it by 2.5, a month of food debt by 2, and a
healer near by 0.75. Whoever falls ill does half their work the next month and
stays out of fights. A healer who knows physic does better than 0.75 (see
Technology), and a household whose own healer doesn't may still send for one
who does, for the usual fee.

In 48 runs of 300 years, 2.7 epidemics a century reached 10 people or more,
killing about 40 each. Farmers fell ill most (550 times a year per 1,000,
against 340 for hunters), and farmers and herders died of sickness about twice
as often as foragers. The population was no smaller for it: with fewer
mouths to feed, fewer children starved.

Villages and towns pile up waste faster, are made sicker by it, spread epidemics
more easily and can dig drains against it (see Settlements).

Left out: climate, a gene for resistance of its own, and dirt from neighbours'
camps. Without camps nobody piles up waste. `--no-disease` turns it off.

### How full the land gets

Worlds used to hold 0.10 people per km² in the Neolithic, 0.18 in the Copper Age, 0.29 in the Bronze Age and 0.4 to 0.7 in the Iron Age, a fifth to a tenth of what is thought to have lived in Europe. They weren't short of land. The more people there were, the more often a sickness jumped from
a herd, half of them new to everyone, so epidemics alone held them down: even when each killed 0.4 times as many, as many died of them, for there were more. `density.rs` changes that:

- The next sickness is one people have met before with a chance of n in n + 4, where n is how many they have met, instead of half the time. Each time one is back it is 0.7 times as deadly, down to 0.4%. They jump from herds 0.3 times as often.
- What starts somewhere goes round the whole map, so on a map twice as wide four times as many sicknesses would reach
  everyone. How often they jump from herds goes by how thick the herds stand: past 700 km² of land, as much less often as there is more of it.
- Everyday sickness kills 0.5 times as many, and a poor diet 0.4 times as many small children.
- Mothers who live off fields alone wait 1.4 times as long for the next child, custom aside, and the rest as far as they do.
- The wild has 1.6 times as much to offer on maps with terrain, where foragers were too few as well.
- A plot takes the place of 0.3 times as much wild food, so more of them fit into a hex, and brings in 1.5 times as much.

The rest comes from what people know: herds and the plow, water, dung and iron. People per km² of land, over the years that most people lived in an age:

| Age | Before | Now, small world | Now, full size | In history |
|---|---|---|---|---|
| Foragers | | | 0.12 | 0.12 |
| Neolithic | 0.10 | 0.84 to 0.90 | 0.20 | 0.4 to 1.9 |
| Copper | 0.18 | 1.5 to 1.6 | 0.76 | 1.2 to 2 |
| Bronze | 0.29 | 2.4 to 3.1 | 1.76 | 2 to 3 |
| Iron | 0.4 to 0.7 | not reached | 3.0, later 4.65 | 3.6 and more |

The small worlds have 6 parcels to a side and began with two farming peoples: eight of 500 years, and four of 800. The full-size ones began
with four and ran 700 years, two of them; there the first ages are over while the land is still filling up, which takes some 400 years.
Foragers and the later Iron Age are from four worlds of 3,000 years with 12 parcels to a side and 64 km across, which began with three peoples of foragers.

The figures for history are those of Müller and Diachenko (2019) for central Europe and southern Scandinavia, of Zimmermann and others (2009) for the first farmers and the Romans, and the median of 312 foraging peoples in Marlowe (2005). River valleys in the Near East were ten times as full.
`--no-density` turns it off. `--across` sets how wide the map is: `--grid 6 --across 32 --capacity 75 --tribes 2` makes a small world with parcels of the usual size, for a quick look.

## Ancestors

The dead are buried where their camp stands, and the ground they lie in comes to
hold the living. Each burial (a child counts 0.3) gives the tribe **roots** in
that parcel. They fade by 0.1% a month, so two thirds are forgotten in about 80
years. Roots of 20 burials hold a tribe half as much as any could:
`depth = burials / (burials + 20)`.

How much that matters is the **ancestors** custom, 0 to 1. It is inherited,
passed on by patrons and fought over like the rest (see Customs). The **hold** of a parcel
is the custom times the depth of the roots there:

- **Defence**: up to 50% more people turn out to defend ground that holds them.
  Attackers know this and weigh their odds by it.
- **Staying**: a camp forgoes up to 2 months of food rather than leave its dead,
  less if they also lie where it would go. A band that shifts its range counts
  land that holds it as worth up to twice as much.
- **Lost ground**: a tribe has a **claim** to a parcel others hold as far as its
  roots there go deeper than theirs. Taking such ground costs up to 0.5 of the
  relation at once and up to 0.01 a month after, and the losers count it as
  worth up to twice as much when they choose which parcel to fight for. A
  claim fades as the losers forget and the new holders bury their own.
- **Cost**: up to 5% of everyone's working time goes to rites (up to half of that is
  spared where they join the rites of a faith, though never more than those take, see
  Belief), and up to 30% of
  a dead adult's food into the grave instead of to the heirs. People with no
  roots pay that for nothing.

A band that splits off shares its parent's dead, so neither has a claim on the
other's land at first. It does have one on whoever conquers the parent.

The old want the dead honoured up to 40% more than their own view, people with fields 20%
more, and the starving up to 50% less.

This is not restraint, which is about how much spare land a tribe wants. It is
about which land, and what people will bear to keep it.

In 24 pairs of 1,000-year runs with and without it, population (+27 ± 54) and
the farmed share (-4 ± 5 points) ended the same within chance. The founding
tribes' custom had no clear link to whose line lasted, in those or in 96 runs of 200
years. From world to world the custom went from 0.58 down to 0.28, or from 0.51
up to 0.87. Farming camps have only slightly deeper roots (about 50 of 100 against 43): they
move seldom, but do move once their soil is worn out. About one parcel is won
back for every nine lost.

`--no-ancestors` turns it off. It needs camps, so `--no-camps` does too.

## Belief

Everyone holds a **faith**, and may worship other gods beside it, each with a share of
their devotion (see Many gods). What follows is how it goes for those with one god, who are
everybody with `--no-many-gods`; where people have several, what depends on their faith
depends on shares. Each founding tribe starts with a faith of its own, and
children take their parents'. If the parents differ, the more devout and higher
in rank is the likelier to win. How devout people are, and how strictly they keep
what is forbidden, are two more customs, **faith** and **taboo**, each 0 to 1,
inherited and fought over like the rest (see Customs). A tribe goes by the faith
most of its adults hold, and changes only when another has over 1.25 times as
many, so that a tribe split down the middle does not change its mind every month.
Its rites are held in its chief's faith, or without a chief in the tribe's.

**Coming round**: each month an adult may take up the faith of their patron, of
whoever rules, or of a priest in the tribe who serves another. At most this is
0.4% a month for a patron or ruler, and 3 times the ruler's while a rite is fresh
in mind, or 8 times with a priest too. People who hold with tradition and are
devout already change less readily, and those whose patron or spouse shares their
faith listen to a ruler or a preacher only 0.3 times as readily. A slave comes round to
a devout holder (0.5 or more) 1.5 times as fast. Chiefs and priests never change.
Those who do not share the ruling faith resent it, by 0.03 times their devotion a
month, or 4 times that if they have followers of their own faith: a head with a
congregation would sooner live apart, and often leaves with it (see Leadership).
Faiths also cross borders with marriages and captives, and by preaching: a tribe
with a priest, or with devotion of at least 0.3, now and then wins over someone in
a neighbouring tribe that is not hostile (relation -0.1 or better), three times as
often with a priest and more readily the better they get on. Neighbours who share
a faith grow a little closer each month.

**Schisms**: a band that splits off may break with the old faith and found its
own: half the time if it differs by 0.3 or more from those it leaves on faith or
taboo, 35% of the time if its **dissent** from what the old faith teaches is 0.25
or more, and otherwise rarely, at most 5% of the time and more the more devout it
is. Such a faith forbids something else than the one it left, and both founding
and breakaway faiths pick among the taboos fewest faiths have.

Dissent is how far someone's wanted customs are from their faith's tenets, 0 to 1,
weighted by how much each custom matters in politics and by the gap itself:
`sum(w × gap²) / sum(w × gap)`. A quarrel over one teaching counts, however much
they agree on the rest.

**Reform**: a faith can also break up from within a tribe that holds land. A priest,
or someone with two or more free adult followers, who holds the tribe's faith may
preach a new one if they are devout (0.55 or more), at odds with its tenets (dissent
of 0.25 or more), and either aggrieved (0.4 or more) or in a tribe with cohesion below
0.6. The monthly chance is `0.07 × devotion × dissent`. Few ever qualify, because the
devout are the first to see things their faith's way. Nobody breaks with
a breakaway faith in its first 25 years. The new faith keeps the taboo half the time,
takes the prophet's side on every tenet they are 0.25 or more apart on, and adds what
their network holds to most that the old one was silent on. Their followers and
close kin take it up at once with a chance of 40%, plus half their loyalty or kin
preference, scaled by how far they agree with it. The chief and priests don't. A
prophet leaves a patron who keeps to the old faith.

**The freed and the outcast**: when rebels who were held found a tribe (see Bondage),
half the time they found a faith too, and outcasts who win land do so 20% of the time.
It teaches the customs most extreme about the new tribe, and that of the freed always
teaches **free-born children** (hereditary bondage 0.05). The whole tribe takes it up.

**Marrying within the faith**: two people of different faiths pass each other over
with a chance of 0.55 times their mean devotion, at home and across borders.

**Persecution**: a chief with devotion of 0.55 or more, where harshness is at least
0.5, leans on people of another faith: each month, with a chance of `0.08 × devotion ×
harshness`, on one free adult who is not their spouse. They give in with a chance of
`(1 - devotion) × (1 - tradition / 200)`, but priests never do. Otherwise they gain
0.35 grievance and lose a quarter of their food to the chief, or are beaten if they
have less than 2 months of food. Where harshness is 0.75 or more, half of those who
hold out are driven out instead, like any exile.

**Tenets**: each faith also teaches how to live. It takes a stance on at least
three customs and is silent on the rest. It can teach anything people hold but
how devout to be, and that includes equal standing or the honour of noble blood
(see Hierarchy, nobility and egalitarianism). A founding faith takes the three customs on which its tribe is
most extreme, and each other with a chance of 1 in 4. A breakaway faith keeps the
old teachings, but settles on its own side the one custom it quarrelled over most
(half the time two), and one time in four takes a stance on something more or
drops one, never going below three. Each month an adult's own views move towards
their faith's stances by 1% times their devotion, half as much again where the
tribe has a priest or a finished monument of that faith. That is a weak pull:
interests, patrons and politics go on moving views the other way. People also
change faith up to 1.5 times as readily if they already agree with what it
teaches, and only half as readily if they disagree with all of it.

**Taboos**: every faith forbids one thing: **big game**, **small game**, **wild
plants**, touching a **sacred grove**, or, once there is any, **beer** (see Beer, taverns
and credit). A food taboo takes up to 70% of the
time a tribe would give that source (0.7 times the taboo custom). Only half of it
goes to the other sources and the rest is lost, so the people bring home less and
the forbidden stock is left standing. A tribe with a taboo custom of at least 0.3
and four parcels or more, whose faith wants a grove, sets aside its lushest wild
parcel that nobody camps on. Nobody there forages, burns, ploughs, grazes or
camps, and the tribe never gives it up when it shifts its range. Its stocks grow
back and wander next door like any others (see Wild food that runs out), so it
feeds the land around it. A tribe keeps off at most a quarter of its parcels, or
one of two or three. Neighbours of the same faith that keep their taboos keep off
it too. A grove is forgotten when its land passes to another faith or is
ploughed. People fleeing a feud stay out of one too. A band that splits off
leaves the parent's groves and monuments behind, unless the parent has no other
parcel left to give it.

This is not restraint (see Enough), which is about how much spare land a tribe
wants and how far apart births are spaced. A taboo is about what may be taken at
all, hungry or not, although the starving keep it less strictly.

**Rites**: every three months a tribe with devotion of at least 0.25 holds one,
led by its priest, or failing that by its most devout; with nobody to lead it
there is none. A rite binds only the faith it was held in. Heads of networks who
share the faith give up to 3% of their store (times devotion, and 0.7 times that
without a priest), never touching a month's food for their own people or their
specialists' pay. Half is sacrificed and half eaten together, by the hungry first.
Givers and the leader gain prestige, and the faithful let go of 5% of their
grievance. In a tribe that holds rites they also take up to 3% of everyone's
time, half that with a priest; a tribe that holds none pays nothing.

**Monuments**: a tribe with devotion of at least 0.35 begins one where its leader
lives, if the leader is a priest (or anyone devout where there are no
specialists), and goes on with or mends one from 0.25. It takes 36 months of
work, or 24 with a priest directing. Adults of the faith who live nearby give up
to 40% of their free time, which costs food like training does, and a priest 75%.
A tribe wants one, and another for every 60 adults. The monument stays with the
land. It crumbles by 0.2% a month unless a tribe of its faith holds it and keeps
it up, with a priest or with devout people close by, and three times as fast
under another faith.

What it all buys is size. A finished monument lets more people live as one: the
60 adults anyone can know (see Leadership) become up to 120 with one finished
monument, 135 with two, and at most 150 with more. Fresh rites, a priest and a
monument also add up to 0.1 to cohesion for the most devout, as far as the tribe
shares one faith. A camp forgoes up to a month's food rather than move away from
a monument, and a tribe never drops the parcel when it shifts its range.

**Conquest**: whoever shares the faith takes a tribe's monuments and groves over
as their own. Others clear its groves and let its monuments fall, unless they
rebuild one as theirs, which keeps half the work. Taking holy ground from the
faith it belongs to costs up to 0.3 of the relation for a monument and as much
again for a grove. The faith it belongs to remembers it against that tribe for 10
years.

**War and peace**: a tribe attacks another of its own faith less readily, by up to
35% at the mean devotion of the two. A tribe with devotion of at least 0.45 makes
**holy war** on people of another faith who defiled what its own holds sacred, or
with whom relations are -0.4 or worse: it attacks 1.35 times as readily and fights
as if 10% stronger, whether it attacks or defends. Where two peoples of one faith
are at odds (relation below -0.1), the most devout of their priests may make peace:
a chance of up to 4% a month to warm them by 0.15.

**Bondage**: a captor with devotion of 0.4 or more lets half of those of their own
faith go instead of enslaving them, and a devout holder frees them sooner (see
Bondage).

**Who leads**: priests of the tribe's faith have a say in who follows a dead chief,
and heads mind what a claimant believes (see Leadership).

A shared faith also brings people to take up their tribe's tongue sooner and
softens foreign rule, and a different one does the opposite (see Tongues).

Everything here draws from its own random stream (`World::belief_rng`).
`--no-belief` turns all of this off, and Many gods with it.

## Many gods

`Sim::faith` is the god someone holds first. Beside it they may have up to three `others`,
each with a share of their devotion. The first has what is left, so shares always come to
one. The code is in `src/pantheon.rs`. Two questions carry it all: the **share** someone
has in a god, and how far the gods of two people or two peoples **overlap**, the sum of the
smaller shares. A people's gods are the mean shares of its grown-ups, and one with 0.15 or
more is *theirs*.

**Taking up a god.** Whoever comes round to one by any of the ways under Belief (a patron, a
ruler, a priest, a neighbour, force) no longer gives up their own for it. They give it a share of 0.2,
and a further 0.2 of the rest each time. So do those who are married to someone who holds it (at a base rate of
0.6% a month, up to about 1.35% for those most open to it), who trade with one (2% a deal, up to about 4.5%), or who went to see its temple; now and then
someone goes along with pilgrims to a god they never worshipped. All are likelier for people who
care little for tradition, among peoples who care for gods, and if the god teaches
what they think already. A god under a share of 0.06 is dropped, as is the least of more than
four, and one with 1.1 times the share of the first becomes the first. A priest keeps
0.6 for the god they serve. A child gets the gods of both parents, by the say each has, and keeps those
of a parent who dies.

**Prayer.** In a drought, in sickness, in the last three months before a birth, and before a
battle people ask a god for help, the devout oftenest, and offer up to a month's food, half of it to a priest of
that god who lives among them. They ask one of their own, or one they have heard of
from their people or whoever they are married to. When the trouble is over
they thank whoever they asked last, whether or not it did anything: it gains 0.2 for rain, 0.1 for a
birth and 0.12 for the rest. If a drought goes on for a year, or a birth or battle ends badly, that god loses 0.4
of its share and in a drought they ask another, those of friendly neighbours too. Nothing says that a god helps:
the sick mostly get well and droughts end.

A god is asked up to nine times as often for what it is **known for**. Each starts out known for one of
the four (Baal and Teshub for rain, Reshef for sickness, Hathor for births, Santa for war; others by chance), and
the thanks it gets, a twentieth forgotten each year, may make it known for something else.

**Care.** Each month a god's share comes 0.6% nearer to its part in all that keeps someone at
worship: habit, whoever they are married to, fresh rites, a priest, and a temple or monument where
they live. More of it counts for less (to the power of 0.75). So the god with the priest leads, a small
one lives on in houses that keep to it, and one whom nobody serves fades. That power is an assumption about how one person
feels, that care for a god sates, and not something measured: without it whoever has the priest and the temple crowds out all others. Every god with 0.05 of a people has
its feasts: which one a rite is for goes by the root of its share, 1.5 times that for the ruler's.

**What goes by share**: gifts at rites, tithes to a temple, work on a monument, gifts of
patrons (to each god in turn), pilgrimage, the pull of what a god teaches, and relief from grievance. A taboo is not kept
at all under a share of 0.3 and fully from 0.7. Monuments, groves and priests of
any god that is theirs are looked after and heard.

**What goes by overlap**: resentment of a ruler's god, whom people marry, mercy to captives, peace
between peoples, the warmth between neighbours, taking up a tongue and rising against a foreign
chief. A holy war needs an overlap below a half. A ruler
minds people who share less than half with them, but one with many gods only a fifth as often as
one of a jealous faith.

**One god under two names.** Once a year the world looks at each two gods whom the same people worship: at least 6 of
them, and 15% of the smaller cult. They come nearer to being one by up to 0.08 a year, times the
part of the smaller cult that holds both, how alike their teachings are (nothing from a mean gap of 0.45), how far they are asked for the same things, and how well
their peoples get on. Two faiths of a god of one name go twice as fast, whatever they are asked for. They drift apart by 0.01 a year, and faster between enemies; and by
up to 0.03 more as far as both are worshipped where they have a priest, a monument or a temple of their own, whose people live by the difference.
In the worlds measured below a pair came nearer 2,149 times in a year and drifted apart 1,603 times. At 1
they are one. The more worshipped keeps its number and everything of the other's passes to it:
followers, priests, temples, monuments, groves, scripture and wrongs remembered. Teachings blend by devotion, the taboo is the one more
widely kept (devotion times how strict people are), and the peoples warm by 0.2. A faith that broke with another doesn't come nearer to it, or to what that has become
part of, while anyone lives who went along with the break. The dead and
the chronicle keep the old number, which leads to the new one (`pantheon::now`), and so do books and exiles over the sea. Those who leave the island take all the gods they have between them along, and their
children's children come back with them.
The report calls it by both: "the cult of Reshef, whom the Sakiti call the Ingot God".

**Jealous faiths** allow no other god. A new faith is jealous with a chance of 2% for a founding people, 5% for a band that left, 12% for a prophet, 25%
for the freed and 10% for outcasts, 25 points more where people were leaned on for their faith in the
last 20 years, and at least half the time if the one it broke with was. Whoever takes one up gives up all others, which people do a quarter as readily as taking up one
beside theirs, and leave it as seldom. But they keep an eye on each other: whoever has a patron or spouse of the same jealous faith listens
only 0.3 times as readily to anyone else, be it a patron, a ruler, a priest, a trader or whoever they are married to. And they help
each other: a patron or a neighbour with seed who is asked for help says no `1 - devotion` times as often to one of their own faith. Its people resent and are resented
twice as much, marry out 1.5 times as unwillingly, and their gods never merge.

**Joining a prophet.** Someone about to preach against the old faith (see Reform) first looks at those among their people who broke with it before.
They go over to one of them with a chance of its `resonance × (1 - dissent from it / dissent from the old faith)`, and those who answer to them may come along as they would to
a faith of their own. If it doesn't speak for them they found another.

**Measured** on four small worlds (seeds 1 to 4, `--grid 6 --across 32 --capacity 75 --tribes 3 --farming-tribes 2 --years 400 --tech-pace 2`),
means over the years or counts for each world, with the range:

| | many gods | `--no-many-gods` |
| --- | --- | --- |
| gods each | 2.1 (2.0-2.2) | 1 |
| grown-ups with several | 85% (76-92%) | 0 |
| overlap within a people | 0.83 | 0.96 |
| overlap between peoples | 0.69 (0.57-0.79) | 0.73 (0.58-0.83) |
| faiths someone holds first | 3.1 (2.6-4.1) | 2.1 (1.5-2.5) |
| mergers | 4 (1-7) | |
| jealous faiths that arose | 2.3 (0-5) | |
| most of the grown-ups in jealous faiths at any time | 21% (0-44%) | |
| married at home to someone of another first god | 9.2% | 2.0% |
| marriages between peoples | 764 | 1,033 |
| leaned on for their faith | 45 (2-124) | 34 (5-65) |
| faiths of prophets | 8 (1-16) | 23 (2-46) |
| would-be prophets who joined others | 13 (0-39) | |
| faiths of bands that left | 5.8 (0-10) | 2.8 (0-5) |
| fights that were holy wars | 12 (1-24) | 19 (7-26) |
| people | 774 (391-1,182) | 972 (857-1,057) |

Several gods each and mixed marriages stand out from the noise, and fewer prophets nearly so. The rest doesn't, population included: over 8 more seeds of 250 years a mean year had 502 people with many
gods and 576 without, and the last year 1,182 and 952. All twelve worlds ended with at least two gods, in different proportions among their peoples.
Together with free prices, ten seeds of 300 years had 753 people with and 877 without, and 721 and 728 in the middle one of the ten.

On an island of the usual size (`--farming-tribes 4 --years 400`, seed 5) nearly all of 26 peoples worshipped the same two gods in the end, each about half. With one god each they all had the same one. Of the 24 mergers there 21 were of a
breakaway with the god it had left. Few new gods come up once the first ones are shared by all.

A jealous faith held 44% of a world once, 14% to 25% in three more and 4% or less in the other eight, and most were gone by the end. None of the twelve was taken over. It can happen: with 0.02 instead of 0.03 a year
for what priests and temples do against mergers, one of the first four ended with 80% in jealous faiths. Nothing holds it back, or helps it, but what is told above.

The report has a line `Gods:` and names what a people worships beside its faith. `--csv` adds
`several_gods`, `gods_each`, `gods_within`, `gods_between`, `gods_taken_up`, `gods_dropped`, `cults_merged`,
`jealous_faiths`, `jealous_people`, `leaned_on_by_jealous`, `leaned_on_for_jealous` and `leaned_on_by_others`. The live view is given
`faiths` and each people's `gods` (see The map). It draws from `World::pantheon_rng`.
`--no-many-gods` turns it off, and worlds are the same as before to the last bit.
Whoever brings a god from elsewhere, a missionary or a priest from over the sea, comes in by `pantheon::turn`, and a new faith by `pantheon::begins`.

## Pantheons

Each god is for something, and each people knows several (`src/roles.rs`, `Config::pantheons`). It needs belief and many gods.

**Roles.** There are ten: storm and rain, sun and justice, grain and herds, love and birth, war, sickness and healing, crafts and metal, the sea, the hunt and the wild, and the dead.
A god has one, and maybe a lesser one that counts half. The old cults have those they are known or thought to have had, and each tongue has one to three more gods than without pantheons
(`levant::CULTS` and `levant::MORE`): with the Luwians Tarhunt is for storms and war, Kamrusepa for healing, Santa for war, Tiwat for the sun and Runtiya for the wild. With `--no-levant` roles are
drawn. A god thanked for something else long enough is asked for that too, and loses it again by 5% a year.

**What a people knows of its gods** is kept apart from the few each person is given to (`Tribe::pantheon`). With pantheons each person has room for six gods beside the first (`pantheon::MOST`, vs `FEW = 3` without pantheons), so thanking specialist gods and attending feasts no longer crowds them out straight away. Founders know each god of their tongue with a chance of 85%, hold one of them first
in different proportions, and share themselves out among three. A new god is known to all once it has 3% of a people's devotion, or 1% if they had none for that. A god nobody is given to still has
a feast now and then, and is forgotten when for 60 years nobody has held it or turned to it, and it has had no feast, raised monument or living priest among them. The god at the head stays there until more than half hold another one first, or until fewer than 5% still put it first and another has more than twice as many.

**Whom they turn to.** For rain, in sickness (including everyday illness of oneself or a small child), before a birth or a battle, after a wrong somebody did (`grudges`, not general hardship), at harvest, back from sea or from big game, at the forge and in mourning, people turn to a god for that: one
of their own, else one of their people's (a tiny learnt fit under 0.05 does not block asking elsewhere), else one that neighbours or a guest from elsewhere have, else the one they know best. They thank the one they asked; one who has just failed them is
asked a fifth as readily only for the same kind of trouble, and a pending petition over a wrong gives way to a drought, a plague or a birth. Nothing makes up for it if a god is seldom needed.

**Yearly feasts** (`src/calendar.rs`). A polytheist people with rites keeps one feast for each month of its local year that fits how it lives: weddings, sun, dead and the head god's great day for everybody; sowing and harvest for farmers; lambing for herders; the hunt for foragers; the sea for coastal folk with boats or sailing; war for fighters; the forge for smiths; driving out sickness for the ill. Each feast goes to the god whose business it is, else the nearest stand-in (or a neighbour's god asked in), and stays there until a specialist arrives later or brings a priest (or at once, where the holder has next to nothing to do with it: less than a lesser role's fit), or a priested head god with more devotion, known for the same thing, takes over a shared feast. The food of four rites a year is shared among all feasts, more for weightier ones and priested gods; friends from next door send a guest to weighty feasts. A plague or a siege breaks a feast up, and missing one for want of food leaves the devout sore. Where a feast is kept for harvest or crafts, people don't also thank that god at home. A tribe can keep priests for more than one feasted god as it grows, and lets go of a priest whose god has neither a feast nor 15% devotion. Jealous faiths keep the old rites instead.

**One god under two names** now takes the same first role. Two storm gods come to be seen as one by those who worship both, and by peoples who keep their feasts and have dear friends among each other,
the faster the more alike their teachings are. Each people goes on calling the god what it did. A breakaway may go back to the god it left as soon as nobody who went along with the break is
alive. Gods of different roles never merge. People who worship both tell of them as husband and wife, parent and child, brother and sister, or enemies; for the best known ones
as it was told at the time (`levant::TALES`). A god counts a quarter with people who only know its kin, which makes neighbours a little warmer.

**Whose gods are strange.** Nobody minds a god their people knows, whoever holds it first. The overlap that marriage, mercy, peace and resentment go by is the part of someone's devotion that goes to
gods the other side knows. So hatred makes a fight a holy war only if a jealous faith heads one of the two peoples; desecration still does in any case. Jealous faiths have no part in any of this:
they know one god, merge with none, fall back to direct devotion overlap in `pantheon::between` (and get no kin warmth), and whoever joins gives up all the others, the less readily the more there are.

A priest serves one god. Any god their people knows may have priests, temples and monuments, which are built for the god at the head and for others who have a priest. All keep the taboo of the head god, and each what the
god they hold first forbids. Would-be prophets first put another god of their people first if one speaks for them, and otherwise preach a reformed cult of the old one. Priests from over the sea are heard more readily where
their god is for something people there have none for, and less by those whose own god does the same.

**Measured** earlier (before yearly feasts, commit `adc602c`) on four small worlds (seeds 1 to 4, `--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2 --tech-pace 2 --years 250`), means over the years with the range:

| | pantheons (`adc602c`) | `--no-pantheons` |
| --- | --- | --- |
| gods each | 3.5 (3.3-3.8) | 1.7 (1.4-2.1) |
| overlap within a people | 0.80 (0.76-0.81) | 0.89 (0.86-0.92) |
| overlap between peoples | 0.68 (0.64-0.71) | 0.71 (0.64-0.79) |
| gods that are known, in the end | 16 (13-20) | |
| of them to each people, and from others | 9.1 and 4.6 | |
| pairs of peoples with different gods at the head | 55% (30-68%), in the end 15% (0-44%) | |
| the greatest god's part of all devotion | 41% (38-47%), in the end 50% (41-58%) | |
| mergers | 3.8 (0-6), none across roles | 1.5 (1-3) |
| people | 563 (169-885) | 583 (448-706) |

With yearly feasts and the reviewer fixes on the same four small worlds at 300 years (comparing year 250 CSV snapshots against `adc602c` at year 250):

| | feasts + fixes (y300 end) | feasts + fixes (y250) | `adc602c` (y250) |
| --- | --- | --- | --- |
| 1st / 2nd / 3rd god share | 57% / 15% / 11% | | |
| gods with ≥ 5% devotion | 4.2 (4.0-4.3) | | |
| gods each | 4.3 (4.0-4.5) | 3.8 | 3.1 |
| overlap within / between | 83% / 85% | 81% / 84% | 82% / 78% |
| heads apart | 3% (0-12%) | 10% | 15% |
| gods apart | 13% (7-22%) | 12% | 15% |
| greatest god | 56% (49-63%) | 58% | 50% |
| gods living / known / borrowed | 13.5 / 9.0 / 4.9 | 13.5 / 9.2 / 4.7 | 15.5 / 9.1 / 4.6 |
| priests (head / others) | 12.5 / 0.8 | | |
| feasts kept / year (food total) | 10.9 (89,664) | | |
| people | 2,048 (967-3,220) | 1,492 | 1,503 |

On the four small worlds 46,500 feasts were kept across all twelve kinds (from 2,443 for the hunt and 3,133 for the sea to 4,382 for weddings and 4,369 for driving out sickness), 9,223 missed, 126 broken up, 76,081 neighbour guests and 77 taken over by the head god. Wall-clock speed was 0.086 ms per person-year (0.113 on `adc602c` with probe logging).

On an island of the usual size (`--farming-tribes 4 --years 400 --seed 5 --tech-pace 2`, 73s): 18 peoples knew 30 gods in the end, 16.3 each and 12.7 of them from others (only 1 forgotten, down from 84 before). People had 5.6 gods each (up from 3.6 on `adc602c` and 2.4 without pantheons). A people's first god had 33% of its devotion, the second 23% and the third 15%, with 5.1 gods at 5% or more; the greatest god held 30%. 39% of pairs of peoples had different gods at the head (up from 25%). Of 33 mergers, 18 went back to a god they had left and 15 joined two of one role (0 across roles); 28 gods were told of as kin. 65,281 feasts were kept (11.3 a year, 198,109 food, 16,561 missed, 71 broken up, 111,635 neighbour guests, 91 taken over). 14 priests served their people's head god and 10 served others. There were 2,086 people (against 3,263 on `adc602c`).

It spreads better on the full island than before, yet still narrows around healing and love — and on small worlds narrows further than `adc602c`. Everyday sickness (`Trouble::Ill(_)`) drives about 70% of all prayers (194,618 of 280,741 on seeds 1-4, and 187,487 of 268,205 on seed 5), and almost all are answered (277,242 vs 9,923; 269,082 vs 9,574), while feasts replace most grain and craft prayers. On small worlds the founding head god often stands in for 5-7 feasts early on (including sickness, weddings and the dead); once it picks up even a trace of thanks for a role, a specialist borrowed beforehand without a priest cannot easily take the feast back, leaving it both the feasts and the everyday-sickness prayers.

What the gods' modules took before yearly feasts went from 0.0051 to 0.0071 ms for each person and year (sampled in one world of 200 years), 2% of the whole. The report has lines `Pantheons:` and `Feasts:` and names each people's gods with their roles, feasts and where they
are from. `--csv` adds `gods_living`, `gods_known`, `gods_borrowed`, `heads_apart`, `gods_apart`, `greatest_god`, `cults_returned`, `cults_same_role`, `gods_kin`, `gods_forgotten`, `asked_*` (the ten roles), and `calendar::CSV_HEAD` (`first_god`, `second_god`, `third_god`, `gods_with_a_twentieth`, `priests_of_the_head`, `priests_of_others`, `rite_food`, `feasts_missed`, `feasts_broken_up`, `feast_guests`, and `feast_*` for the twelve feasts). For the live view see The map. It draws from `World::roles_rng`.
`--no-pantheons` turns it off, and worlds are the same as before to the last bit.

## Between tribes

Every pair of tribes has a **relation** from -1 (hostile) to 1 (friendly). Raids
and fights make it worse, marriages make it better, and it fades back towards 0
by 1% a month. Tribes only deal with their neighbours (tribes holding a
bordering parcel).

Each month, in random order, every tribe's **war leader** (the chief, or without
one the leader of the strongest ambitious network) weighs each neighbour. Every
possible move against every neighbour is its own monthly chance (if several come
up at once, one is picked at random), so a strong pull to raid one neighbour
doesn't crowd out a war against another. All of the chances are scaled by the leader's
ambition and by the odds of winning (squared), and damped by friendship:

- **Raid**: driven by hunger at home, the neighbour's food stores and herds, and
  hostility.
  The leader and their rallied following fight the defenders. Winners carry off
  half the neighbour's stores (up to 3 food per raider), which go into the
  leader's network store, and take up to 3 young **captives**, one per 4 raiders
  (see below). Raiders also carry off tools and garments, taking about a third
  of what the losers hold and sharing it among the war party, and drive off
  animals (see Herding).
- **Fight over land**: driven by crowding and by how much better the neighbour's
  best border parcel is than the tribe's own land. While open land remains, only
  a parcel at least 20% better is worth a fight. The whole band turns out, and
  winners take the parcel, and may carry off one or two of the defenders (see
  Bondage). A tribe's last parcel can't be taken this way.
- **Conquest**: only for a chief, against a hostile neighbour, at 2:1 odds or
  better (the whole band against the defenders), with ambition of at least 60.
  Everyone turns out. Winners take the land, kill or spare the losers by custom
  (see Customs) and absorb the survivors, and the losing leaders become vassals (clients of the
  conqueror) with a grievance. Some of the young are shared out as slaves (see
  Bondage).
  Once a tribe has the numbers it tends to snowball: battles go by combat
  power to the power 1.5, so the bigger side wins more than its share, and a
  conqueror grows by every tribe it absorbs, until it splits apart from within.
  Daughter tribes often end up conquering their parents.

A war leader's warband comes to war with them, captains raid on their own
account, and a chief who leads one goes for conquest on easier terms (see
Warbands).

**Captives** taken on a raid are aged from about 6 (old enough to forage; raiders
don't carry off infants) to 25, never the losing chief, and 80% of the time a
girl or young woman if there is one. A captive is their captor's **slave**, for
good unless ransomed, freed or gone (see Bondage, which also covers captives of
land fights and conquests). Their patron is whoever holds them and they can't
change it, they pay half their food surplus as dues, and they can't lead,
challenge, tinker, teach, keep gift partners, marry or move away. They keep their
genes and what they know, so captives carry techniques between tribes. A captive
woman of age may be taken as a concubine. Tribes with many wifeless men raid more
(up to +0.5 on the raid drive when no man has a wife).

While a captive is a slave, unmarried and nobody's concubine, the adult who
answered for them at home, or a parent, can ask to buy them back. The food comes
from the asker's network store, so its head must agree, by generosity and more
readily for close kin. The price is what the slave would fetch (see Bondage), and
the holder's mercy decides, but slaves go for a ransom at most 15% as often as
captives serving out a term, and up to 80% less than that where custom favours
slavery. A ransomed captive returns home free, owing 30% of
the price to that network. Those working off a debt or a fine can't be ransomed.

With `--no-bondage` a raid's captive is instead bound for 10 years, and land
fights and conquests take nobody. **Marriage by capture** then applies to raids
too: a captive woman of age is taken as a wife by a man of the war party who is
single or whom custom allows another wife, the leader first, and is bound to her
husband. (Conquerors may take unbound women as wives either way.) Captives may
marry within their new tribe, and their children are free. When a captor dies,
their captives pass to their eldest adult child in the tribe, else their partner,
else their own patron, and go free if there is no heir (or the heir would be the
captive's own child). A captive whose captor leaves the tribe goes free. After 10
years captives are ordinary members; only a ransom brings them home, at a price
that falls with the bondage left to serve and is owed in full to the asker's
network. A captive married to a raider is beyond ransom.

Defenders turn out at 30% to 80% depending on their tribe's cohesion, have a
1.25x home advantage, and gain up to another 30% behind a full camp palisade. Battles are decided by each side's total combat power
(strength, dexterity, constitution, age, weapons) raised to 1.5. Hunger weakens:
a fighter at the edge of starvation has half their strength, so a starving
tribe is more desperate to raid but worse at it. Losers lose about 12% of
their fighters and winners about 4%, depending on how fiercely both sides fight
(see Customs). Comrades in a warband fight harder together, and battle leaves
experience and glory (see Warbands). On a terrain map, hills, mountains and
rivers help defenders, and attacks over the sea need boats (see Terrain, hex map
and rivers).

**Marriage across tribes**: neighbours that aren't too hostile exchange spouses
now and then, if the pair would choose each other anyway. Either spouse may move.
Each such marriage warms the relation.

**Refugees**: hungry adults may lead their household to a neighbouring tribe
that is friendly or neutral and clearly less crowded. They are let in only if a
random adult of the host tribe agrees to **sponsor** them, with a chance of
`generosity × (1 - kin_preference)`, and the host's chief, if there is one,
agrees on the same terms. An average tribe (50/50) takes about a quarter of the
households that ask; a generous, outward-looking one takes most; a clannish one
almost none. The sponsor becomes the newcomers' patron. Anyone who moves stays
put for at least 5 years.

**Failing bands**: a band with fewer than 8 adults (about 20 people) can hardly
hold its land or feed itself. Each month it may ask its neighbours on fair terms
to take it in, up to a 10% chance when hardly anyone is left, starting with its closest relatives and best
friends. Someone there must speak for them and the chief agree, as for refugees,
but relatives are far more welcome, above all where people care for kin. The
whole band moves over with its land and its dead, its leaders as clients of
whoever spoke for them, still followed by their own people. `--no-joining`
turns this off.

**Outcasts**: someone their chief drives out, and no neighbour will take in, goes
into the wild between the tribes. Others may choose to go along: spouses (0.2 +
0.6 × loyalty), close kin (0.2 × kin preference) and their own clients (0.3 ×
loyalty²), with the children in their care. If a band of outcasts camps within 3
steps they usually fall in with it (70%); otherwise they start one.

A band eats, ages, quarrels, raids and takes revenge like any tribe, but holds
no land. It lives off ground within 2 steps of its camp, at least 2 steps from
any tribe's camp where it can, in competition with whoever holds it, and can't
farm it. The holders count what is taken as poached, so they set more guards, and
catch a band camping there as often as they watch the spot. Up to 30% of the time, by their
ferocity, they kill someone. The wild itself claims 1.5% of loners a month, and
less the more grown-ups there are to look out for each other.

- Bands within 3 steps of each other **join up** (30% a month), unless they are at feud.
- A band of fewer than 8 adults asks to be **let in** somewhere, as a failing band
  does. Those who drove it out are on bad terms with it, but once someone else
  leads there, it may ask to come **home**.
- With 12 adults or more it **becomes a people**: it settles open land in its
  range, or else fights for some of the ground it lives on.

An exile holds a grudge against the chief who judged them. `--no-outcasts` has
those nobody takes in die at once, alone; so does `--no-camps`.

A band of outcasts near a busy road may take to robbing travellers, and then
settles only once it has done well (see Bandits and highwaymen).

**Famine gift exchange** (after the !Kung *hxaro*): now and then two adults of
tribes that aren't hostile meet, and if both agree (each with a chance of their
generosity) they become gift partners; a sim keeps at most 3. Partners can live
far apart: tribes up to 6 parcels apart (centre to centre) meet, at a monthly
chance of 20% for tribes next to each other, falling off with distance (by a
factor of e every 2.5 parcels). Food carried to a partner loses 5% per parcel
on the way, half that if the giver knows the wheel.
With trade, the giver has to walk the food over to the partner's camp: it goes
as a shipment, which may meet bandits, and one that looks too risky is not sent
at all (see Trade, roads and markets).
Sims who marry or flee into another tribe also keep gift ties with close adult
kin left behind, if both care to (generosity or kin preference).

An adult who goes hungry calls on their partners abroad. A partner with reserves
feeds them out of those reserves (never out of what feeds their children). Partners
**keep count**: each pact holds a balance of food given minus food received.
The chance to help starts at `0.5 + generosity / 2` (for kin, kin preference if
higher). A partner who owes the asker is all but obliged to help; one who is owed
grows less willing, by a factor of e for every 2 food owed. A refusal by someone
who could help ends the partnership, so takers get cut off. Each act of help
earns the giver prestige and warms the relation between the two tribes.

What a giver gets back: insurance (help in their own hard times, from partners
who owe them), prestige (which draws clients and their dues), friendlier
neighbours (fewer raids), and for kin partners, relatives kept alive. Repayment is
limited by timing: a partner who owes you may be hungry when you are. Distant
partners help most, since their weather and lean season differ from yours.
The partnerships pool risk across the land; they also make tribes friendlier,
and friendlier neighbours raid each other less. Much hunger is chronic (low
skill, no network) rather than bad luck, and insurance does little against
that: such sims take more than they can give back and get cut off.

### Tributaries

A chief about to attack a neighbour first **asks for tribute** (70%, less when
their own people are hungry). Whether the others give in depends on the odds (from
0.7 to 1 against them), how fierce the attackers are, how proud their own chief
is and how well they hold together. If they refuse, the attack goes ahead. A tribe
beaten in a raid or a fight for land may give in too, 1.5 times as readily.

- **Paying:** every 6 months the tributary sends 15% of every store and granary (7% to
  22%, by the generosity of the overlord's chief) to that chief. A tenth is lost on the way (half that with the wheel). Each payment
  sours relations a little.
  With trade, porters carry it from the tributary's main camp to the overlord's
  chief, and bandits may take a toll or the load (the tribute is still owed, so
  the porters always go).
- **Peace:** the two never attack each other, and tributaries of one overlord
  rarely do (20%). An overlord with a chief helps to defend them: its fighting
  adults within 3 steps of the fight each come at 40% of their usual chance, and
  attackers reckon with that. It sours relations with the attacker.
- **Calling tributaries:** an overlord's chief calls on those who pay them
  directly. In defence, against any attack, a tributary is called if it has
  fighting adults within 3 steps of the camp or ground fought over. When the
  chief leads the whole band to war for land or conquest, not on a raid, it needs
  them within 4 steps of the ground or camp attacked. Each comes at 40% of their
  usual chance, and at least one always does. Attackers and overlords reckon with
  the levies they can expect when they weigh an attack, and when they ask for tribute.
- **Refusing the call:** about 15%, likelier with a proud chief, hungry people, a
  grudge against the overlord, or friendship or kinship with the foe. It grows
  less likely the stronger the overlord is, and nobody refuses one 6 times as
  strong: dying for someone is worse than paying them. Refusing ends the bond and
  sours relations as badly as refusing to pay.
- **Cost and spoils:** those who come make an enemy of the foe, and resent the
  overlord a little for calling and much more the larger the share of their
  fighters killed. After a fight for land or a conquest is won, they take a
  little of the loser's food: 35% of it times their share of the war party, at
  most 1.5 food for each fighter who survived. A tenth is lost on the way to their
  chief or, without one, to the fighters.
- **Chains:** an overlord may pay another in turn, and calls only on those who pay
  it directly. A tribe under one overlord may give in to another, which the first
  resents. Whoever conquers a tribe gets its tributaries, though bonds that would
  make a loop are dropped.
- **Refusing to go on:** each month up to 5% or so, likelier with a proud chief and
  hungry people, and never while the overlord is 3 times as strong. It sours
  relations badly, so an attack, or a new demand, often follows.
- It also ends if they are no longer neighbours, and often while the overlord has no chief.

**Only neighbours are bound** (`--no-within-reach`). Riders and galleys raid peoples they share no border with. Those they beat used to
promise them tribute, leave whoever they paid before, and owe nobody by the next month, since the bond lapses between any but neighbours.
In eight histories of Italy (seeds 1 to 8, 100 years) that was 263 of 777 bonds, and 82 of those took a tributary from somebody else. With the rule it
is 1 of 380. Rulers drew in 98 tributaries for good rather than 91, and the largest people held as large a share (25% from year 51 on, both ways).

Outcasts neither pay nor are paid. Without camps (`--no-camps`) tribute is still
paid, but nobody is within reach to defend or be called. `--no-tributaries` has
tribes only raid, take land and conquer.

### Submission

An ambitious ruler may demand tribute of a much weaker neighbour without having settled on a war, even of one they get
on with (`submission.rs`). It takes tributaries, a ruler with a seat and people with fields or walls.

- **Asking:** a ruler of more than 50 ambition looks over the neighbours they can walk to, with a monthly chance of up to 25%, and picks the
  one they most want. That goes by the odds of a conquest, with everybody who would help either side (from
  1.5 to 1, as sure as can be at 3), by what the land would be worth to them and how well they could hold it, and by what holds them back from
  any war: kinship, a shared faith, the way they are ruled, in-laws and leagues. The best of relations take off 30% to 90% by
  how loyal the ruler is, and a sworn peace 10% to 80%. Hunger, the last war and a battle lost within two years (a quarter is left) hold them back
  too, and people with fields wait for the slack season. The same ruler asks the same people once in five years. Nobody
  asks their overlord, or anyone below them already.
- **Answering:** out of fear, as before an attack, up to 40% more or less readily by how the two get on. Whoever
  gives in is a tributary like any other, and leaves the overlord they had, who resents it.
- **Refusing** sours relations by 0.3. The ruler then marches or not, by their ambition, the odds (never when even, as sure as can be at 2.5 to 1), what the
  citizens said at their last assembly, hunger and the last war. The gods may still say no. The war is one of
  conquest like any other, with its levies, sieges and broken treaties. Whoever threatened and stayed at home for any other reason loses 1
  prestige and 0.03 of the right to the seat.
- **Those who hear of it:** peoples bound to the one that was threatened by a treaty, a league or tribute like the other
  0.1 less, whatever came of it. That can be enough for a league.
- **Playing a ruler:** they send only what they choose to. A demand made of them waits a month under *World*, and silence is taken for
  a refusal.

**Most give in.** In six small worlds (`--grid 6 --across 32 --capacity 75 --start-age bronze --years 100`, seeds 1 to 3, with
`--tribes 2` and with `--tribes 4`) rulers made 27 demands, 21 of people they got on with and 9 of people they had sworn
peace with. 23 gave in and 4 refused; two rulers went to war over that and neither won, and two thought better of it. With two founding tribes
the largest realm held as much land as without on average over the years (51% against 52%). With four it held 43%, 100% and 79% of the land at the end rather
than 39%, 71% and 50%, but 54% rather than 51% over the years, up in one world and down in two: three seeds say little. The report has a line `Submission:`, the CSV
`submission_demands` to `submission_won`. Draws are on `World::submission_rng`; `--no-submission` turns it off.

## Founding tribes

A world starts with one to four founding tribes (`--tribes`, four by default) of
20 young adults each (`--population`). Each has its own language family and its
own random customs (pulled gently one way by their tongue; see The eastern
Mediterranean); their genes are random draws from the same pool, so tribes
differ a little by chance. On a terrain map they start on good ground far apart
(see Terrain, hex map and rivers). With `--no-terrain` they start in the corners
(two in opposite ones), each on the best parcel there, and on its default 12×12
map they meet after about ten years.

`--farming-tribes N` makes the first N founding tribes farmers from the start,
capped at `--tribes`; `--no-farming` turns it off. Their people start with all
Paleolithic crafts unlocked — cordage, spear-throwers, bows, nets, grinding
stones, smoking and drying, herbal medicine, sewn clothing, and (unless
`--no-fire`) controlled fire — alongside cultivation and granaries, and each
carries a grinding stone. Their adults are seasoned farmers, with domesticated
seed (0.85), grain in store and cleared fields. The camp is settled on the
tribe's most fertile parcel. The fields match the local season: a crop already
growing if it has been sown, otherwise bare ground with the seed to sow it.

`--start-age AGE` (`neolithic`, `copper`, `bronze` or `iron`; `stone` is the usual) lets those with
fields or herds arrive from a later age (`arrivals.rs`). They know all that the ages before have to
offer where they settle, and what their own is known by, but nothing else of it: a people from the
Iron Age has yet to think of coins. The learned crafts have a few masters each, who also know what
their craft builds on, and everything else everybody knows. They bring tools for all and arms for one
in three, in their age's metal, warm clothes and some animals. Unless `--population` says otherwise,
20, 40, 60 or 80 of them come. Houses, towns, roads, kings and debts are left to grow. If
`--farming-tribes` doesn't say how many farm, all without herds do, and if it does, the rest are
foragers of the Stone Age. It draws nothing at random, and from the Stone Age the world is as before.

Two small worlds of 150 years for each (`--grid 6 --across 32 --capacity 75 --tribes 2 --tech-pace 2`, seeds 1 and 2):

| from | people at first | after 50 years | after 150 | peoples by age at the end |
|---|--:|--:|--:|---|
| Neolithic | 40 | 237, 220 | 463, 677 | 12 Neolithic, 1 Stone Age |
| Copper Age | 80 | 681, 253 | 1,299, 670 | 11 Copper Age, 1 Neolithic |
| Bronze Age | 120 | 1,012, 545 | 2,306, 2,278 | 9 Bronze Age, 3 Iron Age (from year 83) |
| Iron Age | 160 | 2,209, 1,953 | 4,559, 1,892 | 10 Iron Age, 2 Neolithic |

A small people that splits off without a smith falls back an age or more until it learns again.

### Historical starts

`--start greece` or `--start italy` begins at a real place and time instead of on an island nobody has heard of (`starts.rs`, `Config::start`). The coasts, mountains, plains
and rivers are given, and so are the founding peoples with their tongues, names and seats, the age they arrive from, where ore
was dug, the lands beyond the sea and how warm the north and the south are. The seed draws all the rest: soil, weather, customs, faiths and everybody's genes, and
nothing after the first month goes by history. The report, the progress lines and the live view give the date beside the year: in Greece year 1 is 1700 BC.

**Greece, 1700 BC.** 32 × 32 hexes from the Rhodope mountains to Crete and from the Ionian islands to the uplands of Anatolia, traced from the real coastline at 24.5 km
to a hex, then touched up by hand so that the Corinthian Gulf, the Hellespont and the smaller islands outlast the coarse grid. 429 parcels are land: 22% plains, 25%
forest, 40% hills and 13% mountain. Four peoples from the Bronze Age farm there, 60 strong each: Minoans at Knossos, Mycenaeans in the Argolid and in
Thessaly, and Luwians by the Cayster. Boats cross two parcels of sea, which is enough to go from Greece to Crete by Kythera, on to
Anatolia by Karpathos and Rhodes, and through the Cyclades. Ground and vegetation are a loose sketch.

**Italy, 750 BC.** 40 × 40 hexes from the Alps to Sicily and from Sardinia to the heel, traced in the same way at 29.4 km to a hex. The straits of Messina and Bonifacio
are kept open, and Elba, Ponza, Ustica and Lipari kept above water; Africa and the far shore of the Adriatic are left out, as lands beyond the sea. 419 parcels are land: 20% plains, 22% forest, 40% hills and 18% mountain. Eight peoples farm there from the Iron Age, 80 strong each: Etruscans in
the Maremma, Latins at Rome, Umbrians above the Tiber, Oscans at Bovianum, Greeks at Cumae, Messapians in the heel, the Nuragic people by the gulf of Oristano
and Phoenicians at Motya. That is more than the four that other worlds have at most (`MAX_FOUNDING_TRIBES`, `CORNERS`). Boats can go from Tuscany by Elba and Corsica to Sardinia, and from the toe to Sicily. Iron, copper, silver and salt lie where they were dug.

They speak nine tongues of their own (`names::ITALY`), one of which, Gaulish, is spoken only beyond the Alps and the sea at first. Each has its own gods, ways and wares in `italy.rs`, as those of the
bronze age have in `levant.rs`; `levant::lore` picks one or the other (`Lore`). There are 60 gods, some 20 tales of who was whose child or wife, and as loose a sketch as before: the Latin, Umbrian and Oscan gods come from
prayers and dedications of later centuries, the Gaulish ones from Roman writers, and the Nuragic ones from what their bronzes show. Tin comes with the Phoenicians or the Gauls. At a real place the lands beyond the sea may speak a tongue
that is spoken here already, since Cumae and Motya were settled from there.

At a real place every farming village begins on its seat, with its fields around it (`farm::start_farming`). Elsewhere it begins on the best soil its people hold, which had put the
Latins at Rome in only one world of four and the Phoenicians at the wrong end of Sicily. The map has eight families of colours, one for each founding people and all who come of them.

A people can be given ground around its seat as well, by a `home` line in the file. The Latins have Latium, down the coast to Circeo. Everyone then takes as much land as before, by turns, but
without it Cumae's settlers took that coast and the Latins got the hills to the north. Over eight worlds of 40 years they were still a people of their own at the end in 6, against 2 without
it, and at their most numerous numbered 233 on average against 173.

Both are **scale models**. How far word travels, how sickness jumps from herds and how far a camp walks are all tuned for hexes of about 5 km, so Greece counts as 170 km across
and not 780, and Italy as 212 and not 1,200. Neither is a Cyprus: the hills hold ordinary copper and no ships come for it (`mining::like_cyprus`). Land that runs off the edge of the map is no island.

**Names.** Many people there bear names that somebody really had (`names::ATTESTED`): 66 of Mycenaean men and 13 of women, off the Linear B tablets as Ventris and
Chadwick read them; 34 names from Knossos that aren't Greek, for the Minoans; and 29 of Luwians, mostly rulers of Arzawa in Hittite letters. The rest go by names made up in the same
sound. The more names are known, the more people have one: about two in three Mycenaean men, one in sixteen Luwian women, since only two such names turned up. Who has which
hangs on the letters of the name they would have had, so it draws no dice, and 40 years of worlds 1 and 2 have the same fingerprints and CSV with and without. Seventeen places have
names too, from the tablets and the Hittite letters. The page shows them close up on the map, over a parcel and in a life. Mycenae's, Mukanai, is worked back from its later
name, and at 25 km to a hex any of them may be a parcel or two off.

In Italy it is the same: 24 Etruscan men and 11 women, 38 and 40 Latins, 21 Oscan men, 22 Greeks who led settlers west or whom Hesiod knew, and Tataie of Cumae, 38 Phoenicians, 11 Gauls and 11 Messapians,
though most were written down centuries later. None are known here of Umbrians, and nobody wrote down any of the Nuragic people's. Thirty-one places have names, such as Tarchuna, Roma and Motwa.

**Writing another.** A start is a plain text file in `src/starts/`, listed in `starts::FILES` and in the live page's `place` list. The head of `starts.rs` says what each line means.
A river is a few parcels it runs along, and finds its own way between them and to the sea (`terrain::course`). A file that makes no sense says which line. The tongues have to be those of
`names::LEVANT` or `names::ITALY`, as the line `tongues` says, so places where others were spoken need a set of nine and their `Lore` first.

Two Greek worlds, stopped by the clock after 200 seconds each:

| Seed | Years | People | Peoples | Island and mainland met | Iron | Who holds the land |
| --- | ---: | ---: | ---: | --- | --- | --- |
| 1 | 156 | 8,982 | 19 | year 23 | none | Minoans Crete and the Cyclades, the Argolid's people southern Greece, Thessaly's the north, Luwians Anatolia |
| 2 | 154 | 9,094 | 32 | year 64 | year 96 | the same, but settlers from the sea took southern Greece and the Argolid's line died out |

Iron in 1604 BC is five centuries early: history runs at its usual quick pace here too (see Ages). `--tech-pace` slows it.

(Both were run before every village began on its seat, below, so today's differ in the particulars.)

Two Italian ones, of 70 years each:

| Seed | People | Peoples | Lines with most of the living | Peoples from over the sea | What became of the Latins |
| --- | ---: | ---: | --- | ---: | --- |
| 1 | 5,768 | 19 | Umbrians 20%, Phoenicians 19%, Greeks 13%, Oscans 12% | 8 | at most 172 people; joined another people in year 49, and 8% of the living come of their line |
| 2 | 5,867 | 19 | Etruscans 26%, Umbrians 17%, Greeks 16%, Oscans 12% | 7 | at most 109 people; conquered by the Umbrians in year 19 |

Italy fills up sooner than Greece, with twice the peoples from an age later, so it reaches the size where a month takes long to work out in about a century.

Without `--start` nothing changes: fingerprints, reports, CSV and
chronicle data are the same as before on three small worlds.

Two measures track who wins. A founding tribe's **line** is the share of the
living in tribes that descend from it. Its **ancestry** is its share of everyone's
forebears: every sim carries the average of their parents' ancestry. The two come
apart when people change tribes as refugees, spouses, captives or the conquered.
A line can die out while its people live on inside others.

The report shows both for each founding tribe, and adds a `From the sea` row
whenever peoples or priests from beyond the sea leave a line (tribes whose root
lies beyond the initial founders, excluding outcast bands) or descendants
(`1 - sum(ancestry)`). A batch of runs also shows, for each custom and trait,
whether tribes that started higher than their rivals in the same world ended up
with a larger share.

## Lineage

Every tribe ever founded is recorded in a family tree: its parent, when it was
founded, its peak, and how it ended (died out, or conquered or wiped out and by whom). The
report prints the tree, marking the branches cut off: lines that left no
living descendants while a sister line lives on.

## Customs and their politics

A tribe has fifteen **customs** (`culture::COUNT = 15`), each 0 to 1: **polygyny** (below), the **division
of labour** by sex, **ferocity** in war, how many of a beaten enemy's
**men**, **women** and **children** are spared, and **innovation**, the value a
tribe puts on its clever people: zeal in tinkering and crafting, teaching
occasions, and store-backed materials for hungry tinkerers. The eighth is
**harshness**, how hard it punishes crime (see Crime). The other seven are
described with what they belong to: **restraint** (see Enough), the **taste for
rich food** (see What food is made of), honour for **ancestors** (see Ancestors),
**taboo** and **faith**, how strictly people keep what is forbidden and how
devout they are (see Belief), and **hereditary** bondage, how far a slave's child
is a slave too (see Bondage), and **hierarchy**, how far some are held to be born
above others (see Hierarchy, nobility and egalitarianism). Founders' customs are
random.

**Ferocity** runs from hit and run (0) to a fight to the last enemy (1):

- Each beaten fighter dies with chance `0.04 + 0.36 × winners' ferocity³ + 0.08
  × their own ferocity` (from 4% to 48%, 12.5% on average customs); fierce
  winners hunt the beaten down, and fierce losers won't break off. Each winning
  fighter dies with chance `0.02 + 0.04 × both sides' average ferocity`.
- Above 0.5, a successful raid ends in a **massacre**: people left in the camp
  are caught with a chance rising to 60%, and killed unless custom spares them,
  at most 2 per raider. Small tribes can be wiped out; their land falls open.
- The price: people defend themselves harder against killers (turnout × 0.8 to
  1.2, which attackers take into account), fierce fights cost the winners more
  of their own, and relations suffer more.

**Mercy**: at a conquest each of the defeated lives with the chance custom gives
their kind (men, women, children); at 0.5, about half are killed. Mercy also
decides who is killed in a massacre, and a merciful conqueror meets less
resistance. Spared men are workers and fighters but become aggrieved vassals;
spared women without a husband may be taken as wives by the war party's men;
spared children are mouths to feed now and people later.

**Kinship in war**: a tribe that cares for kin treats related tribes more gently
and strangers more harshly than its own customs say. Two tribes' relatedness (0
strangers, 1 the same people) is 0.7 for how recently their lines split, falling
off over 50 years, and 0.3 for how much founding ancestry they share. A tribe's
average adult kin preference bends its war customs by up to 0.8 times how far
the enemy's relatedness lies from 0.3: it is fiercer and less merciful towards
strangers, and less fierce and more merciful towards kin. Only how it fights
that enemy changes; its stored customs do not. It is also less willing to attack
relatives at all: every chance to raid, fight for land or conquer is multiplied
by `1 - kin preference × relatedness`. Even so, in a massacre or
conquest a person about to be killed may be spared by a close relative among
the attackers, with the chance of that relative's kin preference (the most
kin-centred relative, if several are there).

**Division of labour** decides who fights, who hunts and who gathers:

- A woman joins a war party, turns out to defend, or adds her strength to a
  coalition with a chance of `1 - division`. Women who stay home don't die in
  battle, but can still be carried off as captives.
- Foraging: hunting (strength and dexterity) counts `1 + division` times as much
  in a man's foraging effort and `1 - division` times in a woman's; where work is
  divided, women gather.
- Hunting and gathering draw on different food niches: the land yields up to
  15% more at full division, scaled by how evenly men and women share the
  foraging effort. A tribe that has lost many men in raids loses that edge.

Over 200 runs, tribes founded with strongly divided work ended about 13%
larger than those with little division.

**Views and interests**: every sim holds their own view of each custom.
Children take their parents' average view (founders their tribe's custom,
±0.2), straying from it by up to ±0.3 the less traditional they are (the
`tradition` trait), and every month a client's views move 1% of the
way towards their patron's, so networks become blocs of opinion. What a sim
*wants* is their view bent by self-interest: a man of high standing (see
Marriage) wants up to 0.3 more polygyny, a man of low standing up to 0.3 less;
a strong woman wants less division of labour (0.3 less per 50 points of
strength above 50), a weak one more; a pregnant or nursing woman wants more of it,
as far as she can't do her usual work (up to 0.3 at the end of pregnancy); a man without a wife wants up to 0.2 more
of the enemy's women spared; whoever keeps a full store or granary wants thieves punished up
to 0.2 harder, and a known offender up to 0.5 more gently. The old want people
devout up to 20% more, priests 50% more, and the starving 30% less, and the
starving want taboos kept up to 60% less. Those who own slaves want bondage
hereditary, up to 0.25 more at four slaves; the bound, and those who own nobody
and have generosity of at least 60, want it 0.2 less. Views on hierarchy are
scaled by one's place in life (see Hierarchy, nobility and egalitarianism). When networks compare customs, the four
war customs and innovation weigh a quarter as much as polygyny and division,
which touch everyday life, and the rest half as much.

A **network's preferred customs** are its members' average wants. Each month
the ruling network pulls the tribe's customs 1% of the way towards its own;
without a chief, they drift 0.5% a month towards the networks' consensus,
weighted by strength. A network whose wants are more than 0.3 (weighted and
summed over all customs) from the tribe's customs grows aggrieved, by 0.3 per unit of gap beyond
that each month. That grievance works like any other: the network may **press**
the chief (if its grievance is more about customs than food, a successful press
moves each custom up to 0.2 its way), its leader is readier to **challenge**,
and it may **split off**: a band that leaves lives by the customs its network wanted.

### Taking after others

Views are learned from parents once, and from whoever one follows all along. On top of
that people copy those they live with (`imitation.rs`), so that culture spreads faster
than genes do. How they go about it is a gene, `conformity`, which founders have any
measure of.

Every three months everyone over 5 looks at the people of their tribe in their camp,
if there are 4 or more. They move up to 2% of the way towards what most hold, which
is the view in the middle, by their conformity; and up to 1.5% towards the most
esteemed of them, by what they lack of it. A chief counts for one and a half times
their prestige in that. People under 25 move twice as fast. So a view that more than half hold
ends up the only one, a few great people can bring everyone round to theirs, and
captives, refugees and spouses from elsewhere turn into locals.

With techniques, the most conformist are 1.5 times as quick to take up one that
everybody knows and half as quick with one that nobody does, and the least conformist
the other way round. They try things out for themselves 0.8 to 1.2 times as often.

Over ten worlds of 200 years views came to differ by 0.04 between people of a tribe,
against 0.06 without this, and by 0.13 between tribes, against 0.16. Neither end of
`conformity` wins: it stays about where it started.

The report says how much was copied from whom, and the CSV has `conformity`,
`views_within` and `views_between` tribes (standard deviations, over all customs).
`--no-imitation` turns it off.

### What sets a people apart

Left at that, everybody ends up alike. Over 700 years the difference between tribes fell from 0.24 to 0.006,
as little as between two people of one tribe. Three things keep people apart (`distinct.rs`):

**A mind of their own.** Everyone is born with a bent on each custom, up to 0.2 either way. When they copy others
they go to what those hold and their bent on top, all of it for the least conformist and half for the most. So
copying never quite wears it away, and when a chief has an odd view, others take it up.

**Parting.** A band that gets land of its own, whether it split off, was cast out or rose against its masters,
makes a point of living otherwise. It takes the three customs on which it is furthest from those it left, where
there is room to go further, with some chance in it, and moves another 0.25 the same way. All of its people come along.

**Neighbours.** Once a year a people looks at the neighbour it gets on with worst. If they are not friends (a
relation under 0.3), it moves up to 0.02 away from them on the three customs where they are most unlike already, the more
the worse they get on. It leaves a custom be once they are 0.45 apart.

A people is **known for** up to three customs on which it is 0.2 or more from the average of the others,
and firmly on one side.

In the same eight worlds of 700 years, peoples now stay 0.18 apart from year 200 to the end, and people within a tribe 0.08. In the last
year 141 of 157 peoples were known for something. Worlds are about as populous (1,290 people a year against 1,540, within
what luck does), with fewer aristocracies and less mercy to beaten men, which everyone used to end up with.

The report has a line `Standing apart:` and says what each people is known for, and so does the live view. `--no-distinct` turns
it off. Rolls are on a stream of their own (`World::distinct_rng`).

## Hierarchy, nobility and egalitarianism

The **hierarchy** custom runs from 0 (all free folk are equal) to 1 (blood is
everything). From 0.55 a tribe is **aristocratic**; at 0.35 or less it is one of
**equals**; in between, nothing below applies. The effects grow the further a
tribe is past its threshold. The code is in `src/nobility.rs`.

**Views.** A person's wanted level is their view times their interest: more with
rank, slaves, horses or a chariot and noble blood, less when hungry or landless,
and only 0.4 of it for the bound. A chiefdom with slaves, horses and plenty
drifts slowly towards more (at most 0.15% of the remaining way a month). A new or
breakaway faith takes a side with a chance of 20%, teaching either equal standing
(0.08) or honour to the blood of the highborn (0.92); the faith of freed slaves
teaches 0.10.

**Noble houses** form in aristocratic tribes. A free adult with rank of 0.55, or
of 0.35 who is chief, captain or owns a horse or chariot, may found one (1.5% a
month times `0.5 + aristocracy`, doubled with horses), while there are fewer
houses than `1 + adults / 18`. The founder's children there join, and later
children belong to their father's house or else their mother's. A house whose
members hold horses or chariots is one of **equites**, nobles on horseback.

- **Rank.** A noble can reach a rank of up to 0.45 (equites 0.6) for blood alone,
  loses rank at 0.35 of the usual pace, and passes on 1.25 times as much to a
  child. Equites gain 0.05 prestige a month.
- **Endogamy.** A noble man looks for a noble woman first, and she doesn't turn
  him down for his looks. A match between noble and commoner is refused with a
  chance of up to 85%.
- **Office.** People would sooner have a noble lead, nobles more so, and heads
  resist a noble claimant less. Nobles found warbands up to 1.8x as readily and
  are up to 1.3x as likely to be taken as priests.
- **Friction.** A commoner following a noble gives them 1% of their grain above 3
  a month, and resents it. Where nobles hold the chief's seat or captaincies,
  other heads grow aggrieved, twice as fast if they lead a guild or merchant
  house; such people also dislike a noble for chief, and their guilds are more
  restless. The bitterest commoner may come to blows with a noble: the loser is
  laid up, or dies (15%), and if the commoner wins and both live, the tribe
  thinks a little less of blood. Aggrieved heads may also leave for a tribe of
  equals.

A house ends when its last member dies or is bound. In a tribe that has become
one of equals it is forgotten with a chance of 1 in 60 a month.

**Equals.**

- **Levelling checks.** A chief who takes much tribute, is harsh and stands high
  may be called to account: they share alike for a year and lose rank and
  prestige, or, if unbearable, are put down from the seat.
- **Little rises.** Ordinary people reach at most half the usual rank at the
  extreme, rank fades up to 2.5 times as fast, little is inherited, people of rank
  are less liked as leaders, and hereditary succession counts for up to 70% less.
- **Holding together.** Cohesion is up to 12% higher, coups, challenges and slave
  revolts up to 40% rarer, and chiefs ask up to 40% less tribute.
- **Resisting slavery.** A tribe lets its own off being bound for a debt or a
  fine, or selling themselves, with a chance of up to 70%. Freed slaves who found
  a tribe start with hierarchy and hereditary bondage at 0.10 or lower: a
  freedmen's republic.
- **Sanctuary.** Runaway slaves with no way home can find refuge with a tribe of
  equals next door or one further on, ahead of taking to the wild. Exiles,
  hungry emigrants and guilds leaving town who have one within reach usually try
  it first.

### Great houses

Blood runs thin (`peerage.rs`). Only the head of a house, their close kin and grandchildren are sure to stay noble, with any chief, governor or captain it has and the children of all these. Others sink among the free folk, one in five each year, while the house has more than 16 members. A smaller one keeps its cousins, for it may need an heir. There is room for a house to every 90 grown people instead of 18, and founding one is slower while chiefs have little to rule with (see Seats of power).

People learn **whom to bow to** from who feeds them. In a chiefdom the view of rank grows towards 0.3, and up to 0.6 more where everybody follows some patron and the chief has the means of the Bronze Age, by 0.6% of the way a month.

**Land.** Whoever has governed a camp or province for five years may be given it to hold, within about three years more, and founds a house if they had none. The heir then expects to follow, and moves there. A grasping ruler may refuse a disloyal one, least often if they are kin.

**Kings and councils.** Each province or governed camp, up to four, adds 0.06 to what speaks for a kingship. Only houses with land or eight members have a voice in a council.

**Slights.** A refused heir leaves the house with something against the ruler, and so do years of living under others after giving chiefs itself. A tenth is forgotten each year, more if it marries into the ruler's family. It makes a lord quicker to break away. When one does, others with a slight may rise with them, each for themself.

Before this nearly everybody came to be of noble blood: 94% of 8,740 people after 600 years in one world of 49 land parcels, and 93% of 9,283 in another (seeds 5 and 17, `--grid 8 --across 42 --capacity 135 --farming-tribes 4 --tech-pace 2`). With it 10 to 22% were noble over 350 years in the same two. There were 11 and 19 kingships of 44 and 31 years on average, and 13 and 31 councils of 10 and 8. Land is held seldom, as few camps are far from a seat: 14 lands were given to houses, 25 times one passed to an heir and four times one was refused. No lord rose along with another in these.

`--no-great-houses` turns this off. Rolls are on `World::nobility_rng`. The report has a line `Noble lands:`, the CSV `noble_lands`, and the live view says what a house holds, which house rules and which bears a grudge.

Views and noble houses draw from their own stream (`World::nobility_rng`).
`--no-hierarchy` turns it all off, and `--no-specialists` does too, since there
is then no rank. With it and `--no-horses` both set, a run is the same as before
either existed.

## Marriage

A woman has at most one husband. Whether a man may have more than one wife is
a matter of his tribe's polygyny custom, from 0 (strict monogamy) to 1, which
shifts with its internal politics (above).

A man may have `1 + floor(custom × standing × 3)` wives, where standing is his
rank among the tribe's men (0 lowest, 1 highest) by prestige, the food store he
keeps, his clients, his rank (see Leadership), and the chieftaincy. So under a custom of 1 the top man may
have 4 wives and a man of middling standing 2; under 0.3 only the top sixth of
men may have a second. Whether an eligible married man looks for another wife
each month depends on his traits: `0.1 × libido/100 × (0.5 + ambition/200)`, and
only if he isn't hungry. A woman courted by a married man accepts with her usual
choosiness, times `0.3 + 0.7 × standing`: a man of standing provides better (the
"polygyny threshold"). A man whose first wife dies makes his next wife the
first; a household moves, splits off and is captured as a whole marriage where
it can be.

Polygyny leaves some men without wives; they push their tribe to raid. Genes are
not sex-specific, so selection on men (for strength, say) acts on women equally.

Those who are held don't court or marry, though a marriage made before someone
was bound for a debt or a fine stands. A slave woman may be kept as a
**concubine**, which is no marriage: she counts towards neither her keeper's
wives nor his limit on them (see Bondage).

### Affairs and doubtful fathers

Not all marriages are happy (`affairs.rs`). Each month someone married looks around
with a chance of up to 13%, by the square of what they lack in fidelity and by their
libido, and may take up with somebody who takes to them as they would for a marriage:
grown (18 or over), free to choose, living nearby, and no kin. The married agree the
less readily the more faithful they are, and a man of standing is agreed to more. An
affair cools after a year or two, sooner among the more faithful.

A married woman's child conceived meanwhile is her lover's 55% of the time. It has his
genes and descent (`Sim::sire`). Her husband takes it for his (`Sim::father`), and so do
its family and whoever follows him, and it has rank and house from him. About 4 or 5% of
children come out that way, from 1% in faithful worlds to 10%. An unmarried woman may have a
married man's child, which has no father until they marry.

An affair may be **seen** by whoever lives with either of them. Kin and followers may
keep it quiet, as with a theft (see Crime). Otherwise it is out, and gives both of them
a bad name, which counts against them when they look for someone to marry. The wronged
husband or wife (a wife the less, the more wives custom allows)

- holds a grudge against both, which may end in blows or worse;
- may take the other man or woman to the nearest boss both of them answer to, the less
  generous the readier. Custom sets the sentence as for a beating. With nobody to
  judge, or an acquittal, the grudge is the bitterer, and may start a feud;
- ends the marriage, unless they forgive it: 45% do, up to 85% of the generous, and 20%
  more with small children. Lovers who are both free then marry.

The jealous now and then see an affair where there is none, with the same results.
Couples with nobody to raise may also just part, up to 2% a month for two people with
no fidelity at all.

A husband who has been deceived **looks at the children again**. He doubts any of hers
a little, those conceived during the affair much more, and one of five or more that looks
like somebody else (which it only does if it is somebody else's) more still. Somebody
may also remark on that when nothing else came out. He acts on that doubt from 20% of
the time to always, the more he favours kin, rightly or wrongly. A child he disowns is
no kin of his any more: he neither feeds it nor leaves it anything, and it can't follow
him as chief. More than half of those disowned are the man's own.

So kin-first chiefs, who gain most from feeding and promoting their family, also lose
most: what they give to another man's child is wasted on it, and they disown more of
their own. Unfaithful men father children others raise, but are beaten, fined and
driven out for it. On average fidelity stays about where it started. `--no-affairs`
turns all of this off.

## Technology

Techniques are known by individuals, not tribes (each person's `Knowledge` is a
`u64`, one bit per technique). There are 42: nine at
the hunter-gatherer level, two that make farming possible, animal husbandry, three heavy war
crafts built over months of free time, camp fortifications, writing,
sanitation, boats, coinage, brewing, dairying, crop rotation, the heavy plow, weaving, dyeing, sailing, shipbuilding, copperworking, saltmaking, horsemanship, chariotry
and nine advanced techniques that build on these. Boats, sailing, shipbuilding and the water mill exist only on a terrain
map, coinage only with guilds on, and copperworking and saltmaking only with
mining on (see Mining, metallurgy and salt), the two horse crafts only with
horses on (see Horses and chariots), and steelworking only where iron starts out
worse than bronze (see Iron and steel).

Knowing a technique is the skill to make and use its products, not the thing
itself. The spear-thrower, bow, nets, grinding stone and sewn clothing must
each be built: a month's craft, some materials, and only then does holding one
do any good. Goods wear out and are replaced, so a tribe's craftsmen stay busy
for life. Parents build garments for their children. Cordage, smoking and
herbalism are skills without objects.

Food bonuses raise the share of the harvest a forager gets with their tools —
and nothing else: skill takes a bigger slice of what wild land yields, and may
leave less for later. Only controlled fire (below), farming and herding get more food
from the land itself.

| Technique | Needs | Effect of knowledge and, where needed, its product |
| --- | --- | --- |
| cordage | | +3% foraging effort (snares) |
| spear-thrower | | While held: +6% food, +10% combat power |
| bow | spear-thrower, cordage | While held: +8% food, +15% combat power |
| nets | cordage | While held: +8% food |
| grinding stone | | While held: +6% food |
| smoking and drying | | Stored food spoils more slowly the more of the tribe's adults know it, down to half the rate |
| herbal medicine | | If the sim, their partner or a parent knows it: childbirth risk x0.6, old-age risk x0.8 |
| sewn clothing | cordage | Food need x0.93 while a garment is held (woollens x0.89, see Herding) |
| controlled fire | | Burn a parcel: scorches its stocks, then faster regrowth and richer offers for 9 months (see below) |
| cultivation | grinding stone | The household can farm (see Farming) |
| animal husbandry | spear-thrower, cordage | The household can keep animals (see Herding) |
| granaries | cultivation | The household's grain spoils at 1% a month |
| writing | granaries | Those who know it can keep records, as scribes under a chief (see Writing and property). Only worked out in a chiefdom. Learned craft |
| shield | cordage | Heavy war gear (1.5 months free time, 0.5 food): +20% combat power while held |
| armor | sewn clothing | Heavy war gear (2.5 months free time, 0.9 food): +30% combat power while held |
| bronze weapon | grinding stone, smoking and drying | Heavy war gear (4.0 months free time, 1.5 food): +50% combat power while held, by anyone. Learned craft |
| fortifications | grinding stone | A camp palisade (4.0 work-months of free time at full, no extra food): +30% defending combat power while full; weathers 1% a month. Villages and towns can build higher (see Settlements) |
| sanitation | granaries | Those who know it give free time to their settlement's drains (see Settlements). Only worked out in a village or town |
| pottery | grinding stone, controlled fire | Potters make pots, in which 40% less spoils, as much as they hold (see Pits and pots) |
| irrigation | cultivation, granaries | Ditches can be dug to the fields (see Ditches and terraces). With `--no-earthworks`, a household's fields yield 10% more, and a dry year harms them only 40% as much, more in a long drought (see Disasters) |
| plow | cultivation, animal husbandry | A household with at least one head of cattle spends 0.15 of an adult's month on a growing plot instead of 0.25 |
| masonry | fortifications, granaries | Learned craft. A mason raises walls, monuments and drains 1.5x as fast, and so does everyone else in a tribe with a grown mason to direct them. With one among its adults, a tribe's walls, and the monuments on its land, decay half as fast; so do drains on its land or where its people camp |
| wheel | cordage, grinding stone | An adult who knows it can carry 4.5 months of food instead of 3. Losses on the way are halved: gifts to partners when the giver knows it, tribute and spoils when an adult of the carrying tribe does |
| calendar | writing, granaries | Learned craft. A household's fields yield 10% more (one grown keeper in the tribe serves every household); fresh rites bind a tribe 25% more if one of its adults knows it |
| physic | herbal medicine, writing | Learned craft. In a physician's care the danger of a sickness is x0.55 instead of x0.75, before the healer's skill. Physicians are chosen over other healers |
| ironworking | bronze weapon, controlled fire | Learned craft. Iron weapons, heavy war gear (5.0 months free time, 1.9 food): +75% combat power while held, by anyone. Those who know it craft and do heavy work 25% faster; with one grown ironworker in the tribe every household can clear 3 new plots a year instead of 2. With mining on, unless `--no-steel`, the weapons are cheaper but worse than bronze (see Iron and steel) |
| boats | | Crosses straits of 1 or 2 parcels once enough of the tribe knows it, and goes faster along rivers. Worked out only on a coast (3x as likely) or by a river (see Terrain, hex map and rivers) |
| water mill | wheel, grinding stone | Advanced, not a learned craft; 1.5x as likely to be worked out by someone camped on a river. A mill built on a riverbank saves field labour and adds grain (see Terrain, hex map and rivers) |
| coinage | | Coins to pay with. Worked out only in a tribe with a market and, where there are ages, with iron, sooner with writing, metalwork and silver or copper in hand (see Coinage, guilds and merchant houses) |
| brewing | cultivation, pottery | Beer from grain to spare, for taverns, feasts and trade (see Beer, taverns and credit). Worked out only by those with grain, soon after they have pots |
| dairying | animal husbandry | The household makes cheese of its milk (see Better farming). Worked out only by those with animals and granaries or pots |
| crop rotation | cultivation | The household changes crops and plants orchards (see Better farming). Worked out only by those with fields where someone knows irrigation or keeps a calendar, the sooner the more worn their soil |
| heavy plow | plow, ironworking | Learned craft. Households that plow with two head of cattle do better on heavy ground (see Better farming). Worked out only where people farm forests, steppe or river banks |
| weaving | cordage, sewn clothing | Woollens and linen, and bolts of cloth to sell (see Cloth). Worked out soonest by those with wool, then by those with fields |
| dyeing | weaving, pottery | Dyed cloth for people of standing (see Cloth). Worked out only by those with cloth to dye, twice as soon on a coast |
| sailing | boats, weaving | Boats with a sail (see Ships). Worked out only by those who camp by the sea |
| shipbuilding | sailing, wheel | Merchantmen and galleys (see Ships). Worked out only by the sea, among people who have sails and someone who works bronze |
| copperworking | grinding stone, controlled fire | Copper and tin can be mined, and silver. Copper weapons (`CopperWeapon`), heavy war gear (2.5 months free time, 0.9 food): +30% combat power while held, by anyone. Learned craft |
| saltmaking | controlled fire | Salt can be dug or panned; salted food keeps (see Mining, metallurgy and salt) |
| horsemanship | animal husbandry | The sim can ride, and use a chariot. Households catch wild horses and riders fight mounted (see Horses and chariots) |
| chariotry | horsemanship, wheel | Learned craft. Chariots (`Artifact::Chariot`), heavy war gear (6.0 months free time, 2.0 food), for those with a horse to draw them (see Horses and chariots) |
| steelworking | ironworking | Learned craft. Steel weapons (`SteelWeapon`), heavy war gear (3.0 months free time, 1.2 food): +75% combat power while held, by anyone (see Iron and steel) |

Metal weapons come in grades, and one of a better metal replaces any of a worse:
from the worst, copper, iron, bronze and steel, or copper, bronze and iron where
there is no steel (`steel::ladder`). Nobody gets the bonus of two, and someone who
holds a better metal, or can get it, no longer has a worse one made. With mining
on, each also takes ore and charcoal (see Mining, metallurgy and salt). Anyone can
wield a metal weapon, however little they know of smelting, but only someone who
knows the craft can forge one: for themself, or on commission, so a blade is
ordered only where there is a smith to turn to. Other gear still takes knowing
the craft to use, except a chariot, which takes knowing horsemanship.
In a household, one adult who knows irrigation, the plow, dairying or crop rotation is enough. For the
calendar, the heavy plow and clearing with iron, one grown master anywhere in the tribe is
enough (under `--no-castes`, one adult of the household). What knowing iron does for
clearing and for crafts holds only where nobody makes metal tools: with them, it
takes having some (see Metal tools).

Trade adds to three of these (see Trade, roads and markets). A **wheel** master
among those of a camp lets its porters carry 1.5 times as much and halves what
their sales lose on the way. A **potter** there cuts that loss by another 30%.
Where someone can **write**, or a tribe keeps records, people go further to
barter and deal with strangers.

### Learned crafts

Nine techniques are **learned**: writing, calendar, physic, copperworking,
bronze weapon, ironworking, steelworking, masonry and chariotry (`Tech::is_learned`). A few in each tribe master them,
and a war or a plague that kills those few takes the craft with it.

They are **not picked up casually**: neither adult-to-adult teaching nor parents
teaching children passes them on. They are handed down by **apprenticeship**:

- A tribe aims for as many masters as it has work for (`tech::caste_target`), and
  never more than its adults. That is always at least 2, a master and someone to
  follow them, so that one death doesn't end a craft:

  | craft | masters aimed for |
  | --- | --- |
  | writing | 2 + scribes + priests + titled plots / 50 + markets / 2, but at most 6% of its adults (rounded), or 2 if that is more |
  | copperworking, bronze weapon, ironworking, steelworking, chariotry | 2 + smiths |
  | masonry | 2 + villages and towns on its land |
  | physic | 2 + priests + adults / 80 |
  | calendar | 2 + priests + scribes |

  Divisions round down. Specialists count whoever employs them, unless they are
  bound, and a market is a camp of the tribe in a village or town, or on a good
  road (see Trade, roads and markets). So 200 adults with one scribe and no
  titles want 3 who can write.
- Everyone aged 12 or over who knows the craft counts, youths still learning
  included, as long as at least one grown master is left to teach.
- Each month each grown master who is not bound, and is fed (0.3 months of food
  in reserve, unless a scribe, priest or smith), may give a lesson: a 0.18
  chance while the tribe is short (0.3 if there is only one grown master). When
  it has just enough, a master of 40 or over still teaches, at 0.08, to leave a
  successor. All of these are multiplied by `0.75 + 0.5 × innovation`, the custom.
- The apprentice is taken from those of the tribe aged 12 or over, not bound, who
  have the prerequisites, and is the one who scores highest: `2.5 × rank + 2 ×
  intelligence / 100`, plus 3 for the master's own child, 1.5 for the elite (the
  chief, the chief's close kin, heads of networks), 3 for one who already lives
  by the trade (smiths for copper, bronze, ironworking, steel and masonry; scribes and priests
  for writing and the calendar; priests for physic), 1 for living in the chief's camp (writing and calendar only),
  and 0.5 under age 25 or 0.25 under 30.
- The lesson takes with a chance of `0.35 + 0.55 × intelligence / 100`. The
  master gains teaching prestige. Lessons draw their own random numbers, and the
  report counts them.

**Across borders** a learned craft goes only to someone who is of the other
tribe's elite, a scribe, priest or smith, or has intelligence 60 or more, and
only while that tribe has fewer than its target of masters.

**The few serve everyone**, so a tribe needs no mass literacy or metallurgy:

- anyone can wield a metal weapon a smith has made, or commission one;
- a single grown master of the calendar, ironworking or masonry serves the whole
  tribe: when to sow, iron axes for clearing (with `--no-metal-tools`), and directing
  the building;
- a chief whose records are below 0.5 takes on a scribe ahead of other hires (see
  Specialists);
- with `--no-specialists`, three literate adults keep records as well as anyone
  (see Writing and property).

`--no-castes` lifts all of this: the nine spread like any other technique, and the
tribe-wide service, the scribe priority and the three-writer rule go with it.
Metal weapons can still be wielded by anyone.

The **advanced techniques** (pottery to ironworking above) have an invention
roll of their own. Someone who tinkers makes one extra roll, on top of whatever
else they work on, for any of those whose prerequisites they know: each is as
likely as if it were picked from among them and the ordinary techniques the
tinkerer might be working on. Settlements raise only how often people tinker
(1.4x in a village, 2x in a town; see Settlements), not the odds of the roll.
Someone with none of the ordinary techniques left to work out spends the month
and its materials only if something comes of it. These rolls draw their own
random numbers, so a run is the same with and without them until someone invents
one. `--no-advanced-tech` leaves all eight out.

**Horsemanship and chariotry** are left out of the ordinary rolls and have their
own (see Horses and chariots), and so is **steelworking** (see Working it out).

**Controlled fire**: a knower with the month free may burn the nearest unfarmed,
unburned parcel of the tribe's land to their camp, giving up a quarter of the
month's foraging. The fire scorches what stands (plants to a quarter, small
game to half, big game driven to three quarters), then for 9 months the parcel
regrows faster — plants twice as fast, small game half again — big game wanders
in, and offers run up to 60% (plants), 40% (small game) and 20% (big game)
above their stocks, fading as the pulse expires. One burn in ten escapes to a
neighbouring parcel, destroying any fields there and half its palisade, and
souring relations if it is another tribe's. Fire needs wild food that runs out:
with `--no-depletion` it cannot be invented and never burns. `--no-fire` turns
it off on its own.

**Invention**: each month a well-fed adult (with at least 0.3 months of food in
reserve) may tinker, with a chance of `0.5 × (inventiveness / 100)² × zeal`,
where zeal is `0.5 + innovation`. Tinkering costs a quarter of the month's
foraging and 0.15 food from reserves. A tribe's innovation custom scales how
eagerly its people tinker, craft and get teaching occasions, and lets a hungry
tinkerer draw a month's materials from the network store. An innovation of 0 is
half-hearted; 1 makes tinkering and crafting one-and-a-half times as eager and
knowers' teaching occasions 50% more frequent. The network head sponsors
materials when the tribe's custom allows it and their store can pay; the
tinkerer's food debt is left alone. Whether valuing innovation pays is left for
the simulation to answer. It is aimed
at a random technique the sim doesn't know but could (its prerequisites known),
and succeeds with a chance of `0.000009 × ease × (mind / 50)²`, where mind is the
average of inventiveness and intelligence: inventiveness alone sets how often
someone tinkers, both together how often it comes to something. At ease 1,
inventiveness 50 and intelligence 50, about one in two hundred and thirty of those who tinkered
all their life get there. Four farming tribes come upon some two new things in
150 years, so inventions arrive over centuries rather than decades.
Animal husbandry, writing and sanitation each have their own roll, on top of the
others, and like the advanced techniques are thinned by the pool: the chance is
divided by the number of ordinary techniques the tinkerer might be working on
(undivided when none are left). Writing needs granaries and a tribe that is a
chiefdom (any tribe under `--no-specialists`); sanitation needs granaries and a
camp in a village or town. In a village or town people also tinker and teach
more often (see Settlements).
How easy a technique is roughly follows when people really came to it:

| Ease | Techniques |
| --- | --- |
| 5 | cordage |
| 4 | smoking and drying; controlled fire |
| 3 | herbal medicine; grinding stone; sewn clothing |
| 2 | spear-thrower; granaries |
| 1.5 | shield; nets; saltmaking |
| 1.2 | pottery; dairying; weaving |
| 1 | fortifications; bow; copperworking; horsemanship |
| 0.8 | sanitation (in a settlement only); irrigation; wheel; masonry; chariotry; sailing |
| 0.7 | writing (in a chiefdom only) |
| 0.6 | plow; calendar; physic; crop rotation; dyeing; shipbuilding |
| 0.5 | cultivation; animal husbandry; armor |
| 0.4 | ironworking; heavy plow |
| 0.3 | steelworking (where iron is worked only) |
| 0.15 | bronze weapon |

What a technique builds on has to come first, so granaries are late though they
are easy. Figures elsewhere in this document from long runs are from when
inventing was far more likely (up to some seventy times), so farming began far
sooner in them. An inventor gains prestige. The first person
to invent each technique, and their tribe, are recorded in the report.

**Crafting**: after tinkering, an adult with at least 0.3 months of food in
reserve who did not tinker that month may build one thing, with a chance of
`30% × zeal`. It costs the same 0.15 food in materials and quarter of the month's foraging.
The first choice is the first product in the order above that the sim knows but
does not hold. Failing that, a parent who knows clothing builds a garment for
the first child of theirs in the tribe who lacks one. Those who cannot make a
thing themselves may hire someone who can: a commissioner pays from their
store, the craftsman spends the month and takes a wage in food, and the good
goes to the commissioner's unclothed child, themselves, or a client who knows
the craft. A chariot is only asked for by or for someone with a horse to draw it,
and only built by someone who has one too. Patrons can thus arm and dress their households, and a skill pays
even before its own tools are made. Heavy war gear (shields, armor, metal
weapons and chariots) is not built in a single crafting month: it is worked on over months
of free time, either by the holder or on a patron's commission (see Enough). Metal
tools go the same way, but for those a smith makes (see Metal tools).
Goods wear out monthly: tools
have a 1/72 chance per unit, garments 1/36, shields, armor and chariots 1/120,
copper weapons 1/96, and bronze
and iron weapons 1/180, and are replaced as needed. Early iron and steel wear
otherwise (see Iron and steel).

**Teaching** depends on the knower's traits and who is asking. Each month a
knower has a `10% × zeal` chance of an occasion to teach, scaled up by
`1 + 3 × free_time` (unless `--no-war-prep`): half the time with a relative,
otherwise with anyone in the tribe. They are willing:

- with close kin: as far as they are generous or favour kin, whichever is more;
- with their own patron: as far as they are loyal;
- with others in their network: as far as they are generous;
- with anyone else in the tribe: `generosity × (1 - kin_preference)`.

Across borders, now and then a knower meets an adult of a neighbouring tribe
that isn't hostile, and teaches with a chance of `generosity × (1 -
kin_preference)`, higher for friends. Children pick things up from their
parents, more often the more the parent invests in them and the more free time
their parents have. A learner takes in one
technique per lesson, with a chance of `0.3 + 0.5 × intelligence / 100`. The
learned crafts are left out of these lessons (see Learned crafts).
A child has such a lesson in up to 15% of months, more with parents who have time, and so grows up
with some seven techniques if there are that many to learn. What the parents know mostly
lives on: about 9 in 10 adults know cordage. With a fifth as many lessons,
half did, and techniques that build on others, like the bow, died out within two
centuries even where everyone had known them.
Teaching anyone outside the family earns prestige, and teaching another tribe
warms relations.

Captives, spouses and refugees carry what they know to their new tribe. A
technique that nobody alive knows is lost, which happens to small bands.

### Ages

Every technique belongs to an age (`eras.rs`), and builds on nothing from a later one:

| Age | Known by | Techniques |
| --- | --- | --- |
| **Stone** | | cordage, spear-thrower, bow, nets, grinding stone, smoking and drying, herbal medicine, sewn clothing, controlled fire, boats |
| **Neolithic** | cultivation or animal husbandry | those, granaries, pottery, brewing, dairying, weaving, saltmaking, fortifications, shield, armor |
| **Copper** | copperworking | that, horsemanship, wheel, irrigation, plow, masonry, sanitation, writing, sailing |
| **Bronze** | bronze weapon | that, chariotry, calendar, physic, crop rotation, dyeing, shipbuilding |
| **Iron** | ironworking | that, coinage, steelworking, water mill, heavy plow |

Nobody works out anything of an age before their people know half of the one before it.
Most of it is enough: just at half new things come at a twentieth of the usual chance, and from
60% on unhindered, whatever they never came to. What counts is what the grown-ups of a
people know **between them**, and only what they could know: a people far from any water
isn't held back for want of boats, nor a world without war for want of shields. Outcasts
are held to the same.

**Neighbours** still teach each other, and so do scribes of the same order. But a people
needs a quarter of the age before to make anything of it, so bronze doesn't spread to
hunters. Whoever moves in brings along what they know, and a people is not of the Iron
Age for having taken in a smith.

How easy each technique is (above) is also multiplied by a pace of its own, from 0.0014 for the
bronze weapon to 20 for cultivation. The aim is for history to run at about five times the pace it did:
some 600 years from the first fields to copper, 300 more to bronze, 350 to 400 to iron, and
coins and steel 100 to 200 years after that. Most of what an age has to offer comes fairly
soon, and the metal the next one is known by takes the longest. **Coinage** is of the Iron Age
and waits until a people knows iron; it used to come in the Bronze Age, before there was any.

What someone works out also goes by the **size of the map**: √(300 / `--capacity`) times as much,
so half as much where there is room for four times as many people. Otherwise a wider map, with more
people to think of something, would run through the ages faster. It used to be 300 / `--capacity`, but a map with room
for nine times as many has only two to three times as many people in it for its first centuries. It goes by what the map can feed and
not by how many live there, so a people that grows still gets ahead, and one struck by a
plague falls behind.

**Long tried.** Who thinks of a thing is luck, and some peoples would wait for a thousand years. One that has lived in
an age for longer than is usual (900 years in the Stone Age, 600 in the Neolithic, 300 in the Copper Age and 375 in the Bronze Age, or half of that
with `--tech-pace 2`) comes to every new thing the sooner: twice as soon a third beyond the usual span, and at most five times. It goes by each
people's own past and not by the calendar, a daughter people keeps what its mother has tried, and it opens no age.

**Worlds that got stuck.** Full-size worlds (`--farming-tribes 4 --tech-pace 2`) could stay in the Neolithic for good: seed 5 had neither pots nor
copper after 400 years. Its peoples knew 6 of the 11 techniques of the Neolithic, which left them at 7% of the usual chance (80% was needed to be unhindered); each of
them thought of things at 0.44 of the usual rate for the size of the map; and only one in twelve lives on copper ore. So most of an age is enough now, the size of the map counts for less, copper is
worked out 2.5 times and bronze twice as easily (0.0035 and 0.0014, from 0.0014 and 0.0007). Years of the first copper, bronze and iron with `--tech-pace 2`:

| World | Copper | Bronze | Iron | Ran for |
|---|---|---|---|---|
| full size, seed 5 | 208 | 566 | – | 600 |
| full size, seed 7 | 373 | – | – | 600 |
| `--grid 8 --across 42 --capacity 135`, seed 1 | 84 | 220 | 293 | 656 |
| small (grid 6), seed 21 | 119 | 211 | 266 | 500 |
| small, seed 22 | 148 | 216 | – | 500 |
| small, seed 23 | 192 | 366 | – | 500 |
| small, seed 24 | 264 | – | – | 500 |

What follows was measured before that. Since the land fills up as it did (see How full the land gets), three worlds of full size
(`--grid 12 --across 64 --capacity 300`) had taken only 360, 444 and 743 years from the first fields to
iron, with coins before it. Now, with four farming peoples from the start:

| Seed | Fields to copper | Copper to bronze | Bronze to iron | Fields to iron | Iron to coins | Iron to steel |
|---|---|---|---|---|---|---|
| 1 | 562 | 21 | 375 | 958 | 127 | 113 |
| 2 | 477 | 307 | none in 916 | over 1,700 | | |
| 3 | 187 | 601 | 84 | 872 | none in 61 | 61 |

Each metal waits for one person to think of it, so luck and the lie of the ore make one world
several times as fast as another. Copper in seed 3 and bronze in seed 1 came far sooner than was likely.
Where everybody begins as a hunter, the first fields came between year 425 and 1774, in runs of two seeds
made while the paces were being set.

`--tech-pace 2` (`Config::tech_pace`) makes everything twice as likely to be worked out, for a history in fewer
years; it opens no age sooner. Learning from others goes on as fast as ever. Two smaller worlds
(`--grid 8 --across 42 --capacity 135 --farming-tribes 4`, seeds 1 and 2) came to iron around years 300 and 500 with it.
It is 1 unless set.

Without ages the first bronze came in year 29 on average, iron in year 83, and pottery only in 362;
worlds that began without farmers had iron before fields.

A people lives in the latest age it knows the mark of and has a quarter of the one before.
If its last smith dies it falls back. The annals tell when a people enters an age for the first time,
and who was first of all. The report has the year each age began, how long peoples
spent in each and how many live in it now; the CSV has `latest_era` and how many people live
in each age, and the live view shows a people's age and calls its polity accordingly (*band* in
the Stone Age, *tribe* in the Neolithic, *chiefdom* or *people* in the Copper Age, *realm* in
the Bronze Age, *state* or *empire* in the Iron Age, and by its form of rule where one holds).
`--no-tech-eras` turns all of it off: the same worlds as before there were ages.

**Writing waits for its age.** Writing, masonry, written law, the alphabet and clerks are worked out only by a
people that has reached the age they belong to (`eras::OWN_AGE`): copper for writing and masonry, bronze for
written law, iron for the alphabet and clerks. Their gates open on knowing most of the age before, while the
metal that names an age is slow on purpose, so writing used to come centuries before pottery and copper
(seed 1 with four farming tribes: writing in year 334, copper 437, written law 474). Others can still learn them
from a people that has them. `--no-late-letters` turns it off.

## Names

Every tribe speaks its own small generated language, drawn from one of nine
families. By default they are the tongues of the eastern Mediterranean long ago
(see The eastern Mediterranean). With `--no-levant` they are modelled loosely on
the sound of Eurasian language groups: Norse,
Slavic, Celtic, Finnic, Turkic, Iranian, Kartvelian, Basque and Greek. Each
family has its own consonants, vowels, syllable endings, and endings for men's,
women's and tribe names (Norse *-ulf*, *-hild*, *-ings*; Turkic *-temur*,
*-gul*, *-lar*; Slavic *-omir*, *-ava*, *-ichi*...). A language takes part of
its family's sounds and a few of its endings, so people of one tribe sound
alike. A band that splits off takes the language with it and a sound or two
drifts, so related tribes sound related and usually share a name ending. Only
people carry a language into another family (see Tongues). With `--no-tongues`,
about one daughter band in 12 (8%) instead shifts to a neighbouring family
(Norse to Finnic, Slavic to Turkic...), keeping some of its old sounds. The
report shows each tribe's family.

## The eastern Mediterranean

The island is something like Cyprus long ago (`levant.rs`, on by default). All
that is said here of peoples, gods and ways is a loose sketch.

**Tongues.** The nine families are Eteocypriot (the island's own), Luwian,
Hurrian, Canaanite, Amorite, Egyptian, Minoan, Mycenaean and Hattic, each with
sounds and name endings after what was written down of it (Luwian *-ziti*,
*-muwa*; Canaanite *-baal*, *-milkat*, tribes in *-im*; Egyptian *-hotep*,
*-mose*; Mycenaean *-eus*, *-andra*). They drift, shift and are taken up as
before.

**Lands beyond the sea.** The three realms are drawn from Kemet, Hatti, Keftiu,
Kaptara, Ahhiyawa, Ugarit, Gubla, Sidon, Mari, Yamhad, Qatna, Arzawa, Lukka,
Tarhuntassa, Mitanni, Kizzuwatna and Alalakh, each speaking its own tongue, no
two the same, and none spoken on the island at the start if that can be had.
Nobody over the sea speaks Eteocypriot, and the first of the founding peoples always does.
Tin comes from the east, so whoever sells it is Hurrian, Canaanite or Amorite. The fine things on board are what a land
was known for: gold, incense and glass from Kemet, amber and wine from Ahhiyawa, spices and jewelry from Mari.

**Ways.** Each tongue leans to two or three customs where something is known of
its speakers (Egyptians to honouring the dead, rank and taboo; Minoans to shared
work, cautious war and rich food...). A custom drawn at *v* becomes
*v* ± 0.6 *v*(1 − *v*): the mean over many peoples moves by 0.1, and every
value from 0 to 1 can still come out.

**Cults.** A faith is one of three or four old cults of its people's tongue (the
Great Goddess, the Horned God and the Ingot God; Baal, Astarte, Reshef and
Kothar; Teshub, Shaushka and Kumarbi; Osiris, Hathor and Ptah...). No god is
taken up twice while another of that tongue is free. When a founding people
takes one up, what it teaches counts for half beside their own customs on the two
things it has a view of, and three times in four it forbids what the cult is apt
to, so two peoples of one cult still differ. A faith that breaks away keeps the
god half the time ("the reformed cult of Baal") or takes another, and is
otherwise what the quarrel made of it. Where two would be called alike, the
people's name tells them apart, then whoever preached it ("the reformed cult of
Baal that San preached"), and where nobody is known to have, its number. Raiders who settle bring the cult of their land.
Faiths spread, split and are enforced as before (see Belief), people have several, and two cults may
become one (see Many gods). What each god is for, and the further gods each tongue has, is told in Pantheons.

Cults and leanings draw from `World::levant_rng` or not at all. `--no-levant`
gives the peoples of no particular place, the same worlds as before to the last
bit.

## Tongues

Everyone has a **mother tongue** (`Sim::tongue`), one of the nine families under
Names, and every tribe has a language of its own. Founders speak their tribe's.
Those a tribe conquers, captures or takes in bring theirs along, and until they
give it up they are a people within a people. The code is in `src/tongue.rs`.

The world also keeps how each family was last spoken by a people of its own
(`World::dialects`): at the founding, and when a tribe is conquered, dies out,
joins another or goes over to another tongue. A family spoken by the tribe at hand is
taken from that tribe. One that no people has left a record of is made up
afresh.

### Birth

A child of parents who speak alike, or with one parent known, takes that tongue.
Where the parents differ:

| Child of | Takes |
| --- | --- |
| a concubine and her owner | the father's, 75% |
| one parent who speaks the tribe's language and one who doesn't | the tribe's side, 70% |
| two parents who both speak other tongues | either, evenly |

A child who would grow up with a foreign tongue may be **raised in the
majority's** all the same, with a chance of
`0.25 × (1 - min(2.5 × share, 0.8))`, where share is that of the tribe's adults
who speak the child's tongue. It is 0.3 times that if the mother is bound, and
1.4 times that if the mother (or, without one, the father) holds the tribe's
faith. A child of another tongue than the tribe's is named in it.

### Giving a tongue up

Each month everyone born in a tribe who speaks otherwise may take up its tongue,
except the chief and priests. Outcasts in the wild keep theirs. The chance is
`0.25% × (1.25 - tradition/150)`, times each of these that holds:

| | |
| --- | --- |
| younger than 25 | 2 |
| holds the tribe's faith | 1.8 |
| holds another faith | 0.45, or between the two as far as they share its gods |
| among their own | `1 - min(2 × share, 0.8)` |
| a spouse, holder of a concubine or patron speaks the tribe's | 1.6 |
| a spouse or holder of a concubine speaks their own | 0.5 |
| bound | 0.4 |
| holds another faith than a chief who persecutes and minds it (see Belief) | 0.5 |

The share is of adults who speak as they do, in the tribe or in their own network
if it has at least 4 adults and the share there is higher; a child goes by their
mother's network. A shared faith is so a **bridge**: with it people come over
four times as fast as across a faith divide, and under a persecutor eight times.

A whole tribe sometimes **shifts** instead: if the chief speaks another tongue
than the tribe, and at least 15 adults are free and at least 65% of the free
adults speak the chief's, the tribe's language becomes that one.

### Foreign rule

Someone whose tongue is not the chief's (without a chief, the tribe's) gains
**grievance** each month of `0.03 × (0.5 + harshness)`. It is 1.6 times that if
their faith differs from the chief's, and halved if they share it. It is halved
again if a marriage ties them to the chief: they or the head of their network is
married to the chief, or the two networks are allied by marriage. Outcasts feel
none of it.

People also keep to their own kind:

| | |
| --- | --- |
| choosing a patron, or a rival network to defect to | 1.35 times the appeal if they speak alike |
| marrying within the tribe | a woman of another tongue is passed over with a chance of `0.25 × (0.5 + the pair's mean tradition / 100)` |
| who should lead | 0.25 more liking for a hopeful who speaks alike, 0.25 less otherwise |
| answering a claim to the seat | resistance 0.1 less if the claimant speaks alike, 0.2 more otherwise |
| being drawn to a captain | 1.4 times if they speak alike, 0.55 otherwise |
| captain or patron | the captain counts 1.5 times as much if only the captain speaks as they do |
| a captain taking the seat | 1.4 times as keen against a chief of another tongue, and 1.3 times that if of another faith |

### Breaking away

**Separatists.** A network head outside the ruling faction, with at least one
follower, grievance of 0.85 or more and another tongue than the chief's thinks of
leaving, unless they are bound, married to the chief or one of the chief's hired
fighters, or the tribe is a band of outcasts. Those of the same tongue
with grievance of 0.5 or more go along, if they head their own network or follow
someone who speaks otherwise. They leave if at least 4 adults would go and 4
stay, and most of those going (households included) speak the head's tongue,
with the usual chance for a faction split (see Leadership), but without needing
grievance above 1. Failing that, the network may still split off by itself in
the usual way.

**They leave with somebody they know** (`--no-known-leaders`). The others go along only with a head who camps where they do or next to it, and who has
as many behind them as they have themselves. Before, anybody with one follower could take everyone aggrieved of their speech out of every camp: one with 3 grown people behind them
led 2,298 out of 6,014. As each such head had a chance of it every month, peoples of 3,000 broke up this way 9 times in a century and those under 500 once in a thousand years.
In 16 histories of Italy (100 years, siege sense on in both) factions took 3,400 people out of the largest realms rather than 19,300. The largest people held 32% from year 51 on rather than 30%,
which may be chance: more rulers are turned out now by those who would have left, and take their own people along.

**Who goes along** (`--no-stay-home`, `social::going_along`). Whoever leaves a people, as the head of a faction, a ruler turned out, a claimant passed over or the head of
a camp that defies its judges, takes along those whose own patron goes and camps with them or next door, and those who follow these on the same terms. The others stay with their homes and
fields and look for another patron. Before, everybody under a leader left with them from every camp, and in a realm where most people come under a few great patrons any quarrel tore off a third:
one camp's defiance of a judge cost 4,244 people. In eight histories of Italy over 150 years (seeds 1 to 8; one was stopped in year 143) the largest people used to
grow to 39% of everybody by years 101 to 125 and fall back to 27% by the end. Now it goes on growing, to 45% in the last 25 years, and held more than half in 224 years rather than 111.

**Nobody simply leaves a large people** (`--no-breakaway-wars`, `src/breakaway.rs`; needs `civil_war`). Whoever would lead people out, as the head of a faction, a claimant passed over, a
ruler turned out, a captain, a family in a feud or the head of a defiant camp, has to reckon with the ruler. Among `n` grown people the ruler won't have it with a chance of `(n - 60) / (n + 90)`, less up to half of that for
the generous and mild, which counts for less the more would go and for nothing from a tenth of the people on. Then whoever leads them dares to fight, or doesn't, by the strength of both sides, how far the ruler's word carries to them, their
ambition and their grievance. Those who don't dare stay. Otherwise it is a civil war (see `civil`), in which all of them are one people until it is over. Sides meet less often, and the ruler brings
less to bear, the worse the ruler is heard where the rebels live. The ruler brings them back; they part, for want of a winner or because the rebel won and wanted no more; or the rebel takes the seat, with a chance of their ambition times the share
of everybody else who speaks as they do. A province that rises goes the same way, and leaves with its own land, name and customs. For five years after a civil war nobody else follows anybody out, but provinces may still rise.
Before, someone too weak to fight for the seat walked out with everyone who would rather have had them.
In 16 histories of Italy (seeds 1 to 16, up to 150 years) people left peoples of 200 grown and more at 3.5 in 1,000 a year rather than 6.8 (p 0.01), and in 15 more (seeds 17 to 31, 119 to 149 years) at 3.5 rather than 6.2 (p 0.03).
There were 13 peoples at the end rather than 19, and 12 rather than 15. The largest held 40% in the last 25 years rather than 36%, and 45% rather than 42%, either of which may be chance. Of the first 55 such wars rulers won 38, 10 ended in
parting and 6 with the rebel in the seat. Of all 31 histories 16 had a people of more than half of everybody. That was before three changes: provinces fight their wars in tired realms too (those had been settled in a day), distance takes from what a ruler
brings to a battle, and nobody is given a seat they don't want for want of anybody to defend it. With those, in 11 histories (seeds 1 to 11, up to years 93 to 116) people left at 2.1 in 1,000 a year rather than 3.7. Of 15 wars with provinces the
ruler won 12, 2 went home and one governor took the seat. Of 15 others the ruler won 7, 7 ended in parting and one with the rebel in the seat. Five of the 11 had a people of more than half of everybody, and three still did at the end.

**Wars of independence.** A captain with a war party (see Warbands) may rise
against a chief of another tongue, to lead their people out rather than take the
seat. It takes a tribe with at least two parcels, and a captain who is free to
leave as above, is in reach of the chief (in the same camp, or with the whole
tribe gathered) and either has grievance of 0.6 or more, or
follows the chief while holding another faith or living under harshness of 0.6 or
more. With them go the aggrieved of their tongue as above, and those of their
sworn who speak it and are aggrieved (0.5) or would put their captain before
their patron. At least 4 adults must go and 4 stay, and most of those going must
speak the captain's tongue. The monthly chance is 2% times `0.5 + grievance` (grievance at most 2),
times `0.5 + harshness`, times 1.5 against a chief of another faith, times their
side's strength over the chief's (at most 2). Risings come before coups and
challenges, at most one a month in a tribe, and `--no-challenges` or
`--no-warbands` stops them.

The captain leaves their patron and it is fought like any challenge. Winners
found a tribe of their own, with relations to the old one 0.6 lower. A beaten
captain who lives may be forgiven, by the usual chance after a failed challenge,
and is otherwise driven out. When one is forgiven, the captain and those who rose
with them go back to the patrons they had, or to the chief if they no longer can.

**Revivals.** A band that parts from a tribe speaks what most of its adults do.
If that is the old tribe's family, its language drifts a little within the
family. If not, it takes up its own, from `World::dialects`, so a conquered
people's language can come back generations after its last tribe fell. This
holds for splits, won wars of independence, freedmen who found a tribe after a
revolt, and outcasts who settle (those who split off in the wild keep the old
speech until then).

The report gives each tribe's minority tongues and totals who took up their
tribe's tongue, who left over theirs, the risings, the shifts and the revivals.
The CSV has `minority_share`, `mixed_tribes` (a tenth or more speak otherwise),
`assimilated` and `ethnic_splits` columns. Chance here is drawn from a stream of
its own (`World::tongue_rng`), apart from what is shared with the rest, such as
contests and splits. `--no-tongues` turns it all off: nobody has a mother tongue
of their own, everyone is named in their tribe's language, nothing above applies,
and a daughter band's speech drifts as under Names.

### Daughter tongues and regional churches

Peoples who share a tongue and live within reach of one another keep each
other's speech from wandering. Once a year each people with land is weighed
against the others of its tongue: how much it has to do with the nearest of them
is nothing if neither can reach the other, falls from full at 2.5 parcels
between their lands' centres to nothing at 6, and falls again with enmity, to
nothing at the worst relations. A year out of touch adds a year of drift; a year
in full touch takes two back. A people with nobody else of its tongue anywhere
is the whole of it and has nothing to drift from. After 300 years of drift its
speech may, at 6% a year, become a tongue of its own: the same family's sounds
with more of them changed than in any one band's drift, other name endings and
a name of its own. Everyone of the people who spoke the old tongue now speaks
the new one; those of the old tongue elsewhere keep theirs. From then on all of
Tongues above applies between the two, so a people that was one can come to
have minorities, grievances over foreign rule and wars of independence between
its branches. A daughter tongue is numbered past the families with the same
remainder (`names::root`), so whatever goes by family (cults, sounds, the
words a missionary has learned) goes by the family it came from.

Faiths drift the same way, faster: after 180 years apart from every other people
that holds its faith, a people may keep the faith its own way, but only where its
customs have come at least 0.2 from what the faith teaches on something. Then
its own priests hold those tenets halfway to the people's ways as the true
teaching, everyone of the faith among them goes over, and its monuments and
temples go with them: a regional church, a doctrinal branch of the parent faith
named the Rite of its people. Where `heresies` is on it is a rival of the parent
wherever the two meet, with all that follows: contested holy places, cooling
between neighbours, holy wars and rulers who take sides.

What #115 (`heresies`) already covered: devout dissenters breaking with their
own faith inside a tribe over a doctrine, branches competing for followers,
sites and rulers, and holy wars between rival branches. What it lacked was a
branch carried by a whole region rather than a party within one people, which
is what this adds.

The report has a `Speciation:` line, and the yearly CSV `tribal_tongues`,
`tribal_language_families`, `tribal_faiths`, `tongues_born` and
`regional_churches`. Rolls are on `World::speciation_rng`. `--no-speciation`
turns it off; it also needs `--no-tongues` off for tongues and `--no-belief` off
for churches.

Measured on a small world (`--grid 6 --across 32 --capacity 75 --tribes 2
--farming-tribes 2`, seed 1, 600 years), no tongue or church arose: no people
there lives more than about seven parcels from the others, so none drifts long
enough. Peoples with land spoke 1 tongue of 1 family at the end (2 at most) and
held 2 faiths (3 at most), as they do with it off, since a world where nothing
speciates runs exactly as without it. It is meant for full-size and larger maps,
where peoples can live out of each other's reach; those were not measured for
this change.

## A month

At the start of each year the weather changes. Then, for each tribe:

1. **Politics**: succession or claims for leadership if there is no chief,
   challenges if there is one; factions press their grievances or split off;
   heads decide what tribute to pay the chief; some adults reconsider their patron.
2. **Food**: fields are sown, tended or harvested, herds are looked after, everyone forages, the chief collects tribute, each network shares its
   food by its head's policy, the chief may feed the hungry, and the starving die.
3. **Deaths**: the dead are removed. Unborn children die with their mothers, and
   widowed partners grieve for 6 months.
4. **Reproduction**: partnered, fed, fertile women may conceive. The chance scales
   with how full a woman's reserves are, so births slow down when food is short,
   and is a fifth as high while she nurses a baby, for 2 years after a birth (less on grain, see Farming). A
   mother who loses her baby can soon conceive again.
   Pregnancy and nursing also slow a woman's **foraging**: from 1/6 less three
   months before the birth to half in the last month, then 20% less just after
   it, recovering over the 2 years of nursing. In late pregnancy and for 6
   months after a birth she **stays out of fights**: raids, defence, challenges
   and tournaments. Her followers still turn out, and if she is a boss under
   challenge, her strongest ally fights in her place.
5. **Mating**: single men, and married men whom custom allows another wife,
   approach single women they find attractive enough (see Marriage). A marriage
   across two factions allies their leaders.
6. **Aging**: everyone ages a month, births happen, and the old may die.
7. **Deaths** again.

Between politics and food people may **steal** or attack someone they resent, and
the accused are judged (see Crime). That comes before farm work, so a household sows with the grain it still has.

Each tribe's month also has a **technology** step after politics: tinkering,
invention, crafting, wear and teaching, so a month spent on a project shows in
the food gathered.

After politics the warbands drill, quarrel, recruit and form, and once the
tribes that split off have settled, they lose their dead and departed and find
new captains (see Warbands).

Then, between tribes: expansion and range shifts, raids, land fights and
conquest (then captains' raids and war chiefs' conquests), marriages across tribes, refugees, teaching across borders, new gift
partnerships, the hungry calling on their partners abroad, revenge across borders, and sickness. Factions that split off this month
settle, and tribes that died out are removed.

With trade, roads overgrow and fears fade at the very start of the month (see
Trade, roads and markets). Once factions that split off have settled, bandits
have their month, before tribes with nobody left are removed. After warbands and
the bound are sorted out come barter between camps, then settlements and
sickness, so that carriers can bring a sickness home. Gifts to partners,
tribute and slave sales are carried when they happen, past whatever bandits
are there then.

## Food

This is how foraging works when wild food never runs out (`--no-depletion`); with
depletion each source works the same way, with its own effort and ceiling (see Wild
food that runs out).

Food comes from the land, with diminishing returns. Each forager puts in
**effort**: intelligence, adjusted 0.85x to 1.15x by strength and dexterity
(hunting), times the bonuses of cordage and the tools they hold and know how to
use, less any time spent tinkering or crafting. An
average adult puts in several times what the land gives back per head. The
tribe's harvest approaches a **ceiling**: its territory (what its parcels feed
this year) times 0.85 food per unit of capacity, times the **season**. As
`ceiling × (1 - e^(-effort / ceiling))`, a small band is
limited by its effort and a big one by its land. The harvest is split in
proportion to effort: more skill means a bigger share, never more food for
the tribe.

The **seasons** swing the yield ±30% through the year. The lean season comes
up to 3 months earlier or later from region to region (as in different
rainfall zones), varying smoothly across the map. The lean months are
when reserves, stores and gift partners matter, and when most hunger and
starvation happen, so the population settles where the lean season allows.

Monthly need is base hunger times metabolism, which
ranges from 0.8 to 1.2 with strength and constitution: big, tough bodies cost
food. Children forage partially and infants not at all. Starvation accumulates
as food debt; above 2 to 4 months of food, depending on constitution, the sim dies.
Need also goes up where the climate doesn't suit someone, and for children in cold
country (see Warm and cold country). Heavy work is charged apart (next section).

Eating more than you need rebuilds reserves (down to -1). Anything beyond that
first repays your debts to your network, then goes into your **network's store**,
kept by its head. If you follow no one and lead no one, you keep your own. The
tribe has no store apart from these: the chief's store is the tribe's, and
tribute goes into it. Someone who joins a
network brings their food along. Stores spoil at `--spoilage` per month, half as
fast in a month the tribe has salt enough (see Mining, metallurgy and salt).

### Pits and pots

Food put by is in the store of whoever leads people, and grain in the granary of the
household that grew it. How it keeps depends on what it is kept in (`pits.rs`).

**Pits.** Someone with more than 2 months of food lying about (a month's food for one
person) digs a pit for it, at 6% of what it holds in work. A pit takes up to 24 and
somebody has up to 3. Sealed with clay it lets in no air: 80% less of what is in it
spoils, on top of whatever granaries, smoke and salt save. A few things can happen to it:

- it falls in, on average after 14 years;
- it fills with water in a year at least 15% better than usual, with up to 5% a month in
  the wettest, twice that by a river. Up to 90% of what was in it rots;
- a thief comes across it. What is underground can't be stolen by those who don't know
  where it is: 20% of strangers do, and 60% of those who live off it. Raiders find it 35%
  of the time, and otherwise carry off only what is above the ground.

A pit can't be moved. A camp that moves on leaves in its pits what it can't carry, which
makes it readier to go, and digs it out again if it comes back. Meanwhile it spoils
slowly, and if others camp there they find it with 6% a month.

**Pots.** Whoever knows pottery makes pots for 0.4 months of food a month, for their own
granary first and then for the store they live off, as long as there is food without a
place in either. In pots, 40% less spoils. 2.5% of them crack in a month, and a third
break whenever people move, so they are mostly for those who stay put. A potter can keep
up about 16 months of food's worth.

Pits keep about 3% as much food from spoiling as people eat. With `--no-pits` nobody
digs, and pottery cuts what spoils by 30% by who knows it, with no pots to fill or break.
Salt halves losses wherever it is had (see Salt).

### What bodies can do

**Heavy work takes food** (`physique.rs`). Need covers an ordinary month of
gathering, and everybody's is 2% lower than without this. On top of it, work takes
food out of people's reserves by the share of the month they give to it, as training
(0.12 a month) and tinkering, building and heavy gear (0.15) already do. Those are
not charged again.

| Work | Food for a whole month of it |
| --- | --- |
| gathering, small game | none |
| hunting big game | 0.05 |
| herds | 0.03 |
| fields | 0.10 |
| mines | 0.15 |
| palisades and walls | 0.15 |

This is about food. The time the same work takes is still lost to foraging, as
before.

**Endurance** goes from 0 to 100, and each effect is nothing at 50. From one end to
the other, people lose 1.25x to 0.75x as much time to walking, bring in 0.9x to 1.1x the big game, get 0.92x
to 1.08x as much done in a field, so they give it less time, and burn 1.2x to 0.8x as
much on heavy work. Fighters lose up to 4% of their strength for every step from
their camp to a battle, up to 6 steps: all of that at 0, none at 100. It does nothing
in a duel or a fight at home. The lean survive 5% less food debt, and those without
endurance 5% more.

**Thrift** makes bodies burn 1.04x to 0.96x as much, survive 0.9x to 1.1x the food
debt, conceive 1.1x to 0.9x as readily, and like it 1.5 °C cooler to 1.5 °C warmer.
In tests it goes up about 6 points in 200 years where food is short and doesn't keep,
and stays where it was where there is plenty.

Founders start with any amount of either. The CSV has `endurance` and `thrift`,
averaged over the living, and `work_food` so far. `--no-physique` turns it all off.

## Patronage and factions

**A tribe is a network.** Every adult heads the network of their own following,
even if it is only themself. A client's network is part of their patron's, an
independent head's is a faction of the tribe, and the tribe is the outermost
one, headed by the chief, with land, a language and relations with other tribes
on top. The same rules hold at every level: the head keeps the store, answers for
their people's grievances, can be challenged from below, and leaves everything
to their strongest client.

Every adult may follow a **patron**. A patron's clients, their clients' clients
and so on form a following; a sim with no patron heads a **faction**. Children
belong to a parent's network.

- **Choosing a patron**: each month, 10% of adults look around: their relatives
  and 4 acquaintances. They follow whoever is strongest, weighted by the patron's
  generosity, prestige, network store and how well their current clients are
  doing (hungry clients are a bad sign). A patron's appeal fades as they take on
  more clients. Relatives get a bonus scaled by the chooser's `kin_preference`.
  Loyalty makes sims stick with their current patron. Nobody follows someone
  weaker than themselves.
- **What flows down**: under merit, patrons share part of their surplus (set by
  generosity) with clients who are short, relatives first if they favour kin.
  Giving earns **prestige**.
- **What flows up**: clients pass part of their surplus (20%, scaled by loyalty)
  to their patron. Patrons gain when their clients do well.
- **Mutual store** (the Building & Loan): network members who are still short
  borrow from the store, up to 3 months of food times their credit (0 to 1). The
  leader, as keeper, draws freely. Repaying restores credit. Leaving the network
  in debt, or dying in debt, is a **default**: the network takes the loss and
  the debtor's credit is ruined. A leader who joins another network brings their
  store along; a network head's death leaves it to their strongest client, or to
  the tribe if they have none.
- **Prestige** comes from gifts to clients, and under pooled policies from putting
  in more than you take. It fades by 2% a month. A patron's prestige grows a
  little each month for every free client, up to a household's worth, and more
  for every specialist they keep (see Specialists).
- **Marriage alliances**: a marriage between two factions allies their leaders.
  Allies back each other in claims and challenges. An alliance lasts while both
  are still independent faction leaders.

A **lieutenant** is an adult who follows a patron and has at least 3 adults in
their own following, counting themselves. Lieutenants can be nested, and someone
counts in the following of every lieutenant above them. Each month the
simulation measures each lieutenant's size, strength, hunger and preferred
customs. **Grievance** (see Leadership) above 0.5 makes a lieutenant restless: each month they may
move, more readily when more restless and less loyal. An ambitious one may
break away as head of their own network; otherwise they look for a stronger,
better-fed, more generous, culturally closer rival network, counting kin, and
defect to the best one only if it scores above their current network. With no
better rival, they press their patron for food or for their group's customs.
Only the lieutenant's patron changes on a move, so their followers go with
them. An ambitious lieutenant may instead try to take over their patron, under
the same rules as a challenge to the chief (see Leadership). The report shows how many lieutenants
there are, the average size of their followings, how often they are restless,
the deepest network in levels, how many lieutenants defected or broke away and
how many followers moved with them, and how takeovers and failed challenges
ended.

## Leadership

A tribe **doesn't need a chief**, and only comes to have one once it has enough
put by (see Surplus and chiefdoms). Without one, each network feeds itself and
nobody collects tribute.

**Claims**: when a chiefdom has no chief, the strongest network with at least one
client claims the seat, or a captain whose warband is stronger still (see
Warbands). Its root needs no ambition or minimum share of the
tribe's strength. Every other faction leader then decides whether to resist:
ambition and grievance push towards resisting, while the claimant's prestige and
the tribe's cohesion push towards accepting. Allies by marriage never resist. Heads
who hold the tribe's faith resist less, by up to 0.3 times its devotion, if the
claimant is devout in it and it has a priest, and as much more if the claimant holds
another faith and the tribe's devotion is at least 0.45.

- If nobody resists, the claimant leads **by consent**.
- If some resist, the claimant first compares their side's expected strength
  with the resisters' combined strength. If it is not greater, they **back down**
  without a fight.
- A stronger claimant's coalition fights the **counter-coalition** of every
  resisting faction. The strongest resister duels the claimant, and both sides'
  allies add to their attack rolls. The claimant leads only **by force** of winning.

**Succession**: when a chief dies, their strongest eligible client inherits the
estate and network at once, and becomes the **seat heir**. With no eligible
client, leadership lapses. If the seat heir dies before confirmation, their own
heir takes the seat; with no heir, leadership lapses again.

Next month the tribe settles who leads, if the seat heir is alive, adult, unbound
and still a member. Besides the heir, the **hopefuls** are the dead chief's close
kin, every ambitious leader, from any network, every captain with a war
party (see Warbands) and every patrician head of a merchant house. Guild masters
have a voice as well, and a patrician may claim an empty seat (see Coinage,
guilds and merchant houses). Each head of a network and each
of their lieutenants has a favourite, and speaks for the adults who follow them
(a lieutenant's people aren't counted again for their head). The least backed
hopeful drops out and their backers turn to their next choice, until one is
left: the one with the **most backing** leads.

How much someone would like another to lead adds up:

| | |
| --- | --- |
| themselves | 0.5 + ambition, and nothing else |
| renown, generosity, looks | up to 0.4, 0.2 and 0.1 |
| close kin | 0.2, plus 0.4 × kin preference |
| their patron or one of their own people | 0.3 × loyalty |
| a network allied by marriage | 0.2 |
| wanting other customs | minus, as for grievance |
| a grudge | minus its weight, up to 1 |
| the dead chief's own favourite | 0.4 × loyalty, among the dead chief's people |
| what custom calls for | up to 0.5 |

Each free priest of the tribe's faith also has a say, and counts for up to 4 adults
at the tribe's most devout. On top of all the above they like a hopeful of that
faith by `1.5 × (devotion - 0.3)`, and one of another faith 0.9 less. Speech
counts too, here and in claims, and a people under a chief of another tongue may
leave or rise (see Tongues).

Custom (`--election`) speaks for the strongest (`tournament`), the oldest
(`elder`), the last chief's eldest child and less for the others (`hereditary`),
or nobody (`vote`). A winner from the dead chief's network takes it over; one
from another takes only the seat, and the heir keeps the network.

`--no-breakups` turns off all of this, walking out over a new chief (see below)
and the effect of size on cohesion. Then custom alone decides: the other
candidates are ambitious, unbound members of the heir's network, and the choice
cannot fail.

| Custom | Successor |
| --- | --- |
| `tournament` | The candidates fight a single-elimination bracket |
| `elder` | The oldest candidate |
| `vote` | Network members vote. Clients vote for their nearest standing patron; others weigh attractiveness, generosity, prestige and kinship |
| `hereditary` | The last chief's eldest living adult unbound child in the tribe, otherwise the seat heir directly |

If custom chooses someone other than the seat heir, that person takes the
heir's place in the network. The store, clients and alliances move, and the seat
heir follows them. A hereditary child from another network becomes independent
and keeps their own clients.

**Challenges**: everyone has one boss. A client's is their patron; an independent
head's is the chief. The same rules hold at every level: someone in the middle of
a network must beat their own patron before they can reach for the chief's seat.
Each month a sample of 12 ambitious adults size up their boss, and at most one
per tribe tries to take the boss's place. The chance grows with ambition,
grievance, and how strong their side is compared with
the boss's; a client is held back by loyalty. Physical condition peaks from 17
to 35 and then declines, so old bosses are vulnerable.

If the boss's own people are hungry and the challenger has more prestige, the
challenger may be **accepted without a fight**. Otherwise it comes to a contest.

Both sides rally:
- **Followers** turn out through their patron chains: each client joins if their
  own patron did, with a chance equal to their loyalty.
- **Brotherhood**: a rebel's co-clients may side with them over their patron (at
  half their loyalty), bringing their own followings.
- **Allies by marriage** turn out 70% of the time.
- **Relatives** join by loyalty and kin preference. Sims related to both sides stay out.
- **Warbands** turn out for their captain, even those who follow someone on the
  other side (see Warbands).

Every join chance is scaled 0.5x to 1.5x by the tribe's cohesion. Allies add +1
to their leader's attack rolls per ~150 combat power, and the sitting chief gets
+2 for incumbency. The loser has a 20% chance of dying, and each ally on the losing
side 5%. Only a side led by the head of a network can call on marriage allies.

**Winning**: a client who wins takes the boss's place in the network: the old
boss (if alive) and their other clients follow the winner, and at the head of a
network the store and marriage alliances move too. It is the same network, so
nobody defaults on debts. If the boss was the chief, the seat comes with it. A
rival head from outside takes only the seat, and the old chief keeps their own
people, as does someone who follows another. Someone nobody follows or is sworn
to can **depose** the chief but not lead: the seat is left empty to be claimed.
A captain may also go straight for the chief, whoever they follow (see
Warbands).

**Losing**: a surviving challenger may be forgiven: by the boss's generosity,
more readily for close kin, and surely if the boss died. They stay where they
are, lose half their prestige and their grievance clears. Otherwise they are thrown
out with the rebel clients who sided with them. From a network they go
independent, keeping their followers and defaulting on debts. A chief drives
them out of the tribe: if at least 4 adults would leave and at least 4 stay,
they found a new tribe with their households, living by the customs its adults
want. If too few, they only leave the chief's network, if they were in it.

Once anyone's place has changed, the tribe's political month is over.

A dead network head's estate no longer dissolves. The strongest client inherits
the store, the goods, the clients (captives included) and the marriage alliances,
and the network goes on. This includes a chief, whose heir then awaits the
tribe's confirmation. Anyone else's food and goods pass to their eldest adult
child, partner, or patron; when no one is left, the food goes to the chief and
the goods are buried with them.

A restless lieutenant who stays may press their patron for food or for the
customs their people want. Leverage is the group's strength against the rest of
the patron's following, and only one lieutenant per network may press in a month.
A generous patron, or close kin, gives in: doling their own store to the hungry
as a gift, or taking up the group's views. One who will not give in buys off a
lieutenant strong enough to be dangerous, with up to a month's board, or refuses
and angers them.

**Grievance**: everyone holds whoever is above them to account: a client their
network, an independent head the chief's rule. Each month a person's grievance
fades by 10% and grows by the mean hunger of their following (themselves
included), by how far their people's preferred customs are from the ones they
live under, beyond tolerance, and, for independent heads, by 0.3 times the share of
what their hearth brought in last month that the chief took without giving it back, times what each of them eats. (That is as
much as before for those who bring in just what they eat. With `--no-fair-tribute` it goes by how much food was taken, so that the
same share angers people the more the better their harvest: it made up 65% of what independent heads in Italy held against their rulers. In four histories of Italy, `--start italy --years 100`, seeds 1
to 4, without it and with it, factions left peoples of 400 or more 63 and 25 times, 1,058 of 2,771 and 375 of 3,340 heads of theirs counted
at year's end were aggrieved enough to go, and 79 and 60 peoples were left at the end. The largest realm held 21% and 22% of the people from year 51 on, and rulers were turned out by most of
theirs 57 and 59 times, so it made neither larger realms nor safer rulers that four seeds could show.) The
hungry, and those who pay, also resent how much better off the one above them is
(see Rank). The chief answers to no one. The conquered start with
a grievance of 1. It is one scale at every level: it drives challenges, makes
lieutenants restless and turns networks against the chief.

An aggrieved network outside the ruling one **presses** the chief to share, and
if strong enough wins a 2-year concession (equal sharing). One too weak to press
or fight may **split off** as a new tribe, taking its households and its own
store. Without a chief, networks measure themselves against the strongest other.

**A new chief** has to be followed. The month after someone new takes the seat, by
succession, claim or challenge, every leader and passed-over hopeful weighs them
against their own favourite (a deposed chief counts among the hopefuls). The
chance to walk out is

    (1 - cohesion)² × (1.5 - loyalty) × (0.5 + ambition) × (liking for favourite - liking for chief)

Those who go gather behind the favourite with the most backing among them, or
else the strongest of them. Then word goes round: anyone else, whichever network
they are in, the chief's own included, may come along if they would rather have
that leader than the new chief, the more so if aggrieved, and brings whoever
follows them. They found a new tribe if at least 12 adults (about 30 people) go
and as many stay; otherwise they put up with it.

**Cohesion** (Ibn Khaldun's asabiyyah) is not set or nudged directly. Each month
it is measured, from 0 to 1, from the tribe's own makeup:

- 35%: **kin density**, how many adult relatives (parents, children, siblings,
  partner) each adult has in the tribe, counting up to 4;
- 35%: **integration**, the share of adults in the largest bloc of networks
  joined by marriage alliances;
- 30%: the members' mean **loyalty** gene;
- minus 30% for **discord**, the mean grievance of the networks people belong to.

Nobody can know everyone in a big tribe, so past 60 adults (about 150 people)
the whole is multiplied by `sqrt(60 / adults)`: a tribe four times that size has
half the cohesion. Monuments raise that 60, and faith adds a little on top (see
Belief).

Cohesion scales every loyalty roll (0.5x to 1.5x), how many turn out to defend
the tribe, how hard it is for a faction to split, and how readily a leader is
accepted. Small, kin-dense, intermarried bands score high; large tribes full of
strangers and aggrieved factions score low. Any link with hardship or success
has to come out of the simulation itself.

### Surplus and chiefdoms

A chief needs something to be chief of. Each month the simulation takes the food
and grain put by per living member of the tribe, and folds it into an average
over about a year (the latest month counting for 1/12). When that reaches **2.0
months** of food a tribe with land becomes a chiefdom, and claims, succession,
tribute and relief work as described here. A tribe that splits off takes the
average with it, but has yet to become a chiefdom itself.

A living chief doesn't lose the seat just because the average dips **below 1.4**.
What happens then depends on how firm their hold is. A chiefdom is
**entrenched** if the chief's rank is at least 0.5, or anyone in the tribe holds
a field on its land or keeps animals. An entrenched chief stays, and famine
reaches them through lost retainers, falling tribute and rising grievance. A
mobile band with a chief of low rank, and no fields or herds, drifts away only
after **24 lean months in a row** (two years) below 1.4. One month at 1.4 or more,
or one in which the chiefdom is entrenched, starts the count again.

An empty seat is different: if it is empty while the average is below 1.4, the
chiefdom lapses at once and nobody takes the seat. Outcast bands, having no land,
never become chiefdoms, and a chiefdom that is driven out lapses.

Without a chiefdom there is no seat: nobody claims it, and someone who beats
another in a fight takes no chieftaincy with them. When a chiefdom lapses, the
reign ends, the last chief and any heir to the seat or concession are forgotten
(whoever leads next takes over from nobody), tribute stops, and the tribe goes by
`merit` until it next has a chief. The networks stay as they were, each with its
head, and the old chief goes on as one of them, keeping whomever they can still
feed.

### Rank

Power and wealth held for long turn into **rank**, from 0 to 1. Each month a
chief of a chiefdom closes 1/60 of the gap to 1, and the head of a wealthy
network 1/60 of the gap to 0.6. A network is wealthy when it has more than one
member, its head is grown, and its food per person is at least 1.5 times what the
person in the middle of the tribe has in theirs, and at least 2 months' worth.

Whatever an adult's rank is above what their position can now bring (0 for those
who hold neither) fades by 1/240 of the excess a month. So it outlasts the seat or
the fortune by years, but not for ever, and an ex-chief who still heads a wealthy
network fades towards 0.6. Leading a warband also brings rank within reach (see
Warbands).

A child is born with 0.7 times the rank of whichever parent has more. Rank adds up
to 10 points to a man's standing when it comes to wives, and makes anyone up to
a quarter more attractive as a patron.

It also sours. Every month the gap between a network's head and the one above
them (their patron, or else the chief) adds to their grievance:

    0.1 × (hunger + what was taken from them) × gap

where the gap is how much more food the one above has,
`(theirs - ours) / (theirs + ours + 5)`, plus how much higher their rank is,
neither counting if it is below nothing. The food is compared per person in the
network each of them keeps, or for someone who keeps none, what is their own.
Hunger is that of the head's following. What was taken is a patron's dues or the
chief's tribute, beyond what came back. The fed who pay nothing don't mind. This
is the same grievance as any other, so it feeds the same pressing, challenges and
splits.

### Specialists

A chief, or the head of a wealthy network, can take people on who find no food of
their own: **smiths**, **standing fighters**, among the devout **priests**
(see Belief) and, in a chiefdom, **scribes** (see Writing and property). Each is paid **1.15 months** of
food a month (what an adult eats, and the upkeep of their tools or training), or,
if more, what they need to eat plus the 0.12 that a full month's training costs,
so that big fighters don't starve. The pay comes from their employer's store, or
failing that their grain. It is handed over before anyone shares, gets relief or
borrows, and they get from their network only what it leaves them short of, so
nobody is fed twice. The employer's people count the wages among what they have
to bring in. An employer with coin may add a little of it, and a retained smith
pays guild dues and stops work when the guild strikes (see Coinage, guilds and
merchant houses). A specialist leaves fields and herds to the rest of the household,
and drops whatever they were making for themselves.

Each month an employer who can afford one more has a 1 in 4 chance of taking
someone on:

| | chief | other wealthy head |
| --- | --- | --- |
| most specialists | 5 | 1 |
| food put by, per specialist counting the new one | 6 | 12 |

A chief also needs their own network to have 2 months of food per person, and a
tribe takes on at most one specialist for every 8 adults, and one more for each
town it holds (see Settlements). The employer picks
from those who camp with them: a smith first, if they have none, being the best
hand at crafts who knows how to make something; then a priest, if they have none
and the tribe's devotion is at least 0.3, being whoever of the tribe's faith is
most given to it; then a scribe, if they have none and the tribe is a chiefdom,
being whoever can write and is best suited to it (the mean of intelligence,
tradition and loyalty), with no paid work still to finish; and otherwise the
strongest person custom lets fight. A tribe
with devotion of 0.6 or more looks for a priest before a smith. Anyone not going hungry is picked before someone who
is. Nobody is taken who is chief, leads a gang, has specialists of their own, is
sitting out of fights, is the only parent of small children, or, as a fighter,
still has paid work to finish. A warband's captain is never taken on, and keeps
fighters of their own first (see Warbands). Unless `--no-castes`, a chief who
already has a specialist but no scribe, and whose records are below 0.5, takes a
scribe next if one is to be had, ahead of a smith, priest or fighter.

One smith, priest or scribe is enough for almost anyone. Only a chief of a
chiefdom takes on a **second priest or scribe**, never a third, and only with 9
months of food put by per specialist, counting the new one, and work for them:

- a second priest: 2 finished monuments on the tribe's land, or 100 adults of
  its faith;
- a second scribe: 80 plots worked by its people, titled or not, or 100 adults
  and records of at least 0.5.

They come after the first of each kind and before fighters beyond those a
captain wants, a priest before a scribe. The same goes for one from abroad.

An employer whose store and grain fall below **2.5 months** per specialist lets
them go one at a time: a second scribe or priest first, then fighters, the weakest before the rest, then a priest,
then a scribe, then a smith, though a tribe with devotion of 0.6 or more keeps its priest to the
last. So a bad season can empty the chief's household of them at once. A priest is
also let go when the tribe's devotion falls below 0.2, and a scribe when the
tribe is no longer a chiefdom. A specialist is also
released if either of the two dies, is taken captive or leaves the tribe, or if
the specialist becomes chief. Whoever is released goes back to finding their own
food (farming, herding or foraging, as their tribe does), as good at it as they
were, unless they find a place abroad.

**Seeking service abroad**: a specialist let go for want of food, or through the
loss of their employer, may look for work next door that same month. They must
still be free to be hired and past the 5 years a move ties them down for, and no
one in their household (their spouses and children) may be married to the chief,
or, apart from themselves, be a specialist, employ one or lead a gang. They try
the neighbouring tribes that hold land and are not hostile (relation -0.1 or
better), richest first, asking in each the eligible employer with the most food.
That employer needs room and surplus by the same rules as for their own people.
A smith must know how to make something and won't be taken where the employer
already has one, and a fighter must be allowed to fight by the host's custom.
A scribe needs a host that is a chiefdom and an employer without one already, or
with use for a second, and takes their literacy with them, as anyone who moves takes what they know.
The chance of being accepted starts at 40%, plus up to 30% for the employer's
openness to strangers, up to 20% for the newcomer's skill (for a scribe, how
suited they are), and 30% for a smith
who brings a craft nobody in the host tribe knows, or a scribe where nobody can write. A priest asks only where
people care for rites, tribes of their own faith first and then the most devout,
and is 25 points likelier to be taken on there, or 25 less likely under another
faith, judged by their devotion and rank rather than skill.

Whoever is taken on moves their household over and enters service at once. Their
fields stay with heirs at home, and their herds come along.

- A **smith** works all month at the craft. They make up to 3 light things a
  month, tools and clothes, and work on shields, armor and bronze weapons with
  the time left over, as long as they aren't hungry. They learn by as much of
  this as they do, and with few orders still keep their hand in for at least a
  quarter of their time. They serve their employer and those below them, and a
  chief's smith serves the whole tribe. Whoever orders pays for the materials
  only, the smith being fed already.
- A **standing fighter** trains all month, needing nothing extra put by as long
  as they aren't hungry. They always turn out: for their employer whenever the
  employer is in a claim or challenge, for their tribe in war, whether attacking
  or defending, and when a levy is called. In claims and challenges they don't
  also turn out for a patron.
- A **priest** leads rites and directs work on monuments (see Belief), and gives
  most of their free time to them. They make no gear or walls and never train.
  They keep their faith whoever rules, preaching it if it is another, and grow in
  rank towards 0.4. They join no war party, don't turn out to defend the tribe
  and are not called up in a tributary's levy (`specialists::goes_to_war`),
  though at home they still take sides in claims and challenges.
- A **scribe** keeps the records (see Writing and property). Like a priest they
  make no gear or walls and never train, and they build no monuments. Like a
  smith they turn out to fight as anyone does, with no duty beyond that. They grow
  in rank towards 0.4.

**Court prestige**: a large and learned court is something to be seen with. Each
month every specialist adds to their employer's prestige, which fades by 2% a
month like any other (see Patronage and factions):

| | a month | in the long run |
| --- | --- | --- |
| priest | 0.18 | 9 |
| scribe | 0.15 | 7.5 |
| smith | 0.10 | 5 |
| fighter | 0.06 | 3 |

The report's line on specialists gives the total.

`--no-specialists` turns off surplus chiefdoms, rank, specialists and the prestige
of keeping them: a chief needs no surplus, nobody has rank, and everyone finds their own food. The most
devout then lead rites and monuments in their spare time, and those who can write
keep the records between them.

## What war leaves behind

**War ravages** (`war_ravages`, `--no-war-ravages`). A marching host eats a little more the farther it goes. Its own stores, hearths and leader feed it first. Hungry marchers cut ripe crops or take a little from accessible stores on the way. Even friendly people begrudge them what they take. The bitter and fierce are more likely to trample the fields. A leader who means to keep the land has more reason to leave the crops standing, and raiders who stop to burn the fields can carry away less. If the enemy leaves in time for the second sowing month, a household can sow the plots it was kept from. The levy still leaves its own fields short of hands.

Hunger over several months and a poor diet make sickness easier to catch, and the weak sometimes stay ill an extra month. Those who were already ill stay behind at muster. The marchers can catch a strain from their home camp, on the road, or at the camp they attack. Where there are no camps, the marchers meet their own people at muster and the people they attack when they arrive. They can pass it to the other side and carry it home. At a siege the host fouls the ground outside the walls, and time, crowding and hunger can breed a fever that passes between both sides. Deaths follow the outbreak even when the fever spreads beyond the siege. Refugees, exiles, households fleeing hunger and bands seeking a home can pass a strain to their hosts. Leaders who have had their fill of war are less willing to start another, and generous commanders with little to eat are readier to accept payment or lift a siege. Hungry and sick households may blame the chief who began or lost the war if that chief still rules.

The report and yearly CSV count the campaign and its next 24 months. An ongoing siege takes precedence, then the most recent campaign. Each person-month follows the people someone belongs to at the time, including when a conquered people is absorbed. People who sail away before the census count once for their final month if they were in a campaign or its aftermath. Battle deaths follow the side the fighter actually fought on, including battles for settlements with adventurers, bandits and overseas raiders. Peoples who send allies or tributaries into the fight share the aftermath with their side. Incidental violence, road ambushes, internal mutinies and massacres fall outside these battle totals. The battle rate uses all months on a side. The post-war hunger and sickness rates use the 24 months following the raid, fight for land, or end of the siege. Hunger and sickness during the campaign and siege have separate counts. A plot can be wasted or lose a sowing more than once. When enough of one people die in battle, then of hunger and sickness, the chronicle tells it once for that war and names the people who suffered those losses.

In seed 7 through year 300 (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2 --tech-pace 2`), there were 1,305 people at the end with ravages off and 1,105 with them on. Wasted plots went from 0 to 140 and lost sowings from 0 to 38. With ravages on, armies drew 104.5 months of food. No campaign transmission, spread at a siege, refugee transmission or camp-fever outbreak was recorded in this seed. The off figures come from the original matched run's temporary observer. The on figures come from the rerun with the corrected campaign outcomes and casualty accounting, including final person-months for overseas departures.

| People | Battle off → on | Hunger off → on | Sickness off → on |
|---|---:|---:|---:|
| Attackers | 104 (1.73) → 36 (1.23) | 389 (7.33) → 156 (5.62) | 1,188 (22.40) → 659 (23.74) |
| Defenders | 95 (4.89) → 53 (7.71) | 793 (45.56) → 611 (94.65) | 409 (23.50) → 142 (22.00) |
| At peace | 0 (0.00) → 0 (0.00) | 2,672 (20.02) → 2,640 (17.52) | 3,423 (25.65) → 3,754 (24.92) |

Rates in parentheses are per 1,000 person-years. The 24-month windows contributed 636,560 → 333,129 attacker person-months and 208,866 → 77,468 defender person-months. Peoples at peace contributed 1,601,462 → 1,807,706 person-months. These are outcomes of one seed.

> The war with the Nawiti cost the Nasiti 4 in battle, and enemies laid their fields waste. Hunger took 7 more afterwards, and sickness took 2

## Who a chief can call to war

With `war_scale`, a large people with writing, records and a settled form of
rule can keep fighters beyond the chief's five ordinary places. Coinage and
bureaucracy give the chief more places on the rolls. These places are for
fighters only. The chief still has to feed and pay them like other
retainers, and lets fighters go before the other crafts when the stores run
low. Metallurgy, cavalry and written rolls let a warband grow from twelve
to at most thirty-two. A populous, organized people can sustain more bands
and more sworn fighters.

Records, a formal government, bureaucracy, roads and coinage raise turnout
on a levy by up to thirty points. An organized chief can call a few people
outside their following on a raid. A summons from a well-organized overlord
also brings more of the tributary's own fighters. The march is reckoned by
who can turn out away from home. The dead at home give courage to those
defending their ground. The host that actually comes has to eat on the road
and before the walls when war ravages are on.

In battle, the best weapon each opponent carries sets their share of the
danger. Copper cuts more deeply than wood and stone, then bronze or the
composite bow, then iron, then steel. The winners' mounted vanguard can catch
those who run. A press of 120 or more raises the risk by up to 30%. A shield
and the best armor a fighter owns protect them together. Someone summoned
through two obligations takes one place in the host. Even in a rout, one fight
gives no one more than a 45% chance of dying. The report and yearly CSV
count battles with two sides, the mean and largest side, the mean lethality
multiplier across the fighters exposed, the dead and the most fighters
retained by a single chief. `--no-war-scale` restores the former rules.

Two matched starts on the small map (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2 --tech-pace 2`). Each column compares war scale off → on at the same year. Battle figures count each person once per battle.

The last column repeats the Iron pair with identical barter settlement in both
runs. An observer enabled the same bounded rounding correction in both, without
changing the CLI's off rules. The correction was used four times with war scale
off and once with it on. The largest adjustment was 0.0000038 coin. The
controlled on run matched the normal on run. The controlled off run diverged
from the normal off run.

| Measure | Stone start, seed 19, year 120 | Iron start, seed 7, year 90 | Iron, same settlement |
|---|---:|---:|---:|
| Battles | 50 → 48 | 85 → 71 | 83 → 71 |
| Mean fighters per side | 7.52 → 7.10 | 16.05 → 11.94 | 14.90 → 11.94 |
| Largest host | 47 → 47 | 101 → 72 | 101 → 72 |
| Peak royal fighters | 3 → 3 | 3 → 4 | 3 → 4 |
| Largest warband | 12 → 12 | 12 → 23 | 12 → 23 |
| Battle deaths | 20 → 18 | 138 → 156 | 132 → 156 |
| Deaths per battle participant | 2.66% → 2.64% | 5.06% → 9.20% | 5.34% → 9.20% |
| Final population | 375 → 388 | 1,798 → 1,108 | 1,565 → 1,108 |
| Births | 1,126 → 1,121 | 5,336 → 3,217 | 5,288 → 3,217 |
| Specialist food wages | 11,948 → 11,868 | 17,157 → 22,098 | 17,490 → 22,098 |
| Missed farm months | 87 → 59 | 794 → 1,549 | 629 → 1,549 |
| Campaign rations, months of food | 20.4 → 16.1 | 156.1 → 305.2 | 145.3 → 305.2 |

| Battle type | Stone | Iron | Iron, same settlement |
|---|---:|---:|---:|
| Raids | 7 → 7 | 17 → 7 | 13 → 7 |
| Fights for land | 3 → 2 | 3 → 5 | 3 → 5 |
| Conquests | 0 → 0 | 0 → 0 | 0 → 0 |
| Storms / sallies | 0 → 0 / 0 → 0 | 0 → 2 / 1 → 0 | 0 → 2 / 1 → 0 |
| Road ambushes | 22 → 20 | 45 → 41 | 47 → 41 |
| Fights with bandits / villages defending against bandits | 18 → 19 / 0 → 0 | 18 → 16 / 1 → 0 | 18 → 16 / 1 → 0 |

The Iron start had smaller field armies and fewer births with war scale on. The
battle death rate, food paid to specialists and farm time missed by levies rose.
Total deaths changed from 793 to 776 in the Stone start, from 3,759 to 2,254 in
the ordinary Iron pair and from 3,898 to 2,254 with the same barter settlement.
These are outcomes of one seed. (The report leaves out `Departed` deaths.)

| Cause of death | Stone off → on | Iron off → on | Iron, same settlement |
|---|---:|---:|---:|
| Starvation, adult / child | 51 → 48 / 87 → 73 | 84 → 56 / 304 → 329 | 211 → 56 / 410 → 329 |
| Mother's death before birth / childbirth | 16 → 16 / 16 → 16 | 88 → 45 / 97 → 42 | 79 → 45 / 98 → 42 |
| Old age | 43 → 42 | 122 → 74 | 125 → 74 |
| Leadership challenges / punishment | 14 → 13 / 16 → 15 | 41 → 28 / 233 → 106 | 39 → 28 / 225 → 106 |
| Raids and wars / killed after defeat | 98 → 96 / 0 → 0 | 538 → 493 / 50 → 7 | 514 → 493 / 52 → 7 |
| Grudges / murder | 27 → 24 / 17 → 17 | 91 → 76 / 109 → 46 | 101 → 76 / 92 → 46 |
| Poor food | 78 → 82 | 356 → 176 | 347 → 176 |
| Everyday sickness / epidemics | 317 → 320 / 0 → 0 | 1,465 → 743 / 49 → 14 | 1,455 → 743 / 49 → 14 |
| Mine accidents / disasters | 3 → 3 / 10 → 11 | 51 → 11 / 81 → 8 | 50 → 11 / 51 → 8 |
| Drowned / departed | 0 → 0 / 0 → 0 | 0 → 0 / 0 → 0 | 0 → 0 / 0 → 0 |

## Warbands

Patrons win followers with food and bosses with fear. A **captain** wins them by
being good at fighting. Their **warband** drills together, holds together in
battle, raids on its own account and shares out what it takes. It doesn't make
the captain chief, but it puts armed people at their back in every quarrel over
the seat. The code is in `src/warbands.rs`.

**Prowess and glory.** Prowess is combat power (strength, dexterity,
constitution, age, condition, practice at fighting and arms) times
`1 + 0.04 × glory`, counting at most 25 glory. **Glory** is won by fighting: 3 for
a captain on the winning side of a battle, or whoever led the winning attackers,
2 for anyone else who won, 0.5 for coming through a defeat, and 1 for winning a
duel over who leads. It fades by 0.5% a month. **Renown** is
`glory / (glory + 10)`.

**Gathering one.** An adult may found a warband if their prowess is at least 1.15
times the average of the tribe's adults, custom lets them fight, and they have
ambition of at least 40, fighting skill of at least 0.25 or glory of at least 3.
The monthly chance is
`0.05 × (0.3 + 0.7 × ambition) × (0.5 + ferocity)`. The 6 adults most drawn to
them are asked, each swearing with a chance of 0.35 × their pull, and at least one
must. From then on the 3 most drawn are asked each month, at 0.05 × pull. People
are drawn to a captain who fights well and has renown, whose warband holds
together, and where custom is fierce; more if they fight well themselves, are
young or have no partner or children, camp with the captain, are close kin or
their client, and most of all if they are a fighter the captain feeds. Nobody
follows someone they hold a grudge against.

- The usual limit is **12** people, the captain included. It takes 3 (a war
  party) to raid, to count on the seat or to bring rank.
- A tribe has room to found one, plus one for each 25 adults, with a usual
  limit of **4**.
- The more of its adults are already sworn, the fewer join. The usual ceiling
  is **30%**. A chief swears to nobody, though a chief may be a captain.
- With `war_scale`, metallurgy and institutions can raise these limits as
  described in [Who a chief can call to war](#who-a-chief-can-call-to-war).
- Swearing is separate from patronage: the sworn keep their patron and eat at
  whatever table they did.
- Priests, the bound, members of a boss's gang and outcasts can't be sworn.
  A thieving crew with no boss is no bar. The sworn may go along on a theft a
  boss orders, but don't join the gang, and captains order none themselves. One of the
  sworn who does becomes a boss, and leaves the warband.

**Holding together.** Each warband has a **cohesion** from 0 to 1, 0.3 at first,
a little diluted by each newcomer. The sworn drill together in their free time
(with war preparation on, and at least 2 of them fit): 0.35 more drive to train,
and 1.25 times as much learnt. A month in which they trained or fought at least
twice over, with nobody starving on average, adds 0.025; otherwise it loses
0.015. Winning a battle together adds 0.12, losing one takes 0.08, and sharing
out spoils adds 0.05. Below **0.15** the warband is falling apart, and each of
its people but the captain leaves with a 10% monthly chance.

**Command.** A captain is doubted if the warband is falling apart, their physical
condition is below 75% of prime, or their ambition is below 30. One of the sworn
with more than 1.2 times their prowess and ambition of at least 55 may then
(10% a month) fight them for it. The loser leaves with a chance equal to their
ambition, unless only two are left. A captain who dies, is taken captive, becomes
a priest, joins a gang or leaves is followed by the sworn with the most prowess.
When a tribe breaks up, those who went with the captain stay with them; without
a captain, the warband is wherever most of them are. A warband of fewer than 2
ends, and conquest breaks up those of the conquered.

**In battle** (with warbands on), everyone who comes through, sworn or not,
learns 5% of what is left to learn about fighting if their side won, 3% if it
lost, and wins glory as above. Comrades with at least 3 of their warband together
fight in **formation**, up to 1.35 times as strong (`1 + 0.35 × cohesion`). With
cohesion of 0.5 or more they also cover each other, and run 85% of the usual risk
of dying. The same counts in claims and challenges, and when anyone reckons up a
side's strength beforehand.

**Raids.** Every month a fit captain who isn't chief and has a war party at hand
weighs each neighbour, whatever the chief thinks. Volunteers from the same camp
may go along: 5% plus 15% × ferocity each, twice that for the young and
unpartnered, and the captain's clients by loyalty if that is likelier. The
chance of raiding grows with the captain's ambition and renown, the tribe's
ferocity, cohesion, hunger, the neighbour's wealth and hostility, and how many
men in the warband have no partner. It scales with the odds squared, holding
nothing back from 1.5 to 1, and is damped by friendship, kinship and tribute. No
tribute is demanded first. A winning raid goes as any other: loot, captives,
herds and what follows.

A captain is a **ring-giver**. Of the food their party carries off, half is shared
among the sworn who were there: they eat their fill and take the rest home. The
sworn also get first pick of the tools and garments taken, each taking what they
have none of.

**War chiefs.** A war leader with a warband calls it out: the sworn who are
called up in war always go, and with a war party the warband adds to the strength
reckoned and up to 0.25 (`× cohesion`) to the drive to attack. A chief with a war
party and ambition of at least 45 also goes for **conquest** more readily: at 1.5
to 1 instead of 2 to 1, against neighbours the tribe is no better than cool with
(relation at most 0.1). When a party with at least 3 of one warband, captain
included, wins a fight for land, it also carries off 20% of the food in the
loser's nearest camp within 2 parcels, at most 1 month for each raider.

**Rising to lead.** A captain with a war party has ways to the seat that others
lack:

- **Claiming an empty seat** needs no clients and no head's leave. Their
  renown counts towards acceptance on top of prestige, the more the fiercer the
  tribe. Comrades don't resist, and others are up to 70% less likely to, by how
  much stronger the captain's side is.
- **Succession**: they are a hopeful with no need of ambition or kinship. Their
  sworn count with them instead of whoever speaks for them, if they would rather
  have the captain lead (those with people of their own still speak for
  themselves). Comrades like their captain 0.3 + 0.5 × cohesion more, and anyone
  likes a captain up to 0.3 × renown × ferocity more.
- **Taking it by force**: before ordinary challenges, a captain may challenge the
  chief, whoever they follow, if camped with them or in the season when all camps
  are together. The base chance is 0.4% a month, more with ambition, cohesion and
  grievance and much more with good odds; twice as likely against a chief with no
  warband, and 1.5 times each if the tribe pays tribute and if the captain's side
  is stronger. Loyalty to a chief who is their patron, and kinship, hold them back.
  It is then settled like any challenge.
- **Winning**: a captain who beats the chief takes the seat even if nobody is
  their client.

**Rallying.** In claims, challenges and confrontations each of the sworn answers
their captain with a chance of `0.5 + 0.45 × cohesion`, leaving the other side if
they were on it for a patron. One torn between the two comes only if
`cohesion × (0.6 + 0.6 × renown)` is more than `loyalty / (1 + grievance)`. A
fighter fed by someone on the other side never does. A warband also stands by its
captain when a thief or gang weighs how strong they are, so captains are harder
to squeeze for protection.

**Rank and fighters.** Leading a war party puts rank of 0.35 to 0.55 within reach,
by its size and the captain's renown (see Rank). A captain is never anyone's
specialist. A captain who can employ people (see Specialists) keeps up to 2
fighters before looking for more of other kinds (a chief takes their first
specialist as usual), choosing from their own sworn first. A fighter fed by a
captain is sworn to that captain's warband as soon as it has room, leaving any
other. An employer with two fit fighters who leads no warband forms a **guard**
of them, unless they are bound, a priest, a gang's leader or sworn to someone
else. A sworn fighter who is let go stays with their comrades instead of seeking
service abroad.

Speech sways who swears to a captain and how keen one is to unseat a foreign
chief, and a captain may lead their own people out in a war of independence (see
Tongues).

Warbands draw their chances from their own random stream (`World::warband_rng`).
`--no-warbands` turns them off: nobody swears to a captain, and there is no
glory, battle experience, warband raid or war chief.

## Bondage

People can be owned, or made to work off a debt or a fine. The code is in
`src/bondage.rs`. There are three kinds of **bond**:

| Kind | Comes from | Ends when |
| --- | --- | --- |
| `Slave` | war: raids, fights over land, conquests; or born to a slave | ransomed, freed, escaped or a revolt won |
| `Debt` | a debt called in, or selling oneself in a famine | the debt is worked off, or after 120 months |
| `Penal` | restitution a thief couldn't pay | the shortfall is worked off, or after 120 months |

Whoever is bound has their holder as patron, lives in the holder's camp and can't
do what captives can't (see Between tribes). Nobody arms them: they don't turn
out in war or in a network's quarrels. They go along when their holder's people
split off, and a man takes his concubines along when he moves. When someone is
bound, their fields, grain, store and animals pass to a free spouse in the tribe,
else to the holder; their followers and anyone they held pass to the holder; they
leave any warband, crew or employment; and they stop keeping concubines. A
concubine who has a living child by him, or carries one, goes free instead, and
so does anyone who would come to be held by their own family. The bound inherit
no fields or herds.

What someone owed already is added to what they work off (`owed`) if their
creditor becomes their holder, else it is paid from their store and grain as far
as they go. For a debt or a fine, the store and grain they give up then count
towards `owed`, and whoever can pay all of it that way isn't bound.

### How people are bound

How far custom favours slavery starts at `0.5 × harshness + 0.5 × hereditary`.
A people can put that custom into practice where there are fields, grain and
pits. Multiply the custom by 0.10 plus four times the share of all members who
are adults with fields, at least three food in grain, or a storage pit, up to
a multiplier of 1. Peoples at 0.45 or more go to war for slaves. The same
multiplier reduces the chances of taking captives in land battles, enslaving
people after a conquest, and accepting self-sale in a famine. Slaver rings
need a market at their camp, even when they start in a gang or tavern, and a
founder who can feed three people while waiting for buyers.

To take in someone new, a hearth counts grain, store and up to twelve plots,
then sets three months of the keeper's meals aside. With no fields, pit or
grain store, only a fifth of portable stores counts. For `n` bound mouths
after the acquisition it needs at least `n × (2 + n)` food left. Beyond six
mouths, add the cube of the excess to account for keeping and distributing food
on that scale. The same rule
applies to captives, purchases, inheritance and children born into bondage.
Captives taken back by their own people still go free. Use
`--no-provisioned-bondage` for the earlier rules.

Alongside that, a people that gets less than a third of its food from fields and
herds has no stores for a slave to work for or eat from, and no way to keep one
from walking off. Its war captives, from raids and fights over land, are taken
in as its own, following whoever brought them home, and the conquered are not
shared out as slaves. `--no-stores-for-slaves` turns that off.

Two seed-1 runs on a 6 × 6 map, 32 km across with capacity 75, compared with
`3474b0a`. The forager start ran for 200 years with three founding peoples, and
the farmer start ran for 250 years with two farming peoples at tech pace 2.

| Measure | Forager start, before → after | Farmer start, before → after |
| --- | ---: | ---: |
| Enslaved in war | 41 → 2 | 113 → 133 |
| Self-sales | 42 → 31 | 275 → 115 |
| Proto-rings formed | 0 → 0 | 41 → 58 |
| Revolts | 11 → 1 | 2 → 1 |
| Most slaves at an annual snapshot | 24 → 5 | 135 → 60 |
| Most slaves held by one person | 19 → 3 | 120 → 20 |
| Slaves and population at the end | 7 of 74 → 0 of 94 | 110 of 2,341 → 9 of 465 |

- **Raids**: the raid leader takes people they can keep. One taken back by
  their own people is free again. Slaving peoples bring home one for every two raiders,
  up to 3, or 4 for a warband.
- **Fights over land**: after winning, up to two defenders under 25 (never their
  chief) are taken, or three under 35 by a slaving people. Each try succeeds with
  a chance of 40%, or 80% for a warband, plus `0.4 × slaving`, at most 95%. A
  failed try ends it.
- **Conquest**: up to three quarters of the adults spared are enslaved, never the
  chief, anyone of 42 or more or anyone already bound, each with a chance of
  `0.25 + 0.55 × slaving` (the conqueror's). They are shared in turn among the
  conqueror and the warband captains who came. Couples stay married, and go to
  one master if both are taken. They have no home left to run to or be ransomed to.
- **Birth**: a slave's child is born a slave of whoever holds her with the chance
  the tribe's custom of **hereditary** bondage gives, unless she is a concubine
  or the holder is the child's own family. A child born to it eats at the holder's
  table, works from adulthood, has no house or home to run to, and goes where the
  mother goes when she is sold in the tribe.
- **Debt**: after the month's meals, someone who owes 3 food or more (2.5 where
  harshness is at least 0.6) is called in by their creditor, or else their camp's
  leader, if that is a free adult of the tribe and not family. Grain and store pay first;
  if they still owe that much, they work off the rest.
- **Self-indenture**: someone starving (hunger above 0.65) may give themself to
  the household within reach with the most food to spare, at least 6 beyond a
  month's need. The monthly chance rises from 5% to 40% with hunger. They get 1.5
  food at once and owe 2.5, or pay that in grain if they have it.
- **Penal**: the holder is the leader of the victim's camp, else the judge, else
  the chief (see Crime).

Only the unmarried are bound for a debt, a famine or a fine, so that no household
loses a farmer to it, and nobody already sentenced to exile is. Nor are chiefs,
nor for debt or famine warband captains and anyone with free adult followers.
Nobody binds their own family for any of them.

### Concubines

A free man may keep a slave he holds, or one claimed in war, as a **concubine**
if she is at least 18, unmarried, nobody else's, and not his sister or close kin.
It is a separate link from marriage, outside the polygyny limit on wives. He may
keep `min(4, 1 + floor(2 × standing + polygyny))`, where standing is his rank
among the tribe's men (see Marriage) and polygyny the custom, so always at least
one.

- A woman captured on a raid, on a field or in a conquest is claimed at once by
  the war leader if he can keep her, else by another of the party who can.
- Otherwise her holder, while she is under 38, takes her with a monthly
  chance of `0.1 × libido/100`.
- She has children with him as a wife would. They are born free, with 0.9 times a
  wife's child's rank: `0.63 ×` the higher of the parents'.
- She is never ransomed. Once she has a living child by him, or while she is
  pregnant, she is never sold.
- When he dies, is carried off or is bound himself, a concubine who has a living
  child by him, or carries one, goes free.

### Marriage among slaves

Slaves may marry each other. Each month an unmarried man who is a slave marries
one of the unmarried women of his holder with a chance of 15%, or if there is none
one held by someone else in his camp with half that. Close kin, concubines, the
grieving and women past 38 don't. It makes nobody free, founds no household and
allies no one. They have children as anyone does. Sold within the tribe they stay
married; sold, ransomed or carried off to another they are parted.

### Unfree labour

The bound who aren't concubines work their holder's **fields** before the
holder's household does, then go out with its **herds**, and pick up
cultivation, granaries and husbandry from those they work beside (3% a month, as
family does). The bound also do what foraging is needed before their holder's
people do.

Where their holder is the chief or rich and the tribe has a mine to work, they
are sent down it before anything else, for half the month (see Mining, metallurgy
and salt). Slaves and convicts go before debtors, and some die there.

They are then kept at **public works** with 80% of their free time: the camp's
walls (if the holder or the chief knows fortification, and war preparation is
on), the tribe's monument, whatever they believe, and the drains (if the holder
or the chief knows sanitation). It costs food, and stops at the hunger limit of
training, -0.15, or 0.1 where harshness is at least 0.75.

Everyone held eats from the holder's granary and herd, concubines and the
children they hold among them. A bound man's children eat there only if their
mother is held there too, or is dead or gone. Whoever a holder's store feeds runs up no new
debt.

A debt or fine (`owed`) is worked off at 0.3 food for each month of work in the
fields, with the herds, down a mine or at public works, plus 0.1 for a month's foraging where
the network pools food, and by the dues paid where it doesn't. When it is paid,
or after 120 months, they are free, and still the holder's client.

### Sale, inheritance and freedom

A slave is worth 6 food up to the age of 25, falling to two thirds of that with
age (ages counted from conception). Only adults are sold, never the mother of the
holder's living child or anyone married to someone free, and the married only
when the holder has nobody unmarried to sell.

- **At home**: a holder in need (owing 1.5 or more, starving, or heading their
  own network with less than 1.5 put by) sells with a monthly chance of 15% to
  the richest household within reach that can buy.
- **Across the border**: a holder in need sells with a 5% chance to a neighbour on
  terms of at least 0, never to the slave's own people. One with two or more
  slaves does so with a 1% chance without need, but won't part with a concubine
  or break up a couple for that alone. Mothers of small children aren't sold
  abroad. A sale warms the two tribes by 0.03.
  With trade, the holder has to bring the price home over the land. No sale is
  made if that looks too dangerous, and what bandits take on the way comes out of
  the holder's store, then grain.
- A buyer is a free adult who holds fewer than 8 and whose store covers the price
  plus 2, plus 1 for each already held.
- **Manumission**: where harshness is below 0.5, a holder with generosity of at
  least 60 frees an adult slave who has served 8 years since growing up, or borne them a living child,
  with a 2% monthly chance, and gains 2 prestige. A devout holder (0.5 or more), where
  hereditary bondage is below 0.5, does so for a slave of their own faith at 5%,
  however generous they are and however harsh the tribe.

When a holder dies, is carried off or leaves the tribe, those left behind pass to their eldest free child, spouse, strongest
follower or patron in the tribe who isn't close kin of the held, and go free if
there is none. Time served counts on. If a holder is bound, they pass to whoever holds the holder.

### Resistance

**Runaways.** Each month a bound adult tries to get away with a chance of 0.15%,
plus 3% per unit of hunger, 0.4% times harshness, 1.5% while beaten and 0.5% if
unwatched (the holder is out of reach, sitting out, or has less than 70% of their
combat power), plus 0.8% for six months after being sent down a mine. It is 0.3 times that for those working something off, 0.3 times for
the married, 0.05 times for anyone pregnant or with small children, and less for the loyal
(`× (1.25 - 0.5 × loyalty/100)`). They get away with a chance of
`0.7 - 0.35 × harshness`. If caught they are beaten, or where harshness is at
least 0.75, killed one time in five. If they get away they go home, free, if
their people are neighbours; else into the wild as outcasts (under
`--no-outcasts`, those with no way home don't run).

**Revolts.** The bound of a tribe may rise once at least 4 of its bound adults are
fit and they are at least 12% of its adults, or at least 6 where harshness is 0.6
or more. The monthly chance is 0.3% times `0.4 + 1.6 × harshness`, times `1 + 3 ×
their mean hunger`, times their share over 12% (at most 3), and higher without a
chief (+0.5) or a war party (+0.3). It is also multiplied by `1 + 1.5 ×` the
share of the bound lately down a mine. All who are fit rise, whoever holds them.
Their holders fight them, with the chief, fighters and the sworn (80% each) and
other free adults by chance. Rebels count 1.25 times their strength. Losers die at
20% and winners at 7%, except that where harshness is at least 0.6 and the rebels
win, their holders die at half the harshness.

- **Victory**: the rebels, the husbands and wives held with them and their
  children are free, and take up to 1 food each from their holders' stores. If
  they are **12 or more** and the tribe holds a second parcel, or borders open
  land, they seize a parcel on its edge and found a **freedmen's tribe** there,
  with the customs they themselves want, but sworn to equality (see Hierarchy,
nobility and egalitarianism). Otherwise each family goes home if it is
  next door, and the rest into the wild together as an outcast band (under
  `--no-outcasts` they stay, free).
- **Defeat**: each survivor is killed with a chance of `0.3 × harshness²`, and
  their leader certainly where harshness is at least 0.6. The rest are beaten.

The report gives each tribe's slaves, concubines and indentured and totals what
happened over the run, with the marriages between slaves, those born to bondage and
the tribes freed slaves founded, and the CSV has `slaves`, `indentured` and `concubines`
columns. Bondage draws from its own random stream (`World::bondage_rng`).
`--no-bondage` turns it off: nobody is owned or bound for a debt or a fine, a
raid's captives serve 10 years, and there are no concubines, slave trade,
runaways or revolts.

Tribes of equals bind fewer of their own, see fewer revolts and take in runaways
(see Hierarchy, nobility and egalitarianism).

## Food policy and tribute

### A store at each hearth

A couple in one camp shares a store. Young children
eat with a parent or the elder kin who take them in, and the bound with their
holder. A bride brings the food in her store. On parting she takes one
adult share. Seed grain and goods stay with their holder on both occasions.
They still sow their own seed and can trade what they own. The
widowed keep the store. Without them it goes to the children, then other kin,
then the chief or someone still living there. A patron's strongest client
inherits the following.

Each founding people draws one of the four ways below, with equal chances.
Those who leave take the custom along, and so does a province that breaks
away. A chief gives relief as they see fit, but houses share by custom. Once a
chief has ruled for two years, and as long as they would rather share another way,
there is a chance of one in 360 each month that theirs becomes the custom. Then it
outlasts them. A reign may well end before that, so a founding custom can last for
generations. A people remembers how years went under the way it lived by, not
the one its chief would have liked. A concession
to a faction or a rule set with `--policy` leaves the custom intact.
Each hearth feeds its own and
keeps a month's food. Under `equal` or `need` the rest goes to a common
granary in camp. Else a generous, ambitious chief or patron with food to
spare may start one. There, after helping neighbours, households give a
share of what they have above two months' food, according to generosity.

Where people pool, they draw their shares before asking a neighbour.
Else they ask around first. Kin and gift partners remember the gift on both
sides as long as there is room for the tie. Neighbours lend next, starting
with whoever can spare the most now. A borrower may owe several people.
Good credit and written records let them borrow more, up to one limit for
all they owe. A patron can give and lend too. A gift brings standing and
makes a client slower to leave. Under `kin-first` the patron feeds kin first.

A change of patron leaves each debt where it was. The borrower pays from
surplus in camp, in order of the lenders' numbers. A debt to someone who
now eats at the same hearth lapses. When the two go to different camps or
peoples the lender takes the loss. Whoever is owed most may claim the
borrower's labour if the debt to them alone is heavy enough. The borrower pays
the other lenders with what there is before being bound, and they lose the rest: a
holder doesn't answer for it. The first
heir takes a lender's claims. A borrower's estate pays what it can.
Food lent this way counts in the report's total of food lent, as its defaults do.

The chief gives relief after the granary has fed those it can.
Under `equal` each gets the same fraction of what they lack. Else children,
pregnant women and the hungriest go first. These meals count in `ate_pool`.
After allowing for this month's meals there is room for one more month
in pots, or two where people dig pits. When there is too much to fit, each
house gives the same fraction of its offer and keeps the rest. Food keeps
as well as in a pot or a sealed pit respectively. The local chief takes the key. In their absence a keeper stays
on or a local adult takes charge, but nobody who is bound. None of it counts as the
keeper's own. A keeper can skim it, thieves know where it is, and raiders can carry
away what they have room for. A thief robs either the granary or a hearth. The
keeper misses what is gone from the granary, and what is paid back goes there. The
victors keep it when they take the camp.

A full granary holds a camp in place like any other store. When the camp moves, the
common food goes along in the same proportion as everyone's own, and the
rest counts as left behind (`granary_left`). Where a camp joins another or loses its
ground, those who lived there fetch what their hands are free for at the end of the
camps' month. Granaries go with the people if the whole camp goes to another tribe, and
with the ground if a parcel is handed over. Outcasts taken in
fetch theirs on the way to their hosts' ground. A band that moves its lair, and people who break away to
a camp of their own, take what their hands are free for at once, and the rest counts as left behind.

With `abandoned_granaries` (on by default, `--no-abandoned-granaries`) what is
left behind stays on its parcel, as does what a tribe that dies out had put by.
From the next month:

- **Newcomers.** A landed camp pitched on the spot has all of it, its former
  owners first. A tribe that holds the parcel, having taken it before or after
  the food was left, takes the heap too and fetches it.
- **Trips home.** Camps of the owners within two parcels carry off what their
  hands and animals are free for, the hungriest first. A camp makes one month's
  load however many heaps are in reach.
- **Scavenging.** Each month outcasts and robbers within two parcels may come
  upon it (0.3 × (½ + want) / (1 + steps)), and other camps only once their
  reserves are a quarter gone (0.3 × want / (1 + steps)). `want` is how short of
  reserves their adults are.
- **Fights.** Owners who come for it and find others at it fight them, the
  stronger side likelier to win. Someone on the losing side dies with a chance of
  up to 0.3, by the winners' ferocity, and relations sour. Women sitting out,
  heavily pregnant or with a newborn, carry but do not fight.
- **Damp and vermin.** What is left spoils at least 2.5 times as fast as in a
  granary (more where the tribe smokes or salts its food), and counts in
  `store_rot`.
- **Where to go.** A hungry camp counts a heap on a parcel, up to what it could
  use in six months, as a reason to move there.

`granary_left` still counts what camps leave behind, fetched later or not. The
stores of a tribe that dies out are not in it, only in the food left on the
ground that the report counts. On two small worlds (6×6, two farming tribes),
seed 1 run to year 237, where a time limit stopped it, and seed 2 to year 250,
2,608 and 1,604 food were left lying: 9% and 31% came home, 17% and 7% went to
newcomers, 13% and 11% was carried off by others, 55% and 51% rotted and 6% and
none still lay there, with 3 and 1 fights and nobody dead. Heaps are a tiny share
of food here, under half a percent of what was eaten. The runs with and without
the switch part ways early, so their populations say nothing about what the heaps
themselves do.

Captors get the captive and no food from the captive's hearth. It stays with whoever
ate there, a wife before the others, or else goes to the heirs, along with the captive's pits and pots. Only those who
part by choice divide the store.
People reckon what is there against the work still to do, in proportion to
the mouths each house feeds in that camp.

Whoever follows the chief and camps there gives dues as other clients do, or pools with the
camp, and pays no tribute on top. Everyone else does.

Clients look to the food at a patron's hearth, whoever keeps it. Tribute,
dues, tolls and a captain's share of the spoils go home. There a patron
finds the wages of their retainers. At rites and calendar feasts even a
client can give from their own hearth, leaving a month's food and the
wages owed by the house. What people eat there counts in `ate_feasts`.

Where `household_stores` is paired with `guards` or `recourse` (either one alone or both), a ruler
can keep watch and have food tasted out of what is at home, whoever keeps it. Whoever hires
against the ruler or forfeits goods for the killing answers with the same store, except that bound
convicts answer only with their own goods (not their holder's), and a payer cannot hire a boss or
hitman from the same hearth against a guarded ruler. So does a keeper who buys leave, sends a gift
or pays a fine, and a ruler who gives it back on appeal. Grain and coin stay personal. A patron at
the same hearth takes no share, and shutting a spouse's house records no zero seizure. A ruler's
means exclude the common camp granary they hold the key to. In the test, moving 40 months of food
to a ruler's husband leaves the watch and the tasting unchanged. A forfeit takes 20 months from that
store and none of his grain or coin.

A house takes on specialists and keeps them out of what it has beyond a month's food for its own.
All who follow one head in a camp share a single priest, smith or scribe, and those who follow the chief share five, with a second
priest or scribe only where a rich chief has work for them. A house that
comes to follow another lets go of those beyond that. A captain's fighters are still their own, within that number.
The head of a following backs its hungry tinkerers too, with what their house can spare after a month's food.

`--no-household-stores` turns all this off: whole followings eat from one store as below, there are no
camp granaries, and no way of sharing outlasts the chief who chose it. The new system draws from its own random stream
(`World::household_rng`). The live view's JSON data gives each tribe's custom as `sharing`, and its `granaries` as
`[parcel, months of food, keeper]`. The page does not draw them yet.

The CSV has the Gini of food and grain between hearths for each year, and counts from the
beginning of the run of where meals came from (`ate_home`, `ate_pool` and so on), of what rotted in stores (`store_rot`, seed grain apart), of
food left behind in granaries, and of self-sales, starved adults and starved children. A meal counts where it came from last.

**What it does.** Four small worlds (grid 6, across 32, capacity 75, two farming peoples, tech pace 2), means over
years 101–300. Deaths and self-sales are per thousand person-years, and rot and food left in granaries per hundred eaten:

|Rules|Seed|People|Per km²|Hungry %|Starved adults|Starved children|Gini|Rot|Granary left|Self-sales|Chiefdoms|Warriors|Trips a year|Priests|
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|Networks|1|889|1.29|3.49|7.30|8.39|0.796|20.0|–|1.81|5.05|92|85|8.4|
|Hearths|1|676|0.98|4.82|7.15|9.76|0.560|17.0|0.12|0.65|4.33|72|59|4.9|
|Networks|2|486|0.74|1.99|2.27|7.54|0.852|32.3|–|0.67|5.37|61|103|0.8|
|Hearths|2|809|1.18|2.07|3.52|5.56|0.590|14.4|0.13|0.71|6.43|98|133|9.6|
|Networks|3|576|0.84|2.40|4.97|5.89|0.867|25.2|–|0.87|4.29|71|73|5.8|
|Hearths|3|1474|2.14|1.93|3.60|5.37|0.574|22.4|0.18|0.56|3.97|134|107|27.7|
|Networks|4|1791|2.62|2.37|4.34|4.77|0.842|33.2|–|2.61|3.32|145|117|9.2|
|Hearths|4|525|0.85|1.02|1.97|3.16|0.547|18.9|0.31|0.20|4.26|70|80|7.4|
|Networks|Mean|936|1.37|2.56|4.72|6.65|0.839|27.7|–|1.49|4.51|92|94|6.0|
|Hearths|Mean|871|1.29|2.46|4.06|5.96|0.568|18.2|0.19|0.53|4.75|94|95|12.4|

Two full-size worlds with four farming peoples at tech pace 2 were each stopped after 125 seconds, both rules side by side. The rows compare
the years both had reached, from year 101 to 224 on seed 1 and to 242 on seed 2:

|Rules|Seed|People at the end|People|Per km²|Hungry %|Starved adults|Starved children|Gini|Rot|Granary left|Self-sales|Chiefdoms|Warriors|Trips a year|Priests|Years in 125 s|
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|Networks|1|6876|3824|0.65|4.01|5.82|7.82|0.842|16.9|–|1.06|36.4|442|463|34.3|293|
|Hearths|1|9977|5304|0.87|3.57|5.72|8.05|0.724|17.7|0.32|1.11|42.8|563|594|28.7|224|
|Networks|2|6727|3400|0.64|2.96|3.52|4.97|0.852|27.3|–|1.60|26.8|390|506|27.0|275|
|Hearths|2|8108|4987|0.85|3.24|5.41|7.74|0.615|13.3|0.17|1.30|32.7|540|612|51.5|242|

Food is shared out more evenly between hearths on all six seeds. Rot fell on five and self-sale on four, though on seed 2 of the small worlds and seed 1 of
the large ones people sold themselves slightly more often. Hunger and starvation went either way: on the second large world adults and children starved
about half as often again. Both large worlds had more people with hearths (39% and 47% more). The small ones had 7% fewer on average, but there seeds under the same rules
differ up to fourfold, and two large worlds are too few to tell. Years take longer to run with more people in them. For each person-year lived, the
first large world took about 30% longer than with networks and the second the same.

The old rules don't count rot, deaths by hunger or the Gini by themselves. Their rows come from a copy of the code before
household stores with nothing added but these counters.

Those tables leave much open. Four small worlds are too few: on twelve seeds, in years 101–160 and on an earlier version of
these rules, there were 358 ± 48 people with hearths and 393 ± 61 without (± is the standard error), higher on six seeds
and lower on six. A gap may still open after year 160, when the four long runs drew apart. Over years 101–300 the small worlds
with hearths knew fewer techniques (20.6 against 22.2), kept fewer smiths (4.4 against 7.7) and had twice the priests (12.4
against 6.0).

One later pair of seed 1, on the same small world at the usual tech pace, ran 400 years each with the switch on and off.
These are means over years 101–400:

|Rules|People at the end|People|Per km²|Hungry %|Techniques|Priests|Smiths|Chiefdoms|Warriors|Trips a year|
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|Networks|1102|719|1.04|3.9|17.4|4.3|3.7|3.42|81|54|
|Hearths|2856|1352|1.96|3.5|20.5|5.7|15.0|7.56|164|134|

With hearths the Gini was 0.616, rot 14.9 and food left in granaries 0.21 per hundred eaten, and per thousand
person-years 6.90 adults and 8.02 children starved and 1.06 people sold themselves. Here hearths ended with more people,
techniques and smiths, the other way round from the means above. It is one world, so it shows how far single seeds swing
and settles nothing.

### Ways of sharing, and tribute

With `--no-household-stores` every head keeps the store and feeds their own network, and their genes decide how. With
hearths a chief leans to a way by the same genes and gives relief by it, while the hearths go by custom:

| Policy | Rule | Chosen when |
| --- | --- | --- |
| `need` | Pool all food; feed children, pregnant women and the starving first | generosity ≥ 60 |
| `kin-first` | The head's family and direct clients eat first and in full, the head feasts on some, the rest is shared | generosity < 50 and (kin preference ≥ 55 or ambition ≥ 60) |
| `equal` | Pool all food and share it in proportion to need | generosity ≥ 50 |
| `merit` | Keep what you gather; parents, then patrons, share surplus; the network's store covers shortfalls on credit | otherwise |

Under the pooled policies (`need`, `equal`, `kin-first`), parents first hold back
up to half of what they gathered, scaled by parental investment, to feed their
own children. Parental investment also makes mothers wait up to 3 years between
children. It is a trade-off between many children and well-fed ones, and between
family and network. A household with one adult has nothing to pool. An orphan
belongs to the network of their eldest adult relative in the tribe. One with no
relatives is taken in by their late parents' patron, or else by the chief.

**Learning what works** (`lessons.rs`): the table is only where a chief starts from.
Every year a people remembers how it went under the way it lived by: how hungry
everybody was, with those who starved counting for much more, how the chief's kin
fared, and how often the chief was defied or challenged for the seat. Each is measured
against a usual year. A way nobody has tried is expected to bring a usual year, and one
that has been tried counts for as much as it was, the more so the more years of it are
remembered. What is remembered loses 7% of its worth a year.

A chief weighs the three by their own genes, as shares of one:

| What went badly | Minded by |
| --- | --- |
| Everybody's hunger | the generous |
| Their kin's hunger | those who favour kin |
| Challenges and defiance | the ambitious |

Any way but the one they lean to has half a usual year against it. After two years of
one way, a chief changes to another that looks better by at least a fifth of a usual
year, up to four fifths for the most traditional. A new chief does what looks best to
them from the start, knowing what their people have been through, and so does the first
chief of a band that left. A concession to a faction is no choice of theirs, but the
people lives under equal shares for a while, and that teaches as well. Heads who are
not chief go on as they were born to.

Usually years under `need` and `equal` are the least hungry and `kin-first` treats the
chief's kin best, while `merit` does worst by everybody. So chiefs who hold to `merit`
are the first to give it up. `--no-lessons` turns this off, and a policy forced with
`--policy` leaves nothing to learn.

**Tribute**: the chief asks every other head for a share of their network's
harvest: from nothing up to 30%, the more ambitious and less generous the chief.
Each head decides how much of that to pay:

`fear × (1 + bond) / (1 + grievance)`, at most all of it, where fear is the
chief's share of the two sides' combined strength, and the bond is loyalty (or
kin preference, if stronger, for close kin of the chief).

A head who pays less than half **defies** the chief. Each month the chief may take
up one head's defiance, more readily the more ambitious they are:

- a generous chief (or close kin) **buys them off** with food, halving their grievance;
- otherwise a chief whose side is stronger **fights** them, both sides rallying as in
  a challenge. A beaten head becomes the chief's client, with their whole network.
  A head who wins takes the seat;
- a weaker chief lets it go.

**Relief**: a chief who shares also feeds the hungry of other networks from their
own store, up to a share of it equal to their generosity: `need` the neediest
first, `equal` everyone alike, `kin-first` only the chief's kin, `merit` nobody.
A concession to a faction makes the chief share equally, with at least half of
the store. Relief earns prestige. Food taken and not given back builds
grievance, so a greedy chief is paid less and less.

**Asking for a child**: when a child is about to go hungry with no reserves left,
whoever raises them first feeds them from their own food and reserves, as far as
their parental investment goes. Then they ask their patron for food, then the
patron's patron, up to the head of the network. A patron with food to spare agrees as far as they are
generous, more readily for close kin. They give from the store if they keep it,
then from their own food and reserves, but never go hungry over it. Giving earns
prestige; a refusal adds to the parent's grievance as much as the child lacks.

`--policy` forces one policy on every head for experiments.

### Writing and property

Writing is a learned craft (see Technology): masters pass it to apprentices
(under `--no-castes` it spreads by teaching like any other), and it is lost when
nobody alive knows it. What matters is that somebody keeps
records. Each tribe has `records`, from 0 (none) to 1 (complete and up to date),
updated monthly:

- With specialists, a grown **scribe** who can write, is in service and is not
  tied up adds 1/24, so records are complete after two years.
- With `--no-specialists`, the adults who can write keep them together. Let `s`
  be their number / 3, at most 1: a month adds `s / 24`, up to `0.7 × s`. With
  `--no-castes` too, a month instead adds 1/24 times their share of the tribe's
  adults, up to 0.7. No chiefdom is needed for the keeping.
- A month with nobody to keep them takes 1/48 off: complete records are gone in
  four years. Outcast bands keep none, and a band that splits off starts at 0.

So losing the scribes, or every knower, does not end things at once: what follows
weakens as the records age. Write `r` for `records`:

- **Far camps**: tribute lost to distance (see Camps) shrinks, the 0.1 per parcel
  beyond the first becoming `0.1 × (1 - 0.75 r)`. Distance also adds less to the chance that a
  head defies a judge: 25% per step becomes `25% × (1 - 0.5 r)`.
- **Credit**: the limit on borrowing from a network's store is multiplied by
  `1 + 0.6 r`.
- **Debts**: when a debtor dies, before anyone inherits, or leaves for another
  network, `r` of the debt is paid to the head of their old network, as far as
  their store and grain go. The same is collected from those who leave the tribe
  of their own accord (marriage abroad, emigration, exile, a specialist moving to
  a new employer), but not from captives or ransomed ones. A debtor may also be
  held to work it off while they are still there (see Bondage). What is left is
  written off. Someone who leaves a network still owing loses credit in
  proportion to the share of the debt left unpaid, so paying most of it costs
  little (with `--no-writing`, all credit is lost).

**Titles**: in a month when records are kept and stand at 0.4 or more, every
field in use on the tribe's land gets a title. Below 0.4 no new titles are given
but old ones stand, and below 0.2 all lapse. They are also void when the tribe is
conquered, and on land brought over by a tribe that joins another: what their
records said means nothing there.

- A titled field can lie **fallow** for one sowing season and still be the
  household's (one without a title goes back to the wild at once). Left bare a
  second season running, it goes too. A fallow field grows nothing and no seed is
  set aside for it. A household shifting off worn ground leaves its fallow titled
  fields where they are.
- **Sales**: while records stand at 0.4 or more, at each of the two sowing months
  a household that is hungry, without enough to eat this month, or owes 1.5 or
  more may sell unsown titled plots, at 3 food a plot. It offers only as many as
  cover what it lacks or owes (at least one), and at most 2 a month across all
  buyers. A buyer is the richest household head in the tribe who would work more
  land, can reach it, and can pay while keeping their seed and 4 months of food;
  they take no more plots than they want and can pay for. The money first clears
  the seller's debt, unless their family is hungry. A tribe's first sale and
  sales of 2 plots are chronicled.
- **Land tax**: when tribute is collected, a member of another head's network
  with titled plots also pays the chief 0.5% per titled plot (at most 5%) of what
  they hold beyond 6 months of food and their seed, times the share of tribute
  their head pays. A hungry family pays nothing. As with tribute, the chief's own
  network pays none.

- **Disputes** over fields go before a judge, where a title is documentary proof
  (see Crime).

For both, the food a network head keeps back (4 months to buy, 6 untaxed) covers
everyone who eats from their store, not just their family.

`--no-writing` turns all of it off: nobody works writing out, and there are no
scribes, records, titles, sales, land tax or land disputes.

## Crime

Two things are the oldest crimes: **theft**, and hurting or killing someone over a
**grudge**. Murder, kidnapping, fraud at games and theft at court came later (below). There is no gene for either. Quarrels over land also go before a
judge (below).

### Land disputes

Someone may claim a plot of a field that another household works. Claimants are
household heads who know cultivation and work fields of their own, and the plot
must be near where they camp. There are two motives:

- **Inheritance**: when a farmer's land passes to an heir, it is noted, and at
  the next crime stage the dead's close kin who farm nearby, outside the heir's
  household, may claim one of the plots the heir got (base chance 30%). At most
  one of them goes through with it.
- **Encroachment**: once a year, before sowing, a farmer may claim a
  neighbour's plot that is at least 1.2 times better for them than both their
  own worst plot and the best open ground (base chance 10%).

The base chance is multiplied by twice the claimant's ambition (as a share of
100), and held back by any bond with the holder and by how little they dare cross
them (see Bosses). Land disputes need both writing and crime: `--no-writing` or
`--no-crime` stops them.

The claimant takes the plot, and the holder takes the matter to the judge. With
no title, it is one word against another: the evidence convinces 50% of the time,
and favouritism counts in full. With a title, and records at 0.4 or more (`r`),
the claim is made only `1 - 0.5 r` times as often,
the evidence convinces 95% of the time, and the judge's ties to the accused, as
kin, crew mate or through their boss, count only `1 - r` as much. A conviction
gives the holder back the very plot that was taken. The sentence is at most 0.6,
so nobody is exiled or put to death over a boundary, and a beating then kills
nobody.

Nobody judges a chief, title or no title: if the chief is the claimant, the
holder gets the plot back only if their side is the stronger. A chief who is the
holder judges the case themself. Strength also decides between households with no
boss in common.

### Theft

**Motive**: hunger, their own or their children's (as far as they invest in
them), drives people to take up to 2 months of food from the store of a network
head, theirs or that of someone they know, or from a farming household's granary,
and to eat it at once. Someone puts up with being 0.8 months of food short; only hunger
beyond that drives them (`ENDURED`), and then they take all they lack. Stolen grain is the
household's loss, not their head's. **Greed** drives them to take a tool or garment they
know how to use. It is ambition × (1 - generosity), each 0 to 1, times 0.4 (`GREED`), and
counts as none at all up to 0.3 (`ORDINARY`): someone middling in both (0.25) is
not greedy, and someone at 70 and 30 (0.49) is.
With the strongest motive and nothing to hold them back, someone steals in 10% of
months (`THEFT_RATE`).
Animals are stolen for either reason (see Herding).
A crop in its last 2 months before the harvest can be cut in the field, by anyone
who camps within reach of it; the household's harvest is that much smaller, and
what is paid back goes to its granary. The nearer the owner camps to the field,
the likelier the thief is seen (up to 40% more).
Loyalty holds people back from robbing their own network, less so when they are
aggrieved, and kin preference from robbing close kin. So does fear: the chance
of being seen times how harshly the tribe punishes, though the starving care less.

**Getting caught**: a theft is seen with a chance of 15% to 60%, by the tribe's
cohesion. A witness may keep quiet for close kin (by kin preference) or for a
patron (by loyalty). If nobody speaks up, a victim who misses something may
**accuse whoever they suspect**: most likely the hungry and people with a bad
name, less so their own kin and people. They may be wrong.

**The judge** is the nearest boss above the accused whom the victim answers to as
well: a shared patron, or else the chief. That can be the victim, when someone robs their
own patron. A witness convinces them 90% of the time and mere suspicion 30%, more for
someone with a record. Judges go easy on close kin and believe kin who accuse others;
one who is the victim is readier to convict, the less generous they are. Nobody
judges a chief. **Without a judge**, the victim takes back what they lost if their
network is stronger.

**The sentence** follows custom (harshness, give or take 0.2), harder for people
with a record and softer for the judge's kin:

- the convict always pays back: from their network's store, which they then owe,
  then from their own grain and reserves. Grain goes back to the household it was
  stolen from;
- from 0.35, a **beating**: 30% less work for 3 months, and a 2% chance of death;
- from 0.65, **exile**. A patron throws them out of the network. A chief throws them out of
  the tribe: a neighbouring tribe may take in their household, as it would
  refugees; if none does, they become outcasts (see Outcasts). A household that
  leaves carries 2 months of grain per adult; its fields and the rest go to a
  relative who stays or its patron. Being thrown out of a network costs no fields;
- from 0.9, **death**. Their close kin resent it.

For theft below six months of food, the most a judge can give rises with the
value taken, from exile up to just below death. A tool or garment counts for one
month, and animals for what they would feed. Beatings and adultery are likewise
capped at exile (0.85), never death. Robbing the chief is judged as
treachery. At six months of food or more, theft draws the full sentence of custom.
`--no-proportional-punishment` lets any theft, beating or adultery draw the full sentence.

In a 90-year Iron Age start (seed 3, tech pace 2, grid 6, 32 km across, capacity
75, two farming tribes), the share of convictions ending in execution fell from
292 of 1,915 (15.25%) to 72 of 1,333 (5.40%). That is 3.06 to 1.13 executions
per 1,000 person-years, estimated from yearly population counts. The share of
deaths recorded as punishment fell from 368 of 3,887 (9.47%) to 121 of 3,210
(3.77%).

An unmarried thief short by 1 food or more who isn't put to death is held to work it off,
in place of a beating or exile (**penal** bondage, see Bondage).

Conviction, right or wrong, gives people a **bad name**, slowly forgotten (half gone in
about 3 years). Patrons and possible spouses who aren't kin may turn them away,
and their network lends them less. A victim denied justice, and anyone punished for something they
didn't do, grows aggrieved, which feeds into challenges and splits.

### Crews

A thief after food asks people within reach to come along: their mates, followers
and close kin, and three others. Each agrees with a chance of 2 × readiness ×
trust × (1 - what ties them to the victim). **Readiness** adds up want (hunger beyond
0.8 months, as above), greed, grievance and a bad name; **trust** is highest between mates (0.4 + 0.6 ×
loyalty), then kin and followers, and 0.15 between mere acquaintances. At most 8
go. Tools, and animals to keep, are still stolen alone.

- Together they take all they can carry, 2 months of food each, not just what
  they lack. Each more person makes them 3% likelier to be seen, but with 3 or
  more one keeps a lookout (12% less).
- They and their children eat; the rest goes into the store of whoever their
  **leader** answers to, or the leader's own. The first to bring them together
  leads.
- Having shared a job they are a **crew** of up to 12, and steal for gain as well as from
  hunger. Someone who does no job for a year drops out, and a crew of one is over.
- After a job, members with no patron, or no love for theirs, may become the
  leader's clients (10%): a way for a thief to build a network.
- Mates never testify against each other, and a judge who is one of them makes a
  conviction 70% less likely.
- One who is convicted may **name the others**, the readier the harsher the
  tribe and the less they trust them. Those named stand trial too, and bear a
  grudge. Nobody works with the traitor again.
- When one is driven out, mates may share their exile (30% + 50% × loyalty).

**Outcasts steal** from any tribe's camp within 3 steps, up to half of all
months if everyone is ready, for which any hunger counts. They look for the most food at the least risk, never
from close kin. Being seen depends on the tribe's cohesion, its watch, and their
number, as above. If seen they get nothing, and one is killed 10% to 40% of the time, by
the tribe's ferocity. For a year after a good haul, people camped nearby may
**run off** to join them: the aggrieved, the disgraced and the hungry, sooner if
they have kin there, and never those with a store, fields or the chief's seat.

`--no-crews` has everyone steal alone, and outcasts steal nothing from camps.

### Bosses

Any head with 2 followers within reach may **order a theft**: monthly chance
0.2 × (greed + 0.3 × their people's hunger + 0.2 × their worst grudge), doubled
once they run a gang. The target is whoever keeps food outside their own
network, preferring full stores, weak ties and people they resent. At half that
chance they also send people to a camp of another tribe within 3 steps, less
often the friendlier the two tribes.

- **Who starts a gang:** someone with greed (above), a theft to their name, a grudge
  of 0.5 or more, or followers 0.4 months of food short on average. Never a sitting
  chief, a priest or a scribe. A boss who becomes chief, by a crackdown or
  otherwise, keeps the gang, and so does one who takes up an office.
- **The boss stays home**, and warband captains don't order thefts (see
  Warbands). Followers go if they are loyal, ready to steal (as for
  crews) or used to it, and without a grievance. One tied to the victim may
  refuse, and warn them: 40% likelier to be seen.
- **Pay:** the crew gets 20% to 80% of the food, by the boss's generosity, eaten
  or put on as reserves. The rest goes into the store. Good pay wears down
  grievances, bad pay adds to them.
- **Together they are a gang**, of up to 20. It is a crew like any other (above),
  but passes to whoever most of it answers to when the boss dies.
- **Leaning on judges:** a boss's people are up to 60% less likely to be
  convicted, by the boss's fighting strength next to the judge's.
- **Given away:** a caught thief may say who sent them, the likelier the harsher
  the tribe, the less loyal they are, and the worse their grievance. The boss
  stands trial and the victim bears a grudge. In another tribe it sours relations
  as well, which makes raids likelier.

**Protection.** A gang of 3 may ask someone who keeps food for a share of it, the
likelier the less generous the boss. Whether they give in depends on the strength
of the boss's people next to the victim's network, and on the victim's pride. Those who
refuse are beaten by one of the gang, which is judged like any attack.

- Those who pay hand over about 3% of their hoard a month (1.5% to 4.5%, by the
  boss's generosity), and sometimes resent it. The gang shares it like
  any takings, and stays together while anyone pays.
- The gang never robs its boss or anyone who pays. Other thieves are half as
  likely to dare, and one blamed for it has the gang after them.
- They stop paying when the gang ends or moves away, or when they feel strong
  enough. Chiefs and other bosses are not asked.

Guild members are harder to scare (threats get 60% as far), and a guild may pay
off or fight a boss its members pay (see Coinage, guilds and merchant houses).

A boss may also **shelter bandits** for a share of what they take, or fight
their leader for the road (see Bandits and highwaymen).

`--no-bosses` leaves thieves to pick their own targets.

### Crackdowns

Those a boss had robbed, squeezed or beaten hold a grudge, if they know who was
behind it. Each month someone may **call people together** against the boss (up to
30%, by how much they want to and how good the odds are, and never at worse than
0.7 to 1):

- **The chief**, the more people are wronged, the more generous the chief, and the
  stronger the gang is next to them. A chief the boss answers to, who gets a cut,
  is 70% less keen.
- **Anyone with a grudge** of their own, above all when the chief is the boss.

People come for a grudge, for the chief's word (more in a close-knit tribe), or
for a patron or relative who calls. The gang, the boss's other followers and close kin
stand by the boss, out of loyalty worn down by grievance. It is fought as a
duel with both sides' backing. A boss outnumbered 2 to 1 may give in.

- **If the boss loses**, the gang ends, nobody pays it any more, and half the boss's food
  goes to those they wronged. By the tribe's harshness and their bad name, the boss
  is beaten, driven out (and may live on as an outcast, with their people), or put
  to death. One who was chief loses the seat to whoever led the crackdown.
- **If the gang holds**, whoever led it is beaten or killed (15%). An ambitious boss
  takes the seat of a chief who tried.

`--no-crackdowns` leaves bosses to the ordinary judges.

### Turf wars

Each month a gang may go for the boss of another within 3 steps, in its own tribe
or the next: up to 30%, by the boss's greed, how many who pay the rival could
be made to pay them, any grudge, and the odds (never below 0.8 to 1). Close kin
don't, nor bosses of whom one answers to the other. The boss sends their people, led
by the strongest.

- **If they win**, those near them in the tribe who paid the rival now pay them,
  and the others are free. The rival is killed (40%), bows to them and brings the gang along
  (the less ambitious, and only within a tribe), or is left with a grudge. A dead
  boss's people remember who sent the killers, so the next boss may strike back.
- **If they fail**, some who pay them stop (30% each).
- A killing within a tribe is judged like any other. A fight between tribes sours
  relations.

`--no-turf` has gangs leave each other alone.

### Spies and informants

Someone always knows something, and some will sell it (`spies.rs`). Each month:

- **A wary chief** (relation below -0.05 with a neighbour, and 2 months of food
  to pay with) may take on someone there: a base chance of 10% a month by how little the two
  trust each other, how ambitious and clever the chief is, and how willing the
  likeliest person is. A go-between meets them where strangers come, at a tavern or a
  market, or among their own kind: someone who speaks as the chief does.
- **A boss** wants ears close to the chief (kin, followers and retainers in the
  chief's camp), and **the chief** a mouth inside each gang, a base chance of 4% a month.

Who is willing: someone owing for a game (0.3 a month of food owed, up to 3, twice
as much when it is owed to the master), aggrieved, with a grudge against whoever
they would tell on, caring more for gain than for anyone (ambition over loyalty), or
of the master's speech among those who don't share it; the poorer, the readier. One
at a time for each master and people or gang. Masters pay 0.1 months of food a month;
after 6 months unpaid an informant stops. A new chief takes over the old one's
informants abroad, and the chief's inside the gangs.

**What it changes.** An informant hears of an attack on their master's people 40% of
the time, all but always if they go along or are close to the leader, and 1.6 times as
often with a tavern where they live. Then people are up to 1.35 times as likely to turn out
for it (in every raid, border fight and conquest). A spy inside a besieged town opens
a gate 15% of the months, up to three times as often as the town starves. A boss
whose informant hears of a crackdown has the whole gang waiting (50% of the time it
is heard of); a chief with someone inside the gang goes when only half of it is about.
A spy who knows a learned craft that the chief lacks passes it on, up to 1% a month
for the cleverest, without any apprenticeship.

**Found out.** 0.8% a month, up to 60% less for the cleverest, twice as often for one
who speaks otherwise than the chief there, 1.5 times for a go-between who does, up to
2.7 times under a well guarded chief, and 1.3 times in a crowded tavern. A clever
chief may buy a spy (up to 65% of the time for the most grasping); one who cares
for nobody sells out unasked (0.4% a month, four times as often unpaid). A bought
spy tells the old master nothing true and the new one what the master's people
plan. Otherwise the spy is beaten, driven out or put to death as custom has it, and
relations with the master's people sour (0.12, twice that for a death). A boss's
informant who is caught leaves the chief with a grudge against the boss. A gang kills
someone who told on it 60% of the time, and throws them out otherwise.

In two 150-year small worlds (`--grid 6 --across 32 --capacity 75 --tribes 2
--farming-tribes 2 --tech-pace 4`, seeds 1 and 2) chiefs took on 14 and 38 spies abroad,
bosses 5 and 2 informants and chiefs 1 and 1 inside gangs. Seed 1 had 5 peoples
warned of an attack, 2 bosses tipped off, 1 gang caught short and 1 craft carried off;
seed 2 had 1 craft carried off and no warnings. Of these, 6 and 26 were found out
(none and 16 put to death, 2 and 4 driven out, none and 4 bought) and 1 sold out
unasked; 137 and 171 months of food went in wages. In a 250-year world of the same
kind (seed 1, before markets were meeting places) bosses took on 49 informants and
chiefs 27 inside gangs, 8 bosses were tipped off and 7 gangs caught short in 97
crackdowns.

`--no-spies` turns it all off.

### Murder

Violence (below) is between people who hate each other. **Murder** (`murder.rs`) is
done in secret for what there is to gain, and is much rarer: with everything to gain
and nothing to hold them back, someone tries in 3% of months. What may tempt them:

- an **inheritance** of 4 months of food or more that would come to them, family
  thought of only 0.3 times as readily as others;
- the **chief's seat**, for someone of ambition 65 or more who is next in line or
  leads 2 others;
- a **purse** of 2 coin or more;
- a **debt** of 1 month of food or more, from a game or at a tavern (below);
- a **grudge** of 0.45 or more against someone they couldn't beat;
- a **rival**: another master of the same trade, another boss, another head as strong.

Greed drives it (or, for a debt or a grudge, ruthlessness of at least 0.3), and kinship,
loyalty and the fear of being caught hold it back. Whoever can pay 2 months of food may
**have it done** over a grudge, a rival or the chief's seat, and is 5 times as ready to
as to do it themselves. They go to a crime boss, who keeps 60% and sends one
of the gang, or to anyone hard enough.

It works 65% of the time, 15% more often with **poison** (which takes physic, or
herbal medicine and healing skill of 0.35), and 8% less for each guard, down to 32%
less. When it fails the victim knows who came, and may kill them. When it works, people
ask **who gained by it**, and may well blame the wrong one. A hired killer who is
caught may give away who sent them, and a boss who paid. `--no-murder` turns it off.

### Kidnapping

A gang of 2 besides its boss, or a band of outcasts or bandits, may carry someone off
(`kidnap.rs`), up to 15% of months by their leader's greed and their hunger.

- **For a ransom**: a child from 5 up, a spouse or a sibling of someone with 5 months
  of food or coin or more, at home or in a tribe nearby. They ask for 40% of what the
  family has, at most 10, and 10% less each month. The family pays sooner the more
  they care, or gathers people and fights to free them. After 5 months someone nobody
  paid for is let go, sold or, if grown, now and then killed.
- **To sell**: someone poorer, always outside their own people, at 0.7 of the usual
  price: to slavers, an innkeeper who sells company, or a household whose customs allow it.

Only grown people are sold or killed; children are let go. Being seen at it is
likelier than for theft, and between tribes it sours relations. `--no-kidnapping`
turns it off. Kidnappings need crews or outcasts, and sales need bondage.

### Games

In a village, at a market, or where 12 grown people have gathered, people **play** for
food and coin (`vice.rs`). They keep 3 months back, and one more for each young child.
Playing makes a **habit** of it (`Sim::habit`), faster for the ambitious who care
little for tradition, and it fades by 4% a month. From 0.4 on someone also plays on
**credit**, up to 4 months of food. After 6 months whoever they owe has them bound to
work it off (from 1.5, see Bondage) or beaten. The grasping cheat, and are sometimes
caught at it. Someone who has lost everything steals more readily.

A gang boss, or anyone grasping with 3 months of food put by, may open a **gaming
house**, which keeps 10% of the stakes. `--no-gambling` turns games off.

### Company

Once a tribe has coins, grown people with nothing may **sell their company** to those
with something to spare, for 0.25 months of food each time. Nobody under eighteen has
any part in it, on either side. It feeds them, but it costs them their name where
custom is harsh and may get them whipped or beaten there, passes sickness on and leads
to children whose father nobody can name. A spouse who finds out bears a grudge.
Selling company stands or falls with coins for now (`vice::has_company`).

**Taverns** (see Beer, taverns and credit) are brothels as well: one house, one keeper.
Wherever there is a tavern and the tribe has coins, company is sold in it, and the
innkeeper keeps 30% or more of the fee. It is safer there than in the lane, which is
where it is sold when a place has no tavern. An innkeeper may buy slaves and put them to
work there, for nothing: they hate the keeper more each month, and run when they can.

Under harsh customs a chief has houses of either kind shut and fines the keeper 40% of
what they have; other chiefs take 10% of what comes in. Next to a house for games, a
tavern that sells company is shut 0.4 times as often and one that only sells beer 0.2
times. A keeper who leads a gang has that halved. That is how it goes with `--no-recourse`;
otherwise the keeper has a say (below). `--no-prostitution` leaves taverns with only beer to sell.

### Before a ruler shuts a house

A ruler who minds a tavern or a house for games does not simply take it (`recourse.rs`).
First they weigh it: what it brings them open (three years of the fee for leave to go on, as
likely as they are to sell it, the travellers who stop at a market house, and, for the
generous, what it lends to the hungry) against 40% of what the keeper has, taken once. A
house a ruler minds pays them no dues. The grasping lean to the seizure, and a ruler whose
faith forbids beer counts nothing for the house. It moves the monthly chance from 0.4 to 1.6 times.

**A warning** comes first, though the most grasping often skip it (up to 60% of the time).
The keeper has 4 months to answer, and each does what their nature has them do: the timid and
traditional shut their own door; the law-abiding stop selling company; whoever has twice the
fee may buy a **licence** for a quarter of a year's takings (at least half a month of food),
more readily sold the more grasping the ruler. It is renewed each year for as long as the
keeper can find half the fee, and a new ruler may throw it out. A ruler whose faith forbids
beer neither sells, honours nor renews one. The rest may send a **gift** to the ruler, their
governor or a priest, which makes the ruler slower to act for 2 years unless it comes out
(likelier with rivals about, or an honest taker), which counts as another warning; find a
**patron** (a noble, merchant house, temple, guild or the other innkeepers) who speaks for them
for a tenth of the takings (the other innkeepers ask nothing); or **hide** 60% of what they
have. A warning that runs out unheeded brings the ruler back much sooner, the more so the more
they mind. The generous warn three times before they act, the grasping once.

What one ruler said, was sent or let pass binds no other: warnings, gifts and the months
someone was let be end when somebody else rules. Under a lenient ruler warnings and a gift
that came out are forgotten, a shut door can stand open and company can be sold again.

**A hearing** follows, before the governor or the ruler. Regulars, debtors and kin in the camp
speak for the keeper, rivals and whoever bears them a grudge against, and a patron speaks as
loudly as a friend or three. It may end with the door left open, a secret one too once it is
found. Otherwise the keeper loses 20% of what they have for a first offence and up to 60% after
many warnings, more to a grasping judge, a harsh people, a bad name, a gift that came out or
goods that are found, and less the more speak up. It can come to everything. The keeper's
friends may go for the collectors, and either drive them off, so that the house is shut but
nothing is taken, or are beaten for it, and they hold it against the ruler either way.

**Afterwards** the keeper may ask the next ruler, an overlord or the nobles in council for half
of it back, which whoever rules them pays out of their own, up to a quarter of what they have;
go to live among another people; or keep the house behind a shut door, where fewer come and it
may be found out. A claim lapses after 20 years or with its owner's death.

In three small worlds (seeds 17, 5 and 29, 300 years, `--grid 6 --across 32 --capacity 75
--tribes 2 --farming-tribes 2 --tech-pace 2`), pooled, off (`--no-recourse`) against on:

| Taverns | off | on |
| --- | --- | --- |
| opened | 109 | 211 |
| shut with goods taken | 46 (42%) | 12 (6%) |
| shut, collectors driven off | 0 | 7 |
| shut by the keeper after a warning | 0 | 7 |
| shut at a ruler's doing, all told | 46 (42%) | 26 (12%) |
| months of food taken, middle and most | 11 and 79 | 27 and 229 |
| months of food taken, all told | 790 | 584 |

By world the share shut at a ruler's doing went from 45% to 13% (seed 17) and from 36% to 16%
(seed 5). Seed 29 opened no tavern without recourse and 22 with it, none of them shut. Fewer
keepers lose anything, but those who still do are richer and lose more. With houses for games
counted in, rulers gave 169 warnings. After them 13 keepers shut their own door, 15 bought
licences (1 later thrown out), 56 sent gifts (12 found out), 57 found patrons and 30 hid goods.
There were 32 hearings: 7 let off, 17 houses shut with goods taken (10 for less than the flat
share) and 8 where the crowd drove the collectors off. Of 5 appeals 3 were heard, giving back
60 months. 1 keeper left and 2 went on in secret.

Those worlds coined no money. In one that starts in the Iron Age (seed 17, 120 years,
`--start-age iron`), where company is sold, rulers rarely moved at all: without recourse 3 of 67
taverns were shut (4%), with it none of 39 had goods taken and 2 were shut by their keepers
(5%), 1 gave up company and there were no hearings.

The report has the lines `Before a ruler shuts a house:` and `When one does:`, and `--csv` adds
`keeper_warnings`, `licensed_houses` (now), `houses_seized` (shut with goods taken),
`food_seized` and `food_given_back`.

### Thieves at court

Whoever lives off a chief is near all the chief has: scribes, priests, smiths and
fighters, and the grown family at the same hearth (`court.rs`). The grasping and the
aggrieved help themselves to up to 5% of it at a time, and at most 1.5, if the chief
has 4 or more. The likeliest does so in 10% of months. Scribes do so more, and hide it.

What someone has taken adds up, and the more it is, the likelier it **comes out**:
sooner to a clever chief or one with an honest scribe. Some hear of it in time and flee
the tribe with what they have (35%). Otherwise the chief has someone tried for all of it
at once, a quarter of the time the wrong one. The guilty lose their office and are
sentenced harder than a common thief. `--no-embezzlement` turns it off.

### Grudges and violence

People hold **grudges** against someone in particular: a thief who got away with
it, whoever had them punished for nothing or denied them justice, whoever beat
them, and above all whoever killed a relative, as far as they prefer kin. Children
remember too, and can act once grown. A grudge halves in about 4 years, or
sooner if the two live out of each other's reach.

Each month someone may **attack** the person they resent most in their tribe.
Ambition and hunger make it likelier, and a relative's death 2.5 times as likely
as anything else. Kinship, loyalty to their own network, being the weaker one,
and the judge (chance of being seen times harshness) hold them back. Pregnant women
and new mothers neither attack nor are attacked. It is settled as a duel: the loser is beaten,
and dies 6% of the time, or 40% when it was about blood.

An attack is **judged** like a theft, by the same boss and with the same
favouritism. It is noisier, so likelier seen. If nobody speaks up after a killing, the
dead's kin accuse whoever bore them a grudge, who may be innocent; some killings are
never solved. The price is 1 month of food for a beating and 6 for a life, and a killing is
punished more harshly than a theft (0.25 more). Seeing it punished takes most of a grudge away.

### Feuds

Revenge for blood brings both families in: close kin by loyalty and kin
preference, and clients by loyalty. Nobody related to both sides joins. If the
killer is out of reach, a relative of theirs may do. Those hurt or bereaved can strike back
in turn, and once they do it counts as a **feud**. Revenge also crosses borders,
where nobody can judge it and where it sours relations: the kin of a poacher killed on a
neighbour's land may go after whoever stood watch.

A feud ends when a boss both sides answer to makes them stop (likelier in a
cohesive tribe), when the side that took more lives pays for them (likelier if generous, and
if its store allows), when the two sides end up out of each other's reach, or when the
grudges have worn off.

The **weaker family may get out of the way** (up to 6% a month, by the gravity of the
grudge and how outmatched they are; twice that once both sides have struck, half if
there is a boss who could still settle it). Close kin, clients and spouses go together,
but never the chief's own family. They first move to a camp out of the
other's reach. If there is nowhere to go, or they end up within reach again, they leave to found a tribe
of their own, if at least 4 adults go and 4 stay. Camps with a feud between them don't join up in the
good season unless one is too small to stand alone.

How common crime is, on the usual map (12 runs of 150 years, 4 of 300):

| | 4 farming tribes, 150 | 300 | foragers, 150 | 300 |
|---|---|---|---|---|
| reached 45 and never stole | 81% | 70% | 38% | 31% |
| thefts a year per 100 adults | 0.6 | 1.0 | 2.8 | 3.3 |
| gangs in a run | 15 | 59 | 18 | 44 |
| crackdowns in a run | 6 | 28 | 4 | 8 |

Foragers go hungry far more often, so more of them steal.

Over 24 runs of 200 years, people in mild tribes attacked someone 0.72 times a
year per 100 adults, against 0.52 in harsh ones. Feuds began 0.22 times a year per 1,000 adults
under a chief and 0.13 without one, though time without a chief is rare. People who
ever attacked someone raised fewer children than those who never did (3.4 against 3.6).

`--no-crime` turns off theft and violence alike for experiments.

The report has a line each for `Murders:`, `Kidnappings:`, `Games:`, `Company for sale:`
and `Thieves at court:`, and `--csv` adds `murders`, `kidnapped`, `hostages`, `staked`,
`gaming_houses`, `company_workers` and `embezzled`. All of this,
slavers, tolls, mercenaries and beer included, draws from one stream of its own
(`World::vice_rng`), so that switching all of it off gives the worlds there were
before it.

### Avengers who go together

Going for a killer alone is held in honour, and it is how every feud begins. But a strong man with people around him could kill hundreds who came for him one at a time. So avengers learn (`avengers.rs`). Each feud keeps count of those of either side who
fell going for the other, and everybody knows how many avengers someone has killed in any feud (`World::felled`). When the larger of the two reaches someone's patience, they **don't go alone** any more. Patience is 1, and up to 3 more for ambition and
tradition, 1 for high birth and 1 for being 40 or older: 2 or 3 dead for most people, and 6 for the proudest.

Then they **call the kin together**: whoever mourns the same dead or is in the same feud (1.2 times what it weighs on them), close kin, cousins, uncles and aunts (0.6 of what closer kin do), clients of theirs or of the other mourners (0.5 of loyalty), gift partners (0.4), and
warband and gang fellows (0.7). At most 24 come along, and nobody tied to the other side. They reckon with whoever **can be seen** to stand by the target: close kin, clients and sworn fellows, half as readily if they live in another camp, and guards 90% of the time. They need 1.1 times the strength of those, less
0.6 for the proudest, and look round once more at who really turned up.

**The hunted know it.** Once there is a feud or an avenger has died going for them, more turn out than could be seen: cousins, gift partners, those on their own side of the feud (1.2 times what it weighs on them) and their clients, and, if the party comes from outside the camp, the neighbours (0.2 of loyalty). As with the kin who can be seen, those of another camp come half as readily. At most 24 turn out, and nobody stands against their own kin or against those they mourn with. Avengers can't reckon with any of this, so whoever goes for somebody well connected, or into another camp, may walk into more than they brought.

If they go, it is settled like other fights between groups: the strongest of each side in front, with everyone else behind them. So a strong guard or brother steps in front of a weak target. If the party wins, the target is killed 75% of the time, and whoever stood in front of them is left beaten. Everyone else on either side falls with a chance of 20% times the other side's share of the
strength there, twice that on the side that loses. The chronicle tells it as one event: *7 of the kin of X came for Y, but 10 had turned out to stand by them, Z in front, and beat them off; one of those who came fell*. The one who struck the blow is judged for it. The dead on both sides are mourned, so a feud can go on from there.

If they are **too few**, they look for another way, and don't go:

1. a judge both sides answer to ends the feud, 40% of the time in the most cohesive tribe;
2. the target's household pays blood money, up to 60% of the time for the most generous and sooner under a written law, with half its store at most if more is owed;
3. they pay for a murder (see Murder), 30% of the time for the humblest if they can afford it and somebody will;
4. else they wait, and the grudge loses a fifth each time.

Without any of this (`--no-feud-parties`), one person could kill 74 who came for them in a small world, and 164 in a full-size one. With parties but only the kin who could be seen standing by the target, the parties won 8 times in 10. With the rally, they win about half the time, though nothing sets the odds. Measured before and after the rally, over 700 years in 8 small worlds (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2`, seeds 1 to 8) and 400 years in 2 full-size ones with 4 farming tribes (seeds 6 and 8):

| | small, before | small, after | full size, before | full size, after |
| --- | --- | --- | --- | --- |
| parties | 1,019 | 1,360 | 318 | 393 |
| in each, on average (most) | 7.1 (18) | 7.1 (22) | 5.2 (14) | 5.7 (16) |
| standing against each, the target too | 3.6 (17) | 7.0 (22) | 3.0 (11) | 5.3 (16) |
| won by the party | 83% | 50% | 77% | 54% |
| killed: those they came for | 623 | 510 | 184 | 157 |
| killed: others standing by them | 538 | 1,062 | 126 | 208 |
| killed: avengers in parties | 565 | 1,370 | 148 | 308 |
| killed: avengers alone | 5,790 | 5,362 | 3,979 | 3,309 |
| most avengers killed by one person | 9 | 8 | 6 | 6 |
| violent deaths over a grudge, all told | 15,352 | 15,270 | 10,935 | 9,845 |
| people in the end | 20,888 | 17,849 | 34,187 | 29,334 |

A fight now costs both sides more, yet in all no more die over grudges. Fewer people were left at the end of these runs, though single worlds differ by far more than that (the small ones end with anywhere from 307 to 4,422).

The report has a line `Avengers:`, and `--csv` adds `avengers_fell_alone`, `avenging_parties` and `avengers_waited` (all so far). `--no-feud-parties` turns it off, and so does `--no-crime`. Rolls are on `World::feud_rng`, but for trials and murders.

## Beer, taverns and credit

### Beer

Whoever knows cultivation and pottery and has grain to spare soon finds out how to
**brew** (`Tech::Brewing`, `brewing.rs`). Beer is made of grain nobody needs: what a
household has beyond 3 months and its seed, or a head has in store beyond 3 months for
all who live from it. It is worth 1.7 times the grain, and 3% goes sour each month. In
each camp one person who can brew keeps 1.5 to sell. Keepers of taverns and chiefs who have
none buy it from other camps, one month's grain at a time, and merchant houses carry
it like ore.

**Feasts.** In the 4 months after the harvest a chief with beer enough (0.06 for each
of at least 8 guests) may have everyone in to drink, once a year. Guests lose 0.12 of
grievance and 30% of any grudge against the chief, and up to 2 friendly tribes who are
asked think better of them (0.04). Only a chief of ambition 65 or more feasts when a
quarter of the people's food is lacking, and the hungry hold it against them.

**Faith.** Once anyone in the world brews, a new or reformed faith may forbid beer
(`Taboo::Drink`, see Belief). Its people drink 40% less, up to not at all as the
taboo custom rises. They don't brew or keep taverns, their chiefs shut taverns and
give no feasts, and each year they think up to 0.05 less of neighbours who drink.

### Taverns

In a village, at a market or at a gathering, someone who can brew, has 5 months of
grain and could count on 8 guests may open a **tavern** (`taverns.rs`). Each month 20% of
grown people come by, and more the more they have come to need it (`Sim::thirst`). They
pay 0.08 months of food for beer from 0.05 of grain. It takes 0.04 off their grievances,
and guests who sit together often drink on an old grudge (20% less of it). Now and then
they fight instead. Someone who drinks as hard as can be does 25% less work. A tavern
makes games and company in the place 1.25 times as common, and its keeper is the first
after a gang boss to open a house for games. Once the tribe has coins the tavern is where
company is sold (see Company).

### The innkeeper's credit

A tavern's keeper has grain in the house and knows everybody, so a village borrows
there (`tabs.rs`). A network feeds its own on credit (see Food) and merchant houses
sell to the rich on it, but the innkeeper lends to anybody.

- **What for**: a drink, up to 0.6 in all; up to 1 month of food at a time for a
  household that has run out; and up to 1.6 of seed in the month before sowing. Those
  with coin buy the food and seed with it, and owe only what it doesn't cover.
- **How much**: up to 1.5 months of food and 0.6 for each plot, as far as 5, times
  their good name (infamy, loyalty), and half as much again if the keeper can write.
- **At what interest**: a quarter on top at once, and 20% more on all that is owed for
  every year. Kin pay neither, and coin buys food for what it is worth. Where loans have a price (see What it
  costs to borrow) a year's interest at that rate goes on top at once instead, and again for every year.

Debtors pay whatever grain they have beyond a month's food and their seed, so mostly
at the harvest, and that is what the keeper brews from next. After 15 months:

1. their **patron** pays for them out of the store, and is owed it instead;
2. the keeper takes a **plot** for every 3 owed, from 1.5 on, but never their last;
3. someone who still owes 2 or more is **bound** to work it off (see Bondage), unless
   the chief of a tribe of equals lets them off;
4. after 36 months the keeper gives up, tells everyone (0.15 infamy) and bears a grudge.

While either the debtor or the keeper is bound, a tab accrues no yearly interest and is
written off once it reaches 36 months (without adding infamy or a grudge). No tab
compounds on or after the month it is written off. Across three 400-year small worlds
(`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2`, seeds 1, 7, 42),
this dropped interest-to-lent from 30% to 23% (seed 1), 75% to 38% (seed 7), and 18% to
20% (seed 42), and changed write-off losses from 271/626/50 to 103/442/109 (most owed to one
keeper: 34/38/14 to 16/109/22; seed 7 lent 1,797 across 446 loans).

A widow or widower owes what the dead owed, and a keeper's eldest or spouse collects
what the dead was due. A debtor who can't pay may see to it that the keeper is dead
(see Murder).

### Who stands behind an innkeeper

Someone half the village owes needs backing, both to be paid and to stay alive
(`dunning.rs`). From 6 months on a debt of 0.5 or more is called in, unless it is kin's:

- **By a judge.** The keeper takes the debtor before the nearest head they both follow, or
  the chief (25% of months), who finds for the keeper 90% of the time, less for their own
  kin, if they are sore at the keeper, or if their faith forbids beer. The debtor pays
  all but 0.3 months of food a head and their seed, whoever they follow pays the rest
  if they can, and the judge has a tenth. From then on **everybody knows of the debt**. It
  would be owed to the keeper's heirs just the same, so nobody kills to be rid of it.
- **By a gang.** A keeper who is owed 2.5 or more in all may pay a boss for protection, at
  the usual dues (see Bosses). If there is no gang about, a grasping head gathers one for
  the pay, or the keeper arms their own followers. The grasping do this at once; others
  only when there is no chief, the judge sent them away, or a year has gone by and the
  debtor still hasn't paid. The gang calls on late debtors in 30% of months. The
  frightened pay as they would a judge, and the gang keeps a quarter; the others are beaten
  and resent it. With a gang behind them a keeper is 0.35 times as tempting to murder over a
  debt, and has the equal of 2 guards at the door.

When an innkeeper is murdered, those who owed them are among the first suspects.

`--no-brewing` turns off all of this. The report has the lines `Taverns:`, `Tabs:`,
`Debts:` and `Beer:`, and `--csv` adds `taverns`, `evenings`, `feasts`, `tavern_loans` (so far) and
`owed_to_taverns` (now).

## Trade, roads and markets

Camps barter what they can spare for what they lack. Until coins are worked out
there is no money, only food and what things are worth; after that buyers pay in
coin too, prices differ from market to market, and merchant houses trade on the
difference (see Coinage, guilds and merchant houses). Nothing moves by itself: someone walks over and walks
back, the path wears into a road, and camps on roads become places to meet.
Trade needs camps (`--no-trade` or `--no-camps` turns it off), and outcast bands
take no part in barter. It draws from its own random stream (`World::trade_rng`).
Ore, bullion and salt are bartered and robbed like other loads, and salt cuts what
is lost on the way (see Mining, metallurgy and salt).
On a terrain map the ground, rivers, bridges and boats change what a step costs
and what is lost on it; the figures below are for flat, dry ground (see Terrain,
hex map and rivers).

**Stalls.** A camp's buying power is one person's spare food, the largest there
and at least 1: grain beyond what their table needs until the next harvest and
their seed, or store beyond 2 months' food for those who live from it. What a camp
can sell:

- a **spare** (someone holds two or more of a thing), or one **made to order**. A
  maker must know the technique, not be too hungry (food debt under 0.7) and not
  have travelled this month, and have crafting skill of at least 0.3 or be a smith
  (anyone with `--no-skills`). Heavy gear needs a smith, war preparation, and the
  food for materials in their network's store, and comes off the anvil one month
  in every `ceil(work)`. Making costs the maker 0.3 months of food and their
  network the materials. Woollens take 1 wool.
- **wool**: 2 at a time, from someone holding 4 or more, worth 0.6 each.
- **cloth**: a bolt at a time, plain or dyed (see Cloth).

A camp wants what someone there lacks and can use (heavy gear only for those who
go to war), the payer first, and wool for someone who can weave, has less
than 1 and no woollens. A thing is worth `1 + 0.6 × work + materials` months of
food, woollens 1.2.

**Who goes where.** Each month, in random order, each camp looks for the best
partner (two, if it is a market), ranking them by the worth of what could be sold
either way, times `1 + the seller's mean hunger`, times how much they like to go
there. Nothing under 1 food is worth a journey. It then sends someone with a
chance of 40%, or 80% for markets and camps with a mean hunger over 0.1.

- **Reach**: 4 steps, 6 for a camp that writes (someone there is literate, or
  the tribe's records are at 0.25 or more), and 2 more over land for a camp with
  a horse (see Horses and chariots).
- **Liking**: `1 / (1 + 0.1 × steps)`, times 1 plus 0.3 for a market, plus, for
  another tribe, 0.3 times any friendly relation and 0.25 for overlord and
  tributary.
- **Other tribes**: none below a relation of -0.2 (-0.5 between overlord and
  tributary). People also need an introduction: a gift partner there, a relation
  of 0.1 or more, a tribute bond, writing, or a market on a tribe not hostile
  (0 or better).

**Porters** are one for every 2 food, up to 4, from the camp: adults who are not
sworn off fights, bound, beaten, the chief, too hungry (food debt of 1 or more)
or already on the road this month. Whoever has something to sell goes first when
selling, or whoever pays when buying, then the strongest. Each carries 2 food's
worth, 3 where a wheel master lives, and 1.35 times that with pack horses. The dearest things are taken first, as far
as the buyer's food and the porters go, and no one makes more than one.

The buyer pays in full. The seller gets the price less what bandits take and what
is lost on the way, eats from it and feeds spouses and children, and stores the
rest. **Loss** is 5% for each step, halved on a full road (in proportion on a
lesser one), halved again with the wheel and cut by 30% with pottery, at most 90%.
Every traveller spends 0.01 months of food for each step. A deal warms the two
tribes by 0.01, up to a relation of 0.5.

**Roads.** Every traveller wears 0.012 into each parcel on the way, up to 1.5. At
0.15 there is a **track**, at 0.5 a **road**. Wear fades by 2% a month and
anything under 0.005 is gone. Travellers take the cheapest path: a step costs
`1 / (1 + 1.5 × wear)`, plus 6 times the risk of the parcel entered (see below).

**Markets** are camps (not of outcasts) in a village or town, or on a parcel
with wear of 0.25 or more. Where several tribes share one, it belongs to the one
with most people there.

**Fear of the road.** Each parcel has a **risk**, raised by robberies and fading
by 8% a month. A path's danger is `1 - Π(1 - 0.6 × risk)`. Above 0.1,
travellers want company: up to 4, more the worse it is. Fighters and the sworn
from their tribe camped there or next door go along, for 0.1 food each (at most a
quarter of the load), and cut the danger to 0.4 of itself. Failing that, others
from the camp come, which leaves 0.7. They go if `danger × 0.6 × what they carry
+ fee` is no more than they stand to gain: 0.15 of a gift's food, or for barter
0.3 of the price. Otherwise they stay at home. Tribute, and the price of a slave
once the sale is made, always go.

**Other traffic.** Gifts to hungry partners, tribute and the price of slaves sold
abroad travel the same way, wear the same roads and can be robbed. Barter,
gifts, tribute and slave sales also put their carriers in contact with someone
at the other end, which can spread sickness (see Sickness). Gifts and the price
of a slave are carried by porters like any others, the giver or seller first if
fit; with nobody fit to go there is no gift and no sale. Someone who dies on the
way with a gift gets no prestige or credit for it.

### Ships

Boats are a matter of knowing how: a tribe where enough people do crosses two parcels of sea at a time,
with what they could have carried on foot. Sails and ships are things (`ships.rs`,
`World::ships`). They lie at a camp on the coast and belong to its people, or to a
merchant house there.

| | Boat with a sail | Merchantman | Galley |
| --- | --- | --- | --- |
| Takes someone who knows | sailing | shipbuilding | shipbuilding |
| Months of free time to build | 1.5 | 8 | 10 |
| Bolts of cloth | 1 | 3 | 2 |
| Timber, in parcels of woods | 0.1 | 0.4 | 0.5 |
| Crosses, parcels of open sea | 5 | 12 | 12 |
| Holds, next to what its people could carry | 3 times | 8 times | no goods |
| Hold limit, months of bulky cargo | 30 | 100 | 22 |
| Lasts, years | 12 | 25 | 20 |

**Building.** Where two grown people in a camp on the coast know how to sail, they lay a keel with a 15% monthly
chance, if they have the cloth and the timber, one at a time. Everyone there who sails gives it up to 40% of their
free time. They want a boat with a sail for every 6 of them, up to 3. A merchant house with 10 coins pays 5 for a
merchantman of its own, and a people builds one for every 80 of them besides. A chief of
ambition 60 or more, or with an enemy, has a galley built where they camp, up to one for every 60 people. The first boat with a sail in a place comes before all
of these, and galleys after merchantmen.

**Trade.** Whoever has a ship at either end deals with any coast it can cross to, however far that is
on foot, as if a parcel of sea were half a step. That goes for barter, merchant houses, gifts, tribute and slaves.
They pass no tolls or highwaymen out there, a merchantman takes twice as many kinds of
wares, and a parcel of sea spoils 30% of what a step on land would.

**Storms.** Each parcel of sea sinks a boat with a sail with a chance of 0.12%, a merchantman half as often, and
2.5 times as often in the lean half of the year. 30% of the load is saved, and each on board drowns with
a chance of 35%.

**Far coasts.** A crowded people also settles beaches that it can sail to, if they are better than anything next door.
And one with a galley raids camps on coasts it can row to, or a step inland, like riders do on land. It doesn't take land there.

**Hold limits.** Each hull has a fixed ceiling on bulky cargo in months of food-equivalent weight (`Hull::hold()`: 30 for a sailing boat, 100 for a merchantman, 22 for a galley). Coin, silver by weight, and fine luxuries weigh nothing. Sea raids, off-map fleets and danegeld, public-works chest sacks, speculation hoards, merchantman calls (across all ports of call) and outbound ventures, ship-carried grain caravans and barter loads (including bulky in-kind payment), and unshipped boat raids in piracy all stop at that hold; what does not fit stays with the owner. `Wares::Goods` merchant-house ventures are valued rather than weighed and are not capped by the hold, `surrender` stays uncapped when a town opens its gates, and `piracy::board` lifts coin and valuables via `money::lift` outside the bulky hold. At `Hull::Galley.hold()` = 22, the theoretical hold ceilings are 44 months of food for 2 ships and 66 for 3 ships (earlier seed 108 sacks were 1,907 and 1,680 months of food before the fix).

A ship whose people move goes along if it can. Otherwise whoever camps there next
has it, and without anyone it rots five times as fast. There are no pirates yet.

Eight worlds of 700 years, picked from those that come to work bronze, set their first sail in year 220 to 500,
and six of them built ships from year 340 to 530 on. There merchantmen made 70 to 2,000 voyages and galleys
3 to 28 raids, and up to 30 ships went down. Hardly anyone settles
where only a sail goes, one parcel in two or three worlds: islands lie within reach of a paddle.
Worlds are about as populous as without ships (1,370 people a year against 1,280, within what luck does).

The report has a line `Ships:`, `--csv` adds `sailing_boats`, `merchantmen` and `galleys` afloat, and the live
view draws them at anchor and under way. `--no-ships` turns all of it off, and so do `--no-cloth`,
`--no-camps` and `--no-terrain`. Rolls are on a stream of their own (`World::ships_rng`).

### Kilns, law and stone

What towns and states are built with (`civic.rs`), seven techniques in all:

| | Age | Builds on | Comes to |
| --- | --- | --- | --- |
| Kilns | Copper | pottery, fire | anyone, sooner in a village or town |
| Weights and measures | Copper | granaries | peoples with markets |
| Written law | Bronze | writing | people of letters under a chief |
| The alphabet | Iron | writing | people of letters |
| Bureaucracy | Iron | written law, weights | those under a chief, 60 or more, who keep records |
| Paved roads | Iron | masonry | masons with a road to pave and iron for picks |
| Aqueducts | Iron | masonry, sanitation | masons in a village or town, with iron |

All but the first two are learned crafts, which pass from masters to apprentices.

**Kilns.** Smiths need 30% less charcoal, and find out 1.5 times as soon what fire does to ore. Houses other than
huts wear 40% more slowly, and drains are dug 1.3 times as fast.

**Weights and measures.** Where both sides go by them, people come to deal 1.3 times as often, and
a merchant house sets out for 30% less gain. Coins are thought of 1.5 times as soon.

**Written law.** The chief of a chiefdom with records of 0.4 has the law written down, with a chance of 4% a month.
From then on a judge can favour a relative or a friend by only 40% of what they would, sentences stray
40% as far from custom, someone accused on suspicion alone is convicted half as
often, and those who lose hold it against others 40% less. Blood money ends feuds five times as readily, and a shared boss 1.5 times.
The next chief is bound by it as well. When records fall below 0.1 it is forgotten, with a chance of 1 in 120 a month.

**The alphabet.** Up to 15% of the grown-ups learn to write instead of 6%, and apprentices learn it 1.4 times as easily.

**Clerks.** A chief with records of 0.4 and somebody who knows how to run things has them run by clerks. Distance costs
40% as much when tribute is collected, titled land brings 1.5 times as much, and a faction is 40% less likely
to leave. They also see to it that the chief feeds whoever works on roads and aqueducts, if there is enough put by.

**Paved roads.** One parcel at a time, the most travelled road is paved, by people who camp within two steps,
with up to 30% of their free time: 5 months of work. It never grows over, is a good deal faster, and saves
40% of what else goes to waste on the way.

**Aqueducts.** 40 months of work bring water to a town. 35% more people can live there, and 40% less of their waste stays. Without
a mason on the land, both go to ruin in 20 years.

In eight worlds of 700 years five came to write. In four of them law was written down by the
year 390 to 424, and three of those ended with 9 to 16 peoples under a written law, 7 to 14 run by clerks, 150 to 220 parcels paved and
23 to 99 towns with an aqueduct. Worlds are as populous as without (1,340 people a year against 1,290).

The report has a line `Law and stone:`, `--csv` adds `written_laws`, `clerks`, `paved` and `aqueducts`, and the live
view draws paved roads in grey stone and aqueducts as a row of arches, and says whose law a people lives by. `--no-civic` turns all of it off, and so does
`--no-advanced-tech`. Rolls are on a stream of their own (`World::civic_rng`).

### Libraries, scripture and treaties

What a people that writes does with it beyond keeping accounts (`letters.rs`).

**Libraries.** In a village or town with a scribe and records of 0.4, what the masters of the learned crafts know is written
down, a craft at a time (8% a month). Apprentices learn what is in it 1.3 times as readily, and those who camp by it have up to
30% more ideas. When the last master of a craft dies, the cleverest of those who read and know what it builds on finds out again how it was
done, with a chance of 3% a month. Raiders who read take the scrolls along (70%), others burn them, the fiercer the
likelier. Where records fall below 0.1 they rot. The scrolls of a people that is gone go to whoever has its land and can read.

**Scripture.** A priest or scribe writes down what the faith teaches. People leave such a faith half as readily, it shapes them
1.4 times as much, and devout traders win over some of those they deal with. Whoever breaks with it and can read has a book of
their own from the start.

**Treaties.** Two chiefs who get on, both with records of 0.3, swear peace. It takes away 75% of the will to attack,
relations cool no further than 0.15, and tolls between them are halved. It holds when both are dead, until somebody marches:
that costs them 0.3 with the other side and 0.1 with everyone else who has sworn a peace. Tribute under a written pact is owed
even while the overlord has no chief.

**Ruling by the book.** Clerks count people, slaves and plots every ten years, and thieves at court are found
out 1.5 times as soon. In their first three years, a chief under written law may strike off what people owe, the likelier the more generous: tabs, loans from neighbours, debts and debt bondage. Lenders hold it against the chief.
Records kept for 20 years are a history: whoever is close kin to the last chief finds more followers. Those who read, or
follow someone who does, give up their tongue half as readily.

In eight worlds of 700 years seven came to write. They swore 40 to 291 treaties, of which 7 to 85 were broken and
three in four outlived both who swore them, and had 9 to 16 libraries at the end of 24 to 121 started. Up to 29 crafts were read up again. Worlds are as
populous as without (2,210 people in the last 50 years against 2,050, which is luck).

The report has the lines `Scrolls:` and `Treaties:`, `--csv` adds `libraries`, `treaties` and `scriptures`, and the live view shows a
people's library, whom it has sworn peace with, and when it was last counted. `--no-letters` turns all of it off, and so does `--no-writing`. Rolls are on a stream of their own
(`World::letters_rng`).

### Schools of physic, law and philosophy

`academies.rs` lets a town that writes keep a school. A Town parcel with a library and five grown people who read may get one when someone there has 8 months of food to spare and a reader of 55 wits or more will teach. The chance is 4% a month at the most, scaled by the patron's generosity and the master's wits. The patron gives up to 6 months of food. A master who has mastered physic teaches physic, one who knows written law teaches law, where the people has no such school yet, and anyone else teaches philosophy.

The master takes 0.3 months of food a month from what the school keeps, which loses 3% a month, or lives off coin patrons hand over. The well-off of the town give a tenth of what they can spare as their generosity, wits and ambition take them, and get prestige for it. A school whose master has gone 24 months unpaid closes, sooner when the master is hungry. So does one that loses its library, its village or town, or its last fit teacher. A graduate who is fit takes over first.

Four students at a time study for three years. A student is a grown reader under 37 who pays 1.5 months of food or has 70 wits. Readers of neighbouring peoples that are in touch and not on bad terms come too, half as readily. A graduate learns the school's crafts that the master knows and they are ready for, such as herbalism and then physic, or written law, and one craft out of the library.

A physician of the schools at a sickbed leaves 60% of the danger that any physician leaves, and 50% in childbirth. Their skill counts as it does for other healers. A household that does not share their hearth pays 0.3 months of food, and sends for one only with four fees put by. Where the people has a jurist of the schools, theft at the chief's court comes out 1.5 times as soon and the wrong one is blamed 30% as often. Under a written law, a lender's trust in what is written rises by 0.15.

A philosophy master who holds the gods lightly, with devotion of 0.55 or less, wears down devotion and care for taboos in their students by up to 0.004 a month, and in the town's readers by 15% of that. A chief of devotion over 0.7 may shut such a school, at up to 3% a month and twice that in a temple-state. With harshness of 0.6 or more, they may put the master to death; otherwise the master is driven out. Students and philosophers of the school hold it against the chief.

The report has a `Schools:` line and the CSV has `schools`, `school_students`, `school_physicians`, `school_jurists`, `schooled_patients`, `schooled_births`, `school_deaths_averted`, `schools_failed` and `schools_shut`. `--no-academies` turns it off, and so does `--no-letters`. Rolls are on `World::academies_rng`. Hooks are in `disease::fall_ill`, `life::aging_stage` (one line, for childbirth), `court` and `interest::enforced`.

Small worlds used `--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2 --tech-pace 4`. Figures are off → on. "Expected deaths spared" sums what each attended patient's danger was, less what was left of it.

| Seed | Years | People alive | Schools founded | Graduates (physic / law / philosophy) | Sick and births attended | Expected deaths spared | Deaths in childbirth | Mean taboo, faith at the end |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 300 | 3,158 → 3,721 | 0 → 11 | 0 → 9 / 19 / 56 | 0 → 4,301 and 285 | 14.5 | 337 → 295 | 0.29, 0.92 → 0.14, 0.77 |
| 7 | 250 | 1,249 → 1,305 | 0 → 4 | 0 → 0 / 0 / 11 | 0 | 0 | 96 → 112 | 0.61, 0.87 → 0.61, 0.87 |

The first school in seed 1 came in about year 150. Four closed for want of patrons and six lost their library, town or master. Patrons gave 1,961 months of food, 41 of the 121 students came from other peoples, and physicians took 1,329 months of food in fees. With a jurist about, 49 thefts at court came out. No chief shut a school in either run. The worlds part ways once the first school opens, so the whole-world counts differ for many reasons. With the feature off, 120-year runs of seeds 1 and 7 at `--tech-pace 4` matched a master build byte for byte in the report and CSV.

### Composite bows, armor of metal, cavalry and engines

Four learned crafts of the Bronze and Iron Ages (`arms.rs`):

| | Age | Builds on | Comes to |
| --- | --- | --- | --- |
| Composite bow | Bronze | bow, husbandry | herders, most of all nomads and those with horses |
| Bronze armor | Bronze | armor, bronze weapons (or ironworking) | smiths who have cast ten blades or more (bronze, iron, or steel) |
| Cavalry | Iron | horsemanship | peoples with horses and somebody who forges bits |
| Siegecraft | Iron | masonry, wheel | masons whose people work iron |

A **composite bow** is worth 30% in a fight, where a plain one is worth 15%, and another 15% from a horse or a chariot. It takes 4 months
and no metal, and hunts as well as the plain one, which nobody makes any more who can have it. **Bronze armor** is worth 55%, where leather is
worth 30%. It takes 8 months and as much metal as two swords, so a patron orders it for themself, for nobles and for their own sworn.
**Mail** (45%, 5 months, no tin) comes with it to those who work iron, and goes to any client. Anyone can wear either.

**Cavalry**: riders fight 1.75 times as hard on open ground, 1.5 times in hills and 1.05 times anywhere else, where chariots make 1.65, 1.25 and 0.9 and
untrained riders 1.35, 1.2 and 1. A people that has it builds no more chariots. **Engines** leave 40% of what a wall is worth
to a people that is to be conquered, if twelve or more come to use them. They play no part in raids.

In three of eight worlds of 700 years people came to cavalry, 23 to 33 peoples in each at the end, and the side that had it won 83 to 86% of its
battles. In two they came to engines as well, which were brought before a wall 23 times and broke it 20 times. In the furthest along (world 8) 1,660
coats of mail had been made against 197 suits of bronze; in no other more than 80. Three worlds never came to so much as a composite bow.

The report has a line `War gear:`, `--csv` adds `composite_bows`, `bronze_armor`, `mail`, `cavalry` and `engines`, and the live view says what a people goes to war with.
`--no-arms` turns all of it off, and so do `--no-advanced-tech` and `--no-war-prep`. Rolls are on a stream of their own (`World::arms_rng`).

**Iron Age catch-up and armor lockout (#176).** Three small bugs used to leave peoples in the Iron Age stuck without bronze armor, mail or missed earlier crafts: `arms::use_for(Tech::BronzeArmor)` counted only `Artifact::BronzeWeapon`, so switching to iron or steel blades killed the trigger; `tech::can_learn` required `BronzeWeapon` even for smiths who already knew `Ironworking`; and `eras::factor` dropped the catch-up multiplier back to `1.0×` on entering the Iron Age because `Era::Iron.usual()` is `f64::INFINITY`. Now bronze, iron and steel weapons all count toward `BronzeArmor`, `can_learn` accepts `Armor` with either `BronzeWeapon` or `Ironworking` (leaving `Era::Bronze` placement and `eras::knowable` unchanged), `arms::can_work` still requires `BronzeWeapon` for `Artifact::BronzeArmor` and `Ironworking` for `Artifact::Mail` (so iron-only smiths forge mail without casting bronze plate), and `eras::catch_up` keeps flat `BEHIND_ONE` (`3.0×`) for one era behind and `BEHIND_TWO` (`5.0×`) for two or more once a people reaches the Iron Age. With `--no-tech-eras --no-arms` (seeds 1–2, 120y small worlds), fingerprint, report and CSV stayed byte-identical (`db2b4e68`, `9bc9b602`); parity is guaranteed only when both flags are off, since with `--no-arms` omitted `can_learn` and `use_for` can still change once a people knows `Armor` and `Ironworking` without `BronzeWeapon`. On two 120-year small `--start-age bronze --tech-pace 4` worlds (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2`, starting without `BronzeArmor`):
- Seed 1 reached the Iron Age in year 47 in both runs: before, `bronze armor` was never invented (`0` plate, `0` mail) and `physic` was missed; after, Lija of the Ksanume worked out `bronze armor` in year 51 (`0` plate made, `63` coats of mail made, `4` held, with `0` bronze weapons left) and `physic` arrived in year 89 (`calendar` moved from year 54 to 94).
- Seed 2 reached `ironworking` late (year 110) and had already found `bronze armor` in year 17 in both runs: `19` → `21` suits of bronze plate made (`13` → `14` held) and `3` → `9` coats of mail made (`3` → `6` held).

### Stone walls and sieges

A town with a finished palisade and somebody who knows **masonry** puts a **wall of stone** round it (`sieges.rs`): 60 months of work, to which everybody
there gives up to a quarter of their free time. It adds 1.5 to what the strongest palisade is worth, cracks by 0.003 a month where no mason sees to it, and quakes
bring parts of it down.

Behind a wall that holds, and with ten or more people in it, a town can only be taken by **siege**. A chief who sets out for conquest sits down in front of it, and so
does one who is after a rich town, with ten or more fighters and a tenth more strength than those inside have in the open. While it lasts neither people starts
another war and nobody trades there. Those inside miss 55% of a month's food, or 22% where boats come in and the others have no galleys. With war ravages on,
each besieger needs another 18% of their usual ration each month at the walls. Their hearths and leader feed them first. If bags run low, they cut ripe crops outside
the walls and forage on surrounding parcels. Town stores stay behind the wall until the town gives in or is taken. The crowded camps can breed a fever of their own.
With `--no-war-ravages`, 0.15 is added to each besieger's hunger and both sides face the old fixed sickness risks. Every month the town may sally out, pay **a ransom** (a quarter of what it has), be **betrayed** by someone with a grudge, be **stormed** (four times
as often with engines), or give in from hunger, and after nine months the host starts to go home. A stormed town is sacked: robbed, burnt, and its wall broken to 30%.

**Those who can wait reckon with who comes out, not with the walls** (`--no-siege-sense`). Whoever thinks of conquering a people with such a town measures their host
against what the others could field in the open and whoever would help them, as those after a rich town always did. They used to count the walls, the home ground and the graves
as if they had to go over the wall on the first day, and took a people of their own size for more than twice as strong. In Italy sieges for land by hosts 1.5 to 2.5 times
as strong as the town's people in the open came off 18 times in 39, though rulers used to rate most of them below even. Over 16 histories (100 years) the largest people held 30% of everybody
from year 51 on rather than 26%, and 43% at its height rather than 31%. A people that has fewer than 20 goes by the old reckoning.

Over 700 years, six of eight worlds built 63 to 150 walls and laid 15 to 317 sieges, nine in ten of them for the spoils, 3.7 to 5.3 months each. Of 1,096 sieges 47% were paid off,
23% ended in a storm, 6% by betrayal, 3% in hunger and 20% with the host gone home. The two worlds without towns had none.

The report has a line `Sieges:`, `--csv` adds `stone_walls` and `sieges`, and the live view draws the host round the town. `--no-sieges` turns it off, and so do
`--no-camps` and `--no-war-prep`. Rolls are on `World::sieges_rng`.

### Pirates, and peoples that take to the sea

Whoever has **galleys** and little love for the owners of a ship or boat that comes within six parcels of their coast may go after it (`piracy.rs`), sooner if they are hungry or fierce. If they
catch it and win, the cargo, the hull and grown captives are theirs, and the peoples' relations suffer.

A coastal people with galleys that starves, or whose land has become too small for it, now and then **takes to the sea** for years: it raids any coast its galleys reach four times as often, and
may conquer peoples over the water. One such wave makes others likelier for a while.

It stays rare, since few worlds have both galleys and traffic. In 700 years four of eight worlds had pirates, who came upon 7 to 189 ships and boats and took 74% of them, and in five a people took to the sea, one to six times. None
conquered anybody over it. The report has a line `Pirates:`. `--no-piracy` turns it off, and so do `--no-ships` and `--no-war-prep`. Rolls are on `World::piracy_rng`.

### Harbours, fleets and blockades

A **harbour** is begun by someone in a coastal village or town who has ships lying there and food to spare (`naval.rs`): the
master of a merchant house for its merchantmen, a chief for the people's boats and galleys. Nobody builds one for the coast's
sake. The patron's stake (sail 0.5, merchantman 2, galley 1.5) and ambition set the monthly chance (at most 4%), it takes a
mason among the people and 6 months of food to spare, and the patron feeds a chest that pays townspeople 0.5 food for each
month of work (48 for a harbour, 36 for a lighthouse, before a mason's pace). Once the harbour stands a town may add a
**lighthouse**. A standing harbour takes 40% off the danger of a storm on each voyage that begins or ends there and a light
another 40%; quays let a ship loaded there carry 50% more (`naval::load`, `naval::hold`, used by caravans, house ventures and
voyages beyond the sea); and foreign ships weight a port 1.8 times with a harbour and 2.2 with a light as well. Stone that no
mason of the holders sees to loses 0.2% a month.

**Fleets meet** when a chief with galleys in the sailing months has a reason to send them against a people whose galleys lie
within a galley's range: relations at or below -0.2, pirates of theirs who took one of the chief's people's ships in the last
three years (`naval::robbed`, called from `piracy::board`), or a people that has taken to the sea; never with friends or under
a sworn or paid peace. Each merchantman of their own adds a little to the wish to keep the sea, an ambitious chief is readier,
and the chief only goes when their rowers' combined strength is at least 0.75 (boldest) to 1.25 (most careful) of the others'.
Up to 12 of the best fighters row each galley. The odds follow the crews' strength; a beaten galley sinks at 35% or is towed
off at 30% of the rest, a winning one sinks at 8%, a third of those on a sunk galley drown, and others fall in the fight. The
beaten want a quarter as much to fight the winners for ten years.

A **blockade** comes of a siege of a walled coastal town: with naval war, only galleys of the host that can row to the town shut
its harbour (before, any galley the host had anywhere did). While it is shut no boat brings grain in (`sieges::hunger`), and
ships from beyond the sea neither put in there nor sail out on a house's venture. Each month those inside with galleys of their
own row out at 30% if their crews are at least 0.6 of the blockaders', and break it if they win. The harbour reopens at once.
The siege ends as any does, by sally, ransom, treachery, storm or starvation.

In two small worlds of 120 years (`--tech-pace 4`) nobody yet had merchantmen or galleys, so no fleets met. The
unit tests show a sheltered voyage wrecking under half as often
and rival fleets meeting and sinking hulls. A long run is needed to measure how often it comes up in play. The report has a line
`Harbours and fleets:`, the CSV columns `harbours,lighthouses,sea_battles,blockaded_harbours`, and the live view a
`harbours` list. `--no-naval-war` turns it off, and so does `--no-ships`. Rolls are on `World::naval_rng`.

### The world beyond the sea

The island is not all there is (`offmap.rs`). Three **realms** lie over the horizon, each with a name, a tongue, customs and wares of
its own, and never simulated any further: all that is kept of one is how glad it was of what it got here, and its **turmoil** (0 to 1).
War flares up in each about once in 45 years and takes some years to die down; months of dim sun feed it, and so do great eruptions and waves.
Ships from afar look for a coast on the open sea where someone knows copperworking or sailing. That is when merchants and raiders try
their luck, corsairs gather, and peoples driven from their lands can come in waves. An island that begins with either craft on its coast
can be found in its first sailing season. Those who sail away already know the way back to their own island through their kin.
`--no-coastal-readiness` restores the old first-contact clock of 60 to 160 years. The gate rolls no dice.

On the small island (grid 6, 32 km across, capacity 75), the Stone Age foragers learnt to make boats in year 105 with the gate,
and still saw no foreign ships in 200 years. With an Iron Age start the first ship called in year 3, down from year 87.
The pairs below compare the old clock at `6a473b8` with coastal readiness.

| World | Ships that called | Stops | Tin sold | Months cut off | Ships taken on the way | Raider fleets |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Stone Age foragers, seed 1, 200 years | 42 → 0 | 105 → 0 | 0 → 0 | 5 → 0 | 2 → 0 | 1 → 0 |
| Iron start, seed 7, 90 years, tech pace 2 | 4 → 140 | 4 → 210 | 0 → 355 | 0 → 0 | 0 → 10 | 0 → 4 |

**Trade.** In the sailing months ships put in at camps with people and a market, sooner where the last voyage paid. One realm sells **tin**
(8 to 20 a ship, less in turmoil), all three fine things. They take food or coin and buy luxuries, cloth, grain and local goods. Calls fall
with the square of calm, and prices rise up to threefold. **The island has no tin of its own** then; every other deposit is where it
would be. Coastal peoples buy for themselves and up to 0.7 of what their neighbours lack, to sell on. A merchant house with a merchantman can
venture 6 to 40 coin on a voyage out, and gets 1.3 to 2.2 times that back if the ship does.

A ship asks what its wares go for at the market there, and comes down in two steps to its own least price, 1.3 times the usual (more with war at home).
Where it has sold for less than 8 it sails on, to four camps at most, the near ones first, with whatever is left in the hold. Each realm remembers how every camp did by its ships,
so good ports see up to sixteen times as many as bad ones of their size, and a port nobody has been to counts for as much as any. Before that ships put in at one camp only, and
judged buyers by the market's price even when they asked less. In the same six small worlds (`--tech-pace 3`) the share of ships that sold nothing fell from 64% (1,045 of 1,645 in
500 years) to 18% (379 of 2,147 in 400). Trade that pays draws more ships, so about twice as many came a year. The table below is from before.

**Corsairs** gather where there is trade and little order. They take up to 30% of the merchantmen at sea, tin and all, and come upon 12% at most of the
loads that go along the coast, fewer in convoy. They keep the cargo and carry captives off for good.

**Raiders.** Realms in turmoil send fleets of 1 to 3 ships with 11 fighters each: one in 150 years from a quiet realm, one in 12 from one in ruins.
They look for riches within reach and little to guard them. A chief fights, pays them to go (up to 30% of the camp's stores, capped at 2.5 months of food's worth per fighter, with coin at its local worth and silver or copper by weight handed over first and bulky food capped at 22 months per ship — so 2 ships and 22 raiders at a wealthy camp that once paid 825 months of food now take at most 55 months' worth, and at most 44 months in food; luxuries in `world.treasures.chests` are out of scope; word of it gets around), or gives them
a beach and has them fight for the island. A fleet with nowhere to go back to brings families, and settles if it wins, with its tongue, faith and ways, and seed corn.
With `--apocalyptic` foreign realms flare into war more often (once in 20 years instead of 45), calm more slowly (0.99 a month instead of 0.982), and take sharper turmoil spikes from dim months (0.14 instead of 0.08), eruptions and tsunamis (0.5 instead of 0.3) and new droughts in `skies.droughts` (0.25). Fleets roll 3 to 8 ships (instead of 2 to 5) before the coastal cap, come 5 times as often (instead of 2.5), carry a 0.45 to 0.95 share of homeless settlers (instead of 0.2 to 0.8), and soften the coastal cap to one ship for every 35 people on the coast (and one more) instead of 70. After an eruption, a great wave, sunless years, a new drought, or when turmoil abroad peaks at 0.85 or more, 3 to 6 of them come within five years: a **wave**, at least 8 years apart (instead of 15). Even in a usual world a rare Sea Peoples **wave** may strike (MTTH 800 years, once the island is known and at least 8 years after any prior wave): it raises turmoil abroad to at least 0.75, schedules 3 to 6 fleets of 2 to 5 ships (one per 45 coastal people, plus one, with the 0.45 to 0.95 homeless-settler share) over 4 to 60 months, and chronicles word of the migration reaching the coast. Apocalyptic worlds remain unaffected by that roll. Note that while the cap still stops a single fleet from ending the world at a stroke, sustained apocalyptic waves can largely displace native peoples.

**Sea peoples** (`sea_peoples.rs`): the rare waves of a usual world are as great as the island is crowded. Each fleet has at least a
fighter for 3 to 7 of every hundred people on the coast (11 to a ship), if that is more than the 2 to 5 ships above, and they come within 4 to
28 months of the word of them. The first people of a wave to settle, by force or as guests, are its foothold: later fleets look for a town near them
(the lure of a place is divided by 1 + its steps from them, and they leave them and whoever took them in alone), those ashore turn out to
fight beside them as defenders do, and nobody goes home. After a victory they join them; after a defeat whoever lives does. The town
a wave takes is kept: the ruler, those who fight for a living and households with either flee to the rest of their people, everybody else stays in
their houses, with what they hold and what is in the granary, as clients of the new lord with a grievance of 0.7. If it was all the land a people
had, it is conquered (`absorb`). Ordinary raids and apocalyptic worlds are as before.

Measured with a wave set off by hand in year 120 (`--grid 6 --across 32 --capacity 75 --start-age bronze --tribes 4 --farming-tribes 2
--pastoral-tribes 2`, 170 years). Seeds 1 and 7 had a wave of their own before that, so their histories were already apart; in the others the wave
met the same or nearly the same island:

| Seed | Fleets, people | Largest, fighters | Won, beaten | Towns kept, townspeople | People in year 120 | In year 131, with it | In year 131, without |
| --- | --- | ---: | --- | --- | ---: | ---: | ---: |
| 3 | 5, 746 | 121 | 3, 2 | 3, 414 | 1,440 | 872 | 1,189 |
| 4 | 5, 764 | 110 | 2, 3 | 2, 140 | 1,337 | 1,136 | 1,495 |
| 12 | 6, 465 | 55 | 0, 5 | 0, 0 | 619 | 824 | 596 |
| 13 | 3, 166 | 55 | 0, 3 | 0, 0 | 1,125 | 1,172 | 962 |
| 14 | 3, 130 | 33 | 2, 0 | 2, 59 | 1,222 | 1,238 | 1,407 |
| 31 | 5, 371 | 55 | 5, 0 | 5, 314 | 772 | 570 | 836 |

Most who die of a great wave starve: in seed 3 1,099 people did from year 120 to 131, against 403 without. In year 170 the people a wave became was still
there in seeds 3 (116 people) and 31 (59). The report has a line `Sea peoples:` once a great wave has come, the CSV `wave_fleets` to
`wave_townsfolk`. `--no-sea-peoples` turns it off; it needs `offmap`. Draws are on `World::sea_peoples_rng`.

Each foreign realm also draws a working lactase allele frequency in `0..FOUNDING_LACTASE` on `World::lactase_rng` at dawn; overseas raiders (`offmap::come_ashore`) and foreign priests (`missions::come_ashore`) draw their alleles from that frequency on `lactase_rng`, while their children born ashore inherit them through `World::add_sim`. Returning exiles (`Voyagers`) carry forward the lactase frequency of the party that sailed away.

On two small 400-year usual worlds (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2`), neither rolled a rare wave (`sea_waves = 0`), as expected at an 800-year MTTH. Seed 1 (pop 3,972, 2 settled peoples of 36, 15 foreign priests) ended with `overseas_line = 0.000`, `overseas_ancestry = 0.029` (`From the sea` printed `line 0%  ancestry 3%`, alongside 57% and 40% for the founders); seed 2 (pop 1,078, 0 settled raiders, 10 foreign priests) ended with `overseas_line = 0.000`, `overseas_ancestry = 0.001` (printed `line 0%  ancestry 0%`).

Measured on two small `--apocalyptic` worlds (250 years, `--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2`, clean `c082d9f` vs updated):

| World | Fleets, raiders (waves) | Settled (alive at year 250) | End total pop | End native pop | Trade ships (tin cut off mo) |
| --- | --- | --- | ---: | ---: | --- |
| Seed 1, `c082d9f` | 8, 433 (2) | 2 peoples, 188 (27) | 50 | 23 | 130 (53) |
| Seed 1, updated | 32, 2,212 (4) | 19 peoples, 1,469 (162) | 166 | 4 | 48 (371) |
| Seed 2, `c082d9f` | 11, 380 (2) | 6 peoples, 234 (146) | 217 | 71 | 78 (297) |
| Seed 2, updated | 42, 3,149 (6) | 17 peoples, 1,335 (126) | 184 | 58 | 62 (513) |

(Native pop is end total minus people alive in settled foreign lines. Runtime interaction with #177 should be re-checked once both merge.)

**Leaving.** Households by the sea with boats may sail away for good when hungry, crowded, overtaxed, beaten, at odds over faith or in a feud, or cast out. 15% to 35%
of such parties never arrive. The names of the rest are kept, and after 50 years or more their descendants may come back to trade, to ask for a home or to raid.

Measured over 400 years, one run each:

| World | Ships (sold nothing) | Tin sold (lost to corsairs) | Fleets, people (waves) | Won, beaten, paid off, taken on | Settled (alive at the end) | Sailed away: parties, people | Came back |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Full, seed 1 | 230 (161) | 0 (63) | 7, 187 (0) | 3, 2, 1, 1 | 76 (0) | 31, 428 | 15 |
| Full, seed 1, `--apocalyptic` | 253 (99) | 0 (73) | 16, 651 (4) | 2, 3, 9, 2 | 169 (61) | 18, 224 | 5 |
| Small, `--apocalyptic`, seeds 1 to 3 | 154 to 161 | 0 to 1 | 19 to 25, 621 to 778 (4 to 8) | 21, 10, 29, 2 in all | 154 to 311 (373, 0, 99) | 6, 58 to 107 | 1 to 3 |
| Small, `--no-tech-eras`, seeds 1 to 3 | 212 to 271 | 121 to 175 (35 to 64) | 1, 1 and 8 | 1, 3, 5, 1 in all | 37 at most (0) | 0, 0 and 26 | 0, 0 and 7 |

Raiders kill few (20 a run at most) and mostly take food and captives. Nobody in the two full worlds had learned copper by year 400, so nobody there
wanted tin. Where they had (`--no-tech-eras`), the ships brought 121 to 175 tin, against 161 to 282 dug at home with `--no-offmap`. As many bronze weapons were forged, 373, 129
and 453 against 260, 156 and 492, but the first came in years 179, 222 and 115 instead of 13, 29 and 23, since ships must first find the island. In two of
three worlds iron came before bronze. Tin was cut off for 107 to 234 months. These three worlds also ended smaller, with 755, 1,926 and 1,286 people against
1,581, 2,065 and 3,007; the runs part early, and three seeds don't tell why.

The report has a line `Beyond the sea:`, the CSV twelve columns (`foreign_ships`, `overseas_tin`, `overseas_voyages`, `sea_raiders`, `corsair_prizes`, `sea_settlers`,
`sailed_away`, `came_back`, `turmoil_abroad`, `sea_waves`, `overseas_line`, `overseas_ancestry`), and the live view a panel with the realms and foreign ships off the coast. `--no-offmap` turns it off and
puts the tin back, leaving fingerprints, reports and CSV as they were. It needs terrain and camps. Rolls are on `World::offmap_rng` (with overseas lactase alleles on `World::lactase_rng`).

### Priests from over the sea

Each realm has a god of its own, and now and then a priest of it gets off a ship to stay (`missions.rs`, `Config::foreign_priests`). It needs the world beyond the sea,
belief and many gods.

**The god of a realm** becomes one of the island's faiths when anyone first brings it, a priest, raiders, a ship's crew or children of those who left, and whoever comes later
brings the same one. It is the realm's cult with tenets from its customs, and is called after it: "the cult of Astarte of Ugarit". Where islanders worship an Astarte already
the two are different gods at first. Those who know the name listen 1.5 times as readily, and such gods merge twice as fast as others by the usual rule. With `--no-levant`
it works the same, but the god has no name: "the faith of the" realm. `missions::god_of` looks it up, and `missions::bring` founds it the first time.

**Arrival.** A ship that has called leaves a priest with a chance of 1.5% to 5%, by how fond the realm is of the island, and less in turmoil; up to 30% more flee from one in ruins.
It is 0.3 times that for each who is still at it here, and 0.25 times among people robbed by or paying off raiders of that realm in the last 25 years. They land among the non-outcast people
with the most heads at that camp, are 22 to 45, devout, know what most people there know and a craft: healing, or letters, but those only once somebody on the island writes, so that no priest
is the one who brings writing. They stay put for five years at first (`SETTLE_MONTHS`).

**Living.** They ask four people for a place at the fire, who say yes for being open-handed or for knowing the god; a host becomes their patron and gives them seed for a field if their
household has good seed to spare (`farm::start_off`), and if they go hungry without a patron they ask again. They find half as much food as others, give their god half of their time (0.15 when
hungry), and get what priests get of offerings, what healers are paid, and a little for writing where a chief has no scribe and has 6 food. Among peoples who keep priests, a chief who welcomed
them, or anyone in the same camp with 30% of their devotion in that god, feeds them at their table if preaching isn't forbidden and they have as much as for any other specialist. Followers in
the same camp who have eaten and hold more than 2 measures of food or grain (whichever is greater) give a hungry priest up to 0.5, scaled by generosity. Loneliness, hunger, bans and being driven
out (0.3) take heart, and listeners give it back. One without any left goes with the next ship that puts in on that people's coast — or within three parcels if they live among outcasts — taking
their household along unless they have a spouse or born child elsewhere on the island, someone in the household is pregnant or bound, or a grown-up refuses to leave their kin; otherwise they give
up after three years. A priest has one month and one chief wherever they move, and a guest whom nobody follows stays out of chiefdom contests (neither standing for chief, nor counted among
contenders, nor picked as defiant over tribute; `politics.rs`).

**Preaching.** A middling mind learns about a third of what it lacks of a tongue in a year (and a host's tongue at half that pace if different), and is understood that well by those who speak
it. A priest with all month for it speaks to four people, a quarter more where a shrine stands: the ambitious seek out the chief and his circle, others the hungry, the bound and the bitter.
Whoever they move takes the god up by `pantheon::turn` like any other, with the same pliancy, resonance and company as for priests of the island, and at about the same rate when every word is
understood. The sick whom a healer prays over will thank his god if they get well, unless they already have a vow or hold a jealous faith.

**The chief** makes up his mind once the priest can say what they are about — or if their host is the chief or has him as patron — and may think again. For it speak the realm's ships, by his
ambition where his people has a port, a craft nobody there matches as well, and the god if he worships it or knows its name. Against it speak his devotion to the old ways, followers who are bound
or bitter, robberies or tribute paid to that realm's raiders in the last 25 years, and priests of other gods, the more the new god has taken from them (those who hold with it speak for it). He
welcomes, shrugs or forbids, and forbidding stops him feeding them. That is the only word on a preaching priest (`belief::persecution_stage` skips them) and holds only for as long as he leads.
The devout may preach on in secret, and if they are caught a harsh chief drives them out, or with a fierce people has them killed. One driven out and taken in by nobody lives among outcasts
(or dies alone if there is no wild). Whatever a priest is driven out or put to death for gets back to the realm with its next ship (`intertribal::exile` and executions alike): a killing takes
30% of its gladness and 80% of what it thinks of that people's ports, and driving one out 0.4 times that. Deaths from age, sickness or mishap, hunger, fighting and grudges, crimes, preaching,
and being carried off are told apart. Of the dead priest's followers after a killing for preaching, the devout deepen in their faith and hold it against the chief, and the rest care less for it.

**What comes of it.** A follower may be taught, and becomes a priest once the god is their first, after four years at least, if someone feeds them. Four followers (up to four free and fed at a
time) can raise a small shrine — a third of a monument — beside whatever monuments the people have built in that camp, unless forbidden or among outcasts, drawing a quarter more listeners to a
priest there. A realm's ships ask up to 15% less for what they sell to those who worship its god (`Hold::terms`), without cutting what they pay for what they take home, and like it better there.
Its raiders worship it too, so they spare captives who do (`belief::spares_captive`) and prefer other prey. Anyone in a raided camp who is bound or has grievance of 0.6 or more may help them:
hatred alone gives up to a 10% chance, and sharing the raiders' god brings it toward certainty. A house's crew may bring the god home, and half of those who come back after generations worship
a realm's god beside their own.

**Measured** after the review fixes on three small worlds (seeds 1 to 3, `--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2 --tech-pace 2 --years 400`), against the same seeds
with `--no-foreign-priests` (which are byte-identical to `7b315c5`):

| | with priests | `--no-foreign-priests` |
| --- | --- | --- |
| priests who came | 28, 21, 17 | |
| grown-ups who worship a foreign god, at the most and at the end | 276, 89, 177 and 172, 89, 159 | |
| who hold one first at the end | 1, 9, 0 | |
| faiths someone holds first at the end | 2, 6, 1 | 5, 4, 1 |
| gods each | 1.76, 2.67, 1.53 | 1.25, 2.22, 1.23 |
| overlap between peoples | 0.94, 0.67, 0.95 | 0.86, 0.90, 0.96 |
| foreign ships | 569, 545, 541 | 528, 512, 568 |
| people | 4,202, 2,726, 1,153 | 3,751, 2,660, 2,107 |

Of the 66 who came (2 in flight, 50 healers), 54 were taken in by someone; 15 died of age, sickness or mishap, 21 starved, 11 were killed by others (5 in battle, 6 over a grudge), 10 were put
to death for a crime, 3 were put to death for preaching, 5 went home again, none gave up or were carried off, and 1 was still at it. Chiefs welcomed 41 at some time, shrugged at 41 and forbade 10,
of whom 6 preached on and 1 was driven out for it; 5 never came before one. 12 were driven out in all, 21 came to live among outcasts, and 17 ended there. They won 114 people themselves, 6 came
by a foreign god abroad, and they lived at somebody's table for 3,066 of 7,370 months (42%). 8 pupils became priests (none left at the end), 27 shrines were raised (15, 4 and 8), 15 held on and
6 lost their nerve after a killing, and 3 helped raiders (1 of them raiders of their own god). No god of a realm ever merged with an islander's, or came first for a whole people.

Across eight paired small worlds (seeds 11 to 18, 300 years, same flags), 82 priests came (4 in flight, 76 healers, 78 taken in): 24 died of age, sickness or mishap, 25 starved, 11 were killed
by others, 5 were put to death for a crime, 1 was carried off over the sea, 10 went home again, 3 gave up preaching, and 3 were still at it. Chiefs welcomed 54, shrugged at 56 and forbade 9
(4 preached on, 4 driven out for it), 1 never came before one; 20 were driven out in all, 25 came to live among outcasts and 24 ended there. They lived at a table for 3,274 of 7,914 months
(41%), won 166 people (2 abroad), saw 12 pupils become priests (none left at the end) and 19 shrines raised, and 8 helped raiders (1 sharing their god); 514 grown-ups worshipped a foreign god at
the end (788 at the most, 8 holding one first). Between on and off there was no clear shift (mean ± SE): mean population 604 vs 571 (+33 ± 42), ending population 1,233 vs 1,116 (+117 ± 126),
foreign ships 312 vs 312 (+0.5 ± 9.5), sickness deaths 1,811 vs 1,751 (+61 ± 126, or 9.97 vs 10.07 per 1,000 person-years, −0.10 ± 0.43), epidemic deaths 287 vs 415 (−129 ± 88), overseas tin
3.5 vs 32.6 (−29.1 ± 29.0), and sea raiders 2.3 vs 2.6 (−0.4 ± 1.1).

Before the review fixes, on an island of the usual size (`--farming-tribes 4 --years 400 --seed 5 --tech-pace 2`), 19 came, 13 were welcomed, 5 forbidden and 4 driven out, 5 starved, and 4
pupils became priests. 294 people worshipped a foreign god at the most and 179 at the end, 3 of them first. Its 25 peoples had 2.4 gods each and still mostly the same two, which overlapped by
0.87. It ended with 2,882 people, against 4,079 without priests (4,388 in year 393, before a famine). That run was not repeated after the fixes.

Before the fixes, the priests' own part took 0.03% of the time of a small world. The report has a line `Foreign priests:`, and the CSV `foreign_priests`, `foreign_priests_here`, `foreign_priests_killed`, `foreign_followers`, `foreign_first`
and `foreign_ordained` (priests of such gods born here). `faiths` have a `land`, and the page tells of someone who came as a priest. What is decided here draws from `World::missions_rng`, and what follows elsewhere from those streams. `--no-foreign-priests`
turns it off, and worlds are the same as before to the last bit.

### Copper across the sea

The island is something like Cyprus (`Config::levant`), and its wealth is in its hills. The code is in `copper.rs`, and in `mining.rs` for what is
in the ground. It needs the sea and mines; with `--no-levant` nothing of this is there, and fingerprints, report and CSV are as they were.

**In the ground** there are 24 to 32 deposits of copper on the usual map instead of 10 to 14, at least three on the smallest, with 800 to 2,400
measures each. The hills and mountains inland come first, those within 4 steps of the heart of the mountains before the rest. Someone digs 2.4 times
as much of it in a month (0.6). There are 2 to 4 deposits of silver, and tin only where the island is alone.

**Ships ask for it** wherever they put in and somebody knows how to smelt. They have room for 8 to 24 measures and bring 3 to 12 more in coin or
silver, and 6 to 18 food, all less in turmoil. The chief sells, or whoever has most say in the harbour: what is put by for ships, and what the smiths have
beyond half their want. Copper is worth 4 times its usual price beyond the sea, half that if 40 measures come at once, and down to a third in the
worst turmoil. Sellers first ask what it goes for at their market, or 1.3 times what the last ship gave, and come down in two steps to the usual price. Whoever
in the camp is hungry eats of the ship's food first, the hungriest before the others. Then it pays in the tin they are short of, fine things the seller would
like, coin or silver by weight, and the rest of the food. Tin and silver are the tribe's. The rest is the seller's, but for copper put by it is the
chief's, who had it dug, wherever they live, and whoever sold it keeps a tenth.

**Smelting** takes the charcoal of a copper weapon for each measure, from the woods by the tribe's copper mines and then by the harbour. Without wood
nothing is sold.

**Word of it.** A people whose camps ships can reach remembers what a ship would have taken, with all it brought to pay with, and what it gave, less
each year (0.985 a month). It has that much dug on top of what its smiths want, by the bound or by as many free people again as it sends down otherwise. The
chief pays those, and only if a measure fetches more than the wage for digging it. What they dig is put by, and neither smiths nor neighbours have it, until
nobody looks for a ship any more. A port that is short of copper to sell buys it from its neighbours. Those hear that ships want it (0.7 of
what the port knows) and know what copper goes for where the buyers live, and dig to sell it there on the same terms. They put none by and ask
for none themselves. Ships count what they make on it as part of what a port is worth to them, and come back by the memory they always had. A merchant
house puts up to half its stake into copper when it sails itself. It pays the market's price for what the tribe can spare, and for what is put by no less than
ships last gave.

Small worlds (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2`), with and without (`--no-levant`), 500 years:

| Seed | Copper dug | Sold abroad (cargoes) | For, as food | Ships | Tin | People, mean of the last century |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 991 / 0 | 309 (38) | 783 | 480 / 226 | 2 / 0 | 756 / 627 |
| 2 | 0 / 0 | 0 | 0 | 527 / 601 | 0 / 0 | 1,182 / 1,384 |
| 3 | 4,422 / 168 | 544 (149) | 1,711 | 659 / 582 | 118 / 31 | 2,664 / 1,168 |

Nobody in the second learned to work copper. The runs part long before the first cargo, since the peoples and the ground worth settling are others, and
three seeds don't tell whether the trade makes for more people or fewer. With `--no-tech-eras` metal comes early, and after 300 years it looks like this:

| Seed | Copper dug | Sold abroad (cargoes) | For, as food | Ships | Tin | Coin about | People, mean of the last century |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 4,640 / 1,628 | 1,027 (226) | 2,946 | 248 / 197 | 351 / 143 | 1,029 / 598 | 734 / 1,366 |
| 2 | 4,041 / 748 | 785 (127) | 2,163 | 224 / 278 | 182 / 117 | 1,210 / 443 | 918 / 1,219 |
| 3 | 3,508 / 876 | 1,022 (256) | 2,981 | 357 / 333 | 249 / 187 | 1,245 / 834 | 250 / 1,906 |

So 12% to 31% of the copper goes abroad where anyone digs it, 4 to 8 measures at a time, and the island's own smiths have most of it. They also burn
most of the woods: smelting for ships took 4% to 10% of the charcoal in the second table. A third or more of the price is paid in food, and a sixth or
less in tin. No house in these worlds had a ship to send.

**Why ships leave without any.** In a world of 1,000 years (`--grid 8 --across 42 --capacity 135 --farming-tribes 4 --years 1000 --tech-pace 2 --seed 1200`)
only 397 of 10,213 measures went abroad, though 1,593 ships came and put in 2,318 times. Nobody in the harbours could smelt for the first 600 years, which is more than
half of those calls. Of the 974 after that, 595 were where people had no copper to spare and no lode of their own, 102 where they had a lode but their smiths
wanted all there was, 131 where no wood was left to smelt with, 63 where still nobody could smelt, and 83 ended in a sale. A price too high never
was the reason. By the last two centuries most lodes were worked out (0.14 a month from a dig instead of 0.47), and digging cost more than either neighbours or
ships would give. Most ports have no lode, and what their neighbours sell them goes to their own smiths first.

The report has a line `Copper across the sea:`, the CSV `copper_abroad`, `copper_cargoes` and `copper_income` (as food), and the live view's panel of the
realms says how much each has had. The chronicle tells of the first copper a people sells and of a greater cargo than ever. Rolls are on `World::offmap_rng`.

### Baths, arenas, forums and great temples

No people sets out to have any of it (`publicworks.rs`). Someone in a **town** with 12 months of food to spare, a mason among their people and standing (a chief, a noble, a master, or simply very rich)
has one begun, the sooner the more ambitious and open-handed they are, and by half as much again for each that others have to their name. Which one comes of who they are:

| | Wanted by | Needs | Work-months | Good for the town | Costs |
| --- | --- | --- | --- | --- | --- |
| Baths | the open-handed, where it is foul | an aqueduct | 220 | 35% less harm from filth, less grievance, ideas pass 10% sooner; epidemics 15% faster | wood, attendants, an aqueduct that holds |
| Arena | the ambitious, chiefs most, where people are sore | | 360 | games once a year at most: 0.15 off every grievance, prestige and a good name for the host | 0.08 food for each of the crowd |
| Forum | heads of guilds and houses | a market | 160 | draws trade from one step further, prices settle sooner, half the cheating | merchant houses pay for stalls |
| Great temple | the devout and priests | a monument of their faith | 500 | feeds the hungry, holds a people together, draws pilgrims | tithes, less the more it has |

The patron puts up to 15% of what they can spare in its **chest** each month, others add gifts (see patronage), and townspeople with free time work for 0.5 food a month out of it, the hungry too. An empty chest stops the
work. When the patron dies their child takes it up, or anyone who would like the name, or nobody. What stands cracks by 0.25% a month and has to be mended; below half it is no use to anybody. Quakes and waves throw it down.

**Games** draw a fifth of the camps within four steps, neighbouring peoples included. Strangers spend at the tavern, a sickness may go along the benches, and people with old grudges can come to blows. **Pilgrims** come from peoples who
worship its god up to nine steps away, over the same roads and past the same robbers as traders. Whoever takes a town carries off 70% of its chests and damages works and aqueduct; robbing a temple of another faith isn't forgiven. The devout of a new faith may have an
old temple **hallowed** to theirs. A forum speaks for councils and merchants when a people settles how to be ruled, a temple for priests (see Kings, councils), and houses in a town with either or baths let for up to 12% more each.

Measured in six small worlds over 400 years (`--tech-pace 3`): 399 were begun, of which 239 were finished and 144 given up; 97 of them had fallen down again by the end. Hosts gave 825 games before 138 people on
average, a third of them strangers; 14 ended in riots. Temples took 57,000 food in tithes, saw 14,900 pilgrims and fed the hungry 43,900 times with 13,200. 194 chests were broken open for 2,800. As many people lived with
all this as without (1,704 against 1,636 on average over the second half, more in three of six), so on this scale it moves food and standing about more than it feeds anybody. None of these six got as far as an aqueduct, so none had baths.
Three worlds that ran for 650 years learned to build aqueducts in 443, 450 and 573, and had their first baths 2 to 20 years later: 24 stood at the end of 53 finished. They stood cold for 13,700 months for want of firewood,
410 for want of water and 272 of money.

The report has a line `Public works:`, the CSV nine columns (`baths`, `arenas`, `forums`, `temples`, `works_begun`, `games`, `pilgrims`, `fed_by_temples`, `town_chests`), and the live view marks for each kind,
with scaffolding or rubble. `--no-public-works` turns it off, with the same worlds as before to the last bit. It needs towns and advanced techniques. Rolls are on `World::public_works_rng`.

### Knowing one's own between months

Each people has its month in turn, and some things happen once all have had theirs: sickness, robbery and slave sales abroad, and revenge across borders. Nobody's month is under way then, and whatever asked who feeds someone, or how
their people do things, used to get no answer. With `Config::belonging` people still know (`camp::leader_kept`, `World::own_people`): whoever feeds the sick pays their healer, what a party of thieves doesn't eat goes to their
patron, a follower with an empty store of their own is not in need for that and puts what a slave fetched in their granary, and those who go abroad for revenge turn out for each other, and let women fight, as at home.

Measured in four small worlds over 300 years, each run twice, with and without: healers were paid 5,561 times a world against 177, at 0.1 food each, since followers have no store of their own to pay from. Nothing else moved further than
chance does: 851 people at the end against 820, 32 slaves sold abroad against 53, 630 attacks across borders against 776. One random number more in year 20 changed the people at the end of the same world by anything from 27 to 1,105.

`--no-belonging` turns it off, with the same worlds as before to the last bit. It draws nothing of its own.

### Foreign companies

A chief with coin in the chest and an enemy to fear can take **a whole warband from abroad** into pay (`companies.rs`): captain and sworn move in, fight for the chief, and get 0.35 a month each, in coin
where there is any. After five years they are given land and stay. A company that hasn't been paid for three months or more mutinies: a strong captain **takes the seat**, others rob the town or leave.

Over 700 years, six of eight worlds hired 5 to 40 companies, of 31 to 242 fighters. Wages were hardly ever missed (69 months of 4,054), so there were three mutinies: two companies robbed the town and one captain failed to take the seat.
Twenty were given land. The report has a line `Companies:`. `--no-companies` turns it off, and so do `--no-mercenaries` and `--no-warbands`. Rolls are on `World::companies_rng`.

### Standing armies

A ruler of a kingship or any other formal rule whose people write and keep their rolls (records of at least 0.5), and who
has enough in hand to pay six soldiers for a year, may **keep an army** (`armies.rs`): soldiers who serve all year, war or
peace, paid every month by whoever holds the seat. Nobody has to. Each month the chance is 2% times the mean of how much the ruler
fears their worst neighbour (or a siege), how many of their people farm and would be missed if called up, and how ambitious
they are, and up to half less for a grasping ruler. The army grows by up to three a month to what twelve months of pay in hand
covers (and one soldier to eight adults at most), and shrinks by one a month when that falls; nobody is let go while they are owed.

Soldiers are asked strongest first, among the young whom custom lets fight: half of those asked take it, less for a farmer, more for the
ambitious and hungry. They become fighters (`Role::Fighter` with no employer): they find no food, drill all year, always turn out,
stand by the ruler in camp like a guard they keep, and are let go at forty. Their pay is what a fighter is paid (`specialists::wage`),
twice that for a captain (one to eight soldiers) and three times for the commander, in coin where they would rather have it. Those who
fought best, most and longest and want it most rise, and officers come to be looked up to (rank 0.3 and 0.5). For each soldier the ruler
calls three fewer farmers to a war of their own, but no fewer than 30% of the usual call. A short payroll counts as unpaid. After three months unpaid the least loyal
start to go home, and each month a quarter of the time the army rises: under a commander of ambition 50 or more with 40% of
everyone else's strength it marches on the ruler’s camp, with 20% it robs the town it guards and scatters, and otherwise goes home.
In a civil war, a governor's march on the seat (`satraps`) among them, a soldier who is paid stands
with the ruler who pays them as a fighter they keep does (`civil::bond`); the army serves the seat, so it goes on serving whoever
wins it. A soldier posted in a province whom its governor has made their own (`satraps`) is torn between the two, as anyone sworn to two is.

One small world before the muster and pay fixes (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2 --tech-pace 4 --seed 1`, 250 years): the first army
came in year 145 among kings with rolls; five were raised, the largest of 73 soldiers, with 428 taken on (395 of them had fields), 61
captains and 14 commanders. 35,156 food's worth was paid over 574 army-months, only 4 of them unpaid; 58 soldiers retired, 127 were let
go as the pay ran short and 3 deserted. Three armies were paid off and one, unpaid for three months, robbed its town of 78 months of
food. No war of conquest was mustered while an army stood, so no farmer was spared a call. Against the same world without (its
first 145 years are the same): farmers were called up 188 times instead of 1,575, raids fell from 21 to 6 and deaths in war from 888 to
681, but one seed is one history. The report has a line `Standing armies:`, the CSV columns `armies` to `farmers_spared`.
`--no-standing-armies` turns it off; it needs specialists, statecraft and advanced tech. Rolls are on `World::armies_rng`.

### Kings, councils, merchants, priests and leagues

A people of 40 free grown-ups or more that lives under a chief comes, sooner or later, to be **ruled in a way of its own** (`statecraft.rs`). Which way comes of who counts for something in it. Each month every way gets a mark:

| | Speaks for it | Who follows | Serves |
| --- | --- | --- | --- |
| Kingship | respect for rank, up to three rulers of one blood in a row, custom of descent | eldest child, else the oldest close kin | for life |
| Council | respect for rank, two noble houses or more, custom of age | the heads of the noble houses choose one of themselves | 6 years |
| Merchants | merchant houses, a merchant for a chief; less where rank counts | the masters of the houses, by the voices of all in them, weighted by coin | 3 years |
| Temple | devotion, priests, monuments, a devout chief | the most devout of the priests | for life |
| League | little respect for rank, several camps, mild justice, custom of voting | whoever most free grown-ups want of those who speak for the camps | 4 years |

One that gets 0.6, and 0.2 more than the way there is, comes about within a few years (1 in 48 a month). If a ruler's child is too young for a kingship, kin **mind the seat** until it is grown, and some then keep it. A ruler whose term is up goes without a
fight, unless they are ambitious, have the following to stay, and end it there. Anyone who takes the seat by force and had no claim to it ends it as well, except a kingship, which gets a new family. It is also forgotten after three years with too few people or nothing put by.

It matters for: how often anyone tries to take the seat (half as often), what a ruler asks of everybody (a king 1.2 times what a chief does, merchants 0.7 and a league 0.6), tolls (1.25, 0.5 and 0.75), how readily they go to war (kings 1.2, merchants and leagues 0.6,
a temple 1.3 against other faiths and 0.6 against its own), and how soon deals are struck (1.3 with merchants).

Rulers put **governors** over camps of ten grown people or more, two or more steps away: kin and the loyal first. A governor collects 2% a month of what people have beyond two months of food, and keeps up to half of it. Fewer judgments are set aside
there and factions leave 0.6 times as often. An ambitious and disloyal one now and then goes their own way with the camp.

Between peoples, on top of sworn treaties:

- **Royal marriages** of grown (18 and over) single children or siblings of two rulers, or a ruler and one of these, who are on terms. As long as both live, the will to war between the two is 0.35 of what it was and tolls are half.
- **Hostages**: an overlord asks a tributary for one of its ruler's grown kin, for ten years. Meanwhile the tributary dares to defy or refuse only 0.3 times as often. If it does, the hostage is sent home, or put to death by a harsh overlord.
- **Leagues of peoples**: two or more who fear the same bigger neighbour come to each other's defence, and hardly ever fight each other. They fall apart when they fall out, or twenty years after there is nobody left to fear.

Over 700 years no two of eight worlds went the same way. Temples came about in all of them (4 to 64 times) and lasted longest, 22 to 73 years on average; kingships in six (3 to 49 times, 22 to 67 years); councils in seven (2 to 34 times, 3 to 22 years); leagues of camps in seven (1 to 64 times, 5 to 31 years). Merchants ruled in one only, ten times
for seven years each: few peoples have two houses at a time. 2,071 rulers were chosen by custom. 181 of these ways ended by force and 239 for want of people or food. There were 5 to 21 royal marriages a world, 176 hostages (two put to death), and 307 leagues of peoples, which sent 3,363 fighters to 545 battles. Population was about the same with it as without.

The report has the lines `Rule:`, `Provinces:` and `Between rulers:`. The live view puts a yellow sign over the seat of such a people, and says who rules it, for how long, and what ties it to others. `--no-statecraft` turns it off. Rolls are on `World::statecraft_rng`.

### Temple, crown and nobles

`temple_politics.rs` gives the temple, the ruler and the noble houses something to quarrel about, each month in a chiefdom with priests.

- **Gifts.** Now and then someone devout gives. Where a temple of their faith stands (`publicworks`) it goes into its chest, up to 4 months of food; else it is shared among the priests, less often and up to 2. A head of a house who is not devout minds what one of theirs gives.
- **Exemption.** Neither governors nor lords' collectors take anything from priests, until a ruler sets that aside. Then 1% a month of the temple's chests, and of what priests have beyond 3 months of food, goes to the ruler, and a later decision may carry off 40% of it at once.
- **Houses against temple.** An ambitious, undevout head quarrels over gifts, over who judges (a priest on the house's land or in its camp, or priests ruling), who follows as head, or a marriage between cousins. Heads are readier where priests rule, and more so if their house once did. What a house holds fades by about 9% a year, and it keeps it while it is one of the people's.
- **Torn priests.** A priest of a great house whose loyalty (and nearness to its head) is more than their calling speaks for the house. They count for nothing in the temple's mark, and a torn high priest adds no saintliness.
- **The ruler's side.** A ruler who is not a priest weighs their ambition, the temple's riches, how sore the houses are and their own and their people's faith. Houses thank or blame a ruler for going against the temple once. A temple can be raided only once in 10 years, and only for 0.15 months of food to each grown person and 4 at least.
- **Put out.** After a tax (seldom) or a raid (oftener) the priests may put the ruler out. People are then readier to rise, less so the sorer the houses are, until the ruler does penance, in food and coin, or is gone. One who raids again meanwhile loses standing and sours the devout.
- **Blessed.** A ruler whose houses feel slighted may instead give the temple up to 8 months of food for its blessing. People are slower to rise (0.75 times), and ambitious, undevout houses hold it against the temple.

In the marks above, each sore house takes up to 0.12 from the temple and adds up to 0.08 to a council. Each established house whose head would not be ruled by priests takes up to 0.075 more from the temple, whether or not it has quarrelled. What houses take from the temple counts in full only where a quarter of grown people are of the great houses, and less where they are fewer. A rich temple loses up to 0.2. A crown gains up to 0.18 from the split, 0.08 from a blessing, and loses 0.12 while put out. No way of ruling is given a quota.

**Measured: mixed.** Seven small worlds (grid 6; 200 or 300 years, two of 120 from the Iron Age). Share of the years under some way of ruling that were rule by priests:

| seed, years | off | on | change | grown nobles at the end, on |
| --- | --- | --- | --- | --- |
| 7, 120, Iron Age | 71% | 16% | -55 | 9 |
| 3, 200 | 100% | 64% | -36 | 0 |
| 7, 200 | 47% | 17% | -30 | 1 |
| 3, 120, Iron Age | 77% | 61% | -16 | 9 |
| 11, 200 | 100% | 100% | 0 | 0 |
| 1, 300 | 77% | 89% | +12 | 2 |
| 42, 300 | 15% | 84% | +69 | 0 |

The median change is -16 points, from -55 to +69. Where no great house ever forms there is nobody to quarrel with the temple (seeds 42 and 11), and the gifts and chests only change the world's history. Councils came about in one world with it on (3 times) and in none with it off. Raids ran from none to 4 a world. Taxes took far more than raids where temples had chests (up to 2,648 food against 172), and most of what was in those chests was tithes (`publicworks`), not gifts. No ruler bought a blessing in these runs: slights seldom add up to enough.

The report has a line `Temple, crown and nobles:` and the CSV `temple_quarrels`, `temple_seized`, `temple_seized_coin` and `temple_bans`. `--no-temple-politics` turns it off, and so do `--no-statecraft` and `--no-belief`. Rolls are on `World::temple_rng`.

### Island preachers and doctrinal branches

An island-born adult of a prophetic, reformed, jealous or scriptural faith may go abroad if they are devout and leave a congregation behind. A preacher and their household move into a settlement with someone willing to receive them. Neighbouring shores, roads and trading contacts give them a way in, and a strait still takes a boat that can make the crossing. They hear one another more readily after time together or through scripture. Hunger, want, bondage and exile give a listener more reason to hear a new faith, and converts can pass it to their children.

A ruler considers who has listened, their own devotion and generosity, and how the two peoples get on. They can welcome a preacher, let them stay, silence them or drive them out. They reconsider every three months or when someone new takes the seat. A devout preacher may go on in secret after a ban. A harsh ruler who finds out may have them killed. Some of those who heard a preacher hold to the faith more fiercely after an expulsion or a death, and their hosts and the people who sent them have cause to quarrel. A preacher serves for up to five years, only while living among the people who received them. A priest without an employer returns to finding their own food when the mission ends.

With an old and substantial congregation, temple wealth, recent gifts and tithes, exemptions, inequality and a written teaching all give weight to a dispute. The disputed rule can concern rich living, rank, birth into bondage or keeping the old taboos. A branch begins with the old rites and a changed teaching. It can have a book of its own if someone can write it. Local congregations weigh the teaching, the people who back it and the holy places it serves even when their ruler keeps a third faith. A ruler may take sides, and the old priests and houses can hold that against them. Both branches must have worshippers at a site for it to be disputed. Either may take or reclaim the site if its worshippers have the stronger claim, with priests and royal backing adding weight. Devout neighbours on opposing sides grow colder towards each other even if they still share rites, and their war can take on a holy cause.

The report separates conversions by island preachers from conversions through neighbours and has a `Heresies & missions:` line. The yearly CSV records departures, converts abroad, expulsions, martyrdoms, branches, royal conversions, places disputed and sectarian holy wars. `--no-universal-faiths` turns the system off. Its rolls use `World::heresies_rng`.

Two matched small-world pairs used `--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2 --tech-pace 2`, with 300 years requested. The seed 7 baseline reached year 235 within the measurement budget. Each row compares the last year reached by both runs. Figures are off → on.

| Seed | Year | People alive | Preachers sent | Converts abroad | Doctrinal branches | Expulsions | Martyrdoms | Ruler conversions | Disputed sites | Sectarian holy wars |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 300 | 523 → 863 | 0 → 7 | 0 → 30 | 0 → 1 | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 2 | 0 → 0 |
| 7 | 235 | 963 → 570 | 0 → 3 | 0 → 8 | 0 → 1 | 0 → 0 | 0 → 1 | 0 → 0 | 0 → 1 | 0 → 0 |

The scheduled tests also exercise expulsion, royal conversion, reclaiming a disputed site, and a holy war after rival neighbours grow hostile through repeated contact. With the feature off, 120-year runs at `--tech-pace 4` matched `46d70ef` byte for byte in the report and CSV, with fingerprints `8de53c72` and `05141875` for seeds 1 and 7.

### Polities

`polities.rs` makes how a seat is filled, and who comes to rule, grow out of how people live. It never reads the age.

- **The custom of succession changes.** Once a month, settled people under a chief (not nomads) ask what suits them, and come to it with a chance of 1 in 120. A chief's child follows where people hold much with rank (0.55, or 0.35 where the chief is a chief's child); where there is no dynasty and rank is 0.25 to 0.55, the oldest of those who stand out speaks if two houses or two camps stand level; everybody has a say where rank is below 0.25 and there are several camps. A people that no longer bows much (below 0.35) leaves following by birth for how it did it at first.
- **Priests rule more readily with something to rule by:** without a great temple or records, what speaks for them is 0.15 less.
- **Councils need only two peers:** noble houses with more than one member, or where there are not two, the heads of camps among people settled under a chief. Camp heads make a weaker case, and someone who takes power among them ends the council unless enough people follow them.
- **A crown rests on things:** records, a blessed ruler, tribute, a hostile neighbour at least half as big. With none of these, nor far lands, it is 0.2 weaker. A dynasty and a custom of following by birth count once. Noble houses say less against a crown once there is a dynasty, records or provinces, unless the law is written. Law speaks for councils and merchants, coin for merchants, and a feared neighbour or low rank for a league.
- **One rule turns into another.** Whoever won't go when their term is up, among people who hold with rank, is king. When a king is turned out by a rising, or a rule is ended by force, the houses have their say the next month: if there are enough of them and they are stronger than whoever sits there, they take over and one of them the seat.

Measured once on small worlds (`--grid 6 --across 32 --capacity 75 --tribes 2`, two farming tribes unless said: two of 350 years at `--tech-pace 2`, two of 150 from the Bronze Age, two from the Iron Age, and one of 150 from the Stone Age with no farming tribes), share of tribe-months by the age lived in, off and then on. Months without a chief are counted as "band". A sample this small says which way things lean and little more:

| Age | band | chiefs | hereditary chiefs | kings | council | merchants | temple | league |
|---|---|---|---|---|---|---|---|---|
| Stone | 85 → 85 | 15 → 15 | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 |
| Neolithic | 0 → 1 | 89 → 55 | 0 → 20 | 7 → 22 | 0 → 2 | 0 → 0 | 2 → 0 | 1 → 0 |
| Copper | 0 → 0 | 42 → 23 | 0 → 21 | 47 → 56 | 0 → 0 | 0 → 0 | 11 → 0 | 0 → 0 |
| Bronze | 0 → 0 | 37 → 12 | 0 → 8 | 56 → 70 | 2 → 5 | 0 → 0 | 5 → 2 | 0 → 2 |
| Iron | 0 → 0 | 39 → 17 | 0 → 12 | 50 → 59 | 1 → 9 | 4 → 2 | 7 → 0 | 0 → 2 |

"Chiefs" are elected or fought over, "hereditary chiefs" follow by birth. With it on, councils became kingships 7 times and kingships councils 12, against 3 and 1 without, and houses took over 14 times from a rule that was ended. Temples all but vanished. Kings are commoner than the rule of thumb would have them, and merchants rare. Nobody in these runs, on or off, refused to go when their term was up, so nobody was made king that way: the path is there but rare.

The report has a line `Polities:`, with the shares by age and the turns, and the CSV `customs_changed`, `kings_kept_on` and `houses_took_over`. `--no-polities` turns it off; what rule changes into also needs statecraft. Rolls are on `World::polities_rng`.

### Colonies

**Sailing out** (`colonies.rs`). At each year's end a people that knows boats, with a camp of more than
40 grown people, may send households over the water: to the best open coast that boats reach from its own
shore (`Land::sea_links`: other land, or the island a long way round by foot), when that coast is better
ground than any open parcel they could walk to. The chance is 0.2 a year times how far past 40 the camp
is, up to twice. The camp's most ambitious head of a network leads, their kin and then the other heads of
the camp go along up to a quarter of its grown people, and at least 10 grown people must go and 10 stay.
Only those who live in the camp are asked, and the grown people who go, counting spouses and anyone else a
household brings, are at most a quarter of the camp's (10 where that is fewer). The leader takes their
following in the camp one by one, kin first, while they fit; other heads of the camp then come with their
whole following there, or not at all. If the most ambitious head's own household is too large, the next
leads. Whoever is parted from a patron follows the next above them on their own side of the water.
`--no-small-colonies` restores the old party, in which each head brought their whole following from every
camp, and one colony took 321 of a people's 843 grown people. In one history from Italy (`--start italy
--years 35 --seed 2`) the old party sent out 5 colonies with 346 people, children included, and the new
one 3 with 81. The measurements below were made with the old one.
They keep the tongue, customs, gods and calendar, and the coast they land on is theirs.

**The bond.** That people, and any other founded over the water from its parent in its first two years
(across a strait by hiving, or by any other split), is a colony. Its bond starts at 0.7 plus how the two
stood when they parted, and each year loses 0.03, and 0.002 for each parcel between the two lands, and
gets back 0.01 for a faith in common and 0.01 for a tongue. While it lasts the two grow friendlier by 0.08
times the bond a year. It ends when it falls below 0.1, when relations fall below -0.3, when one of the two
is gone, or when the colony's ruler breaks with the mother: 0.25 a year times ambition times disloyalty
times how cool the bond is. A colony whose bond is over is never one again. Nobody who is being
lived as (see `living.rs`) is picked to lead a sailing or breaks a bond as ruler unasked, though they go
along when the head they follow sails. When either is attacked the
other comes to its defence with a chance as great as the bond, sending a third of its people within 6
parcels of the fight who are fit to fight (`tribute::defenders_against`).

Small maps have no coast that boats reach the long way round, so colonies need a full-size map. Two worlds
of 150 years from the Bronze Age (`--start-age bronze --farming-tribes 4`, seeds 5 and 11): 7 and 1
colonies, 6 and 1 of them sailed out, with 632 and 121 people; bonds lasted 14 to 44 years, and ended 2 and
0 times by cooling, 2 and 1 by a colony's ruler and 3 and 0 when a people was gone; nobody came to the
other's defence, as no fight was near enough. Against the same seeds with `--no-colonies` (one history
each): 3418 and 2910 people alive against 2686 and 1366, 12274 and 6837 sea crossings against 7870 and
6670. The report has a line `Colonies:`, the CSV `colonies` (now), `colonies_founded` and
`colonies_defended`. `--no-colonies` turns it off. Rolls are on `World::colonies_rng`.

### Seats of power and subject peoples

A chief has a seat (`realms.rs`). People, walls and the chief's own camp draw it there, and it takes a stronger pull to move it. A runner takes the roads, fords and crossings a trader would. At 7 km over easy ground on foot the chief's word carries half as far as at home. Horses, records and governors help. The more far parcels one court has to answer, the less any of them hears from it. In seeking land a people values a parcel it can reach, especially one with neighbours of its own. A camp cut off from the seat may come under a nearer chief.

Where people have fields or walls, those who would leave reckon with the watch they must keep, the food they can take and the kin, protection and trade they give up. A handful stay with the camps they know. A band that does leave tries to take its fields and the ground round them, leaving a way through to the other camps. Hunting bands still part readily.

**What a chief has to rule with grows with the age** (`MEANS`: 0.2 in the Stone Age, 0.3 in the Neolithic, 0.7, 1.1 and 1.5 with copper, bronze and iron; 1 with `--no-tech-eras`). It sets how far word carries and how much one court can hear. Below 1 it also makes chiefs less eager to conquer, tributaries slower to be drawn in and partings easier. A camp of more than 50 grown people may send households out in peace when there is unclaimed land within reach. More crowding and less authority make this more likely. The households look first to leaders in that camp. With camps disabled, the count is for the whole people and the frontier is measured from their land. The old rule counted the entire people as one village, even across several camps, and let it split without any open country (`--no-village-frontier`). A far camp goes on as a people of its own, and empty ground that nobody hears from, sows or needs is forgotten.

Under a chief with the means, far camps of 14 grown people or more come to go by a name of their own instead, and are a province like any other.

After years of tribute a weaker people may come under the same ruler as its protector. A marriage or a hostage at court helps. They keep their speech and gods, and often their old chief as governor. A conquered people too can live on as a province. The governor takes dues on grain and stores above two months' food. Some is kept back and some eaten on the road. The ruler pays the fighters there who follow them.

Being ruled by strangers rankles, all the more when the ruler puts down other gods. Dues, hard justice and distance add to it. A hungry year, defeat, an empty store or a new ruler gives a governor an opening. News of a rising heartens others of the same tongue or faith. A province that wins takes its households and its old name back. Intermarriage, mild rule and shared gods wear away the distinction over generations.

Two worlds of 49 land parcels over 600 years (`--grid 8 --across 42 --capacity 135 --farming-tribes 4 --tech-pace 2`, seeds 5 and 17), at the median year of each age:

| Age | Members of the most populous people | Largest share of the land |
| --- | --- | --- |
| Neolithic | 145 | 29%, mostly hunting range |
| Copper | 339 | 35% |
| Bronze | 645 | 31% |
| Iron | 1,161 | 33% |

After year 50 the largest people held 31% of the land at the median. Someone held over a third in 37% of all years, for up to 112 years on end, and over half in 15%, for up to 50. Nobody reached 70%. 173 peoples parted in peace, which none do from the Bronze Age on, and 5 of 10 risings won.

**Dues against what there is** (`--no-fair-dues`). Dues used to rankle as much as they ever could from one month of food a head, and in Italy 98% of the
provinces that paid were over that, so a mild ruler was resented like a greedy one. Now what counts is the share they take in a year, grain for the seat included, of what
the province has, up to a third of it (`CRUSHING`).

**Settling in** (`--no-settling-in`). What sets a province apart used to wear off by 0.012 a year times how mild the rule is, and come back by 0.03 times how little word came
from the court, whether or not anybody had cause to complain. At the usual distance the two evened out at some 0.45, and it takes 0.1 to be one people: of 75 provinces that had been peoples of
their own, in four histories of Italy, none ever was. Now it wears off by 0.027 (`SETTLES`), which takes some three generations of mild rule, and comes back only as far as the province is aggrieved.

`--no-realms` turns this off. Rolls are on `World::realms_rng`. In the yearly CSV, `largest_realm_land` and `largest_realm_people` measure the **same** people, first by parcels then by population, against all dry land and everybody alive and born. `pieces_per_realm` counts pieces joined on foot among peoples with land. `provinces` counts those still distinct and `province_revolts` counts risings to date.

The same-build comparison below uses `--grid 6 --across 32 --capacity 75 --tribes 3 --farming-tribes 2 --years 300 --tech-pace 2`, comparing `--no-village-frontier` to default on at year 300. Open land gates peaceful village splits, though `allot` still handles parcel choice once a split happens (preferring open land over held parcels).

| Seed | Living tribes | Largest realm land | Same realm's people | Pieces per realm | Provinces | Province revolts | Civil wars |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 6 → 3 | 28.6% → 50.0% | 13.2% → 45.8% | 1.00 → 1.00 | 5 → 3 | 2 → 0 | 12 → 4 |
| 7 | 5 → 1 | 42.9% → 100.0% | 25.7% → 97.1% | 1.00 → 1.00 | 4 → 7 | 0 → 1 | 7 → 10 |

Faction splits fell from 29 to 5 on seed 1 and from 24 to 13 on seed 7; peaceful breakaways fell from 14 to 3 and from 21 to 3; total tribes ever founded fell from 38 to 11 and from 38 to 21. Final population changed from 2,179 to 1,924 on seed 1 and from 764 to 793 on seed 7, while seed 7 consolidated into a single living realm across the island.

### Soldiers in place of grain and a voice in the assembly

Once a year a ruler weighs what food a province would send against the fighters it could spare (`socii.rs`). The reckoning allows for exemptions, the governor's customary share, the journey and a steward's help. Food is worth less to a full household. An ambitious ruler, one lately beaten or at siege, or one with few fighters to face a hostile neighbour prizes the men more. Word has to reach them, and a disloyal governor or a province with a grievance holds some back. To change the terms the ruler must reckon one worth half as much again as the other. A change stands for at least five years.

A province owing soldiers pays neither yearly dues nor grain for the seat. When the ruler marches for land or conquest, the governor calls on grown people fit to fight who aren't going already. They fight, share the spoils and lose time from the fields with the rest of the host. Governors send theirs to a siege too, and it counts as service when the town falls; when it is stormed only those already at the walls count. At the year's reckoning the share who went weighs against the ruler, the fallen more heavily, and food brought home eases it. `--no-soldier-dues` keeps the old food dues.

A subject province remembers the years it served, how many went and how many fell, even with the ordinary muster. Each adds to its chance of asking for citizenship. Generosity, need of fighters and fear of a rising all weigh in favour. Ambition weighs against. Where an assembly sits, citizens weigh kinship and liking for the governor and service together against sharing land or spoils. Whoever is played casts no automatic vote, makes no request or ruling and is never called by the governor.

Those admitted face the same test as other townspeople. They must be free, grown and have fields or enough coin. Only a fifth of what marks them as strangers counts against the ruler, and their attachment to the old people wears away another 6% a year. A refusal adds 0.25 to grievance and stirs adjoining subject provinces that have served and still wait. It takes five years and fresh service to ask again. Home districts keep their voice throughout. With `--no-enfranchisement` all towns use the old test from the start and nobody asks.

Rolls use `World::socii_rng`. The yearly CSV counts provinces presently owing soldiers, changes to those terms, extra calls, all recorded provincial marches and deaths, requests and grants (`soldier_provinces` through `citizenship_grants`). All but the first are counts to date.

Four histories of Italy (`--start italy --years 100`, seeds 1 to 4), before the three rules for provinces and oaths (`--no-fair-dues`, `--no-settling-in`, `--no-kept-oaths`), with them, and with soldiers and citizenship as well. The shares are means over the years from 51, the rest totals:

| | before | those three | and these two |
| --- | ---: | ---: | ---: |
| Largest realm's people | 31% | 24% | 21% |
| Largest realm's land | 26% | 25% | 20% |
| Province risings | 31 | 19 | 5 |
| Provinces that settled in | | 29 | 33 |
| Rulers turned out by most of their people | 36 | 75 | 57 |

Provinces took on soldier dues 128 times, and 59 of 85 owed soldiers at the end. Provincials marched 2,191 times, but governors called only 350 of those; the rest would have gone anyway. 149 fell. Of 23 requests for citizenship 21 were granted. So provinces rise far less, and realms are no larger for it: what large ones lose now goes mostly with factions, turned-out rulers, heirs and conquerors. The bargain is a mild one, as most provinces on it pay no food and are seldom called. One realm in seed 4 makes much of the first column, and four seeds can't tell the difference in size from chance.

### Satraps and the grain of the provinces

Much of an empire was already there before `satraps.rs`: provinces with their own name, tongue, customs and gods, governors who collect dues and keep some back, a guard paid from the ruler's store, risings that win a province its freedom, and harsh or foreign rule against mild rule, shared gods and marriages deciding whether a people rises or settles in (all in `realms.rs`, with `tongue.rs`, `statecraft.rs`, `civil.rs` and `heirs.rs`). What a governor does with the post is new.

**Holding back.** Of the ruler's part of the dues a governor keeps, past the custom, up to 0.6 of the rest, by ambition, want of loyalty and how little word comes from the court.

**A following.** A governor keeps six months' food by and gives up to 0.3 of what is over in a year, by ambition, to the great (nobles, rank 0.55 or more) and the fighters of the province. Each guest takes the governor for patron with a chance of gift / (gift + 1.5), less for the loyal. In a rising each fighter sworn to the governor counts twice on the province's side. Those who look to the governor before the ruler also stand with the governor in a war for the seat, by the bonds `civil` already weighs.

**Marching on the seat.** When the ruler is new or a child, the realm was beaten, the store is empty or a quarter of the province is hungry, a governor with three or more sworn locals goes to war for the seat with a yearly chance of 0.3 × drive × the share of locals sworn, before their nerve is asked as for any rival (`civil::takes_up_arms`).

**Grain for the seat.** Twice a year a seat of 40 grown people or more, under a chief with the means of the Copper Age, sends for grain where its hearths have less than three months' food a mouth. Each governed province spares the governor’s hearth and gives up to half of what the others have above four months a mouth, the governor holding back some as with the dues. Porters or ships carry it through bandits, pirates and tolls as tribute goes, and a tenth spoils on the way. A siege at either end, a governor at war for the seat, a province that has risen or sea with no boats to cross stop it. What is taken per grown person counts as dues in the province’s grievance.

One small world over 250 years before the merge with naval warfare (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2 --tech-pace 4`, seed 1), off and on:

| | `--no-satraps` | default |
| --- | ---: | ---: |
| Alive at the end, peoples | 2,915, 7 | 2,862, 2 |
| Largest realm's land, people | 32.1%, 39.7% | 75.0%, 67.0% |
| Provinces, risings | 4, 0 | 4, 1 |
| Civil wars | 10 | 3 |
| Grain asked / came to the seat | | 7,261 / 6,455 in 44 shipments |
| Held back, given to guests | | 139, 685 |
| Took a governor for patron, marches | | 84, 0 |

The first grain went out in year 179, when the first governor with a following appeared too. None was robbed and none stopped in this run, and no governor marched. One seed says little about the size of the realm or the number of wars.

`--no-satraps` turns it off. Rolls are on `World::satraps_rng`. The report has the lines `Satraps:` and `Grain for the seat:`, the CSV `satrap_held_back` to `annona_cut`, and the live view `seat_fed`.

### Crowns

**A king has more to rule with** than a chief (`crowns.rs`): 1.6 times what the age gives (see Seats of power), so word carries further and more far places can be minded. Councils, merchants and leagues have 0.85 times as much. A king is also 1.4 times as likely to go for a neighbour's land. The size of a people speaks for a kingship, by up to 0.3 at 320 grown people, and as far as 0.15 against it under 80.

**Most of a people don't leave.** When more than half of the grown people would go, over a quarrel, a new chief or a foreign one, they stay and their leader takes the seat at the start of the next month. The last ruler goes off with those who still stand by them, if there are eight or more, or else lives on among the rest. A kingdom stays one, under a new family.

**Whoever raises a ruler follows them** (`--no-kingmakers`). Several heads often stand behind the one who takes the seat, and had they all left they would have followed that one from then on. If they stayed, each used to go on as a rival the next day, so that the new ruler had few people of their own. Now each head who doesn't already follow somebody takes the new ruler for patron, and may think better of it later like any other client. Whoever is played decides for themself. It only counts where the seat changes hands without a war for it.

Four histories of Italy (`--start italy --years 100`, seeds 1 to 4) without it and with it, among peoples of 400 or more: without it, the new ruler's own following was 6% of those behind them at the median, and other heads stood by in all 51 cases. Most of the people turned a ruler out 38 and 17 times, the median reign was 1.2 and 2.7 years, and of those who followed a ruler turned out that way 28 of 35 and 10 of 16 were gone within two years. The largest realm had 22% and 23% of the people from year 51 on, no difference that four seeds could show.

Two usual-size worlds of 400 years (seeds 5 and 17), from year 100. In seed 17, kings went from 29% of all realm-years to 38%, and their land from 8.9 parcels on average to 21.3 (878 people), against 5.6 for a chief; before, a chief had 4.5. Splits where most people left went from 14 of 62 to 1 of 52. In seed 5 there were few kings (4% of realm-years, 7.6 parcels, against 3.0 for a chief) and priests had 42%. Over both, the largest realm had a third of the island or more in 47% of years, and 70% or more in 20%, for 111 years at the longest. Nearly all of it was held for 38 years at the longest.

`--no-crowns` turns this off. It draws nothing at random. The report has a line `Crowns:`.

### Secession

**Will the ruler let them go?** A following that has made up its mind to leave, alone or with others of the same speech, reckons who would come after it (`secession.rs`). Where there are fields or walls, each side counts those who would turn out for its leaders, by loyalty down the chain of patrons and by the custom of who fights. A household going away sends nobody after itself. Wanderers and outcasts part as before, as do people without a ruler or with one played by hand.

Readiness to march starts at 0.2. Ambition adds up to 0.6 and harsh custom up to 0.5. Multiply by the ruler's share of the two sides' fighting strength and by how well word carries to the departing leader's camp. A siege cuts the chance to a quarter, a recent defeat to two fifths. Before setting out the leader weighs that chance of pursuit, multiplied again by the ruler's share of strength. The least ambitious turn back that often, the most ambitious never.

**A gift or a fight.** A ruler who stays home offers food as often as their generosity allows. The harshest custom halves that chance. They must have a quarter of a month's food for each departing hearth besides their own and a month left over. The leader accepts with a chance of 0.6, plus up to half for loyalty, less up to half for ambition and a quarter for each point of grievance. Only then does the food change hands, and the grievance halves. Those who refuse go free.

Those who meet in the field fight an ordinary battle. If the ruler wins, the survivors bear a grudge of 0.4 and the leader may be put to death, forgiven or sent into exile. If the ruler loses, the survivors part with relations at −0.4 and the defeat is felt for two years.

In two small Bronze Age starts (grid 6, seeds 5 and 17, 100 years each), each had one offer of food, refused, and neither saw a pursuit.

**Whether it makes realms any larger.** Three histories of Italy (`--start italy --years 100`, seeds 1 to 3) with this, demands for tribute (see Submission) and
small colonies (see Colonies) each alone, all together and none of them. Some runs were stopped after year 90, so each seed is compared over the years that all five reached, from year 51:

| largest realm's share, seeds 1, 2, 3 | of the people | mean | of the land | mean |
| --- | --- | ---: | --- | ---: |
| none | 19%, 17%, 14% | 17% | 17%, 16%, 20% | 18% |
| secession alone | 14%, 12%, 13% | 13% | 16%, 12%, 19% | 16% |
| small colonies alone | 11%, 18%, 14% | 15% | 12%, 14%, 22% | 16% |
| submission alone | 15%, 38%, 11% | 21% | 15%, 27%, 19% | 21% |
| all three | 23%, 21%, 22% | 22% | 22%, 14%, 28% | 21% |

All three together had more of the people in every seed and more of the land in two of three, but that is a fifth of Italy and no empire, and three histories
can't rule out chance. Neither secession nor small colonies did it alone. With all three, rulers marched after those who left 18 times and won 13, and of 82 demands
53 were met; 14 wars over the rest took 11 peoples.

`--no-secession` turns this off. Decisions draw on `World::secession_rng`. The report and the six `secession_` columns count those deterred, let go, bought off and refusing a gift, and the marches and victories of rulers.

### Guards

Of 1,513 European monarchs from 600 to 1800, 22% of deaths were violent and 15% outright murder (Eisner, "Killing Kings", *British Journal of Criminology* 51, 2011). Of the 69 rulers of the undivided Roman Empire 62% died violently (Saleh, *Palgrave Communications* 5, 2019), which is about how it used to be here for everyone.

**A ruler is watched over** (`guards.rs`) by those who camp with them: grown kin (0.7 each), the fighters and others they keep (1 and 0.5) and their followers (0.25), as far as each is loyal, not fed up, and has no grudge of 0.2 or more against them. All but kin do 0.4 as much for a ruler with nothing, and half of the rest is made up at 6 months of food. Kings have more of them, as they have more officers (see Crowns), and someone new in the seat is only 0.6 as safe, for want of knowing whom to trust, until 5 years have passed. Two such guards keep off half of the most that guards can, 85% of a murderer's chance. Where there are guards and food enough somebody tastes it first, which takes up to 70% off what is left of a poisoner's. When someone comes openly and alone the guards add up to 3.4 to the ruler's roll. Against a whole party of avengers (see Avengers who go together) they don't: whoever turns out to stand by the ruler is counted one by one there. A ruler's fighters count among these guards, and not a second time as those of anyone else with a retinue do.

**Killing one is a great crime.** Before, nobody was left to judge it. Now whoever has the best claim to follow the dead ruler does (the one custom names, a child or other kin, or the strongest follower), with the dead ruler's people behind them, unless the accused has 1.5 times their strength. They track down the killer in up to 80% of cases, by how many cared for the ruler (less for poison), but not when they had a part in it. It is punished 0.35 harder than another killing, which mostly means death or exile, and costs half of what the convict has, and their kin their good name, but for those who are the dead ruler's kin too: a prince who kills the king doesn't shame the widow or the other children. Those caught name whoever sent them 0.3 more often.

**So fewer dare.** Whoever has a mind to it, in secret or in the open, thinks of the guards and of the hunt first. Having the seat afterwards takes away up to 60% of that fear, for the ambitious and disloyal, and a hired killer asks up to 3.5 times the price. Someone poor, new, lonely or hated is in as much danger as ever. Nobody has to get past themselves, so a relative or retainer who plots has one guard less to think of, and a hired killer isn't even asked by someone who can't pay for a guarded ruler. Someone from another people is home again before anybody can judge them, and has only the guards to fear. Rulers also go for others in person only 0.4 times as readily.

**Going in time.** From 52 on a ruler may tire of it, up to 3% a month at 72, and hand over to a grown child or whoever custom names, the ambitious least. One whom few can stand may flee for their life, and one up against 1.5 times their strength or more may give way without a fight. Those who were turned out may go into exile, the more so where justice is harsh. Whoever goes is no longer in the running, so priests, councils, merchants and leagues name somebody else and are ruled as before. A king's child with a bad name (infamy of 0.22, which a single conviction leaves for two to three years) is passed over for the next, whether the king died, stood down or fled.

Two Iron Age worlds of 110 years (`--grid 8 --across 42 --capacity 135 --tribes 4 --years 110 --tech-pace 2 --start-age iron`), without and with guards:

| | Seed 17 | Seed 18 |
| --- | --- | --- |
| Reigns ended | 92 → 108 | 140 → 100 |
| By murder | 27% → 4% | 33% → 6% |
| Of rulers who died in power | 54% → 11% | 57% → 19% |
| In a fight for the seat | 1% → 2% | 7% → 2% |
| By a natural death | 14% → 21% | 15% → 17% |
| Alive (turned out, stood down, term up) | 50% → 65% | 42% → 69% |
| Mean reign, all | 5.8 → 6.3 years | 4.9 → 6.1 years |
| Chiefs: murdered, mean reign | 24%, 7.2 → 2%, 7.0 | 27%, 4.2 → 7%, 5.9 |
| Kings | 30%, 4.1 → 7%, 4.4 | 55%, 3.1 → 0%, 5.6 |
| Priests | 25%, 8.3 → 0%, 19.2 | 33%, 6.4 → 7%, 6.2 |
| Attempts in secret on rulers, stopped | 6 of 8 | 7 of 12 |
| Heirs passed over | 0 | 0 |
| Everybody's deaths (births) | 5,879 (8,711) → 6,539 (8,711) | 7,046 (9,862) → 6,393 (9,242) |

Five of the ten murders left in these two were for the seat. Reigns hardly last longer than without guards, since far more rulers now leave the seat alive, and two worlds are too few to tell the rest from chance.

Three small worlds of 400 years (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2 --tech-pace 2`):

| | Seed 3 | Seed 8 | Seed 21 (347 years with guards, when it was stopped) |
| --- | --- | --- | --- |
| Reigns ended | 213 → 182 | 135 → 110 | 253 → 259 |
| By murder | 13% → 3% | 11% → 13% | 17% → 6% |
| Mean reign | 8.1 → 9.8 years | 8.9 → 11.7 years | 8.5 → 8.7 years |
| Everybody's deaths (births) | 21,188 (24,887) → 12,413 (14,668) | 11,270 (12,602) → 4,418 (4,783) | 28,812 (33,342) → 33,411 (38,126) |
| Heirs passed over | 0 | 0 | 0 |

In seed 8 guards made no difference to how many were murdered, and far fewer people lived there (434 at the end rather than 1,516). Attempts in secret are few, 11 in the small worlds. No heir was passed over in any of the five, even at the lower threshold: it takes a king with a disgraced elder child and a grown younger one of good name, and that didn't come up.

**Not every violent end is a murder.** A ruler counts as murdered only if somebody set out to have them dead: in secret, or by going for them. One who dies going for someone else (or beside whoever does), in a fight with or between gangs or over the road, or in another open clash (between nobles and commoners, in a riot, standing by the one attacked, holding a captive) is counted as that instead. The death itself, and how the chronicle tells of it, are the same. In two of the small worlds above, stopped early (`--seed 3 --years 275`, `--seed 21 --years 288`, `--tech-pace 2`), murder falls from 5% to 4% of 98 reigns and from 6% to 3% of 88. The tables above were counted the old way.

`--no-guards` turns this off. Rolls are on `World::guards_rng`. The report has a line `Rulers:`.

### Civil war

`civil.rs` lets a people go to war with itself over who rules it. Before, every quarrel over a seat was over in a day, and whoever lost it lived on and never came back for it.

**It begins** in one of four ways, and only when enough people stand behind both sides (at least five besides each leader) and whoever would begin it sees some hope: none at 0.35 times the other side's strength, all there is at 0.9, and less for the less ambitious.

- Someone won't go when their term is up, and whoever was to follow takes up arms. Those of an ambition above 30, not 50, now think of staying, and it is enough to be as strong as the one who was chosen.
- Most of a people has risen (see Crowns), but the ruler has people left and fights.
- Someone who would have walked out over a new chief means to have the seat instead.
- Someone with **a claim** comes back for it.

**Sides are people.** Each grown person looks at whom they follow, their kin, who feeds them, their captain, whom they would rather have, what they have to complain of and what the head of their own network does. Many stay at home. Each month the least attached of the weaker side may go over, with those who follow them. The sides meet in about one month of three, with the same strength, horses, chariots and drill as in any battle. The stronger wins more often, as the square of their strength. Where they are even about 5% of the winners fall and 10% of the losers, and four times that share of beaten leaders.

**It ends** when a leader falls or is taken, when a side is down to five, its leader included, or to 0.3 of the other's strength, or, after nine months, when people have had enough: then the rival leads theirs away as a people of their own, on bad terms, or the weaker gives in. Nobody follows anybody into another for five years. A rival who won over a term that was up restores the rule there was, and a king who comes back is king.

**A ruler nobody stands by** (no more than four besides themself) loses the seat to such a rival at once, with no war: it changes hands, and the last ruler fares, as after one. In a rising they are turned out as in Crowns. While a war lasts, terms and ways of ruling wait. One that has nothing left to win, because nobody lives under a chief any more or neither leader is left, comes to nothing.

**Claims** (`World::claimants`) are held by those put out of a seat, those who fled one or lost a war for one, and a dead ruler's eldest child who was passed over where children follow. They fade over thirty years. At home a claimant calls on whoever remembers, above all those fed up with the ruler. Abroad they need a host next door: one who leads them, outcasts, or a chief who bears those at home ill will, much less one with a treaty. A host sends up to 30 fighters, never more than half of its own, who go home again after.

**Losing a seat is more dangerous.** Whoever loses a fight for one dies of it in 40% of cases rather than 20%. The winner may have the beaten put to death: the harsher the custom, the prouder and meaner the winner and the deeper the grudge, the likelier, and much less so for kin and for those who gave way. The proud give way later and seldom. Plotters see only a quarter of the guards there are and a third of the outcry to come, and killers ask less on top, so more of them try. The guards are as good as ever when they do.

Three small worlds of 400 years (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2 --tech-pace 2`) and one of 150 from the Iron Age (the same with `--start-age iron`), off and then on:

| | Seed 1 | Seed 2 | Seed 3 | Iron, seed 1 |
| --- | --- | --- | --- | --- |
| Reigns ended | 224 → 325 | 146 → 156 | 129 → 172 | 111 → 93 |
| By murder | 3% → 5% | 3% → 2% | 9% → 8% | 4% → 6% |
| In a fight for the seat | 3% → 11% | 2% → 7% | 2% → 10% | 5% → 15% |
| Killed otherwise | 4% → 9% | 4% → 14% | 5% → 4% | 5% → 2% |
| By a natural death | 28% → 16% | 25% → 29% | 37% → 17% | 13% → 12% |
| Alive | 62% → 59% | 66% → 47% | 47% → 60% | 74% → 65% |
| Attempts in secret on rulers, stopped | 1 of 1 → 13 of 18 | 1 of 2 → 1 of 1 | 2 of 4 → 16 of 22 | 2 of 4 → 15 of 18 |
| Wouldn't go when their term was up (made king) | 0 → 2 (2) | 0 → 0 | 0 → 0 | 0 → 0 |
| Wars over terms, risings, successions, claims | 0, 3, 8, 21 | 0, 0, 1, 3 | 0, 2, 8, 5 | 0, 2, 4, 3 |
| Mean months, battles, deaths | 3.5, 40, 151 | 2.0, 3, 11 | 3.7, 23, 134 | 4.1, 10, 38 |
| Won by the rival, by the ruler, parted | 19, 13, 0 | 1, 3, 0 | 8, 5, 1 | 4, 4, 1 |
| Claimants who came back (from abroad), got it | 21 (3), 14 | 3 (0), 1 | 5 (0), 3 | 3 (0), 2 |

Over the three long worlds violent ends went from about 11% of reigns to 24%, just under the 25 to 40% that would seem natural. Most who lose a seat still live. Refusing to go stays rare, and neither time did whoever was to follow take up arms, so wars over terms are only seen in tests. Most wars are over within half a year, in one or two battles, and few end with a people parting. Four pairs of worlds are too few to say more than that. They were run before rulers nobody stood by lost the seat at once and a few smaller things were put right, so the same seeds now give somewhat different worlds.

The report has a line `Civil wars:` and the CSV `civil_wars`, `civil_war_deaths` and `counter_coups`, all counted from the start. `--no-civil-war` turns it all off. Rolls are on `World::civil_rng`. Claims in it need nothing else, but wars over terms need statecraft, over risings crowns, and over successions `Config::breakups`.

### Tolls and smuggling

Where a track or road crosses the land of a chiefdom, its chief asks a **toll** of
barter and merchandise (`tolls.rs`): 3% to 15% of the food, goods and coin, the more
the less generous the chief is. Friends pay less, those tied by tribute nothing, and
gifts, tribute and slaves pass free. A load that no longer pays stays at home, so a
dear road is walked less and grows over.

Where the toll is 8% or more, the grasping may rather **smuggle**: they leave the road,
which tires them (0.02 months of food each), and are likelier to when a gang whose boss lives
there shows them the way for 30% of what they save. The chief's people catch 2% of them, up
to 23% in a close-knit tribe with a watch and fighters, and half as many with a guide. Those lose
half of what they carry and some of their name, and are beaten where custom is harsh. So people
reckon it up first, and only go where they can expect to be 2% of the load better off: not with
a small load, for a low toll, or past a watched road.

`--no-tolls` turns it off. The report has a `Tolls:` line, and `--csv` adds `tolls` and
`smuggled`.

### Names, bad wares and written complaints

Whoever sells something has a **name** (`reputation.rs`), from -1 to 1, and a different one with each people. So have craft guilds and merchant houses, whoever is in them, and whole peoples. What someone is thought of is their own name, and 0.35 times what
theirs leaves open of that of their guild. Someone nobody has heard of counts for half of their guild's.

A sound deal adds 0.01 for each month of food in it, 0.03 at most, and less the better the name is already. **Bad wares** are passed off by those whose ambition their generosity doesn't hold back: up to one deal in five by the most grasping. They do it more when they
have nothing left, 0.6 times as often in a guild, half as often where both peoples weigh things alike, and less with a good name to lose. A merchant house lives off the difference and minds neither guild nor scales: five times as often. The buyer is out by 35% of the price, which the seller keeps.
Innkeepers water their beer in the same way.

A buyer finds out 45% of the time, or 85% if they know metal or can weigh what they got. They send to have it made good. Whether the seller does depends on greed, generosity, wealth and shame. If they don't, that is a grudge, and two in five send the messenger away **with contempt** as well.
A chief both live under makes them pay half the time. If anyone of the buyer's people can write, and there was a third of a month of food or more in it or their messenger was scorned, it is **written down** and read out among the seller's people. Complaints are counted for ever. Whoever has four is notorious.

| | Cost to a name |
| --- | --- |
| Caught, and made it good | 0.05 |
| Caught, and a chief made them | 0.2 |
| Brushed it off | 0.35 |
| and scorned the messenger | 0.15 more |
| The complaint is read out at home | 0.12 there |
| A debt to a house or tavern never paid | 0.25, and 0.09 for whoever they follow |
| Found guilty of a crime, rightly or not | 0.15 |
| A people broke a treaty or league | 0.5, with everyone |

**Word travels** with trade. Each time a caravan or party comes home from another people, 5% of the way to 0.8 of whatever is said more strongly there takes hold, 5% more with a tavern in either place and 5% more if both keep records. Names fade by half in 14 years. An eldest child gets half of a dead
parent's. A house keeps its name when its master dies.

What a name does:

- Below -0.45 with a people nobody there buys from them, **a boycott**, until it is above -0.25 again. Nobody drinks at such a tavern.
- A house gets up to 15% more or less for its wares.
- Houses and innkeepers lend up to 1.5 times as much to someone with a good name, less to those with a bad one, and 0.7 times as much to strangers.
- It counts when people choose who leads them, and in whom they suspect of a theft.
- Peoples who broke their word find it harder to swear peace with anyone.
- Guilds fine members whose name at home is below -0.2 a third of their coin, and throw out those with three complaints or caught six times.

In eight worlds of 700 years, 18,384 of 3.2 million deals were crooked, one in 180. 12,099 were found out: 5,839 made good, 397 on a chief's word, and 5,154 brushed off, two in five with contempt. 1,173 complaints were written down, up to seven against one person. There were 1,590 boycotts, and guilds threw out 235. Merchant houses with a good name
made 0.29 on each of 1,417 caravans, and those with a bad one 0.12 on each of 115. Population was much the same with it as without.

The report has a line `Names:`. `--csv` adds `frauds`, `frauds_found`, `complaints`, `boycotts`, `expelled`, `defaults` (all so far) and `house_name` (the mean of merchant houses). The live view says what is said of each guild and house, and who among a people is known for bad wares. `--no-reputation` turns it off.
Rolls are on `World::reputation_rng`. Left out: noble houses with a name of their own, names in marriage and in choosing a patron, and slander.

`World::stats.trade` counts journeys, food and goods traded, food lost, deals
abroad and at markets, tracks and roads, detours, journeys called off or
escorted, and sickness carried.

The report gives each tribe the markets on its land and the road and track
parcels across it, and sums up trade over the run. `--csv` adds, for every
year, `markets` (that month's), `roads` (parcels at 0.5 wear or more) and
`trade_trips` (so far), all 0 with trade off. For terrain it adds `area_km2`
(held by tribes), `density_km2`, `pop_island`, `pop_river`, `boat_adults`,
`bridges` and `mills` (standing and working), all 0 with `--no-terrain`. The
report's technique table lists boats and water mills only on a terrain map, and
coinage only with guilds on.

## Coinage, guilds and merchant houses

`guilds.rs` adds coins and three kinds of association. All of it needs trade:
`--no-guilds`, `--no-trade` or `--no-camps` turns it off (`guilds::on`). Every
roll described here comes from a stream of its own (`World::guild_rng`).

### Coins

**Coinage** (`Tech::Coinage`, bit 28) needs no other technique and is not a
learned craft. It is worked out by a roll of its own, only in a tribe with a
market, by an adult who doesn't know it, is not bound and has a food debt of -0.3
or lower (that much in reserve). The monthly chance is the chance of tinkering,
times `9e-6 × (2 × mind)²` (mind is the mean of inventiveness and intelligence,
ease 1.0), times the tribe's number of market camps, times 2.5 if one of its
adults can write and 1.5 if one knows copperworking, bronze weapons or
ironworking, times 3 if the tribe holds silver or 2 if only copper. Where there are
ages it belongs to the Iron Age, as in Lydia: nobody thinks of it before one of the
tribe's adults knows ironworking (see Ages). It takes up
the month (0.15 food of tinkering) only if something comes of it. After that it
spreads like any ordinary technique. A tribe **uses coin** once one of its adults
knows it.

`Sim::coin` is each sim's own money, counted in months of food. It doesn't spoil,
weighs nothing and can't be eaten.

- **Minting.** With mining on, coin is struck from silver and copper with
  charcoal, and there is none without them (see Mining, metallurgy and salt).
  Without it, an adult of a coin-using tribe with a store of 6 or more, under 12
  coin, not hungry and not bound, turns 10% of their store beyond 5 months' needs
  of everyone who lives off it into coin each month, up to 12 coin. The food is
  gone (it paid for the metal and the work).
- **Inheritance** is personal: coin goes to the heir themself, not to whoever
  leads them. With no heir it goes to the chief. Where the dead leave a living
  spouse or other children in their tribe, the heir or chief has half and those
  share the other half evenly (all of it with neither heir nor chief). With
  nobody at all it is buried.
- **Force.** Raiders take the same share of their victims' coin as of their food,
  with no limit on what they can carry, and that share of the chest of any guild
  whose master is among the victims. The raiding party shares it, the leader
  taking a double share. A sim who is
  bound loses their coin along with their other property.
- **Paying.** Coin changes hands only if the payer's or the receiver's tribe uses
  it. The chief's land fee is taken in coin as far as the payer's purse goes.
  Debts that food doesn't cover, at collection or at a sale's settlement, come
  out of the purse. Land, slaves and ransoms can be bought with coin; a hungry
  seller takes coin only for what the buyer's spare food won't cover. A builder
  who isn't hungry takes their wage for a commission in coin if the payer has it.
  An employer with 2 coin or more gives a specialist who was paid in full and
  isn't hungry 0.05 coin a month on top.

### Light coin, moneychangers and bills of exchange

A ruler whose silver is short or whose seat is under strain may turn a measure
of silver and a measure of copper into twice as many coins bearing the same
stamp. Ambition can make it tempting. A name worth keeping, or a stamp already
known to be light, makes it less so. People part with the light coins first
where they pass. With weights, writing and experience, sellers count a light
coin for less, so the same wares cost more pieces. Abroad a well-known light
stamp may cease to pass at all. News of it tells against the mint and its ruler.
The stamp travels with the metal, through a sale, inheritance, fine or robbery.

Merchant houses and completed temples keep deposit accounts alongside their
own chests. They take a fee on deposits of foreign or light coin. A
moneychanger can buy such coin with full-weight coin from their own chest at
what they reckon it worth less a fee. Keepers can lend a share of deposits,
weighing much the same things a neighbour would before lending. A depositor in
want or with reason to doubt the keeper may ask for their coin back. If there is
too little cash, others ask for theirs too. Loan defaults, a failed house and a
sacked temple can leave claims unpaid.

A merchant house or scribal order that can write may issue a bill against
sound coin put down at home. A trusted desk at the far market pays the bearer
from its own coffer. It has a claim on the issuer's cash, which can be set
against a later bill going the other way. The bearer carries the seal down the
road and still carries coin for the part the bill does not cover. If the far
desk cannot pay or will no longer trust the seal, the bearer gets nothing
there and can recover the stake at home if the issuing desk still stands.

The report and yearly CSV count light coin minted and tendered, assays,
exchanges, deposits and loans, runs and losses, and bills. The live view
shows deposits held, money out on loan, bills redeemed and extra coin struck.
With banking on, the report’s coin total also includes coin held in public works.
`--no-banking` turns all of this off.

Matched runs from iron, seed 19, through year 125 (`--grid 6 --across 32
--capacity 75 --tribes 2 --farming-tribes 2 --start-age iron --tech-pace 2`).
The flows are totals through that year.

| Measure | Banking off | Banking on |
| --- | ---: | ---: |
| Coin on the island at year 125 | 2,070.163 | 2,765.149 |
| Debasements / extra coin struck | 0 / 0.0000 | 26 / 20.3115 |
| Light coin tendered, including repeat payments | 0.0000 | 19,213.0905 |
| Assay discounts / refusals | 0 / 0 | 172,923 / 146,966 |
| Exchanges / coin exchanged | 0 / 0.0000 | 743 / 283.7322 |
| Coin deposited / claims still held | 0.0000 / 0.0000 | 671.5853 / 221.8170 |
| Loans / coin lent | 0 / 0.0000 | 167 / 282.9232 |
| Runs / unpaid claims | 0 / 0.0000 | 22 / 93.0149 |
| Bills issued / redeemed / defaulted | 0 / 0 / 0 | 2 / 2 / 0 |

The first light coin was struck and spent in year 68. At year 125, 33.9177 light
coin was still held and 6.7053 had left circulation.
The same piece can be assayed, turned away or tendered many times.

The banking-on world issued its first bill in year 120. A caravan test covers a risky
journey that goes ahead because a bill is available.

### Estates

`coin.rs`. Coin used to be buried whenever someone without a spouse, a child or a chief died: over 80% of it
with starving orphans, who had their share of a parent's. Now (`Config::estates`):

1. Whoever the dead owed is paid first, from their purse, then their grain or store: taverns
   (`tabs::from_estate`), merchant houses (`guilds::from_estate`), and whoever feeds them.
2. The rest goes to their spouse and children, or else to the nearest degree of kin with anyone living: parents,
   brothers and sisters, grandchildren, grandparents, nephews and nieces, uncles and aunts. Kin of any degree at
   home come before those abroad, and the bound have nothing. The heir has half if they are one of them.
3. Without kin it goes to whoever steps into their place, the chief, or the eldest of those still there. Only the
   last of a people have their coin buried with them.

What a guild without a living member, master or chief leaves goes to its master's kin. `--no-estates` turns it off.

### Coin first

Craft guilds had most of the coin in their chests (71% and 86% in two worlds) and chiefs had nearly everything in
food, so little changed hands. Now (`Config::coin_first`):

- **Trade.** Sellers take coin as far as it goes unless they or their camp are hungry (0.2). Everyone grown at the
  buyers' camp with 0.5 coin or more puts in, by how much they have, and not only the richest.
- **Tribute** from heads to their chief, and from chief to chief, is paid in coin at the price of grain, up to
  half of what the payer has. A chief with less than a month of food for all who eat from their store wants food.
- **Tolls** are taken from the coin in the load, then from the purse of whoever leads the party or the chest of
  their house, and only then in food.
- **Bread.** Those hungrier than 0.1 buy food at the price of grain from whoever has most at their camp, for coin
  of their own or, for a child, their parents'. Nobody sells their last two months.
- **Guilds.** A craft guild or an order keeps 0.3 coin for each member and shares out 30% of the rest each month,
  three parts to the master and one to each of the others. A merchant house keeps 8 for each and
  pays out 10% of the rest: without that, houses had 60% and 71% of all coin in two worlds.
- **Pay.** Whoever has 1 coin or more gives a specialist who has been fed 0.15 a month (0.05 from 2 coin before).

No rolls are made. The report has a line `Purses:`. `--no-coin-first` turns it off.

### What a coin is worth

Each market has a price for coin next to those for grain, goods and slaves (`Prices::coin`, `Config::dear_coin`).
With `h` the coin in purses for each grown head of those who camp there (not what lies in the chests of guilds):

`target = sqrt(0.3 / (h + 0.02))`, and the price moves 30% of the way there each month. With `--no-free-prices` the target stays
between 0.5 and 4; without, it is `sqrt(0.3 / h)`, and stays as it was where people have less than half a coin between them.

What grain and goods go for in coin is divided by it (`trade::going`). So where there are few coins one of them
buys more, and everything is cheap for whoever comes with some. No rule sends merchants there: `best_venture`
already looks for where to buy cheaply and sell dearly, so houses take coin to those who have few and goods to
those who have many, until there is little left to gain. The least profit they go for is divided by it as well, and
so is the coin someone must have to go to market with it (0.5). Bread, tolls and what taverns sell for coin go by
it. Barter doesn't change, as food and goods move together. Debts, wages, ransoms, slaves and stakes are still
reckoned at a coin for a month of food.

The live view tells what a coin buys at each market, and the report where it buys most and least.
`--no-dear-coin` turns it off.

### Small change

A hundred small coins make one of the large coins used in the accounts above.
The chronicle, report and live view count the small coins before rounding.
Balances, prices, the weight of metal, and the yearly CSV keep the old units.
Use `--no-small-change` to read the old figures.

After 85 years with four Iron Age farming peoples on a 6 by 6 island (32 km
across, capacity 75, tech pace 2), seed 221 had 414,305 small coins in
circulation, seed 19 had 204,274. Both kept the same fingerprint and CSV.
With small change off, both reports and chronicles matched the old ones byte for byte.

### What each kind of thing goes for

With `Config::real_prices` each kind of thing has a price of its own at each market (`market`): what people make,
wool, beer, plain and dyed cloth, each kind of animal, ore and salt, and fine things. It is a rate on what the thing usually
costs, which is what it takes to make (`trade::price` and its like). Camps go by the prices of the nearest market
within 4 steps, and by the usual ones where there is none.

Nobody works out what the rate ought to be. Each month, with `W` the camps of a market that want a thing and don't
have it and `H` those that have it to sell:

`rate = (rate + 0.02 × (1 - rate)) × (1 + 0.12 × (W - H) / max(W + H, 1))`

Nothing else limits it (see "Prices without limits"); `--no-free-prices` keeps it between 0.3 and 4.

What nobody has ever brought to any market has no price to move. The rest is what people do about it:

- **Buyers** do without what goes for more than `(1 + ambition / 100) × (1 + 1.5 × sqrt(means / 20))` times the usual, with `means`
  for each mouth they feed (`1 + ambition / 100 + 1.5 × min(means / 20, 1)` in all with `--no-free-prices`),
  `means` being the spare food and the coin of whoever pays. Then they no longer count as wanting it, which is what
  keeps it from getting dearer.
- **Makers** make what gains most for each month's work first, and nothing that fetches less than its food and 0.35
  for each month of work (one at least). Then nobody has it to sell, and it gets dearer again.
- **Masters** of the crafts that are handed down (`tech::caste_target`) want as many to follow them as their wares
  are dear: 0.5 to 2.5 times as many.
- **Merchant houses** pay what a thing goes for where they buy it and get what it goes for where they sell it. The
  fixed 0.8 and 1.3 on ore, beer and cloth are gone, and so is the one price for all goods below (it stays at 1).
  A house looks for the two places furthest apart, and what it brings makes them less so.

It makes no rolls. The report tells what is dearest and cheapest and how much that differs from market to market,
and the live view the same for each market. `--no-real-prices` turns it off.

### What it costs to borrow

Innkeepers asked the same of everyone and merchant houses nothing for waiting. With `Config::interest_rates`
(`interest.rs`) everyone who lends asks for what waiting costs where they live and for the risk they take, and people
with coin to spare lend it to their neighbours. It needs coins and guilds to be possible at all, but tabs in food go by it before
there are any coins.

**The going rate** is what a safe loan costs in a year at a market. Each month it moves 20% of the way to

`0.2 × dear × sqrt((wants + 0.05) / (savings + 0.05)) × (0.5 + impatience)`

It has no limits of its own. Only those count as wanting a loan who would bear today's rate, and only the coin of those counts as savings
who would part with it for that: at least `0.15 × (1 - patience)`. `--no-free-prices` counts everyone and keeps it between 4% and 60%.

- `dear` is what a coin buys there (`Prices::coin`), and 1 where nobody knows coins;
- `savings` is, for each grown head, the coin beyond 1 that everyone has times their patience, and 30% of what is in the
  chests of merchant houses; without coins, 5% of the food beyond three months for all;
- `wants` is the mean hunger, and 0.1 of the mean impatience;
- **patience** is 0.4 parental investment, 0.3 tradition and 0.3 the lack of ambition, 0 to 1. Impatience is the rest.

So nothing sets the rate but who is there. Camps go by the nearest market, and by 20% where there is none.

**The risk** is the chance that the lender never sees it again, and the rate makes up for it:

`rate = (1 + going × (1.5 - lender's patience)) / (1 - risk) - 1`

`risk = burnt × name × burden × ties × (1 - 0.35 × records - 0.25 with a written law)`, 0.4 at most

- `burnt` is the share of loans that went bad of late among the lender's people. It starts at 0.1, every loan that ends moves it
  5% of the way to 0 or 1, it drifts back by 1% a month, and counts for 0.03 to 0.3;
- `name` is `1 + 1.5 × (1 - trust)`, with the trust that lenders have by reputation: 0 to 1.5, and 0.7 for strangers;
- `burden` is 0.4 and what the borrower would owe in all next to what they have, 4 at most, more for infamy and hunger.
  A plot counts for 3 with a title and half that without one, a house for 2, food and coin for what they are;
- `ties` is 0.2 for close kin and spouses, 0.6 for those of one guild and patron and follower, and 1 for others.

**Nobody lends at any price** if the risk is above 0.2 to 0.4, by the lender's ambition, or to someone trusted less than 0.5
who isn't their kin. And **nobody borrows** for more than `0.2 × (0.6 + 2 × impatience + 4 × hunger)`, with 0.6 more
for seed and for a house.

**Who lends**:

- **Innkeepers**, but nothing on top for their kin. What stands over a year costs what the debtor is worth by then.
- **Merchant houses** to a buyer short of coin, by the month, at what the master would ask.
- **Neighbours**: anyone fed and free with a patience of 0.45 or more lends up to half of the coin they have beyond 1. Each month
  20% of those who could do with a loan go round those in reach, and take the cheapest: the hungry for bread (up to 2 coin), those with
  an impatience of 0.55 or more and less than 0.5 coin (1), and houses that do well but have less than 8 in the chest (4).

A neighbour's loan is for a year, at a fixed rate. Debtors pay early when they have enough, and after a year with all their coin and food
beyond a month's. After 18 months the lender goes to law. A judge hears them in 10% of months, more with records and a
written law. Then the debtor pays all but 0.3 months of food, whoever they follow pays the rest if they can and is owed it instead, and
what is left is taken in plots (3 each, never the last) or worked off in bondage from 2 on. After 36 months, or when
the debtor goes off, the lender gives up: a default, with all it does to a name, 0.15 infamy and a grudge. Where the law is
written nobody can ask for more than twice what they lent. The estates of the dead pay such loans too, and a chief who strikes off
debts strikes off these.

**Usury.** Whoever pays more than 40% holds it against the lender, by how much more it is, up to twice as much when starving, and up to twice as
much again if their faith teaches lenient justice and they are devout; a third of that adds to their discontent. A
lender of such a faith asks others who hold it up to half less for waiting, and as much as anyone for the risk.

Two worlds of 400 years with 4 farming tribes, seeds 6 and 8 (each is one history, and with the option off it is another one, so
the last two rows tell little about cause):

| | seed 6 | seed 8 |
|---|---|---|
| a safe loan where a coin buys over 1.5 / between / under 0.8 of the usual | 49% / 28% / 14% | 48% / 29% / 16% |
| asked of those with a good name (of it for the risk; refused) | 27% (5; 0.6%) | 29% (5; 0.8%) |
| with neither | 37% (9; 3.3%) | 40% (11; 3.7%) |
| with a bad one | 41% (13; 10.8%) | 43% (15; 12.3%) |
| neighbours lent / interest / never repaid | 52983 / 13644 / 13052 | 24180 / 7524 / 7373 |
| innkeepers lent / interest / never repaid | 39140 / 20462 / 11368 | 19460 / 11429 / 5829 |
| merchant houses lent / interest / never repaid | 13554 / 1620 / 2020 | 15110 / 2058 / 2378 |
| neighbours' loans / defaults | 64325 / 13005 | 30395 / 7260 |
| coin that changed hands (with the option off) | 1452066 (1478735) | 742412 (907794) |
| innkeepers' loans never repaid (with it off) | 11368 (13047) | 5829 (6509) |

Neighbours come out about even: a loan in four or five goes bad, and only what the risk adds keeps them whole. Merchant houses lose a little on
credit, and make it up on the goods. About half of the difference between names comes from the risk (4 to 6 points of 10 or 11 between a
good name and none, 8 to 10 of 14 between a good and a bad one), and the rest from who lends to them, where and when.

It draws from `World::interest_rng`. The report has the lines `Interest:`, the live view tells what a loan costs at each market,
and `--csv` adds `interest_rate` (the mean going rate), `neighbours_lent`, `unpaid_loans` and `refused_loans` (so far) and
`owed_to_neighbours` (now). `--no-interest-rates` turns it off.

### Prices

Each market keeps three prices next to the usual (1.0): **grain**, **goods** and
**slave** (`trade::Prices`). Each month they move 30% of the way to their target
(`0.7 × last + 0.3 × target`). With `hunger` the mean hunger of the people in the
camps there, `plenty` their spare food per head (at most 1), `lacking` the kinds
of goods wanted and not offered and `idle` those offered and not wanted (summed
over the camps there):

This is how it is with `--no-free-prices`; how it goes without limits is told below.

| price | target | between |
| --- | --- | --- |
| grain | `1 + 2 × hunger - 0.4 × plenty` | 0.6 and 2.5 |
| goods | `1 + 0.15 × lacking - 0.08 × idle` | 0.7 and 2.0 |
| slave | `1 + 0.5 × plenty - 2 × hunger` | 0.7 and 1.8 |

In barter, the prices of the camp walked to apply if either side's tribe uses
coin, and the usual prices otherwise. A slave's price is multiplied by the index
where their holder camps, if the holder's tribe uses coin. A camp's buyer may pay
with the purse of whoever has most coin there (at least 0.5), as well as with
spare food. A seller takes coin, unless their camp's mean hunger is over 0.05 or
they are hungry themself, in which case they take food as long as there is any.
Coin adds to what travellers risk on the road but not to what porters must carry.

### Prices without limits, and food as payment

With `Config::free_prices` (`worth.rs`) no price has a floor or a ceiling but the one a chief decrees (see "Grain price caps"), and food
is worth to whoever is paid with it what it is worth to them. No rolls are made. `--no-free-prices` turns it off.

**A further month of food**, with `h` months in store for all who live off it, less what they have gone without:

`w = e^(0.35 × (2 - h))` below two months, and `w = e^(-f × (h - 2))` above, where `f = -ln((1 - rot) × (1 - 0.03 × (1 - restraint)))`

`rot` is what that person really loses in a month: 5%, or 1% in a granary, less if it is smoked, salted or kept in pits and pots.
So for someone with 5% rot and middling restraint, a further month is worth 2 to the starving, 1 with two months in store, 0.5 with a year
and next to nothing with five. What an amount is worth is the sum over its months, and that sum has an end: a full store
can't be made up for with any amount of food. The food of a household is what is in the store and in the bins of all who live off it,
but its keeper can only sell their own.

**Being paid** (`worth::split`). Whoever has less than enough for now has food first, then coin, and for what is left as much food as makes up
for it. Nobody else has food where they could have coin, however cheap it is: coin doesn't rot, and buys the same food when they need it. If no amount would do, or the buyer hasn't that much, or would miss it more than the thing is worth to them, nothing comes of it. It goes for
barter between camps, fine things and dyed cloth at home, slaves, horses, land, houses and rent, evenings at a tavern, brothels, ransoms,
mercenaries and hired killers, the wages of builders, servants and companies, ships that buy copper, and the choice between tribute in food and in coin.
The hungry who have coin buy bread for more than grain goes for if whoever has it would sooner keep it at that, up to what it is worth to them (`coin::bread`).
Whoever is owed something already, on a tavern's slate or for a month's work, takes what there is and counts it for what it is worth to them;
the rest is still owed. A company that gets less than half of its pay's worth has not been paid. Builders put by what they don't eat of their wage at once,
and nobody pays with food they haven't got.

A month of food counts for what it goes for at the market that a camp goes by, but no more than a chief allows there (`pricefix::legal`). Where there is
no market it counts for what it is worth to the people of the camp, so in a famine a little of it buys much.

Merchant houses count food that they are owed or left at what it is worth to their own people, or brings at the best market within 4 steps, if that is
more. Ships take food at 0.7 of what it goes for, as that is what is left of it when they get home. Whoever sells food parts with no more than leaves the
rest worth its price. Gifts, feeding children and tribute as such go on as before.

**What sets each price:**

| price | the old limits | what stops it now |
| --- | --- | --- |
| each ware | 0.3 to 4 | buyers who can't or won't pay no longer count; nobody sells for less than a thing is worth to keep (0.3 to 0.45 of the usual, and the hungry for less) |
| what a buyer gives | 2.5 times the usual, more with ambition | grows with the root of their means for each mouth, without end |
| grain | 0.6 to 2.5 | the price at which those who would sell part with as much as others would buy and can pay for, in coin or with their hands (0.35 a month). Those at other markets within 4 steps whom they are on terms with buy as well, less what is lost on the way, as far as people can carry it there |
| goods, without `real_prices` | 0.7 to 2 | `(1 + 0.15 × lacking) / (1 + 0.08 × idle)` |
| slaves | 0.7 to 1.8 | goes up while more people would buy one than there are for sale, and down while fewer would (`market::moved`, as wares do). A buyer gives up to what they would for a ware, times `1 / (0.5 + 0.5 × w)`: the same work, and half of what a slave costs is food. Sellers want `1 / (0.5 + 0.5 × w)`. Slavers, kidnappers and kin who pay a ransom go by it too |
| an old slave | 0.67 of the full price at least | falls by `e^(-years past 25 / 30)` |
| coin | 0.5 to 4 | how many there are |
| interest | 4% to 60% | who would still borrow, and who would still lend |
| grain moved by hoarders | 0.4 to 3 | what sellers would keep and buyers can pay |
| houses and rent | what the house is worth | goes down for each house that stands empty, and up for each household that takes one, or finds none and would pay |
| land | 3 a plot | goes down with the plots that the hard-pressed offer, and up with those that others want and can pay for |
| horses from a breeder | 4 each | the same; a breeder won't sell one for less than its meat |
| an evening at a tavern | 0.08 | the same, by the beer there is and the guests who come; nobody pours for less than the malt is worth to them |
| fine things and cloth that ships buy | the usual price | what they go for there, up to 1.3 times the usual, which is what they are worth across the sea |
| copper to ships | the usual price at least | what it is worth to the smiths (0.4), and above, what ships have paid |
| food for coin | 0.05 or 0.1 at least | nothing |

Houses, land, horses and evenings have a price for each parcel (`worth::Local`), as nobody carries them to market. It moves by at most 12% a month
towards wanting and having, and goes back to the usual by itself where nobody has or wants any.

**What still has a fixed price**, though what is paid for it counts for what it is worth: a visit to a brothel, a company of mercenaries, a killer, and the wages of
builders, servants and companies, which are so many months of food, or what buys as much. Notes that people owe each other are paid back at the market's price of
grain (`interest.rs`), whatever the lender has in store. Shares of what gangs, governors and tax collectors take in are no prices.

Prices are kept above 0.0001 so that nothing is divided by zero.

Some things went wrong at first. A camp's riches were counted whole, so a granary that fed a hundred bid 50 times the usual for a chariot;
they count for each mouth now. With a chief who had ten years of food among people with nothing to pay with, grain fell to 0.0002. It was mended
with what grain brings elsewhere, but that counted the market's own price as well, so a dear price held itself up; now only what others would really buy
counts. And those without a roof counted as wanting a house at any price, so one went for a million times the usual; they only do if they would pay.

One pull towards the usual is left: wares, slaves, houses and the rest forget 2% of what sets them apart from it each month (`market::FORGETS`), so what
everyone offers and nobody wants comes to rest at 0.13 of the usual instead of nothing. Grain has no such pull.

**What it does.** Four small worlds (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2 --years 400 --tech-pace 2`, seeds 1 to 4),
least and most of the four, prices of wares and grain from year 100 on:

| | with | without |
| --- | --- | --- |
| mean population | 1,148 to 2,424 | 819 to 1,285 |
| starved, per 1,000 lived years | 28 to 31 | 26 to 33 |
| trips to barter, per 100 lived years | 7.7 to 9.4 | 9.4 to 10.5 |
| food spoiled, months per lived year | 1.3 to 2.0 | 1.3 to 2.0 |
| deals turned down as the seller had food enough | 41,522 to 109,634 | 0 |
| cheapest ware, middle year | 0.26 to 0.29 | 0.30 |
| middling ware, middle year | 1.0 to 1.8 | 0.9 to 1.8 |
| dearest ware, middle year (any year) | 4.3 to 5.3 (18.5) | 4.0 (4.0) |
| grain, middle (5% to 95%) | 0.29 to 0.57 (0.03 to 1.1) | 0.60 to 0.76 (0.60 to 1.5) |
| slaves, middle (5% to 95%) | 3.3 to 3.8 (1.0 to 9.4) | 1.4 to 1.5 (0.70 to 1.5) |
| copper in ports, middle (at 3.9 or more) | 3.7 to 4.0 (42 to 54%) | 3.9 to 4.0 (50 to 90%) |
| paid in food, share that went to those with over six months: of the food | 82 to 86% | 81 to 88% |
| of the deals | 84 to 87% | 82 to 91% |
| of what the food was worth to them | 66 to 71% | 68 to 78% |

Houses went for 0.21 of the usual in the middle and 0.13 to 1.5 in all but a tenth at either end, as many stand empty; horses for 1.4 (1.0 to 2.6), evenings for
0.67 (0.36 to 1.0) and land for 0.99 (0.82 to 1.05).

Prices stand out from the noise: grain is cheaper and moves much more, and slaves are more than twice as dear. There were a little fewer trips to barter in all
four, and four worlds are too few to say anything of population. **Less food was not wasted**, and as much of what was paid in food as before went to people who had plenty: in these worlds coin comes late or never, and
without it there is nothing else to pay with.

**Where there is coin** those with plenty do take it. In three worlds with every craft known from the start (`--no-tech-eras --years 300`, seeds 11 to 13), no seller with over
six months in store took any food from a buyer who had coin for all of it, those with less took 16% of the price in food, and the hungry 81%. All in all 62 to 76% was paid in coin,
and 75 to 82% without free prices, where whoever isn't starving takes coin first. The food that still went to those with over six months, mostly from buyers without
coin, came to 0.47 months per lived year against 0.20, as it takes more of it where it is cheap. As much spoiled: 0.9 to 2.7 months per lived year, and 1.1 to 2.7 without. That is more than
twice as much as anyone was paid in food at all, so how people are paid can't change it much.

Coin can't always be made into food again. In the same worlds 4.7 of 1,000 people a year starved with a coin in the family, and 3.1 without free prices. About half of
them lived where there was no market. As many starved with coin when those with plenty still took food first (4.8), so that is not what brings it about.

Grain gets as cheap as 0.001 or less where a whole market has years of it, and as dear as 32 where the last who have coin are starving; it was above 8 at 1 in 1,000 markets
at the end of a year, or fewer. A smaller world of 1,000 years (`--grid 4 --across 16`, seed 3) had grain between 0.5 and 0.8 and slaves between 2.3 and 3.1 in the middle of every
century, so nothing runs away. A lived year takes 17% and 30% longer to work out (260 years, seeds 3 and 4), though the second world was also twice as full.

### What people pay with

Barter fails when whoever has what someone needs wants nothing they have. With `Config::emergent_money` (`money.rs`; it needs trade and free prices)
people take a thing they have no use for if they think others will take it from them, and whether any thing becomes money is left to that. Nothing in the rules knows of money, and no
rolls are made. `--no-emergent-money` turns it off: then there is only food to pay with until one grown-up knows coinage, and from then on the whole people takes coin.

**Things to pay with** are salt, copper, silver, cloth, wool and flax, goats and sheep, cattle and coin, besides food. Animals, wool and flax, cloth and coin are the ones people
own anyway. Salt, copper and silver lie in a purse of their own (`Sim::purse`) if they were paid in them; what is dug still goes to the tribe. Whatever is handed over leaves one
and reaches the other, and goods sent on a road are taken out before travel (`pack`, `still_there`, `carried_home`) and kept in a cart so tolls, bandits, pirates and corsairs
take real goods from it rather than a share of coin. What goes down with a ship or dies with the last of a people is counted as lost, and foreign ships take silver and copper
by weight (`overseas`). Purses are inherited, robbed and looted, and used up: salt by those whose food would spoil, metal by smiths (when short, or brought for copper tools) and
jewelers (who make rings from a buyer's silver at any camp of the tribe, setting the silver aside before paying the fee), and cloth on whoever has none. Animals and bolts go whole.
Tests run an `audit` over home and road payments to assert every good is conserved both ways.

**What people expect** is a number from 0 to 1 for each thing, `hope`: how readily they think others take it. What is accepted at half its going price or more teaches `1.0`,
so acceptance doesn't compound discounts downward, and giving a whole animal for a smaller debt still teaches its true acceptance. A repeated refusal from the same neighbour is
no news (`said_no`). Camp news is buffered until the next dawn (`talk`) so deals late in the month are heard the month after. `hope` moves

- by `0.5 × n / (n + 3)` of the way to what became of `n` offers of their own in a month;
- by 5% to what they saw at their camp, and by 5% to what their chief takes;
- by 2% to what those they live with and look up to think;
- by 0.2% back to the share of those around them who have a use for it.

The young start with 0.7 of what their parents think and 0.3 of that share.

**What it counts for** to a seller is what it is worth to them to use, or what they think they would get for it if that is more: `hope`, less for the wary, less what spoils, dies or strays in six
months, less the carrying (5% of its weight in food), less their doubts whether it is good (0 for coin, 12% for silver, more from strangers and people of bad name, half with true weights). Under 5% of the going price (`TRIFLE`) a thing isn't worth carrying home; from half (`TAKES`) others say it was taken. The payer gives first what
costs them least for what it counts for, up to `1.1×` what it costs them when equals (`HAGGLES`), the buyer's gain (`keen`) at a barter market, or `3×` when short of food.
A payer's unwillingness to part with something the seller would take isn't recorded as a refusal. All of it goes through `worth::split`, `terms`, `owes` and `pay_off`, so deals, wages, fines and tolls are paid alike.

**Coin** is one of them. Knowing coinage lets someone strike it if they would take it themselves. It counts for no less than its metal does. **Coinage** is thought of `1 + 5 × w / (w + 0.05)` times as soon, with `w` the metal weighed out
in payment for each grown head in the last few years (1× to 6×), in place of 3× for silver in the chief's store and 2× for copper with `--no-emergent-money` (so 5× is about 1.7× over silver=3 and 2.5× over copper=2). The Iron Age still has to come first.

People with 6 months of food or more put a tenth of what they have above 5 months for each mouth into whatever they expect to keep and be taken, if someone at their camp will part with it,
tracking each seller's food table and shared tribal ore across camps and capping the price in food at twice their budget.

Merchant houses still hold nothing but coin, and buy only from those who take it. Company in taverns, games and gambling debts stay coin only. Foreign ships ask for silver on the beach and take silver (then copper) by weight; in `offmap::pay` they have coins only from a hundred years after someone here first worked iron, or once someone here strikes any (`coins_abroad`). `paid_in_coin` in CSV and coin tribute count real coin only. What people pay in doesn't move prices.

**What the report says.** A people pays in a thing when over half of what its people took in ten years, by worth and food apart, was that one thing and mostly taken by people
with no use for it, until it falls under 40%. Its ways count as changed only once that has looked so for 5 years running, or those near the line would
turn from coin to tin and back every few years. The rules never look at it.

**What it does.** Three small worlds (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2 --tech-pace 2 --years 400`, seeds 1 to 3; post-fix measurements):

| | with | without |
| --- | --- | --- |
| mean population | 1,077 / 1,129 / 822 | 1,713 / 1,143 / 1,239 |
| years 1–40 / 80–120 pop | 150, 452 / 104, 360 / 106, 512 | 118, 362 / 102, 475 / 102, 364 |
| trips to barter, per 100 lived years | 9.8 / 12.0 / 14.5 | 8.4 / 10.9 / 11.5 |
| paid in food, months per lived year | 0.84 / 0.85 / 0.92 | 1.39 / 1.18 / 1.26 |
| paid in real coin, coin per lived year | 0.14 / 0.71 / 1.02 | 0.22 / 0.37 / 0.45 |
| food rotted in pits, months per lived year | 0.038 / 0.053 / 0.048 | 0.037 / 0.049 / 0.038 |
| copperworking, year | 223 / 98 / 195 | 230 / 141 / 114 |
| ironworking, year | 391 / 258 / 337 | 288 / 280 / 269 |
| coinage, year | never / 294 / 384 | 313 / 333 / 283 |
| paid in other things than food, months per lived year | 0.57 / 0.73 / 0.97 | |
| of it wool and flax | 57 / 32 / 31% | |
| of it silver | 9 / 1 / 5% | |
| of it copper, goats and sheep | 5, 4 / 3, 5 / 5, 6% | |
| of it coin | 22 / 56 / 48% | |
| taken to be passed on | 55 / 69 / 67% | |
| offers refused, per 100 lived years | 83.3 / 0.5 / 46.4 | |
| came to pay mostly in one thing, times | 62 / 108 / 73 | |

**Commodity money emerges before foreign coin, and coin takes over.** Across seeds 1 to 3, peoples settled on wool and flax (22, 13 and 11 times), silver (5, 0 and 2), copper (0, 1 and 1), salt (3, 0 and 0), goats and sheep (0, 0 and 1) and coin (32, 94 and 58). Because `offmap::pay` currently pays in coin whenever `takes_coin` is true (even before local coinage is discovered), foreign coin began circulating in years 335, 126 and 200—before local coinage in seeds 2 (year 294) and 3 (year 384), and with no local coinage in seed 1—accounting for 22%, 53% and 48% of non-food payments before coinage. (Earlier runs at `945f2e5`, before moving `luxury::hand` after `guilds::settle`, diverged after year 346 in seed 1 and showed more silver before foreign coin took over: 37, 12 and 40 times in silver across seeds 1 to 3, and in seed 22—no Iron Age, mean pop 585—22 times in copper, 13 in wool and flax, 5 in goats and sheep, 3 in salt and 1 in cattle.)

**Silver refusals spike before silver catches on.** Seeds 1 and 3 logged 83.3 and 46.4 refusals per 100 lived years (97% and 96% silver), while seed 2 logged 0.5 (78% wool and flax). Those refusals cluster in the years after foreign ships arrive and pay in silver by weight before local silver mines, jewelers or foreign coin tip it into acceptance: in seed 1, 351k of 359k occurred in years 150–350 and only +642 in years 350–400; in seed 3, 152k occurred by year 300 and only +630 in years 300–400. (Seed 22 at `945f2e5` logged 126.5/100py, 98% silver.) Because `offers_refused` increments before `said_no` skips repeated neighbor news and `stocks` still tries unaccepted silver at `NEVER_ZERO` cost, each holder logs about one refusal a month until acceptance tips. Mean months idle before passing on were 41, 2 and 41 for silver, 6, 1 and 3 for copper, and 3, 6 and 6 for coin (25 for salt in seed 1). Foreign ships took 474, 6 and 425 months' worth of metal by weight.

**No early population dip** showed in these three runs (years 1–40 averaged 150, 104 and 106 with it against 118, 102 and 102 without; years 80–120 averaged 452, 360 and 512 against 362, 475 and 364).

A lived year took 89, 100 and 107 µs with it (38, 45 and 35 s) and 97, 92 and 103 µs without (67, 42 and 51 s).

### Owned metal and salt

With `Config::own_metal` (`ores.rs`; it needs mining and `emergent_money`), every measure of copper, tin, iron, silver and salt belongs to somebody in `Sim::purse` (ordered by `Deposit`), instead of sitting on one pile per people. `--no-own-metal` puts it all back on one pile for each people.

**Digging.** People go down a mine or work a salt pan only when what they expect to get out—their own need, unmet demand at their market or camp, or what foreign ships pay for copper—beats the food they won't find meanwhile, the sweat, and the collapse risk. What comes out is theirs where the land is nobody's or everybody's; whoever holds at least 20% of the fields on a parcel takes a quarter as rent, and a chief who takes tribute takes a share too. Either may pay a wage to keep what is dug instead, and holders send the bound when that pays more than other work.

**Making things and salt.** Whoever orders a weapon, tool or ring brings metal from their household, or buys what the maker or those nearby who can spare most (`ASKS = 3`) will sell. It goes into the fire before anyone is paid, wages too, and a thing sold on the road is made before the party sets out. Smiths, patrons of smiths, chiefs arming followers, and harbourmasters buying copper for ships keep a working stock; scrap returns to whoever held the worn-out thing. Salt is the one thing pooled into the keeper's store, and it keeps only that store (and its keeper's food on the road); metal belongs to whoever dug or bought it even where food is pooled. Foreign ships still have no coins until local coinage exists or 100 years after someone here first worked iron (`offmap::coins_abroad`), paying in silver by weight until then. Road losses (`money::sinks`) and foreign sales by weight (`money::to_strangers`) debit `ores::lost` and `ores::used`, keeping every metal and salt conserved on both sides.

**Keeping it fast.** Most people at a camp have no use for unworked metal, so `exchange` skips calling `uses` on them (`might_want`), caches each buyer's spending limit once per camp loop, and both `exchange` and `parts` sort holders by what they can spare and ask only the top three (`ASKS = 3`).

**What it does.** Post-rebase runs on two small worlds (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2 --tech-pace 2 --years 400`, seeds `21` and `23`; seed `26` was deferred to keep total simulation time under the 4-minute budget while the host ran at load ~9):

| | seed 21 on | seed 21 off | seed 23 on | seed 23 off |
| --- | --- | --- | --- | --- |
| alive at year 400 (tribes) | 3,306 (14) | 3,298 (17) | 873 (7) | 2,379 (14) |
| mean population / avg age | 1,589 / 13.6 | 1,708 / 14.4 | 611 / 14.6 | 1,390 / 14.7 |
| Copper / Bronze / Iron Age, year | 334 / 367 / never | 126 / 242 / 293 | never / never / never | 148 / 189 / never |
| dug (Cu / Fe / Ag / salt) | 2,016 / 0 / 0 / 4,243 | 4,312 / 853 / 62 / 4,171 | 0 / 0 / 0 / 4,145 | 6,590 / 0 / 96 / 4,478 |
| weapons (Cu / Brz / Fe) | 938 / 150 / 0 | 1,834 / 810 / 166 | 0 / 0 / 0 | 2,380 / 1,303 / 0 |
| tools (Cu / Brz / Fe / steel) | 2,085 / 599 / 0 / 0 | 3,197 / 3,901 / 1,243 / 214 | 0 / 0 / 0 / 0 | 3,350 / 5,439 / 0 / 0 |
| food rotted in pits | 27,446 | 26,951 | 10,467 | 18,589 |
| stores salted (months, %) | 8,776 (9%) | 1,446 tribe-mo | 10,133 (21%) | 1,490 tribe-mo |
| mine months (own / wage / bound) | 70% / 18% / 12% | — | 72% / 17% / 11% | — |
| mine wages paid (food) | 1,171 | — | 541 | — |
| copper exported (chiefs' share) | 186 (30%) | 612 | 0 | 1,805 |
| owned value / richest tenth | 1,294 / 81% | — | 299 / 76% | — |
| pre-coin shares (wool / Cu / salt / Sn / Ag) | 62 / 17 / 13 / 5 / 0% | 77 / 13 / 0 / 0 / 0% | 57 / 0 / 22 / 0 / 0% | 58 / 19 / 0 / 0 / 17% |
| passed on (pre-coin / coined) | 52% / — | 40% / 70% | 29% / — | 54% / — |
| dominant-money spells | 74 (41 wool, 18 salt, 14 Cu, 1 Sn) | 127 (72 coin, 40 wool, 13 Cu, 2 goat) | 15 (9 salt, 5 wool, 1 cattle) | 77 (30 wool, 29 Cu, 18 Ag) |
| offers refused (silver share) | 796,694 (97%) | 261,986 (99%) | 213,976 (100%) | 17,084 (81%) |
| wall time (s/100k person-years) | 76.91 s (12.10) | 76.32 s (11.17) | 31.51 s (12.90) | 72.53 s (13.04) |

Ownership slows metal adoption sharply: without a shared tribal pile to draw down, Copper Age slipped from year 126 to 334 in seed 21 (Iron Age never arrived in 400 years) and never arrived in seed 23, where people dug 4,145 salt and left copper untouched. In return, salt became real working money (18 and 9 spells) and kept 9%–21% of household stores, tin entered payments in seed 21 (5%, 1 spell), and no foreign coin leaked into either pre-Iron world. Ownership concentrated tightly (76%–81% in the richest tenth). Because foreign ships still bring silver before local silver demand or coins tip it, unaccepted silver drove 796,694 and 213,976 refusals (mean 39,933 months idle before passing on in seed 21). Overhead stayed modest: `+8.3%` per 100k person-years on seed 21 and `-1.1%` on seed 23.

The table was taken before the metal went into the fire first and ships left what smiths mean to work. With that, seeds 21 to 24 ended at year 400 with 2,039, 875, 873 and 1,238 alive (3,306, 574, 873 and 1,727 before), and copper to ships was 253, 390, 0 and 778 measures (186, 455, 0 and 844); seed 21 reached the Iron Age in year 385, seed 24 lost its Bronze Age of year 356, and seed 23 still dug no copper.

**Known limits.** At usual prices it seldom pays a free miner to dig iron or silver, or copper where no ships come for it, so the metal ages start later than with a pile for each people.

**Lessons for household food stores.** Pre-filtering buyers (`might_want`) and asking only the top few holders (`ASKS = 3`) kept personal-ownership exchange under ~10% overhead even past 3,000 people. Keeping every inflow and outflow—including road losses (`sinks`) and foreign sales (`to_strangers`)—on one conservation ledger caught subtle leaks early, especially with a tight bound (`0.5 + 0.005 * came`). Removing an automatic tribal floor also slows macro pace dramatically when individuals wait for personal payoff, so household food stores will want the same watch on early growth, settlement pace, and illiquid surpluses piling up without local sinks. Finally, always index purse arrays by named enum variants (`Deposit::Silver as usize`), never bare positions.

### Grain price caps

When mean hunger at a people's markets reaches 0.15 while grain goes for at
least 0.9× what it usually does, their chief may decree a ceiling on what anyone
may ask for it there (`pricefix.rs`, `Config::price_fixing`). The starving have
little to bid with, so grain often stays near its usual price through a famine,
and it is the hunger that tells. Coinage is not needed: with emergent money any
people with a market can have a cap, reckoned as so many months' worth of food in
salt, silver, tin or whatever else is taken, and barter at that market honours
it. A cap decreed by a people without coinage is kept in kind: it stays the same
number of months' worth of food whatever a coin comes to buy at that market, even
after they learn to strike coins. The chronicle names what the people mostly pay in, or "goods" where nothing
dominates. A seller who won't take what a buyer has sells them nothing, legally
or on the sly, and such a buyer is not counted as turned away from bare stalls.
Generous, ambitious and harsh chiefs decree caps most readily, pushed on by the
hunger and grievance at their markets; kingships (1.3×) and temples (1.2×) lean
into them, while merchant republics (0.05×) and chiefs who head a merchant house
(0.08×) hardly ever do. The ceiling runs from 50% to 92% of the going price
depending on the chief's temper, stays on the books for at least 6 to 18 months,
and is lifted slowly: only after 6 months in a row with mean hunger under 0.08
(10% a month, or 5% while grain still goes for more than 1.05× the cap, twice as
fast under a new chief) or 6 months of empty stalls (8% a month,
slower for stubborn or harsh chiefs; 25% a month under merchant rule).

Nothing in the code scripts shortages; they emerge from what sellers and houses
do. A private seller compares the legal cap with what grain would fetch at home
or at an uncapped market within 6 steps (at 85% for haulage), and puts
`(cap / expected)^elasticity` of their spare store on the legal stall, where
`elasticity` runs from 0.6 for the generous and loyal up to 3.8 for the greedy.
A chief who decreed the cap sells from their own granary at the legal price
(`35% + 65% × generosity` of their spare store). No cap makes a private seller
part with grain that is worth more to them than the legal price: that stays off
the stall. Once the legal stalls run dry,
hungry buyers with coin either go without or buy from a seller's held-back stock
**on the sly** at a risk-marked-up price above the free market. Selling above
the cap risks being caught (3% base plus cohesion, clerks, scribes, governors,
the chief's presence and up to 4 retainer fighters, scaled by harshness, up to
65%): whoever is caught loses the deal plus 40% of their remaining withheld
stock to the chief's store, suffers infamy and grievance, and is beaten where
custom is 0.45 or harsher. Merchant houses reckon on the legal cap when
importing into a capped market (unless a greedy, daring master smuggles grain in
at half-load seizure risk), and may buy grain above the cap in a capped market
to carry abroad to uncapped ones.

The hungry welcome a decree at first (lower grievance, small prestige for the
chief) and sour when stalls stand bare; grain holders and merchant houses resent
a binding cap from the start.

The thresholds come from 400 years of two small worlds with caps off. Of 163
tribe-years in which 4% or more starved, 81% had a month at 0.9× and hunger 0.15,
against 34% at the old 1.2× and 0.12; of 3,178 calm years (0.5% or less), 1.1%
did, against 0.3%. A chief facing a dearth now decrees at a base 0.45 a month (it
was 0.16). Three small worlds with caps on (`--grid 6 --across 32 --capacity 75
--tribes 2 --farming-tribes 2 --years 400 --tech-pace 2`). The measuring run hit
its time limit, so each stopped early, at the year shown:

| Seed (years) | Decrees (before coinage, lifted) | Months, average and longest | Sold at cap (by chiefs) | Held back / sly / seized | Starved, adults and children |
| --- | --- | --- | --- | --- | --- |
| 1 (250) | 24 (24, 16) | 30, 107 | 290 (192) | 441 / 52 / 36 | 3,164 |
| 2 (319) | 5 (5, 3) | 19, 30 | 27 (26) | 70 / 6 / 8 | 1,466 |
| 3 (343) | 10 (10, 5) | 31, 101 | 38 (33) | 132 / 10 / 7 | 1,844 |

No run without the change stopped at the same years, so these say nothing about
what caps do to starvation. Most grain sold at the cap came from chiefs' stores:
in a famine few others have grain that is worth less to them than the cap.

"Sold at the cap" counts bread, guild purchases and merchant caravans, not barter
between markets (`trade::quote`). The average duration is all capped months over
all decrees, those still standing included.

Earlier measurements, when caps needed coinage and the thresholds were 1.2× and
0.12, across 400-year full-size runs (`--farming-tribes 4`) and 700-year small
worlds:

| World | Decrees (lifted, avg mo) | Sold at cap (by chiefs) | Held back | Sly | Carried abroad | Caught (seized, beaten) | Dearth deaths / 1,000 person-mo (uncapped vs capped vs chief's store) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Small, seed 3 (700 y) | 154 (59, 33) | 7,815 (2,419) | 3,618 | 50 | 3,004 | 14 (37, 2) | 19.49 vs 26.54 vs 26.31 |
| Small, seed 4 (700 y) | 108 (37, 33) | 6,176 (1,793) | 1,989 | 132 | 2,924 | 22 (33, 0) | 13.22 vs 26.77 vs 26.85 |
| Full, seed 6 (400 y) | 476 (218, 25) | 10,771 (2,756) | 11,248 | 63 | 1,032 | 41 (63, 33) | 17.47 vs 21.45 vs 20.60 |
| Full, seed 8 (400 y) | 689 (248, 28) | 22,273 (4,885) | 12,526 | 146 | 2,583 | 98 (139, 62) | 19.10 vs 21.82 vs 19.49 |

Capped dearths see higher starvation overall — partly because chiefs are likelier
to decree caps during steeper dearths, and partly because sellers withhold grain
and merchant houses stop importing or carry grain abroad. Where chiefs sell from
a full granary of their own at the cap, dearth mortality drops back toward the
uncapped rate. All rolls draw from `World::pricefix_rng`. The report prints a
`Price caps:` line, the CSV adds five columns (`price_caps`, `price_decrees`,
`grain_held_back`, `grain_sly`, `grain_seized`), and the live view appends the
active cap to a market's prices only when one is in force. `--no-price-fixing`
turns it off completely, leaving worlds byte-identical to without it.

### Craft guilds

A **craftsman** knows a craft that makes things (or masonry, or weaving), is a smith or has
crafting skill of 0.35 or more (only smiths under `--no-skills`), and is neither
a priest nor a scribe. Where 2 or more without a guild camp together in a village
or town that has no guild of their tribe, they form one with a 4% monthly chance.

- **Members** are free adults outside any gang, at most 12. Each month with 12%
  chance the best craftsman on the parcel joins.
- **Dues** are 15% of what a member earns: on wages, on goods sold in barter or
  to a merchant house, and on the materials of a retained smith's order. Coin
  goes to the chest, food to the larder.
- Members make things **15% faster**. A master craftsman of any kind of guild
  favours its members as apprentices (+1.5 to their score) and members' children
  (+1.0).
- **Strikes.** A guild's unrest is `0.7 × the chief's harshness + 0.4 × mean
  grievance + 0.3 × mean hunger - 0.2 × the chief's generosity`, where harshness
  is half the chief's norm and half the tribe's custom. From 0.5 it stops work
  with a monthly chance of `0.04 × unrest / 0.5`, for 3 months, at most once in
  4 years after a strike ends. Strikers take no commissions, and retained smiths
  among them make nothing. The chief loses 1 prestige. When it ends, with a
  chance equal to the chief's generosity, the members' grievance drops to 30%.
  A chief who is in the guild has no trouble with it. Nobles in power add to the
  unrest of a guild whose master is not one of them, and merchant and guild heads
  resent them (see Hierarchy, nobility and egalitarianism).
- **Leaving town.** In the 12 months after a strike, while unrest is still 0.5
  or more, a guild has a 15% monthly chance to move to a village or town of a
  neighbouring tribe that is not hostile (relation 0 or better), if someone
  there will sponsor them. Members take their households and leave their fields,
  and anyone in those households who is in another guild leaves it.

### Scribal orders

Where a tribe can write, 2 or more adults who are literate, scribes or priests
may found an **order** (3% a month), if none of the tribe's adults is in one. Its
master must be literate. It has up to 16 people and takes in the literate at home
(12% a month). From each neighbouring tribe where it has no member yet it also
takes, with a 4% monthly chance, the most learned adult, or failing that one with intelligence of 70 or
more.

- **Letters.** Each month a member has a 3% chance, for each craft they could
  learn, to learn it from a member living in another tribe, whatever the
  relations between the two and even at war. This covers writing, calendar,
  physic, masonry, bronze weapons, ironworking and steelworking.
- **Keeping crafts.** A tribe with a member who knows one of these counts one
  more unit of work for it (see Learned crafts), within the usual limits.
- **Patronage.** A chief who isn't hungry gives the order in their tribe 0.1 coin
  a month, if they have 1 or more, else 0.1 food from a store of 5 or more.

### Merchant houses

At a market of a coin-using tribe with no house of that tribe, someone with 2
coin or more who can rely on 2 or more others there (close kin or their clients)
founds a **house** with a 6% monthly chance, the richest first. Up to 6 partners
join at the start and 12 people in all (nobody already in a guild), later ones with a 12% monthly chance, and
each puts 60% of their coin into the chest.

**Arbitrage.** Each month a house tries for a caravan with a 60% chance. It
spends up to 70% of its chest (at least 0.5) on grain, or on up to 4 goods, at
one camp's prices and sells at another's: one end is its own, the other within
trading reach. It goes only for a reckoned profit of 0.2 or more, after 5% loss a
step on grain (at most 50% in the reckoning). The buyer is the richest at the far
end outside the house, or else whoever holds the food. The house's members, or
its camp's porters with the master first, carry the load and can be waylaid. Up
to 2 fighters or sworn warriors camped there or next door are hired as guards for
0.1 coin each. 30% of a journey's profit is shared equally among the members. A
house that passes 25 profit in all is chronicled as having made a fortune. A
journey's profit is what the house is worth after it less before, so guards and
safe conduct count against it. A caravan is its own tribe's people both ways,
with their boats and safe conduct.

**Safe conduct.** Before setting out, a house with at least 2.5 times the price
in its chest pays each band within 1 step of the road `0.4 × (1.5 + 0.2 ×
adult bandits)` coin. Its own caravans then pass that band for 24 months. It
pays only for a journey it would set out on, reckoning no danger from bands that
let it by. A boss who shelters a band has a 20% share of coin paid to it, by a
house or a chief.

**Credit.** A buyer away from the house's camp who is short of coin may owe the
rest: up to 30% of the chest and at most 3, less what they owe already. Someone
of another tribe gets credit only at a relation of 0.1 or better. Debtors repay
in coin, then in food beyond 3 months' needs, and pay interest by the month (see What it costs to borrow). A debt left after 24 months, or by
someone who dies owing it, is written off, and sours relations by 0.05 if the
debtor is of another tribe.

A house with under 1 coin asks each member for another 60% of theirs; if chest
and loans still come to less than 1, it has a 5% monthly chance to disband.

### Grain speculation

Merchant houses, and rich people outside a house who hold 4 coin or more and have
a granary or a storage pit (10% monthly chance × ambition, one candidate per
market), buy grain when it is cheap and keep it to sell when it is dear
(`speculation.rs`, `Config::speculation`, rolls on `World::speculation_rng`).

- **Memory and expectations.** Each market remembers what grain went for in coin
  in each month of the year (`Past`, 5-year moving average and mean spread, plus
  the last three months). After 12 months watched, a speculator reckons the best
  they expect to get over the next 24 months: `left × (usual[m] + holds_out ×
  spread[m])`, where `left` compounds monthly spoilage and impatience
  (`0.03 × (1 − restraint)`), and `holds_out` runs from 0.2 (timid) to 1.8 (bold,
  by ambition). The less clever also chase the last quarter's trend (up to 0.8×)
  and a wandering monthly hunch (±0.12, 0.9 persistence).
- **Buying and selling.** They hold back 3 coin in hand and stake up to 30% of
  the rest in a month, buying up to 8 lots of at most 3 months of food each
  (half of a seller's spare store at a time) while the price is below their
  expected return divided by `1 + 0.3 × (1.2 − ambition)`. Room is 15 months
  (+4 per house member), halved without a granary. They sell while the going
  price reaches their expected return: first to hungry locals (with credit from
  a house), then to locals with coin and less than a month's family food. Buying
  pushes `Prices::grain` up and selling pulls it down (`0.4 × food / heads`,
  clamped to 0.4–3.0 with `--no-free-prices`; otherwise by `e^(0.4 × food / heads)`, with no limits, and nobody
  sells a hoarder what is worth more to them). Houses also ship 2–8 months of food up to 4 steps to a
  friendly market where it brings at least 1.25× home price after 4% road loss
  per step.
- **Hoards.** A hoard sits at its owner's seat, excluded from market supply
  until offered. It spoils like other grain (less with a granary, salt or town
  storage), feeds the owner's household or house when hungry, loses 70% if the
  owner's house burns, can be plundered by raiders, passes to adult next of kin
  on death, and is shared out if a house disbands.
- **Charity, hatred and riots.** Generous owners cap what they ask
  (`usual × (1 + 3 × (1 − generosity))`) and give up to 15% of their hoard a
  month to starving locals who cannot pay, earning a better name. While a hoard
  holds 3 months or more at a dear price (over 1.2× usual), starving outsiders
  resent the owner (`Cause::Hoarded`) and blacken their name. Desperate adults
  (starvation above 0.5) steal up to 2 months at a time (up to 15% monthly
  chance, higher when they hate the owner, and 20% likelier to be seen than
  ordinary thefts). When 5 or more starving adults hate the owner they may riot
  (50% × crowd share, damped up to 60% by a harsh chief) to break the granary
  open against the owner's household or house behind walls (1.5× combat power),
  carrying off 2 months each with 15% trodden down and a 25% chance someone is
  killed.

**What it does.** Nothing says whether hoards help or harm. Measured on 6 small
worlds (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2
--years 700`), speculators bought 51,398 months of grain for 31,516 coin (0.61 a
month) and sold 16,935 for 16,794 coin (0.99 a month; 7,393 while dear, 5,555 to
the hungry, 11,446 taken abroad), gave away 3,976 and ate 2,629; 10,717 spoiled
(21%), 7,502 was stolen (3,751 thefts), 300 was carried off in 18 of 28 granary
riots (8 killed), and 6,017 was left behind on death or moves. Most speculators
lost coin (248 closed hoards gained 2,221 coin; 1,508 lost 16,416) and drew
20,671 hungry-months of hatred. Buying lifted grain off the floor (cheap months
≤ 0.8× fell from 68.3% to 66.2%, mean 0.788 → 0.804), while spoilage and
holding back slightly widened swings (SD 0.306 → 0.318, dear months ≥ 1.2× from
8.1% to 9.2%); adult hunger stayed 6.0%, life expectancy 17.1 years, and mean
final population was 1,965 against 2,097 without. On full-size worlds
(`--farming-tribes 4 --years 400`, seeds 6 and 8), hoards bought 14,559 and
37,431 months (0.71 and 0.69 a month) and sold 5,229 and 9,218 (1.12 and 1.09 a
month), with 1 and 7 riots (1 and 2 killed), 5,309 and 11,014 hungry-months of
hatred, slightly higher life expectancy (16.2 vs 16.0 and 16.4 vs 16.1 years),
unchanged average hunger (6%), and 109k/168k total sims against 129k/203k
without.

The report adds a `Hoards:` line, `--csv` adds `hoards,hoarded,grain_bought,grain_sold,grain_riots`,
and the live view shows hoarded grain on parcels and merchant houses. `--no-speculation`
turns it off.

### Luxuries

Fine things that nobody needs, for the great and the rich to spend their coin on (`luxury.rs`, `Config::luxuries`,
rolls on `World::luxury_rng`: where each is found, and who goes looking for some in a month).

| Ware | Worth (food) | Months of work | Found | Takes to know | Used up in |
|---|---|---|---|---|---|
| Jewelry | 6 | 1.5 | anywhere with silver, copper or coin to melt | copperworking | 25 years |
| Amber | 4.5 | 1.5 | 2 stretches of coast | cordage | 20 years |
| Incense | 4 | 1.3 | 2 parts of the desert | fire | 8 months |
| Spices | 3.5 | 1.2 | 2 parts of the hills | herbalism | 8 months |
| Glass | 3 | 1.1 | anywhere with a kiln and wood | kilns (pottery without civic works) | 5 years |
| Furs | 2.5 | 0.9 | 3 forests | sewing | 5 years |
| Fine wine | 2 | 0.7 | 3 parts of the plains and hills | pottery and cultivation | 4 months |

Places are for a map of the usual size, at least one of each, and take in all fitting parcels within 2 steps of a
random heart. Where there is no such ground on a map there is none of the ware, and on plain squares only
jewelry and glass.

- **Making.** In each camp the best hands (crafting 0.3 or more, one for every 40 of them and each ware) give 40% of
  their free time to what pays best for the work, if it fetches at least 1 for a month of it, and stop once
  they have 3 lying about. A piece of jewelry takes 0.1 silver, or 0.5 copper beyond what the smiths want. Without
  either a jeweler melts down 0.8 of their own coin, but only where a coin buys no more than 0.7 of the usual, so
  this ends by itself as coins get scarce. Peoples who work copper dig and buy some silver for it.
- **Wanting.** `standing × (0.4 + 1.2 × ambition) × (1 - 0.5 × (1 - hierarchy) - 0.4 × taboo)`, by someone's own
  views. Standing is 1 for a chief, 0.8 for a noble, 0.7 for the master of a guild, 0.4 for a priest,
  `coin / (coin + 6)` or half their rank, whichever is most. That times 2 to 4 is how many of a ware they would
  have. The devout want more incense, and those whose faith forbids drink no wine.
- **Paying.** Whoever wants it pays out of their own purse, 30% to 70% of what is in it at most, or as a camp's keeper with
  food to spare. With `real_prices` they do without what is too dear, as with other things.
- **Showing.** Each month of food that someone's things are worth adds 0.006 to their standing a month. Whoever goes
  hungry or comes down in the world sells theirs. The dead leave them to an heir, but for up to half, which goes into
  the grave among those who honour their dead.
- **Trading.** They have rates at each market like all other wares and weigh a tenth of what others of their worth
  do. Merchant houses may take nothing but these on a journey, up to 3 of each for one buyer, and go up to 4 steps
  further for them than for anything else.

**What it does.** On 3 small worlds (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2 --no-tech-eras
--years 250`, seeds 1 to 3) people made 5,364: 2,087 lots of spices, 955 of incense, 878 of jewelry, 766 furs and
678 of amber. No wine or glass was made there. 921 were sold at home, 3,581 to other camps and 193 by houses, for 11,422 coin
and 9,320 months of food. Chiefs bought 2,133 times, masters 517, nobles 107 and others 1,938. Houses sent 203
caravans with nothing else, 8 of them further than they would otherwise go, and made 1,039 coin on them. That is a small
part of the 11,747 journeys they made: most fine things pass from camp to camp by barter. 39 silver went into rings
and 391 coin was melted down.

Coin does get scarcer: 511, 153 and 397 about on average after year 83, against 752, 586 and 355 without luxuries. The
people of the same years were 647, 717 and 657 against 1,049, 797 and 549, and hunger 7.2%, 8.1% and 8.6% against 7.7%,
7.6% and 6.4%. Three worlds that part ways from the first month can't tell whether luxuries cost lives. A pair of
full-size worlds of 400 years did not finish in the time set for it, so what houses make of the longer distances
there is not measured.

The report adds a `Luxuries:` line, `--csv` adds `luxuries_made,luxuries_sold,luxury_coin,luxury_holders,luxury_worth`,
and the live view shows what each people has and what its land and each parcel is known for. `--no-luxuries` turns it off.

### Slavers

In a market town with coins, where custom favours slavery (0.45 or more, 0.30 with `unfree`) and few hold
that all are equal, those who own people or are grasping enough may found a **slavers'
guild** (`slavers.rs`), with 1 coin or more (0.5 with `unfree`). They buy people from owners in need, from
gangs and from bandits, at 0.7 of the usual price, and hunt for others in tribes within 6
steps that are no friends of theirs, with up to 3 hired hands (6 with `unfree`): 2 at most are caught at
a time (5 with `unfree`), and one of the hunters who are seen may be killed. They sell up to 6 people (14 with `unfree`) at
1.2 times the usual price, or 1.4 to an innkeeper who sells company, and share out 30% of it. The
people they have to sell are the master's slaves like any other, and may run or rise.
A guild is broken up when customs turn (below 0.35, or 0.22 with `unfree`). Under `unfree`, peoples
with anti-hereditary customs (below 0.15) or a faith teaching free-born children (`<= 0.10`) also
refuse slavers.

With `unfree` on, smaller **proto-slaving rings** can also form before coinage or a formal market,
anchored in a criminal gang (gang members may join slaver rings and guilds), a tavern or gaming house
and its regulars, or a village or market circle with wealth of 2 or more (`10%` monthly chance). A ring
holds up to 5 members and 4 captives, hunts within 4 steps with at least 2 people (using unpaid gang
mates or paying hands in food if needed), buys and sells in food as well as coin, and stays outside
formal guild politics until it reaches 3 members, coinage, a market and the capital to grow into a full
slavers' guild. Under `unfree`, smaller bandit and gang parties (1 hand besides the leader) also snatch
poor adults to sell (never for ransom), bandits prefer selling (`60%`), sale reach widens from 6 to 8
steps, ordinary buyers enter from slaving custom `0.28`, and uncoined taverns can buy captives where
custom permits. In two 300-year small worlds before coinage (`--tech-pace 2`), seed 1 formed 90
proto-rings (max 7 live, 24 outlawed; 139 bought, 229 caught in 317 hunts, 217 sold for 6,009 food;
ended at 1,179 people, 14.4% slaves) and seed 2 formed 57 proto-rings (max 6 live, 12 outlawed;
10 bought, 167 caught in 219 hunts, 66 sold for 3,559 food; ended at 976 people, 3.2% slaves).
`--no-slavers` turns it off; the report has a `Slavers:` line and `--csv` adds `slaver_guilds`.

### All guilds

Once a month a guild drops members who are dead, bound, in a gang or cast out,
and, unless it is an order, those in another tribe than its master; they take
nothing with them. A captain can't lead one, and a chief only a merchant house.
When a master goes, the best craftsman (a smith counts for more), the cleverest
who can write, or the richest (close kin of the old head first) follows. With
fewer than 2 members or nobody to lead, it **disbands**: those left share the
chest and larder, and its loans are bad debts. Conquest breaks up the losers'
craft guilds and houses, but not orders. Captives and the enslaved leave their
guild.

**Feeding their own.** The larder loses 3% a month. A guild feeds hungry members
(food debt over 0.1) who live in its tribe from it, then buys what is still short
with coin from the food holder with the largest store on its parcel. Food beyond
1 month per member is shared out.

**Political voices.** When a successor is confirmed, each guild master speaks for
up to 6 members present, besides the heads of networks. To their liking of a
hopeful they add 0.6 for one of their own guild, and subtract `0.8 × (the
hopeful's harshness norm - 0.5)`. When a claimant asks the heads to accept them,
a head in the same guild resists 0.3 less, and one in another guild `0.6 × (the
claimant's harshness norm - 0.5)` more.

**Patricians.** The head of a house whose chest and own coin come to 8 or more,
at a market, is a hopeful at a succession and may claim an empty seat with no
clients, their strength counted 1.3 times. Every head then resists them 0.2 less.
A head of a house who becomes chief keeps the house, and is hailed a merchant
prince if it is that rich.

**Against gang bosses.** A boss's threats get only 60% as far with a guild member
(see Bosses). For each member who pays a boss of the tribe for protection, the
guild has an 8% monthly chance to act. With coin in use and 1.2 or more in the
chest, it pays the boss 0.6 and the member stops paying. Otherwise its best
fighter duels the boss: the loser is laid up for 2 months and resents the winner,
and if the guild's fighter wins, the member stops paying.

Founding, a change of master in a guild that once had 4, strikes, migrations,
crafts new to a tribe through an order, fortunes, safe conduct, merchant princes
and fights with bosses are chronicled. `World::stats.guilds` counts coin minted,
traded, looted and buried, guilds formed, journeys and profits, guards, loans and
bad debts, dues, aid, strikes, migrations, lessons within orders, passages,
patrician chiefs and clashes with bosses.

With guilds on, the report gives each tribe a line on the guilds whose masters
live there, their members and coffers, and the coin its people hold. It sums up
the run in two lines, `Guilds:` and `Money:`. `--csv` adds six columns for every
year, only if some run has guilds on: `craft_guilds`, `scribal_orders`,
`merchant_houses`, `guild_members`, `coin` (in purses and chests) and
`coin_tribes` (tribes using coin).

## Mining, metallurgy and salt

Metal, coin and well-kept food come out of the ground. The code is in
`src/mining.rs`. It needs a terrain map, controlled fire and wild food that runs
out: with `--no-terrain`, `--no-fire`, `--no-depletion` or `--no-mining` there are
no deposits, ore, charcoal or salt, copperworking and saltmaking are never worked
out, and bronze, iron and coins take work and food alone. A run with
`--no-mining` is the same as one from before mining existed. Mining draws its own
random numbers (`World::mining_rng`).

### Deposits

| Deposit | How many | Where | Reserves | Dug in a full month |
| --- | --- | --- | --- | --- |
| copper | 10 to 14, but 24 to 32 on an island like Cyprus (see Copper across the sea) | hills and mountains | 400 to 1400, there 800 to 2400 | 0.25, there 0.6 |
| tin | 3 to 5, but none unless the island is alone (see The world beyond the sea) | hills and mountains, all within 4 steps of each other if there is room | 200 to 800 | 0.15 |
| iron | 12 to 16 | hills and mountains | 400 to 1400 | 0.25 |
| silver | 3 to 5, there 2 to 4 | hills and mountains | 35 to 140 | 0.04 |
| salt | 6 to 10 | desert, hills, and coasts other than mountains | 3000 to 9000 | 1.5 |

The numbers are for the usual map of 324 parcels and scale with its size, at
least one of each where there is ground for it. Salt on a flat coast is got from
**pans**; everything else takes **shafts** through rock, which get 0.03 m deeper
for each full month dug. Reserves are finite: once a mine has given up all
it held it is exhausted, and gives a fifth as much for the same work (`POOR`), but for
ever and without getting any deeper. With `--no-lasting-metal` it gives nothing more.

Metal comes back, too: of a weapon or a chariot that wears out, 60% of the ore it took
goes to the tribe's stock again (`SCRAP`). Tools take only what is missing as it is (see
Metal tools), and return nothing. So metal is plentiful while the best mines last, and
dear after, but there is always some. `--no-lasting-metal` rules this out as well, and is
the same as a run from before.

Over five worlds of 1500 years, 16% to 39% of grown-ups had a metal weapon in the
last 50 years, and after year 500 it never fell below 2%. With `--no-lasting-metal`,
one of two worlds had practically none for 248 of those years.

Each tribe keeps a stock of the five (`Tribe::resources`). Who holds the parcel
works it, if the tribe's adults know how: copperworking for copper and tin,
copperworking or coinage for silver, ironworking for iron, saltmaking for salt.
Outcasts don't dig.

### Who goes down

Each month, after camps move and before farming, a tribe works the mines it can,
the one it is shortest of first. It wants:

| Stock | Wanted, if a grown member knows the use |
| --- | --- |
| copper | 3 + 0.2 per adult (copperworking or bronze) |
| tin | 1 + 0.06 per adult (bronze) |
| iron | 3 + 0.2 per adult (ironworking) |
| silver | 2 + 0.05 per adult (coinage) |
| salt | a year's supply, 0.015 a head a month (always) |

With metal tools it also wants the ore for half a set per adult of each metal it can
work (see Metal tools).

Free people dig towards 1.4 times that (to have some to sell), and never towards
less than 2 + 0.02 per adult of any ore or salt, so a tribe mines even what only
others can use. The bound are driven on to 2.5 times the free target. At most 6
go to a mine, and only from camps within 3 steps.

- **The bound go first**, for half of each month (see Bondage): those whose
  holder is the chief or has 6 food or more put by, slaves and convicts ahead of
  debtors. The month counts towards what they owe, at 0.3 food for a full month
  of work.
- **Free miners** fill what is left, for a quarter of the month, up to 8% of the
  tribe's adults, the poorest first. Those with 6 food or more, the chief and
  anyone tinkering stay away. The chief, or failing that the richest, pays each
  0.35 food (in coin if they have it). Where nobody can pay, two go unpaid.

Only adults under 50 who are fit can be sent: not specialists, concubines, anyone
carrying a child, sitting out, beaten, ill or with a hunger of 0.6 or more. Time
down the mine comes out of foraging, fields and herds.

Someone who goes down as a free miner and is taken on as a smith, priest, scribe or fighter later
the same month leaves the mine too, as they leave their fields and herds: their service takes the
whole month. Before, they kept their quarter month at the mine on top of it, and showed as away for
125% of the month (`--no-leave-the-mine` keeps it so). In a world of four farming peoples over 90
years that happened 11 times.

### Accidents

Each worker in a shaft risks death: `0.0006 × time × (1 + depth / 20 m)`, where
time is 0.25 for the free and, for the bound, 0.5 × 1.6 (they are sent where
nobody else will go). A tribe with a grown mason shores up its shafts, and the
risk is x0.65. When someone is killed, each of the others on the crew dies too
with a chance of 0.2 (0.32 if bound). Salt pans have no roof. Deaths are counted
as mine collapses, and a collapse that takes several is chronicled, as are the
first opening of each mine and its exhaustion.

For six months after a spell underground, someone bound is likelier to run, and a
tribe's bound likelier to rise (see Bondage).

### Charcoal and the forge

Every metal weapon takes ore from the tribe's stock and charcoal from the woods
around the camp where it is made:

| Weapon | Ore | Charcoal | Work, food | Combat | Monthly wear |
| --- | --- | --- | --- | --- | --- |
| `CopperWeapon` | 1 copper | 0.03 | 2.5 months, 0.9 | x1.3 | 1/96 |
| `BronzeWeapon` | 0.8 copper + 0.25 tin | 0.08 | 4 months, 1.5 | x1.5 | 1/180 |
| `IronWeapon` | 0.5 iron | 0.12 | 2.5 months, 1.0 | x1.4 | 1/110, it rusts |
| `SteelWeapon` | 0.5 iron | 0.16 | 3 months, 1.2 | x1.75 | 1/240 |
| `IronWeapon`, `--no-steel` | 1 iron | 0.20 | 5 months, 1.9 | x1.75 | 1/140 (1/180 without mining) |

So the road runs from **copper** (one ore, little fuel) to **bronze** (copper and
the much rarer tin, which most tribes must get from others) to **iron** (common
ore, but more fuel) and **steel** (more again). No ore or no wood, no weapon, and none is ordered.
The ore and charcoal are spent when work on a weapon begins, or when one made to
order for barter is handed over. A chariot takes them the same way, 0.6 copper
and 0.04 charcoal, for its hubs, nails and bits (see Horses and chariots).

Charcoal is measured in shares of a parcel's woods in full leaf; a forest gives
1.5 times as much. It is cut on the camp's parcel and its neighbours, where the
tribe's own or nobody's, forest first, never from sacred groves, and never below
0.15 of the stock (`wild.stock[PLANTS]`). Those woods are also the wild plants
people gather, so smelting costs food until they grow back. A parcel burned down
to 0.3 or less counts as **stripped** until it is back to 0.5.

### Iron and steel

Iron did not win by being better. The code is in `src/steel.rs`; it needs mining
and advanced techniques, and `--no-steel` turns it off: then iron is better than
bronze from the first, and dearer, nobody works out steel, and a run is the same
as one from before there was any.

- **Early iron** is worse than bronze and rusts, but a blade takes less work and
  food than one of bronze, half a measure of ore and no tin. Iron lies in thick
  beds close to the surface: a month's digging brings up twice as much of it as of
  copper (0.5 instead of 0.25).
- **Who gets what.** Whoever makes a weapon for themself makes the best that there
  is ore for, so a smith without tin settles for iron. A patron has bronze made
  for themself, but iron for their people wherever there is iron to be had, and
  makes do with iron too if they can't pay for bronze. Nobody who holds bronze
  takes iron, at the forge or at the market. So tin-rich chiefs carry bronze while
  their followers, and whole peoples without tin, are armed with iron.
- **Steelworking**, baking iron in charcoal and quenching it, is worked out by
  smiths who already know iron (see Working it out). Steel costs little more than
  iron and less than bronze, beats both and outlasts them, so from then on nobody
  there casts bronze blades or forges plain iron ones.

In 24 runs with four farming tribes (12 of 300 years and 12 of 200) iron was worked
out some 27 years after bronze, in year 75 at the median, and steel some 95 years
after iron; 20 runs came to steel, but only 2 of them within a century. From year
100 to 150 smiths forged six times as many iron weapons as bronze ones, and in the
last 25 of 300 years steel made up nearly two thirds of all they forged, and bronze
4%. Where iron was known and steel not yet, 19% of the heads of networks in tribes
with tin held bronze and 6% of the other free grown-ups; without tin, 8% and 1%. By
year 300, 55% of the grown-ups held a metal weapon, against 16% with `--no-steel`,
where a want of iron ore holds the smiths back.

The report has an `Arms:` line: when each metal was first forged, how many of each
were made and are held, and by how many. `--csv` adds `copper_forged`,
`bronze_forged`, `iron_forged` and `steel_forged` (so far in the run),
`copper_held`, `bronze_held`, `iron_held`, `steel_held` and `armed` (the share of
the grown-ups who hold any).

### Working it out

Those who live near the ore come to it sooner. A fed adult who has what it
builds on makes an extra roll each month, their chance of tinkering times the
usual chance of invention, multiplied by:

| Technique | Its ore on its land or in stock | Within 2 steps of the tribe's land |
| --- | --- | --- |
| copperworking (copper) | x90 | x35 |
| saltmaking (salt) | x60 | x20 |
| controlled fire (copper) | x12 | x5 |
| ironworking (iron) | x120 | |
| steelworking (iron) | x40, less with few iron weapons about | |

With copperworking or saltmaking known in the tribe, smoking is x15. With mining
on, **bronze** is only worked out by this roll, and only in a tribe that already
knows copperworking: x45, or x450 where it has copper, and 2.5 times that again
with tin held or near. Its prerequisites are as in the table under Technology.
**Steel** takes years at the anvil: the x40 is for a tribe with 20 iron weapons and
sets of tools or more and falls in step with them, to nothing with none, and it comes sooner to
the better craftsman (the usual effect of skill, see Skill).

### Coin from metal

With mining on, coin is struck from silver and copper, not turned from food into
thin air (see Coinage, guilds and merchant houses):

- a measure of **silver** makes 8 coin and takes 0.06 charcoal; a measure of
  **copper** makes only 1.5 (petty coin) and takes 0.02. All of it is the same
  `Sim::coin`.
- Silver is used first. Copper is struck only when there is no silver, or less
  than 0.5 coin a head among the adults, and 40% of what the tribe wants is left
  for the smiths.
- The chief has up to 4 coin a month struck. Others with a store of 6 or more
  have coin struck for them and pay the chief 0.5 food for each coin, spending at
  most 10% of their spare store a month. Nobody goes past 12 coin, and no metal
  or wood means no coin however much food there is.

How likely a people is to think of coinage goes by how much metal it weighs out in payment
(see What people pay with). With `--no-emergent-money` a tribe holding silver is three times as
likely to, one holding only copper twice.

### Salt

A tribe with enough salt for every head (0.015 each a month) uses it up and is
**salted** that month; with less, none is used. Salted tribes lose half as much
food and grain to spoilage, on top of granaries, pottery and smoking, and their
barter and caravans lose only 0.65 as much on the road.

### Trade, raids and tribute

Ore, bullion and salt are physical stock, and what one tribe has the others must
come and get:

- **Barter.** A tribe is short of what it has less than 0.45 of its want of, and
  sells what it has beyond half its want (at least 0.2). A lot is worth at most 4
  food or half what the buyers have. Prices per measure, in food: copper 1.2,
  tin 4, iron 1, silver 6, salt 2.5. The chief, or failing that whoever ranks
  highest at the camp, sells it. Merchant houses buy at 0.8 of the price and sell
  at 1.3. A smith makes metal to order only if the ore and charcoal are there.
- **Robbery and war.** Bandits keep what they take from a load. Raiders carry off
  half a tribe's stock, at most 2 measures each; a warband that wins a field takes
  up to a fifth from the losers on the same terms. A conqueror gets it all.
- **Tribute** includes the same share of the stock as of the stores. A band that
  splits off takes its part by numbers, and a tribe that moves in with another
  brings its own.

The report gives each tribe its mines at work and its stock, and sums up the run
in a `Mining:` line: what was opened, dug, traded, looted, forged, burned and
minted, miner-months and deaths, and how much of the ore was poor or melted down again.
`--csv` adds `active_mines`, `copper_mined`,
`tin_mined`, `iron_mined`, `silver_mined`, `salt_mined` and `mine_deaths` if any
run has mining on.

## Metal tools

Smiths work for farmers and miners as well as for warriors. The code is in
`src/tools.rs`, and all that a metal is good for as a tool is one row of `TIERS`
there. It needs mining: with `--no-metal-tools`, or anything that rules mining out,
nobody makes any, and a run is the same as one from before they existed. What is
rolled for tools alone (wear, looting, commissions) draws from `World::tools_rng`.

One **set** of tools (sickle and plowshare, pick, axe and chisel) serves a
household. It takes the same craft as a weapon of that metal, and ore and charcoal:

| Set | Craft | Ore | Charcoal | Work, food | Lasts, on average |
| --- | --- | --- | --- | --- | --- |
| `CopperTools` | copperworking | 0.2 copper | 0.01 | 0.6 months, 0.2 | 5 years |
| `BronzeTools` | bronze weapon | 0.16 copper + 0.05 tin | 0.02 | 0.8 months, 0.3 | 8 years |
| `IronTools` | ironworking | 0.2 iron | 0.05 | 1 month, 0.4 | 10 years |
| `SteelTools` | steelworking | 0.2 iron | 0.065 | 1 month, 0.4 | 15 years |

The ore is what is missing when old tools are cast or forged anew. A set of a better
metal takes the place of a worse one. Tools are no weapons and add nothing in a
fight, and anyone can use them. Iron tools beat bronze ones from the first day, though
early iron weapons don't: a plowshare wants mass more than an edge. Steel tools come
with steel (see Working it out), so there are none with `--no-steel`.

Next to stone and wood, whoever has a set at hand gets:

| | Copper | Bronze | Iron | Steel |
| --- | --- | --- | --- | --- |
| grain from the same field | x1.03 | x1.07 | x1.12 | x1.15 |
| crops on heavy ground (forest), on top of that | x1.03 | x1.10 | x1.30 | x1.40 |
| plots cleared a year, besides 2 | +0 | +1 | +2 | +2 |
| ore dug in the same time, in rock | x1.10 | x1.25 | x1.50 | x1.70 |
| walls, monuments, drains, mills, and the chance to bridge a river | x1.05 | x1.15 | x1.30 | x1.40 |
| pace of crafts and of heavy gear, chariots too | x1.05 | x1.12 | x1.25 | x1.35 |

So with iron a forest (0.85) bears as well as the plains (1.15) do without, and
households that have it weigh that when they choose where to clear and whether to
farm at all. Copper cuts wood hardly better than stone. Knowing ironworking no longer
speeds up crafts by 25% or clears a plot more by itself. The pace of building
multiplies a mason's.

**Who has them.** A spouse's set is as good as one's own, and those a household holds
are put to work with its tools. A set is wanted by whoever has fields, went down a
mine this month or sent someone bound there, and by smiths, masons and members of
craft guilds, if their household has none or a worse one. It comes before any weapon.

**Who makes them.**

- **Smiths** make them between other jobs, 2 things a month in all (3 in a town):
  for themself first, then their employer, then everyone they serve, always of the
  best metal there is ore and wood for. Whoever it is for, or whoever they follow,
  pays the food it takes, and a guild has its dues on it.
- Anyone else who knows the craft makes a set for themself, or for a patron who asks,
  in their **free time**, like heavy war gear, and with `--no-war-prep` too.
- At **market** and through **merchant houses** they are sold like any other goods, for
  1 + 0.6 for each month of work + the food they take. Raiders and thieves take them too,
  and heirs get them.

**What it comes to.** Over 18 worlds of 200 years with four farming tribes, some 3,700 sets
are forged in each, against 1,900 metal weapons, and most wear out before the end; three
in five farming households and three in four miners have one in the second half. There are
about as many people as with `--no-metal-tools` (1,269 against 1,189) and as many weapons
(1,857 against 1,943), from half as much copper again and two fifths more iron. Steel
comes somewhat later (by year 200 in 10 worlds, against 15), since smiths see to tools first.

The report gives each tribe its sets, and sums up the run in a `Metal tools:` line:
forged, worn out, sold and held by metal, who has them, and the grain and ore there
would not have been without them. `--csv` adds `copper_tools_forged`,
`copper_tools_held`, the same for bronze, iron and steel, `tooled_farmers` and `tooled_miners`
(shares with a set at hand) if any run has them.

## Bandits and highwaymen

Outcasts near a busy road find a spot between other people's lands and live off
whoever passes. It takes farms and full granaries to have such roads and such
people, so foragers have few of either. Bandits need trade and outcasts:
`--no-bandits`, `--no-trade`, `--no-outcasts` or `--no-camps` leaves the roads
safe.

**Hideouts.** A spot needs no camp on it, a parcel with wear of 0.25 or more
within 2 steps, 8 or more cleared plots within 3, more than one holder among it
and its neighbours (or no holder of its own) and no other hideout within 3 steps.
The best is the one with most traffic next to it, preferring unowned and poor
ground and little watch.

- **Turning to it**: an outcast band with 2 or more who can fight, not lying low,
  takes to the road with a 15% monthly chance if there is a spot within 3 steps.
- **Desperate people** are adults who would go to war, short of old age, with no
  trade, office, warband, running gang or pregnancy to hold them, and not the
  chief or their spouse. Nor does anyone go whose household would take along a
  chief's spouse, a warband captain or someone with a trade. Counting their
  partner's holdings, they are: a farmer with fields but under 1 food and food
  debt over 0.6; someone with neither fields nor food and a debt over 0.25, where
  at least 30% of the tribe farms; or a thief with under 1 food. Keeping a herd
  counts as having food. The ambitious and disloyal are readier.
- **Going together**: where at least 3 in a camp are desperate (in a tribe of 15
  adults or more), they leave with a chance of 6% times their mean need, up to 5
  of the neediest with their households, led by the most ambitious.
- **Joining**: each month up to 2 more from camps within 3 steps may join, while
  the band has fewer than 18 adults, leaving at least 10 behind. The chance is
  `5% × (0.6 + takings / 15, at most 1.6) × need`.

A band uses the hideout parcel and those next to it where no tribe camps. Without a
victim for 18 months, or with no track within 2 steps, or if someone camps on the
spot, it moves to another within 4 steps or gives the road up. A boss goes on
sheltering it if the new spot is still within 3 steps of the boss's camp. A band
with only children left gives the hideout up. When two bands become one and only
the smaller had a hideout, both camp there.

**On the road.** A band within 1 step of the path looks at a load worth 1 food or
more with a chance of 45% (70% of that between overlord and tributary). It leaves
alone those who paid for safe passage and the tribe of the boss who shelters it,
and needs odds (its fighting power over the travellers') of 0.9.

- **Toll**: with odds of 1.2 or more, the travellers may give in, likelier the
  worse their chances and the less ambitious the first of them. The band takes
  20% of the food, plus up to 10% more by the leader's greed, and the travellers
  go on.
- **Ambush**: otherwise the band attacks, with 1.3 times its strength for
  surprise. If it wins it takes 90% of the food, at most 3 for each surviving
  bandit, and each thing bought may go to them too. Either way the parcel's
  risk rises by 0.4 and its neighbours' by 0.12 (a toll: 0.08), and relations
  sour by 0.15 (a toll: 0.03). Survivors of a lost fight bear the leader a
  grudge, and the dead are mourned as killed by them.

The food goes to the band: a sheltering boss has 20%, the bandits eat, and the
leader keeps the rest.

**Coin** on a load counts towards the 1 it takes to be worth stopping, and makes
a band likelier to notice it: up to 1.8x, at 6 coin or more. A toll takes the
same share of it as of the food, and a successful ambush 90%, however much there
is. The boss has 20% and the band's head the rest. A chief may pay for safe
passage with coin first, and clearing a road brings the bandits' coin to the
chief. Merchant houses buy safe conduct of their own (see Coinage, guilds and
merchant houses).

**Chiefs** whose camp is within 5 steps of a hideout may act. The monthly chance
is 12% for each time their people were stopped there in the past year (up to 4),
plus 2% if a band that has ambushed 3 times sits on or next to their land, and a
fifth of that if their own boss shelters it. Then:

- **Pay** for safe passage, `1.5 + 0.2 × adult bandits` food from the chief's own
  store and grain, for 24 months. They do if they can afford it and either the
  odds of a fight are under 1.2, or by chance, likelier the richer and the less
  ambitious they are.
- Else, at odds of 1.2 or more with 3 or more people, **clear the road**: their
  warband, fighters and up to 8 others in all, within 5 steps. Winners take home
  the bandits' stores and leave a fifth of the fear within 2 steps. The band
  scatters 2 to 4 steps away and lies low for 24 months.

**Bosses** (not under `--no-bosses`) with their camp within 3 steps may take a band under
their wing, with a monthly chance of 35% times how ungenerous they are: the band then pays
them 20%, their tribe is spared and its watch looks the other way. An ambitious
boss may instead fight the leader for the road (3% times ambition, once the band
has stopped someone, and only if its leader can fight). The loser dies 40% of the
time, else is beaten. A boss who wins takes the band under their wing.

**Better things.** A band that has taken 15 food in all, with 10 who can fight,
has a 10% monthly chance to aim higher. If a neighbouring people's defences are
under 95% of its strength (sparing those who paid it and its boss's tribe), it
may try to **take them over**, if its leader can fight, likelier with an
ambitious one. If it wins, the leader takes the chief's seat. If it loses it keeps 30% of its takings. Otherwise it looks for open
land to **settle**, becoming a people like any other band. Bands don't join a
neighbour while they have taken something and stopped someone within the year.

**For hire.** Whoever leads an attack on another tribe, and a chief defending land,
may pay a band of 3 or more within 6 steps, or a gang at home, to fight on their side
(`mercenaries.rs`): 0.5 and 0.3 for each of them, in coin or food, if they have twice
that. An attacker does so up to 60% of the time, less the better the odds, a defender
40%. **Mercenaries** fight and die like anyone, but take no captives or land. The most
grasping leaders take the pay and stay away 20% of the time, which costs them their
name. Those they fought hold it against the band. `--no-mercenaries` turns it off. The
report has a `Mercenaries:` line and `--csv` adds `hired_bands`.

Forming a band, a first or large toll, ambushes, safe passage, clearing, shelter,
turf fights and takeovers are chronicled. `World::stats.bandits` counts them,
with recruits, loot, deaths and settlements.
The report lists each band with its size, hideout parcel, takings, ambushes,
tolls and any boss sheltering it, and sums up banditry over the run. `--csv`
adds `bandit_bands` and `bandits_pop` for every year, 0 with bandits off.

## Domestic staff

`servants` (`--no-domestic-staff`) lets wealth buy more than food in store. Nothing in it says
what that does to a people.

**How many someone may hold.** Buyers still stop at 8 slaves and at what standing and custom
allow in concubines (4 at most), unless they are great. Each of these adds to the 8: a chief
+4, a king or queen +8 more, a noble +4, the master of a guild +2, rank up to +4, a great house
+4, and each 4 months of food put by beyond 8 (grain and coin counted) +1, up to +12. Nobody
buys beyond 40, and a quarter of what is added goes to concubines, up to 12. Those taken in
war, born to it or inherited were never capped, and still aren't. Buyers are ranked by store
and coin together. Beyond the 8th slave, coin answers for the keep of the rest, though the
store must still cover the price. A great household with room also buys, at 1.25 times the
usual price, from a household in the tribe that owns two or more and has under half as much.

**Who serves.** A household with 8 months of food put by (4 for a chief, noble or guild master)
has places for one and one more for every two it is raised by, up to 16. Half of those it owns,
at most, the weakest first, are taken indoors: they give the house half their month, work no
fields, walls or mines, cost 0.1 food a month to clothe and run 0.6 times as often. The poor
(under 2 months put by) and landless are taken on for 0.5 food a month, in coin where coin is
taken and food for the rest, if that beats the quarter of their foraging they give up or they
are hungry. They follow the master as clients. A house hires only with a year's wages to
spare, and one whose means run below two months of them may let someone go. A month unpaid is
a grudge (`Cause::Unpaid`), and after two they walk out. Whoever has 12 months put by leaves.

**What it buys.** With three on the staff a household is as well looked after as it gets: a
fifth less danger from sickness, 15% less from old age, and 0.15 of a month more free time for
each grown member. The master has 0.05 prestige a month for each, up to 10.

**Measured.** Small worlds (6 across, 32 km, both founding tribes farming, 250 years, seeds 3
to 14): the mean population over the last century was 766 with staff and 642 without, but
single seeds ran from half to four times, either way round, so no direction can be claimed.
The largest household had 6 to 11, and the most slaves anyone owned was 2 to 28.

Two full-size worlds (seeds 1 and 2, 400 years, neither past the Neolithic, so all wages were
food): at most 81 and 79 house slaves and 68 and 350 servants at once; 10,389 and 30,410 hired,
paid 71,684 and 276,090 months of food; 594 and 1,884 walked out unpaid and 3,662 and 10,991
set up for themselves. A chief or priest owned 72 and 70 slaves at most.

With coin from the start (`--no-tech-eras`, small worlds, seeds 3 and 5, 600 years): 42,438 and
60,116 coin went from masters to servants, beside 99,473 and 115,858 months of food. About one
servant-month in seventy went unpaid. 992 and 936 walked out, 7,119 and 7,162 left with enough
put by. Churn is high: a servant stays about a year and a half.

## Private patronage

What people have beyond four months of food for those who eat from their store, coin
included where their people take it (at the going price of food), some of them spend.
Nobody is told to; how often and how much goes by wealth, nature and custom. All draws
are from `World::patronage_rng`, between tribes, and coin moves from hand to hand
unless it is buried.

- **Private feasts.** A noble, guild or house master, smith or anyone very rich (15 or
  more to spare), never the chief, may feast 6 to 20 neighbours within reach, once a
  year at most, sooner if ambitious and open-handed. Each guest takes 0.2 months of
  food, from the host's store or bought with coin from whoever at camp has most, and a
  little beer where someone brews it and the host's faith lets them. The host gains
  prestige, guests lose some grievance, and now and then one who follows nobody takes to
  them. When the grown-ups' hunger averages 0.25 or more only the proud feast, and the
  hungry hold it against them. An ambitious host who now stands above their chief
  earns a grudge from the chief.
- **Stables.** Chiefs and nobles who can ride like up to 18 (chief of a chiefdom), 12
  or 8 horses, as far as they can afford it. They buy from households with horses to
  spare, at home or in a friendly neighbouring tribe, at 4 months of food a head, coin
  first. A stable brings prestige each month and is not eaten down like a surplus herd,
  its horses carry followers into battle, and a breeder who has sold lately keeps more.
- **Gifts.** The generous and devout give up to 4 months of food's worth to a monument
  (which pays a labourer to work on it), a priest, an order of scribes or a library's
  scribe. It brings prestige and a good name, and soothes the faithful.
- **Weddings.** A man who stands well above his bride, or lives where a man has one
  wife, is brought a portion by her family; elsewhere his family pays hers. A quarter
  of the family's purse, more from the open-handed, and only in coin.
- **Burials.** The kin of the well-off put coin and food in the grave, more where the
  ancestors matter. The coin is gone for good; what went to heirs before is less.

Measured, one seed each, 400 years (single runs: they show the sizes of things, not
what patronage does to a world, since the two histories part early):

| World | Feasts (guests, famine) | Horses bought (great stables) | Gifts, coin + food | Bride prices, dowries, coin | Burials (lavish), coin + food |
| --- | --- | --- | --- | --- | --- |
| Small, `--no-tech-eras`, seed 1 | 1,088 (20,123, 3) | 809 (2) | 2,471: 4,165 + 2,111 | 1,969, 189, 4,526 | 744 (20), 309 + 462 |
| Full, seed 3 | 3,517 (62,415, 0) | 4,811 (53) | 10,547: 0 + 30,167 | none | 3,610 (0), 0 + 6,562 |

The small world minted 1,415 coin and had 939 going round at the end, so the same coin
was paid over many times; 309 of it went into graves. The full world had not found
coin by year 400, so everything was paid in food. Neither had brewed any beer by then.
Famine feasts are rare, and 28 chiefs in the small world (19 in the full one) were
outshone. The report prints a `Patronage:` line, the CSV adds seven columns
(`private_feasts`, `horses_bought`, `stabled_horses`, `gifts`, `gift_coin`,
`wedding_coin`, `grave_coin`), and the live view a `Show` row for a tribe. The
chronicle tells of a kind of deed at most once in twenty years for each people, apart
from first ones and great stables. `--no-patronage` turns it all off, leaving
fingerprints, reports and CSV as they were without it.

## Risk capital

Idle coin can go on somebody else's road, or somebody else's raid. Nobody is told to;
who stakes what follows from what they have spare, how bold they are, what is said of
the house or captain, and what came of the last time. All draws are from
`World::ventures_rng`.

- **Backing a voyage.** Anyone at a house's camp who is in no merchant house or
  slavers' guild, and has more than 2 coin, may put 0.2 (meek) to 0.6 (bold) of the
  rest on its next voyage, more for a house of good name. At most four do, each with a
  0.35 chance. Their coin makes up at most three quarters of the wares, and the company
  may be up to twice as big (porters, kinds of ware, grain). Home again, a backer has
  their stake and half of what it made, or bears their share of the loss.
- **Paying for a raid.** Up to three bold or high-born people of a captain's tribe put up
  at most half of their spare coin and food, together no more than one month of food a
  head of the party. It makes the captain readier to go and others to follow (up to
  twice), and is shared among the raiders. Patrons get 0.4 of the food and coin carried
  off and of the captives. A proven captain draws more.
- **Paying for a hunt.** Merchant houses and the bold may offer coin when their chief
  goes to clear a road, which draws up to four more hunters. They get 0.4 of the coin
  found.
- **Trust.** A grasping master may keep back half of what is due (found out 0.45), and a
  grasping captain the whole share. The cheated hold a grudge, word of it gets about,
  and they stake nothing on that name again. Losses count against a house or captain
  too, and it all fades over twenty years.

Measured on two small coin-rich worlds (`--grid 6 --across 32 --capacity 75 --tribes 2
--farming-tribes 2 --no-tech-eras --years 500`, seeds 1 and 2):

| | Seed 1 | Seed 2 |
| --- | --- | --- |
| Caravans with outside coin | 2,754 of 14,575 | 966 of 9,766 |
| Coin staked; gained and lost by backers | 7,293; 1,358 and 173 | 1,444; 422 and 26 |
| Voyages that lost backers nearly all | 35 | 5 |
| Shares kept back (found out) | 8 (2) | 3 (1) |
| Raids paid for (brought something home) | 105 (75) | 212 (165) |
| Patrons put up, coin + food | 37 + 880 | 9 + 2,129 |
| Patrons had, coin + food, captives | 908 + 1,120, 106 | 219 + 4,324, 140 |
| Bandit hunts paid for (road cleared) | 83 (74) | 33 (29) |

A backed voyage cost 5.4 and 3.2 coin against 3.2 and 2.3 for the others. All the same,
caravans did not carry more in all than with `--no-risk-capital` (fewer journeys on both
seeds; the histories part early, so this says little beyond that there is no large
effect). Paying for raids paid well: patrons had back about twice what they put up.

**Do caravans smooth prices now?** Spread across market towns (standard deviation over
mean, averaged from year 150), with risk capital, without it, and with no caravans at
all (a temporary switch, not kept):

| Seed 1 / seed 2 | With | Without | No caravans |
| --- | --- | --- | --- |
| Coin price | .25 / .28 | .29 / .29 | .36 / .35 |
| Grain price | .29 / .40 | .29 / .39 | .47 / .54 |
| Craft goods | .21 / .23 | .21 / .18 | .21 / .19 |
| Ore | .16 / .18 | .17 / .15 | .13 / .13 |
| Luxuries | .28 / .27 | .31 / .26 | .31 / .29 |

Caravans brought 9 to 27% as much grain as was bartered, and 3 to 4% of the things that
changed hands. They narrow the spread of coin and of grain prices, but not of craft
goods or ore, and hardly of luxuries. Risk capital adds nothing that can be told apart
from the difference between the two seeds. These are price quotes on small worlds, not
stocks, and are not measured the same way as the earlier full-size check.

The report prints a `Ventures:` line, the CSV adds seven columns (`caravans`,
`backed_caravans`, `venture_coin`, `backer_gains`, `backer_losses`, `paid_raids`,
`patron_take`), and the live view a `Staked this year` row for a tribe. The chronicle
tells of the first backing and the first paid raid, and then of each kind of thing at
most once in twenty years for a people, cheats apart. `--no-risk-capital` turns it all
off, leaving fingerprints, reports and CSV as they were without it.

## Settled trades

Bands of a few dozen foragers under tents were hiring hundreds of servants and running
a score of gangs. `Config::settled_trades` (`src/settled.rs`, `--no-settled-trades`)
ties each to what makes it possible. No age is asked about, nothing is forbidden and
nothing is drawn.

- **A servant** needs a lasting house: a roof, in a village or town, or of timber or
  better. Hiring also needs a surplus that keeps to cover a year of wages for everyone
  served: grain, coin, the meat of one's herd and what would be left of the store after
  a year of rotting. Slaves are taken indoors only where there is such a house, and go
  back to the fields, still owned, where there isn't. Servants already hired stay
  until unpaid or let go.
- **A craft guild** takes three who live by their craft (smiths, or crafting is their
  best skill) in a village on a trodden way (`MARKET_ROAD`) or a town. One that has
  lost the place, or has fewer than two such members, for 24 months running is
  disbanded.
- **A gang** takes three followers instead of two, a busy place as above, and three
  people there with four months of food put by that keeps. It holds for the gangs
  bosses gather to steal, guard, collect debts and kill. Crews of thieves, outcasts,
  bandits, pirates and murderers for hire on their own account go on as before.

Merchant houses, orders and slavers are unchanged: they need coin, letters or a market.

Measured on `--grid 6 --across 32 --capacity 75 --tribes 3`, before → after. Foragers
(150 years, seeds 1–4) and farmers (`--farming-tribes 2`, 400 years, seeds 1–3):

| | foragers | farmers |
|---|---|---|
| servants hired | 246, 192, 154, 199 → 25, 0, 17, 11 | 6433, 4930, 5281 → 5229, 7749, 5383 |
| servants at the last year's end | 12, 5, 0, 4 → 0, 0, 0, 0 | 30, 12, 44 → 75, 30, 60 |
| servants, mean of year ends | 5.6, 4.7, 3.3, 4.4 → 0.7, 0, 0.6, 0.3 | 28, 20, 25 → 25, 35, 29 |
| craft guilds formed | 2, 5, 0, 4 → 0, 0, 0, 0 | 92, 94, 70 → 67, 91, 62 |
| craft guilds, mean of year ends | 0.3, 0.3, 0, 0.3 → 0 | 7.3, 5.9, 6.7 → 3.7, 5.3, 2.5 |
| gangs | 24, 10, 17, 8 → 1, 0, 0, 0 | 67, 20, 73 → 28, 40, 40 |
| population at the end | 63, 74, 86, 56 → 81, 75, 84, 34 | 786, 776, 749 → 1459, 650, 1165 |

Farmers keep all three, with fewer guilds standing at once (by 10–60%). Populations
move both ways from seed to seed; so few seeds don't say which way on the whole.

## Epithets

Some people come to be called by what they did (`src/epithets.rs`, on by default, `--no-epithets`).
It is only colour: nothing anyone does looks at a name, the draws are on `World::epithets_rng`, and
a world with it on lives the same history as one with it off. Deeds are noticed where they happen
(a seat taken, a killing, a battle, a conquest, a law written, a great work finished) or once a year,
and each is put to chance once for each person. Most deeds of those who never held a seat are
remembered at 15% of a ruler's chance, a smith's work less often (0.8%), and what few live through
more often (the Hammer and the Unkillable 12%, the Outlaw 9%, the Kinslayer 12%); killing a sitting
chief always counts at the full chance. Someone asked about in vain before they ruled is asked once
more as a ruler. A name earned during a month is theirs from the next, so nothing told of the deed
calls them by it.

| tier | name | earned by |
|---|---|---|
| 3 | the Great | 20 years as chief with a conquest or 8 victories |
| 3 | the Conqueror | chief when another people is taken whole |
| 3 | the Regicide | killing a sitting chief outside war, in secret or not |
| 3 | the Kinslayer | killing a parent, child or sibling outside war |
| 2 | the Usurper | taking the seat from a chief still living, custom having no part in it, or keeping it from a child come of age |
| 2 | the Founder | first chief of a people that broke away |
| 2 | the Cruel, the Tyrant | 8, then 20, people put to death |
| 2 | the Black | 3 murders, or killings done in secret |
| 2 | the Victorious, the Raiders' Bane | 5 battles won as chief, 4 attacks thrown back (road ambushes are not battles) |
| 2 | the Hammer, the Unkillable | 8 battles and 3 killed (not counting those put to death), 15 battles come through |
| 2 | the Lawgiver, the Builder | the law written down, a great work finished |
| 2 | the Wise, the Good, the Just | 8 to 10 years as chief by someone clever; open-handed who has put nobody to death; fair-handed who favours no kin |
| 2 | the Pious, the Blessed, the Accursed | a shrine of the chief's own faith; 6 living children; a fifth of the people lost to sickness or disaster since taking the seat |
| 1 | the Old | 65 as a ruler, 78 otherwise |
| 1 | the Quiet, the Wary | 15 years with no battle or killing; 10 years after a chief who died by another's hand, not their own |
| 1 | the Grasping, the Godless | 5 years as a mean and ambitious chief; 5 years as a chief without their people's faith |
| 1 | the Rich, the Smith, the Outlaw | 25 times the usual coin; a smith who has made 25 things; 4 convictions |

A name sticks. Only one of a higher tier replaces it, and the old one is kept with its month, so that
`epithets::called(world, id, month)` calls people in an old entry what they were called then. The
chronicle keeps `{p<id>}` in what it stores; the live view and the page put the names in.

Measured on two small worlds of 300 years (`--grid 6 --across 32 --capacity 75 --tribes 2
--farming-tribes 2`, seeds 1 and 2): 19 of 120 and 20 of 88 who ruled earned one (16%, 23%), and 10 of
7351 and 5 of 5426 others born (0.14%, 0.09%), 6 of those 15 for killing a chief and 6 as smiths.
Which names are common follows the people: the harsher of the two worlds had six rulers called the
Cruel or the Tyrant, the other none.

## Bards

Poets make songs of what their people lived through (`src/bards.rs`, on by default, `--no-bards`,
draws on `World::bards_rng`). Once a year:

- **Who sings.** The most gifted grown-up of a people (by `(2 × intelligence + attractiveness) / 300`,
  at least 0.58, under 45, with no other calling and not the chief) may take to it, more readily with an
  older poet to learn from (who teaches them two songs) and someone rich enough to feed one. A people
  has room for about one poet to every fifty grown-ups.
- **What is sung.** Only what the chronicle tells of, for sixty years after it happened: battles (rank 2
  and up, one deed for each side, the leader named in the line or the chief of the day as its hero),
  feuds, and reigns of fifteen years, or of five with five battles fought (nicknames play no part). A poet
  makes a song at most every three years, of a deed of their own people, never of themselves, and a kept
  poet three times as often of their keeper's own line.
- **Oral memory.** A song lives only while someone knows it. Poets of a people learn one another's
  songs (35% a year each, as many as `3 + 8 × gift` fit), and one nobody keeps goes about among the next
  peoples over a quarter of the years, swapping songs with poets of the same tongue. Where a library or a
  scribe who can write is found, a song sung there is written down (15% a year), and is never lost.
- **What it does.** Wherever a song is sung, a ruler's children and grandchildren gain 0.3 standing a
  year from it; a battle's song sours its people on the old enemy by 0.015 a year (0.03 for a defeat),
  against relations that otherwise heal by 1% a month; a feud's song warms its grudges by 0.04; and a
  people singing another's songs thinks 0.01 a year better of them.
- **Patrons.** A poet with a name is fed by the best bidder among the chief and the ambitious of their
  people who have four years' keep to spare (1 + 0.4 × fame, at most 4, a year), and goes to one worth
  2.5 times more. Keeping one is worth 1.5 standing a year, and a song of one's line 2 more.
- **Satire.** An aggrieved poet under a grasping (ambitious and mean) or cruel (five killed by their hand
  or word) chief, among a people with much to complain of, may mock the chief. Everyone who hears it in the poet's tongue, but the chief's close kin, takes
  0.05 to 0.1 grievance, and the chief keeps 92% of their standing. A chief's own poet never does it, and
  a rival's is bolder. The chief, by meanness and the people's harshness, may let it pass, or have the
  poet beaten, driven out or, where custom is harsh, put to death; a keeper with as much standing may
  refuse to give the poet up.

Measured before the recruitment and memory fixes on two small worlds (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2
--years 200 --tech-pace 4`, seeds 1 and 2): 54 and 18 songs were made, 24 and 7 still remembered at
the end (all of them written down once there were scribes), 30 and 11 forgotten, 18 and 6 carried to
another people's poets; 2 and 3 poets at the end, 0 and 1 at court, 10 and 1 lured away by richer
keepers; 5 chiefs mocked in each world, and for it one poet beaten and two driven out in the first,
one driven out and one put to death in the second. Histories part ways once songs move relations and
standing (981 and 293 alive at the end with it off, 569 and 594 with it on). With `--no-bards` the
report and CSV are byte-identical to before.

## Chronicle

The chronicle and the live view are one page with two tabs, **Map** and **Chronicle**.
Live, a world runs in it; `--chronicle FILE.html` writes the same page with one finished
run in it (with several runs, one file each, named by seed), and then it opens on the
chronicle and has no world to start or run on. Either way it is a single file that needs
nothing else, no network and no server. The Chronicle tab has:

- **the peoples through time**: everyone alive, by tribe, in the colour of the
  founding tribe they descend from, with daughter tribes beside their parents;
- **the land** in any year: who held which parcel, how many they were and who led
  them, on the same inked map as the Map tab (see The map), without what is only
  known of the present. Drag along the chart or the line of years, or let it play;
- **the annals**, in chapters. *Turning points* are what shaped the world: peoples
  who came, were conquered or ended, first inventions, new ages, long reigns. A people
  parting counts only when at least an eighth of everyone alive goes, and one joining
  another only if it once had 200 members. *Tribal affairs* adds the smaller partings,
  successions, raids, feuds and murders, and *everything* adds the rest.
  They can be searched and narrowed to one tribe or one kind of event. A battle is one entry
  that lists its dead, and exiles who died alone are counted per chapter. Any entry can be
  shown on the map: a battle on the parcel where it was fought, anything else on
  the land of the people it is about, in the year it happened;
- the deadliest **feuds**, blow by blow;
- **lives that stood out**, and **every tribe** that ever was with its lifespan.

Every name opens that person's or tribe's own page, and a parcel's page tells who held
it, and when. Texts refer to people and
tribes by id (`{p12}`, `{t3}`), so two people of the same name are never mixed up.

`chronicle::data` gathers it as JSON. The file has it written in (`render`), next to a
`live::view` of the world at the end, so the Map tab can show the last year in
full. A running world hands it over only when someone asks for it (`live_chronicle`): on turning
to the tab, on pausing or stepping there, or on looking back. While the world runs on, the
page says how far the chronicle was written and offers to bring it up to date,
so that nothing moves under a reader. Long annals are put on the page some hundreds of entries at a time. Beside the map they keep to the
turning points, or to tribal affairs once a people is picked. *Everything* tells the rest.

## Live view

`live.sh` compiles the simulation to WebAssembly and puts it in the page `src/live.html`, as
`target/live.html`, that needs no server. The world runs in a worker so that it
never holds up drawing. After each step the page asks for a view of the world as
JSON (`live.rs`), draws the map (`map.js`, see The map) and tells of the peoples
and the annals beside it (`live.html`).

**How the page is put together.** `src/live.html` is the page and `src/map.js` draws its map, put into the slot `/*MAP*/`. There are two more slots:
`/*WASM*/`, which `live.sh` fills with a world to run, and `/*DATA*/null`, which
`chronicle.rs` fills with a finished history; whichever is filled decides what it is. What is hidden in
a finished history is marked `class="live"`. In the script `now` is the latest view and `w` the
one looked at (now, or a year gone by). The map is drawn from `w`, in one place, `drawMap`. There is one map: it moves to whichever tab is open.

The margin has four leaves, Peoples, Society, Annals and Legend. Picking a parcel opens a
fifth. Point at a camp to count the people there. The age shown is that of the largest
people, since two neighbours may live in different ages. The paper follows the light of
the screen until the reader chooses otherwise. The world goes on while a new one is
being laid out, until the reader presses Start or Random.

**Time** runs along the foot of both tabs. The right end of the line of years is the present;
anywhere else looks back, and **Play** then goes through the past at the chosen speed, with its battles, until it
reaches the present, where a living world goes on by itself. Of the past the page knows
whose land it was, how many each people were and who led them, not where they camped, so camps, fields and
roads are drawn only for the present. Years are counted from 1 everywhere on the page.

**The layers** of the map are Terrain, Politics, Faiths, Tongues, Trade & roads and Population. What is on is kept in one object, `layers`, and remembered. Faiths and Tongues wash the land in colours
of their own, one at a time, and Population puts a dot on it for every two people; a key stands under the map.
All three are known only for the present.

**A new world** takes its number, how it starts (foragers, farmers, herders), its size, how
fast things are worked out (½×, 1×, 2×, 4× of `tech_pace`) and whether it is apocalyptic
(`live_start_in`; `live_start_as` is the usual size and pace, calm). The sizes keep parcels
5.3 km across with 2.1 of capacity each: small is 12 to a side, 64 km, 300 and 2 founding
peoples; usual 18, 96 km, 675 and 4; large 24, 128 km, 1200 and 4 (there can be no more than 4).
Half farming or herding is half the founders. Seed 1 for 500 years took 18 s small, 58 s usual and
88 s large on the command line, side by side on a busy 12-core machine, so a large land runs
about one and a half times as slowly as a usual one.
The defaults give the same world as before. The line at the foot gives the command line for
the world.

**Picking** a people, parcel, person or entry in the annals holds for both tabs, and is kept in the address, as are the
world, how it began (`#world=3&herding=4&size=large&research=2&apocalyptic=1`, only what is not usual) and the tab, so the browser's back button works. The map can be walked with the arrow
keys, which read out each parcel. The lists beside the map, the parts of a
people's card and the legend fold away, and stay as they were left.

A warband is drawn as a crimson pennant beside its
captain's camp, gold-tipped when the captain is chief, and a tribe's panel lists
its warbands: who leads each, how many, their cohesion, raids and battles won. A
tribe's panel also has a **Bondage** row: its slaves, the concubines among them,
and the indentured, who work off a debt or a fine (see Bondage). With tongues,
it has a **Speaks** row for the tribe's language family and a **Minority
tongues** row with each other tongue's share of its people (see Tongues). With mining on, each deposit is marked on its parcel: a small stone (a cluster of
crystals for salt) while untouched, the mouth of a pit with a pick once opened,
crossed out in red when worked out. Pointing at it or picking the parcel tells what it is,
how much of its reserves is left, its depth and how many dig there, free and
bound. A tribe's card tells of its opened mines, its stock of ore and salt, its sets
of metal tools and the metal weapons its people hold (unless `--no-steel`), and
the annals of mines opened, run dry and fallen in (see Mining, metallurgy and salt). A
view only reads the world. A tribe's "Know how to" lists
what at least a fifth of its adults know, and any learned craft that at least
one adult knows. With `--no-horses` the horse crafts are not listed, and with
`--no-hierarchy` the hierarchy custom is left out. The annals also tell of noble
houses founded and ended, commoners' fights with nobles, chiefs levelled by their
equals and people finding refuge among them. Raids, fights over land and
conquests are chronicled with where the attackers set out from and where they
fell (`Battle`), so the page can show them.

For outcasts and worlds without ages (`--no-tech-eras`), a camp is drawn as tents, or houses where most live off fields, a village as houses
round a green, a town as close houses round a hall with a tower. Up to 48 people
each house or tent is about four; larger places are drawn with fewer, and in a town
only as many as can be told apart. Walls are a ring of stakes, joined by a rail from
50% in a village or town, and round a town of stone with towers past 110% of a
palisade, double from 250%; peoples in the Stone Age or Neolithic still draw stone
walls round towns at 110% or more. A well with teal water marks drains, from 25%,
brighter from 75%. A tribe's card has a **Settlements** row.

With politics shown, the land of a people that pays tribute is washed in the colour of whoever
stands at the head of its chain (`atlas.overlord`), at about two thirds of the strength, so
that a realm reads as one block. Its border is dotted all round, where that of a people that pays nobody is a line. Between peoples who are still in the Stone Age or the Neolithic there is no line at all, only one colour running into the next: villagers know whose fields are whose, but nobody walks the bounds. Nor is the whole of their hunting range coloured, only their fields and the parcels round their houses. Pointing at a parcel still says who ranges over it. A chain that comes round on itself is headed by the largest in the
ring, and an overlord without land still lends its colour. Camps, names and lists keep each
people's own colour. Pointing at a parcel and a people's card say whom it pays. Past years keep no
tribute, so they are drawn plain.
Each gang (see Bosses) is listed with its boss, its people, those who pay it and
the last theft it was sent on (`Job`). Only the last is kept, so when time runs fast the page shows some
thefts, not all.

A tribe's panel also shows whether it is a chiefdom and how much it has put by,
its smiths, fighters and scribes, how complete its records are, how many plots are
held with and without a title (see Writing and property), and how unequally food
is held among its adults.

A monument is drawn as standing stones in a corner of its parcel, faded while
it is being built or has fallen into disrepair, and gold-capped when whole (one
less than 5% standing isn't drawn). A sacred grove is a broken green ring with
trees. A tribe's panel counts its priests among its specialists, says what its
faith forbids and teaches (**Faith**), and how many monuments of that faith stand
on its land, finished or not (**Monuments**). The annals, here and in the
chronicle, also tell of groves set aside, monuments raised, and schisms, with
what the new faith forbids and the custom it quarrelled over.

A brown path is worn by people carrying goods: dashed for a track, solid between two
lines for a road, pale with stones across it when paved. Where three would run side
by side the least worn is left out, so that they read as ways and not as a web. A striped awning beside a camp is a market, and a dark
hooded tent low on the left of a parcel a bandit hideout. When travellers are
stopped, crossed blades in a red ring mark a fight and a brown coin a toll (not
when playing at the fastest speed). The **Bandits** panel, which can be folded
away, lists each band with its leader, where it hides, its size, whether a boss
shelters it, and its ambushes, tolls and food taken. Clicking one picks it out on
the map and shows the annals of its leader. A tribe's card has a **Vices** row (gaming
houses and people who sell their company), **Held for ransom**, **Taverns** with what people owe
their keepers, **Tolls** in a year, a **Trade** row
(markets, and parcels with a road or track) and, for bandits, a **Hideout** row.
A parcel's description says if a road or track crosses it, whether it holds a
market or bandits, and how often loads passed through that month.

Small marks above a camp show which guilds have their master there: a gold
diamond with scales for a merchant house, a grey square with an anvil for a
craft guild, and a cream scroll for an order of scribes. The **Guilds & houses**
panel, which can be folded away, lists each with its master, tribe, parcel,
members, chest and deeds; clicking one picks out its tribe and parcel. A tribe's
card has a **Guilds** row, with all the coin it holds, and a parcel's description
names the guilds seated there and the prices at its market.

### The map

`map.js` draws the map of both pages as one hand-inked sheet, on a canvas and without
fonts, pictures or scripts from anywhere else. `atlas(ctx, view, options)` draws one
frame of a view and says whether it wants another; what the options are, and the
helpers for sizing, dragging and the colours of a layer, is told at its top. A view may
lack anything but `side`, `owner` and `tribes`, which is how the chronicle uses it.

- **Outlines.** The sides between parcels that differ (land and sea, one people and the
  next) are joined into lines from one meeting of three to the next, eased from their
  zigzag and bent by noise. Both sides of a line share it, so there are no gaps.
  Borders reach out past the shore, and the sea is laid over them.
- **Wobble** comes from the place it is at, never from chance, so nothing shimmers from
  one frame to the next and a world always looks the same.
- **Rivers** follow the sides of parcels up from the mouth; every stretch knows how much
  river is above it, and is that much wider.
- **Relief** is a wash worked out from a height for each kind of ground, lit from the
  north-west, under peaks, humps, dunes and trees in ink. Woods stand on a lattice of
  their own that runs on across parcels.
- **Layers** (`atlas.LAYERS`) can be shown or left out: the ground, politics (borders,
  the peoples' colours deepening towards them, tributaries in a faint shade of their overlord's, and seats of rulers), faiths (a
  wash), tongues (hatching), trade and roads (with markets, bridges and ships) and
  population (a glow, and a dot for every two people). A tribe's `faith` in the view is
  `[id, who first held it]`. With many gods it also has `gods`, all of them as `[[id, share], ...]`, the
  most worshipped first, and the view has `faiths`, every faith there ever was: `id`, `name` (with other names after mergers), `god` or null, `tribe` (who first
  held it), `founded` and `merged` (months), `from` (what it broke with), `now` (what it was merged into, in the end), `also` (`[[id, tribe], ...]`, the
  faiths that went into it and who knows it by that name), `jealous`, `taboo`, `known` (for rain, health, births and wars, in parts of one) and `first_of`
  (how many hold it first). In the chronicle's data the same `faiths` come at the end, and each of `lives` ends with that person's gods in
  the same shape as a people's. With priests from over the sea a faith also has its `land` (the realm, or null), each of `lives` ends with
  `[realm, month they came, how it ended or null]` for such a priest and null for others, and the view has `missionaries`, `[[id, people, parcel or null], ...]`, those at it now.
  With pantheons a faith has `roles` (what its god is for, the first one first), `she` and `kin` (`[[id, "wife"], ...]`, what each of those is to it), and a people has `pantheon`,
  `[[id, its own name for the god, share, whom it is from or null, month since when], ...]`, the gods nobody is given to at a share of 0, and `feasts`, `[[id, what, month], ...]`, its yearly feasts in calendar order (month 1 to 12). The page stripes the faiths wash with a second god's colour where its share is a quarter or more, gives each god a colour as
  it is founded and keeps it, lists a picked people's gods with their shares, feasts, marks and history (folding those under 0.5% into one compact `also known:` line), keys every god shown by how many peoples hold it first, and
  names the gods of anyone who had several. Names show with politics, faiths or tongues.
- **Names** go on ribbons on the largest piece of a people's land that is in view, off
  its houses where that can be, and never over each other: one that fits nowhere is left
  out until the map is seen from closer by, the one picked out last of all.
- **Settlements by age.** Camps, villages and towns take their look from their people's
  `era`: hide tents, lean-tos and a hearth ring in the Stone Age; thatched round huts,
  a village green and a timber palisade in the Neolithic; flat-roofed mudbrick houses, an
  ochre plaza and a low adobe wall in the Copper Age; terraced mudbrick, bastion towers
  and a stepped temple platform in the Bronze Age; and dense tiled stone blocks, stone
  curtain walls and a crenellated gatehouse in the Iron Age. Outcasts and worlds run
  with `--no-tech-eras` (where `era` is null) fall back to the classic tent, house, hall
  and wall drawings. In every age a weak wall (under 50%, or round a camp) stays a ring
  of stakes, and Stone Age or Neolithic towns at 110% or more still draw stone walls.
  The era is part of the stamp key, so settlements redraw when a
  people moves into a new age.
- **Size.** Symbols keep to a size that can be read: on a small screen they are larger
  than their parcel's share and trees are fewer, and closer by they grow more slowly than
  the land, which makes room. When a parcel is less than about 17 pixels across, untouched
  deposits wait until the map is zoomed, and below 15 the signs of guilds and nobles too.
- **Speed.** The ground, the ground in this season, the colours over it, and all that
  changes only from month to month are four sheets, each kept until something on it
  changes. A frame puts down the last of them and draws camps, ships, names and fights,
  which are stamps kept for as long as they look the same. While the map is moved the
  sheets slide along, and are inked anew once it lies still.

**The same seed gives the same world** in the browser and on the command line, to
the last bit. That takes two things (see `maths.rs`): `exp`, `powf`, `ln` and
`sin` come from one library, because each system's own rounds differently, and
places in a list are drawn as 64-bit numbers, because `usize` is 32 bits wide in a
browser. Clippy refuses the usual functions. Both sides show a fingerprint of the
world to compare. The toolbar offers **Foragers**, **Half farming**, **All
farming**, **Half herding**, **All herding** and **Farmers and herders** as founding
tribes (`--farming-tribes` and `--pastoral-tribes`), and the age they come from (`--start-age`); all other settings are the usual ones. It starts on
Foragers, so World 7 still matches `--seed 7`.

In Chromium it runs about 30% slower than on the command line.

## People by work and standing

`demography` counts the living, born people and nothing else: it draws no random numbers and changes no state, so it needs no switch and worlds run as before. It is told at the end of the report, in seven columns at the end of each CSV row and in a fold of the live view. The report and the CSV tell of it only where there is rank or bondage (`hierarchy` or `bondage`).

Everyone has one standing, the first that fits: slave, bound (indentured, held for a fine, or a captive not yet free), noble (of a living noble house), commoner. Children are counted by standing only. Every grown person has one kind of work, the first of: ruler, governor, priest, scribe, smith, fighter, merchant (merchant house or slavers' guild), innkeeper (keeps an open tavern), miner (went down this month), house slave, outcast, herder (their household's way of life is herding), living off rents (their household has more from its tenants than from its own fields), farmer (they or a spouse have fields, or for the bound who are put to work, their holder's household has), craftsperson (craft guild), in a warband, hired servant, gang (in a crew), forager (the rest). So the last few are what people do who have no land, and a farmer who fights, makes things or serves for some of the year is a farmer; a line under the table says how many do. A grown child without fields of their own counts as landless even if they live in a farming household.

The CSV adds `slaves_share`, `bound_share`, `nobles_share`, `commoners_share` (of everyone living) and `foragers`, `craftspeople`, `traders` (grown people). Farmers, fighters, priests, scribes and smiths had columns already, counted their own way: `farmers` there is the share of adults working fields, and `fighters` counts only those who live by fighting.

## How people lived and died, and for whom they worked

Five systems that make the count above look more like that of an early state. Each has a switch, and with all five off worlds run as before.

**Lifetimes** (`lifetimes`, `--no-lifetimes`). Counted over the second half of 110 years, babies died at 2–4% in their first year, and those from 15 to 45 at 4–6% *a year*, most of them by violence; women who reached 45 had had nine to eleven children, so three of every five people were children. Now porridge weans a child less early (`PORRIDGE` .2), fewer months bring one (`TAKES` .75), and women have their last by 44. Small children die of what small children die of (`CRADLE`, on a stream of its own), a third as often where a people has plenty of room as where it is crowded (`ROOMY`, `CROWDED`). With as many deaths everywhere early farmers had grown half as fast. A blow, a lost battle or a month alone in the wild kills about a third as often as before (`MORTAL`), and the danger of old age doubles more slowly.

**The unfree** (`unfree`, `--no-unfree`). The married can be held for a debt too, but not a mother with a baby or whoever is left with the household. What a debtor's work takes off the debt is what is left after their keep (`COUNTS` .28), and the debt grows at 2% a month. Where custom leans to slavery (`slaving >= 0.35`), whoever still owes a debt or penal fine after 30 months (`FOR_GOOD`) is owned for good (only debt conversions increment `owned_for_debt`). Peoples with `slaving >= 0.35` bring home more captives (up to 24 with the provisioned rules, depending on party size and local slaving, up to age 42 and half women in raids, and up to a third of beaten defenders clamped to `3..=10` in fights for land); at `slaving >= 0.45` they stop sparing co-religionists in war; at `slaving >= 0.55` starving self-sales go straight into slavery (otherwise a debt of 4.0). `unfree` also raises the household buyer cap before greatness (`MOST_HELD_UNFREE` 14), slows manumission (`0.008`, or `0.015` for devout brethren), lets slaveholders (`+0.35`) and ranked nobles/landowners (`+0.15`) push hereditary bondage up while the bound (`-0.25`) and generous egalitarians (`-0.20`) oppose it, and scales up slaver guilds (`LAWFUL` 0.30, `OUTLAWED` 0.22, `FOUND` 0.08, `STOCK` 14, `HUNT` 0.14, `HIRED` 6, `CAUGHT` 5, `SELLS` 0.55). The bound run half as readily (`RUNS` .5) and rise less than half as often (`RISES` .45).

Measured on two small 400-year worlds (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2 --tech-pace 2`):

| Seed | End pop (tribes) | End slaves (%) | Peak slaves (%) | `hereditary` / `slaving` | War / debt-owned / born bound | Slaver guilds (hunts, caught, sold) | Revolts (won / freed tribes) | Most owned |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 4,278 (12) | 971 (22.7%) | 1,136 (28.0%) | 0.840 / 0.67 | 2,903 / 369 / 6,158 | 105 (853, 1,726, 1,135) | 54 (14 / 8) | 159 |
| 2 | 2,321 (4) | 129 (5.6%) | 132 (8.7%) | 0.242 / 0.60 | 137 / 551 / 82 | 0 (0, 0, 0) | 12 (3 / 1) | 48 |

**Tenants** (`tenants`, `--no-tenants`). Whoever has to sell land in a bad year can sell to a lord and stay on it, for a third of each harvest. Lords let land their household needn't plough to people without any, and leave the plough alone themselves as rents come in. Rents and tenancies are inherited. "Lords" are chiefs, nobles and heads of rich houses.

**Gentry** (`gentry`, `--no-gentry`). Among peoples with a chiefdom, from copper on, unless all are held to be equal: birth counts for a governor's post and for more in the choice of a ruler, and a commoner who holds either comes to be held for noble, within some 18 months on average. A noble who has neither land or rents of 8 plots, nor 20 food put by, nor a warband or office, and nobody close who does, sinks among the free folk (one in four a year).

**Levies** (`levies`, `--no-levies`). Peoples with fields are three times as ready to set out between harvest and sowing as at any other time, for the same number of wars over a year. Farmers who marched are gone one month for a raid, two for land, four for a conquest and as long as a siege lasts. Their household has 15% of their work meanwhile, and they can't defend it.

One larger world (`--grid 8 --across 42 --capacity 135 --tribes 4 --start-age iron --tech-pace 2 --seed 17`, 110 years), with all five off and on, measured before manors and before births and small children's deaths were eased (`TAKES`, `ROOMY`). One seed, so the smaller differences may be chance:

| | off | on |
|---|---|---|
| Children among the living (under 16) | 66% | 54% |
| Children of women who reached 45 | 10.9 | 7.5 |
| Babies who die in a year; people of 15–30 | 4.9%; 6.5% | 20.1%; 2.4% |
| Slaves; bound, of everyone | 2.7%; 0.3% | 6.0%; 2.9% |
| Farmers among the grown | 79% | 87% |
| Farmers on a lord's land; out with a host | none; none | 38%; 10% |
| Rulers and governors who were noble | 3 of 10 | 6 of 9 |

In three small worlds, slaves were next to none, 6% and 19% of the people after a century: it hangs on custom and on neighbours to raid. Grown nobles were 1.3–4%. Most of them still have fields as well as rents, since land is plentiful and few are without any. Of 22 marches in the larger world 15 set out between harvest and sowing. Life expectancy at birth didn't change (16.7 years): more babies die, and fewer grown people.

### Manors

With gentry alone a full storehouse made a noble, so most nobles walked behind a plough of their own. Land was plentiful, and few needed to rent any. With `manors` (`--no-manors`) a noble is somebody others work for:

- **Dues.** From the Bronze Age a ruler gives nobles, up to four at a time, families whose dues are theirs from then on: 15% of each harvest (`DUES`), while the ruler gets half of what they used to from them. At most three families in ten are given away. Kin, officers, captains and the loyal come first. A new ruler of another house may take them back, and the house holds it against them.
- **What a household lives on** is kept count of for a year: what others brought (rents, dues, what followers give), what those it holds grew, and what it grew itself. Whoever counts on the first sows that much less. A noble who grows most of it with their own hands isn't looked up to as much (`PLOUGHS`).
- **Room for so many.** A house has room for one grown noble to every 60 months of food a year from others (`LIVING`), those nearest its head first. Rulers, governors and captains and their spouses don't count towards it. Of the rest half are nobles no longer each year, once the house is three years old. Those with means feed members of the house who have little, who then sow less themselves.
- **One heir.** Dues go to the eldest child who is grown and noble, a widow or widower, or the head of the house.

Two larger worlds (the one above and seed 18, 110 years), off and on, counted at the end and added up:

| | off | on |
|---|---|---|
| Grown nobles among the grown | 137 of 3,402 (4.0%) | 69 of 2,803 (2.5%) |
| Nobles who live by their own plough | 75 of 137 (55%) | 13 of 69 (19%) |

Eleven and fourteen nobles had dues then, from 104 and 86 families. In the count above, those who live more off others than off their own work are "living off rents", commoners with slaves or tenants among them. There were about as many people with it as without. Small peoples have more nobles for their size, since each has a ruler.

### The seat's wealth and the ruler's

A house was rich while one of its own ruled and had nothing the year after, since all a ruler had went with the seat. `privy` (`--no-privy`, needs `hierarchy`) tells the two apart.

Where hearths keep their own food, a new chief takes the key to the common granary where they live.
Only coin waits in an empty seat. The food stays in camp, and the count of what passed counts a
granary heap only when it actually belonged to the old ruler's seat (or wasn't already held by the
new chief at the same camp). If a new chief lives in a different camp from the deposed ruler, the
ex-chief keeps the old camp's granary key (and can skim it again like any other keeper). For
conquest, the count takes the fallen seat's share before the heaps are put together. The family
keeps its hearth. There is room in the bins for only a month or two. The chief puts by the same
share as below from what is left after meals, in place of a keeper's taking. Where there is theft
at court, the missing food is counted apart from ordinary court thieves and can come to light in
the accounts (drawing on `vice_rng`). People mind it again when they learn how much went missing.
Nobody tries a chief in their own court.

In one small world (seed 1, 6×6, 32 km across, capacity 75, two farming tribes, tech pace 4,
120 years), 3,308 food went with the key in 33 changes of ruler. Rulers put by 2,733 food
and bought beasts with 402 food on them. Before the key counted, 16 changes carried no food
and rulers put none by. No coin passed either way. The two histories part early, and the same
heap can pass more than once.

Where whole followings eat from one store, the ruler has more to leave behind.

- **The seat's.** The food in a ruler's store, and the coin that came to them since they sat down, stay behind when a reign ends. A ruler who lives keeps as much food as goes to those who still follow them. It waits for the next ruler, spoiling like anybody's, for a year at most (`WAITS`). Then people share it out, as they do at once if they give up having a ruler or move in with others. Conquerors take it. For as long as it waits it counts as food the people have put by, so a chiefdom with just enough doesn't fall apart over a succession. It goes to the seat before a dead ruler's creditors are paid (`life::handle_deaths`): they have only what was the ruler's own to go by.
- **Their own.** Their granary, their herds and the coin they came with are theirs, and go to their kin. Of what the seat has beyond six months of food for its people, rulers put 2% by each month (`PUTS_BY`), more or less by how generous and loyal they are: half for themselves, half for whoever has least of their house, as grain, coin and beasts bought off others. Everybody else holds it against them, the hungry most (`SOURS`), and the more the more it comes to for each grown person: a tenth of a month's food is half as bad as it gets (`MINDED`). What rulers give themselves doesn't count as others providing for them.
- **Thrown out.** A new ruler who is neither kin to the last nor chosen by custom takes up to three quarters of their grain and coin, by how ambitious and generous they are, and half that share from their house. A seat that passes on in peace costs nothing.
- **A name lasts longer.** A ruler of common birth is only taken for a noble after five years in the seat, or with a noble's living. Governors and captains of warbands need the living: with `manors` alone the post itself was enough. The head of a house gives up the name last: not while they have a quarter of a living or two years of food, and less readily the older the house (`HEAD`, `HEARD`).

The same two larger worlds as above, off and on, added up. Food is in months for one person, and a house that is gone counts as having nothing: first the house in the middle, then the average, which is that of a few rich ones. Income is what others brought in or grew for a house, on average over the last two years, without what rulers gave themselves:

| | off | on |
|---|---|---|
| Food of a house in its last year of rule, in the middle | 2,475 | 3,125 |
| 1, 5, 10 and 20 years later | 0, 0, 0, 0 | 42, 23, 22, 0 |
| Food in its last year of rule, average | 4,559 | 7,464 |
| 1, 5, 10 and 20 years later | 360, 521, 557, 599 | 700, 1,284, 310, 987 |
| Income in its last year of rule | 222 | 497 |
| 1, 5, 10 and 20 years later | 62, 48, 52, 40 | 225, 241, 162, 145 |
| Houses still there 20 years later | 19 of 75 (25%) | 42 of 57 (74%) |
| Houses founded; years half of them last | 165; 20 | 84; 53 |
| Houses that never had the seat | 37 of 165 | 7 of 84 |
| The same of those with four grown nobles at some time | 6 of 29 | 4 of 38 |
| Grown nobles among the grown | 69 of 2,803 (2.5%) | 81 of 3,308 (2.4%) |
| Nobles who don't farm | 56 of 69 (81%) | 66 of 81 (81%) |

So houses outlive their reigns and go on living off others, but losing the seat still takes nearly all the food they had, and the house in the middle has next to none from then on. Great houses that never ruled are no more common than before. Seizures were small, 4,600 food in 90 of them, for there is little in most granaries to take. Two worlds are few, and the later years rest on the fewest houses.

In ten small worlds from the Stone Age (seeds 1 to 10) there were 246 people after a century with it and 275 without, five with more and five with fewer. One went from 507 to 111 and another from 266 to 456, so that is within what chance does. No chiefdom fell apart in them with it and one did without, and peoples had no ruler in 10,027 months against 9,986, about 31% and 36% of the time.

### Estates of a house's own

Dues are the ruler's to give and take back, and what is in the seat's store stays with the seat, so a house had little left once somebody else ruled. `demesne` (`--no-house-estates`, needs `hierarchy` and `tenants`) lets a house buy land of its own. It draws nothing at random.

- **Buying.** Before sowing, a grown noble who heads a household and has food beyond a year for all they feed, or coin, buys plots held by title from commoners within reach. The seller stays on and gives a third of every harvest, as with land sold in a bad year (`tenants`). A family asks one and a half times what the rent is worth to it: a year's rent over what a year of waiting costs them, the going rate of interest by how impatient they are, and more when they are hungry (`OWN`, `HUNGRY`). A buyer pays up to the rent over what else their wealth could earn: the going rate for the part of it that is coin, next to nothing for food that would rot (`ROTS`). Between 2 and 30 years of rent (`YEARS`). Buyers of one house count the new rents together. In each tribe a house buys at most four plots a year from commoners, and only until rents and dues would keep all its grown members (`manors::LIVING`); a household sells at most two.
- **Selling.** A noble lord who is hungry or owes six months of what their household eats sells up to two plots a year that others work for them, to the family that works them if it can pay, or else to someone of another house. While pressed, a lord does not buy.
- **Seized.** A ruler thrown out by a stranger gives up the same share of the land others work for them as of their grain and coin, and their house half that share (`privy::seize`).

The report line also follows each house: when one of it held the seat, what it had when it lost it, and what it had 20 years later, if it was still there and had not sat there again. A house is great if what others brought in for it reached two livings in a year.

Before the changes to shared rents, distressed buyers and payment checks, two small Iron Age worlds (6×6, 32 km, capacity 75, two farming tribes, tech pace 4, 120 years, seeds 1 and 2) gave these figures with the bookkeeping alone and with the estates:

| | off | on |
|---|---|---|
| Plots bought by houses, for food and coin | 0 | 38 for 4,107; 57 for 12,220 |
| Plots seized from rulers thrown out and their houses | 0 | 56; 17 |
| Great houses, those that never held the seat | 13, 4; 20, 8 | 12, 1; 20, 5 |
| Houses that lost the seat: back on it within 20 years, gone, still there | 5, 3, 2; 16, 3, 7 | 4, 5, 2; 6, 5, 10 |
| Median food and coin of those still there, then and 20 years on | 544 → 285; 125 → 2 | 17 → 34; 135 → 63 |
| Median plots and families working for them, then and 20 years on | 16 → 9; 6 → 0 | 7 → 3; 12 → 0 |
| Median income from others, then and 20 years on | 276 → 241; 45 → 0 | 11 → 60; 94 → 0 |

Houses do buy, but slowly: one whose dues already keep its members wants no more, only land held by title is sold, and a buyer whose wealth is mostly coin will pay no more years of rent than a patient family asks. The histories part early, and the twenty-year counts rest on two to ten houses, so these runs can't tell whether houses are better off for it. The 1,000-year world of the issue is beyond the measuring budget of one change.

### Latifundia

Most who live off rents leave the plough alone and want land only until it keeps the house (see the section above). `latifundia` (`--no-latifundia`, needs `demesne`) gives the great another use for it. Its only draw, on `latifundia_rng`, is whether a ruler sets about land and debts.

- **Estates.** A household head who is lordly (`tenants::lordly`), holds bound workers, and is more ambitious and less generous than the average grown person of their people puts the bound to all the land they can tend (`MAX_FIELD_TIME` over the labour a plot takes), not only the 1.5 plots each that feed them (`bondage::SURPLUS_PLOTS`). Short of land, they buy it: in a distress sale (`writing::land_market`) or from a house's purchases (`demesne`) the seller isn't kept on for a third but goes, and a house keeps buying past what keeps it, up to three times as many plots a year, while its bound are short of land. Before sowing such a lord turns tenants off up to four plots a year for the bound, and lets to the landless only what the bound can't tend (`tenants::take_on`).
- **The displaced.** A household left with no field is followed for ten years to the first thing that becomes of it: land of its own again, a lord's land, bondage, service in a great house, outcasts and bandits, or death. A tenant turned off holds it against the lord (`violence::Cause::Dispossessed`). The report also counts the free grown men of farming peoples who have land of their own, the men a levy of farmers is made of.
- **Land and debts.** The poor are free grown people with no estate who have no land or owe half a year of what their household eats; the landed have land worked by tenants, or more than six plots for the head of their household and each spouse. In a vote (`politics::vote`) the poor add up to 20 to the appeal of a candidate who has no estate, by how generous they are, and take 20 from one who has; the landed the other way round. When it comes to blows (`civil::own_mind`) the same pull, at 0.3, moves people to the side of whoever stands for them.
- **Reform.** Once a year before sowing, in their first three years on the seat, a ruler with no estate, among a people of whom at least 30% of free households and four of them are poor, sets about it with a chance of half their generosity. The poor's debts are struck off (on the network's books, household food loans, tabs and neighbours' notes, leaving bank and merchant house debts alone), those bound for one go free, tenants have the land they work for their own, and the great give up what they own past six plots for the head and each spouse, three plots to each family without land in reach. Whoever loses by it grieves and bears the ruler a grudge, by what they lost against what they eat; the ruler gains in name and the poor let go of half their grievance. The report follows what became of each such ruler.

In two small Iron Age worlds (6×6, 32 km, capacity 75, two farming tribes, tech pace 4, 120 years, seeds 1 and 2):

| | off | on |
|---|---|---|
| Plots bought by houses | 94; 106 | 562; 64 |
| Plots bought that the bound worked, and taken back from tenants for them | – | 520 and 61; 15 and 20 |
| Families left without land, and of them with land of their own again | – | 151, 106; 6, 5 |
| Tenant households and the plots they work at the end | 122, 177; 52, 84 | 198, 380; 120, 203 |
| Bound for debt | 390; 239 | 806; 358 |
| Recruits to bandits for want of land | 2; 0 | 5; 0 |
| Free grown men of farming peoples with land of their own | 546 of 702 (78%); 462 of 488 (95%) | 598 of 981 (61%); 632 of 699 (90%) |
| Reforms, and what became of those who made them | – | 3, one put out and two still ruling; 0 |
| Civil wars | 14; 10 | 3; 5 |
| People alive at the end | 3,597; 2,808 | 4,703; 3,366 |

In the first world grasping houses with slaves bought six times as much land and worked nearly all of it with the bound. Of the 151 families left without land, 106 cleared new ground of their own, mostly the same sowing, 31 went onto a lord's land, 8 into service, 1 into bondage and 1 to the bandits; one was still without land at the end. Fewer free men had land of their own (61% against 78%), more worked a lord's, and twice as many were bound for debt. Three rulers struck off 410 months of food owed, freed 37 bound for it and gave away 19 plots; 48 people lost by it, and one of the three was put out of the seat. In the second world few lords were grasping and held slaves at once, and little changed. The histories part early, so one world can't say how much of the first one's difference is the estates. These small islands are not full after 120 years, so whoever is turned off can nearly always clear new ground, and the crisis the issue describes, with all the land taken, isn't reached in these runs. Citizenship tiers, grain doles and hired field hands are not part of it yet.

## Performance

Sims live in one `Vec` and are referenced by index, so parent, partner and child
lookups are O(1). Each run is deterministic for its seed, and `--runs` executes
runs in parallel. With the defaults (capacity 300, an 8×8 grid), 50 runs per
election method for 500 years take a few seconds. A 3,000-capacity world on a
16×16 grid for 2,000 years (about 3,300 alive in ~150 small tribes) takes about 50 seconds.

Most stages ask something about everybody of everybody, so the cost of a month used to
grow with the square of a tribe. What keeps that down, without changing any world:

- **What is worked out once for a stage.** Who follows whom (`social::Ranks`,
  `social::Clients`), who would stand by a boss (`turf::Known`), what buyers have and want
  (`trade::Glance`), what the land offers the camps (`camp::Country`), what herds go by
  (`herds::Grazing`) and who holds whom (`bondage::Holdings`) are drawn up by the stage
  that asks, or as the month begins, and handed down.
- **What is kept until something changes.** People, tribes, land, crews and warbands sit in
  `Watched`, which counts every `&mut` anyone takes. `kept` holds what each tribe amounts to
  in a war, its main camp, stores and hunger, its season, markets, sails and coinage, and
  drops it as soon as the count moves. So nobody has to remember to clear anything. With
  debug assertions, as in `cargo test`, every kept value is worked out again when it is
  used and compared, so one that went stale stops the run.
- **The cheap question first**, where neither draws random numbers, and the dear one only
  for whoever is left.

Keeping who eats where, who can spare metal and what suits a whole people saved 9% and 7% of the time in two bronze worlds of 80 years
and 2% in a farming one of 250 (December 2026, small worlds, best of two or three runs).

What is kept must come out the same to the last bit, so sums are still added up in the
same order, and lists that a random draw goes through keep theirs. The fingerprint, the
output and the `--csv` file are the same as the old build's for all 17 worlds compared.

Old and new build in turn on a Ryzen 5 7600, one core each: seconds of processor time (the
better of two runs, with other work going on beside them) and billions of instructions,
which other work doesn't disturb. All but the first with `--farming-tribes 4`:

| People, mean (most) | Switches | Seconds | | Instructions | |
|---|---|---|---|---|---|
| 320 (500) | `--seed 3 --years 300` | 11.6 → 8.8 | 1.3× | 88 → 64 | 1.4× |
| 750 (1,600) | `--seed 2 --years 300` | 28.3 → 18.2 | 1.6× | 211 → 131 | 1.6× |
| 2,600 (3,100) | `--seed 3 --years 60 --capacity 6000 --population 400` | 21.5 → 13.4 | 1.6× | 159 → 80 | 2.0× |
| 3,100 (4,200) | `--seed 3 --years 60 --capacity 9000 --population 600 --grid 24` | 25.2 → 13.7 | 1.8× | 223 → 105 | 2.1× |
| 8,500 (10,500) | `--seed 3 --years 25 --capacity 20000 --population 1500 --grid 24` | 58.7 → 15.2 | 3.9× | 703 → 123 | 5.7× |
| 7,500 (8,300) | the same for 3 years, while tribes are still huge | 32.8 → 2.4 | 13× | 441 → 20 | 22× |

What went was mostly the part that grew with the square of a tribe, so the gain depends on
how big tribes are more than on how many people there are: a crowd that has split into a
hundred tribes gains less than the same crowd in ten. What is left is spread thin. Food, trade
and war take some 15% of a month each, and no single function takes 5%. It waits for memory
more than it used to, which is why seconds fell by less than instructions.

Later (#229): whose hearth someone eats at is kept in `kept` until anything changes, and so is
the hearth of each of a tribe, for `writing::need_among`. Asking what someone has to spare
(`patronage::spare_at_home`) used to work out the hearth of every one of their people, for each
one asked about. Children's hearths go through their kin without making a list of them, and a
camp's chest is put together in one list. On the small 400-year world with seed 1 (2,400 people
in five tribes at the end) a run takes 94 seconds rather than 106, the mean of three run side by side
(1.13×); worlds whose tribes stay small gain a few percent. Rebuilding only what a deal changed in
`trade::restock` was left alone, as a stall goes by too much to patch it to the last bit.

Tried without gain: link-time optimisation across all crates, `panic = "abort"`, putting the
most used fields of `Sim` next to each other, and huge memory pages (2–4%). Months are not
split over threads, because tribes take their turns one after the other and draw from the
same streams; `--runs` is what uses more cores.

### Adventuring bachelors

Polygyny, royal harems, and slave concubinage concentrate wives among high-standing men. Locked-out
unmarried men already join warbands and raid more eagerly; `adventurers` (`--no-adventurers`) lets
them strike out on their own rather than only raiding and returning home:

- **Royal harems.** Sitting kings in polygynous kingdoms (`statecraft::Regime::Kingship`,
  `polygyny >= 0.25`) may take `ROYAL_EXTRA_WIVES` (2) more free wives beyond ordinary standing.
- **Island expeditions.** Between tribes' months (after `warlord_stage`), a landed tribe with at
  least 14 adults, no civil war or active siege, a 4-year cooldown (`COOLDOWN`), and at least 4
  unmarried, childless, free adult men (not chief, priest, or scribe) may rally behind its
  strongest ambitious bachelor (`ambition >= 55`). Warband captains and sworn comrades lead and join
  more readily (`band_bonus`, comrade join rate 0.85), though any tribe can launch one even without
  warbands. Launch probability scales with ambition, the local `marriage_squeeze` (free bachelor
  shortage, polygyny/concubinage concentration, and share of single free men), bachelor pool size,
  ferocity, and levy season. Hosts of 4–18 men (leaving at least 8 adults behind) pick among
  reachable neighbours (including ridden-to and rowed-to targets when mounted or boating): conquering
  a seat outright (`odds >= 0.90`), carving off a border parcel (`odds >= 0.85` against
  `intertribal::local_defence`), or settling open ground via `open_land_near`. Victors found a new
  chiefdom taking a daughter language and inheriting customs, sharing policy, pantheon, calendar, and
  era; conquests call `intertribal::absorb` (taking the fallen seat's land, granaries, survivors,
  and captive wives). Beaten survivors scatter into an outcast band 55% of the time (when `outcasts`
  is on), camped off the enemy's main camp.
- **Over the sea.** On the coast, poor marriage prospects feed `offmap::itch` as `Why::Fortune`
  for unmarried, childless free men at least 2 years past adulthood, weighted by `marriage_squeeze`,
  years waited, low standing, and landlessness. Descendants of fortune-seekers treat the departure
  as bitter, making them likelier to return as raiders.

The feature's own launch, joining, defender-turnout, and scatter rolls draw from
`World::adventurers_rng`, while shared war code keeps `world.rng` and `bondage_rng`. With
`--no-adventurers`, it makes zero draws, adds zero royal extra wives, gives zero `Why::Fortune`
weight, and keeps fingerprint, report, and CSV byte-identical. The report adds an `Adventurers:`
line and the CSV adds `adventurer_bands`, `adventurer_realms`, `adventurer_conquests`, and
`bachelors_sailed` (counting Fortune-motivated heads across all departing parties).

Three small 250-year worlds (`--grid 6 --across 32 --capacity 75 --tribes 2 --farming-tribes 2
--tech-pace 4`), `--no-adventurers` → default on:

| Seed | Pop | Tribes | Conquests (all) | Expeditions | Settled / Parcel / Conquered | Failed (scattered) | Sailed for fortune | Unmarried men (end) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 3,471 → 3,273 | 12 → 13 | 1 → 5 | 7 | 0 / 0 / 4 | 3 (2) | 0 | 13.5% → 19.4% |
| 2 | 630 → 765 | 5 → 3 | 1 → 1 | 1 | 1 / 0 / 0 | 0 (0) | 0 | 19.6% → 10.6% |
| 3 | 1,192 → 1,057 | 3 → 2 | 2 → 4 | 3 | 0 / 0 / 3 | 0 (0) | 0 | 6.9% → 12.1% |

Across these three short runs, 11 expeditions launched (7 seat conquests, 1 open-land settlement,
3 failures with 2 scattered into outcasts) without fragmenting the map; no party left specifically
for fortune in these 250-year small worlds (other motives drove 4–12 overseas parties per run),
though the `Why::Fortune` path is verified by unit test.

## Fixes from the December 2026 audit

### The month's dead

`world.kill` marks someone dead, but they stay among their tribe's members until
`life::handle_deaths` buries them, after the food stage. Before, those killed earlier
in their tribe's month (in a crime, a fight or a quarrel at court) or after it the month
before (in a raid, an epidemic or a flood) still foraged, took a share of pooled food and
relief, and ate a month's need, which was lost. Every head count (`World::population`,
the census, crowding, the life table's years lived and the fingerprint) counted them as
living, and the ageing stage aged them, so a child could be born to a mother who had died
of old age earlier in the same pass. Now the dead are left out of all of these, and such a
child dies with its mother (`--no-dead-at-rest` keeps the old way).

### Conception odds

The month's chance of conceiving was rolled on a whole-number die, `1..=100`, against
`chance × 100` with `>=`, so a 25% chance came true 24% of the time and any chance under
1% never did. It is now a plain draw with that chance (`--no-even-odds` keeps the die).
Births per 1,000 farming women of bearing age go from about 275 to 285 in small and
full-size worlds.

### The last age

`Sim::old_age_risk` is 1 at `ages::MAX`, but a herbalist nearby, a roof and servants each
ease it, down to about 0.6, so the well cared for lived on past it. Now nobody does
(`--no-age-cap`).

With all three off, two small worlds of 400 years and a full-size world of 120 years
are byte-identical to before in fingerprint, report and CSV.

## Fixes from the December 2026 audit: households and wars

- **A spouse held in bondage stays with their holder.** A household leaving for another people
  (emigrating, exiled, sailing off, following a dissenting noble or coming home from a civil war)
  took every spouse along, while an owned child went only with whoever held them. A spouse bound for
  debt went too, and the next settling of books freed them, as their holder had "gone off to another
  people". Now such a spouse stays (`--no-bonds-hold`).
- **No raids during a siege.** Chiefs start no war while their people lay or suffer a siege, but a
  captain could still take a warband raiding, even with men in the siege party. Now they wait too
  (`--no-siege-truce`).
- **Tribute waits for a living chief.** A chief who fell earlier in the month is only struck off at
  the overlord's own month, and tribute went to them in between. Now it waits (`--no-living-lord`).
- **A people keeps the parcel it camps on.** The yearly shift of land could give up the very parcel
  some of the people were camped on. Now it never does (`--no-keep-camp`).

With all four off, two small worlds of 400 years and a full-size world of 120 years are
byte-identical to before in fingerprint, report and CSV.

### Fleets and sieges

- **Only galleys that can row to a town keep its harbour shut.** Whether a besieger's galleys shut a
  harbour was counted with `ships::galleys_for`, which takes galleys that reach the town or any parcel
  next to it, while the fight when those inside row out takes only galleys that reach the town. At
  the edge of a galley's range the harbour stayed shut month after month and a sally always found
  nobody to fight. Now both sides need crews and the same reach to fight or hold the harbour (`--no-one-reach`).
- **Siege annals name the right death.** A siege leader who fell in battle or drowned in a fight at
  sea was said to have "died of the camp fever" or "of a sickness". The same switch restores the old annals.

With `--no-one-reach`, seeds 1 and 7 on small islands over 35 years are
byte-identical to before in fingerprint, report and CSV.

### Estates, armies and schools

- **A lord reckons their estate from their own camp.** `latifundia::tends` asked how many plots a
  lord's bound could work from wherever the people last camped, while every household reckons its
  own plots from where its head camps (`farm::short_of`). Now the lord's camp is used too
  (`--no-lords-camp`).
- **The month's dead keep their leases.** Turning tenants off the land took plots from a tenant who
  died earlier in the month and is not yet struck off. Now only the living are turned out
  (`--no-living-tenants`).
- **A people of 40 can keep an army.** A people needs 40 grown-ups to keep an army, but at one soldier
  to eight grown-ups only 48 could pay the six an army needs at the least. Now a people of 40 or
  more can keep six (`--no-army-floor`).
- **The ruler's army goes to the ruler's wars.** A rival who led a people to war got fewer farmers
  for each soldier of the ruler's army, and took the ruler's soldiers along. Now only the ruler's
  own wars are fought by the army, and a rival's party leaves the soldiers at home (`--no-rulers-army`).
- **One school at a time.** When a school lost its master, the ablest at hand could be taken as the
  new master while still studying at another school. Now someone studying elsewhere is passed over
  (`--no-one-school`).

With all five off, seeds 1 and 7 on small islands over 35 years are byte-identical to before in fingerprint, report and CSV.

## Fixes from the December 2026 review

- **Ditches in the worst droughts** (`--no-irrigated-drought`). How much ditches save was worked out as a
  multiple of what dry ground bears, so where that was nothing (weather under a third of usual) watered
  fields bore nothing either: a crop went from a fair part of a usual one to none at a hair's breadth. Now
  the ditches keep off their share of the drought there as they do in any other bad year.
- **Widows and dead partners** (`--no-living-estates`). The dead stay on the rolls until the month's burials.
  Until then a widow couldn't see to the fields her husband headed, and a merchant house paid the dead a share
  of what a caravan made.
- **Orphans** (`--no-orphans-follow`). Children go where their parents camp; those taken in by somebody else
  stayed where they were. Now they go with whoever took them in.
- **Assemblies of the gone** (`--no-true-standing`). The CSV went on counting the assemblies of peoples that
  had died out. Nothing in the world hung on it.

Whoever is played (see `living`) is no longer blamed for leaving someone ill or hungry who got well or was fed
in the meantime, and a bigger gift than was offered is an answer too. With all four off, bronze starts over 100
years (seeds 1 and 3) and small farming worlds over 300 and 400 (seeds 1 and 2) match the worlds before in
report and CSV.

## Herders on poorer ground

Herding faded as farming spread: by year 120 herds gave about 1.5% of the food in a world of
farming founders, and the mountains and desert stayed empty. Four changes give herders the ground
that farmers can't use well, and keep their herds.

- **Richer grass where crops do poorly** (`--no-marginal-grass`). Pasture on a parcel is multiplied
  by `1 + MARGINAL × (1 − tillage)`, so ground that bears no crops has 2.5 times its usual grass,
  mountains about 2.2 times, desert about 2.1 times and hills about 1.4 times. Plains and riverbanks
  are as before. It is set once on the land when the world is made (`Fertility::enrich`).
- **Herding camps split off** (`--no-herding-camps`). Each month, with a chance of `HERDERS_PART_RATE`,
  a camp where at least half the adults have fields may send off the household that lives most by its herds (a fifth
  of its food or more), with those who would follow it, to unploughed poor ground within a few days'
  march where the whole party’s herds would bring in over `BETTER_GRASS` times as much, allowing for shelter. That can be open ground
  next to the people's land, which the people then take. It has its own random stream.

- **Open range** (`--no-open-range`). On the same poor ground each animal asks `1 + OPEN_RANGE ×
  (1 − tillage)` times fewer hours, as a herd grazes far and wide with nobody minding it at every
  turn: about 2.6 times fewer in the mountains and 1.5 times fewer in the hills. A household camped
  there keeps more animals for its hands, and weighs a month with them as worth that much more next
  to foraging.

- **Breeding stock** (`--no-breeding-stock`). A hungry household eats its herd down no further than
  `BREEDERS` of the herd it wants, and even starving keeps the few a herd starts with.

In the original trials, before counting newly claimed grass and comparing the same party at both camps,
over 300 years with four farming founders (seeds 3, 7 and 11), herd food in the last year rises
from 1.5 to 4% of all food to 4.5 to 6.5%. Households split off 100 to 300 times a run, but on
the hills they mostly farm again, since a month in the fields still feeds more than a month with
the herd, and mountains and desert hold at most 8% of the people. Open range on top of the other two
changes little: herd food at the end is 3 to 7% over seeds 3, 5, 7 and 11. What keeps herds
small is that hungry households eat them: in seed 11, 113,000 goats and sheep were slaughtered
over the run against 6,900 alive at the end, and raiders drove off another 21,600. Sparing the
breeding stock changes little too (herd food 2 to 8% over the same seeds): most of what is
slaughtered is each year's increase, eaten as it comes, and households keep only 2 to 12 goats
and sheep each.

- **Crowded herds** (`--no-crowded-herds`). Herds kept to their starting few: households wanted 70 to 130
  goats but held a median of 2 to 8, camped with dozens of other keepers on four or five parcels. Once the
  grass around a camp was all eaten a herd paid nothing, so its household wanted none and culled it
  month by month down to the few it started with. With the switch, a household culls only toward what the grass feeds, about `n / pressure`:
  on overgrazed ground fewer than it has, and while grass is left over only a share of each year's increase; nobody starts a new
  herd of a kind, horses included, where more than `CROWDED` (0.7) of the pasture is already eaten; the
  horses kept for show or sale shrink with the grass when it runs short; and a household leaving a
  farming camp to herd may take any open ground within a few days' march, not only next to its people's,
  wherever its herds would bring in `BETTER_GRASS_CROWDED` (1.15) times as much.

The breeding stock a hungry household spares is half the herd it would like (`Wishes::herd`), not half of
what the grass could feed, and how much hunger they bear before eating from it goes by the same wish:
otherwise nobody hungry could eat from a small herd on open grass.

With all five off, worlds are byte-identical to before in fingerprint, report and CSV.

Measured with crowded herds on against off, 300 years with four farming founders (seeds 3, 7, 11):
people on the mountains went from 12 to 76, 0 to 203 and 90 to 202, and in the desert from 72 to 134,
0 to 0 and 137 to 484. Herd food in the last year went 4.2 → 3.8%, 3.9 → 3.8% and 8.4 → 6.0%, and
goats and sheep per household 2.6 → 2.7, 4.0 → 3.2 and 10.3 → 9.7. Population at the end moved both
ways (5,065 → 5,244, 6,448 → 5,116, 3,680 → 3,996). From the Bronze Age with two pastoral founders
(100 years, seeds 7 and 11), herding peoples lasted 13 and 28 years instead of 3, and herd food at the
end went 4.5 → 6.0% and 4.0 → 5.2%. What still caps herds in a farming camp is the grass itself:
25 to 55 households keep animals on the four or five parcels around a camp, so each has only 20 to 60
goats' worth of grazing, and herds grow at 0.1 to 1.5% a month at the pressures found there.

## Acts of god

Someone running a world can step into it (`god`, `--acts FILE`). What they do is a list of
commands, each a month, an act and whom or where it falls on, and nothing else reaches into the
state: the list is gone through at the start of `step_month`, between months, and every command
whose month has come is done or refused there. Refused commands are kept with their reason
(`World::god.deeds`), printed on stderr and listed under ACTS OF GOD in the report; one for a
month already gone is refused as it is given. The acts of the first version:

- **drought** and **plenty**, over `all` the land, the land a people holds (`tribe N`), or the
  country within 3 parcels of one (`near X,Y`), for some years. A drought leaves 0.4 of each year's
  weather on those parcels, never less than 0.12 (as nature's do); plenty makes it 1.5 times as
  good, up to 1.8, the best that weather ever brings. It is laid over the year it falls in at
  once, and over each year's weather after `disasters` and `earthworks`, until the new year after
  the years it was sent for. Everything else (harvests, wild food, grass, floods and fires, who
  goes hungry, moves or splits) follows from the weather by itself;
- **strike** someone down (`person N`, or `chief N` for whoever leads that people then): they die
  of `DeathCause::Struck`, which the report lists only once someone has, and a chief's reign ends
  as "was struck down by a god" in the annals; **heal** someone of sickness and wounds;
- **teach** a technique to someone, or to every grown-up of a people who knows what it builds on;
- bring 2 to 200 **strangers** to an open parcel. They are founded as the first peoples were, in
  a tongue of a family nobody living speaks if there is one left, with customs and a faith of
  their own, knowing what at least half the grown-ups on the island know, five months of food for
  each, and as much open land around as the founders took. They have no forebears here: their line
  is foreign (`root_of` past `founders`), like strangers from over the sea.

What makes no sense is refused with the reason: anyone dead, unborn or never numbered, a people
that is gone or never was, a chief's seat that is empty, the well, a technique someone knows or
lacks what it builds on, one this world can't have (`eras::knowable`), land that is held, the sea,
or a parcel off the map. Draws for an act come from `god_rng` (`0x5eed_a0c7`): while strangers are
founded the world's own `rng` is set aside for it, so its own sequence is left where it was. With
no commands nothing is drawn, the report, CSV and fingerprint are those of a world without a god,
and the chronicle lists no kind for acts of god; with any, each act is told there marked as one
(`ChronicleKind::God`), and a drought or plenty ends with how the peoples it fell on fared.

A world is written down (`--save-world`) as the settings it was given on the command line, less
those that only say where its output goes, its seed and its commands, as text; `--load-world` runs
it again, with anything given then going over the file. There is no budget of power: a god may do
anything any month.

Measured on two small worlds (200 years, `--grid 6 --across 32 --capacity 75 --tribes 2
--farming-tribes 2`) given the same ten commands: a 5-year drought over the first people in year
20, its neighbours' chief struck down in year 40 and the next one healed in year 41 (refused:
neither ill nor hurt), pottery taught to the first people in year 60, strangers tried at four parcels in year
80, 3 years of plenty over all the land in year 100, and person 3 struck down in year 110
(refused: long dead).

| | seed 1 | with acts | seed 2 | with acts |
|---|---|---|---|---|
| done, refused | | 4, 6 | | 5, 5 |
| first people before and after the drought | | 50, 31 | | 46, 23 |
| strangers who came, of 20 | | 0 (sea, sea, held, held) | | 20 |
| alive, peoples at the end | 886, 1 | 948, 3 | 824, 5 | 529, 5 |
| starved, in all | 131 | 373 | 54 | 89 |
| run | 29.7 s | 42.6 s | 21.2 s | 24.5 s |

Each world goes its own way from the first act on, so what differs at the end is as much chance
as the acts; the years of plenty left every people they found there larger by 4% to 16%. With no
acts, seeds 1 and 7 on small islands over 35 years match master byte for byte in fingerprint,
report and CSV.

## Ideas not built yet

Tracked as [GitHub issues](https://github.com/emanueln/umarete/issues).

### Years lived by age

The life table counts each month lived, including those of children who die
before the year ends. It leaves life expectancy blank where an age band has
no exposure or the oldest group has no recorded deaths. At a steady 20 deaths
per 1,000 person-years in every band, the test gives 50 years at birth.
