//! Arithmetic and connections with zero-pole-gain models, for the methods of `interconnect`.
//!
//! The factors are kept: a product only joins the lists of roots, and so does a sum with those of
//! the poles. Only a sum has new zeros and only a feedback loop has new poles, and those are the
//! only roots that are computed.

use super::analysis::all_finite;
use super::class::{is_model, model_from, zpk_value};
use super::construct::gain;
use super::convert::{expand, to_zpk, zpk_of};
use super::errors;
use super::interconnect::{connected, domain, product_size, shared_channels, warn_if_infinite};
use super::model::{is_zero, real_factors, Variable, Zpk, ONE, ZERO};
use super::ss_interconnect::{closed_factors, inverse_factors, ALGEBRAIC};
use super::statespace::from_zpk;
use crate::cplx::C;
use crate::error::{rt, LangError};
use crate::interp::Interpreter;
use crate::signal::poly::roots_matlab;
use crate::value::*;

type R<T> = Result<T, LangError>;

/// `which`, for arguments whose number is already checked.
pub(crate) fn method(it: &mut Interpreter, which: &str, a: &[Value]) -> R<Vec<Value>> {
    let arg = |i: usize| match a.get(i) {
        Some(v) => operand(v),
        None => errors::too_few_inputs(),
    };
    let m = match which {
        "uplus" => arg(0)?,
        "uminus" => negated(arg(0)?),
        "inv" => {
            let m = inverse(arg(0)?)?;
            warn_if_infinite(it, which, m.is_finite());
            m
        }
        "transpose" => transposed(&arg(0)?),
        "ctranspose" => adjoint(&arg(0)?),
        "plus" => sum(&arg(0)?, &arg(1)?)?,
        "minus" => sum(&arg(0)?, &negated(arg(1)?))?,
        "mtimes" => product(&arg(0)?, &arg(1)?)?,
        "times" => channels_product(&arg(0)?, &arg(1)?)?,
        "conj" => conjugate(arg(0)?),
        "mrdivide" | "mldivide" => {
            let (mut a, mut b) = (arg(0)?, arg(1)?);
            let is_finite = if which == "mrdivide" {
                b = inverse(b)?;
                b.is_finite()
            } else {
                a = inverse(a)?;
                a.is_finite()
            };
            warn_if_infinite(it, which, is_finite);
            if is_finite { product(&a, &b)? } else { constant(f64::NAN, product_size((a.ny, a.nu), (b.ny, b.nu))?, domain(a.setting(), b.setting())?) }
        }
        "mpower" => match a.get(1) {
            Some(Value::Num(k)) if k.is_scalar() && !k.is_complex() && k.data[0].fract() == 0.0 => {
                let m = arg(0)?;
                let result = power(m, k.data[0])?;
                warn_if_infinite(it, which, k.data[0] >= 0.0 || result.is_finite());
                result
            }
            _ => return errors::wrong_exponent(),
        },
        "series" => series(&arg(0)?, &arg(1)?, &a[2..])?,
        "parallel" => parallel(&arg(0)?, &arg(1)?, &a[2..])?,
        "feedback" => {
            let m = feedback(&arg(0)?, &arg(1)?, &a[2..])?;
            if m.k.iter().any(|k| k.abs().is_infinite()) {
                it.emit_warning(ALGEBRAIC.0.into(), ALGEBRAIC.1.into());
            }
            m
        }
        _ => return rt(format!("Unrecognized method '{which}' for class 'zpk'.")),
    };
    Ok(vec![zpk_value(&m)])
}

/// A model of any class, or a numeric matrix as a static gain.
pub(crate) fn operand(v: &Value) -> R<Zpk> {
    match v {
        Value::Object(o) if is_model(o) => zpk_of(model_from(o)?),
        Value::Num(k) if k.kind != Kind::Char => to_zpk(&gain(k)?),
        _ => errors::wrong_operand(v),
    }
}

// ---- channels ------------------------------------------------------------------------------

/// The zeros, the poles and the gain.
type Channel = (Vec<C>, Vec<C>, C);
type ChannelRef<'a> = (&'a [C], &'a [C], C);

const NOTHING: ChannelRef = (&[], &[], ZERO);

