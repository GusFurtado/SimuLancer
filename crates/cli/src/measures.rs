//! The measures a run reports, one value per replication, in standard units.

use simulancer_engine::ReplicationResult;
use simulancer_engine::spec::{
    self, Arrivals, MeasureKind, PartFilter, Place, ServerKind, Spec, WhenBlocked,
};
use simulancer_model::{Costs, Outputs, SummaryItem, ThroughputPer, TimeCost};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Seconds,
    /// 0 to 1; shown as a percentage.
    Fraction,
    Parts,
    PartsPerHour,
    PartsPerDay,
    PartsPerWeek,
    /// Per hour of a schedule's working time (`outputs.throughput_per`).
    PartsPerWorkingHour,
    Count,
    /// An amount in the model's currency (`cost:` rates).
    Money,
    /// The same per period, like throughput (`outputs.throughput_per`).
    MoneyPerHour,
    MoneyPerDay,
    MoneyPerWeek,
    MoneyPerWorkingHour,
}

impl Unit {
    /// How the unit is written in result files.
    pub fn file_name(self) -> &'static str {
        match self {
            Unit::Seconds => "s",
            Unit::Fraction => "fraction",
            Unit::Parts => "parts",
            Unit::PartsPerHour => "parts/h",
            Unit::PartsPerDay => "parts/day",
            Unit::PartsPerWeek => "parts/week",
            Unit::PartsPerWorkingHour => "parts/working h",
            Unit::Count => "count",
            Unit::Money => "cost",
            Unit::MoneyPerHour => "cost/h",
            Unit::MoneyPerDay => "cost/day",
            Unit::MoneyPerWeek => "cost/week",
            Unit::MoneyPerWorkingHour => "cost/working h",
        }
    }
}

impl serde::Serialize for Unit {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.file_name())
    }
}

#[derive(Debug, Clone)]
pub struct Measure {
    pub object_type: &'static str,
    pub object: String,
    pub name: String,
    pub unit: Unit,
    /// One value per replication; NaN where undefined.
    pub values: Vec<f64>,
}

/// Seconds in a week, for "overtime per week".
const WEEK: f64 = 7.0 * 24.0 * 3600.0;

/// Extracts the measures selected in the model's `outputs.summary`, grouped
/// by object in the order sources, servers, resources, queues, conveyors,
/// sinks, then the model's own measures (`measures:`, always reported).
/// Throughputs are per `outputs.throughput_per`. With `cost:` rates, each
/// object's cost joins its other measures, and the model's total cost and
/// cost per part come last.
pub fn collect(spec: &Spec, outputs: &Outputs, results: &[ReplicationResult]) -> Vec<Measure> {
    let mut out = collect_selected(spec, outputs, results);
    if outputs.costs.any() {
        for m in costs(spec, outputs, results) {
            // After the object's last measure, or at the end.
            let at = out
                .iter()
                .rposition(|o| o.object_type == m.object_type && o.object == m.object)
                .map_or(out.len(), |i| i + 1);
            out.insert(at, m);
        }
    }
    out
}

/// Hours counted per period, and the units of a throughput and a cost
/// counted per it: an amount over the measured period, as a rate, is
/// `amount / measured × 3600 × hours`.
fn per_period(spec: &Spec, outputs: &Outputs) -> (f64, Unit, Unit) {
    let e = &spec.experiment;
    match outputs.throughput_per {
        ThroughputPer::Hour => (1.0, Unit::PartsPerHour, Unit::MoneyPerHour),
        ThroughputPer::Day => (24.0, Unit::PartsPerDay, Unit::MoneyPerDay),
        ThroughputPer::Week => (168.0, Unit::PartsPerWeek, Unit::MoneyPerWeek),
        ThroughputPer::WorkingHour(schedule) => {
            let on = spec.schedules[schedule]
                .on_time(e.warmup, e.warmup + e.run_length)
                .as_secs_f64();
            // Per working hour: the measured period's length over its working hours.
            (
                e.run_length.as_secs_f64() / on.max(f64::MIN_POSITIVE),
                Unit::PartsPerWorkingHour,
                Unit::MoneyPerWorkingHour,
            )
        }
    }
}

