# Switching from Simio

Simio is a modern commercial simulation tool, founded by C. Dennis Pegden, who also wrote SIMAN, the language under Arena. It models with objects (sources, servers, paths, vehicles, workers) drawn in a 3D facility view, adds logic with processes, and also sells itself for production scheduling and digital twins.

This page is for people deciding whether to keep paying for it. It covers how Simio is sold, what it costs, where it gets in the way, what changes when you switch to SimuLancer and what you give up. Then it maps Simio's concepts onto SimuLancer's, for whoever rebuilds the models. The general case is in [Why open source](index.md); this page is the Simio-specific part.

## How Simio is sold

- **Price on request.** Simio doesn't publish prices. Commercial editions go through its sales team.
- **Editions by capability.** Commercial editions are tiered, from building models up to the RPS edition for planning and scheduling; each step up costs more.
- **A generous academic program.** Academic licenses are free, have no limit on model size, and are equivalent to RPS. They're for non-commercial work only.
- **Student work stays behind.** Models made in the Trial, Academic or Student editions can't be opened in a commercial edition, and a Trial model opens only on the machine it was made on.
- **Windows only.** On a Mac, Simio runs inside a Windows virtual machine.

## What it costs

Simio doesn't publish prices, so the figures below are estimates. Ask for a quote and put it in the worksheet instead.

One third-party guide puts Simio at US$ 500 to 3,000 or more per user per month (US$ 6,000 to 36,000 a year), without saying where the range comes from. The same guide estimates the one-time costs of a deployment: US$ 10,000 to 75,000 to implement, and US$ 2,000 to 25,000 for training and consulting.

For an order of magnitude, here is what comparable tools cost where a price is known:

| Tool | Price | Where it comes from |
|---|---|---|
| ExtendSim Pro | US$ 1,995 a year per user, or US$ 6,495 perpetual plus US$ 1,299 a year of maintenance | Published by the vendor |
| SIMUL8 | About US$ 6,049 a year per user | Third-party listing |
| ProModel | About US$ 18,500 perpetual | Third-party listing |
| AnyLogic Professional | About US$ 18,990 per seat | Third-party listing |

The worksheet uses US$ 6,000 to 20,000 per seat per year for a modeling edition, the lower part of the guide's range and in line with the tools above. Scheduling and enterprise editions cost more.

### A worksheet: three modelers, three years

A typical team: three engineers who build models, and fifteen managers and analysts who use the results. All figures in US$, over three years.

