//! The properties that describe a model without being its data: its name, its notes, the unit of
//! time, and the delays, names, units and groups of its channels and states.
//!
//! An object keeps those that are not at their defaults in one structure after its data. A model
//! usually has none, and then it has no structure either and costs nothing more. The modules that
//! compute never see them: `class::call` and the few functions that make objects from others pass
//! them on with the functions of this module.

use super::access::has_property;
use super::channels::size;
use super::class::{is_model, is_ss, is_zpk, model_from, props};
use super::convert::ss_of;
use super::errors;
use super::interconnect::shared_channels;
use crate::class::Object;
use crate::error::{rt, rt_id, LangError};
use crate::nd::IndexArg;
use crate::value::*;
use std::cell::RefCell;

type R<T> = Result<T, LangError>;

const DEFAULT_UNIT: &str = "seconds";
const DISPLAY_FORMATS: &[&str] = &["roots", "frequency", "time constant"];
pub(super) const TIME_UNITS: &[&str] = &["nanoseconds", "microseconds", "milliseconds", "seconds", "minutes", "hours", "days", "weeks", "months", "years"];

thread_local! {
    /// The warnings of the last operation, which `take_warnings` gives to the interpreter.
    static WARNINGS: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
}

/// Leaves a warning with the identifier `Control:<id>`.
fn warn(id: &str, text: impl Into<String>) {
    WARNINGS.with(|w| w.borrow_mut().push((text.into(), format!("Control:{id}"))));
}

/// The warnings about names and units that were not shown yet, with their identifiers.
pub fn take_warnings() -> Vec<(String, String)> {
    WARNINGS.with(|w| std::mem::take(&mut *w.borrow_mut()))
}

/// The properties of an object that are not at their defaults, if there are any.
pub(crate) fn of(o: &Object) -> Option<StructArray> {
    match o.props.borrow().get(props(&o.class.name).len()) {
        Some(Value::Struct(s)) => Some(s.clone()),
        _ => None,
    }
}

/// Whether some of the values are models with such properties.
fn any_in(values: &[Value]) -> bool {
    values.iter().any(|v| matches!(v, Value::Object(o) if is_model(o) && o.props.borrow().len() > props(&o.class.name).len()))
}

/// The object with these properties besides its data, instead of those it had.
fn attached(o: &Object, info: StructArray) -> Value {
    let mut values = o.props.borrow().clone();
    values.truncate(props(&o.class.name).len());
    if !info.fields.is_empty() {
        values.push(Value::Struct(info));
    }
    Value::Object(Object { class: o.class.clone(), props: std::rc::Rc::new(std::cell::RefCell::new(values)) })
}

/// A property that is not data.
pub(crate) fn value(o: &Object, name: &str) -> Value {
    let set = of(o).and_then(|s| s.get(name).cloned());
    set.unwrap_or_else(|| default(name, &size(o), order(o)))
}

/// The texts in a property like `InputName`, empty where there is none.
pub(crate) fn names(o: &Object, name: &str) -> Vec<String> {
    match value(o, name) {
        Value::Cell(c) => c.data.iter().map(|t| t.text().unwrap_or_default()).collect(),
        _ => Vec::new(),
    }
}

/// The outputs (`side` 0) or the inputs (1) that have this name, or that are in the group with it.
pub(crate) fn channels_named(o: &Object, side: usize, name: &str) -> Option<Vec<usize>> {
    if name.is_empty() {
        return None;
    }
    if let Some(k) = names(o, &format!("{}Name", SIDES[side])).iter().position(|n| n == name) {
        return Some(vec![k]);
    }
    let groups = Side::of(&of(o)?, SIDES[side], size(o)[side]).groups;
    groups.into_iter().find(|(n, _)| n == name).map(|(_, at)| at)
}

/// The unit of time.
pub(crate) fn time_unit(o: &Object) -> String {
    value(o, "TimeUnit").text().unwrap_or_default()
}

/// The seconds in a unit of time. A year has 365.25 days, and a month is a twelfth of it.
pub(crate) fn seconds_in(unit: &str) -> f64 {
    const SECONDS: [f64; 10] = [1e-9, 1e-6, 1e-3, 1.0, 60.0, 3600.0, 86400.0, 604800.0, 2629800.0, 31557600.0];
    TIME_UNITS.iter().position(|u| *u == unit).map_or(1.0, |k| SECONDS[k])
}

/// The unit of frequency that belongs to a unit of time.
pub(crate) fn frequency_unit(unit: &str) -> String {
    format!("rad/{}", if unit == DEFAULT_UNIT { "s" } else { unit.trim_end_matches('s') })
}

/// The number of states of an ss, and 0 for the other classes.
fn order(o: &Object) -> usize {
    o.class.prop_index("A").map_or(0, |at| o.props.borrow()[at].dims()[0])
}

