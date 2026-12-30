//! Arithmetic between models (`+`, `-`, `*`, `/`, `\`, `^`, `inv` and the transposes) and the
//! connections `series`, `parallel` and `feedback`.
//!
//! The numerator and denominator of a channel have the same length (see `model::Tf`), so the same
//! products serve powers of s, z and z^-1. With an ss among the models, `ss_interconnect` does the
//! work, and otherwise with a zpk, `zpk_interconnect`.

use super::analysis::all_finite;
use super::class::{from_object, is_ss, is_tf, is_zpk, to_value};
use super::construct::gain;
use super::convert::to_tf;
use super::errors;
use super::model::{is_zero, Poly, Tf, Variable, Zpk, ONE, ZERO};
use super::ss_interconnect::{closed_factors, inverse_factors, SINGULAR};
use super::statespace::from_tf;
use crate::builtins_polyfun::conv_c;
use crate::cplx::C;
use crate::error::{rt, rt_id, LangError};
use crate::interp::Interpreter;
use crate::value::*;

/// The methods implemented here.
pub(crate) const METHODS: &[&str] = &[
    "plus", "minus", "uplus", "uminus", "mtimes", "mrdivide", "mldivide", "mpower", "inv", "transpose", "ctranspose", "times", "conj", "series", "parallel", "feedback",
];

type R<T> = Result<T, LangError>;

/// The numbers of outputs and inputs.
type Size = (usize, usize);

pub(crate) fn method(it: &mut Interpreter, which: &str, a: &[Value]) -> R<Vec<Value>> {
    let arg = |i: usize| match a.get(i) {
        Some(v) => operand(v),
        None => errors::too_few_inputs(),
    };
    let most = match which {
        "uplus" | "uminus" | "inv" | "transpose" | "ctranspose" | "conj" => 1,
        "series" => 4,
        "parallel" => 6,
        "feedback" => 5,
        _ => 2,
    };
    if a.len() > most {
        return rt("Too many input arguments.");
    }
    if which == "times" && a.iter().all(|v| matches!(v, Value::Object(_))) && a.iter().any(|v| matches!(v, Value::Object(o) if is_ss(o))) {
        return rt_id("Control:general:NotSupportedOperation", "The \".*\" operator is not supported for class \"ss\".");
    }
    if which == "times" && matches!(a, [x, y] if [x, y].into_iter().any(is_one_channel)) {
        return method(it, "mtimes", a);
    }
    if a.iter().any(|v| matches!(v, Value::Object(o) if is_ss(o))) {
        return super::ss_interconnect::method(it, which, a);
    }
    if a.iter().any(|v| matches!(v, Value::Object(o) if is_zpk(o))) {
        return super::zpk_interconnect::method(it, which, a);
    }
    let m = match which {
        "uplus" => arg(0)?,
        "uminus" => negated(arg(0)?),
        "inv" => {
            let m = inverse(&arg(0)?)?;
            warn_if_infinite(it, which, m.is_finite());
            m
        }
        "transpose" => transposed(&arg(0)?),
        "ctranspose" => adjoint(&arg(0)?)?,
        "plus" => sum(&arg(0)?, &arg(1)?)?,
        "minus" => sum(&arg(0)?, &negated(arg(1)?))?,
        "mtimes" => product(&arg(0)?, &arg(1)?)?,
        "times" => channels_product(&arg(0)?, &arg(1)?)?,
        "conj" => conjugate(arg(0)?),
        "mrdivide" | "mldivide" => {
            let (mut a, mut b) = (arg(0)?, arg(1)?);
            let by = if which == "mrdivide" { &mut b } else { &mut a };
            *by = inverse(by)?;
            let is_finite = by.is_finite();
            warn_if_infinite(it, which, is_finite);
            if is_finite { product(&a, &b)? } else { undefined(product_size((a.ny, a.nu), (b.ny, b.nu))?, domain(a.setting(), b.setting())?)? }
        }
        "mpower" => match a.get(1) {
            Some(Value::Num(k)) if k.is_scalar() && !k.is_complex() && k.data[0].fract() == 0.0 => {
                let m = arg(0)?;
                let result = power(&m, k.data[0])?;
                warn_if_infinite(it, which, k.data[0] >= 0.0 || result.is_finite());
                result
            }
            _ => return errors::wrong_exponent(),
        },
        "series" => series(&arg(0)?, &arg(1)?, &a[2..])?,
        "parallel" => parallel(&arg(0)?, &arg(1)?, &a[2..])?,
        "feedback" => feedback(&arg(0)?, &arg(1)?, &a[2..])?,
        _ => return rt(format!("Unrecognized method '{which}' for class 'tf'.")),
    };
    Ok(vec![to_value(&m)])
}

