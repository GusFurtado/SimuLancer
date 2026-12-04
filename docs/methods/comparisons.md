# Comparing scenarios

To know whether a change helps, compare the model with and without it. Two independent sets of runs would each carry their own noise, and the difference between them would be hard to see. SimuLancer compares on **common random numbers**, so the noise mostly cancels out.

## Common random numbers

Each random stream comes from the seed, the replication number and the name of the object that draws from it. When the base model and the scenario share object names, replication 3 of the scenario sees exactly the arrivals, process times and failures of replication 3 of the base. The only difference between the two runs is the change.

Each replication then gives a **paired difference** (scenario − base) for every measure. Its mean and 95% confidence interval come from those differences, with the same Student t formula as any result (see [Replications](replications.md)), and a verdict:

| Verdict | When |
|---|---|
| *higher* or *lower* | the interval doesn't include zero |
| *no clear difference* | it does |
| *identical* | every pair is equal |

The Simulation page says the same in words, with the change as a percentage of the current value: *"Time in system to shipping: 7.25 min → 5.00 min, down 31% (between 28% and 34%) · better"*.

## How much it helps

`compare` also computes the interval an unpaired comparison would have had (Welch's t), and prints the median gain:

```console
$ simulancer compare examples/conveyor-line.yaml examples/conveyor-line-longer-c2.yaml
...
Common random numbers made the confidence intervals 5.9× narrower (median) than independent runs would.
```

An interval 5.9 times narrower is worth about 35 times as many independent replications. The gain depends on how alike the two runs stay:

- **Small changes to one object** (a buffer size, a process time): large gains, since everything else matches.
- **Changes in routing:** smaller gains. With another routing rule, the same arriving part goes to a different machine and the two runs drift apart. For the routing rules in `examples/two-cells*.yaml` the gain is about 2×.
- **Renamed objects:** a renamed object gets other random numbers and isn't compared. Keep names when you build a scenario.

## Rules

- The two models must share their experiment settings: seed, replications, warm-up and run length. Otherwise `compare` refuses and shows both. `--replications` sets the number for both.
- Measures are matched by object type, object and measure name. Measures only one model has are left out.
- A model compared with itself gives exactly zero differences.
- Differences of percentages are in percentage points (pp).

## Many scenarios at once

Each interval has a 95% chance of covering the true difference. Compare many scenarios on many results and some small differences will look clear by chance. The Simulation page says so under every comparison. Treat a single surprising "better" among many with care, and confirm it with more replications.

## Choosing the best of several

With two scenarios or more, the question changes from "is this better than now?" to "which is best?". For each result with a direction (higher or lower is better), the Simulation page answers it under *Which does best*:

1. The alternative with the best mean, the current setup included, is the candidate.
2. It's compared with each of the other *k* − 1 alternatives on paired differences (common random numbers again), with **Bonferroni-adjusted** intervals: each at 1 − 0.05 / (*k* − 1) confidence, so that all the comparisons together hold with at least 95%.
3. If every interval says the candidate is better, it **clearly does best**. Otherwise the page names the alternatives that could be as good: more replications can tell them apart, or the difference doesn't matter.
4. When every difference is surely under 1% (1 point for shares of time), it says they're all **too small to matter**.

Bonferroni is conservative: with many alternatives, the intervals get wide, and the page will more often say "could be as good". That's the honest answer with few replications. A table of 12 values, each run 30 times, rarely separates neighbors that differ by less than the noise.

The **Try every value** link next to a decision builds this kind of comparison in one click: every option of a choice, or every value of a number from its minimum to its maximum (whole numbers when the limits are, or five evenly spaced values), up to 12.

## Finding the best values

**Find the best values…**, under the decisions, finds the values of one or more decisions that give the best value of one key result. You tick the decisions.

### One or two decisions: every combination

With one or two decisions it tries every combination of their values (a full factorial, thinned evenly to at most 13 combinations with the current one) and finds the best. It doesn't stop at one round of replications. It uses **Kim and Nelson's procedure** (KN, 2001), which adds replications only where they're needed:

1. Every combination runs the model's replications (*n₀*), on common random numbers.
2. From those, the variance of each pair's difference sets how far apart their means must be before the worse is dropped. The gap narrows as replications are added, and it's wider with more combinations and a smaller difference that matters.
3. Combinations still in the running get twice the replications, the others none, and step 2 repeats. It stops when one is left, or when every pair has had all the replications it could need: then the best mean wins.

The page asks for the **smallest difference that matters**, as a percentage of the best mean at the first stage (2% by default). If one combination is better than every other by at least that much, KN finds it with at least 95% probability. If several are closer than that, it returns one of them, which is as good as the best for practical purposes. A stage checks only at its end, which can drop combinations later than KN would, never sooner, so the guarantee holds. Each stage is an ordinary comparison, and the last one is shown with its ranking.

### Three to six decisions: a search

Every combination of more decisions is too many to run (three decisions with ten values each make a thousand), so the page searches instead:

1. It starts from the current values.
2. Each step tries the values **one step away**: for each decision, the next value up and the next value down in its range (every other option of a choice), with the others as they are. That's at most 11 alternatives besides where it is, all run on common random numbers.
3. KN, as above, picks the best of them and of where it is.
4. The search moves there if the gain is at least the smallest difference that matters. Otherwise it stays, and stops. KN can separate differences smaller than that, and walking on them would only spend replications.
5. It stops when it stays, or after 10 steps, and lists the path it took.

![The search's result on the conveyor line: two decisions changed in two steps, then it stays](../images/find-best-values.webp){ .shot }

The result is the **best nearby**: a combination none of whose neighbours is better by the difference that matters, with KN's 95% guarantee at each step. A combination farther away could still be better, as with any local search. Two decisions that only help together (each worse alone) won't be found from the current values.

Kim, S.-H. and Nelson, B. L. (2001), *A fully sequential procedure for indifference-zone selection in simulation*, ACM TOMACS 11(3), 251–273.