| Item | Simio | SimuLancer |
|---|---|---|
| Licenses for 3 modelers | 54,000 to 180,000 (3 seats × 6,000 to 20,000 × 3 years) | 0 |
| People who only use the results | Reports and slides from the modelers, or more seats | 0: a browser, on the [Simulation page](../scenarios.md#decisions-on-the-simulation-page) |
| Computers | 3 Windows workstations, about 4,500 to 9,000 (more on Macs: a virtual machine and a Windows license each) | One small server or VM for everyone, about 0 to 2,000 (or an existing one) |
| Training | Courses from Simio or partners, about 1,500 per person | The docs, the [tutorial](../tutorial.md) and the templates |
| Running more replications at once | Limited by the workstation and the edition | Every core of the server, at no cost |
| **Total** | **about 63,000 to 195,000** | **about 0 to 2,000** |

What the worksheet leaves out:

- **People's time**, the largest cost with either tool. Building and validating a model takes the same thinking in both. Rebuilding existing Simio models in SimuLancer is a one-time cost on top, covered at the [end of this page](#moving-a-model-over).
- **Implementation and consultants**, which the guide above puts in the tens of thousands for a Simio deployment.
- **Support.** Simio comes with the vendor's support while you pay. SimuLancer has no paid support: you get the source, the docs and the [issue tracker](https://github.com/SimuLancer/simulancer/issues).

The training figure is AnyLogic's published price for a public course, used as a reference. The workstation range is our estimate for a Windows machine with enough memory and a graphics card for Simio's 3D views. The server range assumes a small machine is enough, which the [benchmarks](../performance.md) support.

## Where Simio gets in the way

- **Project files only Simio opens.** You can't read a model outside Simio, compare two versions as text or review a change before it's used.
- **Logic in processes and C#.** Anything the objects don't do is built with Simio's processes, or in C# against Simio's API. The processes are a skill that works only in Simio.
- **3D first.** Every model is laid out in a 3D facility view. It sells well, but it takes time to build, needs a capable machine, and can make a model look more certain than its statistics are (see [section 8](index.md#8-animation-used-as-a-substitute-for-rigor) of Why open source).
- **Paying for each step up.** Planning and scheduling are in the RPS edition, above the modeling editions, priced on request.
- **Statistics partly left to the modeler.** Simio's experiments give intervals, SMORE plots and replications needed, but nothing checks whether the warm-up is long enough, and a comparison doesn't come in words.
- **Lock-in.** Models, processes and skills work only in Simio, and even student models don't carry over to a commercial edition.

## What changes with SimuLancer

| Simio | SimuLancer |
|---|---|
| Quote, editions, renewals | No licenses: MIT or Apache-2.0 |
| Windows workstation per modeler | One Linux server (or Docker image) for everyone; Windows and macOS builds too |
| Simio project files | YAML text, reviewed and versioned in git like code |
| Processes, C# | No scripting language: the model is data, plus a small formula language |
| Results reach managers as reports, or each needs a seat | Managers open the Simulation page, set the decisions and compare scenarios themselves, in plain language |
| Experiments with controls and responses | Decisions on the Simulation page; key results with a precision check; warm-up check on every run |
| Responses with bounds | Expected results in the model, checked by `simulancer test` in CI |
| OptQuest, KN, subset selection | **Try every value** for one decision; **Find the best values** of up to six, with KN (every combination of two, a local search beyond) |
| Pivot grid, exports | JSON, CSV and Parquet, open in a spreadsheet, pandas, R or DuckDB |
| Student and trial models don't carry over | Everyone uses the same free program, and models are plain files |

## What you give up

- **3D**, Gantt charts and planning. SimuLancer animates in 2D and is for design decisions, not daily schedules.
- **Processes** and add-on process triggers. SimuLancer's logic is attributes, variables, formulas, routing rules and held queues; there's no process language, and the model language grows a step at a time as real models need it ([#103](https://github.com/SimuLancer/simulancer/issues/103)).
- **Data tables** read and written during a run, and binding them to spreadsheets or databases. SimuLancer reads columns of CSV files kept with the project ([Using observed data](../models.md#using-observed-data)), but doesn't write during a run.
- **Your own objects:** there's no way to build a new kind of object.
- **Workers that move**, and task sequences on a server.
- **Schedules and failures for vehicles**, and count-based failures. (A capacity that changes with the time of day is there: [Capacity by time of day](../models.md#capacity-by-time-of-day).)
- **Most custom statistics** (tally, state and output statistics): a model can [measure](../models.md#measures-measures) the time between two points, parts through an object and parts in some objects together, by part type or condition, but not any expression.
- **Input analysis** beyond fitting: input parameters, and how much the inputs' sample size adds to the results' uncertainty.
- **Optimization** as broad as OptQuest's: SimuLancer searches up to six decisions locally, one step at a time, for one key result. There's no global search, and no objective with constraints such as the least cost with throughput at least 60 /h yet ([#159](https://github.com/SimuLancer/simulancer/issues/159)).
- **Maturity.** A vendor with support, courses and consultants. SimuLancer is young, has one maintainer, and its model format can still change.

If your models depend on processes or scheduling, SimuLancer isn't a replacement yet. Most line, cell, warehouse and service models don't.

## Simio's concepts in SimuLancer

Most of what a Simio modeler knows carries over. Entities flow through a network of objects and links, wait for capacity and seize secondary resources, and the answers come from an experiment's replications, with scenarios compared on common random numbers.

The biggest difference is where parts wait:

- **Simio** keeps them in the objects' input and output buffers.
- **SimuLancer** keeps them in the connections between objects. A queue is what Simio calls a server's input buffer, with its capacity, ranking and reneging. A finished part that can't leave stays in the server's slot, which Simio models with an output buffer of 0.

### Words

| Simio | SimuLancer |
|---|---|
| Entity (`ModelEntity`) | Part (`parts: { one: customer, many: customers }` renames them for people) |
| Entity type and symbol | Part type (`entities`), with how it's drawn in the layout |
| Entity state | Attribute (`attributes`, at most 8 per model, numbers or times) |
| Model state | Variable (`variables`), set by `sets` and read by formulas and held queues |
| Property, and a model property an experiment control refers to | A value in the model; **⚑ Make this a decision** turns it into a control people set on the Simulation page |
| Facility view | The Modeling page's diagram |
| Run setup and the experiment's warm-up and replications | `experiment: run_length, warmup, replications` |
| Units in properties | Every time carries its unit; `units: { time: min }` sets a default |
| Random number stream (the stream argument of a distribution) | Streams named after objects, so a change to one object doesn't shift another's random numbers |

### Standard Library objects

| Simio object | SimuLancer | Notes |
|---|---|---|
| **Source** | Source | `interarrival`; `arrivals_per_hour` by time of day (Simio's time-varying arrival rate and rate table); `group` (entities per arrival); a mix of types (`creates: { a: 0.3, b: 0.7 }`); a `schedule`; `arrival_times` from a data file (Simio's arrival table) |
| **Server** | Server | `process_time` (one, or one per part type), `capacity`, `schedule` |
| Server: input buffer | A queue in front of it | `capacity`, `order` (the ranking rule), `patience` (reneging) |
| Server: output buffer of 0 | Built in | A finished part waits in its slot until there's room downstream; the server shows as *blocked* |
| Server: secondary resources | `needs` | The units are held while processing, and the server waits for all of them at once |
| Server: changeover logic | `changeover` | One setup time for any change of part type, or one per change (`standard->premium: "8 min"`), like a changeover matrix |
| Server: reliability logic | `failures` | Calendar-time-based is `counts: clock_time`; processing-time-based is `counts: busy_time`. No count-based failures yet |
| Server: task sequences | Not yet | |
| **Combiner** | Assembly (`assembles`, `makes`) | A kit of given types becomes one new part. The parts in it are gone: there's no batch to split again, and no matching members by attribute |
| **Combiner** + **Separator** (split batch) | `batch` | Processed together, then leave one by one |
| **Separator** (make copies) | `splits_into` | Each finished part becomes N parts of another type |
| **Sink** | Sink | Throughput and time in system per sink, and per part type |
| **Resource** | Resource | `capacity`, `schedule`; its `order` says which waiting servers get units first |
| Resource seized in one object and released in another | `takes` and `gives_back` | A part keeps units between two servers: pallets, beds, kanban and CONWIP cards ([Kanban line template](../guides/templates.md)) |
| **Worker** | A resource drawn as people | The animation shows them walking to the server, but in the model resources don't move and walking takes no time. Workers that carry parts: not yet |
| **Vehicle** | Vehicles and transports | A fleet with `count`, `speed`, `load_time`, `unload_time` and a `home`; on-demand, one part per trip, with distances per transport. No fixed routes, schedules or failures for vehicles yet |

### Links and nodes

| Simio | SimuLancer | Notes |
|---|---|---|
| **Connector** | Queue | No travel time |
| **Path**, **TimePath** | Conveyor, or a transport | A conveyor's length and speed give the travel time, and its spacing limits how many parts fit |
| **Conveyor** (accumulating) | Conveyor | Length, speed and spacing; parts queue at the end |
| **Conveyor** (not accumulating) | Conveyor with `type: non_accumulating` | The whole belt stops while the part at its end can't leave |
| Link selection weights | `output: { rule: probability, weights }` | |
| Selection weights that are conditions | `output: { rule: by_condition, routes }` | Conditions on attributes, the part type and `now` |
| Destination from a node list, cyclic | `output: { rule: round_robin }` | |
| Destination from a node list, smallest value | `output: { rule: shortest_queue }` | |
| Destination from a node list, available ones only | `output: { rule: first_available }` | |
| Destination by sequence (sequence tables) | `output: { rule: by_type, routes }` at each object | A route per part type at every branch; no table of visits per part type |
| Ride on a transporter | A transport (`by: forklifts`) | |
| Several links into one object | `input` rule | `first_come`, `priority` (by connection) or `round_robin` |

### Data and definitions

| Simio | SimuLancer |
|---|---|
| **Rate table** | `arrivals_per_hour` by time of day |
| **Work schedule** and day patterns | Schedules (`shifts`, `days`): on or off, weekly; a server's or resource's `capacity` by time of day for values per period |
| **Changeover matrix** | `changeover` per pair of part types |
| **Data tables**, table row referencing | Values per part type go in the model (process time per type, routes by type). Columns of CSV files kept with the project feed distributions and arrival times ([Using observed data](../models.md#using-observed-data)); no table read or written during a run |
| **Sequence tables** | Partly: `by_type` routing at each object |
| **States**, **Events** (Fire, Wait) | Attributes (per part), variables (model states: `variables`), signals (`signals:` fires one; a queue's `hold: { signal: … }` waits for it) and holds on a condition (`hold: { until: "…" }`) |
| **Processes** and add-on process triggers | None: logic is `sets` (on a source, server or sink), formulas, routing rules, signals and held queues ([#103](https://github.com/SimuLancer/simulancer/issues/103)) |
| **Functions** | Formulas on attributes, variables and `now` |
| **Elements**: failure | `failures` on a server |
| **Elements**: material (bill of materials) | An assembly's kit (`assembles`); restocking a queue from a source (`restocks`, `reorder_point`) |
| **Elements**: tally, state and output statistics | Built-in results, and the model's [measures](../models.md#measures-measures): the time between two points, parts through an object, parts in some objects together |
| **Elements**: timer, monitor | None |
| **Input parameters** (sample size error, response sensitivity) | Fitting a distribution to data: `simulancer fit` and *Fit from data…* on the Modeling page, or the data as they are with `empirical(...)` ([Using observed data](../models.md#using-observed-data)). Sample size error and response sensitivity: not yet |
| Your own objects (subclassed or built from processes) | None: models use the built-in objects; the [templates](../getting-started.md) are the starting points |

### Experiments and results

| Simio | SimuLancer |
|---|---|
| Experiment **controls** | Decisions: a number with limits, or named options, set per scenario on the Simulation page |
| Experiment **scenarios** | Scenarios, compared in pairs on common random numbers, in the CLI (`compare`) and on the Simulation page |
| **Responses** | Every object reports its measures; the project's key results are the ones the pages and checks look at first |
| Responses with lower and upper bounds | Expected results (`expect:` with `at_least` and `at_most`), checked on every run and by `simulancer test`, which fails when one isn't met ([Expected results](../models.md#expected-results-expect)) |
| Replications required, confidence level | `replications`, at 95%. The **Replications check** says how many would make the key results as precise as `precision` asks |
| Warm-up period | `warmup`; the **Warm-up check** says whether it's long enough and suggests one |
| **SMORE** plots | Each result's 95% interval in the report, and comparisons that say in words what changed. No box-and-percentile plot per scenario |
| **Subset selection**, the KN add-in, **OptQuest** | **Try every value** on the Simulation page runs every value of one decision (up to 12) on common random numbers and says which does best, with intervals adjusted for the multiple comparisons ([Decisions on the Simulation page](../scenarios.md#decisions-on-the-simulation-page)). **Find the best values…** runs every combination of two decisions and selects the best with KN, as Simio's add-in does, adding replications in stages only to the combinations still in the running ([Finding the best values](../methods/comparisons.md#finding-the-best-values)), and searches three to six decisions locally, one step of one decision at a time. No global search, and no objective with constraints (#159) |
| **Pivot grid** | `summary.json` (every measure with its interval) and `replications.csv` or `replications.parquet` (one row per replication and measure), for a spreadsheet, pandas, R or DuckDB |
| Logs and the trace | The event log (`outputs.event_log: jsonl` or `parquet`, replication 1); the animation replays the JSON Lines one |
| Reports and dashboards | The run's report and the Simulation page |
| 3D animation | 2D animation of the event log |
| Gantt charts, planning and scheduling | None: SimuLancer is for design decisions, not for daily schedules |


## Moving a model over

There's no importer. One would have to be written and tested against real exported projects.

Rebuild the model object by object with the tables above, starting from the template closest to it (**New project** on the projects page). Then compare its results with the Simio model's on the same inputs. The two won't match number for number, since the random numbers differ, but their confidence intervals should overlap. Where they don't, one of the two models does something the other doesn't.

## Sources

Checked on 2026-11-28. Prices change: if one here is out of date, [open an issue](https://github.com/SimuLancer/simulancer/issues).

- Simio: [academic licensing](https://www.simio.com/academic-licensing/) (free, equivalent to RPS, non-commercial), [commercial download](https://www.simio.com/commercial-download-simio) (Trial, Academic and Student models don't open in commercial versions), [trial edition](https://www.simio.com/trial-edition-download) (30 days, models tied to the machine), [installing on a Mac](https://myaccount.simio.com/articles/KB_SoftwareBestPractices/How-to-Install-Simio-on-a-Mac-26-6-2024) (checked on 2026-11-25).
- Simio price and deployment estimates: [Software Finder](https://softwarefinder.com/manufacturing-software/simio) (October 2026), which bases them on "publicly available third-party information and industry benchmarks".
- ExtendSim: [pricing](https://extendsim.com/products/purchase/pricing).
- SIMUL8, ProModel and AnyLogic Professional: [Checkthat.ai's AnyLogic pricing comparison](https://checkthat.ai/brands/anylogic/pricing) (July 2026), which gives no source for them.
- AnyLogic training: [a public course with its price](https://www.anylogic.com/resources/training-events/anylogic-training-simwell-apac-december-2026).
