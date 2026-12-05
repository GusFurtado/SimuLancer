# Results

`simulancer run` writes its results to `results/<model name>/` (`--output-dir` to change it). A run on the web app keeps the same files, which you can download from its report on the Modeling page (pick the run under *Recent runs*).

| File | What it holds |
|---|---|
| `report.html` | The report: one self-contained file with charts, which works offline and can be attached to an email. |
| `summary.json` | Every measure with its confidence interval, and the warm-up check. |
| `replications.csv` | The raw value of every measure in every replication. |
| `replications.parquet` | The same values in [Parquet](https://parquet.apache.org), typed, for pandas, R, DuckDB or Power BI. |
| `events.jsonl` | The event log behind the animation, for one replication, when the model asks for it (`outputs.event_log: jsonl`). |
| `events.parquet` | The same events in Parquet, for analysis, when the model asks for it (`outputs.event_log: parquet`). |
| `layout.json` | The drawing the animation uses, when the model has a layout file. |

The same model with the same seed gives byte-identical files, whatever the number of threads.

## The report

- **Headline tiles:** throughput and time in system at the sinks, how often sources were stopped or lost parts, and the total cost and cost per part when the model has [costs](models.md#costs). Each comes with its 95% confidence interval and the range across replications.
- **The model's measures:** each of the model's own [measures](models.md#measures-measures), with what it measures and its confidence interval.
- **Where each server's time goes:** busy, blocked (its output was full), failed and idle (nothing to work on), as shares of its capacity over the measured time (over its shifts, for a server with a schedule).
- **The line's V-graph**, when the model is a serial line: each machine's rate while working and after failures, the bottleneck at the tip, and the buffers between machines in time of the bottleneck's output, with whether each one covers an average stop of the machine beside it and makes it up before the next. See [The V-graph of a line](methods/v-graph.md).
- **Where the parts' time goes**, once a server is marked `value_added`: for each sink, a part's time in system split into value-added processing, other processing, travel and waiting, and the value-added share. See [Servers](models.md#servers).
- **How full the conveyors run:** mean parts against capacity, and how often each conveyor was full.
- **Queues:** how many wait on average and at most, how long each waits (mean and 90th percentile), the share served within the target wait where the model sets one, and how often a limited queue is full.
- **What it costs:** with [costs](models.md#costs), each object's cost and its share of the total.
- **Variation across replications:** one dot per replication with the mean and its confidence interval, so a single lucky run can't pass for the answer.
- **Warm-up check:** parts in the system over time, with the model's warm-up shaded and a suggested one. See [Warm-up](methods/warmup.md).
- **Replications check:** whether the key results' intervals are as narrow as the model's precision asks (± 5% by default), and about how many replications would make them so. See [How many replications](methods/replications.md#how-many-replications).
- **All measures:** the full table.

Every chart has tooltips with the confidence intervals, and every value is also in the table, so nothing depends on hovering.

## `summary.json`

Values are in standard units (seconds, fractions, parts, parts per hour), with the unit spelled out. Costs are in the model's currency: `cost` for an amount, and `cost/h`, `cost/day`, `cost/week` or `cost/working h` per period; the model's total cost and cost per part have `object_type` and `object` `model`.

```json
{
  "format": "simulancer-summary/0.1",
  "simulancer_version": "0.4.0",
  "model": "conveyor-line",
  "seed": 20261009,
  "replications": 30,
  "warmup": 28800.0,
  "run_length": 432000.0,
  "confidence": 0.95,
  "measures": [
    {
      "object_type": "source", "object": "arrivals", "measure": "blocked",
      "unit": "fraction", "n": 30,
      "mean": 0.0717, "half_width": 0.0049, "sd": 0.0130,
      "min": 0.0396, "max": 0.1040
    }
  ],
  "warmup_check": {
    "response": "parts in the system", "bin": 3840.0,
    "mean": [...], "smoothed": [...], "window": 5,
    "cut_by": "bin", "suggested": 38400.0, "settles": true
  },
  "precision_check": {
    "target": 0.05, "replications": 30,
    "results": [
      {
        "label": "time in system at shipping",
        "object_type": "sink", "object": "shipping", "measure": "time in system",
        "scale": "relative", "half_width": 0.021, "wanted": 0.05,
        "enough": true, "replications_needed": null
      }
    ]
  }
}
```

The model's own [measures](models.md#measures-measures) are in `measures` like the built-in ones, with `object_type` `measure` and the measure's name as `object`: `time` (seconds), `throughput` or `mean parts`. The same goes for `replications.csv` and `replications.parquet`.

`expectations` (when the model has [expected results](models.md#expected-results-expect)) has one entry per expectation, with its limits in standard units, the mean and half-width, and `met`.

`observations` (when the model has [observed values](models.md#observed-values-observed)) has one entry per observed result: the values and their mean, the model's mean and half-width, the difference with its 95% interval, and the `verdict` (`consistent`, `close` or `off`).

`line` (when the model is a serial line) holds the [V-graph](methods/v-graph.md): `machines` in line order (`nominal_rate` and `effective_rate` in parts per hour, `availability`, `mean_repair` and `between_stops` in seconds, and the measured `busy`, `blocked`, `failed` and `idle` shares), `buffers` from the source to the sink (`capacity` in parts, `time` in seconds of the bottleneck's output, and for a buffer between machines `protects`: the `side`, the `machine` whose stops it absorbs, the parts an average stop `needed`, whether it's `covered`, the `recovery` time and whether it's `in_time`), `bottleneck` and `bottleneck_measured`, `arrivals` and the measured `throughput` in parts per hour. A rate that isn't known (a process time by part type) is `null`.

`precision_check` has one entry per key result. `scale` is `relative` (the half-width as a share of the mean) or `points` (shares of time, where 0.01 is one point); `replications_needed` is filled in when the interval is wider than `wanted`.

## `replications.csv`

One row per replication and measure, ready for a spreadsheet, pandas or R:

```text
replication,object_type,object,measure,unit,value
1,source,arrivals,blocked,fraction,0.05759960605324074
2,source,arrivals,blocked,fraction,0.07628457237037037
```

`replications.parquet` holds the same rows, with `replication` as an integer and `value` as a double (null where the CSV cell is empty):

```python
import pandas as pd
values = pd.read_parquet("results/conveyor-line/replications.parquet")
values.groupby(["object", "measure"])["value"].mean()
```

## The event log

`events.jsonl` is [JSON Lines](https://jsonlines.org): a header with the model's structure, then one event per line, with its time in seconds (exact to the microsecond) and objects referred to by name. It covers the whole run, warm-up included. It's the largest file, about 6 MB for five days of the conveyor line, so models only write it when they ask for it.

`events.parquet` holds the same events, one row each, for analysis rather than the animation. Its columns are the keys of `events.jsonl`: `t` (seconds), `type`, then `part`, `source`, `server`, `sink`, `conveyor`, `entity`, `slot`, `resource`, `units`, `failure`, `attribute`, `value`, `fleet`, `vehicle`, `from`, `to` and `until`. Each is null where an event of that type doesn't have it. The header of `events.jsonl` is in the file's metadata, under the key `simulancer`.

It's about a tenth of the size: 3.2 MB against 38 MB for 35 days of the warehouse template, written in about the same time. Ask for both with `event_log: [jsonl, parquet]`.

```python
import duckdb
duckdb.sql("""
    select server, count(*) as parts
    from 'results/warehouse/events.parquet'
    where type = 'finished_process' and t >= 7 * 86400   -- after the warm-up
    group by server
""")
```
