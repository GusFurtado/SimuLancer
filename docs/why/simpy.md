# Coming from SimPy

[SimPy](https://simpy.readthedocs.io) is a process-based discrete event simulation library for Python, open source (MIT), and in use for more than twenty years. A model is Python: each process is a generator that yields events (a timeout, a request for a resource, a put or get on a store), and SimPy runs them in time order. Everything around that is code you write.

This page is for people who build simulations in SimPy, or in other Python libraries such as Salabim or Ciw, and wonder what SimuLancer would change. There's no license to save, so it's not about cost: it's about how much of a study you write yourself, and who else can use it. Then it maps SimPy's concepts onto SimuLancer's.

## The same line in both

A two-machine line: parts arrive every exponential(1 min), a cutter works on each for 40 s, a buffer holds at most 5, and a press takes 50 s. The question: throughput, and how busy the press is, over a day after a 2-hour warm-up, with 30 replications.

In SimPy, with the statistics written by hand:

```python
import random
import statistics

import simpy

WARMUP, RUN = 2 * 60, 24 * 60  # minutes: a warm-up, then a day measured


def replication(seed):
    rng = random.Random(seed)
    env = simpy.Environment()
    to_cutter = simpy.Store(env)              # no limit
    buffer = simpy.Store(env, capacity=5)     # 5 parts between the machines
    shipped = 0
    press_busy = 0.0

    def arrivals():
        while True:
            yield env.timeout(rng.expovariate(1.0))   # every exponential(1 min)
            yield to_cutter.put(env.now)

    def cutter():
        while True:
            part = yield to_cutter.get()
            yield env.timeout(40 / 60)                # 40 s
            yield buffer.put(part)                    # waits while the buffer is full

    def press():
        nonlocal shipped, press_busy
        while True:
            part = yield buffer.get()
            start = env.now
            yield env.timeout(50 / 60)                # 50 s
            # Count only what happens after the warm-up.
            press_busy += max(0.0, env.now - max(start, WARMUP))
            if env.now >= WARMUP:
                shipped += 1

    for p in (arrivals, cutter, press):
        env.process(p())
    env.run(until=WARMUP + RUN)
    return shipped / (RUN / 60), press_busy / RUN


def mean_and_half_width(values, t=2.045):     # Student t, 29 degrees of freedom
    return statistics.mean(values), t * statistics.stdev(values) / len(values) ** 0.5


results = [replication(seed) for seed in range(30)]
throughput, busy = zip(*results)
print("throughput %.2f ± %.2f parts/h" % mean_and_half_width(throughput))
print("press busy %.3f ± %.3f" % mean_and_half_width(busy))
```

It prints `throughput 59.74 ± 0.60 parts/h` and `press busy 0.829 ± 0.008` (SimPy 4.1.2).

In SimuLancer, the model is the description:

```yaml
format: simulancer/0.1
name: line
entities:
  part: {}
sources:
  arrivals: { creates: part, interarrival: "exponential(1 min)" }
servers:
  cutter: { process_time: "40 s" }
  press: { process_time: "50 s" }
queues:
  to_cutter: { from: arrivals, to: cutter }
  buffer: { from: cutter, to: press, capacity: 5 }
  to_shipping: { from: press, to: shipping }
sinks:
  shipping: {}
experiment: { replications: 30, run_length: "1 d", warmup: "2 h", seed: 1 }
```

`simulancer run line.yaml` gives a throughput of 60.1 ± 0.5 /h and the press 83.5% ± 0.7% busy: the same answer, within the intervals. It also gives, without another line:

- every other result: the cutter's blocked share, the queues' waits with their 90th percentile, time in system;
- the warm-up check, the replications check, and the [V-graph](../methods/v-graph.md) of the line;
- an HTML report and an animation.

The SimPy version is the right size for this question. Each next question costs more code: failures that interrupt a part and resume it, shifts, a second part type with its own times, a comparison of two buffer sizes on the same random numbers, the waits' percentiles. In SimuLancer each is a line of the model or an option of a command.

## What you stop writing

| In SimPy, you write | In SimuLancer |
|---|---|
| Counters and time-weighted averages, and when to reset them | Every object's results, after the warm-up, built in: busy, blocked, failed, idle, waits, queue lengths, throughput, time in system |
| The replication loop, seeds, and confidence intervals | `replications`; each result's 95% interval |
| Checking the warm-up | The **Warm-up check** on every run (Welch's method and MSER) |
| Deciding how many replications | The **Replications check**: how many would reach the `precision` asked |
| Comparing scenarios fairly | `simulancer compare`: paired replications on common random numbers, each difference's interval and a verdict |
| Picking the best of several | **Try every value**, and **Find the best values** with Kim and Nelson's procedure |
| Failures, shifts, setups, batches, assembly, conveyors, vehicles | Built-in objects and keys, tested against [queueing theory](../methods/validation.md) |
| Plots and a report | An HTML report, and an animation from the event log |
| A way for non-programmers to try scenarios | The [Simulation page](../scenarios.md#decisions-on-the-simulation-page): decisions, scenarios and comparisons in plain language |
| Checking a model still gives what it should | `expect:` in the model and `simulancer test` in CI |

## What you give up

- **Python.** Any logic Python can express, any library, a debugger. SimuLancer's logic is attributes, variables, formulas, routing rules, signals and held queues, and the model language grows a step at a time as real models need it ([#103](https://github.com/SimuLancer/simulancer/issues/103)).
- **Any shape of model.** SimPy models anything that can be written as processes and events: networks, agents with their own rules, preemption, custom resources. SimuLancer models flows of parts through objects.
- **Preemption.** SimPy's `PreemptiveResource` lets a higher-priority request take a resource from a lower one. SimuLancer has priorities in queues, but nothing is taken from a part in progress except by a failure.
- **A few lines for a small question.** For a model that size, a SimPy script is quick to write, and SimuLancer's files and commands are more than it needs.

## Keeping Python

Python stays useful around the model. The [`simulancer` package](https://simulancer.github.io/simulancer-python/) runs SimuLancer from a notebook or a script, and returns the results as pandas DataFrames:

```python
import simulancer

line = simulancer.Model("line.yaml")
bigger = line.with_changes({"queues.buffer.capacity": 10})
simulancer.compare(line, bigger).measures      # each difference with its interval and verdict

for size in [3, 5, 8, 12]:                     # your own sweep, in Python
    r = line.with_changes({"queues.buffer.capacity": size}).run(seed=7)
    print(size, r.mean("shipping", "throughput"))
```

Data preparation goes the same way: clean the data in pandas, and write the CSV files the model reads ([Using observed data](../models.md#using-observed-data)).

## SimPy's concepts in SimuLancer

| SimPy | SimuLancer |
|---|---|
| `Environment`, `env.run(until=...)` | The model and its `experiment`: `run_length`, `warmup`, `replications`, `seed` |
| A process (a generator) per kind of entity | A part type (`entities`) and the path it takes through objects |
| A source process with `yield env.timeout(...)` in a loop | A source: `interarrival`, `arrivals_per_hour` by time of day, `arrival_times` from a data file |
| `yield env.timeout(...)` for work | A server's `process_time` |
| `yield env.timeout(...)` for travel | A conveyor's length and speed, or a transport's distance |
| `Resource(capacity=n)` where entities queue for a machine | A server with that `capacity`, and the queue in front of it |
| `Resource` requested while working at a machine (an operator) | A resource, in the server's `needs` |
| A request held across several steps | `takes` and `gives_back` |
| `PriorityResource` | A queue's `order`: lowest or highest of an attribute, or by type |
| `PreemptiveResource` | None |
| `Store`, with or without capacity | A queue, with or without `capacity` |
| `FilterStore` | Routing `by_type` or `by_condition`; an assembly that takes the kit's types |
| `PriorityStore` | A queue with an `order` |
| `Container` (a level) | A variable (`variables`), or a stock queue kept by restocking (`restocks`, `reorder_point`) |
| `Interrupt` for breakdowns | `failures`: `uptime`, `downtime`, `counts`, `on_failure: resume` or `restart` |
| An `Event` one process succeeds and others wait on | Signals: `signals:` sends one; a queue's `hold: { signal: ... }` waits for it |
| `AllOf` | An assembly waits for its whole kit |
| Attributes on the entity object | `attributes`, at most 8 per model, numbers or times |
| `random` or NumPy draws | Distributions written in the model (`"triangular(1 min, 1.4 min, 2.1 min)"`), from streams named after objects |
| Monitoring by callbacks or patched methods | Built-in results, and the model's [measures](../models.md#measures-measures) |

## Sources

- SimPy 4.1.2 (released 2026-05-23, MIT): [PyPI](https://pypi.org/project/simpy/), [documentation](https://simpy.readthedocs.io), [change log](https://simpy.readthedocs.io/en/4.1.2/about/history.html).
- The two runs above were made on 2026-12-04, with SimPy 4.1.2 on Python 3.12 and SimuLancer from `main`.
