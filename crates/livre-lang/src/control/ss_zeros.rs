//! Zeros and gain of one channel of a state-space model, from its matrices.
//!
//! While the output does not depend on the input itself, keeping it at zero fixes one state, and
//! the derivative of that state is the output of a model with one state less and the same zeros.
//! The number of zeros is that of the states when it ends, so everything depends on telling a
//! direct term from the rounding error of a zero one. There are two ways to take a state out:
//!
//! - an elimination, which leaves the zeros and the scales of the matrices as they are. It is exact
//!   for the forms that `ss` makes and for connections of them, but not for full matrices;
//! - a reflection (Emami-Naeini and Van Dooren, "Computation of zeros of linear multivariable
//!   systems", Automatica 18, 1982), whose errors are small next to the largest entries.
//!
//! What they give is compared with the values of the model at some points.

use super::descriptor::{difference, explicit, sum};
use super::model::{is_zero, real_factors, Ss, ZERO};
use super::ss_interconnect::exchanged;
use super::ss_responses::Sampler;
use super::statespace::{balance, eigenvalues, norm, reflect, reflect_rows, reflector, scaled, Num};
use crate::builtins_matfun::eig_pencil;
use crate::cplx::C;
use crate::error::LangError;
use std::borrow::Cow;

type R<T> = Result<T, LangError>;

/// The zeros and the gain.
type Factors = (Vec<C>, C);

/// The points where the zeros that were found are compared with the model.
const POINTS: usize = 12;

/// The largest relative error of a value of the model that still tells something.
const KNOWN: f64 = 1e-2;

/// The most models that are compared where the direct term may be rounding.
const MOST: usize = 8;

/// The zeros and the gain of c (x I - A)^-1 b + d + d1 x + d2 x^2 + ..., where `d` has at least one
/// coefficient. `whole` is the same model as it was given, perhaps with an E.
pub(super) fn zeros_and_gain<'a, T: Num>(a: Vec<T>, b: Vec<T>, c: Vec<T>, d: &[T], whole: impl FnOnce() -> Cow<'a, Ss>) -> R<Factors> {
    let last = d.iter().rposition(|v| *v != T::ZERO).unwrap_or(0);
    if last == 0 {
        return proper_zeros(a, b, c, d[0]);
    }
    // The zeros are the poles of the inverse, which is proper. A fast pole hides them in the
    // explicit form of the model itself.
    let inverse = exchanged(&whole());
    match explicit(&inverse) {
        Ok(x) if x.model.order() == b.len() + last => Ok((roots(T::entries(&x.model.a), x.model.order())?, d[last].complex())),
        _ => improper_zeros(&a, &b, &c, &d[..=last]),
    }
}

/// The eigenvalues of a matrix with n rows. Exact zeros at the origin keep the phase of the model in
/// its turn of 360 degrees.
fn roots<T: Num>(a: Vec<T>, n: usize) -> R<Vec<C>> {
    let mut own = a.clone();
    balance(&mut own, n);
    let least = n as f64 * f64::EPSILON * norm(&own);
    let roots = eigenvalues(&T::matrix(n, n, a))?;
    Ok(roots.into_iter().map(|z| if z.abs() <= least { ZERO } else { z }).collect())
}

/// The input u and its derivatives but the highest one are more states here. That one keeps the
/// output at zero, so the poles of this larger model are the zeros.
fn improper_zeros<T: Num>(a: &[T], b: &[T], c: &[T], d: &[T]) -> R<Factors> {
    let (n, k, gain) = (b.len(), d.len() - 1, d[d.len() - 1]);
    let size = n + k;
    let mut whole = vec![T::ZERO; size * size];
    for j in 0..n {
        whole[j * size..][..n].copy_from_slice(&a[j * n..(j + 1) * n]);
    }
    whole[n * size..][..n].copy_from_slice(b);
    (1..k).for_each(|j| whole[(n + j) * size + n + j - 1] = T::ONE);
    for (j, v) in c.iter().chain(&d[..k]).enumerate() {
        let entry = &mut whole[j * size + size - 1];
        *entry = entry.sub(v.div(gain));
    }
    Ok((roots(whole, size)?, gain.complex()))
}