/// What MATLAB gives for every operation with a gain that is not finite.
const NAN: ChannelRef = (&[], &[], C::new(f64::NAN, 0.0));

fn owned((z, p, k): ChannelRef) -> Channel {
    (z.to_vec(), p.to_vec(), k)
}

/// Takes the roots that both lists have out of them: (shared, rest of a, rest of b).
fn split(a: &[C], b: &[C]) -> (Vec<C>, Vec<C>, Vec<C>) {
    let mut rest_b = b.to_vec();
    let (mut shared, mut rest_a) = (Vec::new(), Vec::with_capacity(a.len()));
    for r in a {
        match rest_b.iter().position(|q| q == r) {
            Some(at) => shared.push(rest_b.remove(at)),
            None => rest_a.push(*r),
        }
    }
    (shared, rest_a, rest_b)
}

/// The roots and the leading coefficient of the sum of the terms `k (x - r1)(x - r2)...`. The
/// roots that all of them have stay exact, and the others are computed once for the whole sum. A
/// leading coefficient counts as 0 when it is not more than the part `rounding` of its terms, or
/// when it only adds a root so far from the others that rounding hides it.
fn added(mut terms: Vec<(Vec<C>, C)>, rounding: f64) -> R<(Vec<C>, C)> {
    terms.retain(|(_, k)| !is_zero(k));
    if terms.len() < 2 {
        return Ok(terms.pop().unwrap_or((Vec::new(), ZERO)));
    }
    let farthest = terms.iter().flat_map(|(r, _)| r).fold(0.0, |most: f64, r| most.max(r.abs()));
    let mut shared = terms[1..].iter().fold(terms[0].0.clone(), |s, (r, _)| split(&s, r).0);
    for (r, _) in &mut terms {
        *r = split(r, &shared).1;
    }
    let len = terms.iter().map(|(r, _)| r.len()).max().unwrap_or(0) + 1;
    // Each coefficient, and the size of its terms.
    let mut p = vec![(ZERO, 0.0); len];
    for (r, k) in &terms {
        p.iter_mut().zip(expand(r, *k, len)).for_each(|((sum, size), c)| (*sum, *size) = (sum.add(c), *size + c.abs()));
    }
    // A gain that is not finite leaves nothing to compute. A loop still reports it from the roots.
    if let Some((k, _)) = p.iter().find(|(k, _)| !k.abs().is_finite()).filter(|_| rounding > 0.0 || len == 1) {
        return Ok((Vec::new(), if k.abs().is_nan() { C::new(f64::NAN, 0.0) } else { *k }));
    }
    let hidden = |k: usize| rounding > 0.0 && farthest > 0.0 && p.get(k + 1).is_some_and(|(next, _)| p[k].0.abs() * farthest.max(1.0) <= f64::EPSILON * next.abs());
    let from = (0..len).find(|&k| p[k].0.abs() > rounding * p[k].1 && !hidden(k)).unwrap_or(len);
    let p: Vec<C> = p[from..].iter().map(|(c, _)| *c).collect();
    let Some(&k) = p.first() else {
        return Ok((Vec::new(), ZERO));
    };
    shared.extend(roots_matlab(&p)?);
    Ok((shared, k))
}

/// The sum. As in MATLAB it has the poles of all its terms, also those that several terms have,
/// which are then zeros too.
fn channel_sum(terms: &[ChannelRef]) -> R<Channel> {
    if terms.iter().any(|t| !all_finite(&[t.2])) {
        return Ok(owned(NAN));
    }
    // In a sum like 0.1 + 0.2 - 0.3 what is left is the rounding error.
    const ROUNDING: f64 = 1e3 * f64::EPSILON;
    let terms: Vec<&ChannelRef> = terms.iter().filter(|t| !is_zero(&t.2)).collect();
    match terms.as_slice() {
        [] => return Ok(owned(NOTHING)),
        [one] => return Ok(owned(**one)),
        _ => {}
    }
    let poles_but = |skipped: usize| terms.iter().enumerate().filter(|(i, _)| *i != skipped).flat_map(|(_, t)| t.1.iter().copied()).collect::<Vec<C>>();
    let numerators = terms.iter().enumerate().map(|(i, t)| ([t.0, &poles_but(i)].concat(), t.2)).collect();
    let (z, k) = added(numerators, ROUNDING)?;
    Ok(if is_zero(&k) { owned(NOTHING) } else { (z, poles_but(terms.len()), k) })
}

