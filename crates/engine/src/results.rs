//! What one replication measures, after the warm-up.

use crate::SimTime;

#[derive(Debug, Clone, PartialEq)]
pub struct ReplicationResult {
    pub replication: u32,
    /// Length of the measured period, in seconds (the experiment's run length).
    pub measured: f64,
    pub sources: Vec<SourceResult>,
    pub servers: Vec<ServerResult>,
    pub conveyors: Vec<ConveyorResult>,
    pub sinks: Vec<SinkResult>,
    pub resources: Vec<ResourceResult>,
    pub vehicles: Vec<FleetResult>,
    pub lines: Vec<LineResult>,
    /// The model's own measures, indexed like [`crate::Spec::measures`].
    pub measures: Vec<MeasureResult>,
    /// The model's variables, indexed like [`crate::Spec::variables`].
    pub variables: Vec<VariableResult>,
    /// Counts over the whole run, warm-up included, for conservation checks.
    pub totals: Totals,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceResult {
    pub created: u64,
    /// Parts discarded because the conveyor was full (`when_blocked: drop`).
    pub lost: u64,
    /// Fraction of time the source was stopped by a full conveyor (`when_blocked: wait`).
    pub blocked: f64,
    /// Restocking sources: orders placed, and the mean parts on order.
    pub orders: u64,
    pub on_order: f64,
}

/// State fractions are shares of the server's capacity over its working
/// time (all the time, or its shifts if it has a schedule), so idle, busy,
/// blocked and failed add up to 1. While the server is failed, all of its
/// capacity counts as failed. `off_shift` is the share of all time spent off
/// shift (even if it's also being repaired).
#[derive(Debug, Clone, PartialEq)]
pub struct ServerResult {
    /// Nothing to work on (starved).
    pub idle: f64,
    pub busy: f64,
    /// Finished parts waiting for room on the outgoing conveyor.
    pub blocked: f64,
    pub failed: f64,
    /// Share of all time not working because of its schedule.
    pub off_shift: f64,
    /// Parts that left the server.
    pub processed: u64,
    pub failures: u64,
    /// Share of working time a part was ready but resource units weren't
    /// (part of `idle`).
    pub waiting_for_resources: f64,
    /// Share of all time worked after a shift ended, finishing the work in
    /// hand (`finish_work`).
    pub overtime: f64,
    /// Share of the capacity's unit-time on duty in overtime: `overtime`
    /// itself unless the capacity varies by time of day. For costs.
    pub overtime_on_duty: f64,
    /// Setups for another part type, and the share of working time they
    /// took (part of `busy`).
    pub changeovers: u64,
    pub changeover: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResourceResult {
    /// Time-weighted share of units in use while on shift (all the time
    /// without a schedule).
    pub busy: f64,
    /// Share of time off shift.
    pub off_shift: f64,
    /// Share of all time worked after a shift ended (`finish_work`).
    pub overtime: f64,
    /// Share of the capacity's unit-time on duty in overtime: `overtime`
    /// itself unless the capacity varies by time of day. For costs.
    pub overtime_on_duty: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LineResult {
    /// Times the line moved on.
    pub moves: u64,
    /// Times a takt was up but a station wasn't done.
    pub stops: u64,
    /// Share of working time (all its stations on shift) stopped, waiting
    /// for a station past the takt.
    pub stopped: f64,
    /// Per station (in the line's order): stops it caused, as the last one
    /// to finish.
    pub stopped_by: Vec<u64>,
}

/// Shares are of the fleet's vehicle-time.
#[derive(Debug, Clone, PartialEq)]
pub struct FleetResult {
    /// Not idle: travelling, loading or unloading.
    pub busy: f64,
    /// Travelling empty to a pickup (part of `busy`).
    pub empty: f64,
    /// Parts delivered.
    pub trips: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConveyorResult {
    /// Time-weighted mean number of parts on the conveyor.
    pub mean_parts: f64,
    pub max_parts: u64,
    /// Fraction of time the conveyor held its full capacity.
    pub full: f64,
    /// Parts that got on the conveyor.
    pub entered: u64,
    /// Seconds from getting on to leaving, for parts that left. For a
    /// queue, the time waiting in it.
    pub time: Tally,
    /// The same, per part type (indexed like [`crate::Spec::entities`]).
    pub time_by_type: Vec<Tally>,
    /// Queues only: the times, for percentiles.
    pub times: Option<Histogram>,
    /// Queues with a target wait: parts that left within it.
    pub within_target: u64,
    /// Queues with a patience: parts that gave up waiting and left.
    pub gave_up: u64,
    /// Fraction of time it held nothing (for a stock: out of stock).
    pub empty: f64,
    /// Transports: seconds from a part being ready to its vehicle arriving.
    pub pickup_wait: Tally,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SinkResult {
    pub exited: u64,
    /// Seconds from creation to reaching the sink, for parts that exited.
    pub time_in_system: Tally,
    /// The same, per part type (indexed like [`crate::Spec::entities`]).
    pub by_type: Vec<TypeResult>,
    /// Where each exited part's time went, in seconds: processing at
    /// servers that add value, other processing, and traveling. The rest of
    /// its time in system it waited.
    pub value_added: Tally,
    pub other_processing: Tally,
    pub travel: Tally,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeResult {
    pub exited: u64,
    pub time_in_system: Tally,
}

/// One of the model's own measures; which field applies depends on its kind.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MeasureResult {
    /// Time between two points: seconds, for the parts that got there.
    pub time: Tally,
    /// Parts counted (a count measure), or measured (time between).
    pub count: u64,
    /// A level: the time-weighted mean of the parts in its objects.
    pub mean_parts: f64,
}

/// A variable over the measured period.
#[derive(Debug, Clone, PartialEq)]
pub struct VariableResult {
    /// Time-weighted mean.
    pub mean: f64,
    pub max: f64,
    /// At the end of the run.
    pub last: f64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Totals {
    /// By sources.
    pub created: u64,
    /// Parts made by assembly servers.
    pub assembled: u64,
    /// Components used up by assembly servers, and parts split into others.
    pub consumed: u64,
    /// Parts made by splitting others.
    pub split: u64,
    pub lost: u64,
    pub exited: u64,
    /// Parts still on conveyors, in servers or held by sources when the run
    /// ended. Conservation: created + assembled + split = exited + lost +
    /// consumed + in_system.
    pub in_system: u64,
}

/// Running statistics of individual observations.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tally {
    pub count: u64,
    sum: f64,
    sum_sq: f64,
    pub min: f64,
    pub max: f64,
}

impl Tally {
    pub fn add(&mut self, x: f64) {
        if self.count == 0 {
            self.min = x;
            self.max = x;
        } else {
            self.min = self.min.min(x);
            self.max = self.max.max(x);
        }
        self.count += 1;
        self.sum += x;
        self.sum_sq += x * x;
    }

    /// NaN when there are no observations.
    pub fn mean(&self) -> f64 {
        self.sum / self.count as f64
    }

    pub fn sd(&self) -> f64 {
        if self.count < 2 {
            return f64::NAN;
        }
        let n = self.count as f64;
        ((self.sum_sq - self.sum * self.sum / n) / (n - 1.0))
            .max(0.0)
            .sqrt()
    }
}

/// Durations in log-scale bins, for percentiles in bounded memory: each bin
/// is 1% wider than the one before, from 1 ms, so a percentile is within
/// about 0.5% of the exact value. Zero (no wait at all) is counted exactly.
///
/// The bin edges are computed with multiplications only, and a percentile is
/// a bin's geometric middle by `sqrt`: IEEE 754 rounds those exactly, so the
/// results are the same bits on every platform. The platform's `ln` and
/// `powf` are not: macOS's `powf` gave a different last bit than glibc's.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Histogram {
    zeros: u64,
    /// Bin i holds values in [EDGES[i], EDGES[i + 1]); values under the
    /// first edge go to bin 0, values past the last to the last bin.
    /// Grows as needed.
    bins: Vec<u64>,
    count: u64,
}

/// The bins' lower edges: 1 ms × 1.01^i, by repeated multiplication. 3,500
/// bins reach past 10^12 s, far beyond any run.
static EDGES: std::sync::LazyLock<Vec<f64>> = std::sync::LazyLock::new(|| {
    let mut edges = Vec::with_capacity(Histogram::BINS + 1);
    let mut edge = Histogram::FIRST;
    for _ in 0..=Histogram::BINS {
        edges.push(edge);
        edge *= Histogram::RATIO;
    }
    edges
});

impl Histogram {
    const FIRST: f64 = 1e-3;
    const RATIO: f64 = 1.01;
    const BINS: usize = 3500;

    pub fn add(&mut self, seconds: f64) {
        self.count += 1;
        if seconds <= 0.0 {
            self.zeros += 1;
            return;
        }
        let i = EDGES[..Self::BINS]
            .partition_point(|&edge| edge <= seconds)
            .saturating_sub(1);
        if i >= self.bins.len() {
            self.bins.resize(i + 1, 0);
        }
        self.bins[i] += 1;
    }

    /// The `q` quantile (0 to 1); NaN without observations.
    pub fn quantile(&self, q: f64) -> f64 {
        if self.count == 0 {
            return f64::NAN;
        }
        // The smallest value with at least q of the observations at or below it.
        let rank = ((q * self.count as f64).ceil() as u64).max(1);
        if rank <= self.zeros {
            return 0.0;
        }
        let mut seen = self.zeros;
        for (i, &n) in self.bins.iter().enumerate() {
            seen += n;
            if seen >= rank {
                // The bin's geometric middle.
                return (EDGES[i] * EDGES[i + 1]).sqrt();
            }
        }
        unreachable!("rank is at most count")
    }
}

/// Time-weighted average of a value that changes at event times. Exact:
/// integer value × integer microseconds.
#[derive(Debug, Clone, Default)]
pub(crate) struct TimeAverage {
    area: u128,
    value: u64,
    max: u64,
    last: SimTime,
    start: SimTime,
}

impl TimeAverage {
    pub fn set(&mut self, now: SimTime, value: u64) {
        let elapsed = (now - self.last).as_micros();
        debug_assert!(elapsed >= 0, "time went backwards");
        self.area += u128::from(self.value) * elapsed as u128;
        self.last = now;
        self.value = value;
        self.max = self.max.max(value);
    }

    /// The value it holds now.
    #[cfg(debug_assertions)]
    pub fn current(&self) -> u64 {
        self.value
    }

    /// Starts measuring from `now`, keeping the current value.
    pub fn reset(&mut self, now: SimTime) {
        self.area = 0;
        self.last = now;
        self.start = now;
        self.max = self.value;
    }

    /// Mean over [start, last]. Call `set` at the end time first.
    pub fn mean(&self) -> f64 {
        let span = (self.last - self.start).as_micros();
        if span == 0 {
            return self.value as f64;
        }
        self.area as f64 / span as f64
    }

    pub fn max(&self) -> u64 {
        self.max
    }
}

/// Time-weighted average of a number that changes at event times (a
/// variable): its value × seconds, summed.
#[derive(Debug, Clone, Default)]
pub(crate) struct FloatAverage {
    area: f64,
    value: f64,
    max: f64,
    last: SimTime,
    start: SimTime,
}

impl FloatAverage {
    pub fn new(value: f64) -> Self {
        FloatAverage {
            value,
            max: value,
            ..Default::default()
        }
    }

    pub fn set(&mut self, now: SimTime, value: f64) {
        self.area += self.value * (now - self.last).as_secs_f64();
        self.last = now;
        self.value = value;
        self.max = self.max.max(value);
    }

    /// Starts measuring from `now`, keeping the current value.
    pub fn reset(&mut self, now: SimTime) {
        self.area = 0.0;
        self.last = now;
        self.start = now;
        self.max = self.value;
    }

    /// Mean, max and last value from the start to `now`.
    pub fn result(&self, now: SimTime) -> VariableResult {
        let span = (now - self.start).as_secs_f64();
        let area = self.area + self.value * (now - self.last).as_secs_f64();
        VariableResult {
            mean: if span > 0.0 { area / span } else { self.value },
            max: self.max,
            last: self.value,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn histogram_quantiles_are_within_half_a_percent() {
        let mut h = Histogram::default();
        assert!(h.quantile(0.5).is_nan());
        for _ in 0..20 {
            h.add(0.0);
        }
        for i in 1..=80 {
            h.add(f64::from(i)); // 1 s .. 80 s
        }
        assert_eq!(h.quantile(0.1), 0.0);
        assert_eq!(h.quantile(0.2), 0.0);
        for (q, exact) in [(0.21, 1.0), (0.6, 40.0), (0.9, 70.0), (1.0, 80.0)] {
            let got = h.quantile(q);
            assert!((got / exact - 1.0).abs() < 0.006, "q {q}: {got} vs {exact}");
        }
    }

    /// The edges are 1 ms × 1.01^i to within rounding, and values on an
    /// edge, under the first or past the last land in the right bin.
    #[test]
    fn histogram_edges_and_extremes() {
        for i in [0, 1, 100, 1000, Histogram::BINS] {
            let exact = Histogram::FIRST * Histogram::RATIO.powi(i as i32);
            assert!((EDGES[i] / exact - 1.0).abs() < 1e-12, "edge {i}");
        }
        let mut h = Histogram::default();
        h.add(EDGES[700]);
        assert_eq!(
            h.bins.len(),
            701,
            "a value on an edge is in the bin above it"
        );
        let mut h = Histogram::default();
        h.add(1e-6);
        assert_eq!(h.bins, [1]);
        assert_eq!(h.quantile(1.0), (EDGES[0] * EDGES[1]).sqrt());
        let mut h = Histogram::default();
        h.add(1e20);
        assert_eq!(h.bins.len(), Histogram::BINS);
    }

    #[test]
    fn time_average_weights_by_duration() {
        let t = SimTime::from_micros;
        let mut avg = TimeAverage::default();
        avg.set(t(0), 2); // 2 for 10 µs
        avg.set(t(10), 4); // 4 for 30 µs
        avg.set(t(40), 0);
        assert_eq!(avg.mean(), (2.0 * 10.0 + 4.0 * 30.0) / 40.0);
        assert_eq!(avg.max(), 4);

        avg.reset(t(40));
        avg.set(t(50), 1);
        avg.set(t(60), 1);
        assert_eq!(avg.mean(), 0.5);
        assert_eq!(avg.max(), 1);
    }

    #[test]
    fn tally() {
        let mut tally = Tally::default();
        for x in [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0] {
            tally.add(x);
        }
        assert_eq!(tally.mean(), 5.0);
        assert!((tally.sd() - 2.138_089_935).abs() < 1e-9);
        assert_eq!((tally.min, tally.max), (2.0, 9.0));
    }
}