/// One replication's value of a measure.
type Of<'a> = Box<dyn Fn(&ReplicationResult) -> f64 + 'a>;

/// What each object with `cost:` rates cost, and the model's total and cost
/// per part shipped, over each replication's measured period.
fn costs(spec: &Spec, outputs: &Outputs, results: &[ReplicationResult]) -> Vec<Measure> {
    let (period_hours, _, per_unit) = per_period(spec, outputs);
    let Costs {
        sources,
        servers,
        resources,
        vehicles,
        conveyors,
    } = &outputs.costs;
    // Units of capacity (the most there are, with a capacity by time of
    // day); the shares of their unit-time on duty (on shift or in overtime)
    // and on duty in overtime; the share of on-duty time busy; hours
    // measured. With a capacity by time of day, off shift counts the units
    // off duty, so each period is charged for the units it has.
    let time_cost = |c: &TimeCost, units: f64, on: f64, overtime: f64, busy: f64, hours: f64| {
        let regular = (on - overtime).max(0.0);
        units
            * hours
            * (c.per_hour * regular + c.overtime_per_hour * overtime + c.busy_per_hour * busy * on)
    };
    // Each object's cost over the measured period.
    let mut parts: Vec<(&'static str, &str, Of)> = Vec::new();
    for (i, c) in sources.iter().enumerate() {
        let Some(c) = *c else { continue };
        parts.push((
            "source",
            &spec.sources[i].name,
            Box::new(move |r: &ReplicationResult| {
                let s = &r.sources[i];
                c.per_part * (s.created - s.lost) as f64 + c.per_order * s.orders as f64
            }),
        ));
    }
    for (i, c) in servers.iter().enumerate() {
        let Some(c) = *c else { continue };
        let s = &spec.servers[i];
        // A batch server's unit is one batch.
        let units = match s.kind {
            ServerKind::Batch(n) => f64::from(s.capacity) / f64::from(n),
            _ => f64::from(s.capacity),
        };
        parts.push((
            "server",
            &s.name,
            Box::new(move |r: &ReplicationResult| {
                let s = &r.servers[i];
                let hours = r.measured / 3600.0;
                time_cost(
                    &c,
                    units,
                    1.0 - s.off_shift,
                    s.overtime_on_duty,
                    s.busy,
                    hours,
                )
            }),
        ));
    }
    for (i, c) in resources.iter().enumerate() {
        let Some(c) = *c else { continue };
        let units = f64::from(spec.resources[i].capacity);
        parts.push((
            "resource",
            &spec.resources[i].name,
            Box::new(move |r: &ReplicationResult| {
                let res = &r.resources[i];
                let hours = r.measured / 3600.0;
                time_cost(
                    &c,
                    units,
                    1.0 - res.off_shift,
                    res.overtime_on_duty,
                    res.busy,
                    hours,
                )
            }),
        ));
    }
    for (i, c) in conveyors.iter().enumerate() {
        let Some(rate) = *c else { continue };
        parts.push((
            "queue",
            &spec.conveyors[i].name,
            Box::new(move |r: &ReplicationResult| {
                rate * r.conveyors[i].mean_parts * r.measured / 3600.0
            }),
        ));
    }
    for (i, c) in vehicles.iter().enumerate() {
        let Some(c) = *c else { continue };
        let units = f64::from(spec.vehicles[i].count);
        parts.push((
            "vehicles",
            &spec.vehicles[i].name,
            Box::new(move |r: &ReplicationResult| {
                time_cost(&c, units, 1.0, 0.0, r.vehicles[i].busy, r.measured / 3600.0)
            }),
        ));
    }
    let rate = |amount: f64, r: &ReplicationResult| amount / r.measured * 3600.0 * period_hours;
    let mut out: Vec<Measure> = parts
        .iter()
        .map(|(object_type, object, f)| Measure {
            object_type,
            object: object.to_string(),
            name: "cost".into(),
            unit: per_unit,
            values: results.iter().map(|r| rate(f(r), r)).collect(),
        })
        .collect();
    let total = |r: &ReplicationResult| parts.iter().map(|(_, _, f)| f(r)).sum::<f64>();
    out.push(Measure {
        object_type: "model",
        object: "model".into(),
        name: "total cost".into(),
        unit: per_unit,
        values: results.iter().map(|r| rate(total(r), r)).collect(),
    });
    out.push(Measure {
        object_type: "model",
        object: "model".into(),
        name: "cost per part".into(),
        unit: Unit::Money,
        values: results
            .iter()
            .map(|r| {
                let shipped: u64 = r.sinks.iter().map(|s| s.exited).sum();
                total(r) / shipped as f64
            })
            .collect(),
    });
    out
}

fn collect_selected(spec: &Spec, outputs: &Outputs, results: &[ReplicationResult]) -> Vec<Measure> {
    let wants = |item| outputs.summary.contains(&item);
    // Parts counted over the measured period, as a rate.
    let (hours, per_unit, _) = per_period(spec, outputs);
    let rate = move |count: u64, r: &ReplicationResult| count as f64 / r.measured * 3600.0 * hours;
    let types_at = spec.types_at();
    let mut out = Vec::new();
    let mut add =
        |object_type, object: &str, name: &str, unit, f: &dyn Fn(&ReplicationResult) -> f64| {
            out.push(Measure {
                object_type,
                object: object.to_string(),
                name: name.to_string(),
                unit,
                values: results.iter().map(f).collect(),
            });
        };

    if wants(SummaryItem::SourceBlockedTime) {
        for (i, s) in spec.sources.iter().enumerate() {
            if matches!(s.arrivals, Arrivals::Restock(_)) {
                add("source", &s.name, "orders placed", Unit::Count, &|r| {
                    r.sources[i].orders as f64
                });
                add("source", &s.name, "on order", Unit::Parts, &|r| {
                    r.sources[i].on_order
                });
            }
            match s.when_blocked {
                WhenBlocked::Wait => add("source", &s.name, "blocked", Unit::Fraction, &|r| {
                    r.sources[i].blocked
                }),
                WhenBlocked::Drop => add("source", &s.name, "lost", Unit::Fraction, &|r| {
                    r.sources[i].lost as f64 / r.sources[i].created as f64
                }),
            }
        }
    }
    if wants(SummaryItem::ServerStates) {
        for (i, s) in spec.servers.iter().enumerate() {
            add("server", &s.name, "idle", Unit::Fraction, &|r| {
                r.servers[i].idle
            });
            add("server", &s.name, "busy", Unit::Fraction, &|r| {
                r.servers[i].busy
            });
            add("server", &s.name, "blocked", Unit::Fraction, &|r| {
                r.servers[i].blocked
            });
            // Off shift, or closed by a capacity by time of day.
            if s.schedule.is_some() || s.capacity_by_time.is_some() {
                add("server", &s.name, "off shift", Unit::Fraction, &|r| {
                    r.servers[i].off_shift
                });
            }
            if s.schedule.is_some_and(|k| spec.schedules[k].finish_work) {
                add(
                    "server",
                    &s.name,
                    "overtime per week",
                    Unit::Seconds,
                    &|r| r.servers[i].overtime * WEEK,
                );
            }
            if !s.needs.is_empty() {
                add(
                    "server",
                    &s.name,
                    "waiting for resources",
                    Unit::Fraction,
                    &|r| r.servers[i].waiting_for_resources,
                );
            }
            if s.changeover.is_some() {
                add("server", &s.name, "changeover", Unit::Fraction, &|r| {
                    r.servers[i].changeover
                });
                add("server", &s.name, "changeovers", Unit::Count, &|r| {
                    r.servers[i].changeovers as f64
                });
            }
            if !s.failures.is_empty() {
                add("server", &s.name, "failed", Unit::Fraction, &|r| {
                    r.servers[i].failed
                });
                add("server", &s.name, "failures", Unit::Count, &|r| {
                    r.servers[i].failures as f64
                });
            }
        }
    }
    if wants(SummaryItem::ServerStates) {
        for (i, res) in spec.resources.iter().enumerate() {
            add("resource", &res.name, "busy", Unit::Fraction, &|r| {
                r.resources[i].busy
            });
            if res.schedule.is_some() || res.capacity_by_time.is_some() {
                add("resource", &res.name, "off shift", Unit::Fraction, &|r| {
                    r.resources[i].off_shift
                });
            }
            if res.schedule.is_some_and(|k| spec.schedules[k].finish_work) {
                add(
                    "resource",
                    &res.name,
                    "overtime per week",
                    Unit::Seconds,
                    &|r| r.resources[i].overtime * WEEK,
                );
            }
        }
    }
    if wants(SummaryItem::ConveyorOccupancy) {
        for (i, c) in spec
            .conveyors
            .iter()
            .enumerate()
            .filter(|(_, c)| c.is_queue())
        {
            add("queue", &c.name, "mean parts", Unit::Parts, &|r| {
                r.conveyors[i].mean_parts
            });
            add("queue", &c.name, "max parts", Unit::Parts, &|r| {
                r.conveyors[i].max_parts as f64
            });
            add("queue", &c.name, "waiting time", Unit::Seconds, &|r| {
                r.conveyors[i].time.mean()
            });
            add(
                "queue",
                &c.name,
                "waiting time (90th percentile)",
                Unit::Seconds,
                &|r| {
                    r.conveyors[i]
                        .times
                        .as_ref()
                        .map_or(f64::NAN, |h| h.quantile(0.9))
                },
            );
            add("queue", &c.name, "longest wait", Unit::Seconds, &|r| {
                let t = &r.conveyors[i].time;
                if t.count == 0 { f64::NAN } else { t.max }
            });
            if c.target_wait.is_some() {
                add(
                    "queue",
                    &c.name,
                    "within target wait",
                    Unit::Fraction,
                    &|r| {
                        let c = &r.conveyors[i];
                        c.within_target as f64 / c.time.count as f64
                    },
                );
            }
            // With several part types waiting here, the wait of each.
            let waiting: Vec<usize> = (0..spec.entities.len())
                .filter(|&e| types_at.conveyors[i][e])
                .collect();
            if waiting.len() > 1 {
                for &e in &waiting {
                    add(
                        "queue",
                        &c.name,
                        &format!("waiting time of {}", spec.entities[e]),
                        Unit::Seconds,
                        &|r| r.conveyors[i].time_by_type[e].mean(),
                    );
                }
            }
            if c.capacity != u32::MAX {
                add("queue", &c.name, "full", Unit::Fraction, &|r| {
                    r.conveyors[i].full
                });
            }
            // Of those that left the line, the share that gave up waiting.
            if c.patience.is_some() {
                add("queue", &c.name, "gave up", Unit::Fraction, &|r| {
                    let c = &r.conveyors[i];
                    c.gave_up as f64 / (c.gave_up + c.time.count) as f64
                });
            }
            // A stock: how often it ran out.
            let stocked = c.starts_with.is_some()
                || spec
                    .sources
                    .iter()
                    .any(|s| matches!(&s.arrivals, Arrivals::Restock(r) if r.queue == i));
            if stocked {
                add("queue", &c.name, "empty", Unit::Fraction, &|r| {
                    r.conveyors[i].empty
                });
            }
            add("queue", &c.name, "throughput", per_unit, &|r| {
                rate(r.conveyors[i].entered, r)
            });
        }
        for (i, c) in spec.conveyors.iter().enumerate() {
            if c.transport_by().is_none() {
                continue;
            }
            add("transport", &c.name, "mean parts", Unit::Parts, &|r| {
                r.conveyors[i].mean_parts
            });
            add(
                "transport",
                &c.name,
                "waiting for pickup",
                Unit::Seconds,
                &|r| r.conveyors[i].pickup_wait.mean(),
            );
            add("transport", &c.name, "throughput", per_unit, &|r| {
                rate(r.conveyors[i].entered, r)
            });
        }
        for (i, l) in spec.lines.iter().enumerate() {
            add("line", &l.name, "stopped", Unit::Fraction, &|r| {
                r.lines[i].stopped
            });
            add("line", &l.name, "stops", Unit::Count, &|r| {
                r.lines[i].stops as f64
            });
            add("line", &l.name, "moves", Unit::Count, &|r| {
                r.lines[i].moves as f64
            });
            for (k, &station) in l.stations.iter().enumerate() {
                add(
                    "line",
                    &l.name,
                    &format!("stops caused by {}", spec.servers[station].name),
                    Unit::Count,
                    &|r| r.lines[i].stopped_by[k] as f64,
                );
            }
        }
        for (i, f) in spec.vehicles.iter().enumerate() {
            add("vehicles", &f.name, "busy", Unit::Fraction, &|r| {
                r.vehicles[i].busy
            });
            add("vehicles", &f.name, "empty travel", Unit::Fraction, &|r| {
                r.vehicles[i].empty
            });
            add("vehicles", &f.name, "trips", Unit::Count, &|r| {
                r.vehicles[i].trips as f64
            });
        }
        for (i, c) in spec
            .conveyors
            .iter()
            .enumerate()
            .filter(|(_, c)| c.is_belt())
        {
            add("conveyor", &c.name, "mean parts", Unit::Parts, &|r| {
                r.conveyors[i].mean_parts
            });
            add("conveyor", &c.name, "max parts", Unit::Parts, &|r| {
                r.conveyors[i].max_parts as f64
            });
            add("conveyor", &c.name, "full", Unit::Fraction, &|r| {
                r.conveyors[i].full
            });
            add("conveyor", &c.name, "throughput", per_unit, &|r| {
                rate(r.conveyors[i].entered, r)
            });
        }
    }
    for (i, s) in spec.sinks.iter().enumerate() {
        if wants(SummaryItem::Throughput) {
            add("sink", &s.name, "throughput", per_unit, &|r| {
                rate(r.sinks[i].exited, r)
            });
        }
        if wants(SummaryItem::TimeInSystem) {
            add("sink", &s.name, "time in system", Unit::Seconds, &|r| {
                r.sinks[i].time_in_system.mean()
            });
        }
        // Where the time went (Arena's VA, NVA, transfer and wait times),
        // once a server is marked as adding value.
        if spec.servers.iter().any(|s| s.value_added) {
            let mean =
                |t: &simulancer_engine::results::Tally| if t.count > 0 { t.mean() } else { 0.0 };
            add("sink", &s.name, "value-added time", Unit::Seconds, &|r| {
                mean(&r.sinks[i].value_added)
            });
            add(
                "sink",
                &s.name,
                "other processing time",
                Unit::Seconds,
                &|r| mean(&r.sinks[i].other_processing),
            );
            add("sink", &s.name, "travel time", Unit::Seconds, &|r| {
                mean(&r.sinks[i].travel)
            });
            add("sink", &s.name, "waiting time", Unit::Seconds, &|r| {
                let k = &r.sinks[i];
                (mean(&k.time_in_system)
                    - mean(&k.value_added)
                    - mean(&k.other_processing)
                    - mean(&k.travel))
                .max(0.0)
            });
            add("sink", &s.name, "value-added share", Unit::Fraction, &|r| {
                let k = &r.sinks[i];
                let total = mean(&k.time_in_system);
                if total > 0.0 {
                    mean(&k.value_added) / total
                } else {
                    0.0
                }
            });
        }
        // With several part types arriving here, the same per type.
        let arriving: Vec<usize> = (0..spec.entities.len())
            .filter(|&e| types_at.sinks[i][e])
            .collect();
        if arriving.len() > 1 {
            for &e in &arriving {
                let entity = &spec.entities[e];
                if wants(SummaryItem::Throughput) {
                    add(
                        "sink",
                        &s.name,
                        &format!("throughput of {entity}"),
                        per_unit,
                        &|r| rate(r.sinks[i].by_type[e].exited, r),
                    );
                }
                if wants(SummaryItem::TimeInSystem) {
                    add(
                        "sink",
                        &s.name,
                        &format!("time in system of {entity}"),
                        Unit::Seconds,
                        &|r| r.sinks[i].by_type[e].time_in_system.mean(),
                    );
                }
            }
        }
    }
    // The model's own measures, always: the model asked for them.
    for (i, m) in spec.measures.iter().enumerate() {
        match m.kind {
            MeasureKind::Between { .. } => add("measure", &m.name, "time", Unit::Seconds, &|r| {
                r.measures[i].time.mean()
            }),
            MeasureKind::Count { .. } => add("measure", &m.name, "throughput", per_unit, &|r| {
                rate(r.measures[i].count, r)
            }),
            MeasureKind::Level { .. } => add("measure", &m.name, "mean parts", Unit::Parts, &|r| {
                r.measures[i].mean_parts
            }),
        }
    }
    // The model's variables: their mean over time, and the highest.
    for (i, v) in spec.variables.iter().enumerate() {
        add("variable", &v.name, "mean", Unit::Count, &|r| {
            r.variables[i].mean
        });
        add("variable", &v.name, "maximum", Unit::Count, &|r| {
            r.variables[i].max
        });
    }
    out
}

/// What one of the model's own measures measures, for people: "from
/// entering c_a until leaving mill_a · only frame".
pub fn describe(spec: &Spec, m: &spec::Measure, many: &str) -> String {
    let name = |p: &Place| match *p {
        Place::Source(i) => spec.sources[i].name.as_str(),
        Place::Server(i) => spec.servers[i].name.as_str(),
        Place::Conveyor(i) => spec.conveyors[i].name.as_str(),
        Place::Sink(i) => spec.sinks[i].name.as_str(),
    };
    let leaving = |p: &Place| match p {
        Place::Sink(_) => format!("reaching {}", name(p)),
        _ => format!("leaving {}", name(p)),
    };
    let only = |f: &PartFilter| {
        let mut out = String::new();
        if !f.types.is_empty() {
            let types: Vec<&str> = f.types.iter().map(|&e| spec.entities[e].as_str()).collect();
            out += &format!(" · only {}", types.join(", "));
        }
        if f.when.is_some() {
            out += " · when its condition holds";
        }
        out
    };
    match &m.kind {
        MeasureKind::Between {
            from, to, filter, ..
        } => {
            let entering = match from {
                Place::Source(_) => format!("made at {}", name(from)),
                _ => format!("entering {}", name(from)),
            };
            format!("Time from {entering} until {}{}", leaving(to), only(filter))
        }
        MeasureKind::Count { at, filter } => {
            let at = match at {
                Place::Sink(_) => format!("reaching {}", name(at)),
                _ => format!("leaving {}", name(at)),
            };
            format!("{} {at}{}", capitalized(many), only(filter))
        }
        MeasureKind::Level { places } => {
            let names: Vec<&str> = places.iter().map(name).collect();
            format!("{} in {} together", capitalized(many), names.join(", "))
        }
    }
}

fn capitalized(word: &str) -> String {
    let mut c = word.chars();
    c.next().map_or(String::new(), |f| {
        f.to_uppercase().collect::<String>() + c.as_str()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One part a minute, 30 s each on a two-slot machine: busy a quarter
    /// of the time, and nobody waits.
    const COSTED: &str = r#"
format: simulancer/0.1
name: costed
entities: { part: {} }
resources:
  operator: { capacity: 2, cost: { per_hour: 20 } }
sources:
  arrivals: { creates: part, interarrival: "1 min", cost: { per_part: 2 } }
servers:
  machine: { capacity: 2, process_time: "30 s", needs: { operator: 1 }, cost: { per_hour: 60, busy_per_hour: 30 } }
queues:
  q_in: { from: arrivals, to: machine, cost: { per_part_hour: 100 } }
  q_out: { from: machine, to: done }
sinks:
  done: {}
experiment: { replications: 1, warmup: "1 h", run_length: "10 h", seed: 1 }
"#;

    fn value(measures: &[Measure], object: &str, name: &str) -> f64 {
        measures
            .iter()
            .find(|m| m.object == object && m.name == name)
            .unwrap_or_else(|| panic!("no {object} {name}"))
            .values[0]
    }

    #[test]
    fn costs_per_hour_and_per_part() {
        let model = simulancer_model::load_str(COSTED).unwrap();
        let result = simulancer_engine::simulate(&model.spec, 1, &mut simulancer_engine::NoTrace);
        let measures = collect(&model.spec, &model.outputs, &[result]);
        let close = |a: f64, b: f64| (a - b).abs() < 1e-6 * b.max(1.0);
        // Two units, each 60 an hour plus 30 for the quarter of it busy.
        let machine = value(&measures, "machine", "cost");
        assert!(close(machine, 2.0 * (60.0 + 30.0 * 0.25)), "{machine}");
        assert!(close(value(&measures, "operator", "cost"), 40.0));
        let arrivals = value(&measures, "arrivals", "cost");
        assert!((arrivals - 120.0).abs() <= 0.2, "{arrivals}");
        assert_eq!(value(&measures, "q_in", "cost"), 0.0);
        let total = value(&measures, "model", "total cost");
        assert!(close(total, machine + 40.0 + arrivals), "{total}");
        let per_part = value(&measures, "model", "cost per part");
        assert!((per_part - total / 60.0).abs() < 0.01, "{per_part}");

        // Each object's cost is its last measure; the totals come last.
        let cost_at = measures
            .iter()
            .position(|m| m.object == "machine" && m.name == "cost")
            .unwrap();
        assert_eq!(measures[cost_at - 1].object, "machine");
        assert_ne!(measures[cost_at + 1].object, "machine");
        let n = measures.len();
        assert_eq!(
            (measures[n - 2].name.as_str(), measures[n - 2].unit),
            ("total cost", Unit::MoneyPerHour)
        );
        assert_eq!(
            (measures[n - 1].name.as_str(), measures[n - 1].unit),
            ("cost per part", Unit::Money)
        );

        // Without rates, no cost measures.
        let plain =
            simulancer_model::load_str(include_str!("../../../examples/two-cells.yaml")).unwrap();
        assert!(!plain.outputs.costs.any());
        let names = collect(&plain.spec, &plain.outputs, &[]);
        assert!(names.iter().all(|m| !m.name.contains("cost")));
    }

    #[test]
    fn costs_follow_a_capacity_by_time_of_day() {
        // Three operators 08:00-12:00 and one 12:00-16:00, on weekdays,
        // finishing the work in hand. Nothing needs them, so there's no
        // overtime: 16 unit-hours a day, 5 days, at 10 an hour.
        let yaml = |extra: &str| {
            format!(
                r#"
format: simulancer/0.1
name: staffed
schedules:
  day: {{ shifts: ["08:00-16:00"], days: [mon, tue, wed, thu, fri], finish_work: true }}
entities: {{ part: {{}} }}
resources:
  operator:
    capacity: {{ "08:00-12:00": 3, "12:00-16:00": 1 }}
    schedule: day
    cost: {{ per_hour: 10, overtime_per_hour: 100 }}
sources:
  arrivals: {{ creates: part, interarrival: "1 h"{extra} }}
servers:
  machine: {{ process_time: "50 min"{extra} }}
queues:
  q_in: {{ from: arrivals, to: machine }}
  q_out: {{ from: machine, to: done }}
sinks:
  done: {{}}
experiment: {{ replications: 1, run_length: "7 d", seed: 1 }}
outputs: {{ throughput_per: week }}
"#
            )
        };
        let run = |yaml: &str| {
            let model = simulancer_model::load_str(yaml).unwrap();
            let result =
                simulancer_engine::simulate(&model.spec, 1, &mut simulancer_engine::NoTrace);
            let measures = collect(&model.spec, &model.outputs, std::slice::from_ref(&result));
            (value(&measures, "operator", "cost"), result)
        };
        let (cost, _) = run(&yaml(""));
        assert!((cost - 10.0 * 16.0 * 5.0).abs() < 1e-6, "{cost}");

        // Now the machine needs one for 70 min, so the day's last part runs
        // past 16:00 with one unit on duty (the shift ended with one), and
        // overtime is charged for that unit, not for three.
        let busy = yaml("").replace(
            "machine: { process_time: \"50 min\" }",
            "machine: { process_time: \"70 min\", needs: { operator: 1 }, schedule: day }",
        );
        let (cost, result) = run(&busy);
        let r = &result.resources[0];
        assert!(r.overtime > 0.0, "no overtime");
        assert!(
            (r.overtime_on_duty - r.overtime / 3.0).abs() < 1e-12,
            "{} vs {}",
            r.overtime_on_duty,
            r.overtime
        );
        let week_hours = 168.0;
        let regular = 10.0 * 16.0 * 5.0;
        let overtime = 100.0 * r.overtime * week_hours;
        assert!(
            (cost - regular - overtime).abs() < 1e-6,
            "{cost} vs {regular} + {overtime}"
        );
    }
}
