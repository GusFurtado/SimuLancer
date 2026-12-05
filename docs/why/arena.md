# Switching from Arena

Arena is one of the oldest discrete event simulation tools still sold, and many engineers learned simulation on it. It was built by Systems Modeling on the SIMAN language, and Rockwell Automation has owned it since 2000. It's capable and well documented, and its textbook is used in courses around the world.

This page is for people deciding whether to keep paying for it. It covers how Arena is sold, what it costs, where it shows its age, what changes when you switch to SimuLancer and what you give up. Then it maps Arena's concepts onto SimuLancer's, for whoever rebuilds the models. The general case is in [Why open source](index.md); this page is the Arena-specific part.

## How Arena is sold

- **Price on request.** Rockwell doesn't publish a price; you get a quote from Rockwell or a distributor.
- **Editions.** Standard and Professional for commercial use; Professional is the full product. [OptQuest](#results), the optimizer, is an add-on sold separately.
- **License terms.** A perpetual license (with yearly maintenance for updates and support) or a yearly one.
- **Free editions.** A student edition, limited in model size, and academic licenses for teaching and research. Both are for non-commercial use only: what students learn on doesn't scale to a real plant, and a company can't use it.
- **Windows only.** Every person who builds or runs a model needs a Windows machine with Arena installed and licensed.

## What it costs

Rockwell doesn't publish prices, so the figures below are estimates. Ask for a quote and put it in the worksheet instead.

For an order of magnitude, here is what comparable tools cost where a price is known:

| Tool | Price | Where it comes from |
|---|---|---|
| ExtendSim Pro | US$ 1,995 a year per user, or US$ 6,495 perpetual plus US$ 1,299 a year of maintenance | Published by the vendor |
| SIMUL8 | About US$ 6,049 a year per user | Third-party listing |
| ProModel | About US$ 18,500 perpetual | Third-party listing |
| AnyLogic Professional | About US$ 18,990 per seat | Third-party listing |

A commercial seat of a full simulation tool costs somewhere between a few thousand and about twenty thousand dollars a year. The worksheet uses US$ 5,000 to 20,000 per seat per year as its range for Arena Professional; replace it with your quote.

### A worksheet: three modelers, three years

A typical team: three engineers who build models, and fifteen managers and analysts who use the results. All figures in US$, over three years.

| Item | Arena | SimuLancer |
|---|---|---|
| Licenses for 3 modelers | 45,000 to 180,000 (3 seats × 5,000 to 20,000 × 3 years) | 0 |
| Optimizer (OptQuest) | In the quote, per seat | 0 (**Try every value**, and **Find the best values** of up to six decisions: every combination of two, a local search beyond) |
| People who only use the results | Reports and slides from the modelers, or more seats | 0: a browser, on the [Simulation page](../scenarios.md#decisions-on-the-simulation-page) |
| Computers | 3 Windows workstations, about 4,500 to 9,000 | One small server or VM for everyone, about 0 to 2,000 (or an existing one) |
| Training | Courses from Rockwell or partners, about 1,500 per person | The docs, the [tutorial](../tutorial.md) and the templates |
| Running more replications at once | Limited by the workstation and the license | Every core of the server, at no cost |
| **Total** | **about 55,000 to 195,000** | **about 0 to 2,000** |

What the worksheet leaves out:

- **People's time**, the largest cost with either tool. Building and validating a model takes the same thinking in both. Rebuilding existing Arena models in SimuLancer is a one-time cost on top, covered at the [end of this page](#moving-a-model-over).
- **Consultants**, if you use them. With Arena, model work is often bought from certified partners.
- **Support.** Arena comes with Rockwell's support while you pay maintenance. SimuLancer has no paid support: you get the source, the docs and the [issue tracker](https://github.com/SimuLancer/simulancer/issues).

The training figure is AnyLogic's published price for a public course, used as a reference. The workstation range is our estimate for a Windows machine with enough memory and a graphics card for 3D. The server range assumes a small machine is enough, which the [benchmarks](../performance.md) support.

## Where Arena shows its age

- **Binary model files.** A `.doe` file opens only in Arena. You can't read it, compare two versions or review a change before it's used. Version control means keeping copies.
- **Logic in SIMAN and VBA.** Anything beyond the modules is written in SIMAN expressions or Visual Basic for Applications. Neither skill is used much elsewhere, and VBA is a legacy technology.
- **A desktop program for one person at a time.** People who decide don't run the model themselves. They get a report or a slide, and every "what if" goes back to the modeler.
- **No server and no automation.** Arena runs on a desktop with a license. Running every model in CI after a change, or many scenarios on a shared machine, isn't how it's meant to be used.
- **Statistics are left to the modeler.** Arena reports half-widths, and the Output and Process Analyzers compare scenarios, but nothing checks the warm-up, says when the replications aren't enough or puts a comparison into words.
- **Lock-in.** Models, skills and add-ons work only in Arena. Leaving means rebuilding every model, and the longer you stay, the more models there are to rebuild.

## What changes with SimuLancer

| Arena | SimuLancer |
|---|---|
| Quote, seats, maintenance | No licenses: MIT or Apache-2.0 |
| Windows workstation per modeler | One Linux server (or Docker image) for everyone; Windows and macOS builds too |
| `.doe` files | YAML text, reviewed and versioned in git like code |
| SIMAN expressions, VBA | No scripting language: the model is data, plus a small formula language |
| Results reach managers as reports | Managers open the Simulation page, set the decisions and compare scenarios themselves, in plain language |
| Statistics left to the modeler | Every result has its interval; every run checks the warm-up and the number of replications; comparisons use common random numbers and say in words what changed |
| Output Analyzer, Process Analyzer | `compare` and the Simulation page |
| Input Analyzer | `simulancer fit`, and *Fit from data…* on the Modeling page |
| OptQuest | **Try every value** for one decision, and **Find the best values** of up to six |
| Result files for Arena's reports | JSON, CSV and Parquet, open in a spreadsheet, pandas, R or DuckDB |
| Tests by hand | Expected results in the model, checked by `simulancer test` in CI |

## What you give up

- **3D.** Arena animates in 3D; SimuLancer in 2D.
- **Some logic modules** (Search, Match, Pickup, Dropoff) and Arena's **SIMAN blocks**. Hold and Signal have a counterpart (a queue's `hold`, an object's `signals`), and so do global variables (`variables`), but there's no scripting language: the model language grows a step at a time as real models need it ([#103](https://github.com/SimuLancer/simulancer/issues/103)). Pull production needs none of it: kanban and CONWIP cards are resources the parts carry, as in the [Kanban line template](../guides/templates.md).
- **Most custom statistics** (Record, Statistic): a model can [measure](../models.md#measures-measures) the time between two points, parts through an object and parts in some objects together, by part type or condition, but not any expression it records.
- **Costs split by value-added and non-value-added time.** The times themselves are there (`value_added: true` on a server; see below), and so are costs: rates per hour on resources and servers, per part and per hour of waiting (see [Costs](../guides/costs.md)).
- **Reading and writing files** during a run.
- **An optimizer** that searches over several decisions at once.
- **Maturity.** Decades of users, courses, consultants and a textbook. SimuLancer is young, has one maintainer, and its model format can still change.

If your models depend on the first two, wait or ask for them. Most line, cell, warehouse and service models don't.

## Arena's concepts in SimuLancer

Most of what an Arena modeler knows carries over: entities flow through a network, wait in queues, seize resources, and the answers come from replications with confidence intervals. The tables below say where each module and concept goes, and where there's no equivalent yet.

### Words

| Arena | SimuLancer |
|---|---|
| Entity | Part (`parts: { one: customer, many: customers }` renames them for people) |
| Entity type / picture | Part type (`entities`), with how it's drawn in the layout |
| Attribute | Attribute (`attributes`, at most 8 per model, numbers or times) |
| Variable | Variable (`variables`), changed by `sets` and read by formulas and held queues; reported as its mean over time and its highest value |
| Replication length, warm-up, number of replications | `experiment: run_length, warmup, replications` |
| Base time units | Every time carries its unit; `units: { time: min }` sets a default |
| Stream numbers | Streams named after objects, so a change to one object doesn't shift another's random numbers |

### Basic Process modules

| Arena module | SimuLancer | Notes |
|---|---|---|
| **Create** | Source | `interarrival`, a schedule, `arrivals_per_hour` by time of day, `arrival_times` replayed from a data file, `group` (entities per arrival), a mix of types (`creates: { a: 0.3, b: 0.7 }`) |
| **Process** (Delay) | Server | `process_time`, `capacity` |
| **Process** (Seize Delay Release) | Server with `needs` | The units are held while processing and released at the end; the server waits for all of them at once |
| **Process** (Seize ... Release across modules) | `takes` and `gives_back` | A part keeps units between two servers: pallets, beds, kanban and CONWIP cards ([Kanban line template](../guides/templates.md)) |
| **Decide** (2-way or N-way by chance) | `output: { rule: probability, weights }` | |
| **Decide** (by condition) | `output: { rule: by_condition, routes }` | Conditions on attributes, the part type and `now` |
| **Batch** (permanent) | Assembly (`assembles`, `makes`) | A kit of given types becomes one new part |
| **Batch** (temporary) + **Separate** (split) | `batch` | Processed together, then leave one by one |
| **Separate** (duplicate) | `splits_into` | One part becomes N parts of another type |
| **Assign** | `sets` on a source, server or sink | Attributes and variables; a sink sets variables only |
| **Record** | Built-in results, and the model's [measures](../models.md#measures-measures) | `{ from, to }` for the time between two points (Record's time interval), `{ count }` for a counter |
| **Dispose** | Sink | Throughput and time in system per sink, and per part type |

### Data modules

| Arena | SimuLancer |
|---|---|
| **Resource** (capacity, schedule) | Resource (`capacity`, `schedule`); servers `needs` its units |
| **Resource** failures | Failures belong to servers (`failures`), with `busy_time` or `clock_time` clocks |
| **Queue** (FIFO, LIFO, lowest/highest attribute value) | A queue's `order`: `first_in`, `last_in`, `{ lowest: attr }`, `{ highest: attr }`, `{ by_type: [...] }` |
| **Schedule** (capacity over time) | Schedules (`shifts`, `days`): on or off, weekly; arrivals vary by time of day with `arrivals_per_hour` |
| **Set** (resource sets) | Server `capacity`, or one resource with several units |

### Advanced Process and Transfer

| Arena | SimuLancer | Notes |
|---|---|---|
| Station, Route | Conveyors, queues and transports between objects | Each connection says how parts get to the next object |
| Conveyor (accumulating) | Conveyor | Length, speed and spacing; parts queue at the end |
| Conveyor (non-accumulating) | Conveyor with `type: non_accumulating` | The whole belt stops while the part at its end can't leave |
| Transporter | Vehicles and transports | A fleet with count, speed, load and unload times; distances per transport |
| **Hold** (wait for signal, scan for condition) | A queue's `hold: { signal: … }` or `hold: { until: "…" }` | The condition reads variables; see [Holding parts](../models.md#holding-parts-hold) |
| **Signal** | `signals:` on a source, server or sink | Sent for each part; `releases` on the hold is Signal's limit |
| Match, Search, Pickup, Dropoff | Not yet | Some cases fit an assembly (Match) or a resource carried by parts, as in the [Kanban line template](../guides/templates.md) |
| Expression, Variable | Named distributions (`distributions:`) for an Expression that's a distribution several modules share; formulas on attributes and variables | |
| ReadWrite | Partly | A model reads columns of CSV files kept with the project (`empirical(file: ...)`, `discrete(file: ...)`, `arrival_times`); it doesn't write files during a run, and results come out as files after it |

### Results

| Arena report | SimuLancer |
|---|---|
| Entity: total time, wait time, VA/NVA time | Time in system per sink and part type; waiting times per queue. With `value_added: true` on the servers that add value, each sink splits its parts' time into value-added, other processing (NVA), travel (transfer) and waiting, with the value-added share; the report draws it as *Where the parts' time goes* |
| Queue: waiting time, number waiting | Every queue: mean and longest wait, 90th percentile, mean and most parts waiting, service level with `target_wait` |
| Resource: utilization, number busy | *busy* per resource, and *busy*, *blocked*, *failed*, *idle* per server; *waiting for resources* per server |
| Half-widths | Every result has its 95% interval, as in Arena's replication reports |
| Output Analyzer, Process Analyzer | Scenarios and paired comparisons on common random numbers, in the CLI (`compare`) and on the Simulation page |
| Input Analyzer | `simulancer fit` and *Fit from data…* on the Modeling page: fits the usual distributions to a column of data and ranks them (Kolmogorov-Smirnov), or uses the data as they are with `empirical(...)`. See [Using observed data](../models.md#using-observed-data) |
| OptQuest | **Try every value** on the Simulation page runs every value of one decision (up to 12) and says which does best; **Find the best values…** runs every combination of two decisions and selects the best with Kim and Nelson's procedure, adding replications only where needed, and searches three to six decisions locally, one step of one decision at a time. See [Decisions on the Simulation page](../scenarios.md#decisions-on-the-simulation-page). No global search, and no objective with constraints (#159) |


## Moving a model over

There's no importer: Arena's `.doe` files are binary and undocumented. Rebuild the model module by module with the tables above, starting from the template closest to it (**New project** on the projects page), and compare the results with the Arena model's on the same inputs. The two won't match number for number (different random numbers), but their confidence intervals should overlap; where they don't, one of the two models does something the other doesn't.

## Sources

Checked on 2026-11-28. Prices change: if one here is out of date, [open an issue](https://github.com/SimuLancer/simulancer/issues).

- Arena: [Wikipedia](https://en.wikipedia.org/wiki/Arena_(software)) (history, SIMAN, VBA, editions, OptQuest add-on, student edition), [Technology Counter](https://technologycounter.com/products/arena-simulation) (yearly or one-time payment, price on request), [system requirements](https://www.rockwellautomation.com/en-ie/products/software/arena-simulation/support/system-requirements.html) and [academic editions](https://www.rockwellautomation.com/en-gb/products/software/arena-simulation/academic.html) (checked on 2026-11-25).
- ExtendSim: [pricing](https://extendsim.com/products/purchase/pricing).
- SIMUL8, ProModel and AnyLogic Professional: [Checkthat.ai's AnyLogic pricing comparison](https://checkthat.ai/brands/anylogic/pricing) (July 2026), which gives no source for them.
- AnyLogic training: [a public course with its price](https://www.anylogic.com/resources/training-events/anylogic-training-simwell-apac-december-2026).