/// `zeros_and_gain` of a proper model.
fn proper_zeros<T: Num>(a: Vec<T>, b: Vec<T>, c: Vec<T>, d: T) -> R<Factors> {
    let n = b.len();
    if d == T::ZERO && (b.iter().all(|v| *v == T::ZERO) || c.iter().all(|v| *v == T::ZERO)) {
        return Ok((Vec::new(), ZERO));
    }
    let (a, b, c) = scaled(a, b, c)?;
    if d != T::ZERO {
        let whole = Reduced { n, a, b, c, d, gain: T::ONE };
        let plain = whole.zeros()?;
        return Ok(match whole.zeros_of_pencil(&plain)? {
            None => plain,
            Some(other) => chosen(&Values::new(&whole.a, &whole.b, &whole.c, d), vec![plain, other], 0),
        });
    }
    let values = Values::new(&a, &b, &c, d);
    let mut first = Vec::new();
    // The number of zeros when the direct term is no rounding error, and that of the results that
    // are better than the others when the values cannot tell.
    let (mut least, mut sure) = (0, 0);
    if let Some((direct, trust)) = eliminated(&a, &b, &c) {
        first.push(direct.zeros()?);
        if trust == Trust::Large {
            if fits(&values, &first[0], 1e-10) {
                return Ok(first.remove(0));
            }
            least = direct.n;
        }
        first.extend(direct.zeros_of_pencil(&first[0])?);
        if trust != Trust::Rounding {
            sure = first.len();
        }
    }
    let stops = reflected(a, b, c);
    // Fewer zeros than `least` only when nothing else agrees: the entries of the matrices may have
    // the rounding error of larger ones.
    let mut found = Vec::new();
    for least in if least > 0 { vec![least, 0] } else { vec![0] } {
        found = first.clone();
        // The last ones have the fewest zeros, which is what counts when they fit.
        for stop in stops.iter().rev().filter(|stop| stop.n >= least).take(MOST) {
            let plain = stop.zeros()?;
            if fits(&values, &plain, 1e-8) {
                found.push(plain);
                break;
            }
            found.extend(stop.zeros_of_pencil(&plain)?);
            found.push(plain);
        }
        if found.iter().any(|f| fits(&values, f, 1e-6)) {
            return Ok(chosen(&values, found, sure));
        }
    }
    // No direct term is above the rounding error, so that the output is zero.
    if stops.is_empty() && sure == 0 {
        return Ok((Vec::new(), ZERO));
    }
    Ok(chosen(&values, found, sure))
}

/// Whether a result agrees with the model at every point, where `within` is the relative error.
fn fits(values: &Values, found: &Factors, within: f64) -> bool {
    let mut points = points(values, std::slice::from_ref(found));
    points.retain(|p| p.rounding <= KNOWN);
    !points.is_empty() && points.iter().all(|p| p.error(found) <= within.max(p.rounding))
}

/// The result with the fewest zeros of those that agree with the model: a direct term that is only
/// rounding adds zeros so large that the values hardly change. The first `sure` results are better
/// than the others where the values of the model are too inexact to tell.
fn chosen(values: &Values, mut found: Vec<Factors>, sure: usize) -> Factors {
    let points = points(values, &found);
    let errors: Vec<Vec<f64>> = points.iter().map(|p| found.iter().map(|f| p.error(f)).collect()).collect();
    let largest = |errors: &[Vec<f64>], k: usize| errors.iter().map(|e| e[k]).fold(0.0, f64::max);
    // For each point the error of every result over the one that is allowed there, and whether the
    // result agrees.
    let known = points.iter().zip(&errors).filter_map(|(p, errors)| {
        let least = errors.iter().copied().fold(f64::INFINITY, f64::min);
        let allowed = (10.0 * least).max(p.rounding).max(1e-8);
        // Where no result is near the model, its value tells nothing.
        let near = p.rounding <= KNOWN && least <= 1e-3;
        near.then(|| errors.iter().map(|e| (e / allowed, *e <= allowed.max(p.moved))).unzip())
    });
    let (known, agree): (Vec<Vec<f64>>, Vec<Vec<bool>>) = known.unzip();
    if known.is_empty() {
        let from = if sure > 0 { sure } else { found.len() };
        let best = (0..from).min_by(|x, y| largest(&errors, *x).total_cmp(&largest(&errors, *y)));
        return best.map_or((Vec::new(), ZERO), |k| found.swap_remove(k));
    }
    let worst: Vec<f64> = (0..found.len()).map(|k| largest(&known, k)).collect();
    // The fewest zeros of those that agree, and then the smallest error.
    let mut order: Vec<usize> = (0..found.len()).collect();
    order.sort_by_key(|k| found[*k].0.len());
    let agrees = |k: usize| agree.iter().all(|a| a[k]);
    let best = order.into_iter().reduce(|x, y| match (agrees(x), agrees(y)) {
        (true, true) if found[x].0.len() < found[y].0.len() => x,
        (true, false) => x,
        (false, true) => y,
        _ if worst[y] < worst[x] => y,
        _ => x,
    });
    best.map_or((Vec::new(), ZERO), |k| found.swap_remove(k))
}