fn default(name: &str, size: &[usize], order: usize) -> Value {
    let (ny, nu) = (size[0], size[1]);
    let zeros = |rows: usize, cols: usize| Value::Num(Matrix::zeros(rows, cols));
    match name {
        "IODelay" => zeros(ny, nu),
        "InputDelay" => zeros(nu, 1),
        "OutputDelay" => zeros(ny, 1),
        "InternalDelay" => zeros(0, 1),
        "InputName" | "InputUnit" => texts(vec![String::new(); nu]),
        "OutputName" | "OutputUnit" => texts(vec![String::new(); ny]),
        "StateName" | "StatePath" | "StateUnit" => texts(vec![String::new(); order]),
        "InputGroup" | "OutputGroup" | "SamplingGrid" => Value::Struct(StructArray::scalar()),
        "Notes" => Value::Str(StrArray { dims: vec![0, 1], data: Vec::new() }),
        "Name" => Value::chars(""),
        "TimeUnit" => Value::chars(DEFAULT_UNIT),
        "DisplayFormat" => Value::chars("roots"),
        "Scaled" => Value::bool(false),
        // E, Offsets and UserData.
        _ => Value::empty(),
    }
}

/// A cell array of text, one below the other.
fn texts(v: Vec<String>) -> Value {
    Value::Cell(CellArray::new(v.len(), 1, v.iter().map(|t| Value::chars(t)).collect()))
}

/// `new`, made from the model `old`, with the properties of that model except those in `pairs`.
pub(crate) fn changed(new: &Object, old: Option<&Object>, pairs: &[(&str, Value)]) -> R<Value> {
    let mut info = old.and_then(of).unwrap_or_default();
    // With other numbers of channels, the names of the old ones have no meaning.
    if let Some(old) = old.filter(|o| size(o) != size(new)) {
        for (which, (before, now)) in SIDES.into_iter().zip(size(old).into_iter().zip(size(new))) {
            if before != now {
                Side::default().store(which, &mut info);
            }
        }
    }
    let (size, order) = (size(new), order(new));
    if old.is_some_and(|o| self::order(o) != order) {
        // The states have other names only if they are given too.
        for name in ["StateName", "StatePath", "StateUnit"] {
            if info.remove_field(name) && !pairs.iter().any(|(given, _)| *given == name) {
                return errors::wrong_state_texts(name);
            }
        }
    }
    for (name, v) in pairs {
        let v = checked(name, v, &size, order)?;
        let no_delay = name.ends_with("Delay") && matches!(&v, Value::Num(m) if m.kind != Kind::Char && !m.is_complex() && m.data.iter().all(|&d| d == 0.0));
        if no_delay || v == default(name, &size, order) {
            info.remove_field(name);
        } else if !can_change(name) {
            return rt(format!("Values of the property '{name}' other than its default are not supported yet."));
        } else {
            info.set(name, v);
        }
    }
    check_format(new, &info)?;
    Ok(attached(new, info))
}

/// Only the roots of a zpk in z^-1 can be displayed.
fn check_format(new: &Object, info: &StructArray) -> R<()> {
    if let (Some(format), Some(variable)) = (info.get("DisplayFormat"), new.get("Variable")) {
        let (format, variable) = (format.text()?, variable.text()?);
        if variable.ends_with("^-1") {
            return rt_id("Control:ltiobject:zpkProperties3", format!("The value \"{format}\" for the \"DisplayFormat\" property is incompatible with the \"Variable\" property value of \"{variable}\"."));
        }
    }
    Ok(())
}

/// The other properties are listed, with the only value they can have.
fn can_change(name: &str) -> bool {
    matches!(name, "Name" | "Notes" | "UserData" | "TimeUnit" | "DisplayFormat" | "SamplingGrid" | "Scaled") || ["Output", "Input", "State"].iter().any(|side| name.starts_with(side) && !name.ends_with("Delay"))
}

/// The value of a property of a model with this size and this number of states, as it is stored.
fn checked(name: &str, v: &Value, size: &[usize], order: usize) -> R<Value> {
    let count = if name.starts_with("State") { order } else { size[usize::from(name.starts_with("Input"))] };
    match name {
        "Name" if v.is_text() => Ok(Value::chars(&v.text()?)),
        "Name" => rt_id("Control:ltiobject:setLTI2", "Property \"Name\" must be set to a character vector, for example, 'abc'."),
        "Notes" => notes(v),
        "TimeUnit" => {
            let given = v.is_text().then(|| v.text()).transpose()?.unwrap_or_default().to_lowercase();
            let mut found = TIME_UNITS.iter().filter(|unit| !given.is_empty() && unit.starts_with(&given));
            match (found.next(), found.next()) {
                (Some(unit), None) => Ok(Value::chars(unit)),
                _ => rt_id(
                    "Control:ltiobject:setTimeUnit",
                    "The \"TimeUnit\" property must be set to one of the following: 'nanoseconds', 'microseconds', 'milliseconds', 'seconds', 'minutes', 'hours', 'days', 'weeks', 'months', or 'years'.",
                ),
            }
        }
        // Only the first letter counts: 'foo' means 'frequency' in MATLAB too.
        "DisplayFormat" => match v.is_text().then(|| v.text()).transpose()?.and_then(|t| DISPLAY_FORMATS.iter().find(|f| t.get(..1) == f.get(..1))) {
            Some(format) => Ok(Value::chars(format)),
            None => rt_id("Control:ltiobject:setZPK1", "The value of the \"DisplayFormat\" property must be one of the following: 'roots', 'time constant' or 'frequency'."),
        },
        "Scaled" => match v {
            Value::Num(m) if m.is_scalar() => Ok(Value::bool(m.data[0] != 0.0)),
            _ => Ok(v.clone()),
        },
        "SamplingGrid" => match v {
            Value::Struct(_) | Value::Table(_) => Ok(v.clone()),
            _ => rt_id("Control:general:SamplingGrid5", "Sampling grid must be specified as a structure or table."),
        },
        "InputName" | "OutputName" | "InputUnit" | "OutputUnit" | "StateName" | "StatePath" | "StateUnit" => one_each(name, v, count),
        "InputGroup" | "OutputGroup" => groups(name, v, count),
        _ => Ok(v.clone()),
    }
}

