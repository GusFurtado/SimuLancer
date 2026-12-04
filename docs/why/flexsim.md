# Switching from FlexSim

FlexSim is a commercial simulation tool for manufacturing, warehousing, material handling and healthcare, known for its 3D. A model is built by dropping 3D objects in a scene (sources, queues, processors, conveyors, racks, operators, transporters) and connecting their ports. Logic beyond the objects' own options goes in Process Flow, a flowchart of tokens, and in FlexScript, its scripting language. FlexSim belongs to Autodesk, which announced the acquisition in October 2023 and ties it to its factory design tools (AutoCAD, Inventor, Revit).

This page is for people deciding whether to keep paying for it. It covers how FlexSim is sold, what it costs, where it gets in the way, what changes when you switch to SimuLancer and what you give up. Then it maps FlexSim's concepts onto SimuLancer's, for whoever rebuilds the models. The general case is in [Why open source](index.md); this page is the FlexSim-specific part.

## How FlexSim is sold

- **Price on request.** Neither FlexSim nor Autodesk publishes a price. Commercial licenses go through sales or resellers.
- **License types by what they allow.**
  - **Express** is what an unlicensed installation runs: up to 30 3D objects and 35 Process Flow activities, for evaluating and viewing models.
  - **Runtime** runs models without building them.
  - **Student** allows 100 objects and 250 activities.
  - **Educational** and **Enterprise** have no limits; Educational is for teaching only.