/// The relative difference of two numbers from their logarithms, whose angles are the same when they
/// differ by whole turns.
fn between(x: C, y: C) -> f64 {
    let d = x.sub(y);
    let error = C::new(d.re, d.im.sin().atan2(d.im.cos())).abs();
    if error.is_nan() { f64::INFINITY } else { error }
}

/// The values of a model, from its matrices and from those of the transposed one. What the two
/// differ by tells the rounding error, which may be large next to a pole or far from all of them.
struct Values {
    own: Sampler<'static>,
    transposed: Sampler<'static>,
    /// The size of A.
    size: f64,
}

impl Values {
    fn new<T: Num>(a: &[T], b: &[T], c: &[T], d: T) -> Values {
        let n = b.len();
        let turned: Vec<T> = (0..n * n).map(|k| a[k / n + k % n * n]).collect();
        let own = Sampler::of_channel(a, b, c, d);
        let size = own.size();
        Values { own, transposed: Sampler::of_channel(&turned, c, b, d), size }
    }

    /// The logarithm of the numerator, and its relative rounding error.
    fn numerator(&self, x: C) -> Option<(C, f64)> {
        let ((value, rounding), (other, more)) = (self.own.numerator(x)?, self.transposed.numerator(x)?);
        Some((value, rounding.max(more).max(10.0 * between(value, other))))
    }
}

/// A point where the results are compared with the model.
struct Point {
    x: C,
    /// The logarithm of the numerator of the model, and its relative rounding error.
    value: C,
    rounding: f64,
    /// How much the value changes, next to the origin, when the zeros move by the rounding error of
    /// the largest entries of A.
    moved: f64,
}

impl Point {
    /// The relative error of a result.
    fn error(&self, (zeros, gain): &Factors) -> f64 {
        between(zeros.iter().fold(gain.ln(), |s, z| s.add(self.x.sub(*z).ln())), self.value)
    }
}

/// Points from below the smallest zeros to beyond the largest entry of A.
fn points(values: &Values, found: &[Factors]) -> Vec<Point> {
    let size = if values.size > 0.0 { values.size } else { 1.0 };
    let zeros = found.iter().flat_map(|(z, _)| z).map(|z| z.abs());
    // Smaller ones are zeros at the origin.
    let least = zeros.filter(|z| *z > 10.0 * f64::EPSILON * size).fold(size, f64::min);
    let step = (100.0 * size / least).ln() / (POINTS - 1) as f64;
    let along = (0..POINTS).map(|k| (least / 10.0).ln() + step * k as f64);
    // One more far below, which tells a small zero from one at the origin. All of them are away
    // from the axes, where the poles and zeros of most models are. The logarithms neither overflow
    // nor lose small values.
    let below = least.min(size * 1e-6) * 1e-3;
    let all = along.map(|r| (r, 0.0)).chain([(below.ln(), (10.0 * f64::EPSILON * size / below).min(KNOWN))]);
    let all = all.map(|(r, moved)| (C::new(r, 1.1).exp(), moved));
    all.filter_map(|(x, moved)| values.numerator(x).map(|(value, rounding)| Point { x, value, rounding, moved })).collect()
}

/// What a direct term may be.
#[derive(Clone, Copy, PartialEq)]
enum Trust {
    /// A rounding error of the steps that gave it.
    Rounding,
    /// Not one of them, but as small as the rounding error of the largest entries. It is real when
    /// the matrices are exact, but cos(pi/2) in them is a zero.
    Small,
    Large,
}

