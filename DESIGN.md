# Design

The goal: let individual traits (genes) and cultural traits (how a tribe is run)
compete, and run the simulation long and often enough to see which ones win.

All ages are in **months**. A sim is created at conception, born at 9, forages
from 69 (~6 years), and is an adult at 201 (~17). From 40 years, the monthly
chance of dying of old age rises exponentially, more slowly with high
constitution and faster with high fertility. Nobody lives past 90. Mothers can
die in childbirth (about 2%, lower with constitution).

## Genes

Eleven traits:

| Trait | Effect |
| --- | --- |
| `food_skill` | Food gathered per month |
| `attractiveness` | Mate choice; appeal in votes |
| `libido` | Lowers how picky a sim is about partners; the couple's libido raises the chance to conceive |
| `strength` | Hunting (more food); duel damage; combat power. Costs food (metabolism) |
| `dexterity` | Hunting (more food); duel roll bonus; combat power |
| `constitution` | Survives more food debt, ages slower, safer childbirth; duel health and stamina; combat power. Costs food (metabolism) |
| `ambition` | Above 50: can lead and challenge. Drives challenges and kin-first chiefs |
| `generosity` | A generous chief shares food by need or equally; appeal in votes |
| `loyalty` | Chance to join a fight on a relative's or the chief's side |
| `parental_investment` | Food held back for one's own children; spacing between births |
| `fertility` | Chance to conceive (0.5x to 1.5x), but a faster-ageing body |

Each trait is controlled by 4 genes with two alleles each (one from each parent).
The trait value is the sum of the alleles, scaled to 0–100. A child gets one
random allele per gene from each parent, and each allele has a small chance to
mutate (`--mutation-rate`).

The Python version gave children the *average* of their parents' genes. That
blending wipes out variation within a few generations, which is why every sim
ended up with identical stats. Mendelian inheritance keeps variation alive.

## A month

1. **Politics**: hold an election if there is no chief, otherwise maybe a challenge.
   The chief then picks this month's food policy.
2. **Food**: everyone forages, the food is shared out by policy, and the hungry starve.
3. **Deaths**: the dead are removed. Unborn children die with their mothers, and
   widowed partners grieve for 6 months.
4. **Reproduction**: partnered, fed, fertile women may conceive.
5. **Mating**: single men approach women they find attractive enough. Each pairing is exclusive.
6. **Aging**: everyone ages a month. Births happen at 9 months, and old-age deaths after 720.
7. **Deaths** again.

## Food

Foraging yields `food_skill / difficulty`, adjusted 0.85x to 1.15x by strength
and dexterity (hunting), where difficulty grows as the tribe's
total need outgrows the biome's `--capacity`. Monthly need is base hunger times
metabolism, which ranges from 0.8 to 1.2 with strength and constitution: big,
tough bodies cost food. Children forage partially and
infants not at all. Starvation accumulates as food debt; above 2 to 4 months of
food, depending on constitution, the sim dies.
Eating more than you need rebuilds reserves (down to -1) and the rest goes to the
communal store, which spoils at `--spoilage` per month.

## Politics

**Elections** happen only when the seat is empty: at the start, or when a chief
dies. The method is the tribe's culture (`--election`):

| Method | Who becomes chief |
| --- | --- |
| `tournament` | Ambitious adults (ambition > 50) fight a single-elimination bracket |
| `elder` | The oldest ambitious adult |
| `vote` | Every adult votes. Candidates vote for themselves; others weigh attractiveness, generosity and kinship |
| `hereditary` | The last chief's eldest living adult child, otherwise a tournament |

**Challenges**, like in a lion pride: each month, a sample of 12 ambitious adults
sizes up the chief. The chance to challenge grows with ambition and with how
strong their side is compared with the chief's. Physical condition peaks from
17 to 35 and then declines, so old chiefs get challenged and lose.

Both sides rally **coalitions**. A relative joins with a chance equal to their
loyalty. The chief can also count on a retinue of 12 other adults, at half that
chance. Sims related to both sides stay out. Allies add to their leader's attack
rolls (+1 per ~150 combat power). The winner takes the seat whatever the election
method. The loser has a 20% chance of dying, and each ally on the losing side 5%.

**Distribution policy** is decided by the chief's genes:

| Policy | Rule | Chosen when |
| --- | --- | --- |
| `need` | Pool all food; feed children, pregnant women and the starving first | generosity ≥ 60 |
| `kin-first` | The chief's family eats first and in full, the chief takes a tribute, the rest is shared | ambition ≥ 60 and generosity < 50 |
| `equal` | Pool all food and share it in proportion to need | generosity ≥ 50 |
| `merit` | Keep what you gather; parents give part of their surplus to their children; the store covers shortfalls | otherwise, or no chief |

Under the pooled policies (`need`, `equal`, `kin-first`), parents first hold back
up to half of what they gathered, scaled by parental investment, to feed their
own children. Parental investment also makes mothers wait up to 3 years between
children. It is a trade-off between many children and well-fed ones, and between
family and tribe.

`--policy` forces one policy for experiments.

## Performance

Sims live in one `Vec` and are referenced by index, so parent, partner and child
lookups are O(1). Each run is deterministic for its seed, and `--runs` executes
runs in parallel. One tribe of ~3,000 for 2,000 years takes about 2 seconds.

## Ideas not built yet

Tracked as [GitHub issues](https://github.com/emanueln/umarete/issues).
