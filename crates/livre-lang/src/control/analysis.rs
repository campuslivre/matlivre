//! Analysis of the dynamics: sorting poles with `dsort` and `esort`, and the methods `pole`,
//! `zero`, `dcgain`, `evalfr`, `isstable` and `damp`.

use super::class::matrix_of;
use super::errors;
use super::model::{is_zero, leading, period, real_factors, Model, Tf, Zpk, ONE, ZERO};
use super::statespace;
use super::transmission::transmission_zeros;
use crate::builtins::{m_arg, Ret};
use crate::builtins_funfun::fmt;
use crate::cplx::C;
use crate::error::{rt, rt_id, LangError};
use crate::interp::{Interpreter, OutputKind};
use crate::signal::poly::{col_value, polyval_c, real_col, roots_matlab};
use crate::value::*;
use std::cmp::Ordering;

type R<T> = Result<T, LangError>;

pub const NAMES: &[&str] = &["dsort", "esort"];

pub fn call(_it: &mut Interpreter, name: &str, a: &[Value], nargout: usize) -> Ret {
    if a.is_empty() {
        return errors::too_few_inputs();
    }
    if a.len() > 1 {
        return rt("Too many input arguments.");
    }
    if nargout > 2 {
        return rt("Too many output arguments.");
    }
    if !matches!(a[0], Value::Num(_)) {
        return errors::not_numeric();
    }
    // Every entry of a matrix is a pole.
    let p = m_arg(a, 0, name)?;
    match name {
        // Discrete time: the farther from the origin, the less stable.
        "dsort" => Ok(Some(sorted(&p, |re, im| (re.hypot(im), 0.0)))),
        // Continuous time: the farther to the right, the less stable. Of poles above each other,
        // the nearest to the real axis comes first.
        "esort" => Ok(Some(sorted(&p, |re, im| (re, -im.abs())))),
        _ => Ok(None),
    }
}

/// The poles from the largest key to the smallest, with NaN at the end, and their positions in `p`,
/// both as columns. Equal keys keep their order, so complex pairs stay together.
fn sorted(p: &Matrix, key: impl Fn(f64, f64) -> (f64, f64)) -> Vec<Value> {
    let n = p.numel();
    let (mut order, unknown): (Vec<usize>, Vec<usize>) = (0..n).partition(|&i| !p.data[i].is_nan() && !p.im_at(i).is_nan());
    let keys: Vec<(f64, f64)> = (0..n).map(|i| key(p.data[i], p.im_at(i))).collect();
    order.sort_by(|&i, &j| keys[j].partial_cmp(&keys[i]).unwrap_or(Ordering::Equal));
    order.extend(unknown);
    let ndx = Matrix::from_dims(vec![n, 1], order.iter().map(|&i| (i + 1) as f64).collect());
    vec![Value::Num(p.gather(&order, vec![n, 1])), Value::Num(ndx)]
}

// ---- methods of a model --------------------------------------------------------------------

/// The methods implemented here.
pub(crate) const METHODS: &[&str] = &["pole", "zero", "dcgain", "evalfr", "isstable", "damp"];

pub(crate) fn method(it: &mut Interpreter, which: &str, m: &Model, rest: &[Value], nargout: usize) -> R<Vec<Value>> {
    let elem = which == "isstable" && matches!(rest, [v] if v.is_text() && v.text()? == "elem");
    if which != "evalfr" && !rest.is_empty() && !elem {
        return rt("Too many input arguments.");
    }
    match which {
        "pole" => Ok(vec![col_value(&all_poles(m)?)]),
        "zero" => zero(it, m, nargout),
        "dcgain" => match m {
            Model::Ss(m) => Ok(vec![Value::Num(statespace::dc_gain(m)?)]),
            m => Ok(vec![each_channel(m, |n, d, ts| dc_gain(n, d, ts), factored_dc_gain)]),
        },
        "evalfr" => match rest {
            [] => errors::too_few_inputs(),
            [Value::Num(x)] if x.kind == Kind::Char => rt_id("MATLAB:polyval:InvalidX", "Query points must be a floating-point vector."),
            [Value::Num(x)] if x.is_scalar() => {
                let x = C::new(x.data[0], x.im_at(0));
                if let Model::Ss(m) = m {
                    return Ok(vec![Value::Num(statespace::evaluated(m, x)?)]);
                }
                Ok(vec![each_channel(m, |n, d, _| ratio_value(n, d, x), |z, p, k, _| factored_value(z, p, k, x))])
            }
            _ => rt_id("Control:analysis:evalfr1", "The second input argument of the \"evalfr\" command must be a scalar.  Use the \"freqresp\" command to compute the response over a frequency grid."),
        },
        "isstable" => Ok(vec![Value::bool(is_stable(&all_poles(m)?, m.ts()))]),
        "damp" => damp(it, m, nargout),
        _ => rt(format!("Unrecognized method '{which}' for a model.")),
    }
}

