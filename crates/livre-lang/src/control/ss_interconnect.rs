//! Arithmetic between state-space models and their connections: what `interconnect` does as soon
//! as one of the models is an ss.
//!
//! The matrices of the result are put together from blocks, with the states of the first model
//! before those of the second one. No poles or polynomials are computed, and no states are
//! removed: `G-G` has twice the states of G.

use super::class::{is_model, model_from, ss_value};
use super::construct::from_matrices;
use super::convert::ss_of;
use super::descriptor::{explicit, joined_e};
use super::errors;
use super::interconnect::{connected, domain, feedback_sign, shared_channels, warn_if_infinite};
use super::model::{Ss, Variable, Zpk, ZERO};
use super::statespace::{at, built, is_finite, to_zpk};
use crate::cplx::C;
use crate::error::{rt, rt_id, LangError};
use crate::interp::Interpreter;
use crate::ops::{matmul_any, solve_any, take_warnings};
use crate::value::*;
use std::borrow::Cow;

type R<T> = Result<T, LangError>;

/// What MATLAB says of the inverse of a model that has none.
pub(super) const SINGULAR: (&str, &str) = ("Inverse model is not finite because the specified model is rank deficient.", "Control:transformation:inv2");

pub(super) const NOT_SQUARE: &str = "The \"inv\" command requires a model with as many inputs as outputs.";

/// What it says of a feedback loop whose signals do not follow from the states.
pub(super) const ALGEBRAIC: (&str, &str) = ("The closed-loop model may be improper because of singular algebraic loops.", "Control:combination:SingularAlgebraicLoop");

/// More states than this are taken for a mistake in the exponent of a power.
const MOST_STATES: usize = 10_000;

/// `which` is one of the methods of `interconnect`, which has checked the number of arguments.
pub(crate) fn method(it: &mut Interpreter, which: &str, a: &[Value]) -> R<Vec<Value>> {
    let arg = |i: usize| match a.get(i) {
        Some(v) => operand(v),
        None => errors::too_few_inputs(),
    };
    let m = match which {
        "uplus" => arg(0)?,
        "uminus" => negated(arg(0)?),
        "inv" => {
            let m = arg(0)?;
            let inverted = inverted(&m)?;
            warn_if_infinite(it, which, inverted.is_some());
            inverted.unwrap_or_else(|| infinite(size(&m), m.ts))
        }
        "transpose" => transposed(&arg(0)?),
        "ctranspose" => adjoint(&arg(0)?)?,
        "plus" => sum(&arg(0)?, &arg(1)?)?,
        "minus" => sum(&arg(0)?, &negated(arg(1)?))?,
        "mtimes" => product(&arg(0)?, &arg(1)?)?,
        "mrdivide" | "mldivide" => {
            let (a, b) = (arg(0)?, arg(1)?);
            let right = which == "mrdivide";
            let divisor = if right { &b } else { &a };
            let inverted = inverted(divisor)?;
            let regular = inverted.is_some();
            warn_if_infinite(it, which, regular);
            let by = inverted.unwrap_or_else(|| infinite(size(divisor), divisor.ts));
            let m = if right { product(&a, &by)? } else { product(&by, &b)? };
            if regular { m } else { infinite(size(&m), m.ts) }
        }
        "mpower" => match a.get(1) {
            Some(Value::Num(k)) if k.is_scalar() && !k.is_complex() && k.data[0].fract() == 0.0 => {
                let m = power(&arg(0)?, k.data[0].abs())?;
                if k.data[0] < 0.0 {
                    let inverted = inverted(&m)?;
                    warn_if_infinite(it, "inv", inverted.is_some());
                    inverted.unwrap_or_else(|| infinite(size(&m), m.ts))
                } else {
                    m
                }
            }
            _ => return errors::wrong_exponent(),
        },
        "series" => series(&arg(0)?, &arg(1)?, &a[2..])?,
        "parallel" => parallel(&arg(0)?, &arg(1)?, &a[2..])?,
        "feedback" => {
            let sign = feedback_sign(&a[2.min(a.len())..])?;
            let (g, k) = (arg(0)?, arg(1)?);
            match feedback(&g, &k, sign)? {
                Some(m) => m,
                None => {
                    it.emit_warning(ALGEBRAIC.0.into(), ALGEBRAIC.1.into());
                    if g.order() + k.order() == 0 { infinite(size(&g), sample_time(&g, &k)?) } else { algebraic_loop(&g, &k, sign)? }
                }
            }
        }
        _ => return rt(format!("Unrecognized method '{which}' for class 'ss'.")),
    };
    Ok(vec![ss_value(&without_negative_zeros(m))])
}

