//! Queues that hold parts until a signal or a condition (`hold:`), and the
//! model's variables (`variables:`, changed by `sets`).

use simulancer_engine::{Observer, SimTime, Spec, TraceEvent, simulate};

fn spec(yaml: &str) -> Spec {
    match simulancer_model::load_str(yaml) {
        Ok(model) => model.spec,
        Err(err) => panic!("{}", err.render("test.yaml", yaml)),
    }
}

/// When each part reached each sink: (sink, hours).
#[derive(Default)]
struct Exits(Vec<(usize, f64)>);

impl Observer for Exits {
    fn record(&mut self, time: SimTime, event: TraceEvent) {
        if let TraceEvent::Exited { sink, .. } = event {
            self.0.push((sink, time.as_secs_f64() / 3600.0));
        }
    }
}

/// Parts every 10 minutes wait in `held` until a bell rings on the hour.
fn bell(releases: &str) -> String {
    format!(
        r#"
format: simulancer/0.1
name: bell
entities:
  part: {{}}
  ring: {{}}
sources:
  parts: {{ creates: part, interarrival: "10 min" }}
  clock: {{ creates: ring, interarrival: "1 h" }}
queues:
  held: {{ from: parts, to: out, hold: {{ signal: bell{releases} }} }}
  rings: {{ from: clock, to: bell_tower }}
sinks:
  out: {{}}
  bell_tower: {{ signals: bell }}
experiment:
  replications: 1
  run_length: "3 h"
  seed: 1
"#
    )
}

#[test]
fn a_signal_lets_the_waiting_parts_go() {
    let mut exits = Exits::default();
    simulate(&spec(&bell("")), 1, &mut exits);
    let parts: Vec<f64> = exits.0.iter().filter(|e| e.0 == 0).map(|e| e.1).collect();
    // The bell rings at 0, 1 and 2 h (and 3 h, the end): each lets go the
    // parts that came since the last; at 0 h, the part that came with it.
    assert!(
        parts.iter().all(|h| (h - h.round()).abs() < 1e-9),
        "{parts:?}"
    );
    let at = |h: f64| parts.iter().filter(|&&x| (x - h).abs() < 1e-9).count();
    assert_eq!((at(0.0), at(1.0), at(2.0)), (1, 6, 6), "{parts:?}");
}

#[test]
fn a_signal_lets_at_most_its_releases_go() {
    let mut exits = Exits::default();
    simulate(&spec(&bell(", releases: 2")), 1, &mut exits);
    let parts: Vec<f64> = exits.0.iter().filter(|e| e.0 == 0).map(|e| e.1).collect();
    // Two an hour at most: the rest keep waiting for the next ring.
    assert_eq!(parts, [0.0, 1.0, 1.0, 2.0, 2.0], "{parts:?}");
}

/// At most `limit` parts between the gate and the exit: a variable counts
/// them, `door` adds one, the sink takes one off.
fn capped(limit: u32) -> String {
    format!(
        r#"
format: simulancer/0.1
name: capped
entities:
  part: {{}}
variables:
  inside: 0
sources:
  arrivals: {{ creates: part, interarrival: "exponential(1 min)" }}
servers:
  door: {{ process_time: "0 s", sets: {{ inside: "inside + 1" }} }}
  work: {{ capacity: 10, process_time: "exponential(4 min)" }}
queues:
  gate: {{ from: arrivals, to: door, hold: {{ until: "inside < {limit}" }} }}
  in: {{ from: door, to: work }}
  out: {{ from: work, to: done }}
sinks:
  done: {{ sets: {{ inside: "inside - 1" }} }}
experiment:
  replications: 3
  run_length: "2 d"
  seed: 3
"#
    )
}

#[test]
fn a_condition_on_a_variable_caps_the_parts_inside() {
    let s = spec(&capped(3));
    for r in 1..=3 {
        let result = simulate(&s, r, &mut Exits::default());
        let inside = &result.variables[0];
        assert_eq!(inside.max, 3.0, "never more than three inside");
        assert!(inside.mean > 2.5 && inside.mean <= 3.0, "{inside:?}");
        // Three working at about 4 minutes each: about 45 an hour, of 60 arriving.
        let per_hour = result.sinks[0].exited as f64 / 48.0;
        assert!((40.0..50.0).contains(&per_hour), "{per_hour}");
        // The work server is never asked for more than three at once.
        assert!(
            result.servers[1].busy <= 0.3 + 1e-9,
            "{:?}",
            result.servers[1].busy
        );
    }
    // Without a binding cap, the variable follows the work in progress.
    let open = simulate(&spec(&capped(1000)), 1, &mut Exits::default());
    assert!(open.variables[0].max > 3.0);
}