/// The poles of every channel. A denominator that several channels share counts once.
pub(crate) fn poles(m: &Tf) -> R<Vec<C>> {
    let mut all = Vec::new();
    for (k, d) in m.den.iter().enumerate() {
        if d.len() > 1 && !m.den[..k].contains(d) {
            all.extend(roots_matlab(d)?);
        }
    }
    Ok(all)
}

/// The poles of a model of any class. Those of a zpk are at hand.
pub(crate) fn all_poles(m: &Model) -> R<Vec<C>> {
    match m {
        Model::Tf(m) => poles(m),
        Model::Zpk(m) => Ok(zpk_poles(m)),
        Model::Ss(m) => statespace::poles(m),
    }
}

pub(crate) fn zpk_poles(m: &Zpk) -> Vec<C> {
    let own = m.p.iter().enumerate().filter(|(k, p)| !m.p[..*k].contains(p));
    own.flat_map(|(_, p)| p.iter().copied()).collect()
}

pub(crate) fn is_stable(poles: &[C], ts: f64) -> bool {
    poles.iter().all(|p| if ts == 0.0 { p.re < 0.0 } else { p.abs() < 1.0 })
}

/// `[z,gain] = zero(G)`: the gain is the one of the zero-pole-gain form. A model with several
/// inputs or outputs has transmission zeros instead, and no gain.
fn zero(it: &mut Interpreter, m: &Model, nargout: usize) -> R<Vec<Value>> {
    if m.size() != (1, 1) {
        if nargout > 1 {
            return rt_id("Control:analysis:zero3", "The second output argument (gain) of the \"zero\" command is only available for SISO models.");
        }
        it.emit_warning("Use TZERO to compute the transmission zeros of a SISO or MIMO model.".into(), "Control:analysis:zero4".into());
        let z = match m {
            Model::Tf(m) => transmission_zeros(&statespace::from_tf(m)?),
            Model::Zpk(m) => transmission_zeros(&statespace::from_zpk(m)?),
            Model::Ss(m) => transmission_zeros(m),
        };
        return Ok(vec![col_value(&z?)]);
    }
    let (zeros, gain) = match m {
        Model::Tf(m) => (col_value(&roots_matlab(&m.num[0])?), leading(&m.num[0]).div(leading(&m.den[0]))),
        Model::Zpk(m) => (col_value(&m.z[0]), m.k[0]),
        Model::Ss(m) => {
            let (z, gain) = statespace::zeros(m)?;
            (col_value(&z), gain)
        }
    };
    Ok(vec![zeros, Value::Num(Matrix::complex_scalar(gain.re, gain.im))])
}

/// A matrix with the value of every channel: `tf(num, den, ts)` or `zpk(z, p, k, ts)`. The values
/// of an ss are found together, by `statespace`.
fn each_channel(m: &Model, tf: impl Fn(&[C], &[C], f64) -> C, zpk: impl Fn(&[C], &[C], C, f64) -> C) -> Value {
    let v: Vec<C> = match m {
        Model::Tf(m) => m.num.iter().zip(&m.den).map(|(n, d)| tf(n, d, m.ts)).collect(),
        Model::Zpk(m) => m.z.iter().zip(&m.p).zip(&m.k).map(|((z, p), k)| zpk(z, p, *k, m.ts)).collect(),
        Model::Ss(_) => unreachable!("an ss has no separate channels"),
    };
    let (ny, nu) = m.size();
    matrix_of(ny, nu, &v)
}

