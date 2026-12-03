# The V-graph of a line

For a production line, the report draws a **V-graph**: the machines in line order, with their rate on the y axis. The idea comes from line design, where it is usually drawn around a key machine (a filler in a bottling line, a press in a stamping line). The **bottleneck** is the tip of the V. The machines on either side of it should get faster the farther they are from it, so that after a stop they can **refill** the buffer before the bottleneck (upstream) or **empty** the buffer after it (downstream) before the next stop comes. The gap between two machines on the x axis is the **buffer** between them, measured in time of the bottleneck's output.

![The V-graph of a five-machine bottling line, with the filler at the tip](../images/v-graph.webp){ .shot }

## Which models get one

A model gets a V-graph when it is a **serial line**:

- one source and one sink;
- two or more servers, one after another, each with one way in and one way out;
- a conveyor, queue or transport between each two.

A rework loop, a split, an assembly or a paced line (`lines`) isn't a serial line, so its report has no V-graph and no `line` section in `summary.json`. The report of any other model looks the same as before.

## The rates

For each machine:

- **Rate while working** = capacity ÷ mean process time, in parts per hour. With a capacity by time of day, the largest one is used. A process time that depends on the part type has no single rate, so the machine is drawn without one and the line has no bottleneck by rates.
- **Availability** = 1 / (1 + Σ mean downtime ÷ mean uptime), over the machine's failures. With one failure, that's the familiar MTBF / (MTBF + MTTR).
- **Rate after failures** = rate while working × availability. This is the line in the V.
- **Mean repair** is the average length of a stop, with each failure weighted by how often it happens. **Uptime between stops** = 1 / Σ (1 ÷ mean uptime).

Resources (`needs`), changeovers and shifts aren't part of these rates: they're what the simulation adds. The run's own numbers are set beside them: each machine's busy, blocked, failed and idle shares, and the line's **measured throughput**. The **bottleneck by the run** is the machine that was working or down for the largest share of the time, so the least starved and blocked. When it isn't the bottleneck by rates, variability, blocking and starving are moving the bottleneck around.

## The buffers

A buffer's size in parts is a queue's `capacity`, or a conveyor's length ÷ spacing. Its **time** is that size ÷ the bottleneck's rate after failures: how long it can feed the bottleneck (upstream) or take its output (downstream) on its own.

Each buffer between two machines absorbs the stops of the machine on the far side from the bottleneck:

- **Upstream** of the bottleneck, the buffer must be full when the machine before it stops, so the bottleneck keeps working while it's repaired.
- **Downstream,** it must have room when the machine after it stops, so the bottleneck keeps sending parts.

Two checks follow:

1. **Does it cover an average stop?** An average stop of that machine takes mean repair × the bottleneck's rate in parts. A buffer smaller than that starves (or blocks) the bottleneck during most stops.
2. **Does it make the stop up in time?** Afterwards, the machine refills (or empties) what the stop took at the difference between its rate and the bottleneck's: recovery = parts taken ÷ (its rate after failures − the bottleneck's). If that's longer than the machine runs between stops, the buffer falls further behind with each stop, and the answer is a faster machine, not a bigger buffer. A machine no faster than the bottleneck never makes a stop up.

These are averages. They point at where to look, and the simulation, with its random stops and the interactions between machines, says how much it matters: compare scenarios with a faster machine or a larger buffer to see the effect on throughput.

## In `summary.json`

The same numbers are in the `line` section (rates in parts per hour, times in seconds); see [Results](../results.md#summaryjson).
