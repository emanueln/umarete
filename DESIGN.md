# Design

The goal: let individual traits (genes) and cultural traits (how a tribe is run)
compete, and run the simulation long and often enough to see which ones win.

All ages are in **months**. A sim is created at conception, born at 9, forages
from 69 (~6 years), and is an adult at 201 (~17). From 40 years, the monthly
chance of dying of old age rises exponentially, more slowly with high
constitution and faster with high fertility. Nobody lives past 90. Mothers can
die in childbirth (about 2%, lower with constitution).

## Genes

Twelve traits:

| Trait | Effect |
| --- | --- |
| `food_skill` | Food gathered per month |
| `attractiveness` | Mate choice; appeal in votes |
| `libido` | Lowers how picky a sim is about partners; the couple's libido raises the chance to conceive |
| `strength` | Hunting (more food); duel damage; combat power. Costs food (metabolism) |
| `dexterity` | Hunting (more food); duel roll bonus; combat power |
| `constitution` | Survives more food debt, ages slower, safer childbirth; duel health and stamina; combat power. Costs food (metabolism) |
| `ambition` | Above 50: can lead and challenge. Drives challenges and kin-first chiefs |
| `generosity` | Patrons share surplus with clients; appeal as a patron and in votes; a generous chief shares by need or equally |
| `loyalty` | Turning out for one's patron and relatives; sticking with a patron; dues to a patron |
| `parental_investment` | Food held back for one's own children; spacing between births |
| `fertility` | Chance to conceive (0.5x to 1.5x), but a faster-ageing body |
| `kin_preference` | Favour relatives as patrons, in votes, in fights and in sharing; kin-first chiefs |

Each trait is controlled by 4 genes with two alleles each (one from each parent).
The trait value is the sum of the alleles, scaled to 0–100. A child gets one
random allele per gene from each parent, and each allele has a small chance to
mutate (`--mutation-rate`).

The Python version gave children the *average* of their parents' genes. That
blending wipes out variation within a few generations, which is why every sim
ended up with identical stats. Mendelian inheritance keeps variation alive.

## Territory and tribes

The biome's `--capacity` is divided into territories. The world starts with one
tribe holding all of it. When a faction splits off, it takes a share of the land
and of the food store in proportion to its numbers. A tribe that dies out has
its land absorbed by the others, in proportion to what they hold. Tribes don't
interact with each other yet.

## A month

For each tribe:

1. **Politics**: succession or bids for leadership if there is no chief,
   challenges if there is one; factions press their grievances or split off;
   some adults reconsider their patron. The chief, if any, picks the food policy.
2. **Food**: everyone forages, the food is shared out by policy, and the hungry starve.
3. **Deaths**: the dead are removed. Unborn children die with their mothers, and
   widowed partners grieve for 6 months.
4. **Reproduction**: partnered, fed, fertile women may conceive.
5. **Mating**: single men approach women they find attractive enough. Each pairing
   is exclusive. A marriage across two factions allies their leaders.
6. **Aging**: everyone ages a month, births happen, and the old may die.
7. **Deaths** again.

## Food

Foraging yields `food_skill / difficulty`, adjusted 0.85x to 1.15x by strength
and dexterity (hunting), where difficulty grows as the tribe's total need
outgrows its territory. Monthly need is base hunger times metabolism, which
ranges from 0.8 to 1.2 with strength and constitution: big, tough bodies cost
food. Children forage partially and infants not at all. Starvation accumulates
as food debt; above 2 to 4 months of food, depending on constitution, the sim dies.

Eating more than you need rebuilds reserves (down to -1). Anything beyond that
first repays your debts to your network, then goes into your **network's mutual
store**, or into the tribe's store if you're in no network. Stores spoil at
`--spoilage` per month.

## Patronage and factions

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
  store along; a leader's death leaves it to the tribe.
- **Prestige** comes from gifts to clients, and under pooled policies from putting
  in more than you take. It fades by 2% a month.
- **Marriage alliances**: a marriage between two factions allies their leaders.
  Allies back each other in bids and challenges. An alliance lasts while both
  are still independent faction leaders.

## Leadership

A tribe **doesn't need a chief**. Without one, food runs on merit and patronage.

