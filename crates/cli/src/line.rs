//! The V-graph of a production line (issue #158).
//!
//! For a model that is a serial line (one source, machines one after another
//! with a buffer between each two, one sink), each machine's rate and each
//! buffer's size in time of the bottleneck's output. The bottleneck is the tip
//! of the V; the machines on either side should get faster the farther they
//! are from it, so they can refill (upstream) or empty (downstream) a buffer
//! after a stop. Rates come from the model; what the run measured is set
//! beside them.

use serde::Serialize;
use simulancer_engine::spec::{Arrivals, ConnectionKind, Node, PerType, ServerKind, Spec};
use simulancer_engine::stats::Summary;

use crate::measures::{Measure, Unit};

#[derive(Debug, Serialize)]
pub struct LineCheck {
    pub source: String,
    pub sink: String,
    /// Parts per hour the source sends, when its arrivals have a fixed mean
    /// rate (an interarrival time, all day).
    pub arrivals: Option<f64>,
    /// In line order.
    pub machines: Vec<Machine>,
    /// In line order: from the source to the first machine, between each two
    /// machines, and from the last machine to the sink.
    pub buffers: Vec<Buffer>,
    /// The machine with the lowest effective rate; `None` when a rate isn't
    /// known (process times by part type).
    pub bottleneck: Option<String>,
    /// The machine the run found working (busy or failed) the largest share
    /// of the time, so the least starved and blocked.
    pub bottleneck_measured: Option<String>,
    /// The sink's measured throughput, in parts per hour (per working hour
    /// when `outputs.throughput_per` is a schedule).
    pub throughput: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct Machine {
    pub name: String,
    /// The largest capacity (with a capacity by time of day).
    pub capacity: u32,
    /// Seconds, the mean; `None` when it depends on the part type.
    pub process_time: Option<f64>,
    /// Parts per hour while it works: capacity / mean process time.
    pub nominal_rate: Option<f64>,
    /// The share of time it isn't down: 1 / (1 + Σ mean downtime / mean uptime).
    pub availability: f64,
    /// Parts per hour, failures included: nominal rate × availability.
    pub effective_rate: Option<f64>,
    /// Seconds, the mean length of a stop (failures weighted by how often
    /// each happens); `None` without failures.
    pub mean_repair: Option<f64>,
    /// Seconds of uptime between two stops (any failure); `None` without failures.
    pub between_stops: Option<f64>,
    /// Shares of its capacity, as measured.
    pub busy: Option<f64>,
    pub blocked: Option<f64>,
    pub failed: Option<f64>,
    pub idle: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct Buffer {
    pub name: String,
    /// `conveyor`, `queue` or `transport`.
    pub kind: &'static str,
    pub from: String,
    pub to: String,
    /// Parts it holds; `None` without a limit.
    pub capacity: Option<u32>,
    /// Seconds of the bottleneck's output it holds: capacity / bottleneck's
    /// effective rate.
    pub time: Option<f64>,
    /// For a buffer between two machines: which stops it absorbs.
    pub protects: Option<Protection>,
}

#[derive(Debug, Serialize)]
pub struct Protection {
    /// `upstream` or `downstream` of the bottleneck.
    pub side: &'static str,
    /// The machine on the far side from the bottleneck, whose stops the
    /// buffer has to absorb: upstream, by being full when it stops;
    /// downstream, by having room when it stops.
    pub machine: String,
    /// Parts: that machine's mean repair × the bottleneck's effective rate.
    pub needed: f64,
    pub covered: bool,
    /// Seconds to make up an average stop afterwards: to refill (upstream)
    /// or empty (downstream) the parts it took, needed (or the capacity, if
    /// less) / (that machine's effective rate − the bottleneck's). `None`
    /// when it never does, because that machine isn't faster than the
    /// bottleneck, or when that machine doesn't stop.
    pub recovery: Option<f64>,
    /// Whether it recovers before that machine's next stop, on average
    /// (recovery < its uptime between stops); if not, the buffer falls
    /// further behind with each stop. `None` when that machine doesn't stop.
    pub in_time: Option<bool>,
}

/// The machines and connections of a serial line, in order; `None` when the
/// model isn't one.
fn chain(spec: &Spec) -> Option<(Vec<usize>, Vec<usize>)> {
    if spec.sources.len() != 1
        || spec.sinks.len() != 1
        || spec.servers.len() < 2
        || !spec.lines.is_empty()
    {
        return None;
    }
    let one = |v: &[usize]| (v.len() == 1).then(|| v[0]);
    let mut connections = vec![one(&spec.sources[0].outputs)?];
    let mut machines = Vec::new();
    loop {
        match spec.conveyors[*connections.last()?].to {
            Node::Server(i) => {
                let s = &spec.servers[i];
                let simple = matches!(s.kind, ServerKind::Single | ServerKind::Batch(_))
                    && s.splits_into.is_none();
                if !simple || machines.contains(&i) || one(&s.inputs).is_none() {
                    return None;
                }
                machines.push(i);
                connections.push(one(&s.outputs)?);
            }
            Node::Sink(0) => break,
            _ => return None,
        }
    }
    (machines.len() == spec.servers.len() && connections.len() == spec.conveyors.len())
        .then_some((machines, connections))
}

fn measured(measures: &[(Measure, Summary)], object: &str, name: &str) -> Option<f64> {
    measures
        .iter()
        .find(|(m, _)| m.object_type == "server" && m.object == object && m.name == name)
        .map(|(_, s)| s.mean)
        .filter(|v| v.is_finite())
}

/// The V-graph of the model, when it's a serial line.
pub fn check(spec: &Spec, measures: &[(Measure, Summary)]) -> Option<LineCheck> {
    let (order, connections) = chain(spec)?;
    let machines: Vec<Machine> = order
        .iter()
        .map(|&i| {
            let s = &spec.servers[i];
            let process_time = match &s.process_time {
                PerType::Same(d) => Some(d.mean()),
                PerType::ByType(_) => None,
            };
            let nominal_rate = process_time
                .filter(|t| *t > 0.0)
                .map(|t| f64::from(s.capacity) * 3600.0 / t);
            // Stops per second of uptime, and seconds down per second of uptime.
            let (rate, down) = s.failures.iter().fold((0.0, 0.0), |(r, d), f| {
                let up = f.uptime.mean().max(f64::MIN_POSITIVE);
                (r + 1.0 / up, d + f.downtime.mean() / up)
            });
            let availability = 1.0 / (1.0 + down);
            Machine {
                name: s.name.clone(),
                capacity: s.capacity,
                process_time,
                nominal_rate,
                availability,
                effective_rate: nominal_rate.map(|r| r * availability),
                mean_repair: (rate > 0.0).then(|| down / rate),
                between_stops: (rate > 0.0).then(|| 1.0 / rate),
                busy: measured(measures, &s.name, "busy"),
                blocked: measured(measures, &s.name, "blocked"),
                failed: measured(measures, &s.name, "failed"),
                idle: measured(measures, &s.name, "idle"),
            }
        })
        .collect();

    let rates: Option<Vec<f64>> = machines.iter().map(|m| m.effective_rate).collect();
    let tip = rates
        .as_ref()
        .and_then(|r| (0..r.len()).min_by(|&a, &b| r[a].total_cmp(&r[b])));
    let tip_rate = tip.and_then(|b| machines[b].effective_rate);
    let measured_tip = machines
        .iter()
        .enumerate()
        .filter_map(|(i, m)| Some((i, m.busy? + m.failed.unwrap_or(0.0))))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| machines[i].name.clone());

    let node = |n: Node| match n {
        Node::Source(i) => spec.sources[i].name.clone(),
        Node::Server(i) => spec.servers[i].name.clone(),
        Node::Sink(i) => spec.sinks[i].name.clone(),
    };
    let buffers = connections
        .iter()
        .enumerate()
        .map(|(k, &c)| {
            let conn = &spec.conveyors[c];
            let capacity = (conn.capacity != u32::MAX).then_some(conn.capacity);
            // Between machines k-1 and k.
            let between = k > 0 && k < machines.len();
            let protects = tip.zip(tip_rate).filter(|_| between).and_then(|(b, r)| {
                let (side, far) = if k <= b {
                    ("upstream", k - 1)
                } else {
                    ("downstream", k)
                };
                let m = &machines[far];
                let needed = m.mean_repair.unwrap_or(0.0) * r / 3600.0;
                let faster = m.effective_rate? - r;
                let taken = capacity.map_or(needed, |n| needed.min(f64::from(n)));
                let recovery = (faster > 1e-9 && taken > 0.0).then(|| taken * 3600.0 / faster);
                Some(Protection {
                    side,
                    machine: m.name.clone(),
                    needed,
                    covered: capacity.is_none_or(|n| f64::from(n) >= needed),
                    recovery,
                    in_time: m.between_stops.map(|up| recovery.is_some_and(|t| t < up)),
                })
            });
            Buffer {
                name: conn.name.clone(),
                kind: match conn.kind {
                    ConnectionKind::Conveyor => "conveyor",
                    ConnectionKind::Queue => "queue",
                    ConnectionKind::Transport { .. } => "transport",
                },
                from: node(conn.from),
                to: node(conn.to),
                capacity,
                time: capacity
                    .zip(tip_rate)
                    .map(|(n, r)| f64::from(n) * 3600.0 / r),
                protects,
            }
        })
        .collect();

    let source = &spec.sources[0];
    let arrivals = match (&source.arrivals, source.schedule) {
        (Arrivals::Interarrival(d), None) if d.mean() > 0.0 => {
            Some(3600.0 / d.mean() * source.group.as_ref().map_or(1.0, |g| g.mean()))
        }
        _ => None,
    };
    let sink = &spec.sinks[0];
    let throughput = measures
        .iter()
        .find(|(m, _)| m.object_type == "sink" && m.object == sink.name && m.name == "throughput")
        .and_then(|(m, s)| {
            let per_hour = match m.unit {
                Unit::PartsPerHour | Unit::PartsPerWorkingHour => 1.0,
                Unit::PartsPerDay => 24.0,
                Unit::PartsPerWeek => 168.0,
                _ => return None,
            };
            Some(s.mean / per_hour)
        });

    Some(LineCheck {
        source: source.name.clone(),
        sink: sink.name.clone(),
        arrivals,
        bottleneck: tip.map(|b| machines[b].name.clone()),
        bottleneck_measured: measured_tip,
        throughput,
        machines,
        buffers,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(yaml: &str) -> Option<LineCheck> {
        let model = simulancer_model::load_str(yaml).unwrap();
        check(&model.spec, &[])
    }

    const LINE: &str = r#"
format: simulancer/0.1
name: line
entities: { part: {} }
sources:
  arrivals: { creates: part, interarrival: "1 min" }
servers:
  cutter:
    process_time: "40 s"
    failures:
      - { name: jam, uptime: "exponential(50 min)", downtime: "exponential(10 min)" }
  press: { process_time: "50 s" }
  packer:
    capacity: 2
    process_time: "90 s"
    failures:
      - { name: a, uptime: "exponential(100 min)", downtime: "4 min" }
      - { name: b, uptime: "exponential(100 min)", downtime: "16 min" }
queues:
  q0: { from: arrivals, to: cutter }
  b1: { from: cutter, to: press, capacity: 30 }
  b2: { from: press, to: packer, capacity: 10 }
  q3: { from: packer, to: done }
sinks:
  done: {}
experiment: { replications: 2, run_length: "8 h", seed: 1 }
"#;

    #[test]
    fn rates_bottleneck_and_buffers() {
        let l = line(LINE).unwrap();
        assert_eq!(l.arrivals, Some(60.0));
        let names: Vec<_> = l.machines.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["cutter", "press", "packer"]);
        let cutter = &l.machines[0];
        assert_eq!(cutter.nominal_rate, Some(90.0));
        assert!((cutter.availability - 50.0 / 60.0).abs() < 1e-12);
        assert!((cutter.effective_rate.unwrap() - 75.0).abs() < 1e-9);
        assert_eq!(cutter.mean_repair, Some(600.0));
        // Two failures as often: a stop lasts 10 min on average, down 20% of the uptime.
        let packer = &l.machines[2];
        assert!((packer.mean_repair.unwrap() - 600.0).abs() < 1e-9);
        assert!((packer.availability - 1.0 / 1.2).abs() < 1e-12);
        assert_eq!(packer.nominal_rate, Some(80.0));
        // press 72/h, cutter 75/h, packer 66.7/h: the packer is the tip.
        assert_eq!(l.bottleneck.as_deref(), Some("packer"));
        assert_eq!(l.buffers.len(), 4);
        let b1 = &l.buffers[1];
        let tip = 80.0 / 1.2;
        assert!((b1.time.unwrap() - 30.0 * 3600.0 / tip).abs() < 1e-9);
        let p = b1.protects.as_ref().unwrap();
        assert_eq!((p.side, p.machine.as_str()), ("upstream", "cutter"));
        assert!((p.needed - 600.0 * tip / 3600.0).abs() < 1e-9);
        assert!(p.covered);
        // An average stop takes 11.1 parts; at 8.3 /h more they take 1.33 h to
        // refill, and the cutter stops every 50 min of uptime.
        assert!((p.recovery.unwrap() - p.needed * 3600.0 / (75.0 - tip)).abs() < 1e-6);
        assert!((p.recovery.unwrap() - 4800.0).abs() < 1e-6);
        assert_eq!(p.in_time, Some(false));
        assert_eq!(cutter.between_stops, Some(3000.0));
        // The press doesn't fail: nothing to cover.
        let p2 = l.buffers[2].protects.as_ref().unwrap();
        assert_eq!(
            (p2.side, p2.machine.as_str(), p2.needed),
            ("upstream", "press", 0.0)
        );
        assert_eq!(p2.in_time, None);
        // Unlimited queues at the ends: no time, nothing they protect.
        assert!(l.buffers[0].time.is_none() && l.buffers[0].protects.is_none());
        assert!(l.buffers[3].protects.is_none());
    }

    #[test]
    fn a_buffer_downstream_of_the_tip() {
        let l = line(&LINE.replace(r#"process_time: "40 s""#, r#"process_time: "60 s""#)).unwrap();
        // cutter 60/h × 5/6 = 50/h is now the tip.
        assert_eq!(l.bottleneck.as_deref(), Some("cutter"));
        let p = l.buffers[2].protects.as_ref().unwrap();
        assert_eq!((p.side, p.machine.as_str()), ("downstream", "packer"));
        assert!(p.covered); // 10 min × 50/h = 8.3 parts, 10 of room
        let p1 = l.buffers[1].protects.as_ref().unwrap();
        assert_eq!((p1.side, p1.machine.as_str()), ("downstream", "press"));
    }

    #[test]
    fn only_serial_lines() {
        // A rework loop: the press sends some parts back.
        let rework = LINE
            .replace("  q3: { from: packer, to: done }", "  q3: { from: packer, to: done }\n  back: { from: press, to: cutter }")
            .replace(r#"  press: { process_time: "50 s" }"#, r#"  press: { process_time: "50 s", output: { rule: probability, weights: { b2: 0.9, back: 0.1 } } }"#)
            .replace("  cutter:\n", "  cutter:\n    input: { rule: first_come }\n");
        assert!(
            simulancer_model::load_str(&rework).is_ok(),
            "the rework model loads"
        );
        assert!(line(&rework).is_none());
        // Process times by part type: no rate, no tip, but still a line.
        let by_type = LINE.replace(
            r#"press: { process_time: "50 s" }"#,
            r#"press: { process_time: { part: "50 s" } }"#,
        );
        let l = line(&by_type).unwrap();
        assert!(l.machines[1].nominal_rate.is_none() && l.bottleneck.is_none());
        assert!(l.buffers[1].time.is_none());
    }
}
