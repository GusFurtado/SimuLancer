# Switching from Plant Simulation

Siemens' Tecnomatix Plant Simulation is widely used in the automotive industry and in large plants. It descends from SiMPLE++, models with objects from its libraries (sources, single and parallel stations, buffers, lines, assembly stations, workers, transporters) connected in a frame, and adds logic in Methods written in SimTalk, its own language. It belongs to Siemens' Tecnomatix suite, next to its tools for process planning and robotics, and comes in a newer form, Plant Simulation X, sold as a subscription.

This page is for people deciding whether to keep paying for it. It covers how Plant Simulation is sold, what it costs, where it gets in the way, what changes when you switch to SimuLancer and what you give up. Then it maps Plant Simulation's concepts onto SimuLancer's, for whoever rebuilds the models. The general case is in [Why open source](index.md); this page is the Plant Simulation-specific part.

## How Plant Simulation is sold

- **Published prices, by model size.** Plant Simulation X is a subscription per named user, for one or three years, and its tiers differ mainly in how many objects a model may have:

  | Plant Simulation X | Model size | 1 year | 3 years |
  |---|---|---|---|
  | Essentials | up to 500 objects | US$ 5,278.80 | US$ 15,836.40 |
  | Standard | up to 4,000 objects | US$ 13,216.80 | US$ 39,650.40 |
  | Advanced | unlimited, plus cost and energy analyzers and a sequential sampler | US$ 26,327.76 | US$ 78,983.28 |
  | Runtime | runs and changes existing models, doesn't build them | US$ 2,632.80 | US$ 7,898.40 |

  A Value Stream Mapping library is an add-on on top of Standard or Advanced. Siemens describes Plant Simulation X as software as a service. Classic Tecnomatix Plant Simulation goes through Siemens' sales and partners.
- **A free student edition** for students at schools, colleges and universities: up to 80 objects, for private use only, never for industrial projects or paid work. Academic licenses with more capability are sold to schools at a discount.
- **A 30-day trial.**
- **Windows only.** The student edition, like the classic product, installs on a Windows PC.

## What it costs

Plant Simulation is one of the few commercial tools with published prices, so the worksheet uses them. Model size decides the tier: Essentials' 500 objects fit a cell or a small line, so a team that models plants needs Standard or Advanced.

### A worksheet: three modelers, three years

A typical team: three engineers who build models, and fifteen managers and analysts who use the results. All figures in US$, over three years.

