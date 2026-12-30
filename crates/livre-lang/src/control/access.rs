//! The methods that read and change a model: `get`, `set`, `size`, `order` and the questions
//! `isct`, `isdt`, `isempty`, `isproper`, `issiso`, `isstatic`, `isreal` and `isfinite`.
//!
//! They are methods of the class, not builtins, so the functions of the same name for other types
//! are left alone. `class::call` runs them.

use super::class::{cell_of, gains, is_model, model_from, model_value, props, roots_cell};
use super::construct::{check_matrix, check_roots, check_variable, from_coefficients, from_matrices, from_roots, sample_time, variable_named};
use super::errors;
use super::metadata;
use super::model::{is_zero, Model, Variable};
use crate::ast::Expr;
use crate::class::Object;
use crate::display::{summary, NumFormat};
use crate::error::{rt, rt_id, LangError};
use crate::interp::{Interpreter, OutputKind};
use crate::nd::size_text;
use crate::value::*;

type R<T> = Result<T, LangError>;

/// The methods implemented here.
pub(crate) const METHODS: &[&str] = &["get", "set", "size", "ndims", "order", "isct", "isdt", "isempty", "isproper", "issiso", "isstatic", "isreal", "isfinite"];

/// The properties of the data of a tf, of a zpk and of an ss.
const TF_DATA: &[&str] = &["Numerator", "Denominator"];
const ZPK_DATA: &[&str] = &["Z", "P", "K", "DisplayFormat"];
const SS_DATA: &[&str] = &["A", "B", "C", "D", "E", "Offsets", "Scaled", "StateName", "StatePath", "StateUnit", "InternalDelay"];
/// The other properties, except that an ss has neither of the first two. `metadata` has the values
/// of those that are not data.
const SHARED_PROPS: &[&str] = &[
    "Variable", "IODelay", "InputDelay", "OutputDelay", "InputName", "InputUnit", "InputGroup", "OutputName", "OutputUnit",
    "OutputGroup", "Notes", "UserData", "Name", "Ts", "TimeUnit", "SamplingGrid",
];

/// The properties of a class, in the order `get` lists them.
fn names(class: &str) -> impl Iterator<Item = &'static str> {
    let (data, shared) = match class {
        "zpk" => (ZPK_DATA, SHARED_PROPS),
        "ss" => (SS_DATA, &SHARED_PROPS[2..]),
        _ => (TF_DATA, SHARED_PROPS),
    };
    data.iter().chain(shared).copied()
}

pub(crate) fn has_property(class: &str, name: &str) -> bool {
    names(class).any(|p| p == name)
}

/// The properties that `fieldnames` and `properties` list.
pub(crate) fn property_names(o: &Object) -> Vec<&'static str> {
    names(&o.class.name).collect()
}

/// What a name given for a property stands for.
enum Found {
    Property(&'static str),
    Ambiguous,
    Nothing,
}

/// The full name of a property of a model, given in any case or abbreviated (`num`, `den`).
fn find_property(class: &str, name: &str) -> Found {
    let all = || names(class);
    let lower = name.to_ascii_lowercase();
    // The documented short forms, which are not abbreviations.
    match lower.as_str() {
        "u" => return Found::Property("InputName"),
        "y" => return Found::Property("OutputName"),
        _ => {}
    }
    if let Some(p) = all().find(|p| p.to_ascii_lowercase() == lower) {
        return Found::Property(p);
    }
    let mut found = all().filter(|p| !lower.is_empty() && p.to_ascii_lowercase().starts_with(&lower));
    match (found.next(), found.next()) {
        (Some(p), None) => Found::Property(p),
        (Some(_), Some(_)) => Found::Ambiguous,
        _ => Found::Nothing,
    }
}

/// The property with this name in the arguments of `get`, `set` or a constructor.
fn argument_property(class: &str, name: &str) -> R<&'static str> {
    match find_property(class, name) {
        Found::Property(full) => Ok(full),
        Found::Ambiguous => rt_id("Control:utility:pnmatch3", format!("The specified property name \"{name}\" is ambiguous. Specify more characters for the property name.")),
        Found::Nothing => rt_id("Control:utility:pnmatch4", format!("No property of the class \"{class}\" matches the identifier \"{name}\". Use PROPERTIES to get the list of properties for this class.")),
    }
}

fn ambiguous<T>(class: &str, name: &str) -> R<T> {
    rt_id("MATLAB:class:AmbiguousProperty", format!("Ambiguous {class} property: '{name}'."))
}