/// A model of one channel, or a number.
fn is_one_channel(v: &Value) -> bool {
    match v {
        Value::Object(o) => super::channels::size(o) == [1, 1],
        v => v.dims() == [1, 1],
    }
}

/// The warning of `inv` or of a division by a model that is singular at every point.
pub(crate) fn warn_if_infinite(it: &mut Interpreter, which: &str, is_finite: bool) {
    let (text, id) = match which {
        _ if is_finite => return,
        "mrdivide" => ("The model M1/M2 is infinite because M2 is rank deficient to working precision.", "Control:combination:SingularRightDivision"),
        "mldivide" => ("The model M1\\M2 is infinite because M1 is rank deficient to working precision.", "Control:combination:SingularLeftDivision"),
        _ => SINGULAR,
    };
    it.emit_warning(text.into(), id.into());
}

/// A model, or a numeric matrix as a static gain.
pub(crate) fn operand(v: &Value) -> R<Tf> {
    match v {
        Value::Object(o) if is_tf(o) => from_object(o),
        Value::Num(k) if k.kind != Kind::Char => gain(k),
        _ => errors::wrong_operand(v),
    }
}

/// The variable and the sample time of a combination of two models, given with whether they are
/// static. A static gain takes those of the other
/// model, and so does an unspecified sample time (-1).
pub(crate) fn domain((a, a_ts, a_static): (Variable, f64, bool), (b, b_ts, b_static): (Variable, f64, bool)) -> R<(Variable, f64)> {
    if a_ts != b_ts {
        if (a_ts == 0.0 && a_static) || (a_ts == -1.0 && b_ts > 0.0) {
            return Ok((b, b_ts));
        }
        if (b_ts == 0.0 && b_static) || (b_ts == -1.0 && a_ts > 0.0) {
            return Ok((a, a_ts));
        }
        return errors::different_sample_times();
    }
    // The least usual of two variables was chosen on purpose.
    let rank = |v: Variable| match v {
        Variable::S | Variable::Z => 0,
        Variable::P | Variable::Q => 1,
        Variable::QInv => 2,
        Variable::ZInv => 3,
    };
    Ok((if rank(b) > rank(a) { b } else { a }, a_ts))
}

// ---- channels ------------------------------------------------------------------------------

type Channel = (Poly, Poly);

fn is_null(p: &[C]) -> bool {
    p.iter().all(is_zero)
}

fn added(a: &[C], b: &[C]) -> Poly {
    a.iter().zip(b).map(|(x, y)| x.add(*y)).collect()
}

fn is_finite_channel((n, d): (&Poly, &Poly)) -> bool {
    all_finite(n) && all_finite(d)
}

/// What MATLAB gives for every operation with coefficients that are not finite.
fn nan_channel() -> Channel {
    (vec![C::new(f64::NAN, 0.0)], vec![ONE])
}

