//! Channels of a model with several inputs or outputs: reading them (`G(1,2)`), changing them
//! (`G(1,2) = H`, `G(:,2) = []`) and putting models together (`[G1 G2]`, `[G1; G2]`, `append` and
//! `blkdiag`).
//!
//! Reading and removing work on the properties of the object, and no root or polynomial is
//! computed. All the models put together are joined at once, instead of two at a time.

use super::class::{entries, is_model, is_ss, is_zpk, model_from, model_value, props, ss_value, to_value, zpk_value};
use super::construct::gain;
use super::convert::{ss_of, tf_of, zpk_of};
use super::descriptor::joined_e;
use super::errors;
use super::interconnect::{self, domain};
use super::metadata;
use super::model::{Model, Ss, Tf, Variable, Zpk, ONE, ZERO};
use super::ss_interconnect::{self, blocks};
use super::statespace::{at, built, used_states};
use super::zpk_interconnect;
use crate::class::Object;
use crate::error::{rt, rt_id, LangError};
use crate::indexing;
use crate::nd::{self, IndexArg};
use crate::value::*;
use std::cell::RefCell;
use std::rc::Rc;

/// The methods implemented here.
pub(crate) const METHODS: &[&str] = &["append", "blkdiag"];

type R<T> = Result<T, LangError>;

/// `append(G1,G2,...)` and `blkdiag(G1,G2,...)`: each model with its own inputs and outputs.
pub(crate) fn method(a: &[Value]) -> R<Vec<Value>> {
    if a.is_empty() {
        return errors::too_few_inputs();
    }
    Ok(vec![together(a, Layout::Diagonal)?])
}

// ---- reading -------------------------------------------------------------------------------

/// The numbers of outputs and inputs, for `end` in a subscript.
pub fn size(o: &Object) -> Vec<usize> {
    // Each of these properties has one entry per channel.
    let table = match o.class.name.as_str() {
        "zpk" => "K",
        "ss" => "D",
        _ => "Numerator",
    };
    // `Object::get` would copy the whole table.
    o.class.prop_index(table).map_or(vec![0, 0], |at| o.props.borrow()[at].dims())
}

/// Whether a subscript is 1, or a colon.
fn is_first(k: &IndexArg) -> bool {
    matches!(k, IndexArg::All) || matches!(k, IndexArg::List { ix, .. } if ix == &[0])
}

/// The side that the only subscript of a model goes through, the outputs (0) or the inputs (1),
/// when the other side has one channel.
fn only_side(size: &[usize]) -> R<usize> {
    match size {
        [_, ..=1] => Ok(0),
        [..=1, _] => Ok(1),
        _ => rt_id("Control:ltiobject:subsref4", "Use two or more subscripts to index into MIMO models or model arrays, as in the \"sys(2,1)\" command."),
    }
}

/// The outputs and the inputs that the subscripts of a model stand for.
fn subscripts(o: &Object, idx: &[IndexArg]) -> R<[IndexArg; 2]> {
    match idx {
        [k] => Ok(match only_side(&size(o))? {
            0 => [k.clone(), IndexArg::scalar(0)],
            _ => [IndexArg::scalar(0), k.clone()],
        }),
        [i, j, rest @ ..] if rest.iter().all(is_first) => Ok([i.clone(), j.clone()]),
        _ => rt("Arrays of models are not supported yet."),
    }
}

/// The object with each property that depends on the channels changed by `f(value, subscripts)`.
fn each_table(o: &Object, [outputs, inputs]: &[IndexArg; 2], f: impl Fn(&Value, &[IndexArg]) -> R<Value>) -> R<Value> {
    let values = o.props.borrow();
    let changed = props(&o.class.name).iter().zip(values.iter()).map(|(name, v)| match *name {
        "Numerator" | "Denominator" | "Z" | "P" | "K" | "D" => f(v, &[outputs.clone(), inputs.clone()]),
        "B" => f(v, &[IndexArg::All, inputs.clone()]),
        "C" => f(v, &[outputs.clone(), IndexArg::All]),
        _ => Ok(v.clone()),
    });
    Ok(Value::Object(Object { class: o.class.clone(), props: Rc::new(RefCell::new(changed.collect::<R<_>>()?)) }))
}

/// Whether a subscript is a colon.
fn is_colon(v: &Value) -> bool {
    matches!(v, Value::Num(m) if m.kind == Kind::Char && m.to_string_lossy() == ":")
}