/// The value of a property, given its full name.
pub fn property_value(o: &Object, name: &str) -> Value {
    if props(&o.class.name).contains(&name) { o.get(name).unwrap_or_else(Value::empty) } else { metadata::value(o, name) }
}

/// The property that `G.name` reads.
pub fn property(class: &str, name: &str) -> R<&'static str> {
    match find_property(class, name) {
        Found::Property(full) => Ok(full),
        Found::Ambiguous => ambiguous(class, name),
        Found::Nothing => rt_id("MATLAB:noSuchMethodOrField", format!("Unrecognized method, property, or field '{name}' for class '{class}'.")),
    }
}

/// The property that `G.name = value` changes.
pub fn assigned_property(class: &str, name: &str) -> R<&'static str> {
    match find_property(class, name) {
        Found::Property(full) => Ok(full),
        Found::Ambiguous => ambiguous(class, name),
        Found::Nothing => rt_id("MATLAB:noPublicFieldForClass", format!("Unrecognized property '{name}' for class '{class}'.")),
    }
}

/// The names and values in `'Name',value,...`, the arguments of `set` and the options of `tf`, `zpk`
/// and `ss`.
pub(crate) fn named_values<'a>(class: &str, a: &'a [Value]) -> R<Vec<(&'static str, &'a Value)>> {
    if a.len() % 2 != 0 || a.iter().step_by(2).any(|name| !name.is_text()) {
        return errors::not_pairs();
    }
    a.chunks(2).map(|p| Ok((argument_property(class, &p[0].text()?)?, &p[1]))).collect()
}

/// The properties of a model that others may take from it: those that are not data and not at their
/// defaults.
pub(crate) fn inherited(from: &Object, class: &str) -> Vec<(&'static str, Value)> {
    let Some(info) = metadata::of(from) else { return Vec::new() };
    let is_own = |name: &str| name.starts_with("State") || matches!(name, "DisplayFormat" | "Scaled");
    names(class).filter(|p| !is_own(p)).filter_map(|p| Some((p, info.get(p)?.clone()))).collect()
}

/// `G.name = value`, for a full property name.
pub fn assign_property(o: &Object, name: &str, value: Value) -> R<Value> {
    changed(o, &[(name, value)])
}

/// Whether `set(G,...)` is about to change the variable `G`, whose name it then needs.
pub fn set_names_variable(it: &Interpreter, name: &str, args: &[Expr]) -> bool {
    name == "set" && matches!(args.first(), Some(Expr::Ident(v)) if matches!(it.get_var(v), Some(Value::Object(o)) if is_model(o)))
}

/// `which` for the model `m` that the object `o` holds.
pub(crate) fn method(it: &mut Interpreter, which: &str, o: &Object, m: &Model, rest: &[Value], nargout: usize) -> R<Vec<Value>> {
    match which {
        "get" => return get(it, o, rest, nargout),
        "set" => return set(it, o, rest, nargout),
        "size" => return size(it, m, rest, nargout),
        _ => {}
    }
    // 'elem' asks about each model of an array, and a single model is an array of one.
    let elem = matches!(which, "isproper" | "isstatic" | "isreal" | "isfinite") && matches!(rest, [v] if v.is_text() && v.text()? == "elem");
    if !rest.is_empty() && !elem {
        return rt_id("MATLAB:TooManyInputs", "Too many input arguments.");
    }
    let (ny, nu) = m.size();
    let answer = match which {
        "ndims" => return Ok(vec![Value::num(2.0)]),
        "order" => return Ok(vec![Value::num(states(m).1 as f64)]),
        // A gain without a sample time counts as both.
        "isct" => m.ts() == 0.0,
        "isdt" => m.ts() != 0.0 || states(m).0,
        "isempty" => ny * nu == 0,
        "isproper" => return Ok(vec![Value::bool(m.is_proper()), Value::Object(o.clone())]),
        "issiso" => (ny, nu) == (1, 1),
        "isstatic" => states(m).0,
        "isreal" => m.is_real(),
        "isfinite" => m.is_finite(),
        _ => return rt(format!("Unrecognized method '{which}' for a model.")),
    };
    Ok(vec![Value::bool(answer)])
}