/// Text, in a cell array, or strings, always one below the other.
fn notes(v: &Value) -> R<Value> {
    match v {
        Value::Num(m) if m.is_empty() => Ok(default("Notes", &[0, 0], 0)),
        Value::Str(s) => Ok(Value::Str(StrArray { dims: vec![s.data.len(), 1], data: s.data.clone() })),
        Value::Cell(c) if c.data.iter().all(|t| t.is_text()) => Ok(Value::Cell(CellArray::new(c.data.len(), 1, c.data.clone()))),
        v if v.is_text() => Ok(Value::Cell(CellArray::new(1, 1, vec![v.clone()]))),
        _ => rt_id("Control:ltiobject:setLTI4", "Property \"Notes\" must be set to a string vector, for example, [\"a\";\"b\";\"c\"]."),
    }
}

/// The word for the channels that a property like `InputName` describes.
fn channel_word(property: &str) -> &'static str {
    if property.starts_with("Input") { "input" } else { "output" }
}

/// Groups of channels: a structure with a row of different channel numbers in each field. A field
/// that is empty is left out.
fn groups(property: &str, v: &Value, count: usize) -> R<Value> {
    let which = channel_word(property);
    let wrong = |id: &str, why: String| rt_id(id, format!("Invalid value for \"{property}\" property. {why}"));
    let given = match v {
        Value::Struct(s) if s.elems.len() == 1 => s,
        _ => {
            return rt_id(
                "Control:ltiobject:ltiProperties07",
                format!("The value of the \"{property}\" property must be a structure where the field names are the group names and the field values are the {which} channels belonging to each group."),
            )
        }
    };
    let mut kept = StructArray::scalar();
    for (name, at) in given.fields.iter().zip(&given.elems[0]) {
        match at {
            Value::Num(m) if m.is_empty() => {}
            Value::Num(m) if m.kind != Kind::Char && m.is_2d() && m.rows() == 1 => {
                if m.data.iter().any(|&k| k < 1.0 || k > count as f64 || k.fract() != 0.0) {
                    return wrong("Control:ltiobject:ltiProperties09", format!("Some {which} channel index is out of range."));
                }
                if m.data.iter().enumerate().any(|(i, k)| m.data[..i].contains(k)) {
                    return wrong("Control:ltiobject:ltiProperties10", format!("The vector of {which} channel indices cannot have repeated entries."));
                }
                kept.set(name, at.clone());
            }
            _ => return wrong("Control:ltiobject:ltiProperties08", format!("Use a row vector of indices to specify each group of {which} channels.")),
        }
    }
    Ok(Value::Struct(kept))
}

/// One text for each of `count` channels or states. A single name `u` for several channels becomes
/// `u(1)`, `u(2)`...
fn one_each(property: &str, v: &Value, count: usize) -> R<Value> {
    let mut given = match v {
        Value::Cell(c) if c.data.iter().all(|t| t.is_text()) => c.data.iter().map(|t| t.text()).collect::<R<Vec<_>>>()?,
        Value::Str(s) => s.data.iter().map(|t| t.clone().unwrap_or_default()).collect(),
        Value::Num(m) if m.is_empty() => Vec::new(),
        v if v.is_text() => vec![v.text()?],
        _ => return rt_id("Control:ltiobject:setLTI3", format!("Property \"{property}\" must be set to a cell array of char vectors, for example, {{'a';'b';'cd'}}.")),
    };
    let of_channels = !property.starts_with("State");
    if given.iter().all(|t| t.is_empty()) && given.len() < 2 {
        given = vec![String::new(); count];
    } else if given.len() == 1 && count > 1 && of_channels && property.ends_with("Name") {
        given = (1..=count).map(|k| format!("{}({k})", given[0])).collect();
    }
    if given.len() != count {
        return match property {
            "InputName" | "OutputName" => rt_id("Control:ltiobject:ltiProperties05", format!("Property \"{property}\" must specify one name per {} channel.", channel_word(property))),
            _ if of_channels => rt_id("Control:ltiobject:ltiProperties15", format!("The value of the \"{property}\" property must have one entry per {} channel.", channel_word(property))),
            _ => errors::wrong_state_texts(property),
        };
    }
    if of_channels && property.ends_with("Name") && repeats(given.iter().map(|t| t.as_str())) {
        warn("ltiobject:RepeatedChannelNames", "Some input or output names are repeated.");
    }
    Ok(texts(given))
}