/// The outputs (`side` 0) or the inputs (1) that a subscript names: one text, several strings, or a
/// cell array of text. `None` when the subscript is not made of names.
fn named_channels(o: &Object, side: usize, v: &Value) -> R<Option<IndexArg>> {
    let names: Vec<String> = match v {
        Value::Str(s) => s.data.iter().map(|t| t.clone().unwrap_or_default()).collect(),
        Value::Cell(c) => {
            let name = |t: &Value| match t {
                Value::Num(m) if m.is_scalar() && m.kind != Kind::Char => Ok(m.data[0].to_string()),
                t => t.text(),
            };
            c.data.iter().map(name).collect::<R<_>>()?
        }
        v if v.is_text() && !is_colon(v) => vec![v.text()?],
        _ => return Ok(None),
    };
    if names.is_empty() {
        return rt_id("Control:ltiobject:subsref6", "Specify channel or group names as character vectors, for example, \"sys({'y','z'},'group1')\".");
    }
    let mut ix = Vec::new();
    for name in &names {
        match (side < 2).then(|| metadata::channels_named(o, side, name)).flatten() {
            Some(at) => ix.extend(at),
            None => return rt_id("Control:ltiobject:subsref7", format!("The name \"{name}\" does not match any channel or group.")),
        }
    }
    Ok(Some(IndexArg::List { dims: vec![1, ix.len()], ix, from_mask: false }))
}

/// The subscripts of `G(outputs,inputs) = rhs` as the user wrote them. Numbers may be those of new
/// channels, but a name must be that of a channel or of a group.
pub fn assigned_subscripts(o: &Object, given: &[Value]) -> R<Vec<IndexArg>> {
    let side = if given.len() == 1 && !is_colon(&given[0]) { only_side(&size(o))? } else { 0 };
    let one = |(k, v)| match named_channels(o, side + k, v)? {
        Some(at) => Ok(at),
        None => indexing::to_index_arg(v),
    };
    given.iter().enumerate().map(one).collect()
}

/// `G(:)` can only be read or removed when the model has one channel.
fn check_all(size: &[usize]) -> R<()> {
    if size.iter().any(|&n| n > 1) {
        return rt_id("Control:ltiobject:subsref5", "Use two or more subscripts to select or delete all elements, as in the \"sys(:,:)\" command.");
    }
    Ok(())
}

/// `G(outputs,inputs)` with the subscripts as the user wrote them: numbers, or the names of
/// channels or of groups of them.
pub fn read(o: &Object, given: &[Value]) -> R<Value> {
    let size = size(o);
    if given.len() == 1 && is_colon(&given[0]) {
        check_all(&size)?;
    }
    let side = if given.len() == 1 { only_side(&size)? } else { 0 };
    let one = |(k, v): (usize, &Value)| match v {
        Value::Num(m) if m.kind != Kind::Char => {
            let outside = |x: f64| x < 1.0 || x > size.get(side + k).map_or(1.0, |&n| n as f64);
            if m.kind != Kind::Logical && m.data.iter().any(|&x| outside(x)) {
                // One subscript goes through the outputs and then through the inputs.
                return out_of_range(if given.len() == 1 && size[0] <= 1 { 1 } else { k });
            }
            if m.data.iter().any(|x| x.fract() != 0.0) {
                return rt(format!("Index in position {} is invalid. Array indices must be positive integers or logical values.", k + 1));
            }
            indexing::to_index_arg(v)
        }
        v => match named_channels(o, side + k, v)? {
            Some(at) => Ok(at),
            None => indexing::to_index_arg(v),
        },
    };
    index(o, &given.iter().enumerate().map(one).collect::<R<Vec<_>>>()?)
}

fn out_of_range<T>(k: usize) -> R<T> {
    rt_id("Control:ltiobject:subsref2", format!("Subscript no. {} is out of range.", k + 1))
}

/// `G(outputs,inputs)`. An ss keeps all its states.
pub fn index(o: &Object, idx: &[IndexArg]) -> R<Value> {
    if idx.is_empty() {
        return Ok(Value::Object(o.clone()));
    }
    let at = subscripts(o, idx)?;
    Ok(metadata::selected(o, each_table(o, &at, indexing::index)?, &at))
}

// ---- changing ------------------------------------------------------------------------------

/// Whether `base(...) = rhs` changes the channels of a model, or starts one from nothing.
pub fn assigns_channels(base: Option<&Value>, rhs: &Value) -> bool {
    let is_model = |v: &Value| matches!(v, Value::Object(o) if is_model(o));
    match base {
        None => is_model(rhs),
        // An error, also for `[]`: a numeric array does not become a model.
        Some(Value::Num(_)) => is_model(rhs),
        Some(v) => is_model(v),
    }
}

