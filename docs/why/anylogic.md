# Switching from AnyLogic

AnyLogic is one of the most widely used simulation tools, and the best known of those that mix methods. One model can mix discrete events, agents and system dynamics, and everything is Java underneath: blocks of its Process Modeling Library (Source, Queue, Delay, Service, Seize, Release, Hold...), statecharts, and code in any field. Libraries add material handling, pedestrians, rail, road traffic and fluids, and AnyLogic Cloud runs models in the browser.

This page is for people deciding whether to keep paying for it, or whether to use SimuLancer for the process models. It covers how AnyLogic is sold, what it costs, where it gets in the way, what changes when you switch to SimuLancer and what you give up. Then it maps AnyLogic's concepts onto SimuLancer's, for whoever rebuilds the models. The general case is in [Why open source](index.md); this page is the AnyLogic-specific part.

**SimuLancer replaces only part of AnyLogic.** It's a discrete event simulator: lines, cells, warehouses and services as a flow of parts through objects. Agent-based and system dynamics models have no counterpart in SimuLancer, and won't.

## How AnyLogic is sold

- **Price on request.** AnyLogic doesn't publish prices. The purchase page asks for the number of licenses and the options wanted, and sales sends a quote.
- **Three editions.**
  - **Personal Learning Edition (PLE):** free, for evaluation and personal learning only. Limited to 10 agent types, 5 hours of model time and 50,000 agents, and without the Git add-on.
  - **University Researcher:** for public research at universities.
  - **Professional:** for business use.
- **Options priced on top**, on the quote: OptQuest for optimization experiments, OptQuest inside exported models, standalone export of models as Java applications, and AnyLogic Private Cloud.
- **Perpetual licenses with maintenance.** A purchase includes a year of maintenance (upgrades and support), which can be renewed when it ends.
- **AnyLogic Cloud.** AnyLogic Online runs, shares and edits models in the browser. Private Cloud runs them on your own servers, in tiers by cores and parallel runs (Lite up to 16, Pro up to 64, Enterprise unlimited), but models are still built in the desktop program.
- **Windows and macOS.** Linux runs, but isn't guaranteed.

## What it costs

AnyLogic's prices aren't published, so the figures below come from third parties. Ask for a quote and put it in the worksheet instead.

- **Professional:** an undated price list shared online puts a perpetual license at US$ 12,390 to 18,990, depending on how many are bought, with the first year of maintenance included. A comparison site uses US$ 18,990 per seat.
- **Maintenance after the first year:** the same comparison site estimates 15 to 20% of the license a year.
- **University Researcher:** the same price list gives US$ 3,550 to 4,250.

The worksheet uses US$ 12,390 to 18,990 per seat, plus 15 to 20% a year of maintenance from the second year.

### A worksheet: three modelers, three years

A typical team: three engineers who build models, and fifteen managers and analysts who use the results. All figures in US$, over three years.