fn channel_sum((n1, d1): (&Poly, &Poly), (n2, d2): (&Poly, &Poly)) -> Channel {
    if !(is_finite_channel((n1, d1)) && is_finite_channel((n2, d2))) {
        return nan_channel();
    }
    if is_null(n2) {
        (n1.clone(), d1.clone())
    } else if is_null(n1) {
        (n2.clone(), d2.clone())
    } else {
        // Equal denominators are multiplied too, as MATLAB does.
        let n = added(&conv_c(n1, d2), &conv_c(n2, d1));
        if is_null(&n) { (vec![ZERO], vec![ONE]) } else { (n, conv_c(d1, d2)) }
    }
}

fn channel_product((n1, d1): (&Poly, &Poly), (n2, d2): (&Poly, &Poly)) -> Channel {
    if !(is_finite_channel((n1, d1)) && is_finite_channel((n2, d2))) {
        return nan_channel();
    }
    if is_null(n1) || is_null(n2) {
        return (vec![ZERO], vec![ONE]);
    }
    (conv_c(n1, n2), conv_c(d1, d2))
}

/// The model of size `ny`-by-`nu` with the channels that `f(i, j)` gives.
fn build(ny: usize, nu: usize, (variable, ts): (Variable, f64), f: impl Fn(usize, usize) -> Channel) -> R<Tf> {
    let (num, den) = (0..ny * nu).map(|k| f(k % ny, k / ny)).unzip();
    Tf::new(ny, nu, num, den, variable, ts)
}

impl Tf {
    /// Entry (i, j); a model of one channel stands for every entry.
    fn at(&self, i: usize, j: usize) -> (&Poly, &Poly) {
        let k = if self.num.len() == 1 { 0 } else { i + j * self.ny };
        (&self.num[k], &self.den[k])
    }

    pub(crate) fn setting(&self) -> (Variable, f64, bool) {
        (self.variable, self.ts, self.is_static())
    }
}

// ---- operators -----------------------------------------------------------------------------

fn negated(mut m: Tf) -> Tf {
    for (n, d) in m.num.iter_mut().zip(&mut m.den).filter(|(n, d)| !is_finite_channel((&**n, &**d))) {
        (*n, *d) = nan_channel();
    }
    m.num.iter_mut().flatten().for_each(|c| *c = ZERO.sub(*c));
    m
}

fn sum(a: &Tf, b: &Tf) -> R<Tf> {
    let (ny, nu) = if a.is_siso() { (b.ny, b.nu) } else { (a.ny, a.nu) };
    if !b.is_siso() && (b.ny, b.nu) != (ny, nu) {
        return errors::different_sizes();
    }
    build(ny, nu, domain(a.setting(), b.setting())?, |i, j| channel_sum(a.at(i, j), b.at(i, j)))
}

/// `G.*H`, the product channel by channel.
fn channels_product(a: &Tf, b: &Tf) -> R<Tf> {
    if (a.ny, a.nu) != (b.ny, b.nu) {
        return errors::different_sizes();
    }
    build(a.ny, a.nu, domain(a.setting(), b.setting())?, |i, j| channel_product(a.at(i, j), b.at(i, j)))
}

fn conjugate(mut m: Tf) -> Tf {
    m.num.iter_mut().chain(&mut m.den).flatten().for_each(|c| *c = c.conj());
    m
}

fn product(a: &Tf, b: &Tf) -> R<Tf> {
    let on = domain(a.setting(), b.setting())?;
    if a.is_siso() || b.is_siso() {
        let (ny, nu) = if a.is_siso() { (b.ny, b.nu) } else { (a.ny, a.nu) };
        return build(ny, nu, on, |i, j| channel_product(a.at(i, j), b.at(i, j)));
    }
    if a.nu != b.ny {
        return errors::different_sizes();
    }
    if !a.is_finite() || !b.is_finite() {
        return undefined((a.ny, b.nu), on);
    }
    build(a.ny, b.nu, on, |i, j| {
        (0..a.nu).fold((vec![ZERO], vec![ONE]), |(n, d), k| {
            let (n2, d2) = channel_product(a.at(i, k), b.at(k, j));
            channel_sum((&n, &d), (&n2, &d2))
        })
    })
}

