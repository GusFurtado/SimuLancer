//! Validation: turns a [`RawModel`] into an engine [`Spec`], collecting every
//! problem instead of stopping at the first one.

use std::collections::HashMap;

use serde_saphyr::Spanned;
use simulancer_engine::SimTime;
use simulancer_engine::spec::{
    Arrivals, Attribute, CapacityProfile, Changeover, ConnectionKind, Conveyor, Count,
    Distribution, Experiment, Expr, Failure, FailureClock, Fleet, Hold, InputRule, MAX_ATTRIBUTES,
    MAX_CARRIED, MAX_TIMED, Measure, MeasureKind, Node, OnFailure, OrderQuantity, PacedLine,
    PartFilter, PerType, Place, QueueOrder, Resource, Restock, Routing, Schedule, Server,
    ServerKind, SetTarget, Sink, Source, Spec, Variable, WhenBlocked,
};

use crate::ThroughputPer;
use crate::data::{DataFiles, FileArgs, frequencies, read_column};
use crate::diagnostic::{Diagnostic, Position};
use crate::expr::{constant, parse_time_distribution_with};
use crate::formula::{self, Kind as FormulaKind, Names};
use crate::raw::{self, RawModel, Scalar};
use crate::units::{DefaultUnits, Dimension, convert_number, parse_quantity};
use crate::{Costs, FORMAT, Model, Outputs, PartCost, TimeCost, Words};

/// Periods of the day as (start, end, value, where it's written), in
/// seconds from midnight.
type DayPeriods<'a> = Vec<(f64, f64, f64, &'a Spanned<String>)>;

