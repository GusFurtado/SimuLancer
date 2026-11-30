//! Capacity that changes with the time of day, for servers and resources.

use simulancer_engine::spec::CapacityProfile;
use simulancer_engine::{NoTrace, ReplicationResult, SimTime, Spec, simulate};

fn spec(yaml: &str) -> Spec {
    match simulancer_model::load_str(yaml) {
        Ok(model) => model.spec,
        Err(err) => panic!("{}", err.render("test.yaml", yaml)),
    }
}

fn errors(yaml: &str) -> String {
    match simulancer_model::load_str(yaml) {
        Ok(_) => panic!("expected an error"),
        Err(e) => e
            .diagnostics()
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

fn h(hours: f64) -> SimTime {
    SimTime::from_micros((hours * 3600.0 * 1e6) as i64)
}

/// Arrivals into a queue, a server (`server` is its fields) and a sink;
/// `resources` and `schedules` are their YAML maps.
fn model(arrivals: &str, server: &str, resources: &str, schedules: &str, run: &str) -> String {
    format!(
        r#"
format: simulancer/0.1
name: staffing
entities:
  part: {{}}
schedules: {schedules}
resources: {resources}
sources:
  arrivals: {{ creates: part, {arrivals} }}
servers:
  desk: {{ {server} }}
queues:
  line: {{ from: arrivals, to: desk }}
  out: {{ from: desk, to: done }}
sinks:
  done: {{}}
experiment: {run}
"#
    )
}

const LONG: &str = r#"{ replications: 10, warmup: "2 d", run_length: "100 d", seed: 11 }"#;

fn replications(s: &Spec, n: u32) -> Vec<ReplicationResult> {
    (1..=n).map(|r| simulate(s, r, &mut NoTrace)).collect()
}

fn mean(results: &[ReplicationResult], f: impl Fn(&ReplicationResult) -> f64) -> f64 {
    results.iter().map(f).sum::<f64>() / results.len() as f64
}

#[test]
fn profile_values_and_changes() {
    let s = spec(&model(
        r#"interarrival: "10 min""#,
        r#"process_time: "5 min", capacity: { "22:00-02:00": 1, "08:00-12:00": 2, "12:00-17:00": 3 }"#,
        "{}",
        "{}",
        LONG,
    ));
    let p = s.servers[0].capacity_by_time.as_ref().unwrap();
    assert_eq!(s.servers[0].capacity, 3, "the most it ever is");
    assert_eq!(p.at(h(0.0)), 1, "22:00-02:00 wraps past midnight");
    assert_eq!(p.at(h(2.0)), 0, "zero outside the periods");
    assert_eq!(p.at(h(8.0)), 2);
    assert_eq!(p.at(h(16.99)), 3);
    assert_eq!(p.at(h(24.0 + 23.0)), 1, "the same every day");
    assert_eq!(p.next_change(h(0.0)), Some(h(2.0)));
    assert_eq!(p.next_change(h(2.0)), Some(h(8.0)));
    assert_eq!(p.next_change(h(9.0)), Some(h(12.0)));
    assert_eq!(p.next_change(h(17.0)), Some(h(22.0)));
    // Midnight is inside 22:00-02:00: not a change.
    assert_eq!(p.next_change(h(22.0)), Some(h(26.0)));

    let flat = CapacityProfile {
        periods: vec![(h(0.0), h(12.0), 2), (h(12.0), h(24.0), 2)],
    };
    assert_eq!(flat.next_change(h(5.0)), None, "never changes");
    assert_eq!(flat.max(), 2);
}

#[test]
fn the_same_capacity_all_day_gives_the_same_results() {
    let run = r#"{ replications: 3, run_length: "10 d", seed: 5 }"#;
    let arrivals = r#"interarrival: "exponential(1 min)""#;
    for (constant, by_time) in [
        (
            r#"process_time: "exponential(100 s)", capacity: 2"#,
            r#"process_time: "exponential(100 s)", capacity: { "00:00-12:00": 2, "12:00-24:00": 2 }"#,
        ),
        (
            r#"process_time: "exponential(100 s)", capacity: 4, needs: { staff: 1 }"#,
            r#"process_time: "exponential(100 s)", capacity: 4, needs: { staff: 1 }"#,
        ),
    ] {
        let a = spec(&model(
            arrivals,
            constant,
            "{ staff: { capacity: 2 } }",
            "{}",
            run,
        ));
        let b = spec(&model(
            arrivals,
            by_time,
            r#"{ staff: { capacity: { "00:00-24:00": 2 } } }"#,
            "{}",
            run,
        ));
        for r in 1..=3 {
            let (x, y) = (simulate(&a, r, &mut NoTrace), simulate(&b, r, &mut NoTrace));
            assert_eq!(x.sinks, y.sinks);
            assert_eq!(x.conveyors, y.conveyors);
            assert!((x.servers[0].busy - y.servers[0].busy).abs() < 1e-12);
            assert!((x.resources[0].busy - y.resources[0].busy).abs() < 1e-12);
            assert!(y.servers[0].off_shift.abs() < 1e-12);
        }
    }
}

#[test]
fn a_slot_that_closes_finishes_its_part_first() {
    // A part a minute into a 50 min process. Two slots until 00:30, then
    // one. Both parts started finish (at 50 and 51 min); the third starts
    // only when the second leaves, at 51, and isn't done by 101 min.
    let run = r#"{ replications: 1, run_length: "101 min", seed: 1 }"#;
    let exited = |capacity: &str| {
        let s = spec(&model(
            r#"interarrival: "1 min""#,
            &format!(r#"process_time: "50 min", capacity: {capacity}"#),
            "{}",
            "{}",
            run,
        ));
        simulate(&s, 1, &mut NoTrace).sinks[0].exited
    };
    assert_eq!(exited(r#"{ "00:00-00:30": 2, "00:30-24:00": 1 }"#), 2);
    // With two slots all the time, the third starts at 50 and is done at 100.
    assert_eq!(exited("2"), 3);
}

#[test]
fn units_off_duty_hand_out_nothing_until_more_come_on() {
    // One unit at night, three by day: a server waits for units, not slots.
    let run = r#"{ replications: 1, run_length: "1 d", seed: 1 }"#;
    let s = spec(&model(
        r#"interarrival: "1 min""#,
        r#"process_time: "10 min", capacity: 10, needs: { staff: 1 }"#,
        r#"{ staff: { capacity: { "00:00-12:00": 1, "12:00-24:00": 3 } } }"#,
        "{}",
        run,
    ));
    let r = simulate(&s, 1, &mut NoTrace);
    // 72 by the morning's one unit, 216 by the afternoon's three, less the
    // last of each of the three: done at 24:00, the end of the run.
    assert_eq!(r.sinks[0].exited, 72 + 216 - 3);
    assert!(
        (r.resources[0].busy - 1.0).abs() < 1e-9,
        "always busy while on duty"
    );
    // Off duty: two units of three for half the day.
    assert!((r.resources[0].off_shift - 1.0 / 3.0).abs() < 1e-9);
}

#[test]
fn utilization_is_a_share_of_the_capacity_on_duty() {
    // 30 an hour, 3 min each: 1.5 erlangs of work all day. Two on duty
    // 00:00-12:00 and four 12:00-24:00: 36 unit-hours of work a day out of
    // 72 on duty, so busy 50%; off duty, a quarter of the 96 unit-hours.
    let arrivals = r#"interarrival: "exponential(2 min)""#;
    for (server, resources) in [
        (
            r#"process_time: "exponential(3 min)", capacity: { "00:00-12:00": 2, "12:00-24:00": 4 }"#,
            "{}",
        ),
        (
            r#"process_time: "exponential(3 min)", capacity: 4, needs: { staff: 1 }"#,
            r#"{ staff: { capacity: { "00:00-12:00": 2, "12:00-24:00": 4 } } }"#,
        ),
    ] {
        let s = spec(&model(arrivals, server, resources, "{}", LONG));
        let results = replications(&s, 10);
        let (busy, off) = if resources == "{}" {
            (
                mean(&results, |r| r.servers[0].busy),
                mean(&results, |r| r.servers[0].off_shift),
            )
        } else {
            (
                mean(&results, |r| r.resources[0].busy),
                mean(&results, |r| r.resources[0].off_shift),
            )
        };
        assert!((busy - 0.5).abs() < 0.01, "busy {busy}");
        assert!((off - 0.25).abs() < 0.002, "off duty {off}");
    }
}

#[test]
fn waits_match_mmc_in_each_period() {
    // Periods of 12 h are long next to 3 min services, so each behaves
    // like a steady M/M/c queue: Erlang C with c = 2 (ρ = 0.75) at night
    // and c = 3 (ρ = 0.5) by day, as many arrivals in each.
    let s = spec(&model(
        r#"interarrival: "exponential(2 min)""#,
        r#"process_time: "exponential(3 min)", capacity: { "00:00-12:00": 2, "12:00-24:00": 3 }"#,
        "{}",
        "{}",
        LONG,
    ));
    let erlang_c = |c: u32, a: f64| {
        let rho = a / f64::from(c);
        let (mut term, mut sum) = (1.0, 0.0);
        for k in 0..c {
            sum += term;
            term *= a / f64::from(k + 1);
        }
        let last = term / (1.0 - rho);
        last / (sum + last)
    };
    let (lambda, mu, a) = (1.0 / 120.0, 1.0 / 180.0, 1.5);
    let wq = |c: u32| erlang_c(c, a) / (f64::from(c) * mu - lambda);
    let exact = (wq(2) + wq(3)) / 2.0;
    let results = replications(&s, 10);
    let wait = mean(&results, |r| r.conveyors[0].time.mean());
    // Transients at the changes make it a little off; within 5%.
    assert!(
        (wait - exact).abs() / exact < 0.05,
        "wait {wait:.1} s vs {exact:.1} s"
    );
}

#[test]
fn after_the_shift_the_work_in_hand_keeps_the_shifts_capacity() {
    // Staff on duty 09:00-17:00 finishing the work in hand; the capacity's
    // last period ends at 17:00 too. Overtime is worked by the shift's
    // units, not by none: the same as a fixed capacity of 2.
    let run = r#"{ replications: 2, run_length: "14 d", seed: 3 }"#;
    let schedules = r#"{ day: { shifts: ["09:00-17:00"], finish_work: true }, doors: { shifts: ["09:00-16:30"] } }"#;
    let arrivals = r#"interarrival: "exponential(5 min)", schedule: doors"#;
    let server = r#"process_time: "exponential(9 min)", capacity: 5, needs: { staff: 1 }"#;
    let fixed = spec(&model(
        arrivals,
        server,
        "{ staff: { capacity: 2, schedule: day } }",
        schedules,
        run,
    ));
    let by_time = spec(&model(
        arrivals,
        server,
        r#"{ staff: { capacity: { "09:00-13:00": 2, "13:00-17:00": 2 }, schedule: day } }"#,
        schedules,
        run,
    ));
    for r in 1..=2 {
        let (x, y) = (
            simulate(&fixed, r, &mut NoTrace),
            simulate(&by_time, r, &mut NoTrace),
        );
        assert_eq!(x.sinks, y.sinks);
        assert!(x.resources[0].overtime > 0.0);
        assert!((x.resources[0].overtime - y.resources[0].overtime).abs() < 1e-12);
        assert!((x.resources[0].busy - y.resources[0].busy).abs() < 1e-9);
        assert!((x.resources[0].off_shift - y.resources[0].off_shift).abs() < 1e-9);
    }
}

#[test]
fn capacity_errors() {
    let with = |server: &str, resources: &str| {
        errors(&model(
            r#"interarrival: "1 min""#,
            &format!(r#"process_time: "1 min", {server}"#),
            resources,
            "{}",
            LONG,
        ))
    };
    assert!(with(r#"capacity: { "08:00-10:00": 1, "09:00-11:00": 2 }"#, "{}").contains("overlaps"));
    assert!(with(r#"capacity: { "8 to 10": 1 }"#, "{}").contains("isn't a time of day"));
    assert!(with(r#"capacity: { "08:00-10:00": 1.5 }"#, "{}").contains("whole number"));
    assert!(with(r#"capacity: { "08:00-10:00": 0 }"#, "{}").contains("never has any capacity"));
    assert!(with("capacity: {}", "{}").contains("needs a capacity"));
    assert!(with("capacity: 0", "{}").contains("at least 1"));
    assert!(
        with(r#"capacity: { "08:00-10:00": 2 }, batch: 2"#, "{}")
            .contains("processes batches, so its capacity can't change")
    );
    assert!(
        with(
            "needs: { staff: 3 }",
            r#"{ staff: { capacity: { "08:00-10:00": 1, "10:00-12:00": 2 } } }"#
        )
        .contains("there are only 2")
    );
}