/// Whether a name, and not an empty one, appears twice.
fn repeats<'a>(names: impl Iterator<Item = &'a str>) -> bool {
    let mut seen = std::collections::HashSet::new();
    names.filter(|n| !n.is_empty()).any(|n| !seen.insert(n))
}

// ---- the channels of one side --------------------------------------------------------------

/// The two sides of a model, in the order of its size.
const SIDES: [&str; 2] = ["Output", "Input"];

/// What the inputs, the outputs or the states are called.
#[derive(Clone, Default)]
struct Side {
    count: usize,
    names: Option<Vec<Value>>,
    units: Option<Vec<Value>>,
    /// Only states have them.
    paths: Option<Vec<Value>>,
    /// The positions of the channels in each group.
    groups: Vec<(String, Vec<usize>)>,
}

impl Side {
    fn of(info: &StructArray, which: &str, count: usize) -> Side {
        let list = |p: &str| match info.get(&format!("{which}{p}")) {
            Some(Value::Cell(c)) => Some(c.data.clone()),
            _ => None,
        };
        let groups = match info.get(&format!("{which}Group")) {
            Some(Value::Struct(s)) => s.fields.iter().zip(&s.elems[0]).filter_map(|(name, v)| match v {
                Value::Num(m) => Some((name.clone(), m.data.iter().map(|&k| k as usize - 1).collect())),
                _ => None,
            }).collect(),
            _ => Vec::new(),
        };
        Side { count, names: list("Name"), units: list("Unit"), paths: list("Path"), groups }
    }

    /// Writes them over those of `info`.
    fn store(self, which: &str, info: &mut StructArray) {
        let mut groups = StructArray::scalar();
        for (name, at) in self.groups {
            groups.set(&name, Value::Num(Matrix::row(at.into_iter().map(|k| k as f64 + 1.0).collect())));
        }
        let list = |v: Option<Vec<Value>>| v.filter(|v| v.iter().any(|t| t.dims() != [0, 0])).map(|v| Value::Cell(CellArray::new(v.len(), 1, v)));
        let groups = (!groups.fields.is_empty()).then_some(Value::Struct(groups));
        for (p, v) in [("Name", list(self.names)), ("Unit", list(self.units)), ("Path", list(self.paths)), ("Group", groups)] {
            let name = format!("{which}{p}");
            match v {
                Some(v) => info.set(&name, v),
                None => { info.remove_field(&name); }
            }
        }
    }

    /// The channels at these positions, with new ones where there is none.
    fn picked(&self, at: &[Option<usize>]) -> Side {
        let list = |v: &Option<Vec<Value>>| v.as_ref().map(|v| at.iter().map(|k| k.map_or_else(|| Value::chars(""), |k| v[k].clone())).collect());
        let groups = self.groups.iter().map(|(name, members)| {
            let now = members.iter().flat_map(|&k| (0..at.len()).filter(move |&i| at[i] == Some(k))).collect::<Vec<_>>();
            (name.clone(), now)
        });
        Side { count: at.len(), names: list(&self.names), units: list(&self.units), paths: list(&self.paths), groups: groups.filter(|(_, now)| !now.is_empty()).collect() }
    }

    /// The channels that several models share, the outputs (`which` 0) or the inputs (1). Where one
    /// of the models has no name another one gives it, and names, units or groups that conflict are
    /// left out.
    fn agreed(which: usize, all: Vec<Side>) -> Side {
        let is_none = |t: &Value| t.dims() == [0, 0];
        // `None` when two of them are different.
        let list = |of: fn(&Side) -> &Option<Vec<Value>>| -> Option<Option<Vec<Value>>> {
            let mut found: Option<Vec<Value>> = None;
            for one in all.iter().filter_map(|s| of(s).as_ref()) {
                let Some(so_far) = &mut found else {
                    found = Some(one.clone());
                    continue;
                };
                for (x, y) in so_far.iter_mut().zip(one) {
                    if is_none(x) {
                        *x = y.clone();
                    } else if !is_none(y) && x != y {
                        return None;
                    }
                }
            }
            Some(found)
        };
        let word = ["output", "input"][which];
        let names = list(|s| &s.names).unwrap_or_else(|| {
            warn(&format!("combination:{}NameClash", SIDES[which]), format!("Ignoring all {word} names because of name conflicts."));
            None
        });
        let units = list(|s| &s.units).unwrap_or_else(|| {
            warn(&format!("combination:{}UnitClash", SIDES[which]), format!("Ignoring all {word} units because of conflicting unit specifications."));
            None
        });
        let count = all.first().map_or(0, |s| s.count);
        let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
        let mut different: Vec<String> = Vec::new();
        for (name, at) in all.into_iter().flat_map(|s| s.groups) {
            match groups.iter().find(|(n, _)| *n == name) {
                None => groups.push((name, at)),
                Some((_, other)) if *other != at => different.push(name),
                Some(_) => {}
            }
        }
        groups.retain(|(name, _)| !different.contains(name));
        Side { count, names, units, paths: None, groups }
    }