/// `G(outputs,inputs) = rhs`, when `assigns_channels` holds. The model keeps its class, and grows
/// with channels of zeros. `[]` removes whole outputs or whole inputs.
pub fn assign(base: Option<Value>, idx: &[IndexArg], rhs: &Value) -> R<Value> {
    let base = match (base, rhs) {
        (Some(Value::Object(o)), _) => o,
        (Some(v), _) => return rt(format!("Unable to perform assignment because value of type '{}' is not convertible to '{}'.", rhs.class_name(), v.class_name())),
        (None, Value::Object(o)) => match index(o, &[no_channel(), no_channel()])? {
            Value::Object(o) => o,
            _ => unreachable!("a part of a model is a model"),
        },
        _ => return rt("Only a model or a numeric matrix can be assigned to the channels of a model."),
    };
    if indexing::is_delete_rhs(rhs) && matches!(idx, [IndexArg::All]) {
        check_all(&size(&base))?;
    }
    if matches!(idx, [IndexArg::List { ix, .. }] if ix.is_empty()) && !indexing::is_delete_rhs(rhs) {
        return rt_id("Control:ltiobject:subsref4", "Use two or more subscripts to index into MIMO models or model arrays, as in the \"sys(2,1)\" command.");
    }
    let mut to = subscripts(&base, idx)?;
    if indexing::is_delete_rhs(rhs) {
        if idx.len() == 1 {
            to[1 - only_side(&size(&base))?] = IndexArg::All;
        }
        return removed(&base, &to);
    }
    if idx.len() == 1 && !is_first(&to[0]) && size(&base).iter().all(|&n| n <= 1) {
        return rt("Arrays of models are not supported yet.");
    }
    let (new, unit) = match rhs {
        Value::Object(o) if is_model(o) => (model_from(o)?, metadata::unit_of(&[&base, o])?),
        Value::Num(k) if k.kind != Kind::Char => (Model::Tf(gain(k)?), metadata::unit_of(&[&base])?),
        v => return rt_id("Control:ltiobject:subsasgn3", format!("Cannot assign a model of class \"{}\" into a model of class \"{}\".", v.class_name(), base.class.name)),
    };
    let (new, states) = match model_from(&base)? {
        Model::Tf(m) => (Model::Tf(tf_assigned(m, &to, tf_of(new)?)?), Vec::new()),
        Model::Zpk(m) => (Model::Zpk(zpk_assigned(m, &to, zpk_of(new)?)?), Vec::new()),
        Model::Ss(m) => {
            let (m, states) = ss_assigned(&m, &to, &ss_of(new)?)?;
            (Model::Ss(m), states)
        }
    };
    metadata::assigned(&base, rhs, &to, model_value(&new), &states, &unit)
}

/// The subscript `[]`.
fn no_channel() -> IndexArg {
    IndexArg::List { ix: Vec::new(), dims: vec![0, 0], from_mask: false }
}

fn removed(o: &Object, from: &[IndexArg; 2]) -> R<Value> {
    let [outputs, inputs] = from;
    if !matches!(outputs, IndexArg::All) && !matches!(inputs, IndexArg::All) {
        return rt_id("Control:ltiobject:subsasgn1", "A null assignment can have only one noncolon index.");
    }
    let size = size(o);
    if from.iter().zip(&size).any(|(k, &n)| matches!(k, IndexArg::List { ix, .. } if ix.iter().any(|&i| i >= n))) {
        return rt_id("Control:ltiobject:subsasgn2", "Index is out of range for deletion.");
    }
    if matches!((outputs, inputs), (IndexArg::All, IndexArg::All)) {
        return index(o, &[no_channel(), IndexArg::All]);
    }
    // All the inputs, or all the outputs: the others stay.
    let is_all = |k: &IndexArg, n: usize| {
        let at = k.positions(n);
        n > 0 && (0..n).all(|p| at.contains(&p))
    };
    if matches!(outputs, IndexArg::All) && is_all(inputs, size[1]) {
        return index(o, &[IndexArg::All, no_channel()]);
    }
    if matches!(inputs, IndexArg::All) && is_all(outputs, size[0]) {
        return index(o, &[no_channel(), IndexArg::All]);
    }
    // The table that does not depend on what is removed has a colon in both places.
    let is_whole = |idx: &[IndexArg]| idx.iter().all(|k| matches!(k, IndexArg::All));
    let new = each_table(o, from, |v, idx| if is_whole(idx) { Ok(v.clone()) } else { indexing::assign(Some(v.clone()), idx, Value::empty()) })?;
    Ok(metadata::without(o, new, from))
}