/// Takes out one state that the output sees, y = g (x + q z) for the other states z, until the
/// output depends on the input. `None` for a model that is zero.
fn eliminated<T: Num>(a: &[T], b: &[T], c: &[T]) -> Option<(Reduced<T>, Trust)> {
    let (mut a, mut b, mut c) = (a.to_vec(), b.to_vec(), c.to_vec());
    let mut gain = T::ONE;
    // The rounding error to expect in every entry of a and c. That of b does not change.
    let rounding = 4.0 * b.len() as f64 * f64::EPSILON;
    let size_b = norm(&b);
    let mut in_a: Vec<f64> = a.iter().map(|v| rounding * v.abs()).collect();
    let mut in_c: Vec<f64> = c.iter().map(|v| rounding * v.abs()).collect();
    loop {
        let n = b.len();
        // The last one keeps the form of a chain, but not when it is much smaller than the others.
        let least = 1e-3 * c.iter().fold(0.0, |s: f64, v| s.max(v.abs()));
        let k = c.iter().rposition(|v| *v != T::ZERO && v.abs() >= least)?;
        gain = gain.mul(c[k]);
        let q: Vec<T> = c.iter().map(|v| v.div(c[k])).collect();
        let in_q: Vec<f64> = q.iter().zip(&in_c).map(|(q, e)| (e + q.abs() * in_c[k]) / c[k].abs()).collect();
        // The derivative of the output over g, and its error.
        let along = |column: &[T]| sum(q.iter().zip(column).map(|(q, v)| q.mul(*v)));
        let in_along = |column: &[T], errors: &[f64]| -> f64 { (0..n).map(|i| in_q[i] * column[i].abs() + q[i].abs() * errors[i]).sum() };
        let d = along(&b);
        let in_b: Vec<f64> = b.iter().map(|v| rounding * v.abs()).collect();
        let trust = match d.abs() {
            d if d <= 1e3 * in_along(&b, &in_b) => Trust::Rounding,
            d if d <= rounding * norm(&q) * size_b => Trust::Small,
            _ => Trust::Large,
        };
        let row: Vec<T> = a.chunks_exact(n).map(along).collect();
        let in_row: Vec<f64> = a.chunks_exact(n).zip(in_a.chunks_exact(n)).map(|(a, e)| in_along(a, e)).collect();
        let kept = || (0..n).filter(|i| *i != k);
        let both = || kept().flat_map(|j| kept().map(move |i| (i, j)));
        // x - y q[j], and its error.
        let less = |x: T, y: T, j: usize| difference(x, y.mul(q[j]));
        let in_less = |x: f64, y: T, in_y: f64, j: usize| x + y.abs() * in_q[j] + in_y * q[j].abs();
        c = kept().map(|j| less(row[j], row[k], j)).collect();
        in_c = kept().map(|j| in_less(in_row[j], row[k], in_row[k], j)).collect();
        in_a = both().map(|(i, j)| in_less(in_a[i + j * n], a[i + k * n], in_a[i + k * n], j)).collect();
        a = both().map(|(i, j)| less(a[i + j * n], a[i + k * n], j)).collect();
        b.remove(k);
        if d != T::ZERO {
            return Some((Reduced { n: n - 1, a, b, c, d, gain }, trust));
        }
    }
}

/// Takes out the state along c after a reflection, in states of similar sizes. Gives every model
/// where the direct term may not be zero, up to the first one where it cannot be.
fn reflected<T: Num>(mut a: Vec<T>, mut b: Vec<T>, mut c: Vec<T>) -> Vec<Reduced<T>> {
    let ld = b.len();
    let rounding = 4.0 * ld as f64 * f64::EPSILON;
    let (size_a, size_b) = (norm(&a), norm(&b));
    let mut found = Vec::new();
    let mut gain: Option<T> = None;
    // The rounding error of a direct term over the size of b, which each step makes larger.
    let mut error = rounding;
    for n in (0..ld).rev() {
        // The models here have n + 1 states before the step and n after it.
        if norm(&c) <= if gain.is_some() { rounding * size_a } else { 0.0 } {
            break;
        }
        let mut seen = (0..=n).filter(|&k| c[k] != T::ZERO);
        let g = if let (Some(k), None) = (seen.next(), seen.next()) {
            // The output is one of the states, which only has to change places: no rounding.
            a.chunks_exact_mut(ld).take(n + 1).for_each(|col| col.swap(k, n));
            (0..=n).for_each(|i| a.swap(i + k * ld, i + n * ld));
            b.swap(k, n);
            c[k]
        } else {
            let (v, g) = reflector(&c);
            if let Some((v, f)) = v {
                a.chunks_exact_mut(ld).take(n + 1).for_each(|col| reflect(&mut col[..=n], &v, f));
                reflect(&mut b[..=n], &v, f);
                reflect_rows(&mut a, ld, n + 1, &v, f);
            }
            g
        };
        if gain.is_some() {
            error = (error + rounding) * size_a / g.abs();
        }
        let whole = gain.map_or(g, |k| k.mul(g));
        gain = Some(whole);
        c = (0..n).map(|j| a[n + j * ld]).collect();
        let d = b[n];
        if d.abs() > rounding * size_b {
            let kept = (0..n).flat_map(|j| a[j * ld..j * ld + n].iter().copied()).collect();
            found.push(Reduced { n, a: kept, b: b[..n].to_vec(), c: c.clone(), d, gain: whole });
            if d.abs() > 1e3 * error * size_b {
                break;
            }
        }
    }
    found
}