    /// Gives the channels at these positions the names, units and groups of `new`, the outputs
    /// (`which` 0) or the inputs (1) of a model assigned to them. When they are replaced as a whole,
    /// those of `new` win; otherwise they only fill in what is missing, and the others are ignored.
    fn assign(&mut self, which: usize, new: Side, at: &[usize], whole: bool) {
        let ignored = |what: &str| {
            let side = ["output", "input"][which];
            let clash = match what {
                "name" => "NameClash",
                "unit" => "UnitClash",
                _ => "GroupClash",
            };
            warn(&format!("ltiobject:{}{clash}", SIDES[which]), format!("In the assignment \"SYS(indices) = RHS,\" ignoring the {side} {what}s of RHS because of {what} conflicts with SYS."));
        };
        let is_none = |t: &Value| t.dims() == [0, 0];
        for (own, given, what) in [(&mut self.names, new.names, "name"), (&mut self.units, new.units, "unit")] {
            let Some(given) = given else { continue };
            let own = own.get_or_insert_with(|| vec![Value::chars(""); self.count]);
            let mut differ = false;
            for (&k, v) in at.iter().zip(given) {
                if whole || is_none(&own[k]) {
                    own[k] = v;
                } else {
                    differ |= !is_none(&v) && own[k] != v;
                }
            }
            if differ {
                ignored(what);
            }
        }
        // A channel that is assigned twice (`G(:,[1 1]) = rhs`) is once in a group.
        let placed = |members: Vec<usize>| {
            let mut placed = Vec::with_capacity(members.len());
            members.into_iter().map(|k| at[k]).for_each(|k| if !placed.contains(&k) { placed.push(k) });
            placed
        };
        let given: Vec<_> = new.groups.into_iter().map(|(name, members)| (name, placed(members))).collect();
        if given.is_empty() {
            return;
        }
        if whole {
            self.groups.iter_mut().for_each(|(_, members)| members.retain(|k| !at.contains(k)));
        } else {
            // A group with the same name that has other channels among these.
            let differs = |(name, new): &(String, Vec<usize>)| {
                let old = self.groups.iter().find(|(n, _)| n == name).map(|(_, members)| members.iter().filter(|k| at.contains(k)).collect::<Vec<_>>());
                old.is_some_and(|old| !old.is_empty() && (old.len() != new.len() || old.iter().any(|k| !new.contains(k))))
            };
            if given.iter().any(differs) {
                return ignored("group");
            }
        }
        for (name, new) in given {
            match self.groups.iter_mut().find(|(n, _)| *n == name) {
                Some((_, members)) => new.into_iter().for_each(|k| if !members.contains(&k) { members.push(k) }),
                None => self.groups.push((name, new)),
            }
        }
        self.groups.retain(|(_, members)| !members.is_empty());
    }

    /// The channels of all the sides, one after the other.
    fn joined(sides: &[Side]) -> Side {
        let mut all = Side { count: sides.iter().map(|s| s.count).sum(), ..Side::default() };
        let list = |of: fn(&Side) -> &Option<Vec<Value>>| {
            sides.iter().any(|s| of(s).is_some()).then(|| sides.iter().flat_map(|s| of(s).clone().unwrap_or_else(|| vec![Value::chars(""); s.count])).collect())
        };
        (all.names, all.units, all.paths) = (list(|s| &s.names), list(|s| &s.units), list(|s| &s.paths));
        let mut before = 0;
        for s in sides {
            for (name, at) in &s.groups {
                let at = at.iter().map(|k| k + before);
                match all.groups.iter_mut().find(|(n, _)| n == name) {
                    Some((_, members)) => members.extend(at),
                    None => all.groups.push((name.clone(), at.collect())),
                }
            }
            before += s.count;
        }
        all
    }
}

/// The outputs and the inputs of a model, or of a matrix, whose channels have no names.
fn sides(v: &Value) -> [Side; 2] {
    let (size, info) = match v {
        Value::Object(o) if is_model(o) => (size(o), of(o).unwrap_or_default()),
        v => (v.dims(), StructArray::scalar()),
    };
    [0, 1].map(|k| Side::of(&info, SIDES[k], size[k]))
}

/// The states of an ss made from these models, whose states follow each other. The algebraic states
/// that an operation adds come last and have no names. `None` when there are fewer states.
fn states<'a>(models: impl Iterator<Item = &'a Value>, new: &Object) -> Option<Side> {
    let models: Vec<_> = models.map(|v| (v, 1)).collect();
    repeated_states(&models, models.len().checked_sub(1)?, new)
}

