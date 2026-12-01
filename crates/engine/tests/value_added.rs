//! Where each part's time goes (`value_added` on servers): value-added
//! processing, other processing, travel and the waiting that's left.

use simulancer_engine::{NoTrace, simulate};

#[test]
fn a_parts_time_splits_into_processing_travel_and_waiting() {
    // Deterministic: a part every 10 min, a 2 min value-adding cut, a 1 min
    // check, and a 20 m belt at 0.5 m/s (40 s): nothing ever waits.
    let yaml = r#"
format: simulancer/0.1
name: va
entities:
  part: {}
sources:
  arrivals: { creates: part, interarrival: "10 min" }
servers:
  cut: { process_time: "2 min", value_added: true }
  check: { process_time: "1 min" }
queues:
  q1: { from: arrivals, to: cut }
  q2: { from: check, to: done }
conveyors:
  belt: { from: cut, to: check, length: "20 m", speed: "0.5 m/s", spacing: "1 m" }
sinks:
  done: {}
experiment:
  replications: 1
  run_length: "1 d"
  seed: 1
"#;
    let spec = simulancer_model::load_str(yaml).unwrap().spec;
    let r = simulate(&spec, 1, &mut NoTrace);
    let sink = &r.sinks[0];
    assert!(sink.exited > 100);
    assert!((sink.value_added.mean() - 120.0).abs() < 1e-6);
    assert!((sink.other_processing.mean() - 60.0).abs() < 1e-6);
    assert!((sink.travel.mean() - 40.0).abs() < 1e-6);
    assert!(
        (sink.time_in_system.mean() - 220.0).abs() < 1e-6,
        "no waiting"
    );
}
