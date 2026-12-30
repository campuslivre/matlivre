//! Creating models: `tf`, `zpk` and `ss`.

use super::access::{changed, inherited, named_values};
use super::class::{channels, entries, is_model, model_from, ss_value, to_value, zpk_value};
use super::convert::{ss_of, tf_of, to_zpk, zpk_of};
use super::errors;
use super::metadata;
use super::model::{Ss, Tf, Variable, Zpk, ONE, ZERO};
use super::ss_interconnect::identity;
use super::statespace::is_finite;
use crate::builtins::{one, Ret};
use crate::cplx::C;
use crate::error::{rt, rt_id, LangError};
use crate::interp::Interpreter;
use crate::value::*;

type R<T> = Result<T, LangError>;

pub const NAMES: &[&str] = &["tf", "zpk", "ss"];

pub fn call(it: &mut Interpreter, name: &str, a: &[Value], nargout: usize) -> Ret {
    if nargout > 1 {
        return rt("Too many output arguments.");
    }
    // A gain, or a conversion, with complex numbers gives no warning.
    let is_new = a.len() > 1 && !matches!(a.first(), Some(Value::Object(_)));
    let mut others = Vec::new();
    let new = match name {
        "zpk" => {
            let m = zpk(a, &mut others)?;
            if is_new && !m.is_real() {
                it.raise_warning("This zpk model has a complex gain or some complex zeros or poles that do not come in conjugate pairs.".into(), "Control:ltiobject:ZPKComplex".into())?;
            }
            zpk_value(&m)
        }
        "ss" => ss_value(&ss(a, &mut others)?),
        _ => {
            let m = tf(a, &mut others)?;
            if is_new && !m.is_real() {
                it.raise_warning("The numerator or denominator of this transfer function has complex-valued coefficients.".into(), "Control:ltiobject:TFComplex".into())?;
            }
            to_value(&m)
        }
    };
    one(match (a.first(), &new) {
        (Some(Value::Object(from)), _) => metadata::kept(from, new),
        (_, Value::Object(o)) if !others.is_empty() => changed(o, &others)?,
        _ => new,
    })
}