/// A model of any class in state space, or a numeric matrix as a static gain.
pub(crate) fn operand(v: &Value) -> R<Ss> {
    let none = Value::empty();
    match v {
        Value::Object(o) if is_model(o) => ss_of(model_from(o)?),
        Value::Num(k) if k.kind != Kind::Char => from_matrices(&none, &none, &none, v, 0.0),
        _ => errors::wrong_operand(v),
    }
}

// ---- blocks --------------------------------------------------------------------------------

/// The matrix with these blocks, each with the position of its first entry, and zeros elsewhere.
pub(crate) fn blocks(rows: usize, cols: usize, parts: &[(usize, usize, &Matrix)]) -> Matrix {
    let place = |out: &mut [f64], r: usize, c: usize, height: usize, v: &[f64]| {
        for (j, column) in v.chunks_exact(height.max(1)).enumerate() {
            out[r + (c + j) * rows..][..height].copy_from_slice(column);
        }
    };
    let (mut re, mut im) = (vec![0.0; rows * cols], None);
    for (r, c, m) in parts {
        place(&mut re, *r, *c, m.rows(), &m.data);
        if let Some(v) = &m.im {
            place(im.get_or_insert_with(|| vec![0.0; rows * cols]), *r, *c, m.rows(), v);
        }
    }
    match im {
        None => Matrix::new(rows, cols, re),
        Some(im) => Matrix::complex(vec![rows, cols], re, im),
    }
}

/// The columns from `from` up to `to`, without that one.
fn columns(m: &Matrix, from: usize, to: usize) -> Matrix {
    let part = |v: &[f64]| v[from * m.rows()..to * m.rows()].to_vec();
    match &m.im {
        None => Matrix::new(m.rows(), to - from, part(&m.data)),
        Some(im) => Matrix::complex(vec![m.rows(), to - from], part(&m.data), part(im)),
    }
}

fn mapped(m: &Matrix, f: impl Fn(f64) -> f64) -> Matrix {
    let part = |v: &[f64]| v.iter().map(|x| f(*x)).collect::<Vec<_>>();
    match &m.im {
        None => Matrix::new(m.rows(), m.cols(), part(&m.data)),
        Some(im) => Matrix::complex(vec![m.rows(), m.cols()], part(&m.data), part(im)),
    }
}

fn added(a: &Matrix, b: &Matrix) -> Matrix {
    let re = a.data.iter().zip(&b.data).map(|(x, y)| x + y).collect();
    if !a.is_complex() && !b.is_complex() {
        return Matrix::new(a.rows(), a.cols(), re);
    }
    Matrix::complex(vec![a.rows(), a.cols()], re, (0..a.numel()).map(|k| a.im_at(k) + b.im_at(k)).collect())
}

pub(crate) fn identity(n: usize) -> Matrix {
    let mut m = Matrix::zeros(n, n);
    (0..n).for_each(|i| m.data[i * (n + 1)] = 1.0);
    m
}

/// a \ b, or `None` when `a` cannot be inverted.
fn solved(a: &Matrix, b: &Matrix) -> R<Option<Matrix>> {
    let x = solve_any(a, b)?;
    Ok((take_warnings().is_empty() && is_finite(&x)).then_some(x))
}