/// `states` with the number of times that each model is there, as one channel that multiplies a
/// model with several is. The algebraic states follow those of each copy of the model `inverted`.
fn repeated_states(models: &[(&Value, usize)], inverted: usize, new: &Object) -> Option<Side> {
    let unnamed = |count: usize| Side { count, ..Side::default() };
    let foreign = |v: &Value| matches!(v, Value::Object(o) if !is_ss(o));
    // The realization of a model of another class has states without names. Their number is what is
    // left, unless there are several such models.
    let several = models.iter().filter(|(v, _)| foreign(v)).count() > 1;
    let of_model = |v: &Value| match v {
        Value::Object(o) if is_ss(o) => Some(Side::of(&of(o).unwrap_or_default(), "State", order(o))),
        Value::Object(o) if several => Some(unnamed(ss_of(model_from(o).ok()?).ok()?.order())),
        Value::Object(_) => None,
        _ => Some(Side::default()),
    };
    let sides: Vec<Option<Side>> = models.iter().map(|(v, _)| of_model(v)).collect();
    let known = sides.iter().zip(models).map(|(s, (_, copies))| s.as_ref().map_or(0, |s| s.count * copies)).sum();
    let rest = order(new).checked_sub(known)?;
    let at = sides.iter().position(|s| s.is_none()).unwrap_or(inverted);
    let mut all = Vec::new();
    for (i, (side, (_, copies))) in sides.iter().zip(models).enumerate() {
        for _ in 0..*copies {
            all.extend(side.clone());
            if i == at {
                all.push(unnamed(rest / copies));
            }
        }
    }
    Some(Side::joined(&all)).filter(|s| s.count == order(new))
}

// ---- results of operations -----------------------------------------------------------------

/// `new`, the result of converting the model `from`, with the properties of that model that its
/// class has too.
pub(crate) fn kept(from: &Object, new: Value) -> Value {
    with_channels(from, new, |_, _| None)
}

/// `new`, the model `from` in other states.
pub(crate) fn with_new_states(from: &Object, new: Value) -> Value {
    let Value::Object(o) = kept(from, new) else { unreachable!("a model stays an object") };
    let mut info = of(&o).unwrap_or_default();
    Side::default().store("State", &mut info);
    attached(&o, info)
}

/// `new`, the channels of the model `from` at these subscripts.
pub(crate) fn selected(from: &Object, new: Value, at: &[IndexArg; 2]) -> Value {
    let names_twice = |k: usize| match &at[k] {
        IndexArg::List { ix, .. } if ix.len() > 1 => {
            let names = names(from, &format!("{}Name", SIDES[k]));
            repeats(ix.iter().enumerate().filter(|(i, at)| ix[..*i].contains(at)).flat_map(|(_, &k)| [names[k].as_str(); 2]))
        }
        _ => false,
    };
    if of(from).is_some() && (names_twice(0) || names_twice(1)) {
        warn("ltiobject:DuplicatedIONames", "Some I/O names have been duplicated.");
    }
    with_channels(from, new, |k, _| match &at[k] {
        IndexArg::All => None,
        IndexArg::List { ix, .. } => Some(ix.iter().copied().map(Some).collect()),
    })
}

/// `new`, the model `from` without the channels at these subscripts.
pub(crate) fn without(from: &Object, new: Value, at: &[IndexArg; 2]) -> Value {
    with_channels(from, new, |k, count| match &at[k] {
        IndexArg::All => None,
        IndexArg::List { ix, .. } => Some((0..count).filter(|i| !ix.contains(i)).map(Some).collect()),
    })
}

/// `new`, the model `into` after the assignment of `rhs` to the channels at the subscripts `to`.
/// `states` gives the states of `into` that stay, before those of `rhs`, and `unit` the unit of time.
pub(crate) fn assigned(into: &Object, rhs: &Value, to: &[IndexArg; 2], new: Value, states: &[usize], unit: &str) -> R<Value> {
    let Value::Object(o) = &new else { return Ok(new) };
    let rhs = if let Value::Object(r) = rhs { Some(r) } else { None };
    let (own, given) = (of(into), rhs.and_then(of));
    if own.is_none() && given.is_none() {
        return Ok(new);
    }
    let (mut info, given) = (own.unwrap_or_default(), given.unwrap_or_default());
    let (before, now) = (size(into), size(o));
    let at = [0, 1].map(|k| to[k].positions(now[k]));
    // One channel that is assigned to several gives them no names.
    let named = rhs.is_some_and(|r| size(r) == at.each_ref().map(|at| at.len()));
    // The warnings about the inputs come first.
    for k in [1, 0] {
        let mut side = Side::of(&info, SIDES[k], before[k]);
        if now[k] != before[k] {
            side = side.picked(&(0..now[k]).map(|i| (i < before[k]).then_some(i)).collect::<Vec<_>>());
        }
        if named {
            side.assign(k, Side::of(&given, SIDES[k], at[k].len()), &at[k], matches!(to[1 - k], IndexArg::All));
        }
        side.store(SIDES[k], &mut info);
    }
    if is_ss(o) {
        let kept = Side::of(&info, "State", order(into)).picked(&states.iter().copied().map(Some).collect::<Vec<_>>());
        // The states of the realization of another class have no names.
        let added = Side::of(&given, "State", order(o) - states.len());
        Side::joined(&[kept, added]).store("State", &mut info);
    }
    let formats = [Some(into), rhs];
    share(o, &mut info, unit, formats.into_iter().flatten())?;
    Ok(attached(o, info))
}