pub(crate) fn build(raw: RawModel, data: &dyn DataFiles) -> Result<Model, Vec<Diagnostic>> {
    let mut b = Builder {
        defaults: DefaultUnits::default(),
        diagnostics: Vec::new(),
        data,
        named: HashMap::new(),
    };

    if raw.format.value != FORMAT {
        b.error(
            &raw.format,
            format!(
                "unsupported format `{}` (this version reads `{FORMAT}`)",
                raw.format.value
            ),
        );
    }
    b.check_name(&raw.name);
    if let Some(units) = &raw.units {
        b.defaults.time = b.default_unit(&units.time, Dimension::Time);
        b.defaults.length = b.default_unit(&units.length, Dimension::Length);
    }

    // Named distributions, before anything uses them. Each is read where it's
    // defined, so a mistake in one is reported once, at its own line.
    for (name, value) in &raw.distributions.0 {
        b.check_name(name);
        let d = b.distribution_at(
            value,
            &value.value,
            &format!("distribution `{}`: ", name.value),
        );
        b.named.insert(name.value.clone(), d);
    }

    // Names. Entity types have their own namespace; sources, servers,
    // conveyors, queues and sinks share one, since connections refer to them
    // by name.
    let mut entity_index = HashMap::new();
    for (i, (name, _)) in raw.entities.0.iter().enumerate() {
        b.check_name(name);
        entity_index.insert(name.value.as_str(), i);
    }
    let entity_names: Vec<&str> = raw
        .entities
        .0
        .iter()
        .map(|(n, _)| n.value.as_str())
        .collect();
    let types = Types {
        index: &entity_index,
        names: &entity_names,
    };

    // Attributes have their own namespace: only formulas and `sets` name them.
    let mut attributes = Vec::new();
    let mut attribute_kinds: Vec<(&str, FormulaKind)> = Vec::new();
    for (i, (name, a)) in raw.attributes.0.iter().enumerate() {
        b.check_name(name);
        if let Some(message) = formula::reserved(&name.value) {
            b.error(name, message);
        }
        if i == MAX_ATTRIBUTES {
            b.error(
                name,
                format!("a model can have at most {MAX_ATTRIBUTES} attributes"),
            );
        }
        let default = match &a.default.value {
            Scalar::Number(n) if n.is_finite() => Some((*n, FormulaKind::Number)),
            Scalar::Text(t) => parse_quantity(t, Dimension::Time, &DefaultUnits::default())
                .map(|v| (v, FormulaKind::Time))
                .ok()
                .or_else(|| {
                    t.trim()
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite())
                        .map(|v| (v, FormulaKind::Number))
                }),
            Scalar::Number(_) => None,
        };
        match default {
            Some((value, kind)) => {
                attributes.push(Attribute {
                    name: name.value.clone(),
                    time: kind == FormulaKind::Time,
                    default: value,
                });
                attribute_kinds.push((&name.value, kind));
            }
            None => b.error(
                &a.default,
                format!(
                    "the default of `{}` is a plain number (`0`) or a time (`0 s`)",
                    name.value
                ),
            ),
        }
    }
    // Variables share the formulas' namespace with attributes.
    let mut variables = Vec::new();
    let mut variable_names: Vec<&str> = Vec::new();
    for (name, v) in &raw.variables.0 {
        b.check_name(name);
        if let Some(message) = formula::reserved(&name.value) {
            b.error(name, message.replace("an attribute's", "a variable's"));
        }
        if attribute_kinds.iter().any(|(n, _)| *n == name.value) {
            b.error(
                name,
                format!(
                    "`{}` is already an attribute; a variable needs a name of its own",
                    name.value
                ),
            );
        }
        let initial = match &v.value {
            Scalar::Number(n) => Some(*n),
            Scalar::Text(t) => t.trim().parse::<f64>().ok(),
        };
        match initial {
            Some(n) if n.is_finite() => {
                variables.push(Variable {
                    name: name.value.clone(),
                    initial: n,
                });
                variable_names.push(&name.value);
            }
            _ => b.error(
                v,
                format!(
                    "the starting value of `{}` is a plain number, like `0`",
                    name.value
                ),
            ),
        }
    }
    let names = Names {
        attributes: &attribute_kinds,
        entities: &entity_names,
        variables: &variable_names,
    };
    // Signals: named by the objects that send them, in the order first sent.
    let mut signal_names: Vec<String> = Vec::new();
    let mut signal_sent_at: Vec<&Spanned<raw::RawNames>> = Vec::new();
    for sent in raw
        .sources
        .0
        .iter()
        .filter_map(|(_, s)| s.signals.as_ref())
        .chain(raw.servers.0.iter().filter_map(|(_, s)| s.signals.as_ref()))
        .chain(raw.sinks.0.iter().filter_map(|(_, s)| s.signals.as_ref()))
    {
        for signal in &sent.value.0 {
            if !signal_names.contains(signal) {
                signal_names.push(signal.clone());
                signal_sent_at.push(sent);
            }
        }
    }
    let mut awaited = vec![false; signal_names.len()];

    // Schedules have their own namespace: only `schedule:` fields name them.
    let mut schedules = Vec::new();
    for (name, s) in &raw.schedules.0 {
        b.check_name(name);
        if let Some(periods) = b.schedule(name, s) {
            schedules.push(Schedule {
                name: name.value.clone(),
                periods,
                finish_work: s.finish_work,
            });
        }
    }
    let schedule_names: Vec<&str> = raw
        .schedules
        .0
        .iter()
        .map(|(n, _)| n.value.as_str())
        .collect();
    let mut objects: HashMap<&str, Object> = HashMap::new();
    let all_names = [
        (
            raw.sources.0.iter().map(|(n, _)| n).collect::<Vec<_>>(),
            Kind::Source,
        ),
        (raw.servers.0.iter().map(|(n, _)| n).collect(), Kind::Server),
        (
            raw.conveyors.0.iter().map(|(n, _)| n).collect(),
            Kind::Conveyor,
        ),
        (raw.queues.0.iter().map(|(n, _)| n).collect(), Kind::Queue),
        (
            raw.transports.0.iter().map(|(n, _)| n).collect(),
            Kind::Transport,
        ),
        (raw.vehicles.0.iter().map(|(n, _)| n).collect(), Kind::Fleet),
        (raw.sinks.0.iter().map(|(n, _)| n).collect(), Kind::Sink),
        (
            raw.resources.0.iter().map(|(n, _)| n).collect(),
            Kind::Resource,
        ),
    ];
    for (names, kind) in &all_names {
        for (i, name) in names.iter().enumerate() {
            b.check_name(name);
            match objects.get(name.value.as_str()) {
                Some(existing) => b.error(
                    name,
                    format!(
                        "`{}` is already used by a {}; names must be unique across sources, servers, conveyors, queues, transports, vehicles, sinks and resources",
                        name.value,
                        existing.kind.describe()
                    ),
                ),
                None => {
                    objects.insert(&name.value, Object { kind: *kind, index: i });
                }
            }
        }
    }

    // Conveyors first, so sources and servers can find their connections.
    let mut source_outputs: Vec<Vec<usize>> = vec![Vec::new(); raw.sources.0.len()];
    let mut server_inputs: Vec<Vec<usize>> = vec![Vec::new(); raw.servers.0.len()];
    let mut server_outputs: Vec<Vec<usize>> = vec![Vec::new(); raw.servers.0.len()];
    let mut sink_inputs: Vec<Vec<usize>> = vec![Vec::new(); raw.sinks.0.len()];
    let mut conveyors = Vec::new();
    // A conveyor pointing at a misspelled name would also leave its intended
    // target "unconnected"; skip those follow-on errors and report only the cause.
    let mut endpoints_ok = true;
    for (i, (name, c)) in raw.conveyors.0.iter().enumerate() {
        let from = b.endpoint(&objects, "conveyor", name, &c.from, End::From);
        let to = b.endpoint(&objects, "conveyor", name, &c.to, End::To);
        endpoints_ok &= from.is_some() && to.is_some();
        match from {
            Some(Node::Source(s)) => source_outputs[s].push(i),
            Some(Node::Server(s)) => server_outputs[s].push(i),
            _ => {}
        }
        match to {
            Some(Node::Server(s)) => server_inputs[s].push(i),
            Some(Node::Sink(s)) => sink_inputs[s].push(i),
            _ => {}
        }
        let length = b.positive_quantity(&c.length, Dimension::Length, "length");
        let speed = b.positive_quantity(&c.speed, Dimension::Speed, "speed");
        let spacing = b.positive_quantity(&c.spacing, Dimension::Length, "spacing");
        let capacity = match (length, spacing) {
            (Some(length), Some(spacing)) => {
                // Tolerance so that e.g. 0.3 m / 0.1 m counts as 3, not 2.
                let fit = (length / spacing + 1e-9).floor();
                if fit < 1.0 {
                    b.error(
                        &c.spacing,
                        format!(
                            "conveyor `{}` is shorter than one spacing, so it can't hold any parts",
                            name.value
                        ),
                    );
                    None
                } else {
                    Some(fit.min(u32::MAX as f64) as u32)
                }
            }
            _ => None,
        };
        if let (Some(from), Some(to), Some(length), Some(speed), Some(spacing), Some(capacity)) =
            (from, to, length, speed, spacing, capacity)
        {
            conveyors.push(Conveyor {
                name: name.value.clone(),
                kind: ConnectionKind::Conveyor,
                from,
                to,
                length,
                speed,
                spacing,
                accumulating: matches!(c.kind, raw::ConveyorKind::Accumulating),
                capacity,
                target_wait: None,
                starts_with: None,
                order: QueueOrder::FirstIn,
                patience: None,
                hold: None,
            });
        }
    }

    // Queues come after the conveyors in `Spec::conveyors`.
    for (j, (name, q)) in raw.queues.0.iter().enumerate() {
        let i = raw.conveyors.0.len() + j;
        let from = b.endpoint(&objects, "queue", name, &q.from, End::From);
        let to = b.endpoint(&objects, "queue", name, &q.to, End::To);
        endpoints_ok &= from.is_some() && to.is_some();
        match from {
            Some(Node::Source(s)) => source_outputs[s].push(i),
            Some(Node::Server(s)) => server_outputs[s].push(i),
            _ => {}
        }
        match to {
            Some(Node::Server(s)) => server_inputs[s].push(i),
            Some(Node::Sink(s)) => sink_inputs[s].push(i),
            _ => {}
        }
        let capacity = match &q.capacity {
            Some(c) if c.value == 0 => {
                b.error(
                    c,
                    format!(
                        "queue `{}` needs room for at least one part; leave `capacity` out for no limit",
                        name.value
                    ),
                );
                None
            }
            Some(c) => Some(Some(c.value)),
            None => Some(None),
        };
        let target_wait = match &q.target_wait {
            None => Some(None),
            Some(t) => b
                .positive_quantity(t, Dimension::Time, "target_wait")
                .map(Some),
        };
        let order = match &q.order {
            None => Some(QueueOrder::FirstIn),
            Some(order) => b.queue_order(order, &names),
        };
        let patience = match &q.patience {
            None => Some(None),
            Some(p) => b
                .per_type_distribution(
                    p,
                    &types,
                    &format!("queue `{}` has a patience for", name.value),
                )
                .map(Some),
        };
        let hold = match &q.hold {
            None => Some(None),
            Some(h) => b.hold(name, h, &signal_names, &variable_names).map(|hold| {
                if let Hold::Signal { signal, .. } = hold {
                    awaited[signal] = true;
                }
                Some(hold)
            }),
        };
        if let (
            Some(from),
            Some(to),
            Some(capacity),
            Some(target_wait),
            Some(order),
            Some(patience),
            Some(hold),
        ) = (from, to, capacity, target_wait, order, patience, hold)
        {
            conveyors.push(Conveyor {
                order,
                patience,
                hold,
                ..Conveyor::queue(name.value.clone(), from, to, capacity, target_wait)
            });
        }
    }

    // Vehicles: where they start, how fast, how long to load and unload.
    let mut vehicles = Vec::new();
    for (name, f) in &raw.vehicles.0 {
        if f.count.value == 0 {
            b.error(
                &f.count,
                format!("vehicles `{}` need a count of at least 1", name.value),
            );
        }
        let speed = b.positive_quantity(&f.speed, Dimension::Speed, "speed");
        let zero = Spanned {
            value: Scalar::Text("0 s".into()),
            referenced: name.referenced,
            defined: name.defined,
        };
        let load_time = b.distribution(f.load_time.as_ref().unwrap_or(&zero));
        let unload_time = b.distribution(f.unload_time.as_ref().unwrap_or(&zero));
        let home = match objects.get(f.home.value.as_str()) {
            Some(Object {
                kind: Kind::Source,
                index,
            }) => Some(Node::Source(*index)),
            Some(Object {
                kind: Kind::Server,
                index,
            }) => Some(Node::Server(*index)),
            Some(Object {
                kind: Kind::Sink,
                index,
            }) => Some(Node::Sink(*index)),
            _ => {
                b.error(
                    &f.home,
                    format!(
                        "`home` is a source, server or sink, and `{}` isn't one",
                        f.home.value
                    ),
                );
                None
            }
        };
        if let (Some(speed), Some(load_time), Some(unload_time), Some(home)) =
            (speed, load_time, unload_time, home)
        {
            vehicles.push(Fleet {
                name: name.value.clone(),
                count: f.count.value.max(1),
                speed,
                load_time,
                unload_time,
                home,
            });
        }
    }

    // Transports come after the queues in `Spec::conveyors`.
    for (k, (name, t)) in raw.transports.0.iter().enumerate() {
        let i = raw.conveyors.0.len() + raw.queues.0.len() + k;
        let from = b.endpoint(&objects, "transport", name, &t.from, End::From);
        let to = b.endpoint(&objects, "transport", name, &t.to, End::To);
        endpoints_ok &= from.is_some() && to.is_some();
        match from {
            Some(Node::Source(s)) => source_outputs[s].push(i),
            Some(Node::Server(s)) => server_outputs[s].push(i),
            _ => {}
        }
        match to {
            Some(Node::Server(s)) => server_inputs[s].push(i),
            Some(Node::Sink(s)) => sink_inputs[s].push(i),
            _ => {}
        }
        let fleet = raw
            .vehicles
            .0
            .iter()
            .position(|(n, _)| n.value == t.by.value);
        if fleet.is_none() {
            b.error(
                &t.by,
                format!(
                    "`by` names vehicles, and there are no vehicles `{}`",
                    t.by.value
                ),
            );
        }
        let distance = b.positive_quantity(&t.distance, Dimension::Length, "distance");
        let capacity = match &t.capacity {
            Some(c) if c.value == 0 => {
                b.error(c, format!("transport `{}` needs room for at least one part; leave `capacity` out for no limit", name.value));
                None
            }
            Some(c) => Some(Some(c.value)),
            None => Some(None),
        };
        if let (Some(from), Some(to), Some(fleet), Some(distance), Some(capacity)) =
            (from, to, fleet, distance, capacity)
        {
            conveyors.push(Conveyor::transport(
                name.value.clone(),
                from,
                to,
                capacity,
                fleet,
                distance,
            ));
        }
    }

    let conveyor_names: Vec<&str> = raw
        .conveyors
        .0
        .iter()
        .map(|(n, _)| n.value.as_str())
        .chain(raw.queues.0.iter().map(|(n, _)| n.value.as_str()))
        .chain(raw.transports.0.iter().map(|(n, _)| n.value.as_str()))
        .collect();

    let mut sources = Vec::new();
    for (i, (name, s)) in raw.sources.0.iter().enumerate() {
        let creates = b.creates(name, &s.creates, &types);
        let interarrival = match (&s.interarrival, &s.arrivals_per_hour) {
            _ if s.restocks.is_some() => b.restock(name, s, &raw).map(Arrivals::Restock),
            _ if s.arrival_times.is_some() => b.arrival_times(name, s).map(Arrivals::Trace),
            (Some(gap), None) => b.distribution(gap).map(Arrivals::Interarrival),
            (None, Some(profile)) => b.arrival_profile(name, profile).map(Arrivals::Profile),
            (Some(gap), Some(_)) => {
                b.error(
                    gap,
                    format!(
                        "source `{}` has both `interarrival` and `arrivals_per_hour`; keep one",
                        name.value
                    ),
                );
                None
            }
            (None, None) => {
                b.error(
                    name,
                    format!(
                        "source `{}` needs `interarrival` (time between arrivals), `arrivals_per_hour` (a rate by time of day) or `restocks` (a queue it keeps stocked)",
                        name.value
                    ),
                );
                None
            }
        };
        let group = match &s.group {
            None => Some(None),
            Some(g) => b.count(g, "`group`").map(Some),
        };
        let sets = b.sets(&s.sets, &names);
        let schedule = b.schedule_ref(name, &s.schedule, &schedule_names);
        let output = endpoints_ok
            .then(|| {
                b.output_rule(
                    name,
                    "source",
                    &s.output,
                    &source_outputs[i],
                    &conveyor_names,
                    &types,
                    &names,
                )
            })
            .flatten();
        if let (
            Some(creates),
            Some(interarrival),
            Some(group),
            Some((outputs, routing)),
            Some(schedule),
            Some(sets),
        ) = (creates, interarrival, group, output, schedule, sets)
        {
            sources.push(Source {
                name: name.value.clone(),
                creates,
                arrivals: interarrival,
                group,
                when_blocked: match s.when_blocked {
                    raw::WhenBlocked::Wait => WhenBlocked::Wait,
                    raw::WhenBlocked::Drop => WhenBlocked::Drop,
                },
                outputs,
                routing,
                schedule,
                sets,
                signals: b.signals_sent(&s.signals, &signal_names),
            });
        }
    }

    let mut resources = Vec::new();
    for (name, r) in &raw.resources.0 {
        let schedule = b.schedule_ref(name, &r.schedule, &schedule_names).flatten();
        let (capacity, capacity_by_time) = b
            .capacity(&format!("resource `{}`", name.value), &r.capacity)
            .unwrap_or((0, None));
        let mut order = Vec::new();
        for server in r.order.iter().flat_map(|o| &o.value) {
            let needs_it =
                |s: &raw::RawServer| s.needs.0.iter().any(|(n, _)| n.value == name.value);
            match raw
                .servers
                .0
                .iter()
                .position(|(n, _)| n.value == server.value)
            {
                Some(i) if !needs_it(&raw.servers.0[i].1) => b.error(
                    server,
                    format!(
                        "server `{}` doesn't need `{}`, so it can't be in its `order`",
                        server.value, name.value
                    ),
                ),
                Some(i) if order.contains(&i) => {
                    b.error(server, format!("`{}` is listed twice", server.value))
                }
                Some(i) => order.push(i),
                None => b.error(
                    server,
                    format!("`order` lists servers, and `{}` isn't one", server.value),
                ),
            }
        }
        resources.push(Resource {
            name: name.value.clone(),
            capacity,
            capacity_by_time,
            schedule,
            order,
        });
    }

    let mut servers = Vec::new();
    for (i, (name, s)) in raw.servers.0.iter().enumerate() {
        let kind = b.server_kind(name, s, &types);
        let mut capacity_by_time = None;
        let capacity = match &s.capacity {
            Some(c) => match b.capacity(&format!("server `{}`", name.value), c) {
                Some((_, Some(_))) if matches!(kind, Some(ServerKind::Batch(_))) => {
                    b.error(
                        c,
                        format!(
                            "server `{}` processes batches, so its capacity can't change with the time of day",
                            name.value
                        ),
                    );
                    None
                }
                Some((n, profile)) => {
                    if let Some(ServerKind::Batch(batch)) = kind
                        && n % batch != 0
                    {
                        b.error(
                            c,
                            format!(
                                "server `{}` processes batches of {batch}, so its capacity must be a multiple of {batch}",
                                name.value
                            ),
                        );
                    }
                    capacity_by_time = profile;
                    Some(n)
                }
                None => None,
            },
            // A batch server holds one batch by default.
            None => Some(match kind {
                Some(ServerKind::Batch(n)) => n,
                _ => 1,
            }),
        };
        if kind.as_ref().is_some_and(|k| *k != ServerKind::Single)
            && matches!(s.process_time.value, raw::RawPerType::ByType(_))
        {
            b.error(
                &s.process_time,
                format!(
                    "server `{}` processes batches or kits, so it has one process time, not one per part type",
                    name.value
                ),
            );
        }
        let process_time = b.per_type_distribution(
            &s.process_time,
            &types,
            &format!("server `{}` has a process time for", name.value),
        );
        let schedule = b.schedule_ref(name, &s.schedule, &schedule_names);
        let needs = b.resource_units(name, "needs", &s.needs, &objects, &raw);
        let takes = b.resource_units(name, "takes", &s.takes, &objects, &raw);
        let needs_ok = needs.is_some() && takes.is_some();
        let (needs, takes) = (needs.unwrap_or_default(), takes.unwrap_or_default());
        let mut gives_back = Vec::new();
        for resource in s.gives_back.iter().flat_map(|g| &g.value) {
            match objects.get(resource.value.as_str()) {
                Some(Object {
                    kind: Kind::Resource,
                    index,
                }) => gives_back.push(*index),
                _ => b.error(
                    resource,
                    format!(
                        "`gives_back` lists resources, and `{}` isn't one",
                        resource.value
                    ),
                ),
            }
        }
        let mut failures = Vec::new();
        let mut failures_ok = true;
        for (j, f) in s.failures.iter().enumerate() {
            b.check_name(&f.name);
            if s.failures[..j].iter().any(|g| g.name.value == f.name.value) {
                b.error(
                    &f.name,
                    format!(
                        "server `{}` has two failures named `{}`",
                        name.value, f.name.value
                    ),
                );
            }
            let uptime = b.distribution(&f.uptime);
            let downtime = b.distribution(&f.downtime);
            match (uptime, downtime) {
                (Some(uptime), Some(downtime)) => failures.push(Failure {
                    name: f.name.value.clone(),
                    uptime,
                    downtime,
                    clock: match f.counts {
                        raw::FailureClock::BusyTime => FailureClock::BusyTime,
                        raw::FailureClock::ClockTime => FailureClock::ClockTime,
                    },
                    on_failure: match f.on_failure {
                        raw::OnFailure::Resume => OnFailure::Resume,
                        raw::OnFailure::Restart => OnFailure::Restart,
                    },
                }),
                _ => failures_ok = false,
            }
        }
        let splits_into = match &s.splits_into {
            None => Some(None),
            Some(split) => match split.value.0.as_slice() {
                [(entity, count)] => {
                    let entity = b.part_type(entity, &entity.value, &types, "`splits_into` names");
                    let count = b.count(
                        &Spanned {
                            value: count.clone(),
                            referenced: split.referenced,
                            defined: split.defined,
                        },
                        "the number of parts in `splits_into`",
                    );
                    match (entity, count) {
                        (Some(e), Some(c)) => Some(Some((e, c))),
                        _ => None,
                    }
                }
                _ => {
                    b.error(
                        split,
                        "`splits_into` names one part type and how many, like `{ carton: 12 }`"
                            .to_string(),
                    );
                    None
                }
            },
        };
        let changeover = match &s.changeover {
            None => Some(None),
            Some(c) => b.changeover(name, c, &types).map(Some),
        };
        let input = endpoints_ok
            .then(|| b.input_rule(name, &s.input, &server_inputs[i], &conveyor_names, &names))
            .flatten();
        let sets = b.sets(&s.sets, &names);
        let output = endpoints_ok
            .then(|| {
                b.output_rule(
                    name,
                    "server",
                    &s.output,
                    &server_outputs[i],
                    &conveyor_names,
                    &types,
                    &names,
                )
            })
            .flatten();
        if let (
            Some(capacity),
            Some(process_time),
            true,
            true,
            Some((inputs, input_rule)),
            Some((outputs, routing)),
            Some(schedule),
            Some(kind),
            Some(splits_into),
            Some(changeover),
            Some(sets),
        ) = (
            capacity,
            process_time,
            failures_ok,
            needs_ok,
            input,
            output,
            schedule,
            kind,
            splits_into,
            changeover,
            sets,
        ) {
            servers.push(Server {
                name: name.value.clone(),
                capacity,
                capacity_by_time,
                splits_into,
                changeover,
                process_time,
                needs,
                takes,
                gives_back,
                value_added: s.value_added,
                schedule,
                kind,
                failures,
                inputs,
                input_rule,
                outputs,
                routing,
                sets,
                signals: b.signals_sent(&s.signals, &signal_names),
            });
        }
    }

    let mut sinks = Vec::new();
    for (i, (name, _)) in raw.sinks.0.iter().enumerate() {
        if endpoints_ok && sink_inputs[i].is_empty() {
            b.error(
                name,
                format!("sink `{}` has no incoming conveyor or queue", name.value),
            );
        }
        let sink = &raw.sinks.0[i].1;
        let sets = b.sets_only_variables(name, &sink.sets, &names);
        sinks.push(Sink {
            name: name.value.clone(),
            sets: sets.unwrap_or_default(),
            signals: b.signals_sent(&sink.signals, &signal_names),
        });
    }
    for (signal, sent) in signal_names.iter().zip(&signal_sent_at) {
        if !awaited[signal_names
            .iter()
            .position(|n| n == signal)
            .expect("listed")]
        {
            b.error(
                *sent,
                format!(
                    "no queue holds for the signal `{signal}`: give a queue `hold: {{ signal: {signal} }}`, or remove it"
                ),
            );
        }
    }
    let measures = b.measures(&raw, &objects, &types, &names);
    if raw.sources.0.is_empty() {
        b.diagnostics.push(Diagnostic {
            position: None,
            message: "the model has no sources".to_string(),
        });
    }

    let experiment = b.experiment(&raw.experiment);
    let (expectations, problems) = expectations(&raw, &b.defaults);
    b.diagnostics.extend(problems);
    let (observations, problems) = observations(&raw, &b.defaults);
    b.diagnostics.extend(problems);
    // Paced lines: their own namespace (only `lines` names them).
    let mut lines = Vec::new();
    let mut in_a_line: Vec<Option<&str>> = vec![None; raw.servers.0.len()];
    for (name, l) in &raw.lines.0 {
        b.check_name(name);
        let takt = b.positive_quantity(&l.takt, Dimension::Time, "takt");
        let mut stations = Vec::new();
        let mut ok = true;
        for station in &l.stations.value {
            let Some(i) = raw.servers.0.iter().position(|(n, _)| n.value == *station) else {
                b.error(
                    &l.stations,
                    format!("line `{}`: `{station}` isn't a server", name.value),
                );
                ok = false;
                continue;
            };
            if raw.servers.0[i]
                .1
                .capacity
                .as_ref()
                .is_some_and(|c| !matches!(c.value, raw::RawCapacity::Fixed(1)))
                || raw.servers.0[i].1.batch.is_some()
            {
                b.error(&l.stations, format!("line `{}`: station `{station}` must hold one part at a time (capacity 1, no batches)", name.value));
                ok = false;
            }
            if let Some(other) = in_a_line[i] {
                b.error(
                    &l.stations,
                    format!("`{station}` is already a station of line `{other}`"),
                );
                ok = false;
            }
            in_a_line[i] = Some(name.value.as_str());
            stations.push(i);
        }
        if l.stations.value.len() < 2 {
            b.error(
                &l.stations,
                format!("line `{}` needs at least two stations", name.value),
            );
            ok = false;
        }
        if let (true, Some(takt)) = (ok, takt) {
            lines.push(PacedLine {
                name: name.value.clone(),
                stations,
                takt: SimTime::from_secs_f64(takt),
            });
        }
    }
    let words = match &raw.parts {
        None => Words::default(),
        Some(w) => {
            for word in [&w.one, &w.many] {
                let text = word.value.trim();
                if text.is_empty() || text.len() > 40 || text.contains(['\n', '{', '}']) {
                    b.error(
                        word,
                        "`parts` words are short names, like `one: customer, many: customers`"
                            .to_string(),
                    );
                }
            }
            Words {
                one: w.one.value.trim().to_string(),
                many: w.many.value.trim().to_string(),
            }
        }
    };
    let throughput_per = match &raw.outputs.throughput_per {
        None => ThroughputPer::Hour,
        Some(per) => match per.value.as_str() {
            "hour" => ThroughputPer::Hour,
            "day" => ThroughputPer::Day,
            "week" => ThroughputPer::Week,
            name => match schedule_names.iter().position(|s| *s == name) {
                Some(i) => ThroughputPer::WorkingHour(i),
                None => {
                    b.error(
                        per,
                        format!(
                            "`throughput_per` is `hour`, `day`, `week` or a schedule's name (for per working hour), not `{name}`"
                        ),
                    );
                    ThroughputPer::Hour
                }
            },
        },
    };

    let costs = costs(&mut b, &raw);

    if !b.diagnostics.is_empty() {
        // File order; errors without a position last.
        b.diagnostics.sort_by_key(|d| {
            d.position
                .map_or((true, 0, 0), |p| (false, p.line, p.column))
        });
        return Err(b.diagnostics);
    }

    let mut spec = Spec {
        entities: raw
            .entities
            .0
            .iter()
            .map(|(n, _)| n.value.clone())
            .collect(),
        attributes,
        sources,
        servers,
        conveyors,
        sinks,
        resources,
        schedules,
        vehicles,
        lines,
        measures,
        variables,
        signals: signal_names,
        experiment: experiment.expect("no diagnostics means the experiment is valid"),
    };
    check_reachability(&spec, &raw)?;
    check_part_types(&spec, &raw)?;
    check_stock(&mut spec, &raw)?;
    check_carried(&spec, &raw)?;

    Ok(Model {
        expectations,
        observations,
        name: raw.name.value,
        description: raw.description,
        words,
        spec,
        outputs: Outputs {
            event_log: raw.outputs.event_log,
            summary: raw.outputs.summary,
            throughput_per,
            costs,
        },
    })
}