**Bids**: when a faction's expected strength reaches 30% of the tribe's, its
leader may bid for general leadership; more ambition and a bigger share make a
bid more likely. Every other faction leader then decides whether to resist:
ambition and grievance push towards resisting, while the bidder's prestige and
the tribe's cohesion push towards accepting. Allies by marriage never resist.

- If nobody resists, the bidder leads **by consent**.
- Otherwise the bidder's coalition fights the **counter-coalition** of every
  resisting faction. The strongest resister duels the bidder, and both sides'
  allies add to their attack rolls. The bidder leads only **by force** of winning.

**Succession**: when a chief dies, the tribe checks whether their network still
holds. If the dead chief's former direct clients and their followings still make
up 30% of the tribe's strength, the network picks a successor by the tribe's
custom (`--election`), and the network passes to them. Otherwise **leadership lapses**.

| Custom | Successor |
| --- | --- |
| `tournament` | Ambitious network members fight a single-elimination bracket |
| `elder` | The oldest ambitious network member |
| `vote` | Network members vote. Clients vote for their nearest standing patron; others weigh attractiveness, generosity, prestige and kinship |
| `hereditary` | The last chief's eldest living adult child, otherwise a tournament |

**Challenges**: each month, a sample of 12 ambitious adults sizes up the chief
and their coalition. The chance to challenge grows with ambition, grievance, and
how strong their side is compared with the chief's; a rebel inside the chief's
own network is held back by loyalty. Physical condition peaks from 17 to 35 and
then declines, so old chiefs are vulnerable.

Both sides rally:
- **Followers** turn out through their patron chains: each client joins if their
  own patron did, with a chance equal to their loyalty.
- **Brotherhood**: a rebel's co-clients may side with them over their patron (at
  half their loyalty), bringing their own followings.
- **Allies by marriage** turn out 70% of the time.
- **Relatives** join by loyalty and kin preference. Sims related to both sides stay out.

Every join chance is scaled 0.5x to 1.5x by the tribe's cohesion. Allies add +1
to their leader's attack rolls per ~150 combat power, and the sitting chief gets
+2 for incumbency. The loser has a 20% chance of dying, and each ally on the losing
side 5%. A winner whose side holds less than 30% of the tribe's strength
**deposes** the chief but can't rule, and the tribe is left leaderless.

**Grievance**: factions outside the ruling one grow aggrieved when their members
go hungry, or when they are shut out by a kin-first chief. An aggrieved faction
**presses** the chief to share, and if strong enough wins a 2-year concession
(equal sharing). A faction too weak to press or fight may **split off** as a new
tribe, taking its households. Without a chief, factions measure themselves
against the strongest other network.

**Cohesion** (Ibn Khaldun's asabiyyah) is a 0 to 1 score per tribe. It drifts
towards a target that rises with hardship and falls with prosperity (full stores)
and size. It scales every loyalty roll, makes tribes slower to split, and makes
them readier to accept a leader. A band that splits off starts with high cohesion.

## Food policy

The chief's genes decide how food is shared:

| Policy | Rule | Chosen when |
| --- | --- | --- |
| `need` | Pool all food; feed children, pregnant women and the starving first | generosity ≥ 60 |
| `kin-first` | The chief's family and direct clients eat first and in full, the chief takes a tribute, the rest is shared | generosity < 50 and (kin preference ≥ 55 or ambition ≥ 60) |
| `equal` | Pool all food and share it in proportion to need | generosity ≥ 50 |
| `merit` | Keep what you gather; parents, then patrons, share surplus; network stores, then the tribe store, cover shortfalls | otherwise, or no chief |

Under the pooled policies (`need`, `equal`, `kin-first`), parents first hold back
up to half of what they gathered, scaled by parental investment, to feed their
own children. Parental investment also makes mothers wait up to 3 years between
children. It is a trade-off between many children and well-fed ones, and between
family and tribe.

`--policy` forces one policy for experiments.

## Performance

Sims live in one `Vec` and are referenced by index, so parent, partner and child
lookups are O(1). Each run is deterministic for its seed, and `--runs` executes
runs in parallel. A 3,000-capacity world for 2,000 years (splitting into ~70
tribes) takes about 12 seconds.

## Ideas not built yet

Tracked as [GitHub issues](https://github.com/emanueln/umarete/issues).