fn channel_product(a: ChannelRef, b: ChannelRef) -> Channel {
    if !all_finite(&[a.2, b.2]) {
        return owned(NAN);
    }
    if is_zero(&a.2) || is_zero(&b.2) {
        return owned(NOTHING);
    }
    ([a.0, b.0].concat(), [a.1, b.1].concat(), a.2.mul(b.2))
}

/// The model of size `ny`-by-`nu` with the channels that `f(i, j)` gives.
fn build(ny: usize, nu: usize, (variable, ts): (Variable, f64), f: impl Fn(usize, usize) -> R<Channel>) -> R<Zpk> {
    let n = ny * nu;
    let mut m = Zpk { ny, nu, z: Vec::with_capacity(n), p: Vec::with_capacity(n), k: Vec::with_capacity(n), variable, ts };
    for at in 0..n {
        let (z, p, k) = f(at % ny, at / ny)?;
        m.z.push(z);
        m.p.push(p);
        m.k.push(k);
    }
    Ok(m)
}

impl Zpk {
    fn is_siso(&self) -> bool {
        (self.ny, self.nu) == (1, 1)
    }

    /// Entry (i, j); a model of one channel stands for every entry.
    fn at(&self, i: usize, j: usize) -> ChannelRef<'_> {
        let n = if self.k.len() == 1 { 0 } else { i + j * self.ny };
        (&self.z[n], &self.p[n], self.k[n])
    }

    pub(crate) fn setting(&self) -> (Variable, f64, bool) {
        (self.variable, self.ts, self.is_static())
    }
}

// ---- operators -----------------------------------------------------------------------------

fn negated(mut m: Zpk) -> Zpk {
    for ((z, p), k) in m.z.iter_mut().zip(&mut m.p).zip(&mut m.k) {
        if all_finite(&[*k]) { *k = ZERO.sub(*k) } else { (*z, *p, *k) = owned(NAN) }
    }
    m
}

fn sum(a: &Zpk, b: &Zpk) -> R<Zpk> {
    let (ny, nu) = if a.is_siso() { (b.ny, b.nu) } else { (a.ny, a.nu) };
    if !b.is_siso() && (b.ny, b.nu) != (ny, nu) {
        return errors::different_sizes();
    }
    build(ny, nu, domain(a.setting(), b.setting())?, |i, j| channel_sum(&[a.at(i, j), b.at(i, j)]))
}

/// `G.*H`, the product channel by channel.
fn channels_product(a: &Zpk, b: &Zpk) -> R<Zpk> {
    if (a.ny, a.nu) != (b.ny, b.nu) {
        return errors::different_sizes();
    }
    build(a.ny, a.nu, domain(a.setting(), b.setting())?, |i, j| Ok(channel_product(a.at(i, j), b.at(i, j))))
}

fn conjugate(mut m: Zpk) -> Zpk {
    m.z.iter_mut().chain(&mut m.p).flatten().chain(&mut m.k).for_each(|c| *c = c.conj());
    m
}

fn product(a: &Zpk, b: &Zpk) -> R<Zpk> {
    let on = domain(a.setting(), b.setting())?;
    if a.is_siso() || b.is_siso() {
        let (ny, nu) = if a.is_siso() { (b.ny, b.nu) } else { (a.ny, a.nu) };
        return build(ny, nu, on, |i, j| Ok(channel_product(a.at(i, j), b.at(i, j))));
    }
    if a.nu != b.ny {
        return errors::different_sizes();
    }
    if !a.is_finite() || !b.is_finite() {
        return Ok(constant(f64::NAN, (a.ny, b.nu), on));
    }
    build(a.ny, b.nu, on, |i, j| {
        let factors: Vec<_> = (0..a.nu).map(|k| (a.at(i, k), b.at(k, j))).filter(|(a, b)| !is_zero(&channel_product(*a, *b).2)).collect();
        let terms: Vec<Channel> = factors.iter().map(|(a, b)| channel_product(*a, *b)).collect();
        let (z, p, k) = channel_sum(&terms.iter().map(|(z, p, k)| (&z[..], &p[..], *k)).collect::<Vec<_>>())?;
        if is_zero(&k) {
            return Ok((z, p, k));
        }
        // All the poles of the first factor come before those of the second one.
        Ok((z, factors.iter().map(|f| f.0 .1).chain(factors.iter().map(|f| f.1 .1)).flatten().copied().collect(), k))
    })
}