/// Changes of sign leave zeros that would be shown as -0.
fn without_negative_zeros(mut m: Ss) -> Ss {
    for m in [&mut m.a, &mut m.b, &mut m.c, &mut m.d].into_iter().chain(&mut m.e) {
        m.data.iter_mut().chain(m.im.iter_mut().flatten()).for_each(|v| *v += 0.0);
    }
    m
}

// ---- operators -----------------------------------------------------------------------------

fn size(m: &Ss) -> (usize, usize) {
    (m.d.rows(), m.d.cols())
}

fn sample_time(a: &Ss, b: &Ss) -> R<f64> {
    let setting = |m: &Ss| (Variable::default_for(m.ts), m.ts, m.order() == 0);
    Ok(domain(setting(a), setting(b))?.1)
}

fn negated(m: Ss) -> Ss {
    Ss { c: mapped(&m.c, |v| -v), d: mapped(&m.d, |v| -v), ..m }
}

fn sum(a: &Ss, b: &Ss) -> R<Ss> {
    let to = if size(a) == (1, 1) { size(b) } else { size(a) };
    // A model of one channel is added to every entry, with the same states for all of them.
    let filled = |m: &Ss| {
        let n = m.order();
        Ss { a: m.a.clone(), b: built(n, to.1, |i, _| at(&m.b, i, 0)), c: built(to.0, n, |_, j| at(&m.c, 0, j)), d: built(to.0, to.1, |_, _| at(&m.d, 0, 0)), e: m.e.clone(), ts: m.ts }
    };
    let [a, b] = [a, b].map(|m| if size(m) == (1, 1) && to != (1, 1) { Cow::Owned(filled(m)) } else { Cow::Borrowed(m) });
    if size(&a) != size(&b) {
        return errors::different_sizes();
    }
    let (n1, n) = (a.order(), a.order() + b.order());
    Ok(Ss {
        a: blocks(n, n, &[(0, 0, &a.a), (n1, n1, &b.a)]),
        b: blocks(n, to.1, &[(0, 0, &a.b), (n1, 0, &b.b)]),
        c: blocks(to.0, n, &[(0, 0, &a.c), (0, n1, &b.c)]),
        d: added(&a.d, &b.d),
        e: joined_e(&[&a, &b]),
        ts: sample_time(&a, &b)?,
    })
}

/// a*b, where the outputs of `b` are the inputs of `a`.
pub(super) fn product(a: &Ss, b: &Ss) -> R<Ss> {
    let ((ay, au), (by, bu)) = (size(a), size(b));
    // A model of one channel multiplies every entry. It is repeated along the outputs or along the
    // inputs of the other model, whichever are fewer.
    if (ay, au) == (1, 1) && by != 1 {
        return if a.order() == 0 || by <= bu { product(&repeated(a, by), b) } else { product(b, &repeated(a, bu)) };
    }
    if (by, bu) == (1, 1) && au != 1 {
        return if b.order() == 0 || au <= ay { product(a, &repeated(b, au)) } else { product(&repeated(b, ay), a) };
    }
    if au != by {
        return errors::different_sizes();
    }
    let (n1, n) = (a.order(), a.order() + b.order());
    Ok(Ss {
        a: blocks(n, n, &[(0, 0, &a.a), (0, n1, &matmul_any(&a.b, &b.c)?), (n1, n1, &b.a)]),
        b: blocks(n, bu, &[(0, 0, &matmul_any(&a.b, &b.d)?), (n1, 0, &b.b)]),
        c: blocks(ay, n, &[(0, 0, &a.c), (0, n1, &matmul_any(&a.d, &b.c)?)]),
        d: matmul_any(&a.d, &b.d)?,
        e: joined_e(&[a, b]),
        ts: sample_time(a, b)?,
    })
}

/// The model of one channel `m` times the identity matrix of size `k`.
fn repeated(m: &Ss, k: usize) -> Ss {
    let diagonal = |x: &Matrix| {
        let (rows, cols) = (x.rows(), x.cols());
        blocks(k * rows, k * cols, &(0..k).map(|i| (i * rows, i * cols, x)).collect::<Vec<_>>())
    };
    Ss { a: diagonal(&m.a), b: diagonal(&m.b), c: diagonal(&m.c), d: diagonal(&m.d), e: m.e.as_ref().map(diagonal), ts: m.ts }
}