| Item | AnyLogic Professional | SimuLancer |
|---|---|---|
| Licenses for 3 modelers | 37,170 to 56,970 (3 perpetual seats) | 0 |
| Maintenance, years 2 and 3 | 11,151 to 22,788 (15 to 20% a year) | 0 |
| People who only use the results | Exported applications, AnyLogic Cloud, or reports from the modelers | 0: a browser, on the [Simulation page](../scenarios.md#decisions-on-the-simulation-page) |
| Computers | 3 workstations, about 4,500 to 9,000 | One small server or VM for everyone, about 0 to 2,000 (or an existing one) |
| Training | AnyLogic's public courses, about 1,500 per person | The docs, the [tutorial](../tutorial.md) and the templates |
| Running more replications at once | Limited by the workstation, or AnyLogic Cloud | Every core of the server, at no cost |
| **Total, without Cloud or OptQuest** | **about 57,000 to 93,000** | **about 0 to 2,000** |

What the worksheet leaves out:

- **People's time**, the largest cost with either tool. Building and validating a model takes the same thinking in both. Rebuilding existing AnyLogic models in SimuLancer is a one-time cost on top, covered at the [end of this page](#moving-a-model-over).
- **OptQuest, standalone export and Private Cloud**, priced on the quote.
- **Support.** AnyLogic comes with the vendor's support while maintenance is paid. SimuLancer has no paid support: you get the source, the docs and the [issue tracker](https://github.com/SimuLancer/simulancer/issues).

The training figure is AnyLogic's published price for a public course. The workstation range is our estimate. The server range assumes a small machine is enough, which the [benchmarks](../performance.md) support.

## Where AnyLogic gets in the way

- **Java everywhere.** Any field can hold Java code: a delay's time, a block's callback, a function. That's AnyLogic's power, and also why a model is hard to read: its behavior is spread across hundreds of small fields, and a reviewer needs to know Java and AnyLogic's API.
- **Model files are XML, but not meant for people.** `.alp`, or `.alpx` split into files, can go into Git (the Git add-on isn't in the free edition), but a diff shows AnyLogic's internal structure and embedded code, not a change a manager can review.
- **Sharing results goes through AnyLogic.** People who use the results need an exported application (an option on the quote), AnyLogic Cloud, or the modelers' reports.
- **A free edition only for learning.** The PLE's limits and terms rule out real work, so building or running a real model needs a license.
- **Lock-in.** Models, Java code against AnyLogic's API, and the skill work only in AnyLogic.

## What changes with SimuLancer

| AnyLogic | SimuLancer |
|---|---|
| Quote, perpetual license, maintenance, options | No licenses: MIT or Apache-2.0 |
| Windows or macOS workstation per modeler | One Linux server (or Docker image) for everyone; Windows and macOS builds too |
| `.alp` / `.alpx` with embedded Java | YAML text, reviewed and versioned in git like code |
| Java in fields, callbacks and functions | No scripting language: the model is data, plus a small formula language |
| AnyLogic Cloud or exported applications for people who use the results | Managers open the Simulation page, set the decisions and compare scenarios themselves, in plain language |
| Parameter variation, Monte Carlo and compare-runs experiments | Decisions on the Simulation page; key results with a precision check; warm-up check on every run |
| OptQuest | **Try every value** for one decision; **Find the best values** of up to six, with KN (every combination of two, a local search beyond) |
| Private Cloud on your servers, priced by cores | The same server runs everything, with every core, at no cost |

## What you give up

- **Agent-based and system dynamics modeling**, and mixing them with discrete events. SimuLancer is discrete events only.
- **Java.** SimuLancer's logic is attributes, variables, formulas, routing rules, signals and held queues; there's no process language, and the model language grows a step at a time as real models need it ([#103](https://github.com/SimuLancer/simulancer/issues/103)).
- **Statecharts, events and dynamic events.**
- **The libraries:** pedestrians, rail, road traffic, fluids, and the Material Handling Library's conveyor networks, cranes, robots and free-space AGVs.
- **3D and GIS maps.** SimuLancer animates in 2D, on its own drawing.
- **Databases and Excel read and written during a run.** SimuLancer reads columns of CSV files kept with the project ([Using observed data](../models.md#using-observed-data)), but doesn't write during a run.
- **Calibration and sensitivity experiments**, and **optimization** as broad as OptQuest's: SimuLancer searches up to six decisions locally, one step at a time, for one key result. There's no global search, and no objective with constraints yet ([#159](https://github.com/SimuLancer/simulancer/issues/159)).
- **Maturity.** A vendor with support, courses and a large community. SimuLancer is young, has one maintainer, and its model format can still change.

If your models are agent-based, system dynamics, or depend on Java, SimuLancer isn't a replacement. Process models built from the Process Modeling Library's blocks often are.

## AnyLogic's concepts in SimuLancer

A process model built from the Process Modeling Library carries over well. Agents flow through a flowchart of blocks, wait in queues, seize resources from pools, and the answers come from experiments, with runs compared side by side.

The biggest difference is how the flowchart is drawn:

- **AnyLogic** puts each step in its own block: a Queue, then a Seize, then a Delay, then a Release.
- **SimuLancer** puts them in objects. A server holds the waiting place (the queue in front of it, a connection), the resource units it needs and the process time. A whole Queue → Seize → Delay → Release chain, or a Service block, is one server.

### Words

| AnyLogic | SimuLancer |
|---|---|
| Agent flowing through a process (an agent type) | Part (`parts: { one: patient, many: patients }` renames them for people) and part type (`entities`) |
| Parameter or variable of the flowing agent | Attribute (`attributes`, at most 8 per model, numbers or times) |
| Variable of Main | Variable (`variables`), set by `sets` and read by formulas and held queues |
| Parameter of Main | A value in the model; **⚑ Make this a decision** turns it into a control people set on the Simulation page |
| Main's flowchart | The Modeling page's diagram |
| Model time units | Every time carries its unit; `units: { time: min }` sets a default |
| Random number generator and seed | `experiment: seed`; streams named after objects, so a change to one object doesn't shift another's random numbers |

### Process Modeling Library

| AnyLogic block | SimuLancer | Notes |
|---|---|---|
| **Source** | Source | `interarrival`; a rate schedule → `arrivals_per_hour` by time of day; an arrival table → `arrival_times` from a data file; agents per arrival → `group` |
| **Sink** | Sink | Throughput and time in system per sink, and per part type |
| **Queue** | Queue | `capacity`; ordering: FIFO → `first_in`, LIFO → `last_in`, priority → lowest or highest of an attribute, or by type; timeout → `patience` |
| **Service** | Server with `needs` | Process time, resource units held while processing, and the queue in front |
| **Delay** | Server with a `capacity` | A Delay with unlimited capacity: a server with a large capacity, or a conveyor for a travel time |
| **Seize**, **Release** around a Delay | `needs` on the server | |
| **Seize** in one place, **Release** later | `takes` and `gives_back` | A part keeps units between two servers: beds, carts, kanban cards ([Kanban line template](../guides/templates.md)) |
| **ResourcePool** | Resource | `capacity`, a `schedule`, `capacity` by time of day, and `order` for servers waiting on it |
| **Downtime** | `failures` | `uptime` and `downtime` distributions; `counts: busy_time` or `clock_time` |
| **SelectOutput** (probability) | `output: { rule: probability, weights }` | |
| **SelectOutput** (condition), **SelectOutput5** | `output: { rule: by_condition, routes }` or `by_type` | Conditions on attributes, variables, the part type and `now` |
| **Hold** | A queue's `hold` | `hold: { signal: ... }` waits for a signal sent by a source, server or sink; `hold: { until: "..." }` waits for a condition on variables |
| **RestrictedAreaStart**, **RestrictedAreaEnd** | Resources parts carry (a CONWIP card), or a hold on a variable | |
| **Batch**, **Unbatch** | `batch` | Processed together, then leave one by one |
| **Combine**, **Assembler** | Assembly (`assembles`, `makes`) | A kit of given types becomes one new part |
| **Split** | `splits_into` | Each finished part becomes N parts of another type |
| **Match** | Not yet | An assembly takes any parts of the kit's types, not matching ones |
| **TimeMeasureStart**, **TimeMeasureEnd** | A measure with `from` and `to` ([Measures](../models.md#measures-measures)) | |
| **Conveyor** (Process Modeling Library) | Conveyor | Length, speed and spacing; accumulating or not |
| **Pickup**, **Dropoff**, **MoveTo** | Not yet | |
| `onEnter`, `onExit` actions | `sets` on a source, server or sink: attributes and variables from formulas | |

### Material handling and other libraries

| AnyLogic | SimuLancer |
|---|---|
| Material Handling conveyors (networks, turntables, transfers) | Conveyors between objects, without networks |
| Transporter fleets (AGVs on paths or in free space) | Vehicles and transports: a fleet on demand, one part per trip, with distances per transport |
| Storage, cranes, jib cranes, robots, lifts | Not yet; a queue with a capacity, or a server with the handling time, can stand in |
| Pedestrian, Rail, Road Traffic, Fluid libraries | None |
| Agent-based models, statecharts, system dynamics | None |

### Experiments and results

| AnyLogic | SimuLancer |
|---|---|
| **Simulation** experiment | `simulancer run`, or **Run** on the Modeling page |
| **Parameter variation** | **Try every value** of a decision on the Simulation page, on common random numbers |
| **Monte Carlo**, replications | `replications`, at 95%. The **Replications check** says how many would make the key results as precise as `precision` asks |
| **Compare runs** | Scenarios compared in pairs on common random numbers, with each difference's interval and a verdict in words |
| **Optimization** (OptQuest) | **Find the best values…**: every combination of two decisions with KN, or a local search over three to six ([Finding the best values](../methods/comparisons.md#finding-the-best-values)) |
| **Sensitivity analysis** | **Try every value** of one decision |
| **Calibration** | No automatic calibration; `observed:` says whether the model agrees with what the real system did ([Validating your model](../methods/model-validation.md)) |
| Warm-up, written into the experiment | `warmup`; the **Warm-up check** says whether it's long enough and suggests one |
| Datasets, statistics, charts on the canvas | The report, and `summary.json`, `replications.csv` or `replications.parquet` |
| AnyLogic Cloud | The Simulation page, on your own server |
| Exported Java application | The `simulancer` binary or the Docker image, and the [Python package](https://simulancer.github.io/simulancer-python/) |

## Moving a model over

There's no importer. AnyLogic's XML (`.alpx`) would be the place to start, but the Java in its fields can't be translated automatically, so one would cover only models made of plain blocks.

Rebuild the process model block by block with the tables above, merging Queue → Seize → Delay → Release chains into servers, and starting from the template closest to it (**New project** on the projects page). Then compare its results with the AnyLogic model's on the same inputs. The two won't match number for number, since the random numbers differ, but their confidence intervals should overlap. Where they don't, one of the two models does something the other doesn't.

## Sources

Checked on 2026-12-04, except where noted. Prices change: if one here is out of date, [open an issue](https://github.com/SimuLancer/simulancer/issues).

- Editions and the quote's options (Personal Learning Edition, University Researcher, Professional; OptQuest, standalone export, Private Cloud): [AnyLogic's purchase page](https://www.anylogic.com/purchase/).
- PLE limits, system requirements, model formats and the Git add-on, checked on 2026-11-25: [editions](https://anylogic.help/anylogic/ui/editions.html), [system requirements](https://anylogic.help/anylogic/ui/system-requirements.html), [model formats](https://anylogic.help/anylogic/ui/model-formats.html), [Git add-on](https://anylogic.help/advanced/teamwork/git/about.html).
- Maintenance (a year included, renewable): [AnyLogic support services](https://anylogic.help/anylogic/ui/support-services.html).
- AnyLogic Online and Private Cloud tiers: [AnyLogic Cloud](https://www.anylogic.com/features/cloud/).
- Prices: an undated AnyLogic price list shared [on Scribd](https://www.scribd.com/document/428955164/Prices-AnyLogic-USD-pdf), and [Checkthat.ai's AnyLogic pricing page](https://checkthat.ai/brands/anylogic/pricing) (US$ 18,990 per seat, maintenance of 15 to 20% a year), neither from AnyLogic.
- AnyLogic training: [a public course with its price](https://www.anylogic.com/resources/training-events/anylogic-training-simwell-apac-december-2026).