/// As for a tf, but the factors of one channel only change places.
fn inverse(mut m: Zpk) -> R<Zpk> {
    if m.is_siso() && !is_zero(&m.k[0]) {
        std::mem::swap(&mut m.z, &mut m.p);
        m.k[0] = ONE.div(m.k[0]);
        return Ok(m);
    }
    Ok(match inverse_factors(&from_zpk(&m)?)? {
        Some(f) => Zpk { variable: m.variable, ..f },
        None => constant(f64::NAN, (m.ny, m.nu), (m.variable, m.ts)),
    })
}

/// The same gain without roots in every channel.
fn constant(gain: f64, (ny, nu): (usize, usize), (variable, ts): (Variable, f64)) -> Zpk {
    let n = ny * nu;
    Zpk { ny, nu, z: vec![Vec::new(); n], p: vec![Vec::new(); n], k: vec![C::new(gain, 0.0); n], variable, ts }
}

fn power(m: Zpk, k: f64) -> R<Zpk> {
    if m.ny != m.nu {
        return errors::power_not_square();
    }
    let base = if k < 0.0 { inverse(m)? } else { m };
    if k < 0.0 && !base.is_finite() {
        return Ok(base);
    }
    let times = k.abs() as usize;
    if base.is_siso() {
        let gain = (0..times).fold(ONE, |v, _| v.mul(base.k[0]));
        return Ok(Zpk { z: vec![base.z[0].repeat(times)], p: vec![base.p[0].repeat(times)], k: vec![gain], ..base });
    }
    let mut out = build(base.ny, base.nu, (base.variable, base.ts), |i, j| Ok((Vec::new(), Vec::new(), if i == j { ONE } else { ZERO })))?;
    for _ in 0..times {
        out = product(&out, &base)?;
    }
    Ok(out)
}

fn transposed(m: &Zpk) -> Zpk {
    let order = || (0..m.k.len()).map(|n| (n / m.nu) + (n % m.nu) * m.ny);
    let turned = |roots: &[Vec<C>]| order().map(|n| roots[n].clone()).collect();
    Zpk { ny: m.nu, nu: m.ny, z: turned(&m.z), p: turned(&m.p), k: order().map(|n| m.k[n]).collect(), ..*m }
}

/// `G'`: the transpose of G(-s) or G(1/z), with everything conjugated. MATLAB R2026b lists the roots
/// of the result in the order in which `sort` puts the conjugates of the old ones.
fn adjoint(m: &Zpk) -> Zpk {
    let mut t = transposed(m);
    t.z.iter_mut().chain(&mut t.p).for_each(|roots| sort_conjugates(roots));
    for ((z, p), k) in t.z.iter_mut().zip(&mut t.p).zip(&mut t.k) {
        *k = k.conj();
        if m.ts == 0.0 {
            // -s - conj(r) = -(s + conj(r))
            if z.len().abs_diff(p.len()) % 2 == 1 {
                *k = ZERO.sub(*k);
            }
            z.iter_mut().chain(p).for_each(|r| *r = C::new(-r.re, r.im));
        } else {
            let real = k.im == 0.0 && real_factors(z).is_some() && real_factors(p).is_some();
            let extra = p.len() as i64 - z.len() as i64;
            *k = k.mul(reflected(z)).div(reflected(p));
            if real {
                k.im = 0.0;
            }
            let (more, count) = if extra > 0 { (z, extra) } else { (p, -extra) };
            more.extend(vec![ZERO; count as usize]);
        }
    }
    t
}