/// What MATLAB gives for the inverse of a model that has none.
fn infinite((ny, nu): (usize, usize), ts: f64) -> Ss {
    let none = Matrix::zeros(0, 0);
    Ss { a: none, b: Matrix::zeros(0, nu), c: Matrix::zeros(ny, 0), d: built(ny, nu, |_, _| C::new(f64::NAN, 0.0)), e: None, ts }
}

/// The inverse as MATLAB gives it, which leaves the states and the equations of the model as they
/// are. `None` when the model is singular at every point.
fn inverted(m: &Ss) -> R<Option<Ss>> {
    let (ny, nu) = size(m);
    if ny != nu {
        return rt_id("Control:transformation:inv5", NOT_SQUARE);
    }
    let direct = solved(&m.d, &identity(ny))?;
    if m.order() == 0 {
        return Ok(direct.map(|d| Ss { d, ..m.clone() }));
    }
    let inverted = exchanged(m);
    // With D invertible the inverse has values, which is quicker to find.
    let regular = (m.e.is_none() && direct.is_some()) || explicit(&inverted).is_ok();
    Ok(regular.then_some(inverted))
}

/// The zeros, poles and gains of the inverse of a square model, `None` when it is singular at every
/// point. They come from the same equations as those of an ss: an inverse of D would leave rounding
/// errors where a channel has no direct term.
pub(super) fn inverse_factors(m: &Ss) -> R<Option<Zpk>> {
    inverted(m)?.map(|m| to_zpk(&m)).transpose()
}

/// The zeros, poles and gains of the feedback loop of two models, or `None` when its signals do not
/// follow from the inputs at any point.
pub(super) fn closed_factors(g: &Ss, k: &Ss, sign: f64) -> R<Option<Zpk>> {
    let closed = match feedback(g, k, sign)? {
        Some(m) => m,
        None if g.order() + k.order() == 0 => return Ok(None),
        None => algebraic_loop(g, k, sign)?,
    };
    if closed.e.is_some() && explicit(&closed).is_err() {
        return Ok(None);
    }
    to_zpk(&closed).map(Some)
}

/// The model with u and y exchanged, where the old input is a state more for each y = C x + D u,
/// now an algebraic equation.
pub(super) fn exchanged(m: &Ss) -> Ss {
    let (n, (_, nu)) = (m.order(), size(m));
    let (all, one) = (n + nu, identity(nu));
    Ss {
        a: blocks(all, all, &[(0, 0, &m.a), (0, n, &m.b), (n, 0, &m.c), (n, n, &m.d)]),
        b: blocks(all, nu, &[(n, 0, &mapped(&one, |v| -v))]),
        c: blocks(nu, all, &[(0, n, &one)]),
        d: Matrix::zeros(nu, nu),
        e: Some(with_algebraic(m.e.as_ref(), n, nu)),
        ts: m.ts,
    }
}

/// The E of n states and `more` algebraic equations.
fn with_algebraic(e: Option<&Matrix>, n: usize, more: usize) -> Matrix {
    blocks(n + more, n + more, &[(0, 0, e.unwrap_or(&identity(n)))])
}