/// Writes the entries of one table over those of another one, which may grow.
fn place<T: Clone>(table: &mut Vec<T>, (ny, nu): (usize, usize), to: &[IndexArg; 2], new: Vec<T>, (y, u): (usize, usize), fill: T) -> R<(usize, usize)> {
    let mut dims = vec![ny, nu];
    let wrong_size = |e: LangError| if e.message.contains("size of the right side") { e.with_id("MATLAB:subsassigndimmismatch") } else { e };
    nd::assign(&mut dims, table, to, &[y, u], new, fill).map_err(wrong_size)?;
    Ok((dims[0], dims[1]))
}

fn tf_assigned(mut m: Tf, to: &[IndexArg; 2], new: Tf) -> R<Tf> {
    let (size, from) = ((m.ny, m.nu), (new.ny, new.nu));
    (m.variable, m.ts) = domain(m.setting(), new.setting())?;
    place(&mut m.num, size, to, new.num, from, vec![ZERO])?;
    (m.ny, m.nu) = place(&mut m.den, size, to, new.den, from, vec![ONE])?;
    Ok(m)
}

fn zpk_assigned(mut m: Zpk, to: &[IndexArg; 2], new: Zpk) -> R<Zpk> {
    let (size, from) = ((m.ny, m.nu), (new.ny, new.nu));
    (m.variable, m.ts) = domain(m.setting(), new.setting())?;
    place(&mut m.z, size, to, new.z, from, Vec::new())?;
    place(&mut m.p, size, to, new.p, from, Vec::new())?;
    (m.ny, m.nu) = place(&mut m.k, size, to, new.k, from, ZERO)?;
    Ok(m)
}

/// The states of `new` follow those of `m`. The channels of `m` that stay are the sum of two parts:
/// whole outputs, and the assigned outputs from the other inputs, or the same with inputs and
/// outputs exchanged when that takes fewer states. Each part has its own copy of the states that
/// its channels use, as in MATLAB. Also gives the state of `m` that each of these is.
fn ss_assigned(m: &Ss, to: &[IndexArg; 2], new: &Ss) -> R<(Ss, Vec<usize>)> {
    let (size, from) = ((m.d.rows(), m.d.cols()), (new.d.rows(), new.d.cols()));
    let ts = ss_domain([m, new].into_iter())?;
    let mut d = entries(&m.d);
    let (ny, nu) = place(&mut d, size, to, entries(&new.d), from, ZERO)?;
    let [outputs, inputs] = [to[0].positions(ny), to[1].positions(nu)];
    // `place` has seen that there are as many channels.
    if from != (1, 1) && from.0 != outputs.len() {
        return rt_id("Control:ltiobject:subsasgn5", "In the assignment sys(I,J) = RHS, the number of elements in I and the number of outputs in RHS must be the same.");
    }
    // The output or the input of `new` that takes each place. A single one takes all of them.
    let taker = |at: &[usize], count: usize, own: usize| -> Vec<Option<usize>> {
        (0..count).map(|k| at.iter().rposition(|&p| p == k).map(|p| if own == 1 { 0 } else { p })).collect()
    };
    let (rows, cols) = (taker(&outputs, ny, from.0), taker(&inputs, nu, from.1));
    let marks = |v: &[Option<usize>], assigned: bool| v.iter().map(|k| k.is_some() == assigned).collect::<Vec<_>>();
    let [(new_rows, old_rows), (new_cols, old_cols)] = [&rows, &cols].map(|v| (marks(v, true), marks(v, false)));
    let (all_rows, all_cols) = (vec![true; ny], vec![true; nu]);
    let splits = [[(old_rows.clone(), all_cols), (new_rows, old_cols.clone())], [(all_rows, old_cols), (old_rows, new_cols)]];
    // Each state with the number of its part.
    let used = |parts: [(Vec<bool>, Vec<bool>); 2]| {
        let of = |k: usize| used_states(m, &parts[k].0, &parts[k].1).into_iter().map(move |s| (k, s));
        let states: Vec<(usize, usize)> = of(0).chain(of(1)).collect();
        (parts, states)
    };
    let (parts, states) = splits.into_iter().map(used).min_by_key(|(_, s)| s.len()).expect("there is a split");
    let (kept, n) = (states.len(), states.len() + new.order());
    let square = |old: &Matrix, new: &Matrix| {
        built(n, n, |i, j| match (states.get(i), states.get(j)) {
            (Some(p), Some(q)) if p.0 == q.0 => at(old, p.1, q.1),
            (None, None) => at(new, i - kept, j - kept),
            _ => ZERO,
        })
    };
    let a = square(&m.a, &new.a);
    let own_e = |m: &Ss| m.e.clone().unwrap_or_else(|| ss_interconnect::identity(m.order()));
    let e = (m.e.is_some() || new.e.is_some()).then(|| square(&own_e(m), &own_e(new)));
    let b = built(n, nu, |i, j| match states.get(i) {
        Some(&(part, s)) => if j < size.1 && parts[part].1[j] { at(&m.b, s, j) } else { ZERO },
        None => cols[j].map_or(ZERO, |c| at(&new.b, i - kept, c)),
    });
    let c = built(ny, n, |i, j| match states.get(j) {
        Some(&(part, s)) => if i < size.0 && parts[part].0[i] { at(&m.c, i, s) } else { ZERO },
        None => rows[i].map_or(ZERO, |r| at(&new.c, r, j - kept)),
    });
    Ok((Ss { a, b, c, d: built(ny, nu, |i, j| d[i + j * ny]), e, ts }, states.into_iter().map(|(_, s)| s).collect()))
}