/// x' = A x + b u and gain (c x + d u), whose zeros are those of a model with more states.
struct Reduced<T> {
    n: usize,
    a: Vec<T>,
    b: Vec<T>,
    c: Vec<T>,
    d: T,
    gain: T,
}

impl<T: Num> Reduced<T> {
    fn whole_gain(&self) -> C {
        self.gain.mul(self.d).complex()
    }

    fn zeros(&self) -> R<Factors> {
        let (n, b, c, gain) = (self.n, &self.b, &self.c, self.whole_gain());
        if is_zero(&gain) {
            return Ok((Vec::new(), ZERO));
        }
        // The output depends on the input here, and u = -c x / d keeps it at zero.
        let less = |x: T, y: T| if x.sub(y).abs() <= 2.0 * f64::EPSILON * y.abs() { T::ZERO } else { x.sub(y) };
        let closed = self.a.iter().enumerate().map(|(k, v)| less(*v, b[k % n].mul(c[k / n]).div(self.d))).collect();
        Ok((eigenvalues(&T::matrix(n, n, closed))?, gain))
    }

    /// The same with a small d, which makes some zeros very large: only those keep their digits
    /// above (`plain`), and a pencil gives the others.
    fn zeros_of_pencil(&self, (plain, gain): &Factors) -> R<Option<Factors>> {
        let n = self.n;
        let (a, b, c) = scaled(self.a.clone(), self.b.clone(), self.c.clone())?;
        let (own, added) = (norm(&a), norm(&b) * norm(&c) / self.d.abs());
        if is_zero(gain) || own == 0.0 || added <= 1e3 * own {
            return Ok(None);
        }
        let limit = (own * added).sqrt();
        let mut zeros: Vec<C> = plain.iter().copied().filter(|z| z.abs() > limit).collect();
        // In a unit of time for which A is near one.
        let unit = |v: Vec<T>, by: f64| v.into_iter().map(|x| x.times(1.0 / by)).collect::<Vec<T>>();
        let mut small = pencil_zeros(n, unit(a, own), unit(b, own.sqrt()), unit(c, own.sqrt()), self.d)?;
        small.sort_by(|x, y| x.abs().total_cmp(&y.abs()));
        small.truncate(n - zeros.len());
        zeros.extend(small.into_iter().map(|z| z.times(own)));
        let whole = zeros.len() == n && (plain.iter().all(|z| z.im == 0.0) || real_factors(plain).is_none() || real_factors(&zeros).is_some());
        Ok(whole.then_some((zeros, *gain)))
    }
}

/// The zeros as the generalized eigenvalues of the pencil [A b; c d] - x [I 0; 0 0], without the
/// column that sees the output, so that nothing is divided by d.
fn pencil_zeros<T: Num>(n: usize, a: Vec<T>, b: Vec<T>, c: Vec<T>, d: T) -> R<Vec<C>> {
    let mut left = [a, b].concat();
    let mut right = vec![T::ZERO; n * (n + 1)];
    (0..n).for_each(|i| right[i * (n + 1)] = T::ONE);
    if let (Some((v, f)), _) = reflector(&[c, vec![d]].concat()) {
        reflect_rows(&mut left, n, n, &v, f);
        reflect_rows(&mut right, n, n, &v, f);
    }
    left.truncate(n * n);
    right.truncate(n * n);
    eig_pencil(&T::matrix(n, n, left), &T::matrix(n, n, right))
}