/// The product of k >= 0 equal models, whose blocks are the few products B D^j C.
fn power(m: &Ss, k: f64) -> R<Ss> {
    let (ny, nu) = size(m);
    if ny != nu {
        return errors::power_not_square();
    }
    let n = m.order();
    if k * n.max(1) as f64 > MOST_STATES as f64 {
        return rt("The exponent of the model is too large.");
    }
    let k = k as usize;
    // The powers of D from 0 to k.
    let mut d = vec![identity(ny)];
    for j in 0..k {
        d.push(matmul_any(&d[j], &m.d)?);
    }
    let c = d[..k].iter().map(|d| matmul_any(d, &m.c)).collect::<R<Vec<_>>>()?;
    let b = d[..k].iter().map(|d| matmul_any(&m.b, d)).collect::<R<Vec<_>>>()?;
    let links = c.iter().map(|c| matmul_any(&m.b, c)).collect::<R<Vec<_>>>()?;
    let pairs = (0..k).flat_map(|i| (i..k).map(move |j| (i, j)));
    let a: Vec<_> = pairs.map(|(i, j)| (i * n, j * n, if i == j { &m.a } else { &links[j - i - 1] })).collect();
    Ok(Ss {
        a: blocks(k * n, k * n, &a),
        b: blocks(k * n, nu, &b.iter().rev().enumerate().map(|(i, b)| (i * n, 0, b)).collect::<Vec<_>>()),
        c: blocks(ny, k * n, &c.iter().enumerate().map(|(i, c)| (0, i * n, c)).collect::<Vec<_>>()),
        d: d.swap_remove(k),
        e: m.e.as_ref().map(|e| blocks(k * n, k * n, &(0..k).map(|i| (i * n, i * n, e)).collect::<Vec<_>>())),
        ts: m.ts,
    })
}

fn transposed(m: &Ss) -> Ss {
    Ss { a: m.a.transpose(), b: m.c.transpose(), c: m.b.transpose(), d: m.d.transpose(), e: m.e.as_ref().map(|e| e.transpose()), ts: m.ts }
}

/// `G'`: the transpose of G(-s) or G(1/z), with the matrices conjugated.
fn adjoint(m: &Ss) -> R<Ss> {
    let conjugate = |m: &Matrix| {
        let mut t = m.transpose();
        t.im.iter_mut().flatten().for_each(|v| *v = -*v);
        t
    };
    let (n, ny) = (m.order(), m.d.rows());
    let (a, b, c, d) = (conjugate(&m.a), conjugate(&m.c), conjugate(&m.b), conjugate(&m.d));
    let e = m.e.as_ref().map(conjugate);
    if m.ts == 0.0 {
        return Ok(Ss { a: mapped(&a, |v| -v), b: mapped(&b, |v| -v), c, d, e, ts: m.ts });
    }
    let e = e.unwrap_or_else(|| identity(n));
    let nu = m.d.cols();
    if n == 0 {
        return Ok(Ss { a, b, c, d, e: None, ts: m.ts });
    }
    // With z x[k] = x[k+1]: A' x[k+1] = E' x[k] + C' u[k], and the outputs are -B' x[k+1], which
    // are more states. A pole at z = 0 becomes a derivative.
    let all = n + nu;
    Ok(Ss {
        a: blocks(all, all, &[(0, 0, &e), (n, n, &identity(nu))]),
        b: blocks(all, ny, &[(0, 0, &b)]),
        c: blocks(nu, all, &[(0, n, &mapped(&identity(nu), |v| -v))]),
        d,
        e: Some(blocks(all, all, &[(0, 0, &a), (n, 0, &c)])),
        ts: m.ts,
    })
}

// ---- connections ---------------------------------------------------------------------------

/// The model with these outputs and inputs, where `None` stands for a channel of zeros.
fn picked(m: &Ss, rows: &[Option<usize>], cols: &[Option<usize>]) -> Ss {
    let n = m.order();
    Ss {
        a: m.a.clone(),
        b: built(n, cols.len(), |i, j| cols[j].map_or(ZERO, |c| at(&m.b, i, c))),
        c: built(rows.len(), n, |i, j| rows[i].map_or(ZERO, |r| at(&m.c, r, j))),
        d: built(rows.len(), cols.len(), |i, j| rows[i].zip(cols[j]).map_or(ZERO, |(r, c)| at(&m.d, r, c))),
        e: m.e.clone(),
        ts: m.ts,
    }
}