// ---- putting models together ----------------------------------------------------------------

/// Where each model goes.
#[derive(Clone, Copy, PartialEq)]
enum Layout {
    /// One above the other, with the same inputs.
    Column,
    /// Side by side, with the same outputs.
    Row,
    /// With inputs and outputs of its own.
    Diagonal,
}

/// Whether a concatenation of these values gives a model.
pub fn any_model(items: &[Value]) -> bool {
    items.iter().any(|v| matches!(v, Value::Object(o) if is_model(o)))
}

/// `[G1 G2 ...]` (`dim` 1) or `[G1; G2; ...]` (`dim` 0).
pub fn concat(items: &[Value], dim: usize) -> R<Value> {
    if let Some(cell) = items.iter().find(|v| matches!(v, Value::Cell(_))) {
        return errors::wrong_operand(cell);
    }
    match dim {
        0 => together(items, Layout::Column),
        1 => together(items, Layout::Row),
        _ => rt("Arrays of models are not supported yet."),
    }
}

/// One model with all these. A numeric matrix is a static gain. The result is an ss if one of the
/// models is, and otherwise a zpk if one of them is.
fn together(items: &[Value], layout: Layout) -> R<Value> {
    let any = |is: fn(&Object) -> bool| items.iter().any(|v| matches!(v, Value::Object(o) if is(o)));
    let new = if any(is_ss) {
        ss_value(&ss_joined(&operands(items, ss_interconnect::operand)?, layout)?)
    } else if any(is_zpk) {
        zpk_value(&zpk_joined(operands(items, zpk_interconnect::operand)?, layout)?)
    } else {
        to_value(&tf_joined(operands(items, interconnect::operand)?, layout)?)
    };
    metadata::together(items, new, [layout != Layout::Row, layout != Layout::Column])
}

fn operands<T>(items: &[Value], operand: fn(&Value) -> R<T>) -> R<Vec<T>> {
    items.iter().map(operand).collect()
}

/// The size of the models together. Like `[]`, a model without inputs and outputs fits anywhere.
fn joined_size(sizes: &[(usize, usize)], layout: Layout) -> R<(usize, usize)> {
    let sizes: Vec<_> = sizes.iter().copied().filter(|s| *s != (0, 0)).collect();
    let (ny, nu) = sizes.first().copied().unwrap_or((0, 0));
    if layout == Layout::Column && sizes.iter().any(|s| s.1 != nu) {
        return rt_id("Control:combination:vertcat1", "In \"[M1;M2]\", M1 and M2 must have the same number of inputs/columns.");
    }
    if layout == Layout::Row && sizes.iter().any(|s| s.0 != ny) {
        return rt_id("Control:combination:horzcat1", "In \"[M1,M2]\", M1 and M2 must have the same number of outputs/rows.");
    }
    let (all_ny, all_nu) = sizes.iter().fold((0, 0), |(y, u), s| (y + s.0, u + s.1));
    Ok((if layout == Layout::Row { ny } else { all_ny }, if layout == Layout::Column { nu } else { all_nu }))
}