/// The inverse. With several inputs and outputs it is found in state space, where no polynomials
/// are multiplied. That of a model that is singular at every point is NaN.
fn inverse(m: &Tf) -> R<Tf> {
    if m.is_siso() && !is_null(&m.num[0]) {
        return Tf::new(1, 1, m.den.clone(), m.num.clone(), m.variable, m.ts);
    }
    match inverse_factors(&from_tf(m)?)? {
        Some(f) => to_tf(&Zpk { variable: m.variable, ..f }),
        None => undefined((m.ny, m.nu), (m.variable, m.ts)),
    }
}

/// The inverse of a model that has none.
fn undefined((ny, nu): Size, (variable, ts): (Variable, f64)) -> R<Tf> {
    Tf::new(ny, nu, vec![vec![C::new(f64::NAN, 0.0)]; ny * nu], vec![vec![ONE]; ny * nu], variable, ts)
}

/// The size of a product, where a model of one channel multiplies every entry.
pub(crate) fn product_size(a: Size, b: Size) -> R<Size> {
    match (a, b) {
        ((1, 1), size) | (size, (1, 1)) => Ok(size),
        ((ny, shared), (inner, nu)) if shared == inner => Ok((ny, nu)),
        _ => errors::different_sizes(),
    }
}

fn power(m: &Tf, k: f64) -> R<Tf> {
    if m.ny != m.nu {
        return errors::power_not_square();
    }
    let base = if k < 0.0 { inverse(m)? } else { m.clone() };
    if k < 0.0 && !base.is_finite() {
        return Ok(base);
    }
    let mut out = build(m.ny, m.nu, (m.variable, m.ts), |i, j| (vec![if i == j { ONE } else { ZERO }], vec![ONE]))?;
    for _ in 0..k.abs() as usize {
        out = product(&out, &base)?;
    }
    Ok(out)
}

fn transposed(m: &Tf) -> Tf {
    let order = (0..m.num.len()).map(|k| (k / m.nu) + (k % m.nu) * m.ny);
    let (num, den) = order.map(|k| (m.num[k].clone(), m.den[k].clone())).unzip();
    Tf { ny: m.nu, nu: m.ny, num, den, ..*m }
}

/// `G'`: the transpose of G(-s) or G(1/z), with the coefficients conjugated.
fn adjoint(m: &Tf) -> R<Tf> {
    let mut t = transposed(m);
    for p in t.num.iter_mut().chain(&mut t.den) {
        if m.variable.is_continuous() {
            let degree = p.len() - 1;
            p.iter_mut().enumerate().for_each(|(i, c)| *c = if (degree - i) % 2 == 1 { ZERO.sub(c.conj()) } else { c.conj() });
        } else {
            p.reverse();
            p.iter_mut().for_each(|c| *c = c.conj());
        }
    }
    positive_leading(&mut t);
    Tf::new(t.ny, t.nu, t.num, t.den, t.variable, t.ts)
}

/// Writes the channels without a negative leading denominator coefficient.
fn positive_leading(m: &mut Tf) {
    for (n, d) in m.num.iter_mut().zip(&mut m.den) {
        if d.iter().find(|c| !is_zero(c)).is_some_and(|c| c.im == 0.0 && c.re < 0.0) {
            n.iter_mut().chain(d).filter(|c| !is_zero(c)).for_each(|c| *c = ZERO.sub(*c));
        }
    }
}

// ---- connections ---------------------------------------------------------------------------

/// Channel numbers, from 1 to `count` and without repetitions, as positions.
fn positions(v: &Value, count: usize) -> R<Vec<usize>> {
    let Value::Num(m) = v else {
        return rt("The channels to connect must be given by number. Connecting by name is not supported yet.");
    };
    let mut at = Vec::with_capacity(m.numel());
    for &k in &m.data {
        if k.fract() != 0.0 || k < 1.0 || k > count as f64 || at.contains(&(k as usize - 1)) {
            return rt(format!("The channels to connect must be different integers from 1 to {count}."));
        }
        at.push(k as usize - 1);
    }
    Ok(at)
}