/// The value at `x`, which may be infinite, straight from the factors.
pub(crate) fn factored_at(z: &[C], p: &[C], k: C, x: C) -> C {
    if x.abs().is_infinite() {
        return match z.len().cmp(&p.len()) {
            Ordering::Less => ZERO,
            Ordering::Equal => k,
            Ordering::Greater => quotient(k, ZERO),
        };
    }
    if x.abs().is_nan() {
        return if z.len() + p.len() == 0 { k } else { C::new(f64::NAN, 0.0) };
    }
    let product = |roots: &[C]| roots.iter().fold(ONE, |v, r| v.mul(x.sub(*r)));
    let v = quotient(k.mul(product(z)), product(p));
    // Conjugate factors that are not next to each other leave a rounding error.
    let real = || k.im == 0.0 && real_factors(z).is_some() && real_factors(p).is_some();
    if v.im != 0.0 && x.im == 0.0 && real() { C::new(v.re, 0.0) } else { v }
}

/// `dc_gain` from the factors.
pub(crate) fn factored_dc_gain(z: &[C], p: &[C], k: C, ts: f64) -> C {
    if !all_finite(&[k]) {
        return C::new(f64::NAN, 0.0);
    }
    let x = dc_point(ts);
    let at = |roots: &[C]| roots.iter().filter(|r| **r == x).count();
    let shared = at(z).min(at(p));
    if shared == 0 {
        return factored_at(z, p, k, x);
    }
    let without = |roots: &[C]| {
        let mut left = shared;
        let keep = |r: &C| {
            let drop = *r == x && left > 0;
            left -= drop as usize;
            !drop
        };
        roots.iter().copied().filter(keep).collect::<Vec<_>>()
    };
    factored_at(&without(z), &without(p), k, x)
}

/// The point of the constant signal: s = 0 or z = 1.
fn dc_point(ts: f64) -> C {
    if ts == 0.0 { ZERO } else { ONE }
}

/// The value of n/d at `x`, which may be infinite.
pub(crate) fn ratio_at(n: &[C], d: &[C], x: C) -> C {
    if x.abs().is_infinite() || n.len() + d.len() == 2 {
        return quotient(n[0], d[0]);
    }
    if x.abs().is_nan() {
        return C::new(f64::NAN, 0.0);
    }
    quotient(polyval_c(n, x), polyval_c(d, x))
}

/// `ratio_at` a point outside the unit circle whose powers overflow, from those of 1/x.
pub(crate) fn ratio_far(n: &[C], d: &[C], x: C) -> C {
    let u = ONE.div(x);
    // Both polynomials have the same length, and so were divided by the same power of x.
    let at = |p: &[C]| p.iter().rev().fold(ZERO, |sum, &c| sum.mul(u).add(c));
    quotient(at(n), at(d))
}

/// `factored_at` a point where the products overflow, which takes a zero and a pole at a time.
pub(crate) fn factored_far(z: &[C], p: &[C], k: C, x: C) -> C {
    let over = |v: C, i: usize| z.get(i).map_or(v, |r| v.mul(x.sub(*r)));
    (0..z.len().max(p.len())).fold(k, |v, i| p.get(i).map_or(over(v, i), |r| over(v, i).div(x.sub(*r))))
}

/// Whether all of these numbers are finite.
pub(crate) fn all_finite(v: &[C]) -> bool {
    v.iter().all(|c| c.re.is_finite() && c.im.is_finite())
}

/// The value of n/d at `x`, also where the powers of `x` overflow. MATLAB has no value for
/// coefficients that are not finite, not even for a gain.
pub(crate) fn ratio_value(n: &[C], d: &[C], x: C) -> C {
    if !all_finite(n) || !all_finite(d) {
        return C::new(f64::NAN, 0.0);
    }
    finite_ratio(n, d, x)
}

/// `ratio_value` of coefficients that are known to be finite.
pub(crate) fn finite_ratio(n: &[C], d: &[C], x: C) -> C {
    let v = ratio_at(n, d, x);
    let overflows = |p: &[C]| !polyval_c(p, x).abs().is_finite();
    if v.abs().is_nan() && x.abs() > 1.0 && (overflows(n) || overflows(d)) { ratio_far(n, d, x) } else { v }
}

