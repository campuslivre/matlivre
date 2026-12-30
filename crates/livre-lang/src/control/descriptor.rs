//! Models whose states follow E x' = A x + B u, which `ss` needs for a model with more zeros than
//! poles, such as a derivative. A singular E makes some of the equations algebraic.
//!
//! Everything but the values at a point is found from the explicit form that is computed here:
//! x' = A x + B u and y = C x + D u + D1 u' + D2 u'' + ..., with only the states that are free. An
//! algebraic equation gives one state in terms of the others and of the input, and its derivative
//! goes into the equations where the derivative of that state was (Luenberger, "Time-invariant
//! descriptor systems", Automatica 14, 1978). The model is proper when no derivative of u is left.

use super::model::Ss;
use super::ss_interconnect::{blocks, identity};
use super::statespace::Num;
use crate::cplx::C;
use crate::error::{rt, rt_id, LangError};
use crate::value::Matrix;
use std::borrow::Cow;

type R<T> = Result<T, LangError>;

/// A model without E, and what the derivatives of the input add to its output.
pub(crate) struct Explicit<'a> {
    pub model: Cow<'a, Ss>,
    /// The matrices of u', u'' and so on; the last one is not zero.
    pub derivatives: Vec<Matrix>,
}

/// The explicit form of a model, which is the model itself when it has no E.
pub(crate) fn explicit(m: &Ss) -> R<Explicit<'_>> {
    match &m.e {
        None => Ok(Explicit { model: Cow::Borrowed(m), derivatives: Vec::new() }),
        Some(e) if m.is_real() => solved::<f64>(m, e),
        Some(e) => solved::<C>(m, e),
    }
}

/// The same model without E, or an error when it has derivatives of the input.
pub(crate) fn without_e(m: &Ss) -> R<Cow<'_, Ss>> {
    if m.e.is_none() {
        return Ok(Cow::Borrowed(m));
    }
    let x = explicit(m)?;
    if !x.derivatives.is_empty() {
        return rt_id("Control:ltiobject:ssdata1", "Improper state-space models (models with infinite gain at s,z=Inf) do not have an explicit representation. Use the \"dssdata\" command to retrieve their descriptor representation.");
    }
    Ok(x.model)
}

/// The E of models whose states follow each other, `None` when none of them has one.
pub(crate) fn joined_e(models: &[&Ss]) -> Option<Matrix> {
    models.iter().find(|m| m.e.is_some())?;
    let own: Vec<Cow<Matrix>> = models.iter().map(|m| m.e.as_ref().map_or_else(|| Cow::Owned(identity(m.order())), Cow::Borrowed)).collect();
    let n = models.iter().map(|m| m.order()).sum();
    let mut at = 0;
    let parts: Vec<_> = own.iter().map(|e| {
        at += e.rows();
        (at - e.rows(), at - e.rows(), e.as_ref())
    }).collect();
    Some(blocks(n, n, &parts))
}

/// e x' = a x + b u + b' u' + ..., where `b` has the coefficients of all the inputs, then those of
/// their derivatives and so on. An output is written in the same way, without `e`.
struct Equation<T> {
    e: Row<T>,
    a: Row<T>,
    b: Row<T>,
    /// The rounding error to expect in every entry of `e` and of `a`, if the states of the model
    /// have been mixed. It is relative to the largest entry of the equation.
    least: [f64; 2],
}

/// Coefficients of an equation.
struct Row<T> {
    v: Vec<T>,
    /// The largest size that each one has had, which tells what is a rounding error in it. The
    /// coefficients of a model may have very different sizes, also in the same equation.
    most: Vec<f64>,
}

impl<T: Num> Row<T> {
    fn new(v: Vec<T>) -> Row<T> {
        let most = v.iter().map(|x| x.abs()).collect();
        Row { v, most }
    }

    /// self -= f y, where `self` grows to the length of `y`.
    fn subtract(&mut self, f: T, y: &Row<T>) {
        let len = self.v.len().max(y.v.len());
        self.resize(len);
        let rounding = (8 + len) as f64 * f64::EPSILON;
        for (k, (x, most)) in self.v.iter_mut().zip(&mut self.most).enumerate().take(y.v.len()) {
            *most = most.max(f.abs() * y.most[k]);
            let d = x.sub(f.mul(y.v[k]));
            *x = if d.abs() <= rounding * *most { T::ZERO } else { d };
        }
    }

    fn scale(&mut self, f: T) {
        self.v.iter_mut().for_each(|v| *v = v.mul(f));
        self.most.iter_mut().for_each(|v| *v *= f.abs());
    }