- **A 30-day trial** of the full product.
- **Licenses move to Autodesk.** From version 2027, Autodesk handles FlexSim's licensing, with Autodesk accounts.
- **Windows only.** FlexSim needs 64-bit Windows (Windows on ARM isn't supported), a fast processor and 16 GB of memory or more. On a Mac, it runs inside a Windows virtual machine or through Boot Camp.

## What it costs

FlexSim's price isn't published, so the figures below come from resellers and third parties. Ask for a quote and put it in the worksheet instead.

- **Resellers** list a one-year standalone subscription at about US$ 6,000 per user, without support, training or consulting. One adds support at US$ 195 or 595 per user per year.
- **A third-party comparison** reports a vendor list price of US$ 21,800 a year for a commercial subscription, or US$ 59,950 perpetual plus US$ 10,900 a year of support. We couldn't confirm it on the vendor's site.

For an order of magnitude, here is what comparable tools cost where a price is known:

| Tool | Price | Where it comes from |
|---|---|---|
| ExtendSim Pro | US$ 1,995 a year per user, or US$ 6,495 perpetual plus US$ 1,299 a year of maintenance | Published by the vendor |
| SIMUL8 | About US$ 6,049 a year per user | Third-party listing |
| ProModel | About US$ 18,500 perpetual | Third-party listing |
| AnyLogic Professional | About US$ 18,990 per seat | Third-party listing |

The worksheet uses US$ 6,000 to 21,800 per seat per year, from the resellers' price to the reported list price.

### A worksheet: three modelers, three years

A typical team: three engineers who build models, and fifteen managers and analysts who use the results. All figures in US$, over three years.

| Item | FlexSim | SimuLancer |
|---|---|---|
| Licenses for 3 modelers | 54,000 to 196,200 (3 seats × 6,000 to 21,800 × 3 years) | 0 |
| People who only use the results | Reports, videos and slides from the modelers, Runtime licenses, or more seats | 0: a browser, on the [Simulation page](../scenarios.md#decisions-on-the-simulation-page) |
| Computers | 3 Windows workstations, about 4,500 to 9,000 (more on Macs: a virtual machine and a Windows license each) | One small server or VM for everyone, about 0 to 2,000 (or an existing one) |
| Training | Courses from FlexSim or partners, about 1,500 per person | The docs, the [tutorial](../tutorial.md) and the templates |
| Running more replications at once | Limited by the workstation | Every core of the server, at no cost |
| **Total** | **about 63,000 to 210,000** | **about 0 to 2,000** |

What the worksheet leaves out:

- **People's time**, the largest cost with either tool. Building and validating a model takes the same thinking in both. Rebuilding existing FlexSim models in SimuLancer is a one-time cost on top, covered at the [end of this page](#moving-a-model-over).
- **Support and consultants.** FlexSim comes with the vendor's or a reseller's support while you pay. SimuLancer has no paid support: you get the source, the docs and the [issue tracker](https://github.com/SimuLancer/simulancer/issues).

The training figure is AnyLogic's published price for a public course, used as a reference. The workstation range is our estimate for a Windows machine that meets FlexSim's recommended processor, memory and graphics. The server range assumes a small machine is enough, which the [benchmarks](../performance.md) support.

## Where FlexSim gets in the way

- **Model files only FlexSim opens.** A model is a `.fsm` file. It can be saved as XML (`.fsx`) for version control, but that is FlexSim's tree of nodes and code, not something a person reviews or another program writes.
- **Logic in three places.** An object's options, Process Flow charts and FlexScript in triggers (OnEntry, OnExit, OnMessage...) all shape behavior. To know what a model does, you read all three. FlexScript and Process Flow are skills that work only in FlexSim.
- **3D first.** Every model is a 3D scene. It's FlexSim's strength with clients, but it takes time to build, needs a capable machine, and can make a model look more certain than its statistics are (see [section 8](index.md#8-animation-used-as-a-substitute-for-rigor) of Why open source).
- **A free edition too small for real work.** Express stops at 30 objects, so building or changing a real model needs a license.
- **Licensing in transition.** From version 2027 licenses are bought and managed through Autodesk accounts.
- **Lock-in.** Models, Process Flows and FlexScript work only in FlexSim.

## What changes with SimuLancer

| FlexSim | SimuLancer |
|---|---|
| Quote, subscriptions, Autodesk accounts | No licenses: MIT or Apache-2.0 |
| Windows workstation per modeler | One Linux server (or Docker image) for everyone; Windows and macOS builds too |
| `.fsm`, or FlexSim's XML | YAML text, reviewed and versioned in git like code |
| Process Flow, FlexScript, triggers | No scripting language: the model is data, plus a small formula language |
| Results reach managers as reports and videos, or each needs a license | Managers open the Simulation page, set the decisions and compare scenarios themselves, in plain language |
| Experimenter with scenarios and performance measures | Decisions on the Simulation page; key results with a precision check; warm-up check on every run |
| Optimizer (OptQuest) | **Try every value** for one decision; **Find the best values** of up to six, with KN (every combination of two, a local search beyond) |
| Dashboards and exported tables | The report; JSON, CSV and Parquet, open in a spreadsheet, pandas, R or DuckDB |
| A line's buffers sized by trial and error | The report's [V-graph](../methods/v-graph.md) for a serial line: the bottleneck, each buffer in time of its output, and whether it covers the stops beside it |

## What you give up

- **3D** and its realism: racks, robots, cranes, elevators and people walking a floor plan. SimuLancer animates in 2D.
- **Process Flow** and **FlexScript**. SimuLancer's logic is attributes, variables, formulas, routing rules, signals and held queues; there's no process language, and the model language grows a step at a time as real models need it ([#103](https://github.com/SimuLancer/simulancer/issues/103)).
- **Task executers with task sequences**: operators that walk, carry and do several jobs in order, robots, cranes and elevators. Resources in SimuLancer don't move, and vehicles carry one part per trip.
- **Conveyor details**: decision points, photo eyes, merges and transfers. SimuLancer's conveyors have a length, a speed and a spacing, and accumulate or not.
- **Warehousing**: racks with slots and storage rules. A queue with a capacity and restocking stands in for a store of goods.
- **The Fluid library**, **A\* navigation**, the **People** module for healthcare, and **emulation** against real PLCs.
- **Global tables** read and written during a run. SimuLancer reads columns of CSV files kept with the project ([Using observed data](../models.md#using-observed-data)), but doesn't write during a run.
- **Optimization** as broad as OptQuest's: SimuLancer searches up to six decisions locally, one step at a time, for one key result. There's no global search, and no objective with constraints such as the least cost with throughput at least 60 /h yet ([#159](https://github.com/SimuLancer/simulancer/issues/159)).
- **Maturity.** A vendor with support, courses and consultants. SimuLancer is young, has one maintainer, and its model format can still change.

If your models depend on task sequences, detailed conveyors or warehousing, SimuLancer isn't a replacement yet. Most line, cell and service models don't.

## FlexSim's concepts in SimuLancer

Most of what a FlexSim modeler knows carries over. Flowitems move through fixed resources connected by ports, wait for room and for operators, and the answers come from the Experimenter's replications, with scenarios compared on the same random numbers.

The biggest difference is where parts wait:

- **FlexSim** keeps them in Queue objects and in each object's content.
- **SimuLancer** keeps them in the connections between objects. A queue *is* a connection, with its capacity and order. A finished part that can't leave stays in the server's slot, as in a FlexSim Processor that is blocked.

### Words

| FlexSim | SimuLancer |
|---|---|
| Flowitem | Part (`parts: { one: box, many: boxes }` renames them for people) |
| Item type (the `Type` label) | Part type (`entities`), with how it's drawn in the layout |
| Label on a flowitem | Attribute (`attributes`, at most 8 per model, numbers or times) |
| Label on an object, global variable | Variable (`variables`), set by `sets` and read by formulas |
| Model parameters | A value in the model; **⚑ Make this a decision** turns it into a control people set on the Simulation page |
| The 3D view | The Modeling page's diagram |
| Run time, warm-up and replications (Experimenter) | `experiment: run_length, warmup, replications` |
| Model units | Every time carries its unit; `units: { time: min }` sets a default |
| Random number streams | Streams named after objects, so a change to one object doesn't shift another's random numbers |

### Objects

| FlexSim | SimuLancer | Notes |
|---|---|---|
| **Source** | Source | `interarrival`; `arrivals_per_hour` by time of day; `arrival_times` from a data file (an arrival schedule); `group` (items per arrival); a mix of types (`creates: { a: 0.3, b: 0.7 }`); a `schedule` |
| **Queue** | Queue | `capacity`; `order` (`first_in`, `last_in`, lowest or highest of an attribute, by type); `patience` for items that give up |
| **Processor** | Server | `process_time` (one, or one per part type), `capacity` (the Processor's maximum content), `schedule` |
| Processor setup time | `changeover` | One setup for any change of type, or one per change (`standard->premium: "8 min"`), like a from-to table |
| Processor operators for setup or processing | `needs` | Units held while processing. Operators used only for the setup: not yet |
| MTBF/MTTR | `failures` | `uptime` and `downtime` distributions; `counts: busy_time` or `clock_time`; `on_failure: resume` or `restart` |
| **MultiProcessor** | Servers in a row | One server per operation |
| **Combiner** (batch) | `batch` | Processed together, then leave one by one |
| **Combiner** (join, pack) | Assembly (`assembles`, `makes`) | A kit of given types becomes one new part. No container to unpack again |
| **Separator** (split, unpack) | `splits_into` | Each finished part becomes N parts of another type |
| **Sink** | Sink | Throughput and time in system per sink, and per part type |
| **Conveyor** (accumulating) | Conveyor | Length, speed and spacing; parts queue at the end |
| **Conveyor** (non-accumulating) | Conveyor with `type: non_accumulating` | The whole belt stops while the part at its end can't leave |
| **Rack**, warehousing | A queue with a `capacity`, kept stocked by a source (`restocks`, `reorder_point`, `lead_time`) | No slots or storage rules |
| **Operator** | Resource (`needs`), drawn as people | The animation shows them walking to the server, but in the model resources don't move and walking takes no time |
| Operator kept with an item between objects | `takes` and `gives_back` | A part keeps units between two servers: pallets, carts, kanban cards ([Kanban line template](../guides/templates.md)) |
| **Transporter**, **AGV** | Vehicles and transports | A fleet with `count`, `speed`, `load_time`, `unload_time` and a `home`; on demand, one part per trip, with distances per transport |
| **Dispatcher** | The nearest idle vehicle; a resource's `order` for servers waiting on it | No custom dispatching rules |
| **Robot**, **Crane**, **Elevator**, **ASRS vehicle** | Not yet | A transport or a server with a process time can stand in |
| **Fluid** objects | None | |

### Ports and routing

| FlexSim | SimuLancer |
|---|---|
| Output ports, input ports | Each connection is a conveyor, queue or transport between two objects |
| Send To Port: by percentage | `output: { rule: probability, weights }` |
| Send To Port: round robin | `output: { rule: round_robin }` |
| Send To Port: first available | `output: { rule: first_available }` |
| Send To Port: shortest queue | `output: { rule: shortest_queue }` |
| Send To Port: by item type | `output: { rule: by_type, routes }` |
| Send To Port: by expression or label | `output: { rule: by_condition, routes }`, with conditions on attributes, variables, the part type and `now` |
| Pull from input ports | `input` rule: `first_come`, `priority` (by connection) or `round_robin` |
| Pull requirement, a gate holding items | A queue's `hold: { until: "..." }` on variables, or `hold: { signal: ... }` |

### Process Flow and data

| FlexSim | SimuLancer |
|---|---|
| **Process Flow** (tokens, Acquire/Release Resource, Delay, Decide, Wait for Event) | No general process logic. The common uses have counterparts: resources held by a server (`needs`) or carried by a part (`takes`, `gives_back`), routing rules, signals and held queues |
| **Zones** (a WIP limit across objects) | Resources parts carry (a CONWIP card), or a hold on a variable |
| **Triggers** (OnEntry, OnExit, OnProcessFinish) in FlexScript | `sets` on a source, server or sink: attributes and variables from formulas |
| **Time Tables** | Schedules (`shifts`, `days`); a server's or resource's `capacity` by time of day |
| **Global Tables** | Values per part type in the model (process time per type, routes by type); columns of data files for distributions and arrival times |
| **Statistics Collectors**, **Calculated Tables** | Built-in results, and the model's [measures](../models.md#measures-measures): the time between two points, parts through an object, parts in some objects together |
| **FlexScript**, the module SDK in C++ | None: models use the built-in objects; the [templates](../getting-started.md) are the starting points |

### Experiments and results

| FlexSim | SimuLancer |
|---|---|
| **Experimenter** scenarios and variables | Decisions (a number with limits, or named options) and scenarios on the Simulation page, compared in pairs on common random numbers; `simulancer compare` in the CLI |
| **Performance measures** | Every object reports its measures; the project's key results are the ones the pages and checks look at first |
| Replications and confidence intervals | `replications`, at 95%. The **Replications check** says how many would make the key results as precise as `precision` asks |
| Warm-up time | `warmup`; the **Warm-up check** says whether it's long enough and suggests one |
| **Optimizer** (OptQuest) | **Find the best values…**: every combination of two decisions with KN, or a local search over three to six ([Finding the best values](../methods/comparisons.md#finding-the-best-values)). No global search, and no objective with constraints (#159) |
| **Dashboards** (state charts, throughput, staytime) | The report: where each server's time goes, queues, conveyors, costs, the V-graph of a line, and every measure with its interval |
| Exporting to Excel | `summary.json`, `replications.csv` or `replications.parquet`, and the event log |
| 3D animation and recorded videos | 2D animation of the event log, in the browser |
| Expected values checked by hand | Expected results (`expect:`), checked on every run and by `simulancer test` in CI ([Expected results](../models.md#expected-results-expect)) |

## Moving a model over

There's no importer. One would have to be written and tested against real exported models; FlexSim's XML format (`.fsx`) would be the place to start.

Rebuild the model object by object with the tables above, starting from the template closest to it (**New project** on the projects page). Then compare its results with the FlexSim model's on the same inputs. The two won't match number for number, since the random numbers differ, but their confidence intervals should overlap. Where they don't, one of the two models does something the other doesn't.

## Sources

Checked on 2026-12-04. Prices change: if one here is out of date, [open an issue](https://github.com/SimuLancer/simulancer/issues).

- FlexSim license types and their limits (Express 30 objects and 35 Process Flow activities, Student 100 and 250, Runtime, Educational, Enterprise): [FlexSim Feature Limitations by License Type](https://forums.autodesk.com/t5/flexsim-knowledge-base/flexsim-feature-limitations-by-license-type/ta-p/13530769) and [License models](https://forums.autodesk.com/t5/flexsim-knowledge-base/license-models/ta-p/13503097), FlexSim's knowledge base. Licensing through Autodesk from version 2027 is from the same knowledge base.
- System requirements (64-bit Windows, no Windows on ARM, processor and memory): [Autodesk's FlexSim product details](https://www.autodesk.com/products/flexsim/product-details) and [Recommended system requirements](https://forums.autodesk.com/t5/flexsim-knowledge-base/recommended-system-requirements/ta-p/13480429). On a Mac: a FlexSim community answer (Windows only; Boot Camp or a virtual machine).
- The acquisition: [Autodesk to acquire FlexSim](https://www.engineering.com/autodesk-to-acquire-flexsim/) (engineering.com) and [ARC Advisory Group](https://www.arcweb.com/blog/autodesk-signs-definitive-agreement-acquire-flexsim), October 2023.
- Reseller price and support tiers: [NexGen Solutions](https://nexgensolutions.com/software/flexsim/). The list price of US$ 21,800 a year or US$ 59,950 perpetual: [RFP.wiki](https://www.rfp.wiki/supply-chain-logistics-transportation/supply-chain-planning-solutions/supply-chain-simulation-software/flexsim), which says it comes from the vendor's purchase page.
- ExtendSim: [pricing](https://extendsim.com/products/purchase/pricing). SIMUL8, ProModel and AnyLogic Professional: [Checkthat.ai's AnyLogic pricing comparison](https://checkthat.ai/brands/anylogic/pricing) (July 2026), which gives no source for them.
- AnyLogic training: [a public course with its price](https://www.anylogic.com/resources/training-events/anylogic-training-simwell-apac-december-2026).