fn outside(channels: &Matrix, count: usize) -> bool {
    channels.data.iter().any(|&k| k < 1.0 || k > count as f64)
}

fn selected(m: &Tf, outputs: &[usize], inputs: &[usize]) -> R<Tf> {
    build(outputs.len(), inputs.len(), (m.variable, m.ts), |i, j| {
        let k = outputs[i] + inputs[j] * m.ny;
        (m.num[k].clone(), m.den[k].clone())
    })
}

/// `series(G1,G2)` is `G2*G1`; `series(G1,G2,outputs1,inputs2)` connects only those channels.
fn series(a: &Tf, b: &Tf, channels: &[Value]) -> R<Tf> {
    let Some((o, i)) = connected((a.ny, a.nu), (b.ny, b.nu), channels)? else {
        return product(b, a);
    };
    let all = |n: usize| (0..n).collect::<Vec<_>>();
    product(&selected(b, &all(b.ny), &i)?, &selected(a, &o, &all(a.nu))?)
}

/// The outputs of the first model and the inputs of the second one that `series` connects, or
/// `None` for all of them.
pub(crate) fn connected(a: Size, b: Size, channels: &[Value]) -> R<Option<(Vec<usize>, Vec<usize>)>> {
    match channels {
        [] => Ok(None),
        [Value::Num(outputs), Value::Num(inputs)] if outside(outputs, a.0) || outside(inputs, b.1) => {
            let list = if outside(outputs, a.0) { "OUTPUTS1" } else { "INPUTS2" };
            rt_id("Control:general:IndexOutOfRange", format!("In the \"series(M1,M2,OUTPUTS1,INPUTS2)\" command, some index in {list} is out of range."))
        }
        [outputs, inputs] => {
            let (o, i) = (positions(outputs, a.0)?, positions(inputs, b.1)?);
            if o.len() != i.len() {
                return rt_id("Control:combination:VectorsSameLength", "In the \"series(M1,M2,OUTPUTS1,INPUTS2)\" command, OUTPUTS1 and INPUTS2 must be vectors of the same length.");
            }
            Ok(Some((o, i)))
        }
        _ => rt_id("Control:combination:UndefinedIONames", "When using I/O names to connect systems, all I/O names of all systems must be defined."),
    }
}

/// `parallel(G1,G2)` is `G1+G2`. With `inp1,inp2,out1,out2` only those channels are shared: the
/// result has the inputs [v1; u; v2] and the outputs [z1; y; z2], where v and z are the others.
fn parallel(a: &Tf, b: &Tf, channels: &[Value]) -> R<Tf> {
    let Some([rows1, cols1, rows2, cols2]) = shared_channels((a.ny, a.nu), (b.ny, b.nu), channels)? else {
        return sum(a, b);
    };
    let spread = |m: &Tf, rows: &[Option<usize>], cols: &[Option<usize>]| {
        build(rows.len(), cols.len(), (m.variable, m.ts), |i, j| match (rows[i], cols[j]) {
            (Some(r), Some(c)) => (m.num[r + c * m.ny].clone(), m.den[r + c * m.ny].clone()),
            _ => (vec![ZERO], vec![ONE]),
        })
    };
    sum(&spread(a, &rows1, &cols1)?, &spread(b, &rows2, &cols2)?)
}