    /// The same with `count` zeros before it.
    fn after(&self, count: usize) -> Row<T> {
        Row { v: [vec![T::ZERO; count], self.v.clone()].concat(), most: [vec![0.0; count], self.most.clone()].concat() }
    }

    fn resize(&mut self, len: usize) {
        self.v.resize(len, T::ZERO);
        self.most.resize(len, 0.0);
    }

    fn split_off(&mut self, at: usize) -> Row<T> {
        Row { v: self.v.split_off(at), most: self.most.split_off(at) }
    }

    fn remove(&mut self, s: usize) {
        self.v.remove(s);
        self.most.remove(s);
    }
}

/// The sum of the terms, without the rounding error that is left when they cancel.
pub(super) fn sum<T: Num>(terms: impl Iterator<Item = T>) -> T {
    let (sum, size) = terms.fold((T::ZERO, 0.0), |(s, size), v| (s.add(v), size + v.abs()));
    if sum.abs() <= 8.0 * f64::EPSILON * size { T::ZERO } else { sum }
}

/// x - y, without the rounding error that is left when they cancel.
pub(super) fn difference<T: Num>(x: T, y: T) -> T {
    let d = x.sub(y);
    if d.abs() <= 8.0 * f64::EPSILON * (x.abs() + y.abs()) { T::ZERO } else { d }
}

impl<T: Num> Equation<T> {
    fn new(e: Vec<T>, a: Vec<T>, b: Vec<T>) -> Equation<T> {
        let least = [&e, &a].map(|v| v.len() as f64 * f64::EPSILON * largest(v).0);
        Equation { e: Row::new(e), a: Row::new(a), b: Row::new(b), least }
    }

    fn subtract(&mut self, f: T, other: &Equation<T>) {
        if f != T::ZERO {
            self.e.subtract(f, &other.e);
            self.a.subtract(f, &other.a);
            self.b.subtract(f, &other.b);
            self.least = [0, 1].map(|k| self.least[k].max(f.abs() * other.least[k]));
        }
    }

    /// Takes the state `s` out with the equation 0 = a x + b u + ..., which has it.
    fn eliminate(&mut self, s: usize, by: &Equation<T>, inputs: usize) {
        if self.a.v[s] != T::ZERO {
            let f = self.a.v[s].div(by.a.v[s]);
            self.a.subtract(f, &by.a);
            self.b.subtract(f, &by.b);
            self.least[1] = self.least[1].max(f.abs() * by.least[1]);
        }
        if self.e.v[s] != T::ZERO {
            // The derivative of that equation: 0 = a x' + b u' + ...
            let f = self.e.v[s].div(by.a.v[s]);
            self.e.subtract(f, &by.a);
            self.b.subtract(T::ZERO.sub(f), &by.b.after(inputs));
            self.least[0] = self.least[0].max(f.abs() * by.least[1]);
        }
        self.e.remove(s);
        self.a.remove(s);
    }
}

/// The largest entry and its position.
fn largest<T: Num>(v: &[T]) -> (f64, usize) {
    v.iter().enumerate().fold((0.0, 0), |best, (k, x)| if x.abs() > best.0 { (x.abs(), k) } else { best })
}