fn series(a: &Ss, b: &Ss, channels: &[Value]) -> R<Ss> {
    let Some((o, i)) = connected(size(a), size(b), channels)? else {
        return product(b, a);
    };
    let some = |v: Vec<usize>| v.into_iter().map(Some).collect::<Vec<_>>();
    let all = |n: usize| some((0..n).collect());
    product(&picked(b, &all(b.d.rows()), &some(i)), &picked(a, &some(o), &all(a.d.cols())))
}

fn parallel(a: &Ss, b: &Ss, channels: &[Value]) -> R<Ss> {
    let Some([rows1, cols1, rows2, cols2]) = shared_channels(size(a), size(b), channels)? else {
        return sum(a, b);
    };
    sum(&picked(a, &rows1, &cols1), &picked(b, &rows2, &cols2))
}

/// The loop y = G u1, u1 = u + s K y, where s is the sign of the feedback, or `None` when u1 does
/// not follow from the states and u.
pub(crate) fn feedback(g: &Ss, k: &Ss, sign: f64) -> R<Option<Ss>> {
    let (ny, nu) = size(g);
    if size(k) != (nu, ny) {
        return errors::wrong_loop_sizes();
    }
    let ts = sample_time(g, k)?;
    let (n1, n) = (g.order(), g.order() + k.order());
    let signed = |m: &Matrix| mapped(m, |v| if sign > 0.0 { v } else { -v });
    // (I - s D2 D1) u1 = [s D2 C1, s C2, I] [x1; x2; u]
    let loop_gain = signed(&matmul_any(&k.d, &g.d)?);
    let left = added(&identity(nu), &mapped(&loop_gain, |v| -v));
    let right = blocks(nu, n + nu, &[(0, 0, &signed(&matmul_any(&k.d, &g.c)?)), (0, n1, &signed(&k.c)), (0, n, &identity(nu))]);
    let Some(u1) = solved(&left, &right)? else {
        return Ok(None);
    };
    let y = added(&matmul_any(&g.d, &u1)?, &blocks(ny, n + nu, &[(0, 0, &g.c)]));
    // The derivatives of the states, also in terms of [x1; x2; u].
    let driven = blocks(n, n + nu, &[(0, 0, &matmul_any(&g.b, &u1)?), (n1, 0, &matmul_any(&k.b, &y)?)]);
    let x = added(&driven, &blocks(n, n + nu, &[(0, 0, &g.a), (n1, n1, &k.a)]));
    let e = joined_e(&[g, k]);
    Ok(Some(Ss { a: columns(&x, 0, n), b: columns(&x, n, n + nu), c: columns(&y, 0, n), d: columns(&y, n, n + nu), e, ts }))
}

/// The same loop when `feedback` gives `None`, with the outputs y and v of both models as more
/// states: 0 = C1 x1 + D1 (u + s v) - y and 0 = C2 x2 + D2 y - v.
fn algebraic_loop(g: &Ss, k: &Ss, sign: f64) -> R<Ss> {
    let (ny, nu) = size(g);
    let (n1, n) = (g.order(), g.order() + k.order());
    let (v, all) = (n + ny, n + ny + nu);
    let negative = |n: usize| mapped(&identity(n), |v| -v);
    let signed = |m: &Matrix| mapped(m, |v| if sign > 0.0 { v } else { -v });
    let (b1, d1) = (signed(&g.b), signed(&g.d));
    let a = [
        (0, 0, &g.a), (0, v, &b1),
        (n1, n1, &k.a), (n1, n, &k.b),
        (n, 0, &g.c), (n, n, &negative(ny)), (n, v, &d1),
        (v, n1, &k.c), (v, n, &k.d), (v, v, &negative(nu)),
    ];
    Ok(Ss {
        a: blocks(all, all, &a),
        b: blocks(all, nu, &[(0, 0, &g.b), (n, 0, &g.d)]),
        c: blocks(ny, all, &[(0, 0, &g.c), (0, v, &d1)]),
        d: g.d.clone(),
        e: Some(with_algebraic(joined_e(&[g, k]).as_ref(), n, ny + nu)),
        ts: sample_time(g, k)?,
    })
}