/// The rows and the columns of the result of `parallel` in the first model, and those in the
/// second one, with `None` where a model has no part; or `None` when all channels are shared.
pub(crate) fn shared_channels(a: Size, b: Size, channels: &[Value]) -> R<Option<[Vec<Option<usize>>; 4]>> {
    let [i1, i2, o1, o2] = channels else {
        return if channels.is_empty() { Ok(None) } else { rt("The shared inputs and outputs of both models must be given.") };
    };
    for (v, count, list) in [(i1, a.1, "IN1"), (i2, b.1, "IN2"), (o1, a.0, "OUT1"), (o2, b.0, "OUT2")] {
        if matches!(v, Value::Num(m) if outside(m, count)) {
            return rt_id("Control:general:IndexOutOfRange", format!("In the \"parallel(M1,M2,IN1,IN2,OUT1,OUT2)\" command, some index in {list} is out of range."));
        }
    }
    let (i1, i2) = (positions(i1, a.1)?, positions(i2, b.1)?);
    let (o1, o2) = (positions(o1, a.0)?, positions(o2, b.0)?);
    if i1.len() != i2.len() || o1.len() != o2.len() {
        return rt("The two models must share the same number of channels.");
    }
    let layout = |own1: &[usize], n1: usize, own2: &[usize], n2: usize| {
        let rest = |own: &[usize], n: usize| (0..n).filter(|k| !own.contains(k)).map(Some).collect::<Vec<_>>();
        let (r1, r2) = (rest(own1, n1), rest(own2, n2));
        let shared = |own: &[usize]| own.iter().copied().map(Some).collect::<Vec<_>>();
        ([r1.clone(), shared(own1), vec![None; r2.len()]].concat(), [vec![None; r1.len()], shared(own2), r2].concat())
    };
    let (rows1, rows2) = layout(&o1, a.0, &o2, b.0);
    let (cols1, cols2) = layout(&i1, a.1, &i2, b.1);
    Ok(Some([rows1, cols1, rows2, cols2]))
}

/// `feedback(G,K)` closes a negative feedback loop, `feedback(G,K,+1)` a positive one:
/// G / (1 + G K) with one common denominator, so the order does not grow as in `G/(1+G*K)`.
fn feedback(g: &Tf, k: &Tf, rest: &[Value]) -> R<Tf> {
    let sign = feedback_sign(rest)?;
    if (k.ny, k.nu) != (g.nu, g.ny) {
        return errors::wrong_loop_sizes();
    }
    let (variable, ts) = domain(g.setting(), k.setting())?;
    if !g.is_finite() || !k.is_finite() {
        return Ok(undefined((g.ny, g.nu), (variable, ts))?);
    }
    // With several channels the loop is closed in state space, like the inverse.
    if !g.is_siso() {
        return match closed_factors(&from_tf(g)?, &from_tf(k)?, sign)? {
            Some(f) => to_tf(&Zpk { variable, ts, ..f }),
            None => rt_id("Control:combination:feedback8", "Feedback interconnection has infinite gain at all frequencies due to singular algebraic loops."),
        };
    }
    let (n1, d1, n2, d2) = (&g.num[0], &g.den[0], &k.num[0], &k.den[0]);
    let mut looped = conv_c(n1, n2);
    if sign > 0.0 {
        looped.iter_mut().for_each(|c| *c = ZERO.sub(*c));
    }
    let den = added(&conv_c(d1, d2), &looped);
    if is_null(&den) {
        return rt_id("Control:combination:feedback8", "Feedback interconnection has infinite gain at all frequencies due to singular algebraic loops.");
    }
    let mut closed = Tf { ny: 1, nu: 1, num: vec![conv_c(n1, d2)], den: vec![den], variable, ts };
    positive_leading(&mut closed);
    Tf::new(1, 1, closed.num, closed.den, variable, ts)
}

pub(crate) fn feedback_sign(rest: &[Value]) -> R<f64> {
    match rest {
        [] => Ok(-1.0),
        [s] if s.is_text() && s.text()? == "name" => rt("Connecting by name is not supported yet."),
        [Value::Num(s)] if s.is_scalar() && s.kind != Kind::Char && s.data[0].abs() == 1.0 => Ok(s.data[0]),
        [_] => rt_id("Control:combination:feedback9", "The feedback sign must be set to +1 or -1."),
        _ => rt("Choosing the channels of a feedback loop is not supported yet."),
    }
}
