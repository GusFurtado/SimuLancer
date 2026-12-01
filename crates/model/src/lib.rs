//! Model file loading: YAML parsing, validation and unit conversion.
//!
//! This is the only layer that knows about units. Everything it hands to the
//! engine is already in standard units (seconds as `SimTime`, meters).

mod build;
mod data;
mod diagnostic;
mod expr;
mod formula;
mod layout;
mod raw;
mod scenario;
mod units;
mod yaml_out;

use serde::de::DeserializeOwned;
use serde_saphyr::{MessageFormatter, UserMessageFormatter};
use simulancer_engine::Spec;

pub use data::{
    DataFiles, NoDataFiles, check_path as check_data_path, columns as data_columns, parse_column,
    row_count as data_rows,
};
pub use diagnostic::{Diagnostic, LoadError, Position};
pub use layout::{DrawnAs, LOOKS, Layout, PlacedConveyor, PlacedObject, load_layout};
pub use raw::{EventLog, SummaryItem};
pub use scenario::{
    Merged, SCENARIO_FORMAT, Scenario, ScenarioError, is_scenario, load_scenario,
    load_scenario_with_data, merge, parse_scenario,
};
pub use yaml_out::to_yaml;

/// The `format:` value this version reads.
pub const FORMAT: &str = "simulancer/0.1";

/// A loaded and validated model.
#[derive(Debug, Clone)]
pub struct Model {
    pub name: String,
    pub description: Option<String>,
    /// What flows through the model, for people: "part"/"parts" by default.
    pub words: Words,
    pub spec: Spec,
    pub outputs: Outputs,
    /// What the results should be (`expect:`), checked after a run.
    pub expectations: Vec<Expectation>,
    /// What the real system did (`observed:`), compared after a run.
    pub observations: Vec<Observation>,
}

/// Values of a measure observed in the real system, one per period (a week,
/// a month...), to compare with the model's.
#[derive(Debug, Clone, PartialEq)]
pub struct Observation {
    pub label: Option<String>,
    pub object: String,
    pub measure: String,
    pub values: Vec<Bound>,
    /// Where the values come from, for people.
    pub source: Option<String>,
    /// How far from the model (a share of its mean) still counts as close.
    pub close_within: Option<f64>,
    pub line: Option<u64>,
}

/// One expected result: a measure of an object, and the range its mean (or
/// its whole confidence interval) should stay in.
#[derive(Debug, Clone, PartialEq)]
pub struct Expectation {
    pub label: Option<String>,
    pub object: String,
    pub measure: String,
    pub at_least: Option<Bound>,
    pub at_most: Option<Bound>,
    /// The whole 95% interval must be in range, not only the mean.
    pub whole_interval: bool,
    /// Where it is in the file.
    pub line: Option<u64>,
}

/// A limit as written, with the readings it allows; which one applies
/// depends on the measure's unit.
#[derive(Debug, Clone, PartialEq)]
pub struct Bound {
    pub text: String,
    /// A plain number (counts, parts, throughput).
    pub number: Option<f64>,
    /// A time, in seconds (a plain number is in the model's time unit).
    pub seconds: Option<f64>,
    /// A percentage, as a share: `85%` is 0.85.
    pub share: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Words {
    pub one: String,
    pub many: String,
}

impl Default for Words {
    fn default() -> Self {
        Words {
            one: "part".into(),
            many: "parts".into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Outputs {
    pub event_log: EventLog,
    pub summary: Vec<SummaryItem>,
    pub throughput_per: ThroughputPer,
    /// Cost rates set on objects (`cost:`): the run reports costs when any is.
    pub costs: Costs,
}

/// Cost rates (`cost:` on objects), plain numbers in the model's one
/// currency, indexed like the spec's objects.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Costs {
    pub sources: Vec<Option<PartCost>>,
    pub servers: Vec<Option<TimeCost>>,
    pub resources: Vec<Option<TimeCost>>,
    pub vehicles: Vec<Option<TimeCost>>,
    /// Indexed like `Spec::conveyors`; only queues have one: each part
    /// waiting, per hour.
    pub conveyors: Vec<Option<f64>>,
}

impl Costs {
    /// Whether the model sets any cost.
    pub fn any(&self) -> bool {
        self.sources.iter().any(Option::is_some)
            || self.servers.iter().any(Option::is_some)
            || self.resources.iter().any(Option::is_some)
            || self.vehicles.iter().any(Option::is_some)
            || self.conveyors.iter().any(Option::is_some)
    }
}

/// What a unit of capacity (a server slot, a resource unit, a vehicle)
/// costs per hour.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TimeCost {
    /// Per hour it's available (on shift), busy or not.
    pub per_hour: f64,
    /// On top, per hour it's busy.
    pub busy_per_hour: f64,
    /// Per hour of overtime (`finish_work`).
    pub overtime_per_hour: f64,
}

/// What a source's parts cost.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PartCost {
    /// Each part created (or delivered, when restocking).
    pub per_part: f64,
    /// Each order placed (restocking).
    pub per_order: f64,
}

/// What throughput is counted per.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ThroughputPer {
    #[default]
    Hour,
    Day,
    Week,
    /// Per hour the schedule (an index into `Spec::schedules`) is on.
    WorkingHour(usize),
}

/// Parses and validates a model from YAML source text.
pub fn load_str(source: &str) -> Result<Model, LoadError> {
    load_with_data(source, &NoDataFiles)
}

/// [`load_str`] for a model that may read data files (`file:`), through
/// `data`.
pub fn load_with_data(source: &str, data: &dyn DataFiles) -> Result<Model, LoadError> {
    let raw: raw::RawModel = parse_yaml(source)?;
    build::build(raw, data).map_err(LoadError::Invalid)
}

/// A model file as a generic tree (maps in file order): what scenario change
/// paths address. Not validated; use [`load_str`] for that.
pub fn to_tree(source: &str) -> Result<serde_json::Value, LoadError> {
    parse_yaml(source)
}

/// Parses YAML with the project's strict settings.
fn parse_yaml<T: DeserializeOwned>(source: &str) -> Result<T, LoadError> {
    let options = serde_saphyr::options! {
        // Only `true`/`false` are booleans; `yes`, `no`, `on` and `off` are not.
        strict_booleans: true,
    };
    serde_saphyr::from_str_with_options(source, options).map_err(|err| {
        LoadError::Syntax(Diagnostic {
            position: err.location().as_ref().and_then(Position::from_location),
            message: UserMessageFormatter.format_message(&err).into_owned(),
        })
    })
}
