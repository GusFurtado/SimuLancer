//! The model's own measures (`Spec::measures`): what happens as parts enter
//! and leave the objects they name. Measuring only reads: it draws no random
//! numbers and changes nothing about the parts, so results stay the same
//! with or without measures.

use crate::SimTime;
use crate::results::{MeasureResult, Tally};
use crate::rng::Rng;
use crate::spec::{MAX_TIMED, MeasureKind, PartFilter, Place, Spec};

/// A part's start time for each time-between measure, in microseconds, or
/// [`NOT_STARTED`].
pub(crate) type Starts = [i64; MAX_TIMED];

pub(crate) const NOT_STARTED: i64 = i64::MIN;
pub(crate) const NO_STARTS: Starts = [NOT_STARTED; MAX_TIMED];

#[derive(Debug, Clone, Copy)]
enum Hook {
    /// Start the clock in this slot, if it isn't running.
    Start(usize),
    /// Stop the clock in the slot and record the time for the measure.
    End { measure: usize, slot: usize },
    /// Count the part for the measure.
    Count(usize),
}

pub(crate) struct Tracker<'a> {
    spec: &'a Spec,
    /// Some measure needs to follow parts: without one, every call returns at once.
    pub active: bool,
    /// Per place (see `index`): what happens as a part enters it, and as it
    /// leaves it (or reaches it, for a sink).
    on_enter: Vec<Vec<Hook>>,
    on_leave: Vec<Vec<Hook>>,
    times: Vec<Tally>,
    counts: Vec<u64>,
    /// Formulas take a stream, but measures' conditions never draw from it.
    rng: Rng,
}

impl<'a> Tracker<'a> {
    pub fn new(spec: &'a Spec, rng: Rng) -> Self {
        let places =
            spec.sources.len() + spec.servers.len() + spec.conveyors.len() + spec.sinks.len();
        let mut t = Tracker {
            spec,
            active: false,
            on_enter: vec![Vec::new(); places],
            on_leave: vec![Vec::new(); places],
            times: vec![Tally::default(); spec.measures.len()],
            counts: vec![0; spec.measures.len()],
            rng,
        };
        for (measure, m) in spec.measures.iter().enumerate() {
            match &m.kind {
                MeasureKind::Between { from, to, slot, .. } => {
                    let (from, to) = (t.index(*from), t.index(*to));
                    t.on_enter[from].push(Hook::Start(*slot));
                    t.on_leave[to].push(Hook::End {
                        measure,
                        slot: *slot,
                    });
                    t.active = true;
                }
                MeasureKind::Count { at, .. } => {
                    let at = t.index(*at);
                    t.on_leave[at].push(Hook::Count(measure));
                    t.active = true;
                }
                MeasureKind::Level { .. } => {}
            }
        }
        t
    }

    fn index(&self, place: Place) -> usize {
        let s = self.spec;
        match place {
            Place::Source(i) => i,
            Place::Server(i) => s.sources.len() + i,
            Place::Conveyor(i) => s.sources.len() + s.servers.len() + i,
            Place::Sink(i) => s.sources.len() + s.servers.len() + s.conveyors.len() + i,
        }
    }

    /// A part entered `place` (was created, for a source).
    pub fn entered(&mut self, place: Place, now: SimTime, starts: &mut Starts) {
        for hook in &self.on_enter[self.index(place)] {
            if let Hook::Start(slot) = *hook
                && starts[slot] == NOT_STARTED
            {
                starts[slot] = now.as_micros();
            }
        }
    }

    /// A part left `place` (reached it, for a sink).
    pub fn left(
        &mut self,
        place: Place,
        now: SimTime,
        entity: usize,
        attributes: &[f64],
        variables: &[f64],
        starts: &mut Starts,
    ) {
        let at = self.index(place);
        for i in 0..self.on_leave[at].len() {
            match self.on_leave[at][i] {
                Hook::End { measure, slot } => {
                    if starts[slot] == NOT_STARTED {
                        continue;
                    }
                    let started = starts[slot];
                    starts[slot] = NOT_STARTED;
                    if self.counts_part(measure, entity, attributes, variables, now) {
                        let seconds = (now.as_micros() - started) as f64 / 1e6;
                        self.times[measure].add(seconds);
                        self.counts[measure] += 1;
                    }
                }
                Hook::Count(measure) => {
                    if self.counts_part(measure, entity, attributes, variables, now) {
                        self.counts[measure] += 1;
                    }
                }
                Hook::Start(_) => {}
            }
        }
    }

    fn counts_part(
        &mut self,
        measure: usize,
        entity: usize,
        attributes: &[f64],
        variables: &[f64],
        now: SimTime,
    ) -> bool {
        let filter: &PartFilter = match &self.spec.measures[measure].kind {
            MeasureKind::Between { filter, .. } | MeasureKind::Count { filter, .. } => filter,
            MeasureKind::Level { .. } => return false,
        };
        (filter.types.is_empty() || filter.types.contains(&entity))
            && filter.when.as_ref().is_none_or(|when| {
                when.eval(attributes, entity, now, variables, &mut self.rng) != 0.0
            })
    }

    /// Starts measuring again after the warm-up. Clocks already running keep
    /// running: a part that started before the warm-up ended counts when it
    /// gets there, as for time in system.
    pub fn reset(&mut self) {
        self.times.iter_mut().for_each(|t| *t = Tally::default());
        self.counts.iter_mut().for_each(|n| *n = 0);
    }

    /// The results, given each server's and conveyor's mean number of parts
    /// (for levels).
    pub fn results(&self, server_parts: &[f64], conveyor_parts: &[f64]) -> Vec<MeasureResult> {
        self.spec
            .measures
            .iter()
            .enumerate()
            .map(|(i, m)| MeasureResult {
                time: self.times[i].clone(),
                count: self.counts[i],
                mean_parts: match &m.kind {
                    MeasureKind::Level { places } => places
                        .iter()
                        .map(|p| match *p {
                            Place::Server(s) => server_parts[s],
                            Place::Conveyor(c) => conveyor_parts[c],
                            // Validated: levels are of servers and connections.
                            Place::Source(_) | Place::Sink(_) => 0.0,
                        })
                        .sum(),
                    _ => 0.0,
                },
            })
            .collect()
    }
}