/// The options that are not data of the model.
type Others = Vec<(&'static str, Value)>;

/// `tf(num,den)`, `tf(num,den,Ts)`, `tf(gain)`, `tf(sys)`, `tf('s')`, `tf('z',Ts)` and `tf`. The
/// options 'Ts', 'Variable' and the other properties may follow the coefficients.
fn tf(a: &[Value], others: &mut Others) -> R<Tf> {
    match a {
        [] => gain(&Matrix::empty()),
        [first, rest @ ..] if first.is_text() => variable_model("tf", &first.text()?, rest),
        // MATLAB ignores a number after the model.
        [Value::Object(o)] | [Value::Object(o), Value::Num(Matrix { kind: Kind::Double, .. })] if is_model(o) => tf_of(model_from(o)?),
        [Value::Num(k)] => gain(k),
        [_] => rt("The input of tf must be a numeric matrix, a model or the name of a variable."),
        [num, den, rest @ ..] => {
            let (variable, ts) = options("tf", rest, others)?;
            from_coefficients(num, den, variable, ts)
        }
    }
}

/// `zpk(z,p,k)`, `zpk(z,p,k,Ts)`, `zpk(gain)`, `zpk(sys)`, `zpk('s')`, `zpk('z',Ts)` and `zpk`,
/// with the options of `tf`.
fn zpk(a: &[Value], others: &mut Others) -> R<Zpk> {
    match a {
        [] => to_zpk(&gain(&Matrix::empty())?),
        [first, rest @ ..] if first.is_text() => to_zpk(&variable_model("zpk", &first.text()?, rest)?),
        [Value::Object(o)] if is_model(o) => zpk_of(model_from(o)?),
        [Value::Num(k)] => to_zpk(&gain(k)?),
        [_] => rt("The input of zpk must be a numeric matrix, a model or the name of a variable."),
        [Value::Object(o), second] if is_model(o) && !second.is_text() => errors::not_pairs(),
        [_, _] => invalid_syntax("zpk"),
        [_, _, k, ..] if !matches!(k, Value::Num(m) if m.kind != Kind::Char) => invalid_syntax("zpk"),
        [z, p, k, rest @ ..] => {
            let (variable, ts) = options("zpk", rest, others)?;
            check_roots(z)?;
            check_roots(p)?;
            from_roots(z, p, k, variable, ts)
        }
    }
}

fn invalid_syntax<T>(command: &str) -> R<T> {
    rt_id("Control:general:InvalidSyntaxForCommand", format!("Invalid syntax for the \"{command}\" command. Type \"help {command}\" for more information."))
}

fn wrong_roots<T>() -> R<T> {
    rt_id(
        "Control:ltiobject:zpkProperties2",
        "The values of the \"Z\" and \"P\" properties must be vectors or cell arrays of vectors containing numeric data without Inf or NaN.",
    )
}

/// Refuses zeros or poles, given by the user, that are not finite.
pub(crate) fn check_roots(v: &Value) -> R<()> {
    let all_finite = |v: &Value| !matches!(v, Value::Num(m) if m.data.iter().chain(m.im.iter().flatten()).any(|x| !x.is_finite()));
    let ok = match v {
        Value::Cell(c) => c.data.iter().all(all_finite),
        v => all_finite(v),
    };
    if ok { Ok(()) } else { wrong_roots() }
}

/// The model with these zeros, poles and gains. A vector next to a cell array, or a scalar gain,
/// stands for every channel.
pub(crate) fn from_roots(z: &Value, p: &Value, k: &Value, variable: Variable, ts: f64) -> R<Zpk> {
    let Value::Num(gains) = k else {
        return rt("The gain of a zpk model must be a numeric matrix.");
    };
    if !gains.is_2d() || gains.kind == Kind::Char {
        return rt("The gain of a zpk model must be a numeric matrix.");
    }
    let ((z_size, z), (p_size, p)) = (root_lists(z)?, root_lists(p)?);
    let k_size = (!gains.is_scalar()).then(|| (gains.rows(), gains.cols()));
    let mut sizes = [z_size, p_size, k_size].into_iter().flatten();
    let (ny, nu) = sizes.next().unwrap_or((1, 1));
    // One gain does not stand for no channels.
    if sizes.any(|s| s != (ny, nu)) || (ny * nu == 0 && gains.is_scalar()) {
        return rt_id("Control:ltiobject:zpkProperties4", "The values of the \"Z\", \"P\" and \"K\" properties must have compatible sizes.");
    }
    let n = ny * nu;
    Ok(Zpk { ny, nu, z: for_each(z, n), p: for_each(p, n), k: for_each(entries(gains), n), variable, ts })
}

/// `ss(A,B,C,D)`, `ss(A,B,C,D,Ts)`, `ss(D)`, `ss(sys)` and `ss`, with the options 'Ts' and the other properties.
fn ss(a: &[Value], others: &mut Others) -> R<Ss> {
    let none = Value::empty();
    match a {
        [] => from_matrices(&none, &none, &none, &none, 0.0),
        [Value::Object(o)] if is_model(o) => ss_of(model_from(o)?),
        [Value::Object(o), second, ..] if is_model(o) && !second.is_text() => {
            rt_id("Control:transformation:InvalidConversionSyntax", "Invalid syntax for conversion to \"ss\". Type \"help DynamicSystem/ss\" for valid syntax.")
        }
        [Value::Object(o), ..] if is_model(o) => rt("The options of the conversion to ss are not supported yet."),
        [d @ Value::Num(_)] if is_finite_matrix(d) => from_matrices(&none, &none, &none, d, 0.0),
        [_] => errors::wrong_matrix("D"),
        // A gain with properties.
        [d @ Value::Num(_), rest @ ..] if !d.is_text() && rest[0].is_text() => {
            let (_, ts) = options("ss", rest, others)?;
            check_matrix("D", d)?;
            from_matrices(&none, &none, &none, d, ts)
        }
        [_, _] | [_, _, _] => invalid_syntax("ss"),
        [first, ..] if first.is_text() => invalid_syntax("ss"),
        [a, b, c, d, rest @ ..] => {
            let (_, ts) = options("ss", rest, others)?;
            [("A", a), ("B", b), ("C", c), ("D", d)].into_iter().try_for_each(|(name, v)| check_matrix(name, v))?;
            from_matrices(a, b, c, d, ts)
        }
    }
}

/// The state-space model with these matrices. A `d` of 0 stands for a matrix of zeros, and without
/// states B and C may be empty in any way. An empty B or C next to an A means no inputs or outputs.
pub(crate) fn from_matrices(a: &Value, b: &Value, c: &Value, d: &Value, ts: f64) -> R<Ss> {
    let (a, mut b, mut c, mut d) = (matrix(a)?, matrix(b)?, matrix(c)?, matrix(d)?);
    let n = a.rows();
    if a.cols() != n {
        return rt_id("Controllib:general:ssProperties4", "The \"A\" matrix must be square.");
    }
    if n == 0 && b.is_empty() && c.is_empty() {
        let (ny, nu) = (c.rows().max(d.rows()), b.cols().max(d.cols()));
        (b, c) = (Matrix::zeros(0, nu), Matrix::zeros(ny, 0));
    } else if n > 0 {
        if b.numel() == 0 && b.cols() == 0 {
            b = Matrix::zeros(n, 0);
        }
        if c.numel() == 0 && c.rows() == 0 {
            c = Matrix::zeros(0, n);
        }
    }
    if b.rows() != n {
        return different_rows("A", "B");
    }
    if c.cols() != n {
        return different_columns("A", "C");
    }
    let (ny, nu) = (c.rows(), b.cols());
    if (d.rows(), d.cols()) != (ny, nu) && (d.is_empty() || (d.is_scalar() && d.data[0] == 0.0 && d.im_at(0) == 0.0)) {
        d = Matrix::zeros(ny, nu);
    }
    if d.cols() != nu {
        return different_columns("B", "D");
    }
    if d.rows() != ny {
        return different_rows("C", "D");
    }
    Ok(Ss { a, b, c, d, e: None, ts })
}

fn different_rows<T>(one: &str, other: &str) -> R<T> {
    rt_id("Controllib:general:ssProperties1", format!("The \"{one}\" and \"{other}\" matrices must have the same number of rows."))
}

fn different_columns<T>(one: &str, other: &str) -> R<T> {
    rt_id("Controllib:general:ssProperties2", format!("The \"{one}\" and \"{other}\" matrices must have the same number of columns."))
}

fn is_finite_matrix(v: &Value) -> bool {
    matches!(v, Value::Num(m) if m.kind != Kind::Char && m.is_2d() && is_finite(m))
}

/// Refuses a matrix, given by the user, that is not of finite numbers.
pub(crate) fn check_matrix(name: &str, v: &Value) -> R<()> {
    if is_finite_matrix(v) { Ok(()) } else { errors::wrong_matrix(name) }
}

/// A matrix of a state-space model.
fn matrix(v: &Value) -> R<Matrix> {
    match v {
        Value::Num(m) if m.kind != Kind::Char && m.is_2d() => {
            let mut m = m.clone().cast_to(Kind::Double);
            m.sparse = false;
            Ok(m)
        }
        _ => rt("The A, B, C, D and E matrices must be numeric matrices."),
    }
}

impl Ss {
    /// The model with this E, where `[]` stands for the identity matrix.
    pub(crate) fn with_e(mut self, e: &Value) -> R<Ss> {
        let (e, n) = (matrix(e)?, self.order());
        if e.rows() != e.cols() {
            return rt_id("Controllib:general:ssProperties4", "The \"E\" matrix must be square.");
        }
        if !e.is_empty() && e.rows() != n {
            return rt("The A and E matrices must have the same size.");
        }
        self.e = (!e.is_empty() && e != identity(n)).then_some(e);
        Ok(self)
    }
}

fn for_each<T: Clone>(v: Vec<T>, channels: usize) -> Vec<T> {
    if v.len() == channels { v } else { vec![v[0].clone(); channels] }
}

/// The size and the vectors of a cell array, or one vector without a size of its own.
fn root_lists(v: &Value) -> R<(Option<(usize, usize)>, Vec<Vec<C>>)> {
    match v {
        Value::Cell(c) if c.dims.len() == 2 => Ok((Some((c.rows(), c.cols())), c.data.iter().map(roots_in).collect::<R<_>>()?)),
        Value::Cell(_) => rt("Arrays of models are not supported yet."),
        v => Ok((None, vec![roots_in(v)?])),
    }
}

fn roots_in(v: &Value) -> R<Vec<C>> {
    match v {
        Value::Num(m) if m.kind != Kind::Char && m.is_2d() && (m.is_empty() || m.rows() == 1 || m.cols() == 1) => Ok(entries(m)),
        _ => wrong_roots(),
    }
}

pub(crate) fn from_coefficients(num: &Value, den: &Value, variable: Variable, ts: f64) -> R<Tf> {
    let (ny, nu, mut n) = channels(num)?;
    let (dy, du, mut d) = channels(den)?;
    let (cell_n, cell_d) = (matches!(num, Value::Cell(_)), matches!(den, Value::Cell(_)));
    // A row vector next to a cell array stands for every channel.
    if cell_d && !cell_n && d.is_empty() {
        return errors::different_tables();
    }
    if cell_n && !cell_d {
        d = vec![d.swap_remove(0); n.len()];
    } else if cell_d && !cell_n {
        n = vec![n.swap_remove(0); d.len()];
        return Tf::new(dy, du, n, d, variable, ts);
    } else if (ny, nu) != (dy, du) {
        return errors::different_tables();
    }
    Tf::new(ny, nu, n, d, variable, ts)
}

/// The static gain of a matrix.
pub(crate) fn gain(k: &Matrix) -> R<Tf> {
    if !k.is_2d() || k.kind == Kind::Char {
        return rt("The gain of a tf must be a numeric matrix.");
    }
    let num = entries(k).into_iter().map(|c| vec![c]).collect();
    Tf::new(k.rows(), k.cols(), num, vec![vec![ONE]; k.numel()], Variable::S, 0.0)
}

/// `tf('s')` and `tf('z',Ts)`: the variable itself as a model.
fn variable_model(class: &str, text: &str, rest: &[Value]) -> R<Tf> {
    let Some(variable) = Variable::parse(text) else {
        if !rest.is_empty() {
            return invalid_syntax(class);
        }
        return rt_id("Control:ltiobject:construct3", format!("Invalid syntax. The first input argument of the \"{class}\" command cannot be a string."));
    };
    let ts = match rest {
        [] if variable.is_continuous() => 0.0,
        [] => -1.0,
        [ts] => sample_time(ts)?,
        _ => return rt("Too many input arguments."),
    };
    check_variable(variable, ts)?;
    let num = if variable.is_inverse() { vec![ZERO, ONE] } else { vec![ONE, ZERO] };
    Tf::new(1, 1, vec![num], vec![vec![ONE]], variable, ts)
}

/// The variable and the sample time in `[Ts,] 'Name',value,...`. The other properties go to `others`.
/// A model in the place of the sample time gives its own, and its other properties.
fn options(class: &str, a: &[Value], others: &mut Others) -> R<(Variable, f64)> {
    let (mut ts, pairs) = match a {
        [Value::Object(o), rest @ ..] if is_model(o) => {
            others.extend(inherited(o, class));
            (model_from(o)?.ts(), rest)
        }
        [first, rest @ ..] if !first.is_text() => (sample_time(first)?, rest),
        _ => (0.0, a),
    };
    if pairs.len() < a.len() && pairs.first().is_some_and(|v| !v.is_text()) {
        return invalid_syntax(class);
    }
    let mut variable = None;
    for (name, v) in named_values(class, pairs)? {
        match name {
            "Ts" => ts = sample_time(v)?,
            "Variable" => variable = Some(variable_named(v)?),
            _ => others.push((name, v.clone())),
        }
    }
    let variable = variable.unwrap_or(Variable::default_for(ts));
    check_variable(variable, ts)?;
    Ok((variable, ts))
}

fn wrong_variable<T>() -> R<T> {
    rt_id(
        "Control:ltiobject:setVariableProperty",
        "The \"Variable\" property must be set to 's' or 'p' for continuous-time systems, and to one of the following: 'z', 'q', 'z^-1', or 'q^-1' for discrete-time systems.",
    )
}

pub(crate) fn variable_named(v: &Value) -> R<Variable> {
    match v.is_text().then(|| v.text()).transpose()?.and_then(|t| Variable::parse(&t)) {
        Some(variable) => Ok(variable),
        None => wrong_variable(),
    }
}

pub(crate) fn check_variable(variable: Variable, ts: f64) -> R<()> {
    if variable.is_continuous() == (ts == 0.0) { Ok(()) } else { wrong_variable() }
}

/// A sample time: 0 or a positive number, or -1 (also written `[]`) when it is not specified.
pub(crate) fn sample_time(v: &Value) -> R<f64> {
    match v {
        Value::Num(m) if m.kind != Kind::Char && m.is_empty() => Ok(-1.0),
        Value::Num(m) if m.is_scalar() && m.kind != Kind::Char && !m.is_complex() && m.data[0].is_finite() && (m.data[0] >= 0.0 || m.data[0] == -1.0) => Ok(m.data[0]),
        Value::Num(m) if m.kind != Kind::Char && !m.is_complex() => wrong_sample_time(),
        _ if v.is_text() || matches!(v, Value::Num(_)) => rt_id("Control:ltiobject:TsProperty1", "The value of the \"Ts\" property must be a real number."),
        _ => wrong_sample_time(),
    }
}

fn wrong_sample_time<T>() -> R<T> {
    rt_id("Control:ltiobject:TsProperty2", "The value of the \"Ts\" property must be 0, a positive scalar, or -1 to mean unspecified.")
}
