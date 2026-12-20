# Design

The goal: let individual traits (genes) and cultural traits (how a tribe is run)
compete, and run the simulation long and often enough to see which ones win.

All ages are in **months**. A sim is created at conception, born at 9, forages
from 69 (~6 years), is an adult at 201 (~17), and dies of old age after 720 (60).

## Genes

Eight traits: `food_skill`, `attractiveness`, `libido`, `strength`, `dexterity`,
`constitution`, `ambition`, `generosity`.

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

Foraging yields `food_skill / difficulty`, where difficulty grows as the tribe's
total need outgrows the biome's `--capacity`. Children forage partially and
infants not at all. Starvation accumulates as food debt; above 3, the sim dies.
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

**Challenges**, like in a lion pride: each month, ambitious adults size up the
chief. The chance to challenge grows with ambition and with how strong they are
compared with the chief. Physical condition peaks from 17 to 35 and then declines,
so old chiefs get challenged and lose. The fight is a duel. The winner takes the
seat whatever the election method, and the loser has a 20% chance of dying.

**Distribution policy** is decided by the chief's genes:

| Policy | Rule | Chosen when |
| --- | --- | --- |
| `need` | Pool all food; feed children, pregnant women and the starving first | generosity ≥ 60 |
| `kin-first` | The chief's family eats first and in full, the chief takes a tribute, the rest is shared | ambition ≥ 60 and generosity < 50 |
| `equal` | Pool all food and share it in proportion to need | generosity ≥ 50 |
| `merit` | Keep what you gather; parents feed their own children; the store covers shortfalls | otherwise, or no chief |

`--policy` forces one policy for experiments.

## Performance

Sims live in one `Vec` and are referenced by index, so parent, partner and child
lookups are O(1). Each run is deterministic for its seed, and `--runs` executes
runs in parallel. One tribe of ~3,000 for 2,000 years takes about 2 seconds.

## Ideas not built yet

- Several tribes competing for one biome: migration, raids, group selection
- Cultural traits passed on by learning (parents, the chief, conformity), not genes
- Elections and policy themselves evolving: a tribe splits and the faction keeps its culture
- Chiefs choosing a policy by learning what worked, instead of from fixed thresholds
- Compacting dead sims for very long runs