| Item | Plant Simulation X | SimuLancer |
|---|---|---|
| Licenses for 3 modelers | 118,951 to 236,950 (3 seats of Standard or Advanced, 3-year terms) | 0 |
| People who only use the results | Reports and slides from the modelers, or Runtime seats: 118,476 for 15 people over 3 years | 0: a browser, on the [Simulation page](../scenarios.md#decisions-on-the-simulation-page) |
| Computers | 3 Windows workstations, about 4,500 to 9,000 (more on Macs: a virtual machine and a Windows license each) | One small server or VM for everyone, about 0 to 2,000 (or an existing one) |
| Training | Courses from Siemens or partners, about 1,500 per person | The docs, the [tutorial](../tutorial.md) and the templates |
| Running more replications at once | Limited by the workstation | Every core of the server, at no cost |
| **Total, without Runtime seats** | **about 128,000 to 250,000** | **about 0 to 2,000** |

What the worksheet leaves out:

- **People's time**, the largest cost with either tool. Building and validating a model takes the same thinking in both. Rebuilding existing Plant Simulation models in SimuLancer is a one-time cost on top, covered at the [end of this page](#moving-a-model-over).
- **Support and consultants.** Plant Simulation comes with Siemens' or a partner's support while you pay. SimuLancer has no paid support: you get the source, the docs and the [issue tracker](https://github.com/SimuLancer/simulancer/issues).

The training figure is AnyLogic's published price for a public course, used as a reference. The workstation range is our estimate for a Windows machine able to run Plant Simulation's 3D. The server range assumes a small machine is enough, which the [benchmarks](../performance.md) support.

## Where Plant Simulation gets in the way

- **Paying by model size.** A model that grows past 500 or 4,000 objects needs a higher tier, and the student edition stops at 80, so students learn on toy models.
- **Model files only Plant Simulation opens.** A model is a `.spp` file. You can't read it outside Plant Simulation, compare two versions as text or review a change before it's used.
- **Logic in SimTalk.** Anything the objects' dialogs don't cover is a Method in SimTalk, Plant Simulation's own language. Large models carry many Methods, called from objects' entrance and exit controls, and the skill works only in Plant Simulation.
- **Windows workstations.** Every modeler needs a Windows machine; on a Mac, a virtual machine.
- **Results reach people through the modelers.** Someone who wants to try a scenario needs at least a Runtime seat, or asks a modeler.
- **Lock-in.** Models, Methods and libraries work only in Plant Simulation, and the tiers and the move to subscriptions are Siemens' to change.

## What changes with SimuLancer

| Plant Simulation | SimuLancer |
|---|---|
| Subscriptions priced by model size, named users | No licenses, no limit on model size: MIT or Apache-2.0 |
| Windows workstation per modeler | One Linux server (or Docker image) for everyone; Windows and macOS builds too |
| `.spp` files | YAML text, reviewed and versioned in git like code |
| SimTalk Methods, controls on objects | No scripting language: the model is data, plus a small formula language |
| Runtime seats for people who use the results | Managers open the Simulation page, set the decisions and compare scenarios themselves, in plain language |
| ExperimentManager | Decisions on the Simulation page; key results with a precision check; warm-up check on every run |
| GAWizard (genetic algorithms) | **Try every value** for one decision; **Find the best values** of up to six, with KN (every combination of two, a local search beyond) |
| Bottleneck Analyzer | Where each server's time goes, and the [V-graph](../methods/v-graph.md) of a serial line: the bottleneck by rates and by the run, each buffer in time of its output, and whether it covers the stops beside it |

## What you give up

- **3D** and the Tecnomatix suite around it: CAD import, robotics and process planning in the same data. SimuLancer animates in 2D.
- **SimTalk.** SimuLancer's logic is attributes, variables, formulas, routing rules, signals and held queues; there's no process language, and the model language grows a step at a time as real models need it ([#103](https://github.com/SimuLancer/simulancer/issues/103)).
- **Libraries** for workers with footpaths and work places, transporters on tracks, turntables and transfer stations, fluids, and value stream maps.
- **Energy analysis**, and costs as detailed as the Cost Analyzer's. SimuLancer has [costs](../models.md#costs) per object and per part, worked out from what the run measures.
- **Tables read and written during a run** (TableFile). SimuLancer reads columns of CSV files kept with the project ([Using observed data](../models.md#using-observed-data)), but doesn't write during a run.
- **Optimization** as broad as the GAWizard's: SimuLancer searches up to six decisions locally, one step at a time, for one key result. There's no global search, and no objective with constraints such as the least cost with throughput at least 60 /h yet ([#159](https://github.com/SimuLancer/simulancer/issues/159)).
- **Interfaces** to PLCs and plant systems: OPC UA, MQTT, PLCSIM Advanced, SIMIT. SimuLancer has an [HTTP API](../api.md) and result files.
- **Maturity.** A vendor with support, courses and consultants. SimuLancer is young, has one maintainer, and its model format can still change.

If your models depend on SimTalk, worker paths or the Tecnomatix suite, SimuLancer isn't a replacement yet. Most line, cell and buffer-sizing models don't.

## Plant Simulation's concepts in SimuLancer

Most of what a Plant Simulation modeler knows carries over. Mobile units move through stations and buffers connected in a frame, wait for room and for workers, and the answers come from the ExperimentManager's replications. Thinking in lines, buffers and bottlenecks is SimuLancer's home ground.

The biggest difference is where parts wait:

- **Plant Simulation** keeps them in Buffer objects, and in stations that hold a finished part until the successor takes it.
- **SimuLancer** keeps them in the connections between objects. A queue *is* a connection, with its capacity and order, and a conveyor is a connection with a length and a speed. A finished part that can't leave stays in the server's slot, as in a blocked SingleProc.

### Words

| Plant Simulation | SimuLancer |
|---|---|
| Mobile unit (MU): Entity | Part (`parts: { one: car body, many: car bodies }` renames them for people) |
| MU name, MU class | Part type (`entities`), with how it's drawn in the layout |
| User-defined attribute of an MU | Attribute (`attributes`, at most 8 per model, numbers or times) |
| Global Variable | Variable (`variables`), set by `sets` and read by formulas and held queues |
| Frame | The model, drawn on the Modeling page's diagram |
| EventController: end and statistics start | `experiment: run_length, warmup` |
| Experiment's observations (replications) | `experiment: replications` |
| Times in the dialogs (`1:30` for 1 min 30 s) | Every time carries its unit (`"90 s"`); `units: { time: min }` sets a default |
| Random number streams per object | Streams named after objects, so a change to one object doesn't shift another's random numbers |

### Material flow objects

| Plant Simulation | SimuLancer | Notes |
|---|---|---|
| **Source** | Source | `interarrival`; `arrivals_per_hour` by time of day; `arrival_times` from a data file (a delivery table); `group`; a mix of types (`creates: { a: 0.3, b: 0.7 }`); a `schedule` |
| **SingleProc** | Server | `process_time` (one, or one per part type) |
| **ParallelProc** | Server with a `capacity` | Parts processed at the same time |
| Setup time (on a change of MU name) | `changeover` | One setup for any change of type, or one per change (`standard->premium: "8 min"`) |
| Failures: availability and MTTR | `failures` with `uptime` and `downtime` | Availability A and MTTR give a mean uptime of MTTR × A / (1 − A): 95% and 10 min make 190 min. `counts: busy_time` or `clock_time` |
| **Buffer** | Queue with a `capacity` | A buffer's dwell time: a conveyor with that travel time, or a server in between |
| **PlaceBuffer** | Queue (`first_in`) | |
| **Sorter** | Queue with an `order` | Lowest or highest of an attribute, or by type |
| **Store** | Queue, kept stocked by a source (`restocks`, `reorder_point`, `lead_time`) | No places or storage strategies |
| **Line** (accumulating) | Conveyor | Length, speed and spacing; parts queue at the end |
| **Line** (not accumulating) | Conveyor with `type: non_accumulating` | The whole belt stops while the part at its end can't leave |
| **AssemblyStation** | Assembly (`assembles`, `makes`) | A kit of given types becomes one new part. Mounted parts can't be dismantled again |
| **DismantleStation** | `splits_into` | Each finished part becomes N parts of another type |
| Batch processing (a station taking several MUs) | `batch` | Processed together, then leave one by one |
| **Drain** | Sink | Throughput and time in system per sink, and per part type |
| **Connector** | Queue or conveyor | Every connection in SimuLancer is one of them, or a transport |
| **FlowControl**, exit strategy | `output` rule | Cyclic → `round_robin`; percentage → `probability`; MU name → `by_type`; attribute or condition → `by_condition`; first free successor → `first_available`; fewest MUs → `shortest_queue` |
| A station with several predecessors | `input` rule | `first_come`, `priority` (by connection) or `round_robin` |

### Resources and transport

| Plant Simulation | SimuLancer | Notes |
|---|---|---|
| **Worker**, **WorkerPool**, **Broker** | Resource (`needs`), drawn as people | Units held while a server processes. Workers don't walk footpaths: the animation shows them moving, but walking takes no time in the model |
| An MU keeping a worker or carrier between stations | `takes` and `gives_back` | Pallets, skids, kanban cards ([Kanban line template](../guides/templates.md)) |
| **Transporter** on a **Track**, AGV | Vehicles and transports | A fleet with `count`, `speed`, `load_time`, `unload_time` and a `home`; on demand, one part per trip, with distances per transport |
| **ShiftCalendar** | Schedules (`shifts`, `days`); a server's or resource's `capacity` by time of day | |
| Turntable, TurnPlate, Transfer station | A server with the handling time, or a conveyor | |
| Fluids | None | |

### Methods and data

| Plant Simulation | SimuLancer |
|---|---|
| **Method** (SimTalk), entrance and exit controls | `sets` on a source, server or sink: attributes and variables from formulas. No general logic |
| **Generator** (a Method called on a clock) | None |
| A Method waiting for a condition (`waituntil`) | A queue's `hold: { until: "..." }` on variables, or `hold: { signal: ... }` |
| **TableFile** | Values per part type in the model; columns of data files for distributions and arrival times |
| Statistics on objects, **Chart** | Built-in results, and the model's [measures](../models.md#measures-measures): the time between two points, parts through an object, parts in some objects together |
| **Bottleneck Analyzer**, **Sankey diagram** | Where each server's time goes; the [V-graph](../methods/v-graph.md) of a serial line |
| Cost Analyzer | [Costs](../models.md#costs): rates on objects, the model's total cost and cost per part |

### Experiments and results

| Plant Simulation | SimuLancer |
|---|---|
| **ExperimentManager** (input values, output values) | Decisions (a number with limits, or named options) and key results; scenarios on the Simulation page compared in pairs on common random numbers; `simulancer compare` in the CLI |
| Observations per experiment, confidence intervals | `replications`, at 95%. The **Replications check** says how many would make the key results as precise as `precision` asks |
| Statistics start (warm-up) | `warmup`; the **Warm-up check** says whether it's long enough and suggests one |
| **GAWizard**, neural networks | **Find the best values…**: every combination of two decisions with KN, or a local search over three to six ([Finding the best values](../methods/comparisons.md#finding-the-best-values)). No global search, and no objective with constraints (#159) |
| Reports, exported tables | The report; `summary.json`, `replications.csv` or `replications.parquet`, and the event log |
| 3D view | 2D animation of the event log, in the browser |
| Expected values checked by hand | Expected results (`expect:`), checked on every run and by `simulancer test` in CI ([Expected results](../models.md#expected-results-expect)) |

## Moving a model over

There's no importer. One would have to be written and tested against real exported models.

Rebuild the model object by object with the tables above, starting from the template closest to it (**New project** on the projects page). Failures given as availability and MTTR convert as the table says. Then compare its results with the Plant Simulation model's on the same inputs. The two won't match number for number, since the random numbers differ, but their confidence intervals should overlap. Where they don't, one of the two models does something the other doesn't.

## Sources

Checked on 2026-12-04. Prices change: if one here is out of date, [open an issue](https://github.com/SimuLancer/simulancer/issues).

- Plant Simulation X tiers, limits and prices (subscription, named user; shown in US$ from the United States, in euros from Europe: €4,859.21, €12,166.25, €24,235.07 and €2,423.53 for one year): [Essentials](https://www.siemens.com/en-us/products/tecnomatix/offerings/plant-simulation-x-essentials/), [Standard](https://www.siemens.com/en-us/products/tecnomatix/offerings/plant-simulation-x-standard/), [Advanced](https://www.siemens.com/en-us/products/tecnomatix/offerings/plant-simulation-x-advanced/) and [Runtime](https://www.siemens.com/en-us/products/tecnomatix/offerings/plant-simulation-x-runtime/). The interfaces (ActiveX, C, MQTT, ODBC, OPC UA, PLCSIM Advanced, SIMIT, SQL, Socket) and the Runtime's GA optimization and neural networks are from the same pages.
- Student edition (80 objects, private use, Windows): [student download](https://resources.sw.siemens.com/en-US/download-tecnomatix-plant-simulation-student-software). The 30-day trial: [Siemens' Tecnomatix blog](https://blogs.sw.siemens.com/tecnomatix/try-tecnomatix-plant-simulation-software-free-for-30-days).
- `.spp` files and SiMPLE++: [Plant Simulation's help, Setting Plant Simulation Up](https://docs.plm.automation.siemens.com/content/plant_sim_help/15/plant_sim_all_in_one_html/en_US/tecnomatix_plant_simulation_help/setting_up_and_starting/setting_plant_simulation_up.html).
- AnyLogic training: [a public course with its price](https://www.anylogic.com/resources/training-events/anylogic-training-simwell-apac-december-2026).