fn solved<'a, T: Num>(m: &Ss, e: &Matrix) -> R<Explicit<'a>> {
    if !m.is_finite() {
        return rt("The matrices of the model must not contain NaN or Inf.");
    }
    let (n, ny, nu) = (m.order(), m.d.rows(), m.d.cols());
    let rows = |m: &Matrix| -> Vec<Vec<T>> {
        let v = T::entries(m);
        (0..m.rows()).map(|i| (0..m.cols()).map(|j| v[i + j * m.rows()]).collect()).collect()
    };
    // Which coefficients are only rounding depends on the units of the states and of the equations.
    let parts = separate(&rows(e), &rows(&m.a));
    let (own, mut units) = scales(&rows(e), &rows(&m.a), &parts);
    let scaled = |x: &Matrix, own: &[f64]| -> Vec<Vec<T>> {
        rows(x).into_iter().zip(own).map(|(row, r)| row.into_iter().zip(&units).map(|(v, unit)| v.times(r * unit)).collect()).collect()
    };
    let equations = |e: Vec<Vec<T>>, a: &Matrix, b: &Matrix, own: &[f64]| -> Vec<Equation<T>> {
        let b = rows(b).into_iter().zip(own).map(|(row, r)| row.into_iter().map(|v| v.times(*r)).collect());
        e.into_iter().zip(scaled(a, own)).zip(b).map(|((e, a), b)| Equation::new(e, a, b)).collect()
    };
    let mut scaled_e = scaled(e, &own);
    let least = rounding_of(&scaled_e, &parts);
    for (row, least) in scaled_e.iter_mut().zip(least) {
        row.iter_mut().filter(|v| v.abs() <= least).for_each(|v| *v = T::ZERO);
    }
    let mut states = equations(scaled_e, &m.a, &m.b, &own);
    let mut outputs = equations(vec![vec![T::ZERO; n]; ny], &m.c, &m.d, &vec![1.0; ny]);
    let pivots = loop {
        let pivots = triangular(&mut states);
        if pivots.len() == states.len() {
            break pivots;
        }
        // The equations without a pivot are algebraic.
        while states.len() > pivots.len() {
            let by = states.pop().expect("there is an equation left");
            let (size, mut s) = largest(&by.a.v);
            if size == 0.0 {
                return rt("The model has no response of its own: s*E-A is singular for every s.");
            }
            // A state without a derivative is better, unless its coefficient is much smaller: it
            // adds no derivative of this equation to the others.
            let free = |k: usize| states.iter().all(|q| q.e.v[k] == T::ZERO);
            let own = by.a.v.iter().enumerate().map(|(k, v)| if free(k) { *v } else { T::ZERO });
            let (still, k) = largest(&own.collect::<Vec<T>>());
            if still >= 1e-3 * size {
                s = k;
            }
            states.iter_mut().chain(&mut outputs).for_each(|q| q.eliminate(s, &by, nu));
            units.remove(s);
        }
    };
    // Backwards, so that each equation gives the derivative of one state.
    for k in (0..pivots.len()).rev() {
        let (above, from) = states.split_at_mut(k);
        let (own, s) = (&mut from[0], pivots[k]);
        let f = T::ONE.div(own.e.v[s]);
        [&mut own.e, &mut own.a, &mut own.b].into_iter().for_each(|row| row.scale(f));
        own.least = own.least.map(|v| v * f.abs());
        above.iter_mut().for_each(|q| q.subtract(q.e.v[s], own));
    }
    let n = pivots.len();
    let mut dynamics: Vec<Option<Equation<T>>> = (0..n).map(|_| None).collect();
    for (q, s) in states.into_iter().zip(pivots) {
        dynamics[s] = Some(q);
    }
    let mut all: Vec<Equation<T>> = dynamics.into_iter().flatten().chain(outputs).collect();
    // With z = x - B1 u, x' = A x + B u + B1 u' becomes z' = A z + (B + A B1) u, and y has C B1 u more.
    let orders = all.iter().map(|q| q.b.v.len()).max().unwrap_or(nu) / nu.max(1);
    all.iter_mut().for_each(|q| q.b.resize(orders * nu));
    for k in (1..orders).rev() {
        let top: Vec<Row<T>> = all[..n].iter_mut().map(|q| q.b.split_off(k * nu)).collect();
        for q in &mut all {
            for (x, top) in q.a.v.iter().zip(&top).filter(|(x, _)| **x != T::ZERO) {
                q.b.subtract(T::ZERO.sub(*x), &top.after((k - 1) * nu));
            }
        }
    }
    // Back to the units of the model.
    for (i, q) in all.iter_mut().enumerate() {
        let own = units.get(i).copied().unwrap_or(1.0);
        q.a.v.iter_mut().zip(&units).for_each(|(v, unit)| *v = v.times(own / unit));
        q.b.v.iter_mut().for_each(|v| *v = v.times(own));
    }
    let (a, b): (Vec<Vec<T>>, Vec<Vec<T>>) = all.into_iter().map(|q| (q.a.v, q.b.v)).unzip();
    let ((a, c), (b, d)) = (a.split_at(n), b.split_at(n));
    let used = d.iter().flat_map(|v| v.iter().rposition(|x| *x != T::ZERO)).max().map_or(1, |at| at / nu + 1);
    let matrix = |cols: usize, rows: &[Vec<T>], from: usize| T::matrix(rows.len(), cols, (from..from + cols).flat_map(|j| rows.iter().map(move |r| r[j])).collect());
    let model = Ss { a: matrix(n, a, 0), b: matrix(nu, b, 0), c: matrix(n, c, 0), d: matrix(nu, d, 0), e: None, ts: m.ts };
    Ok(Explicit { model: Cow::Owned(model), derivatives: (1..used).map(|k| matrix(nu, d, k * nu)).collect() })
}