/// The variable and the sample time of the models together, from those of each one and whether it
/// is static.
fn joined_domain(mut settings: impl Iterator<Item = (Variable, f64, bool)>) -> R<(Variable, f64)> {
    let first = settings.next().unwrap_or((Variable::S, 0.0, true));
    let (variable, ts, _) = settings.try_fold(first, |all, one| domain(all, one).map(|(v, ts)| (v, ts, all.2 && one.2)))?;
    Ok((variable, ts))
}

/// One table, by columns, from those of the models, given with their sizes. `(ny, nu)` is the size
/// of the result, and `fill` the entry outside the models of a diagonal.
fn joined<T: Clone>(tables: Vec<Vec<T>>, sizes: &[(usize, usize)], (ny, nu): (usize, usize), layout: Layout, fill: T) -> Vec<T> {
    if layout == Layout::Row {
        return tables.into_iter().flatten().collect();
    }
    let mut out = Vec::with_capacity(ny * nu);
    let mut tables: Vec<_> = tables.into_iter().map(Vec::into_iter).collect();
    if layout == Layout::Column {
        for _ in 0..nu {
            for (t, size) in tables.iter_mut().zip(sizes) {
                out.extend(t.by_ref().take(size.0));
            }
        }
        return out;
    }
    let mut above = 0;
    for (t, size) in tables.iter_mut().zip(sizes) {
        for _ in 0..size.1 {
            out.extend(std::iter::repeat(&fill).take(above).cloned());
            out.extend(t.by_ref().take(size.0));
            out.extend(std::iter::repeat(&fill).take(ny - above - size.0).cloned());
        }
        above += size.0;
    }
    out
}

fn tf_joined(models: Vec<Tf>, layout: Layout) -> R<Tf> {
    let sizes: Vec<_> = models.iter().map(|m| (m.ny, m.nu)).collect();
    let (ny, nu) = joined_size(&sizes, layout)?;
    let (variable, ts) = joined_domain(models.iter().map(|m| m.setting()))?;
    let (num, den) = models.into_iter().map(|m| (m.num, m.den)).unzip();
    Ok(Tf { ny, nu, num: joined(num, &sizes, (ny, nu), layout, vec![ZERO]), den: joined(den, &sizes, (ny, nu), layout, vec![ONE]), variable, ts })
}

fn zpk_joined(mut models: Vec<Zpk>, layout: Layout) -> R<Zpk> {
    let sizes: Vec<_> = models.iter().map(|m| (m.ny, m.nu)).collect();
    let (ny, nu) = joined_size(&sizes, layout)?;
    let (variable, ts) = joined_domain(models.iter().map(|m| m.setting()))?;
    let k = joined(models.iter_mut().map(|m| std::mem::take(&mut m.k)).collect(), &sizes, (ny, nu), layout, ZERO);
    let (z, p) = models.into_iter().map(|m| (m.z, m.p)).unzip();
    Ok(Zpk { ny, nu, z: joined(z, &sizes, (ny, nu), layout, Vec::new()), p: joined(p, &sizes, (ny, nu), layout, Vec::new()), k, variable, ts })
}

/// The sample time of state-space models together.
fn ss_domain<'a>(models: impl Iterator<Item = &'a Ss>) -> R<f64> {
    Ok(joined_domain(models.map(|m| (Variable::default_for(m.ts), m.ts, m.order() == 0)))?.1)
}

/// The states of the models follow each other.
fn ss_joined(models: &[Ss], layout: Layout) -> R<Ss> {
    let sizes: Vec<_> = models.iter().map(|m| (m.d.rows(), m.d.cols())).collect();
    let (ny, nu) = joined_size(&sizes, layout)?;
    let ts = ss_domain(models.iter())?;
    let (mut a, mut b, mut c, mut d) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    // The first state, output and input of each model.
    let (mut n, mut row, mut col) = (0, 0, 0);
    for m in models {
        a.push((n, n, &m.a));
        b.push((n, col, &m.b));
        c.push((row, n, &m.c));
        d.push((row, col, &m.d));
        n += m.order();
        if layout != Layout::Row {
            row += m.d.rows();
        }
        if layout != Layout::Column {
            col += m.d.cols();
        }
    }
    let e = joined_e(&models.iter().collect::<Vec<_>>());
    Ok(Ss { a: blocks(n, n, &a), b: blocks(n, nu, &b), c: blocks(ny, n, &c), d: blocks(ny, nu, &d), e, ts })
}