/// The value at `x` from the factors, also where their products overflow.
pub(crate) fn factored_value(z: &[C], p: &[C], k: C, x: C) -> C {
    if !all_finite(&[k]) {
        return C::new(f64::NAN, 0.0);
    }
    let v = factored_at(z, p, k, x);
    if !v.abs().is_nan() || !(x.abs() > 1.0) {
        return v;
    }
    let far = factored_far(z, p, k, x);
    if x.im == 0.0 && k.im == 0.0 && real_factors(z).is_some() && real_factors(p).is_some() { C::new(far.re, 0.0) } else { far }
}

/// n/d, infinite at a pole.
fn quotient(n: C, d: C) -> C {
    if !is_zero(&d) {
        return n.div(d);
    }
    C::new(if n.im == 0.0 { n.re / 0.0 } else { f64::INFINITY }, 0.0)
}

/// The value at s = 0 or z = 1, without the factors of that point that both polynomials have.
pub(crate) fn dc_gain(n: &[C], d: &[C], ts: f64) -> C {
    // This is what MATLAB R2026b gives, although `evalfr` gives NaN at the same point.
    if !all_finite(n) || !all_finite(d) {
        return ZERO;
    }
    let x = dc_point(ts);
    let (mut n, mut d) = (n.to_vec(), d.to_vec());
    while d.len() > 1 && !n.iter().all(is_zero) && is_zero(&polyval_c(&n, x)) && is_zero(&polyval_c(&d, x)) {
        for p in [&mut n, &mut d] {
            // Synthetic division; the last entry is the remainder, zero here.
            for i in 1..p.len() {
                p[i] = p[i].add(p[i - 1].mul(x));
            }
            p.pop();
        }
    }
    ratio_at(&n, &d, x)
}

/// The equivalent in continuous time of a pole or a zero, which is not at z = 0.
pub(crate) fn continuous(p: C, ts: f64) -> C {
    if ts == 0.0 {
        return p;
    }
    let l = p.ln();
    C::new(l.re / period(ts), l.im / period(ts))
}

/// Natural frequency and damping ratio of a pole, through its equivalent in continuous time.
fn frequency_and_damping(p: C, ts: f64) -> (f64, f64) {
    if ts != 0.0 && is_zero(&p) {
        return (f64::INFINITY, 1.0);
    }
    let s = continuous(p, ts);
    let wn = s.abs();
    (wn, if wn == 0.0 { -1.0 } else { -s.re / wn })
}

/// `[wn,zeta,p] = damp(G)`, by increasing frequency; without outputs it shows a table.
fn damp(it: &mut Interpreter, m: &Model, nargout: usize) -> R<Vec<Value>> {
    let ts = m.ts();
    let mut rows: Vec<(f64, f64, C)> = all_poles(m)?
        .into_iter()
        .map(|p| {
            let (wn, zeta) = frequency_and_damping(p, ts);
            (wn, zeta, p)
        })
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    if nargout > 0 {
        let p: Vec<C> = rows.iter().map(|r| r.2).collect();
        return Ok(vec![real_col(rows.iter().map(|r| r.0).collect()), real_col(rows.iter().map(|r| r.1).collect()), col_value(&p)]);
    }
    let discrete = ts != 0.0;
    let magnitude = |text: String| if discrete { format!("{text:>13}") } else { String::new() };
    let titles = if discrete {
        "         Pole             Magnitude     Damping       Frequency      Time Constant  "
    } else {
        "         Pole              Damping       Frequency      Time Constant  "
    };
    let width = titles.len();
    let units = format!("{:>width$}", "(rad/seconds)      (seconds)    ");
    let mut text = format!("{:width$}\n{titles}\n{units}\n{:width$}\n", "", "");
    let e = |v: f64| fmt("%.2e", &[v]);
    for (wn, zeta, p) in rows {
        let pole = if p.im == 0.0 { e(p.re) } else { format!("{:>9} {} {}i", e(p.re), if p.im < 0.0 { '-' } else { '+' }, e(p.im.abs())) };
        let tau = if wn == 0.0 { f64::INFINITY } else { 1.0 / (wn * zeta) };
        text += &format!(" {:<21}{}{:>13}{:>15}{:>17}    \n", format!("{pole:>9}"), magnitude(e(p.abs())), e(zeta), e(wn), e(tau));
    }
    it.emit(OutputKind::Text(text + "\n"));
    Ok(Vec::new())
}