/// For each equation, a number for the group of equations that share states with it, directly or
/// through others.
fn separate<T: Num>(e: &[Vec<T>], a: &[Vec<T>]) -> Vec<usize> {
    let n = a.len();
    let mut parts: Vec<usize> = (0..n).collect();
    let mut changed = true;
    while changed {
        changed = false;
        for j in 0..n {
            let with = |i: usize| e[i][j] != T::ZERO || a[i][j] != T::ZERO;
            let first = (0..n).filter(|&i| with(i)).map(|i| parts[i]).min();
            for i in (0..n).filter(|&i| with(i)) {
                changed |= Some(parts[i]) != first;
                parts[i] = first.unwrap_or(parts[i]);
            }
        }
    }
    parts
}

/// For each equation, the rounding error of the largest entry of E in its group. An entry that is
/// as small is a zero of E after a change of states.
fn rounding_of<T: Num>(e: &[Vec<T>], parts: &[usize]) -> Vec<f64> {
    let size = |part: usize| e.iter().zip(parts).filter(|(_, own)| **own == part).fold(0.0, |s: f64, (row, _)| s.max(largest(row).0));
    parts.iter().map(|part| 4.0 * e.len() as f64 * f64::EPSILON * size(*part)).collect()
}

/// Powers of two for the equations and for the states that bring the entries of A near one, and
/// those of E near one number, by least squares on their logarithms (Ward, "Balancing the
/// generalized eigenvalue problem", SIAM Journal on Scientific and Statistical Computing 2, 1981).
/// The entries that may be only rounding do not count.
fn scales<T: Num>(e: &[Vec<T>], a: &[Vec<T>], parts: &[usize]) -> (Vec<f64>, Vec<f64>) {
    let n = a.len();
    let rounding = 4.0 * n as f64 * f64::EPSILON;
    let of_e = rounding_of(e, parts);
    let across: Vec<f64> = a.iter().map(|row| rounding * largest(row).0).collect();
    let down: Vec<f64> = (0..n).map(|j| rounding * a.iter().fold(0.0, |s: f64, row| s.max(row[j].abs()))).collect();
    let all: Vec<(usize, usize, f64, bool)> = (0..n * n).flat_map(|k| {
        let (i, j) = (k / n, k % n);
        let (e, a) = (e[i][j].abs(), a[i][j].abs());
        let counted = [(e, e > of_e[i], true), (a, a > across[i].min(down[j]), false)];
        counted.into_iter().filter(|entry| entry.1).map(move |(v, _, of_e)| (i, j, v.log2(), of_e))
    }).collect();
    // The logarithms for the equations, for the states, and the one for the whole of E.
    let mut x = vec![0.0; 2 * n + 1];
    for _ in 0..100 {
        let mut change = 0.0f64;
        // Each group in turn takes its best values for those of the others.
        for group in 0..3 {
            let mut sums = vec![(0.0, 0.0); 2 * n + 1];
            for &(i, j, v, of_e) in &all {
                let k = [i, n + j, 2 * n][group];
                if group < 2 || of_e {
                    let rest = v + x[i] + x[n + j] + if of_e { x[2 * n] } else { 0.0 };
                    sums[k] = (sums[k].0 + rest, sums[k].1 + 1.0);
                }
            }
            for (x, (sum, count)) in x.iter_mut().zip(sums).filter(|(_, (_, count))| *count > 0.0) {
                *x -= sum / count;
                change = change.max((sum / count).abs());
            }
        }
        if change < 0.1 {
            break;
        }
    }
    let powers = |x: &[f64]| x.iter().map(|v| 2f64.powi(v.round() as i32)).collect();
    (powers(&x[..n]), powers(&x[n..2 * n]))
}

/// Gaussian elimination on E with the largest pivots. Gives the state of the pivot of each of the
/// first equations; the others have no E left.
fn triangular<T: Num>(states: &mut [Equation<T>]) -> Vec<usize> {
    let mut pivots = Vec::with_capacity(states.len());
    for k in 0..states.len() {
        states[k..].iter_mut().filter(|q| largest(&q.e.v).0 <= q.least[0]).for_each(|q| q.e.v.fill(T::ZERO));
        let each = states[k..].iter().map(|q| largest(&q.e.v));
        let (row, (size, s)) = each.enumerate().fold((0, (0.0, 0)), |best, one| if one.1 .0 > best.1 .0 { one } else { best });
        if size == 0.0 {
            break;
        }
        states.swap(k, k + row);
        let (done, rest) = states.split_at_mut(k + 1);
        let own = &done[k];
        for q in rest {
            q.subtract(q.e.v[s].div(own.e.v[s]), own);
            // It is zero for certain, so nothing of it goes into the other rows.
            (q.e.v[s], q.e.most[s]) = (T::ZERO, 0.0);
        }
        pivots.push(s);
    }
    pivots
}