/// `size(G)` shows a sentence; with outputs it gives the numbers of outputs and inputs.
/// Whether a model is a gain, and its order. The roots next to a gain of 0 do not count.
fn states(m: &Model) -> (bool, usize) {
    match m {
        Model::Zpk(m) if m.k.iter().any(is_zero) => {
            let mut m = m.clone();
            for k in (0..m.k.len()).filter(|&k| is_zero(&m.k[k])).collect::<Vec<_>>() {
                m.z[k].clear();
                m.p[k].clear();
            }
            (m.is_static(), m.order())
        }
        m => (m.is_static(), m.order()),
    }
}

fn size(it: &mut Interpreter, m: &Model, rest: &[Value], nargout: usize) -> R<Vec<Value>> {
    let (ny, nu) = m.size();
    let dim = |k: usize| [ny, nu].get(k).copied().unwrap_or(1) as f64;
    match (rest, nargout) {
        ([], 0) => {
            let kind = match m {
                Model::Tf(_) => "Transfer function",
                Model::Zpk(_) => "Zero/pole/gain model",
                Model::Ss(m) => {
                    it.emit(OutputKind::Text(format!("State-space model with {ny} outputs, {nu} inputs, and {} states.\n", m.order())));
                    return Ok(Vec::new());
                }
            };
            it.emit(OutputKind::Text(format!("{kind} with {ny} outputs and {nu} inputs.\n")));
            Ok(Vec::new())
        }
        ([], 1) => Ok(vec![Value::Num(Matrix::row(vec![dim(0), dim(1)]))]),
        ([], n) => Ok((0..n).map(|k| Value::num(dim(k))).collect()),
        ([Value::Num(ks)], _) if ks.kind != Kind::Char && ks.data.iter().all(|&k| k >= 1.0 && k.fract() == 0.0) => {
            Ok(vec![Value::Num(Matrix::row(ks.data.iter().map(|&k| dim(k as usize - 1)).collect()))])
        }
        ([_], _) => rt_id("Control:ltiobject:size2", "The second input argument of the \"size\" command must be a positive integer."),
        _ => rt("Too many input arguments."),
    }
}

/// `get(G)` lists the properties, `s = get(G)` gives them as a structure and `get(G,name)` one of
/// them.
fn get(it: &mut Interpreter, o: &Object, rest: &[Value], nargout: usize) -> R<Vec<Value>> {
    let class = o.class.name.as_str();
    let values = || names(class).map(|p| (p, property_value(o, p)));
    match rest {
        [] if nargout == 0 => {
            // Four columns before the longest name.
            let width = names(class).map(|n| n.len()).max().unwrap_or(0) + 4;
            let lines: String = values().map(|(n, v)| format!("{n:>width$}: {}\n", listed(&v, it.format, false))).collect();
            it.emit(OutputKind::Text(lines + "\n"));
            Ok(Vec::new())
        }
        [] => {
            let mut s = StructArray::scalar();
            for (n, v) in values() {
                s.set(n, v);
            }
            Ok(vec![Value::Struct(s)])
        }
        [Value::Cell(c)] if c.data.iter().all(|name| name.is_text()) => {
            let of = |name: &Value| Ok(property_value(o, argument_property(class, &name.text()?)?));
            Ok(vec![Value::Cell(CellArray::new(c.rows(), c.cols(), c.data.iter().map(of).collect::<R<_>>()?))])
        }
        [name] if name.is_text() => Ok(vec![property_value(o, argument_property(class, &name.text()?)?)]),
        [_] => rt_id("Control:ltiobject:get1", "The second input argument of the \"get\" command must be a string or a string vector."),
        _ => rt("Too many input arguments."),
    }
}

/// The value of a property in the list `get(G)` shows.
fn listed(v: &Value, f: NumFormat, in_cell: bool) -> String {
    let text = match v {
        Value::Cell(c) if c.data.len() == 1 => return format!("{{{}}}", listed(&c.data[0], f, true)),
        Value::Cell(_) => format!("{{{}}}", summary(v, f)),
        Value::Struct(_) => format!("[{}]", summary(v, f)),
        Value::Str(s) if s.data.len() != 1 => format!("[{}]", summary(v, f)),
        // Only 0-by-0 is written [].
        Value::Num(m) if m.is_empty() && m.dims != [0, 0] && m.kind != Kind::Char => format!("[{} {}]", size_text(&m.dims), v.class_name()),
        Value::Num(m) if in_cell && m.is_scalar() && m.kind != Kind::Char => format!("[{}]", summary(v, f)),
        Value::Num(m) if m.numel() > 1 && m.kind != Kind::Char && !summary(v, f).starts_with('[') => format!("[{}]", summary(v, f)),
        _ => summary(v, f),
    };
    text.replace('\u{d7}', "x").replace("complex ", "")
}