/// Whether a formula draws at random.
fn draws(e: &Expr) -> bool {
    match e {
        Expr::Draw { .. } => true,
        Expr::Neg(x) | Expr::Not(x) => draws(x),
        Expr::Binary(_, a, b) => draws(a) || draws(b),
        Expr::Value(_)
        | Expr::Seconds(_)
        | Expr::Attribute(_)
        | Expr::Variable(_)
        | Expr::Now
        | Expr::IsType(_) => false,
    }
}

/// The `cost:` of each object: only the rates that apply to it, each a
/// number of zero or more.
fn costs(b: &mut Builder, raw: &RawModel) -> Costs {
    use raw::RawCost;
    const TIME: &[&str] = &["per_hour", "busy_per_hour", "overtime_per_hour"];
    // Vehicles have no schedule, so no overtime.
    const FLEET: &[&str] = &["per_hour", "busy_per_hour"];
    fn rates(c: &RawCost) -> [(&'static str, &Option<Spanned<f64>>); 6] {
        [
            ("per_hour", &c.per_hour),
            ("busy_per_hour", &c.busy_per_hour),
            ("overtime_per_hour", &c.overtime_per_hour),
            ("per_part", &c.per_part),
            ("per_order", &c.per_order),
            ("per_part_hour", &c.per_part_hour),
        ]
    }
    // The rates set, checked against what this kind of object takes.
    let read = |b: &mut Builder, what: &str, name: &str, c: &RawCost, allowed: &[&str]| {
        let mut ok = true;
        for (key, rate) in rates(c) {
            let Some(rate) = rate else { continue };
            if !allowed.contains(&key) {
                b.error(
                    rate,
                    format!(
                        "{what} `{name}` has no `{key}` cost: its `cost` takes {}",
                        allowed
                            .iter()
                            .map(|k| format!("`{k}`"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                );
                ok = false;
            } else if !(rate.value.is_finite() && rate.value >= 0.0) {
                b.error(
                    rate,
                    format!("{what} `{name}`: `{key}` is a cost, a number of zero or more"),
                );
                ok = false;
            }
        }
        ok
    };
    let time_cost = |c: &RawCost| {
        let per_hour = c.per_hour.as_ref().map_or(0.0, |r| r.value);
        TimeCost {
            per_hour,
            busy_per_hour: c.busy_per_hour.as_ref().map_or(0.0, |r| r.value),
            overtime_per_hour: c.overtime_per_hour.as_ref().map_or(per_hour, |r| r.value),
        }
    };
    let mut costs = Costs::default();
    for (name, s) in &raw.sources.0 {
        let allowed: &[&str] = if s.restocks.is_some() {
            &["per_part", "per_order"]
        } else {
            &["per_part"]
        };
        costs.sources.push(s.cost.as_ref().and_then(|c| {
            read(b, "source", &name.value, c, allowed).then(|| PartCost {
                per_part: c.per_part.as_ref().map_or(0.0, |r| r.value),
                per_order: c.per_order.as_ref().map_or(0.0, |r| r.value),
            })
        }));
    }
    for (what, allowed, list, out) in [
        (
            "server",
            TIME,
            raw.servers
                .0
                .iter()
                .map(|(n, s)| (n, s.cost.as_ref()))
                .collect::<Vec<_>>(),
            &mut costs.servers,
        ),
        (
            "resource",
            TIME,
            raw.resources
                .0
                .iter()
                .map(|(n, r)| (n, r.cost.as_ref()))
                .collect(),
            &mut costs.resources,
        ),
        (
            "vehicles",
            FLEET,
            raw.vehicles
                .0
                .iter()
                .map(|(n, f)| (n, f.cost.as_ref()))
                .collect(),
            &mut costs.vehicles,
        ),
    ] {
        for (name, c) in list {
            out.push(c.and_then(|c| read(b, what, &name.value, c, allowed).then(|| time_cost(c))));
        }
    }
    // Conveyors, then queues, then transports, as in `Spec::conveyors`.
    costs.conveyors = vec![None; raw.conveyors.0.len()];
    for (name, q) in &raw.queues.0 {
        costs.conveyors.push(q.cost.as_ref().and_then(|c| {
            read(b, "queue", &name.value, c, &["per_part_hour"])
                .then(|| c.per_part_hour.as_ref().map_or(0.0, |r| r.value))
        }));
    }
    costs
        .conveyors
        .extend(std::iter::repeat_n(None, raw.transports.0.len()));
    costs
}

/// Resources parts carry (`takes`): few enough, always available, given
/// back somewhere, and never carried out of the model.
fn check_carried(spec: &Spec, raw: &RawModel) -> Result<(), Vec<Diagnostic>> {
    let mut diagnostics = Vec::new();
    let mut report = |at: &Spanned<String>, message: String| {
        diagnostics.push(Diagnostic {
            position: Position::from_location(&at.referenced),
            message,
        })
    };
    let taken = |r: usize| {
        spec.servers
            .iter()
            .any(|s| s.takes.iter().any(|t| t.0 == r))
    };
    let mut carried = 0;
    for (r, (name, _)) in raw.resources.0.iter().enumerate() {
        if !taken(r) {
            continue;
        }
        carried += 1;
        if carried == MAX_CARRIED + 1 {
            report(
                name,
                format!("parts can carry at most {MAX_CARRIED} resources (`takes`)"),
            );
        }
        if spec.resources[r].schedule.is_some() {
            report(
                name,
                format!(
                    "`{}` is carried by parts (`takes`), so it can't have a schedule: units in a part's hands can't go off shift",
                    name.value
                ),
            );
        }
        if !spec.servers.iter().any(|s| s.gives_back.contains(&r)) {
            report(
                name,
                format!(
                    "parts take `{}` but no server gives it back: add `gives_back: [{}]` where they should let go of it",
                    name.value, name.value
                ),
            );
        }
    }
    for (i, (name, raw_server)) in raw.servers.0.iter().enumerate() {
        let server = &spec.servers[i];
        // Errors about a resource point at where this server names it.
        let named_in_takes = |r: usize| {
            raw_server
                .takes
                .0
                .iter()
                .find(|(n, _)| n.value == spec.resources[r].name)
                .map_or(name, |(n, _)| n)
        };
        let named_in_gives_back = |r: usize| {
            raw_server
                .gives_back
                .iter()
                .flat_map(|g| &g.value)
                .find(|n| n.value == spec.resources[r].name)
                .unwrap_or(name)
        };
        for &r in &server.gives_back {
            if !taken(r) {
                report(
                    named_in_gives_back(r),
                    format!(
                        "server `{}` gives back `{}`, but no server `takes` it",
                        name.value, spec.resources[r].name
                    ),
                );
            }
        }
        let per_start = if let ServerKind::Batch(n) = server.kind {
            n
        } else {
            1
        };
        for &(r, units) in &server.takes {
            if units * per_start > spec.resources[r].capacity {
                report(
                    named_in_takes(r),
                    format!(
                        "server `{}` takes {} `{}` for each of its batch of {per_start}, but there are only {}: it could never start",
                        name.value, units, spec.resources[r].name, spec.resources[r].capacity
                    ),
                );
            }
            if server.gives_back.contains(&r) {
                continue;
            }
            // Every way out must pass a server that gives it back.
            let mut stack = vec![i];
            let mut seen = vec![false; spec.servers.len()];
            seen[i] = true;
            let mut leak = None;
            while let Some(s) = stack.pop() {
                for &c in &spec.servers[s].outputs {
                    match spec.conveyors[c].to {
                        Node::Sink(k) => leak = leak.or(Some(k)),
                        Node::Server(t) if !seen[t] && !spec.servers[t].gives_back.contains(&r) => {
                            seen[t] = true;
                            stack.push(t);
                        }
                        _ => {}
                    }
                }
            }
            if let Some(k) = leak {
                report(
                    named_in_takes(r),
                    format!(
                        "parts that take `{}` at `{}` can reach `{}` still carrying it: add `gives_back: [{}]` to a server on the way",
                        spec.resources[r].name,
                        name.value,
                        spec.sinks[k].name,
                        spec.resources[r].name
                    ),
                );
            }
        }
    }
    if diagnostics.is_empty() {
        Ok(())
    } else {
        Err(diagnostics)
    }
}

/// Starting stock in queues (`starts_with`), and that every restocking
/// source's parts can get to the queue it keeps stocked.
fn check_stock(spec: &mut Spec, raw: &RawModel) -> Result<(), Vec<Diagnostic>> {
    let mut diagnostics = Vec::new();
    let mut error = |at: &serde_saphyr::Location, message: String| {
        diagnostics.push(Diagnostic {
            position: Position::from_location(at),
            message,
        })
    };
    let types_at = spec.types_at();
    for (j, (name, q)) in raw.queues.0.iter().enumerate() {
        let i = raw.conveyors.0.len() + j;
        let Some(start) = &q.starts_with else {
            continue;
        };
        let here: Vec<usize> = (0..spec.entities.len())
            .filter(|&e| types_at.conveyors[i][e])
            .collect();
        let found = match &start.value {
            raw::RawStartsWith::Count(n) => match here.as_slice() {
                [e] => Some((*e, *n)),
                _ => {
                    error(
                        &start.referenced,
                        format!(
                            "queue `{}` gets more than one part type; say which it starts with, like `starts_with: {{ {}: {n} }}`",
                            name.value,
                            here.first().map_or("part", |&e| spec.entities[e].as_str())
                        ),
                    );
                    None
                }
            },
            raw::RawStartsWith::Typed(map) => match map.0.as_slice() {
                [(t, n)] => match spec.entities.iter().position(|e| *e == t.value) {
                    Some(e) => Some((e, *n)),
                    None => {
                        error(
                            &t.referenced,
                            format!("`{}` isn't listed under `entities`", t.value),
                        );
                        None
                    }
                },
                _ => {
                    error(
                        &start.referenced,
                        "`starts_with` names one part type and how many".to_string(),
                    );
                    None
                }
            },
        };
        if let Some((e, n)) = found {
            if n > u64::from(spec.conveyors[i].capacity) || n > 1_000_000 {
                error(
                    &start.referenced,
                    format!("queue `{}` can't start with more than it holds", name.value),
                );
            } else {
                spec.conveyors[i].starts_with = Some((e, n as u32));
            }
        }
    }
    for (s, (name, _)) in raw.sources.0.iter().enumerate() {
        let Arrivals::Restock(r) = &spec.sources[s].arrivals else {
            continue;
        };
        // Its parts must be able to reach the queue.
        let mut seen = vec![Node::Source(s)];
        let mut stack = vec![Node::Source(s)];
        let mut reaches = false;
        while let Some(n) = stack.pop() {
            for (c, conveyor) in spec
                .conveyors
                .iter()
                .enumerate()
                .filter(|(_, c)| c.from == n)
            {
                if c == r.queue {
                    reaches = true;
                }
                if !seen.contains(&conveyor.to) {
                    seen.push(conveyor.to);
                    stack.push(conveyor.to);
                }
            }
        }
        if !reaches {
            error(
                &name.referenced,
                format!(
                    "source `{}` restocks `{}`, but its parts can't get there",
                    name.value, spec.conveyors[r.queue].name
                ),
            );
        }
    }
    if diagnostics.is_empty() {
        Ok(())
    } else {
        Err(diagnostics)
    }
}

/// Every server must be fed by a source, and every part must be able to
/// reach a sink: otherwise parts circulate or wait forever.
fn check_reachability(spec: &Spec, raw: &RawModel) -> Result<(), Vec<Diagnostic>> {
    // Forward from the sources.
    let mut fed = vec![false; spec.servers.len()];
    let mut stack: Vec<Node> = (0..spec.sources.len()).map(Node::Source).collect();
    while let Some(node) = stack.pop() {
        for c in &spec.conveyors {
            if c.from == node
                && let Node::Server(s) = c.to
                && !fed[s]
            {
                fed[s] = true;
                stack.push(c.to);
            }
        }
    }
    // Backward from the sinks.
    let drains = |node: Node| -> bool {
        let mut seen = vec![node];
        let mut stack = vec![node];
        while let Some(n) = stack.pop() {
            for c in spec.conveyors.iter().filter(|c| c.from == n) {
                if matches!(c.to, Node::Sink(_)) {
                    return true;
                }
                if !seen.contains(&c.to) {
                    seen.push(c.to);
                    stack.push(c.to);
                }
            }
        }
        false
    };

    let mut diagnostics = Vec::new();
    for (s, (name, _)) in raw.servers.0.iter().enumerate() {
        if !fed[s] {
            diagnostics.push(Diagnostic {
                position: Position::from_location(&name.referenced),
                message: format!("server `{}` can't be reached from any source", name.value),
            });
        } else if !drains(Node::Server(s)) {
            diagnostics.push(Diagnostic {
                position: Position::from_location(&name.referenced),
                message: format!(
                    "parts at server `{}` can never reach a sink: every path from it loops back",
                    name.value
                ),
            });
        }
    }
    for (s, (name, _)) in raw.sources.0.iter().enumerate() {
        if !drains(Node::Source(s)) {
            diagnostics.push(Diagnostic {
                position: Position::from_location(&name.referenced),
                message: format!("parts from source `{}` can never reach a sink", name.value),
            });
        }
    }
    if diagnostics.is_empty() {
        Ok(())
    } else {
        Err(diagnostics)
    }
}

/// Which part types can reach each object, following `by_type` routes:
/// every server must have a process time, and every `by_type` rule a
/// route, for each of them.
fn check_part_types(spec: &Spec, raw: &RawModel) -> Result<(), Vec<Diagnostic>> {
    let n = spec.entities.len();
    let reach = spec.types_at();
    let (at_server, at_source) = (&reach.servers, &reach.sources);
    let mut diagnostics = Vec::new();
    let mut report = |name: &Spanned<String>, message: String| {
        diagnostics.push(Diagnostic {
            position: Position::from_location(&name.referenced),
            message,
        })
    };
    let missing = |arrives: &[bool], has: &dyn Fn(usize) -> bool| -> Vec<String> {
        (0..n)
            .filter(|&e| arrives[e] && !has(e))
            .map(|e| format!("`{}`", spec.entities[e]))
            .collect()
    };
    for (i, (name, _)) in raw.servers.0.iter().enumerate() {
        let server = &spec.servers[i];
        if let ServerKind::Assembly { recipe, makes, .. } = &server.kind {
            let foreign = missing(&at_server[i], &|e| recipe.iter().any(|&(r, _)| r == e));
            if !foreign.is_empty() {
                report(
                    name,
                    format!(
                        "server `{}` gets parts of type {}, which aren't in what it assembles: they'd wait forever",
                        name.value,
                        foreign.join(", ")
                    ),
                );
            }
            let never: Vec<String> = recipe
                .iter()
                .filter(|&&(e, _)| !at_server[i][e])
                .map(|&(e, _)| format!("`{}`", spec.entities[e]))
                .collect();
            if !never.is_empty() {
                report(
                    name,
                    format!(
                        "server `{}` assembles {}, but none can reach it: no kit would ever be complete",
                        name.value,
                        never.join(", ")
                    ),
                );
            }
            // Routing after an assembly only ever sees what it makes.
            if let Routing::ByType(routes) = &server.routing
                && routes[*makes].is_none()
            {
                report(
                    name,
                    format!(
                        "server `{}` makes `{}`, but its `by_type` rule has no route for it",
                        name.value, spec.entities[*makes]
                    ),
                );
            }
            continue;
        }
        if let PerType::ByType(times) = &server.process_time {
            let gaps = missing(&at_server[i], &|e| times[e].is_some());
            if !gaps.is_empty() {
                report(
                    name,
                    format!(
                        "server `{}` gets parts of type {}, but `process_time` has no time for them",
                        name.value,
                        gaps.join(", ")
                    ),
                );
            }
        }
        if let Routing::ByType(routes) = &server.routing {
            let gaps = missing(&at_server[i], &|e| routes[e].is_some());
            if !gaps.is_empty() {
                report(
                    name,
                    format!(
                        "server `{}` gets parts of type {}, but its `by_type` rule has no route for them",
                        name.value,
                        gaps.join(", ")
                    ),
                );
            }
        }
    }
    for (j, (name, _)) in raw.queues.0.iter().enumerate() {
        let i = raw.conveyors.0.len() + j;
        if let Some(PerType::ByType(times)) = &spec.conveyors[i].patience {
            let gaps = missing(&reach.conveyors[i], &|e| times[e].is_some());
            if !gaps.is_empty() {
                report(
                    name,
                    format!(
                        "queue `{}` gets parts of type {}, but `patience` has no time for them",
                        name.value,
                        gaps.join(", ")
                    ),
                );
            }
        }
    }
    for (i, (name, _)) in raw.sources.0.iter().enumerate() {
        if let Routing::ByType(routes) = &spec.sources[i].routing {
            let gaps = missing(&at_source[i], &|e| routes[e].is_some());
            if !gaps.is_empty() {
                report(
                    name,
                    format!(
                        "source `{}` creates parts of type {}, but its `by_type` rule has no route for them",
                        name.value,
                        gaps.join(", ")
                    ),
                );
            }
        }
    }
    if diagnostics.is_empty() {
        Ok(())
    } else {
        Err(diagnostics)
    }
}

/// The model's part types, for checking names given per type.
struct Types<'a> {
    index: &'a HashMap<&'a str, usize>,
    names: &'a [&'a str],
}

impl Types<'_> {
    fn list(&self) -> String {
        if self.names.is_empty() {
            return "none".into();
        }
        self.names
            .iter()
            .map(|n| format!("`{n}`"))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Source,
    Server,
    Conveyor,
    Queue,
    Transport,
    Fleet,
    Sink,
    Resource,
}

impl Kind {
    fn describe(self) -> &'static str {
        match self {
            Kind::Source => "source",
            Kind::Server => "server",
            Kind::Conveyor => "conveyor",
            Kind::Queue => "queue",
            Kind::Transport => "transport",
            Kind::Fleet => "fleet of vehicles",
            Kind::Sink => "sink",
            Kind::Resource => "resource",
        }
    }
}

#[derive(Clone, Copy)]
struct Object {
    kind: Kind,
    index: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum End {
    From,
    To,
}

struct Builder<'a> {
    defaults: DefaultUnits,
    diagnostics: Vec<Diagnostic>,
    /// Reads the data files the model names (`file:`).
    data: &'a dyn DataFiles,
    /// The model's named distributions (`distributions:`); `None` for one
    /// with an error, reported at its definition.
    named: HashMap<String, Option<Distribution>>,
}

impl Builder<'_> {
    fn error<T>(&mut self, at: &Spanned<T>, message: String) {
        self.diagnostics.push(Diagnostic {
            position: Position::from_location(&at.referenced),
            message,
        });
    }

    /// The model's own measures (`measures:`).
    fn measures(
        &mut self,
        raw: &RawModel,
        objects: &HashMap<&str, Object>,
        types: &Types,
        names: &Names,
    ) -> Vec<Measure> {
        let mut out = Vec::new();
        let mut timed = 0;
        for (name, m) in &raw.measures.0 {
            self.check_name(name);
            if let Some(existing) = objects.get(name.value.as_str()) {
                self.error(
                    name,
                    format!(
                        "`{}` is already used by a {}; a measure needs a name of its own, since results name objects and measures the same way",
                        name.value,
                        existing.kind.describe()
                    ),
                );
            }
            let kind = match (&m.from, &m.to, &m.count, &m.level) {
                (Some(from), Some(to), None, None) => {
                    let from = self.measure_place(raw, objects, name, from, "from");
                    let to = self.measure_place(raw, objects, name, to, "to");
                    let slot = timed;
                    timed += 1;
                    if slot == MAX_TIMED {
                        self.error(
                            name,
                            format!(
                                "a model can have at most {MAX_TIMED} measures of the time between two points"
                            ),
                        );
                    }
                    match (from, to, self.part_filter(name, m, types, names)) {
                        (Some(from), Some(to), Some(filter)) => Some(MeasureKind::Between {
                            from,
                            to,
                            slot,
                            filter,
                        }),
                        _ => None,
                    }
                }
                (None, None, Some(at), None) => {
                    let at = self.measure_place(raw, objects, name, at, "count");
                    match (at, self.part_filter(name, m, types, names)) {
                        (Some(at), Some(filter)) => Some(MeasureKind::Count { at, filter }),
                        _ => None,
                    }
                }
                (None, None, None, Some(level)) => {
                    let mut places = Vec::new();
                    let mut ok = true;
                    for object in &level.value.0 {
                        let at = Spanned {
                            value: object.clone(),
                            referenced: level.referenced,
                            defined: level.defined,
                        };
                        match self.measure_place(raw, objects, name, &at, "level") {
                            Some(p) if places.contains(&p) => {
                                self.error(
                                    level,
                                    format!("measure `{}`: `{object}` is listed twice", name.value),
                                );
                                ok = false;
                            }
                            Some(p) => places.push(p),
                            None => ok = false,
                        }
                    }
                    if level.value.0.is_empty() {
                        self.error(
                            level,
                            format!(
                                "measure `{}`: `level` lists at least one server, queue, conveyor or transport",
                                name.value
                            ),
                        );
                        ok = false;
                    }
                    for (key, given) in [("of", m.of.is_some()), ("when", m.when.is_some())] {
                        if given {
                            self.error(
                                name,
                                format!(
                                    "measure `{}`: a level counts every part, so it takes no `{key}`",
                                    name.value
                                ),
                            );
                            ok = false;
                        }
                    }
                    ok.then_some(MeasureKind::Level { places })
                }
                (Some(from), None, None, None) => {
                    self.error(
                        from,
                        format!(
                            "measure `{}` has `from` but no `to`: it measures the time from entering `from` until leaving `to`",
                            name.value
                        ),
                    );
                    None
                }
                (None, Some(to), None, None) => {
                    self.error(
                        to,
                        format!(
                            "measure `{}` has `to` but no `from`: it measures the time from entering `from` until leaving `to`",
                            name.value
                        ),
                    );
                    None
                }
                (None, None, None, None) => {
                    self.error(
                        name,
                        format!(
                            "measure `{}` needs `from` and `to` (the time between two points), `count` (parts through an object) or `level` (parts in some objects together)",
                            name.value
                        ),
                    );
                    None
                }
                _ => {
                    self.error(
                        name,
                        format!(
                            "measure `{}` mixes kinds: it has either `from` and `to`, or `count`, or `level`; make one measure of each",
                            name.value
                        ),
                    );
                    None
                }
            };
            if let Some(kind) = kind {
                out.push(Measure {
                    name: name.value.clone(),
                    kind,
                });
            }
        }
        out
    }

    /// The object a measure's `what` (`from`, `to`, `count` or `level`) names.
    fn measure_place(
        &mut self,
        raw: &RawModel,
        objects: &HashMap<&str, Object>,
        name: &Spanned<String>,
        at: &Spanned<String>,
        what: &str,
    ) -> Option<Place> {
        // Connections are indexed in `Spec::conveyors` as conveyors, then queues, then transports.
        let found = objects.get(at.value.as_str());
        let place = found.and_then(|o| match o.kind {
            Kind::Source => Some(Place::Source(o.index)),
            Kind::Server => Some(Place::Server(o.index)),
            Kind::Conveyor => Some(Place::Conveyor(o.index)),
            Kind::Queue => Some(Place::Conveyor(raw.conveyors.0.len() + o.index)),
            Kind::Transport => Some(Place::Conveyor(
                raw.conveyors.0.len() + raw.queues.0.len() + o.index,
            )),
            Kind::Sink => Some(Place::Sink(o.index)),
            Kind::Fleet | Kind::Resource => None,
        });
        let problem = match (place, what) {
            (Some(Place::Sink(_)), "from") => Some(format!(
                "measure `{}`: `from` can't be sink `{}`: parts end there",
                name.value, at.value
            )),
            (Some(Place::Source(_) | Place::Sink(_)), "level") => Some(format!(
                "measure `{}`: `level` lists servers, queues, conveyors and transports, and `{}` is a {}",
                name.value,
                at.value,
                found.expect("found").kind.describe()
            )),
            (Some(_), _) => None,
            (None, _) => Some(match found {
                Some(o) => format!(
                    "measure `{}`: `{what}` names a source, server, conveyor, queue, transport or sink, and `{}` is a {}",
                    name.value,
                    at.value,
                    o.kind.describe()
                ),
                None => format!(
                    "measure `{}`: `{what}` names an object, and there's no `{}`",
                    name.value, at.value
                ),
            }),
        };
        match problem {
            Some(message) => {
                self.error(at, message);
                None
            }
            None => place,
        }
    }

    /// Which parts a measure counts: `of` (part types) and `when` (a condition).
    fn part_filter(
        &mut self,
        name: &Spanned<String>,
        m: &raw::RawMeasure,
        types: &Types,
        names: &Names,
    ) -> Option<PartFilter> {
        let mut filter = PartFilter::default();
        let mut ok = true;
        if let Some(of) = &m.of {
            if of.value.0.is_empty() {
                self.error(
                    of,
                    format!(
                        "measure `{}`: `of` lists at least one part type",
                        name.value
                    ),
                );
                ok = false;
            }
            for t in &of.value.0 {
                match self.part_type(of, t, types, &format!("measure `{}` is of", name.value)) {
                    Some(e) if !filter.types.contains(&e) => filter.types.push(e),
                    Some(_) => {}
                    None => ok = false,
                }
            }
        }
        if let Some(when) = &m.when {
            let text = match &when.value {
                Scalar::Number(n) => n.to_string(),
                Scalar::Text(t) => t.clone(),
            };
            match formula::parse(&text, names) {
                Ok((expr, FormulaKind::Truth)) if draws(&expr) => {
                    self.error(
                        when,
                        format!(
                            "measure `{}`: `when` can't draw at random, since measuring never changes what happens",
                            name.value
                        ),
                    );
                    ok = false;
                }
                Ok((expr, FormulaKind::Truth)) => filter.when = Some(expr),
                Ok((_, kind)) => {
                    self.error(
                        when,
                        format!(
                            "`when` is a condition, like `rework >= 1`, but `{}` is {}",
                            text.trim(),
                            kind.describe()
                        ),
                    );
                    ok = false;
                }
                Err(message) => {
                    self.error(when, message);
                    ok = false;
                }
            }
        }
        ok.then_some(filter)
    }

    /// Names end up in event logs, CSV columns and command lines, so keep them simple.
    fn check_name(&mut self, name: &Spanned<String>) {
        let mut chars = name.value.chars();
        let valid = chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        if !valid {
            self.error(
                name,
                format!(
                    "`{}` is not a valid name: use letters, digits, `_` and `-`, starting with a letter or `_`",
                    name.value
                ),
            );
        }
    }

    fn default_unit(
        &mut self,
        unit: &Option<Spanned<String>>,
        dimension: Dimension,
    ) -> Option<String> {
        let unit = unit.as_ref()?;
        match DefaultUnits::check(&unit.value, dimension) {
            Ok(()) => Some(unit.value.clone()),
            Err(message) => {
                self.error(unit, message);
                None
            }
        }
    }

    fn quantity(&mut self, value: &Spanned<Scalar>, dimension: Dimension) -> Option<f64> {
        let result = match &value.value {
            Scalar::Number(n) => convert_number(*n, dimension, &self.defaults),
            Scalar::Text(t) => parse_quantity(t, dimension, &self.defaults),
        };
        result.map_err(|message| self.error(value, message)).ok()
    }

    fn positive_quantity(
        &mut self,
        value: &Spanned<Scalar>,
        dimension: Dimension,
        what: &str,
    ) -> Option<f64> {
        let quantity = self.quantity(value, dimension)?;
        if quantity <= 0.0 {
            self.error(value, format!("{what} must be greater than zero"));
            return None;
        }
        Some(quantity)
    }

    /// `arrivals_per_hour`: periods of the day (`"12:00-14:00"`) with a rate
    /// each, as (start, end, parts per second) in seconds from midnight. A
    /// period that runs past midnight (`"22:00-02:00"`) is split in two.
    fn arrival_profile(
        &mut self,
        source: &Spanned<String>,
        raw: &Spanned<raw::OrderedMap<f64>>,
    ) -> Option<Vec<(f64, f64, f64)>> {
        let periods =
            self.day_periods(raw.value.0.iter().map(|(p, r)| (p, *r)), |period, rate| {
                (!(rate.is_finite() && rate >= 0.0)).then(|| {
                    format!("the rate for `{period}` must be zero or more arrivals per hour")
                })
            })?;
        if !periods.iter().any(|p| p.2 > 0.0) {
            self.error(
                raw,
                format!(
                    "source `{}` never has any arrivals: every rate is zero",
                    source.value
                ),
            );
            return None;
        }
        Some(
            periods
                .into_iter()
                .map(|(s, e, r, _)| (s, e, r / 3600.0))
                .collect(),
        )
    }

    /// Periods of the day (`"12:00-14:00"`) with a value each, as (start,
    /// end, value, where it's written) in seconds from midnight, sorted. A
    /// period that runs past midnight (`"22:00-02:00"`) is split in two.
    /// `bad_value` says what's wrong with a value, if anything.
    fn day_periods<'a>(
        &mut self,
        entries: impl Iterator<Item = (&'a Spanned<String>, f64)>,
        bad_value: impl Fn(&str, f64) -> Option<String>,
    ) -> Option<DayPeriods<'a>> {
        let clock = |text: &str, end: bool| -> Option<f64> {
            let (h, m) = text.trim().split_once(':')?;
            let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
            let valid = m <= 59 && h < 24 || (end && h == 24 && m == 0);
            valid.then_some(f64::from(h * 3600 + m * 60))
        };
        let mut ok = true;
        let mut periods = Vec::new();
        for (period, value) in entries {
            let parsed = period
                .value
                .split_once('-')
                .and_then(|(a, b)| Some((clock(a, false)?, clock(b, true)?)));
            let Some((start, end)) = parsed else {
                self.error(
                    period,
                    format!(
                        "`{}` isn't a time of day: write it like `12:00-14:00`",
                        period.value
                    ),
                );
                ok = false;
                continue;
            };
            if let Some(message) = bad_value(&period.value, value) {
                self.error(period, message);
                ok = false;
                continue;
            }
            if start < end {
                periods.push((start, end, value, period));
            } else if start > end {
                periods.push((start, 24.0 * 3600.0, value, period));
                periods.push((0.0, end, value, period));
            } else {
                self.error(
                    period,
                    format!("`{}` starts and ends at the same time", period.value),
                );
                ok = false;
            }
        }
        periods.sort_by(|a, b| a.0.total_cmp(&b.0));
        for w in periods.windows(2) {
            if w[1].0 < w[0].1 {
                self.error(
                    w[1].3,
                    format!("`{}` overlaps `{}`", w[1].3.value, w[0].3.value),
                );
                ok = false;
            }
        }
        ok.then_some(periods)
    }

    /// A server's or resource's `capacity`: a whole number (at least 1), or
    /// periods of the day with a whole number each (zero outside them).
    /// Gives the most it ever is, and the profile for periods.
    fn capacity(
        &mut self,
        what: &str,
        raw: &Spanned<raw::RawCapacity>,
    ) -> Option<(u32, Option<CapacityProfile>)> {
        let periods = match &raw.value {
            raw::RawCapacity::Fixed(n) => {
                return match u32::try_from(*n) {
                    Ok(0) | Err(_) => {
                        self.error(raw, format!("{what} needs a capacity of at least 1"));
                        None
                    }
                    Ok(n) => Some((n, None)),
                };
            }
            raw::RawCapacity::ByTime(periods) => periods,
        };
        if periods.is_empty() {
            self.error(
                raw,
                format!(
                    "{what} needs a capacity: a number, or periods of the day with a number each"
                ),
            );
            return None;
        }
        let periods = self.day_periods(periods.iter().map(|(p, v)| (p, *v)), |period, n| {
            (!(n.is_finite() && n >= 0.0 && n.fract() == 0.0 && n <= f64::from(u32::MAX))).then(
                || format!("the capacity for `{period}` must be a whole number, zero or more"),
            )
        })?;
        let max = periods.iter().map(|p| p.2 as u32).max().unwrap_or(0);
        if max == 0 {
            self.error(
                raw,
                format!("{what} never has any capacity: every period's is zero"),
            );
            return None;
        }
        let micros = |secs: f64| SimTime::from_micros(secs as i64 * 1_000_000);
        let profile = CapacityProfile {
            periods: periods
                .into_iter()
                .map(|(s, e, n, _)| (micros(s), micros(e), n as u32))
                .collect(),
        };
        Some((max, Some(profile)))
    }

    /// The index of a declared attribute, or an error at `name`.
    fn attribute(&mut self, name: &Spanned<String>, names: &Names) -> Option<usize> {
        let found = names.attributes.iter().position(|(n, _)| *n == name.value);
        if found.is_none() {
            let known: Vec<String> = names
                .attributes
                .iter()
                .map(|(n, _)| format!("`{n}`"))
                .collect();
            self.error(
                name,
                format!(
                    "`{}` isn't listed under `attributes` (attributes: {})",
                    name.value,
                    if known.is_empty() {
                        "none".into()
                    } else {
                        known.join(", ")
                    }
                ),
            );
        }
        found
    }

    /// A queue's `order`.
    fn queue_order(
        &mut self,
        order: &Spanned<raw::RawQueueOrder>,
        names: &Names,
    ) -> Option<QueueOrder> {
        let at = |value: &String| Spanned {
            value: value.clone(),
            referenced: order.referenced,
            defined: order.defined,
        };
        match &order.value {
            raw::RawQueueOrder::FirstIn => Some(QueueOrder::FirstIn),
            raw::RawQueueOrder::LastIn => Some(QueueOrder::LastIn),
            raw::RawQueueOrder::Lowest(a) => self.attribute(&at(a), names).map(QueueOrder::Lowest),
            raw::RawQueueOrder::Highest(a) => {
                self.attribute(&at(a), names).map(QueueOrder::Highest)
            }
            raw::RawQueueOrder::ByType(types) => {
                // Types not listed come after those listed.
                let mut rank = vec![types.len(); names.entities.len()];
                let mut ok = true;
                for (i, t) in types.iter().enumerate() {
                    match names.entities.iter().position(|e| e == t) {
                        Some(e) if rank[e] < types.len() => {
                            self.error(order, format!("`{t}` is listed twice"));
                            ok = false;
                        }
                        Some(e) => rank[e] = i,
                        None => {
                            self.error(
                                order,
                                format!(
                                    "`{t}` isn't a part type (part types: {})",
                                    names.entities.join(", ")
                                ),
                            );
                            ok = false;
                        }
                    }
                }
                ok.then_some(QueueOrder::ByType(rank))
            }
        }
    }

    /// Resource units a server `needs` or `takes`: each a listed resource,
    /// at least 1 and no more than there are.
    fn resource_units(
        &mut self,
        server: &Spanned<String>,
        verb: &str,
        map: &raw::OrderedMap<Spanned<u32>>,
        objects: &HashMap<&str, Object>,
        raw: &RawModel,
    ) -> Option<Vec<(usize, u32)>> {
        let mut units = Vec::new();
        let mut ok = true;
        for (resource, n) in &map.0 {
            match objects.get(resource.value.as_str()) {
                Some(Object {
                    kind: Kind::Resource,
                    index,
                }) => {
                    let capacity = raw.resources.0[*index].1.capacity.value.max();
                    if n.value == 0 {
                        self.error(
                            n,
                            format!(
                                "server `{}` {verb} at least 1 `{}`; remove it if none",
                                server.value, resource.value
                            ),
                        );
                        ok = false;
                    } else if u64::from(n.value) > capacity {
                        self.error(
                            n,
                            format!(
                                "server `{}` {verb} {} `{}`, but there are only {capacity}: it could never start",
                                server.value, n.value, resource.value
                            ),
                        );
                        ok = false;
                    }
                    units.push((*index, n.value));
                }
                _ => {
                    let known: Vec<String> = raw
                        .resources
                        .0
                        .iter()
                        .map(|(n, _)| format!("`{}`", n.value))
                        .collect();
                    self.error(
                        resource,
                        format!(
                            "server `{}` {verb} `{}`, which isn't listed under `resources` (resources: {})",
                            server.value,
                            resource.value,
                            if known.is_empty() { "none".into() } else { known.join(", ") }
                        ),
                    );
                    ok = false;
                }
            }
        }
        ok.then_some(units)
    }

    /// `sets`: attribute -> formula, each giving what its attribute holds.
    fn sets(
        &mut self,
        raw: &raw::OrderedMap<Spanned<Scalar>>,
        names: &Names,
    ) -> Option<Vec<(SetTarget, Expr)>> {
        let mut sets = Vec::new();
        let mut ok = true;
        for (attribute, value) in &raw.0 {
            let target = if let Some(i) = names
                .attributes
                .iter()
                .position(|(n, _)| *n == attribute.value)
            {
                (SetTarget::Attribute(i), names.attributes[i].1)
            } else if let Some(i) = names.variables.iter().position(|n| *n == attribute.value) {
                (SetTarget::Variable(i), FormulaKind::Number)
            } else {
                let known: Vec<String> = names
                    .attributes
                    .iter()
                    .map(|(n, _)| format!("`{n}`"))
                    .collect();
                let variables: Vec<String> =
                    names.variables.iter().map(|n| format!("`{n}`")).collect();
                let list = |v: Vec<String>| {
                    if v.is_empty() {
                        "none".to_string()
                    } else {
                        v.join(", ")
                    }
                };
                self.error(
                    attribute,
                    if variables.is_empty() {
                        format!(
                            "`{}` isn't listed under `attributes` (attributes: {})",
                            attribute.value,
                            list(known)
                        )
                    } else {
                        format!(
                            "`{}` isn't listed under `attributes` or `variables` (attributes: {}; variables: {})",
                            attribute.value,
                            list(known),
                            list(variables)
                        )
                    },
                );
                ok = false;
                continue;
            };
            let text = match &value.value {
                Scalar::Number(n) => n.to_string(),
                Scalar::Text(t) => t.clone(),
            };
            match formula::parse(&text, names) {
                Ok((expr, kind)) if kind == target.1 => sets.push((target.0, expr)),
                Ok((_, kind)) => {
                    self.error(
                        value,
                        format!(
                            "`{}` holds {}, but `{}` is {}",
                            attribute.value,
                            target.1.describe(),
                            text.trim(),
                            kind.describe()
                        ),
                    );
                    ok = false;
                }
                Err(message) => {
                    self.error(value, message);
                    ok = false;
                }
            }
        }
        ok.then_some(sets)
    }

    /// A sink's `sets`: variables only, since the part leaves the model.
    fn sets_only_variables(
        &mut self,
        name: &Spanned<String>,
        raw: &raw::OrderedMap<Spanned<Scalar>>,
        names: &Names,
    ) -> Option<Vec<(SetTarget, Expr)>> {
        let sets = self.sets(raw, names)?;
        let mut ok = true;
        for ((key, _), (target, _)) in raw.0.iter().zip(&sets) {
            if matches!(target, SetTarget::Attribute(_)) {
                self.error(
                    key,
                    format!(
                        "sink `{}` sets only variables: `{}` is an attribute, and the part leaves the model here",
                        name.value, key.value
                    ),
                );
                ok = false;
            }
        }
        ok.then_some(sets)
    }

    /// The signals an object sends, as indices into the model's signals.
    fn signals_sent(
        &mut self,
        raw: &Option<Spanned<raw::RawNames>>,
        signals: &[String],
    ) -> Vec<usize> {
        let Some(raw) = raw else {
            return Vec::new();
        };
        for name in &raw.value.0 {
            self.check_name(&Spanned {
                value: name.clone(),
                referenced: raw.referenced,
                defined: raw.defined,
            });
        }
        raw.value
            .0
            .iter()
            .map(|n| signals.iter().position(|s| s == n).expect("collected"))
            .collect()
    }

    /// A queue's `hold`: until a signal, or until a condition on the variables.
    fn hold(
        &mut self,
        name: &Spanned<String>,
        raw: &Spanned<raw::RawHold>,
        signals: &[String],
        variables: &[&str],
    ) -> Option<Hold> {
        let h = &raw.value;
        match (&h.signal, &h.until) {
            (Some(signal), None) => {
                let Some(index) = signals.iter().position(|s| *s == signal.value) else {
                    self.error(
                        signal,
                        format!(
                            "no object sends the signal `{}` that queue `{}` holds for: add `signals: {}` to the server, source or sink whose parts should let them go",
                            signal.value, name.value, signal.value
                        ),
                    );
                    return None;
                };
                let releases = match &h.releases {
                    None => None,
                    Some(r) => match &r.value {
                        raw::RawReleases::Count(n) if *n >= 1 => Some(*n),
                        raw::RawReleases::Word(w) if w == "all" => None,
                        _ => {
                            self.error(
                                r,
                                "`releases` is how many parts each signal lets go: a whole number of at least 1, or `all`".into(),
                            );
                            return None;
                        }
                    },
                };
                Some(Hold::Signal {
                    signal: index,
                    releases,
                })
            }
            (None, Some(until)) => {
                if let Some(r) = &h.releases {
                    self.error(r, "`releases` goes with `signal`, not with `until`".into());
                    return None;
                }
                let names = Names {
                    attributes: &[],
                    entities: &[],
                    variables,
                };
                match formula::parse(&until.value, &names) {
                    Ok((expr, _)) if only_variables(&expr) => Some(Hold::Condition(expr)),
                    Ok(_) => {
                        self.error(
                            until,
                            format!(
                                "queue `{}` holds until a condition on the model's variables; `now` and random draws can't be in it, since it's checked only when a variable changes",
                                name.value
                            ),
                        );
                        None
                    }
                    Err(message) => {
                        self.error(until, message);
                        None
                    }
                }
            }
            _ => {
                self.error(
                    raw,
                    format!(
                        "queue `{}` holds until a signal (`hold: {{ signal: ready }}`) or a condition (`hold: {{ until: \"free > 0\" }}`): give one of them",
                        name.value
                    ),
                );
                None
            }
        }
    }

    fn distribution(&mut self, value: &Spanned<Scalar>) -> Option<Distribution> {
        self.distribution_at(value, &value.value, "")
    }

    /// A distribution, with errors reported at `at` (prefixed with `what`).
    fn distribution_at<T>(
        &mut self,
        at: &Spanned<T>,
        value: &Scalar,
        what: &str,
    ) -> Option<Distribution> {
        let result = match value {
            Scalar::Number(n) => {
                convert_number(*n, Dimension::Time, &self.defaults).and_then(constant)
            }
            // A bare name: one of the model's distributions. A distribution written
            // out always has parentheses or a number, so a name can't be one.
            Scalar::Text(t) if is_name(t.trim()) => match self.named.get(t.trim()) {
                Some(Some(d)) => Ok(d.clone()),
                Some(None) => return None,
                None => Err(if self.named.is_empty() {
                    format!(
                        "`{}` isn't a distribution: write one such as \"exponential(4 min)\", or define `{}` under `distributions:`",
                        t.trim(),
                        t.trim()
                    )
                } else {
                    let mut names: Vec<&str> = self.named.keys().map(String::as_str).collect();
                    names.sort_unstable();
                    format!(
                        "no distribution `{}` (the model has: {})",
                        t.trim(),
                        names.join(", ")
                    )
                }),
            },
            Scalar::Text(t) => parse_time_distribution_with(t, &self.defaults, self.data),
        };
        result
            .map_err(|message| self.error(at, format!("{what}{message}")))
            .ok()
    }

    /// What a server does with its parts: one at a time, batches or kits.
    fn server_kind(
        &mut self,
        name: &Spanned<String>,
        s: &raw::RawServer,
        types: &Types,
    ) -> Option<ServerKind> {
        match (&s.batch, &s.assembles, &s.makes) {
            (Some(batch), Some(_), _) => {
                self.error(
                    batch,
                    format!("server `{}` can batch or assemble, not both", name.value),
                );
                None
            }
            (Some(batch), None, makes) => {
                if let Some(makes) = makes {
                    self.error(makes, "`makes` goes with `assembles`".to_string());
                    return None;
                }
                if batch.value == 0 {
                    self.error(
                        batch,
                        format!("server `{}` needs a batch of at least 1", name.value),
                    );
                    return None;
                }
                Some(ServerKind::Batch(batch.value))
            }
            (None, Some(recipe), makes) => {
                let Some(makes) = makes else {
                    self.error(
                        name,
                        format!(
                            "server `{}` assembles parts; add `makes:` with the part type it makes",
                            name.value
                        ),
                    );
                    return None;
                };
                let what = format!("server `{}` makes", name.value);
                let made = self.part_type(makes, &makes.value, types, &what);
                let mut out = Vec::new();
                let mut ok = true;
                for (part_type, count) in &recipe.0 {
                    let what = format!("server `{}` assembles", name.value);
                    let e = self.part_type(part_type, &part_type.value, types, &what);
                    if count.value == 0 {
                        self.error(
                            count,
                            "a kit needs at least 1 of each component".to_string(),
                        );
                        ok = false;
                    }
                    match e {
                        Some(e) => out.push((e, count.value)),
                        None => ok = false,
                    }
                }
                if recipe.0.is_empty() {
                    self.error(name, format!("server `{}` assembles nothing", name.value));
                    ok = false;
                }
                let clock_of = match &s.keeps_clock_of {
                    None => None,
                    Some(t) => {
                        let what = format!("server `{}` keeps the clock of", name.value);
                        match self.part_type(t, &t.value, types, &what) {
                            Some(e) if out.iter().any(|&(c, _)| c == e) => Some(e),
                            Some(_) => {
                                self.error(t, format!("`keeps_clock_of` names a part type in the kit, and `{}` isn't", t.value));
                                ok = false;
                                None
                            }
                            None => {
                                ok = false;
                                None
                            }
                        }
                    }
                };
                let makes = made?;
                ok.then_some(ServerKind::Assembly {
                    recipe: out,
                    makes,
                    clock_of,
                })
            }
            (None, None, Some(makes)) => {
                self.error(makes, "`makes` goes with `assembles`".to_string());
                None
            }
            (None, None, None) => {
                if let Some(t) = &s.keeps_clock_of {
                    self.error(t, "`keeps_clock_of` goes with `assembles`".to_string());
                    return None;
                }
                Some(ServerKind::Single)
            }
        }
    }

    /// An optional `schedule:` reference: `Some(None)` when absent,
    /// `Some(Some(i))` when known, `None` (an error) when unknown.
    fn schedule_ref(
        &mut self,
        object: &Spanned<String>,
        schedule: &Option<Spanned<String>>,
        names: &[&str],
    ) -> Option<Option<usize>> {
        let Some(schedule) = schedule else {
            return Some(None);
        };
        match names.iter().position(|n| *n == schedule.value) {
            Some(i) => Some(Some(i)),
            None => {
                let known = if names.is_empty() {
                    "none".to_string()
                } else {
                    names
                        .iter()
                        .map(|n| format!("`{n}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                self.error(
                    schedule,
                    format!(
                        "`{}` follows schedule `{}`, which isn't listed under `schedules` (schedules: {known})",
                        object.value, schedule.value
                    ),
                );
                None
            }
        }
    }

    /// A schedule's working periods within the week (see [`Schedule`]).
    fn schedule(
        &mut self,
        name: &Spanned<String>,
        raw: &raw::RawSchedule,
    ) -> Option<Vec<(SimTime, SimTime)>> {
        const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
        const DAY: i64 = 24 * 3600 * 1_000_000;
        let week = Schedule::WEEK.as_micros();
        let mut ok = true;
        let days: Vec<usize> = match &raw.days {
            None => (0..7).collect(),
            Some(days) => {
                let mut out = Vec::new();
                for d in &days.value {
                    match DAYS.iter().position(|x| x.eq_ignore_ascii_case(d.trim())) {
                        Some(i) if out.contains(&i) => {
                            self.error(days, format!("`{d}` is listed twice"));
                            ok = false;
                        }
                        Some(i) => out.push(i),
                        None => {
                            self.error(
                                days,
                                format!("`{d}` isn't a day: use mon, tue, wed, thu, fri, sat, sun"),
                            );
                            ok = false;
                        }
                    }
                }
                if days.value.is_empty() {
                    self.error(days, format!("schedule `{}` has no days", name.value));
                    ok = false;
                }
                out
            }
        };
        if raw.shifts.value.is_empty() {
            self.error(
                &raw.shifts,
                format!("schedule `{}` has no shifts", name.value),
            );
            return None;
        }
        let clock = |text: &str, end: bool| -> Option<i64> {
            let (h, m) = text.trim().split_once(':')?;
            let (h, m): (i64, i64) = (h.parse().ok()?, m.parse().ok()?);
            let valid = (0..=59).contains(&m) && (0..24).contains(&h) || (end && h == 24 && m == 0);
            valid.then_some((h * 60 + m) * 60 * 1_000_000)
        };
        let mut periods: Vec<(i64, i64)> = Vec::new();
        for shift in &raw.shifts.value {
            let parsed = shift
                .split_once('-')
                .and_then(|(a, b)| Some((clock(a, false)?, clock(b, true)?)));
            let Some((start, end)) = parsed else {
                self.error(
                    &raw.shifts,
                    format!("`{shift}` isn't a shift: write it like `06:00-14:00`"),
                );
                ok = false;
                continue;
            };
            if start == end {
                self.error(
                    &raw.shifts,
                    format!(
                        "`{shift}` starts and ends at the same time; `00:00-24:00` is a whole day"
                    ),
                );
                ok = false;
                continue;
            }
            for &d in &days {
                let s = d as i64 * DAY + start;
                // Ending at or before its start: the shift ends the next day.
                let e = d as i64 * DAY + end + if end <= start { DAY } else { 0 };
                if e > week {
                    periods.push((s, week));
                    periods.push((0, e - week));
                } else {
                    periods.push((s, e));
                }
            }
        }
        if !ok {
            return None;
        }
        // Sorted, overlapping or touching periods merged.
        periods.sort();
        let mut merged: Vec<(i64, i64)> = Vec::new();
        for (s, e) in periods {
            match merged.last_mut() {
                Some(last) if s <= last.1 => last.1 = last.1.max(e),
                _ => merged.push((s, e)),
            }
        }
        Some(
            merged
                .into_iter()
                .map(|(s, e)| (SimTime::from_micros(s), SimTime::from_micros(e)))
                .collect(),
        )
    }

    /// A restocking source: the queue it keeps stocked, when and how much
    /// it orders, and the lead time.
    /// Arrival times replayed from a data file (`arrival_times`), in
    /// seconds from the start of the run, sorted.
    fn arrival_times(
        &mut self,
        name: &Spanned<String>,
        s: &raw::RawSource,
    ) -> Option<std::sync::Arc<[f64]>> {
        let at = s.arrival_times.as_ref()?;
        let mut ok = true;
        for (field, present) in [
            (
                "interarrival",
                s.interarrival.as_ref().map(|v| (v.referenced, v.defined)),
            ),
            (
                "arrivals_per_hour",
                s.arrivals_per_hour
                    .as_ref()
                    .map(|v| (v.referenced, v.defined)),
            ),
            (
                "schedule",
                s.schedule.as_ref().map(|v| (v.referenced, v.defined)),
            ),
        ] {
            if let Some((referenced, defined)) = present {
                ok = false;
                self.error(
                    &Spanned { value: (), referenced, defined },
                    format!(
                        "source `{}` replays `arrival_times`, so it can't also have `{field}`: the file already says when parts come",
                        name.value
                    ),
                );
            }
        }
        let args = &at.value;
        let scale = crate::expr::file_unit("arrival_times", args.unit.as_deref(), &self.defaults);
        let times = scale.and_then(|scale| {
            let mut times: Vec<f64> = read_column(self.data, &args.file, args.column.as_deref())?
                .into_iter()
                .map(|v| v * scale)
                .collect();
            times.sort_by(f64::total_cmp);
            Ok(times)
        });
        match times {
            Ok(times) if ok => Some(times.into()),
            Ok(_) => None,
            Err(message) => {
                self.error(
                    at,
                    format!("`arrival_times` of source `{}`: {message}", name.value),
                );
                None
            }
        }
    }

    fn restock(
        &mut self,
        name: &Spanned<String>,
        s: &raw::RawSource,
        raw: &RawModel,
    ) -> Option<Restock> {
        let what = format!(
            "source `{}` restocks a queue, so it can't also have",
            name.value
        );
        for (field, present) in [
            (
                "interarrival",
                s.interarrival.as_ref().map(|v| (v.referenced, v.defined)),
            ),
            (
                "arrivals_per_hour",
                s.arrivals_per_hour
                    .as_ref()
                    .map(|v| (v.referenced, v.defined)),
            ),
            ("group", s.group.as_ref().map(|v| (v.referenced, v.defined))),
            (
                "arrival_times",
                s.arrival_times.as_ref().map(|v| (v.referenced, v.defined)),
            ),
        ] {
            if let Some((referenced, defined)) = present {
                self.error(
                    &Spanned {
                        value: (),
                        referenced,
                        defined,
                    },
                    format!("{what} `{field}`: its orders bring its parts"),
                );
            }
        }
        let queue_name = s.restocks.as_ref().expect("caller checked");
        let queue = match raw
            .queues
            .0
            .iter()
            .position(|(n, _)| n.value == queue_name.value)
        {
            Some(j) => Some(raw.conveyors.0.len() + j),
            None => {
                self.error(
                    queue_name,
                    format!(
                        "`restocks` names a queue, and there's no queue `{}`",
                        queue_name.value
                    ),
                );
                None
            }
        };
        let reorder_point = match &s.reorder_point {
            Some(p) => Some(p.value),
            None => {
                self.error(
                    name,
                    format!(
                        "source `{}` needs a `reorder_point`: order when the stock falls to this",
                        name.value
                    ),
                );
                None
            }
        };
        let quantity = match (&s.order, &s.order_up_to) {
            (Some(q), None) if q.value >= 1 => Some(OrderQuantity::Fixed(q.value)),
            (Some(q), None) => {
                self.error(q, "`order` is at least 1 part".to_string());
                None
            }
            (None, Some(level)) => match reorder_point {
                Some(p) if level.value <= p => {
                    self.error(
                        level,
                        format!("`order_up_to` must be above the reorder point ({p})"),
                    );
                    None
                }
                _ => Some(OrderQuantity::UpTo(level.value)),
            },
            (Some(q), Some(_)) => {
                self.error(
                    q,
                    "give `order` (a fixed amount) or `order_up_to` (a level), not both"
                        .to_string(),
                );
                None
            }
            (None, None) => {
                self.error(name, format!("source `{}` needs `order` (parts per order) or `order_up_to` (a stock level)", name.value));
                None
            }
        };
        let lead_time = match &s.lead_time {
            Some(t) => self.distribution(t),
            None => {
                self.error(
                    name,
                    format!(
                        "source `{}` needs a `lead_time`: how long an order takes to come",
                        name.value
                    ),
                );
                None
            }
        };
        let review_every = match &s.review_every {
            None => Some(None),
            Some(t) => self
                .positive_quantity(t, Dimension::Time, "review_every")
                .map(|secs| Some(SimTime::from_secs_f64(secs))),
        };
        Some(Restock {
            queue: queue?,
            reorder_point: reorder_point?,
            quantity: quantity?,
            lead_time: lead_time?,
            review_every: review_every?,
        })
    }

    /// A whole number of parts (at least 1), fixed or a uniform range.
    fn count(&mut self, at: &Spanned<raw::RawCount>, what: &str) -> Option<Count> {
        const MOST: u64 = 100_000;
        let ok = |n: u64| (1..=MOST).contains(&n);
        match &at.value {
            raw::RawCount::Fixed(n) if ok(*n) => Some(Count::Fixed(*n as u32)),
            raw::RawCount::Range { min, max } if ok(*min) && ok(*max) && min <= max => {
                Some(Count::Uniform {
                    min: *min as u32,
                    max: *max as u32,
                })
            }
            raw::RawCount::Text(text) => {
                let parsed = text
                    .trim()
                    .strip_prefix("discrete(")
                    .and_then(|rest| rest.trim_end().strip_suffix(')'))
                    .ok_or_else(|| {
                        format!("{what} is a whole number, `{{ min, max }}` or `discrete(1: 30%, 2: 70%)`, got `{text}`")
                    })
                    .and_then(|inner| {
                        if let Some(args) = FileArgs::parse("discrete", inner) {
                            let args = args?;
                            let values = read_column(self.data, &args.file, args.column.as_deref())?;
                            if let Some(v) = values.iter().find(|v| v.fract() != 0.0 || !ok(**v as u64)) {
                                return Err(format!(
                                    "the values in {what} are whole numbers from 1 to {MOST}, and {} has {v}",
                                    args.file
                                ));
                            }
                            let (values, cumulative) = frequencies(&values);
                            return Ok((values.iter().map(|v| *v as u32).collect(), cumulative));
                        }
                        crate::expr::discrete_items("discrete", inner, |v| {
                            v.parse::<u64>().ok().filter(|n| ok(*n)).map(|n| n as u32).ok_or_else(|| {
                                format!("the values in {what} are whole numbers from 1 to {MOST}, got `{v}`")
                            })
                        })
                    });
                match parsed {
                    Ok((values, cumulative)) => Some(Count::Discrete {
                        values: values.into(),
                        cumulative: cumulative.into(),
                    }),
                    Err(message) => {
                        self.error(at, message);
                        None
                    }
                }
            }
            _ => {
                self.error(
                    at,
                    format!("{what} is a whole number from 1 to {MOST}, `{{ min, max }}` with min ≤ max, or `discrete(..)`"),
                );
                None
            }
        }
    }

    /// A part type by name, or an error (at `at`) naming the known ones.
    fn part_type<T>(
        &mut self,
        at: &Spanned<T>,
        name: &str,
        types: &Types,
        what: &str,
    ) -> Option<usize> {
        match types.index.get(name) {
            Some(&e) => Some(e),
            None => {
                self.error(
                    at,
                    format!(
                        "{what} `{name}`, which isn't listed under `entities` (part types: {})",
                        types.list()
                    ),
                );
                None
            }
        }
    }

    /// What a source creates: (type, share) pairs, shares summing to 1.
    fn creates(
        &mut self,
        source: &Spanned<String>,
        creates: &Spanned<raw::RawCreates>,
        types: &Types,
    ) -> Option<Vec<(usize, f64)>> {
        let what = format!("source `{}` creates", source.value);
        match &creates.value {
            raw::RawCreates::One(name) => {
                Some(vec![(self.part_type(creates, name, types, &what)?, 1.0)])
            }
            raw::RawCreates::Mix(mix) => {
                let mut out = Vec::new();
                let mut ok = true;
                for (name, share) in mix {
                    match self.part_type(creates, name, types, &what) {
                        Some(e) if out.iter().any(|&(f, _)| f == e) => {
                            self.error(creates, format!("`{name}` is listed twice"));
                            ok = false;
                        }
                        Some(e) => out.push((e, *share)),
                        None => ok = false,
                    }
                    if !(share.is_finite() && *share > 0.0) {
                        self.error(
                            creates,
                            format!("the share of `{name}` must be greater than zero"),
                        );
                        ok = false;
                    }
                }
                if mix.is_empty() {
                    self.error(
                        creates,
                        format!("source `{}` creates nothing", source.value),
                    );
                    return None;
                }
                let sum: f64 = out.iter().map(|(_, s)| s).sum();
                if ok && (sum - 1.0).abs() > 1e-6 {
                    self.error(
                        creates,
                        format!(
                            "the shares of the part types source `{}` creates add up to {sum}, not 1",
                            source.value
                        ),
                    );
                    ok = false;
                }
                ok.then_some(out)
            }
        }
    }

    /// A time distribution, the same for every part type or given per type.
    /// A changeover: one time for any change of part type, or a time per
    /// change written `from->to` (other changes take none).
    fn changeover(
        &mut self,
        server: &Spanned<String>,
        value: &Spanned<raw::RawPerType>,
        types: &Types,
    ) -> Option<Changeover> {
        match &value.value {
            raw::RawPerType::Same(v) => Some(Changeover::Any(self.distribution_at(value, v, "")?)),
            raw::RawPerType::ByType(map) => {
                let n = types.names.len();
                let mut pairs = vec![vec![None; n]; n];
                let mut ok = true;
                let what = format!("server `{}` has a changeover", server.value);
                for (key, v) in map {
                    let Some((from, to)) = key.split_once("->") else {
                        self.error(value, format!("`{key}` isn't a change of part type: write it like `standard->premium`"));
                        ok = false;
                        continue;
                    };
                    let from = self.part_type(value, from.trim(), types, &format!("{what} from"));
                    let to = self.part_type(value, to.trim(), types, &format!("{what} to"));
                    let d = self.distribution_at(value, v, &format!("`{key}`: "));
                    match (from, to, d) {
                        (Some(f), Some(t), Some(d)) if f != t => pairs[f][t] = Some(d),
                        (Some(_), Some(_), Some(_)) => {
                            self.error(
                                value,
                                format!("`{key}` isn't a change: it's the same part type"),
                            );
                            ok = false;
                        }
                        _ => ok = false,
                    }
                }
                ok.then_some(Changeover::Pairs(pairs))
            }
        }
    }

    /// One distribution, or one per part type; `what` starts errors about
    /// unknown types ("server `mill` has a process time for").
    fn per_type_distribution(
        &mut self,
        value: &Spanned<raw::RawPerType>,
        types: &Types,
        what: &str,
    ) -> Option<PerType<Distribution>> {
        match &value.value {
            raw::RawPerType::Same(v) => Some(PerType::Same(self.distribution_at(value, v, "")?)),
            raw::RawPerType::ByType(map) => {
                let mut out: Vec<Option<Distribution>> = vec![None; types.names.len()];
                let mut ok = true;
                for (name, v) in map {
                    let e = self.part_type(value, name, types, what);
                    let d = self.distribution_at(value, v, &format!("`{name}`: "));
                    match (e, d) {
                        (Some(e), Some(d)) => out[e] = Some(d),
                        _ => ok = false,
                    }
                }
                ok.then_some(PerType::ByType(out))
            }
        }
    }

    fn duration(
        &mut self,
        value: &Spanned<Scalar>,
        allow_zero: bool,
        what: &str,
    ) -> Option<SimTime> {
        let seconds = self.quantity(value, Dimension::Time)?;
        if seconds < 0.0 || (!allow_zero && seconds == 0.0) {
            let bound = if allow_zero {
                "negative"
            } else {
                "zero or negative"
            };
            self.error(value, format!("{what} can't be {bound}"));
            return None;
        }
        if seconds * 1e6 >= i64::MAX as f64 / 2.0 {
            self.error(value, format!("{what} is too long"));
            return None;
        }
        Some(SimTime::from_secs_f64(seconds))
    }

    fn endpoint(
        &mut self,
        objects: &HashMap<&str, Object>,
        what: &str,
        conveyor: &Spanned<String>,
        target: &Spanned<String>,
        end: End,
    ) -> Option<Node> {
        let (word, verb) = match end {
            End::From => ("from", "starts at"),
            End::To => ("to", "goes to"),
        };
        let Some(object) = objects.get(target.value.as_str()) else {
            self.error(
                target,
                format!(
                    "{what} `{}` {verb} `{}`, which doesn't exist",
                    conveyor.value, target.value
                ),
            );
            return None;
        };
        let node = match (object.kind, end) {
            (Kind::Source, End::From) => Node::Source(object.index),
            (Kind::Server, _) => Node::Server(object.index),
            (Kind::Sink, End::To) => Node::Sink(object.index),
            (kind, _) => {
                let reason = match kind {
                    Kind::Source => "nothing can go into a source",
                    Kind::Sink => "nothing comes out of a sink",
                    Kind::Resource => "it's a resource, which servers use, not a place parts go",
                    Kind::Fleet => "it's vehicles, which carry parts along transports",
                    _ => "conveyors and queues connect objects, not other conveyors or queues",
                };
                self.error(
                    target,
                    format!(
                        "{what} `{}` can't have `{word}: {}`: {reason}",
                        conveyor.value, target.value
                    ),
                );
                return None;
            }
        };
        Some(node)
    }

    /// The outgoing conveyors of a source or server and how parts choose
    /// among them. A rule is required with two or more.
    // Each argument is a different lookup the rules need; bundling them would only hide that.
    #[allow(clippy::too_many_arguments)]
    fn output_rule(
        &mut self,
        name: &Spanned<String>,
        kind: &str,
        rule: &Option<Spanned<raw::RawOutputRule>>,
        outputs: &[usize],
        conveyor_names: &[&str],
        types: &Types,
        names: &Names,
    ) -> Option<(Vec<usize>, Routing)> {
        let list = |items: &[usize]| {
            items
                .iter()
                .map(|&c| format!("`{}`", conveyor_names[c]))
                .collect::<Vec<_>>()
                .join(", ")
        };
        if outputs.is_empty() {
            self.error(
                name,
                format!("{kind} `{}` has no outgoing conveyor", name.value),
            );
            return None;
        }
        let Some(rule) = rule else {
            if outputs.len() == 1 {
                return Some((outputs.to_vec(), Routing::Single));
            }
            self.error(
                name,
                format!(
                    "{kind} `{}` has {} outgoing conveyors ({}); add `output: {{ rule: probability | round_robin | first_available | shortest_queue | by_type | by_condition }}` to say how parts choose",
                    name.value,
                    outputs.len(),
                    list(outputs)
                ),
            );
            return None;
        };
        let rule = &rule.value;
        let routes_apply = matches!(
            rule.rule.value,
            raw::OutputRuleKind::ByType | raw::OutputRuleKind::ByCondition
        );
        if rule.routes.is_some() && !routes_apply {
            self.error(
                &rule.rule,
                "`routes` only apply to `rule: by_type` and `rule: by_condition`".to_string(),
            );
            return None;
        }
        if rule.weights.is_some() && rule.rule.value != raw::OutputRuleKind::Probability {
            self.error(
                &rule.rule,
                "`weights` only apply to `rule: probability`".to_string(),
            );
            return None;
        }
        let outgoing = |b: &mut Self, conveyor: &Spanned<String>| {
            let c = outputs
                .iter()
                .copied()
                .find(|&c| conveyor_names[c] == conveyor.value);
            if c.is_none() {
                b.error(
                    conveyor,
                    format!(
                        "`{}` isn't an outgoing conveyor of `{}` (those are {})",
                        conveyor.value,
                        name.value,
                        list(outputs)
                    ),
                );
            }
            c
        };
        let routing = match rule.rule.value {
            raw::OutputRuleKind::ByCondition => {
                let routes = match rule.routes.as_ref().map(|r| (&r.value, r)) {
                    Some((raw::RawRoutes::Conditions(routes), _)) if !routes.is_empty() => routes,
                    Some((_, at)) => {
                        self.error(
                            at,
                            "`rule: by_condition` takes a list of routes: `- { when: \"rework >= 2\", to: c_scrap }`, ending with `- { to: <conveyor> }` for every other part".to_string(),
                        );
                        return None;
                    }
                    None => {
                        self.error(
                            &rule.rule,
                            format!(
                                "`rule: by_condition` needs `routes`: a list of `{{ when: <condition>, to: <conveyor> }}` (one of {}), ending with `{{ to: <conveyor> }}` for every other part",
                                list(outputs)
                            ),
                        );
                        return None;
                    }
                };
                let mut found = Vec::new();
                let mut ok = true;
                for (i, route) in routes.iter().enumerate() {
                    let last = i + 1 == routes.len();
                    let to = outgoing(self, &route.to);
                    let when = match (&route.when, last) {
                        (None, true) => Some(None),
                        (None, false) => {
                            self.error(
                                &route.to,
                                "only the last route goes without `when`: a route without one takes every part, so those after it would never be used".to_string(),
                            );
                            None
                        }
                        (Some(when), true) => {
                            self.error(
                                when,
                                "the last route has no `when`: it takes every part the conditions before it don't, so none is left to chance".to_string(),
                            );
                            None
                        }
                        (Some(when), false) => {
                            let text = match &when.value {
                                Scalar::Number(n) => n.to_string(),
                                Scalar::Text(t) => t.clone(),
                            };
                            match formula::parse(&text, names) {
                                Ok((expr, FormulaKind::Truth)) => Some(Some(expr)),
                                Ok((_, kind)) => {
                                    self.error(
                                        when,
                                        format!(
                                            "`when` is a condition, like `rework >= 2`, but `{}` is {}",
                                            text.trim(),
                                            kind.describe()
                                        ),
                                    );
                                    None
                                }
                                Err(message) => {
                                    self.error(when, message);
                                    None
                                }
                            }
                        }
                    };
                    match (when, to) {
                        (Some(when), Some(to)) => found.push((when, to)),
                        _ => ok = false,
                    }
                }
                if !ok {
                    return None;
                }
                Routing::ByCondition(found)
            }
            raw::OutputRuleKind::ByType => {
                let routes = match rule.routes.as_ref().map(|r| (&r.value, r)) {
                    Some((raw::RawRoutes::ByType(routes), _)) => Some(routes),
                    Some((_, at)) => {
                        self.error(
                            at,
                            "`rule: by_type` takes `routes` as part type -> conveyor, like `{ frame: c_paint }`".to_string(),
                        );
                        return None;
                    }
                    None => None,
                };
                let Some(routes) = routes else {
                    self.error(
                        &rule.rule,
                        format!(
                            "`rule: by_type` needs `routes`: part type -> conveyor (one of {})",
                            list(outputs)
                        ),
                    );
                    return None;
                };
                let mut found: Vec<Option<usize>> = vec![None; types.names.len()];
                let mut ok = true;
                let what = format!("`{}` routes", name.value);
                for (part_type, conveyor) in &routes.0 {
                    let e = self.part_type(part_type, &part_type.value, types, &what);
                    let c = outgoing(self, conveyor);
                    match (e, c) {
                        (Some(e), Some(c)) => found[e] = Some(c),
                        _ => ok = false,
                    }
                }
                if !ok {
                    return None;
                }
                Routing::ByType(found)
            }
            raw::OutputRuleKind::RoundRobin => Routing::RoundRobin,
            raw::OutputRuleKind::FirstAvailable => Routing::FirstAvailable,
            raw::OutputRuleKind::ShortestQueue => Routing::ShortestQueue,
            raw::OutputRuleKind::Probability => {
                let Some(weights) = &rule.weights else {
                    self.error(
                        &rule.rule,
                        format!("`rule: probability` needs `weights` for {}", list(outputs)),
                    );
                    return None;
                };
                let mut found: Vec<Option<f64>> = vec![None; outputs.len()];
                let mut ok = true;
                for (conveyor, weight) in &weights.0 {
                    let Some(k) = outputs
                        .iter()
                        .position(|&c| conveyor_names[c] == conveyor.value)
                    else {
                        self.error(
                            conveyor,
                            format!(
                                "`{}` isn't an outgoing conveyor of `{}` (those are {})",
                                conveyor.value,
                                name.value,
                                list(outputs)
                            ),
                        );
                        ok = false;
                        continue;
                    };
                    if !(weight.value.is_finite() && weight.value > 0.0) {
                        self.error(weight, "weights must be greater than zero".to_string());
                        ok = false;
                    }
                    found[k] = Some(weight.value);
                }
                let missing: Vec<usize> = outputs
                    .iter()
                    .zip(&found)
                    .filter(|(_, w)| w.is_none())
                    .map(|(&c, _)| c)
                    .collect();
                if ok && !missing.is_empty() {
                    self.error(
                        &rule.rule,
                        format!("`weights` has no entry for {}", list(&missing)),
                    );
                    ok = false;
                }
                let weights: Vec<f64> = found.into_iter().map(|w| w.unwrap_or(0.0)).collect();
                let sum: f64 = weights.iter().sum();
                if ok && (sum - 1.0).abs() > 1e-6 {
                    self.error(&rule.rule, format!("`weights` add up to {sum}, not 1"));
                    ok = false;
                }
                if !ok {
                    return None;
                }
                Routing::Probability(weights)
            }
        };
        Some((outputs.to_vec(), routing))
    }

    /// The incoming conveyors of a server, in the order its rule uses them.
    /// A rule is required with two or more.
    fn input_rule(
        &mut self,
        name: &Spanned<String>,
        rule: &Option<Spanned<raw::RawInputRule>>,
        inputs: &[usize],
        conveyor_names: &[&str],
        names: &Names,
    ) -> Option<(Vec<usize>, InputRule)> {
        let list = |items: &[usize]| {
            items
                .iter()
                .map(|&c| format!("`{}`", conveyor_names[c]))
                .collect::<Vec<_>>()
                .join(", ")
        };
        if inputs.is_empty() {
            self.error(
                name,
                format!("server `{}` has no incoming conveyor", name.value),
            );
            return None;
        }
        let Some(rule) = rule else {
            if inputs.len() == 1 {
                return Some((inputs.to_vec(), InputRule::Single));
            }
            self.error(
                name,
                format!(
                    "server `{}` has {} incoming conveyors ({}); add `input: {{ rule: first_come | priority | round_robin | lowest | highest }}` to say which part it takes next",
                    name.value,
                    inputs.len(),
                    list(inputs)
                ),
            );
            return None;
        };
        let rule = &rule.value;
        let by_attribute = matches!(
            rule.rule.value,
            raw::InputRuleKind::Lowest | raw::InputRuleKind::Highest
        );
        match (&rule.by, by_attribute) {
            (None, true) => {
                self.error(
                    &rule.rule,
                    "`lowest` and `highest` need `by: <attribute>`, the attribute they compare"
                        .to_string(),
                );
                return None;
            }
            (Some(by), false) => {
                self.error(
                    by,
                    "`by` only applies to `rule: lowest` and `rule: highest`".to_string(),
                );
                return None;
            }
            _ => {}
        }
        match (rule.rule.value, &rule.order) {
            (raw::InputRuleKind::Priority, None) => {
                self.error(
                    &rule.rule,
                    format!(
                        "`rule: priority` needs `order`, listing {} from highest priority to lowest",
                        list(inputs)
                    ),
                );
                None
            }
            (raw::InputRuleKind::Priority, Some(order)) => {
                let mut ordered = Vec::new();
                let mut ok = true;
                for conveyor in &order.value {
                    match inputs
                        .iter()
                        .find(|&&c| conveyor_names[c] == conveyor.value)
                    {
                        None => {
                            self.error(
                                conveyor,
                                format!(
                                    "`{}` isn't an incoming conveyor of `{}` (those are {})",
                                    conveyor.value,
                                    name.value,
                                    list(inputs)
                                ),
                            );
                            ok = false;
                        }
                        Some(&c) if ordered.contains(&c) => {
                            self.error(conveyor, format!("`{}` is listed twice", conveyor.value));
                            ok = false;
                        }
                        Some(&c) => ordered.push(c),
                    }
                }
                let missing: Vec<usize> = inputs
                    .iter()
                    .copied()
                    .filter(|c| !ordered.contains(c))
                    .collect();
                if ok && !missing.is_empty() {
                    self.error(order, format!("`order` is missing {}", list(&missing)));
                    ok = false;
                }
                ok.then_some((ordered, InputRule::Priority))
            }
            (_, Some(order)) => {
                self.error(
                    order,
                    "`order` only applies to `rule: priority`".to_string(),
                );
                None
            }
            (raw::InputRuleKind::FirstCome, None) => Some((inputs.to_vec(), InputRule::FirstCome)),
            (kind @ (raw::InputRuleKind::Lowest | raw::InputRuleKind::Highest), None) => {
                let by = rule.by.as_ref().expect("checked above");
                let a = self.attribute(by, names)?;
                let rule = if kind == raw::InputRuleKind::Lowest {
                    InputRule::Lowest(a)
                } else {
                    InputRule::Highest(a)
                };
                Some((inputs.to_vec(), rule))
            }
            (raw::InputRuleKind::RoundRobin, None) => {
                Some((inputs.to_vec(), InputRule::RoundRobin))
            }
        }
    }

    fn experiment(&mut self, e: &raw::RawExperiment) -> Option<Experiment> {
        let replications = if e.replications.value == 0 {
            self.error(
                &e.replications,
                "`replications` must be at least 1".to_string(),
            );
            None
        } else {
            Some(e.replications.value)
        };
        let warmup = match &e.warmup {
            Some(w) => self.duration(w, true, "`warmup`"),
            None => Some(SimTime::ZERO),
        };
        let run_length = self.duration(&e.run_length, false, "`run_length`");
        let precision = match &e.precision {
            None => Some(None),
            Some(p) => {
                let share = match &p.value {
                    Scalar::Text(t) => t
                        .trim()
                        .strip_suffix('%')
                        .and_then(|n| n.trim().parse::<f64>().ok())
                        .map(|n| n / 100.0),
                    Scalar::Number(_) => None,
                };
                match share {
                    Some(s) if s > 0.0 && s < 1.0 => Some(Some(s)),
                    Some(_) => {
                        self.error(p, "`precision` must be between 0% and 100%".to_string());
                        None
                    }
                    None => {
                        self.error(
                            p,
                            "`precision` is a percentage, like `5%` (the confidence intervals of the key results, as a share of their mean)".to_string(),
                        );
                        None
                    }
                }
            }
        };
        Some(Experiment {
            replications: replications?,
            warmup: warmup?,
            run_length: run_length?,
            seed: e.seed,
            precision: precision?,
        })
    }
}

/// The `expect:` list, read into bounds; checked against the measures after a run.
fn expectations(
    raw: &RawModel,
    defaults: &DefaultUnits,
) -> (Vec<crate::Expectation>, Vec<Diagnostic>) {
    let mut out = Vec::new();
    let mut diagnostics = Vec::new();
    for item in &raw.expect {
        let e = &item.value;
        let line = Position::from_location(&item.referenced).map(|p| p.line);
        let mut problem = |message: String| {
            diagnostics.push(Diagnostic {
                position: Position::from_location(&item.referenced),
                message,
            })
        };
        if e.at_least.is_none() && e.at_most.is_none() {
            problem(format!(
                "the expectation on `{}` {} needs `at_least`, `at_most` or both",
                e.object, e.measure
            ));
            continue;
        }
        let whole_interval = match e.check.as_deref() {
            None | Some("mean") => false,
            Some("interval") => true,
            Some(other) => {
                problem(format!(
                    "`check` is `mean` (the mean must be in range) or `interval` (the whole 95% interval must be), got `{other}`"
                ));
                continue;
            }
        };
        let bound = |s: &Scalar| read_bound(s, defaults);
        out.push(crate::Expectation {
            label: e.label.clone(),
            object: e.object.clone(),
            measure: e.measure.clone(),
            at_least: e.at_least.as_ref().map(bound),
            at_most: e.at_most.as_ref().map(bound),
            whole_interval,
            line,
        });
    }
    (out, diagnostics)
}

/// A limit or an observed value as written, with every reading it allows.
fn read_bound(s: &Scalar, defaults: &DefaultUnits) -> crate::Bound {
    match s {
        Scalar::Number(n) => crate::Bound {
            text: n.to_string(),
            number: Some(*n),
            seconds: parse_quantity(&n.to_string(), Dimension::Time, defaults).ok(),
            share: None,
        },
        Scalar::Text(t) => {
            let t = t.trim();
            crate::Bound {
                text: t.to_string(),
                number: t.parse::<f64>().ok().filter(|v| v.is_finite()),
                seconds: parse_quantity(t, Dimension::Time, defaults).ok(),
                share: t
                    .strip_suffix('%')
                    .and_then(|n| n.trim().parse::<f64>().ok())
                    .map(|n| n / 100.0),
            }
        }
    }
}

/// The `observed:` list: values of the real system, one per period.
fn observations(
    raw: &RawModel,
    defaults: &DefaultUnits,
) -> (Vec<crate::Observation>, Vec<Diagnostic>) {
    let mut out = Vec::new();
    let mut diagnostics = Vec::new();
    for item in &raw.observed {
        let o = &item.value;
        let mut problem = |message: String| {
            diagnostics.push(Diagnostic {
                position: Position::from_location(&item.referenced),
                message,
            })
        };
        let values: Vec<crate::Bound> = match (&o.value, &o.values) {
            (Some(v), None) => vec![read_bound(v, defaults)],
            (None, Some(vs)) if !vs.is_empty() => {
                vs.iter().map(|v| read_bound(v, defaults)).collect()
            }
            (Some(_), Some(_)) => {
                problem(format!(
                    "the observation of `{}` {} has both `value` and `values`: give one",
                    o.object, o.measure
                ));
                continue;
            }
            _ => {
                problem(format!(
                    "the observation of `{}` {} needs `value` (one period) or `values` (one per period)",
                    o.object, o.measure
                ));
                continue;
            }
        };
        let close_within = match &o.close_within {
            None => None,
            Some(t) => match t
                .trim()
                .strip_suffix('%')
                .and_then(|n| n.trim().parse::<f64>().ok())
                .filter(|n| *n > 0.0 && *n < 100.0)
            {
                Some(n) => Some(n / 100.0),
                None => {
                    problem(format!(
                        "`close_within` is a percentage between 0% and 100%, like `10%`, got `{t}`"
                    ));
                    continue;
                }
            },
        };
        out.push(crate::Observation {
            label: o.label.clone(),
            object: o.object.clone(),
            measure: o.measure.clone(),
            values,
            source: o.source.clone(),
            close_within,
            line: Position::from_location(&item.referenced).map(|p| p.line),
        });
    }
    (out, diagnostics)
}

/// Whether a formula reads only the model's variables and numbers: no
/// clock, no random draws (a held queue's condition).
fn only_variables(expr: &Expr) -> bool {
    match expr {
        Expr::Value(_) | Expr::Seconds(_) | Expr::Variable(_) => true,
        Expr::Attribute(_) | Expr::Now | Expr::Draw { .. } | Expr::IsType(_) => false,
        Expr::Neg(x) | Expr::Not(x) => only_variables(x),
        Expr::Binary(_, a, b) => only_variables(a) && only_variables(b),
    }
}

/// A name as names are written: a letter or `_`, then letters, digits, `_` or `-`.
fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}