/// Sorts roots like `sort(conj(r))`: real ones upwards, and otherwise by modulus and angle.
fn sort_conjugates(roots: &mut [C]) {
    if roots.iter().all(|r| r.im == 0.0) {
        roots.sort_by(|a, b| a.re.total_cmp(&b.re));
    } else {
        let key = |r: &C| (r.abs(), (-r.im).atan2(r.re));
        roots.sort_by(|a, b| {
            let ((r1, t1), (r2, t2)) = (key(a), key(b));
            r1.total_cmp(&r2).then(t1.total_cmp(&t2))
        });
    }
}

/// Replaces the roots r by 1/conj(r), and gives the factor that is left:
/// 1/z - conj(r) = -conj(r) (z - 1/conj(r)) / z.
fn reflected(roots: &mut Vec<C>) -> C {
    // 1/z itself, of a root at the origin, only counts in the power of z.
    roots.retain(|r| !is_zero(r));
    let factor = roots.iter().fold(ONE, |v, r| v.mul(ZERO.sub(r.conj())));
    roots.iter_mut().for_each(|r| *r = ONE.div(r.conj()));
    factor
}

// ---- connections ---------------------------------------------------------------------------

fn series(a: &Zpk, b: &Zpk, channels: &[Value]) -> R<Zpk> {
    let Some((o, i)) = connected((a.ny, a.nu), (b.ny, b.nu), channels)? else {
        return product(b, a);
    };
    let pick = |m: &Zpk, rows: &[usize], cols: &[usize]| build(rows.len(), cols.len(), (m.variable, m.ts), |i, j| Ok(owned(m.at(rows[i], cols[j]))));
    let all = |n: usize| (0..n).collect::<Vec<_>>();
    product(&pick(b, &all(b.ny), &i)?, &pick(a, &o, &all(a.nu))?)
}

fn parallel(a: &Zpk, b: &Zpk, channels: &[Value]) -> R<Zpk> {
    let Some([rows1, cols1, rows2, cols2]) = shared_channels((a.ny, a.nu), (b.ny, b.nu), channels)? else {
        return sum(a, b);
    };
    let spread = |m: &Zpk, rows: &[Option<usize>], cols: &[Option<usize>]| {
        build(rows.len(), cols.len(), (m.variable, m.ts), |i, j| {
            Ok(owned(match (rows[i], cols[j]) {
                (Some(r), Some(c)) => m.at(r, c),
                _ => NOTHING,
            }))
        })
    };
    sum(&spread(a, &rows1, &cols1)?, &spread(b, &rows2, &cols2)?)
}

/// G / (1 + G K), whose zeros are the zeros of G and the poles of K.
fn feedback(g: &Zpk, k: &Zpk, rest: &[Value]) -> R<Zpk> {
    let sign = super::interconnect::feedback_sign(rest)?;
    if (k.ny, k.nu) != (g.nu, g.ny) {
        return errors::wrong_loop_sizes();
    }
    let (variable, ts) = domain(g.setting(), k.setting())?;
    if !g.is_finite() || !k.is_finite() {
        return Ok(constant(f64::NAN, (g.ny, g.nu), (variable, ts)));
    }
    // With several channels the loop is closed in state space, like the inverse.
    if !g.is_siso() {
        let closed = closed_factors(&from_zpk(g)?, &from_zpk(k)?, sign)?;
        return Ok(closed.map_or_else(|| constant(f64::INFINITY, (g.ny, g.nu), (variable, ts)), |f| Zpk { variable, ts, ..f }));
    }
    let ((z1, p1, k1), (z2, p2, k2)) = (g.at(0, 0), k.at(0, 0));
    let open = k1.mul(k2);
    let looped = if sign > 0.0 { ZERO.sub(open) } else { open };
    let (poles, lead) = added(vec![([p1, p2].concat(), ONE), ([z1, z2].concat(), looped)], 0.0)?;
    if is_zero(&lead) {
        // 1 plus the loop gain is zero at every point.
        return Ok(constant(f64::INFINITY, (1, 1), (variable, ts)));
    }
    Ok(Zpk { ny: 1, nu: 1, z: vec![[z1, p2].concat()], p: vec![poles], k: vec![k1.div(lead)], variable, ts })
}