/// `H = set(G,name,value,...)` gives the changed model; without an output, the variable itself is
/// changed.
fn set(it: &mut Interpreter, o: &Object, rest: &[Value], nargout: usize) -> R<Vec<Value>> {
    let variable = std::mem::take(&mut it.arg_names).into_iter().next().flatten();
    if rest.is_empty() {
        return errors::not_pairs();
    }
    let pairs: Vec<_> = named_values(&o.class.name, rest)?.into_iter().map(|(name, v)| (name, v.clone())).collect();
    let new = changed(o, &pairs)?;
    if nargout > 0 {
        return Ok(vec![new]);
    }
    let Some(variable) = variable else {
        return rt_id("Control:ltiobject:setLTI5", "The first input argument of the \"set\" command must be a named variable.");
    };
    // The caller of the class method that forwarded the call here.
    it.in_workspace("caller", |it| {
        it.set_var(&variable, new);
        Ok(())
    })?;
    Ok(Vec::new())
}

/// The object with some properties replaced.
pub(crate) fn changed(o: &Object, pairs: &[(&str, Value)]) -> R<Value> {
    let (data, others): (Vec<_>, Vec<_>) = pairs.iter().cloned().partition(|(name, _)| props(&o.class.name).contains(name));
    if data.is_empty() {
        return metadata::changed(o, Some(o), &others);
    }
    match model_value(&with_data(&model_from(o)?, &data)?) {
        Value::Object(new) => {
            // An identity matrix counts as no E in every operation, but it is still shown.
            if let (Some((_, e)), Some(at)) = (data.iter().rev().find(|(name, _)| *name == "E"), new.class.prop_index("E")) {
                new.props.borrow_mut()[at] = e.clone();
            }
            metadata::changed(&new, Some(o), &others)
        }
        _ => unreachable!("a model is an object"),
    }
}

/// The model with some of its data replaced. They are taken together, because the sample time and
/// the variable decide how the coefficients of a tf are read.
fn with_data(m: &Model, pairs: &[(&str, Value)]) -> R<Model> {
    let given = |p: &str| pairs.iter().rev().find(|(n, _)| *n == p).map(|(_, v)| v);
    let ts = given("Ts").map_or(Ok(m.ts()), sample_time)?;
    let new = |p: &str, old: &dyn Fn() -> Value| given(p).cloned().unwrap_or_else(old);
    let own = match m {
        Model::Tf(m) => m.variable,
        Model::Zpk(m) => m.variable,
        Model::Ss(m) => {
            pairs.iter().filter(|(name, _)| *name != "Ts").try_for_each(|(name, v)| check_matrix(name, v))?;
            let of = |p: &str, m: &Matrix| new(p, &|| Value::Num(m.clone()));
            let e = new("E", &|| m.e.clone().map_or_else(Value::empty, Value::Num));
            return Ok(Model::Ss(from_matrices(&of("A", &m.a), &of("B", &m.b), &of("C", &m.c), &of("D", &m.d), ts)?.with_e(&e)?));
        }
    };
    let variable = match given("Variable") {
        Some(v) => variable_named(v)?,
        None if own.is_continuous() == (ts == 0.0) => own,
        None => Variable::default_for(ts),
    };
    check_variable(variable, ts)?;
    Ok(match m {
        Model::Tf(m) => {
            // Only the constructor takes one vector for all the channels.
            if m.num.len() != 1 && ["Numerator", "Denominator"].into_iter().filter_map(given).any(|v| !matches!(v, Value::Cell(_))) {
                return errors::different_tables();
            }
            let (num, den) = (new("Numerator", &|| cell_of(m, &m.num)), new("Denominator", &|| cell_of(m, &m.den)));
            Model::Tf(from_coefficients(&num, &den, variable, ts)?)
        }
        Model::Zpk(m) => {
            for v in ["Z", "P"].into_iter().filter_map(given) {
                check_roots(v)?;
            }
            let (z, p, k) = (new("Z", &|| roots_cell(m, &m.z)), new("P", &|| roots_cell(m, &m.p)), new("K", &|| gains(m)));
            Model::Zpk(from_roots(&z, &p, &k, variable, ts)?)
        }
        Model::Ss(_) => unreachable!("changed above"),
    })
}