/// `new` with the properties of `from`. For each side and its number of channels, `at` gives the
/// old position of each channel, or `None` when they are the same.
fn with_channels(from: &Object, new: Value, at: impl Fn(usize, usize) -> Option<Vec<Option<usize>>>) -> Value {
    let (Some(mut info), Value::Object(o)) = (of(from), &new) else { return new };
    for name in info.fields.clone() {
        if !has_property(&o.class.name, &name) {
            info.remove_field(&name);
        }
    }
    for (k, count) in size(from).into_iter().enumerate() {
        if let Some(at) = at(k, count) {
            Side::of(&info, SIDES[k], count).picked(&at).store(SIDES[k], &mut info);
        }
    }
    if order(from) != order(o) {
        Side::default().store("State", &mut info);
    }
    attached(o, info)
}

/// `new`, the result of the operation `which` of `interconnect` on these arguments, with the names,
/// units and groups that its inputs and outputs have there. Only a change of sign or of scale keeps
/// the name and the notes of a model.
pub(crate) fn combined(which: &str, a: &[Value], new: Value) -> R<Value> {
    if !any_in(a) {
        return Ok(new);
    }
    let two = a.get(1).filter(|_| which != "mpower");
    let whole = match (which, two) {
        ("uplus" | "uminus" | "conj", _) => Some(&a[0]),
        ("mtimes" | "times" | "mrdivide" | "mldivide", Some(b)) => scaled(which, &a[0], b),
        _ => None,
    };
    let models = &a[..if two.is_some() { a.len().min(2) } else { 1 }];
    if let Some(Value::Object(from)) = whole {
        let Value::Object(o) = kept(from, new) else { unreachable!("a model stays an object") };
        if models.len() == 1 {
            return Ok(Value::Object(o));
        }
        let mut info = of(&o).unwrap_or_default();
        if is_ss(&o) {
            factors_states(which, models, &o).unwrap_or_default().store("State", &mut info);
        }
        share(&o, &mut info, &common_unit(models)?, objects(models))?;
        return Ok(attached(&o, info));
    }
    let [y1, u1] = sides(&a[0]);
    let [y2, u2] = two.map(sides).unwrap_or_default();
    // The warnings about the inputs come first.
    let agreed = |[y1, u1]: [Side; 2], [y2, u2]: [Side; 2]| {
        let inputs = Side::agreed(1, vec![u1, u2]);
        [Side::agreed(0, vec![y1, y2]), inputs]
    };
    let ends = match which {
        "feedback" => [y1, u1],
        "inv" => [u1, y1],
        "mpower" if a[1].scalar()? < 0.0 => [u1, y1],
        "mpower" => [y1, u1],
        "series" => [y2, u1],
        "mtimes" => product([y1, u1], [y2, u2]),
        "mrdivide" => product([y1, u1], [u2, y2]),
        "mldivide" => product([u1, y1], [y2, u2]),
        "parallel" if a.len() > 2 => match shared_channels((y1.count, u1.count), (y2.count, u2.count), &a[2..])? {
            Some([rows1, cols1, rows2, cols2]) => agreed([y1.picked(&rows1), u1.picked(&cols1)], [y2.picked(&rows2), u2.picked(&cols2)]),
            None => return Ok(new),
        },
        // One channel is added to all of the other model, whose names stay.
        "plus" | "minus" | "parallel" | "times" => match ((y1.count, u1.count), (y2.count, u2.count)) {
            (one, two) if one == two => agreed([y1, u1], [y2, u2]),
            ((1, 1), _) => [y2, u2],
            _ => [y1, u1],
        },
        // The names of a transpose are left out.
        _ => <[Side; 2]>::default(),
    };
    let Value::Object(o) = &new else { return Ok(new) };
    // series(G1,G2) is G2*G1, and G^3 is G*G*G.
    let states = match which {
        _ if !is_ss(o) => None,
        "series" => states(models.iter().rev(), o),
        "mpower" => states(std::iter::repeat_n(&a[0], a[1].scalar()?.abs() as usize), o),
        "mtimes" | "mrdivide" | "mldivide" if models.len() == 2 => factors_states(which, models, o),
        _ => states(models.iter(), o),
    };
    let new = finished(models, new, ends, states)?;
    match (which, &a[0], &new) {
        ("inv", Value::Object(from), Value::Object(o)) => {
            let name = value(from, "Name").text()?;
            if name.is_empty() {
                return Ok(new);
            }
            let mut info = of(o).unwrap_or_default();
            info.set("Name", Value::chars(&format!("inv({name})")));
            Ok(attached(o, info))
        }
        _ => Ok(new),
    }
}

/// The states of a product or a division of two models, as `ss_interconnect::product` orders them:
/// one channel is repeated along the outputs or the inputs of the other factor, whichever are
/// fewer, and comes on that side of it.
fn factors_states(which: &str, models: &[Value], new: &Object) -> Option<Side> {
    let size_of = |v: &Value| if let Value::Object(o) = v { size(o) } else { v.dims().to_vec() };
    let (a, b) = (size_of(&models[0]), size_of(&models[1]));
    let (copies, swapped) = if a[..] == [1, 1] && b[0] != 1 {
        ([b[0].min(b[1]), 1], b[0] > b[1])
    } else if b[..] == [1, 1] && a[1] != 1 {
        ([1, a[0].min(a[1])], a[1] > a[0])
    } else {
        ([1, 1], false)
    };
    let mut factors = [(&models[0], copies[0]), (&models[1], copies[1])];
    let mut inverted = usize::from(which != "mldivide");
    if swapped {
        factors.reverse();
        inverted = 1 - inverted;
    }
    repeated_states(&factors, inverted, new)
}

