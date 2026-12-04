<p align="center">
  <img src="assets/readme-banner.webp" alt="SimuLancer" width="100%">
</p>

**Open-source discrete event simulation.**

Models are plain YAML files: you can diff them, review them, test them and run them headless.
A web app draws, runs and animates them, and lets managers compare scenarios in plain
language. Every result comes with a confidence interval, and the engine is checked against
queueing theory on every build.

It is one static binary or one small Docker image, with no database and no license server, so
it runs on a laptop, a CI job or a shared server for the whole team.

[![Release](https://img.shields.io/github/v/release/SimuLancer/simulancer)](https://github.com/SimuLancer/simulancer/releases)
[![CI](https://github.com/SimuLancer/simulancer/actions/workflows/ci.yml/badge.svg)](https://github.com/SimuLancer/simulancer/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-blue)](about.md#license)

!!! warning "Early development"
    The model format is versioned (`simulancer/0.1`) and can still change.

## Features

- **Models as text.** One YAML file per model, with errors that point at the line. Scenarios list only what changes. Diff and review them like code.
- **Manufacturing, logistics and services.** Sources, servers with failures, accumulating conveyors, queues, paced lines, vehicles, shared resources, shifts, part types and attributes, batches, assembly and splitting, restocking.
- **Statistics done right.** Every result is a mean with a 95% confidence interval over replications. Scenarios are compared on common random numbers, and every run checks its warm-up.
- **Validated.** The engine is tested against exact results from queueing theory on every build.
- **A web app for two audiences.** Engineers draw and version models on the *Modeling* page. Managers build scenarios from the decisions the model offers on the *Simulation* page and read the answer in words: *"Lead time: 9.10 min → 7.24 min, down 20% (between 18% and 23%) · better"*.
- **Easy to run anywhere.** One static Linux binary (plus git) or a small Docker image. The reports are single HTML files that work offline.

<div class="shots">
  <a class="wide" href="images/tutorial/animation.webp"><img src="images/tutorial/animation.webp" alt="The animation of a packing line: parts on a conveyor between a machine and a packer"></a>
  <a href="images/tutorial/report.webp"><img src="images/tutorial/report.webp" alt="The report: throughput and time in system with confidence intervals, and where each server's time goes"></a>
  <a href="images/tutorial/comparison.webp"><img src="images/tutorial/comparison.webp" alt="A scenario compared with the current setup, in a table and in words"></a>
</div>

## Where to go next

- [Why open source](why/index.md): what's wrong with commercial simulation tools, how SimuLancer answers each problem, and a comparison table; and, tool by tool, what [Arena](why/arena.md), [Simio](why/simio.md), [FlexSim](why/flexsim.md), [Plant Simulation](why/plant-simulation.md) and [AnyLogic](why/anylogic.md) cost and what changes when you switch, and [what changes for SimPy users](why/simpy.md).
- [Getting started](getting-started.md): download it, run an example, open the web app.
- [Tutorial](tutorial.md): build a model from scratch on the Modeling page and compare a scenario.
- [Model files](models.md): the YAML format, object by object.
- [Modeling guides](guides/index.md): failures, shifts, shared operators, rework, restocking, vehicles and priorities, each with a complete model, plus choosing distributions and a checklist.
- [Methods](methods/replications.md): replications, warm-up, comparisons and how the engine is validated.
- [HTTP API](api.md): everything the web app does, for scripts and integrations.
- [Deploying](deploy.md): run it for a team, behind your own proxy.
- [About](about.md): license, credits and contributing.

## Crates

| Crate | Description |
|---|---|
| `simulancer-engine` | The simulation core: standard units only, no file formats, no I/O |
| `simulancer-model` | Loads and validates the YAML model files and converts units for the engine |
| `simulancer` | The command line (`validate`, `run`, `compare`, `serve`), with the web app compiled in |