/// The factor with several channels of a product or a division by one channel, which only scales it.
fn scaled<'a>(which: &str, a: &'a Value, b: &'a Value) -> Option<&'a Value> {
    let is_one = |v: &Value| if let Value::Object(o) = v { size(o) == [1, 1] } else { v.dims() == [1, 1] };
    match (which, is_one(a), is_one(b)) {
        ("mtimes" | "times" | "mldivide", true, false) => Some(b),
        ("mtimes" | "times" | "mrdivide", false, true) => Some(a),
        _ => None,
    }
}

/// The outputs of the first factor and the inputs of the second one. One channel next to several
/// scales the other factor and leaves its names.
fn product([y1, u1]: [Side; 2], [y2, u2]: [Side; 2]) -> [Side; 2] {
    let is_one = |y: &Side, u: &Side| (y.count, u.count) == (1, 1);
    match (is_one(&y1, &u1), is_one(&y2, &u2)) {
        (true, false) => [y2, u2],
        (false, true) => [y1, u1],
        _ => [y1, u2],
    }
}

/// `new`, these models put together, sharing their outputs or their inputs unless they are joined.
pub(crate) fn together(models: &[Value], new: Value, joined: [bool; 2]) -> R<Value> {
    if !any_in(models) {
        return Ok(new);
    }
    let all: Vec<_> = models.iter().map(sides).filter(|[y, u]| (y.count, u.count) != (0, 0)).collect();
    let side = |k: usize| {
        let sides = all.iter().map(|s| s[k].clone()).collect::<Vec<_>>();
        if joined[k] { Side::joined(&sides) } else { Side::agreed(k, sides) }
    };
    let inputs = side(1);
    let ends = [side(0), inputs];
    let states = match &new {
        Value::Object(o) if is_ss(o) => states(models.iter(), o),
        _ => None,
    };
    finished(models, new, ends, states)
}

/// The models among these values.
fn objects(models: &[Value]) -> impl Iterator<Item = &Object> {
    models.iter().filter_map(|v| if let Value::Object(o) = v { is_model(o).then_some(o) } else { None })
}

/// The unit of time of a combination of these models. A static gain takes that of the others.
pub(crate) fn common_unit(models: &[Value]) -> R<String> {
    unit_of(&objects(models).collect::<Vec<_>>())
}

/// `common_unit` of these models.
pub(crate) fn unit_of(models: &[&Object]) -> R<String> {
    let units: Vec<String> = models.iter().map(|o| time_unit(o)).collect();
    if units.iter().all(|u| *u == units[0]) {
        return Ok(units.into_iter().next().unwrap_or_else(|| DEFAULT_UNIT.into()));
    }
    let mut unit = None;
    for (o, own) in models.iter().zip(&units) {
        if !model_from(o)?.is_static() && *unit.get_or_insert(own) != own {
            return rt_id("Control:combination:TimeUnitMismatch", "Time units must agree.");
        }
    }
    Ok(unit.unwrap_or(&units[0]).clone())
}

/// `new` with these outputs, inputs and states, and the unit of time and the display format of the
/// models it was made from.
fn finished(models: &[Value], new: Value, ends: [Side; 2], states: Option<Side>) -> R<Value> {
    let unit = common_unit(models)?;
    let Value::Object(o) = &new else { return Ok(new) };
    let mut info = StructArray::scalar();
    for ((which, count), side) in SIDES.into_iter().zip(size(o)).zip(ends) {
        if side.count == count {
            side.store(which, &mut info);
        }
    }
    if let Some(states) = states {
        states.store("State", &mut info);
    }
    share(o, &mut info, &unit, objects(models))?;
    Ok(attached(o, info))
}

/// Gives `info`, the properties of the model `new`, this unit of time and the display format of the
/// models that it was made from. The last one in `DISPLAY_FORMATS` wins.
fn share<'a>(new: &Object, info: &mut StructArray, unit: &str, models: impl Iterator<Item = &'a Object>) -> R<()> {
    if unit == DEFAULT_UNIT {
        info.remove_field("TimeUnit");
    } else {
        info.set("TimeUnit", Value::chars(unit));
    }
    if is_zpk(new) {
        let rank = |o: &Object| of(o)?.get("DisplayFormat")?.text().ok().and_then(|f| DISPLAY_FORMATS.iter().position(|g| *g == f));
        if let Some(k) = models.filter(|o| is_zpk(o)).filter_map(rank).max() {
            info.set("DisplayFormat", Value::chars(DISPLAY_FORMATS[k]));
        }
        check_format(new, info)?;
    }
    Ok(())
}
