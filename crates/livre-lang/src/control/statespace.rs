//! State-space models (`ss`): the methods `ssdata` and `ss2ss`, their poles, zeros and values, and
//! the conversions to and from the other classes.
//!
//! A transfer function becomes a companion form, straight from its coefficients, and a zpk a
//! chain of sections of one or two poles, straight from its factors. In the other direction the
//! poles are the eigenvalues of A, and the zeros of a channel those of a smaller matrix, so no
//! polynomial is formed either.

use super::analysis::{factored_at, factored_dc_gain};
use super::class::{matrix_of, ss_value};
use super::convert::{expand, ss_of};
use super::descriptor::{explicit, without_e, Explicit};
use super::errors;
use super::model::{is_zero, real_factors, shared_states, without_leading_zeros, Model, Poly, Sharing, Ss, Tf, Variable, Zpk, ONE, ZERO};
use super::ss_zeros::zeros_and_gain;
use crate::builtins_matfun::eig_values;
use crate::cplx::C;
use crate::error::{rt, rt_id, LangError};
use crate::ops::{matmul_any, solve_any, take_warnings};
use crate::signal::lapack_eig;
use crate::value::*;
use std::borrow::Cow;

type R<T> = Result<T, LangError>;

/// The methods implemented here.
pub(crate) const METHODS: &[&str] = &["ssdata", "ss2ss"];

pub(crate) fn method(which: &str, m: Model, rest: &[Value]) -> R<Vec<Value>> {
    match (which, m, rest) {
        ("ssdata", m, []) => {
            let Ss { a, b, c, d, ts, .. } = without_e(&ss_of(m)?)?.into_owned();
            Ok([a, b, c, d].into_iter().map(Value::Num).chain([Value::num(ts)]).collect())
        }
        ("ssdata", ..) => rt("The options of ssdata are not supported yet."),
        (_, Model::Ss(m), [Value::Num(t)]) => Ok(vec![ss_value(&transformed(&m, t)?)]),
        (_, Model::Ss(_), []) => errors::too_few_inputs(),
        (_, Model::Ss(_), _) => wrong_transformation(),
        (_, m, _) => errors::wrong_class(which, if matches!(m, Model::Zpk(_)) { "zpk" } else { "tf" }),
    }
}

fn wrong_transformation<T>() -> R<T> {
    rt_id("Control:transformation:ss2ss1", "The second input argument of the \"ss2ss\" command must be a square invertible matrix with as many rows as states.")
}

/// The same model in the states T x.
fn transformed(m: &Ss, t: &Matrix) -> R<Ss> {
    let n = m.order();
    if !t.is_2d() || t.kind == Kind::Char || (t.rows(), t.cols()) != (n, n) {
        return wrong_transformation();
    }
    // T A, C and T E are divided by T together, with one factorization.
    let (ta, ny) = (matmul_any(t, &m.a)?, m.c.rows());
    let te = m.e.as_ref().map(|e| matmul_any(t, e)).transpose()?;
    let rows = n + ny + if te.is_some() { n } else { 0 };
    let stacked = built(n, rows, |j, i| match (i, &te) {
        (i, _) if i < n => at(&ta, i, j),
        (i, Some(te)) if i >= n + ny => at(te, i - n - ny, j),
        _ => at(&m.c, i - n, j),
    });
    let x = solve_any(&t.transpose(), &stacked)?;
    if !take_warnings().is_empty() || !is_finite(&x) {
        return rt_id("Control:transformation:ss2ss2", "The similarity transformation T is singular to working precision.");
    }
    let e = te.map(|_| built(n, n, |i, j| at(&x, j, n + ny + i)));
    Ok(Ss { a: built(n, n, |i, j| at(&x, j, i)), b: matmul_any(t, &m.b)?, c: built(ny, n, |i, j| at(&x, j, n + i)), d: m.d.clone(), e, ts: m.ts })
}

pub(super) fn at(m: &Matrix, i: usize, j: usize) -> C {
    let k = i + j * m.rows();
    C::new(m.data[k], m.im_at(k))
}

/// The matrix with these entries, by columns.
fn full(rows: usize, cols: usize, v: &[C]) -> Matrix {
    match matrix_of(rows, cols, v) {
        Value::Num(m) => m,
        _ => unreachable!("a matrix is numeric"),
    }
}

pub(super) fn built(rows: usize, cols: usize, entry: impl Fn(usize, usize) -> C) -> Matrix {
    let v: Vec<C> = (0..rows * cols).map(|k| entry(k % rows, k / rows)).collect();
    full(rows, cols, &v)
}

pub(crate) fn is_finite(m: &Matrix) -> bool {
    m.data.iter().chain(m.im.iter().flatten()).all(|v| v.is_finite())
}

// ---- poles and values ----------------------------------------------------------------------

/// The eigenvalues of a square matrix, those of a real one in the order MATLAB gives them.
pub(super) fn eigenvalues(a: &Matrix) -> R<Vec<C>> {
    if !is_finite(a) {
        return rt("The matrices of the model must not contain NaN or Inf.");
    }
    if a.is_empty() {
        return Ok(Vec::new());
    }
    if !a.is_complex() {
        if let Some(e) = lapack_eig::eigenvalues(a.rows(), &a.data) {
            return Ok(e.into_iter().map(|(re, im)| C::new(re, im)).collect());
        }
    }
    // The sizes of the states do not matter in the other methods, which `eig_values` does not know.
    let mut own = <C as Num>::entries(a);
    balance(&mut own, a.rows());
    let Value::Num(e) = eig_values(&C::matrix(a.rows(), a.rows(), own))? else { unreachable!("eigenvalues are numeric") };
    Ok((0..e.numel()).map(|k| C::new(e.data[k], e.im_at(k))).collect())
}

pub(crate) fn poles(m: &Ss) -> R<Vec<C>> {
    eigenvalues(&explicit(m)?.model.a)
}

/// C (x E - A)^-1 B + D at a point, which may be infinite.
pub(crate) fn value_at(m: &Ss, x: C) -> R<Matrix> {
    match resolvent(m, x)? {
        Some(v) => Ok(v),
        // A pole of some channel, but perhaps not of all of them.
        None => per_channel(m, x, factored_at),
    }
}

/// The same as `evalfr` gives it: at a pole every channel is infinite, as in MATLAB.
pub(crate) fn evaluated(m: &Ss, x: C) -> R<Matrix> {
    match resolvent(m, x)? {
        Some(v) => Ok(v),
        None if x.abs().is_nan() => per_channel(m, x, factored_at),
        // Not when it is singular at every point, which is an error.
        None => explicit(m).map(|_| infinite(m)),
    }
}

/// A matrix of the size of D with an infinite value for every channel.
fn infinite(m: &Ss) -> Matrix {
    built(m.d.rows(), m.d.cols(), |_, _| C::new(f64::INFINITY, 0.0))
}

/// The value at s = 0 or z = 1, without the zeros and poles of a channel that cancel there.
pub(crate) fn dc_gain(m: &Ss) -> R<Matrix> {
    if m.order() == 0 && m.d.data.iter().any(|v| v.is_nan()) {
        // The inverse of a singular model.
        return Ok(infinite(m));
    }
    let x = if m.ts == 0.0 { ZERO } else { ONE };
    match resolvent(m, x)? {
        Some(v) => Ok(v),
        None => per_channel(m, x, |z, p, k, _| factored_dc_gain(z, p, k, m.ts)),
    }
}

/// The value at `x`, or `None` when it is a pole.
fn resolvent(m: &Ss, x: C) -> R<Option<Matrix>> {
    let n = m.order();
    if n == 0 || (m.e.is_none() && x.abs().is_infinite()) {
        return Ok(Some(m.d.clone()));
    }
    if x.abs().is_infinite() {
        let Explicit { model, derivatives } = explicit(m)?;
        // As in MATLAB, every channel is infinite when one of them is.
        return Ok(Some(if derivatives.is_empty() { model.d.clone() } else { infinite(m) }));
    }
    let states = solve_any(&shifted(m, x), &m.b)?;
    if !take_warnings().is_empty() || !is_finite(&states) {
        return Ok(None);
    }
    let v = matmul_any(&m.c, &states)?;
    let (ny, nu) = (m.d.rows(), m.d.cols());
    Ok(Some(built(ny, nu, |i, j| at(&v, i, j).add(at(&m.d, i, j)))))
}

/// x E - A.
fn shifted(m: &Ss, x: C) -> Matrix {
    let n = m.order();
    if let Some(e) = &m.e {
        return built(n, n, |i, j| x.mul(at(e, i, j)).sub(at(&m.a, i, j)));
    }
    let mut shifted = Matrix::complex(vec![n, n], m.a.data.iter().map(|v| -v).collect(), (0..n * n).map(|k| -m.a.im_at(k)).collect());
    for i in 0..n {
        shifted.data[i * (n + 1)] += x.re;
    }
    if x.im != 0.0 {
        let im = shifted.im.get_or_insert_with(|| vec![0.0; n * n]);
        (0..n).for_each(|i| im[i * (n + 1)] += x.im);
    }
    shifted
}

/// The value of every channel from its factors, where `x` is a pole. The zeros and poles that are
/// `x` to rounding are taken as equal to it.
fn per_channel(m: &Ss, x: C, value: impl Fn(&[C], &[C], C, C) -> C) -> R<Matrix> {
    let f = to_zpk(m)?;
    let v: Vec<C> = f.k.iter().zip(f.z.iter().zip(&f.p)).enumerate().map(|(k, (gain, (z, p)))| {
        // Every channel has its own size, which that of the others must not hide.
        let own = one_channel(m, k % f.ny, k / f.ny).a;
        let near = m.order() as f64 * f64::EPSILON * own.data.iter().chain(own.im.iter().flatten()).fold(x.abs(), |s, v| s.max(v.abs()));
        let snapped = |roots: &[C]| roots.iter().map(|r| if r.sub(x).abs() <= near { x } else { *r }).collect::<Vec<_>>();
        if is_zero(gain) { ZERO } else { value(&snapped(z), &snapped(p), *gain, x) }
    }).collect();
    Ok(full(f.ny, f.nu, &v))
}

// ---- to zeros, poles and gains -------------------------------------------------------------

/// The real or the complex numbers, so that a real model needs no complex arithmetic.
pub(super) trait Num: Copy + PartialEq {
    const ZERO: Self;
    const ONE: Self;
    fn add(self, o: Self) -> Self;
    fn sub(self, o: Self) -> Self;
    fn mul(self, o: Self) -> Self;
    fn div(self, o: Self) -> Self;
    fn conj(self) -> Self;
    fn abs(self) -> f64;
    fn times(self, f: f64) -> Self;
    fn complex(self) -> C;
    fn entries(m: &Matrix) -> Vec<Self>;
    fn matrix(rows: usize, cols: usize, v: Vec<Self>) -> Matrix;
}

impl Num for f64 {
    const ZERO: f64 = 0.0;
    const ONE: f64 = 1.0;
    fn add(self, o: f64) -> f64 {
        self + o
    }
    fn sub(self, o: f64) -> f64 {
        self - o
    }
    fn mul(self, o: f64) -> f64 {
        self * o
    }
    fn div(self, o: f64) -> f64 {
        self / o
    }
    fn conj(self) -> f64 {
        self
    }
    fn abs(self) -> f64 {
        f64::abs(self)
    }
    fn times(self, f: f64) -> f64 {
        self * f
    }
    fn complex(self) -> C {
        C::new(self, 0.0)
    }
    fn entries(m: &Matrix) -> Vec<f64> {
        m.data.clone()
    }
    fn matrix(rows: usize, cols: usize, v: Vec<f64>) -> Matrix {
        Matrix::new(rows, cols, v)
    }
}

impl Num for C {
    const ZERO: C = ZERO;
    const ONE: C = ONE;
    fn add(self, o: C) -> C {
        C::add(self, o)
    }
    fn sub(self, o: C) -> C {
        C::sub(self, o)
    }
    fn mul(self, o: C) -> C {
        C::mul(self, o)
    }
    fn div(self, o: C) -> C {
        C::div(self, o)
    }
    fn conj(self) -> C {
        C::conj(self)
    }
    fn abs(self) -> f64 {
        C::abs(self)
    }
    fn times(self, f: f64) -> C {
        C::new(self.re * f, self.im * f)
    }
    fn complex(self) -> C {
        self
    }
    fn entries(m: &Matrix) -> Vec<C> {
        super::class::entries(m)
    }
    fn matrix(rows: usize, cols: usize, v: Vec<C>) -> Matrix {
        full(rows, cols, &v)
    }
}

/// The zeros, poles and gain of every channel.
pub(crate) fn to_zpk(m: &Ss) -> R<Zpk> {
    if m.is_real() { channels::<f64>(m) } else { channels::<C>(m) }
}

fn channels<T: Num>(whole: &Ss) -> R<Zpk> {
    let x = explicit(whole)?;
    let m = &*x.model;
    let more: Vec<Vec<T>> = x.derivatives.iter().map(T::entries).collect();
    let (n, ny, nu) = (m.order(), m.d.rows(), m.d.cols());
    let (a, b, c, d) = (T::entries(&m.a), T::entries(&m.b), T::entries(&m.c), T::entries(&m.d));
    let linked = |from: usize, to: usize| a[to + from * n] != T::ZERO;
    // A channel only has the states that its input reaches and that reach its output.
    let driven: Vec<Vec<bool>> = (0..nu).map(|j| reached((0..n).map(|s| b[s + j * n] != T::ZERO).collect(), linked)).collect();
    let seen: Vec<Vec<bool>> = (0..ny).map(|i| reached((0..n).map(|s| c[i + s * ny] != T::ZERO).collect(), |from, to| linked(to, from))).collect();
    let mut out = Zpk { ny, nu, z: Vec::new(), p: Vec::new(), k: Vec::new(), variable: Variable::default_for(m.ts), ts: m.ts };
    // The poles are the costly part, so channels with the same states share them.
    let mut known: Vec<(Vec<usize>, Vec<C>)> = Vec::new();
    for j in 0..nu {
        for i in 0..ny {
            let states: Vec<usize> = (0..n).filter(|&s| driven[j][s] && seen[i][s]).collect();
            let own: Vec<T> = states.iter().flat_map(|&q| states.iter().map(move |&p| (p, q))).map(|(p, q)| a[p + q * n]).collect();
            let poles = match known.iter().find(|(s, _)| *s == states) {
                Some((_, poles)) => poles.clone(),
                None => {
                    let poles = eigenvalues(&T::matrix(states.len(), states.len(), own.clone()))?;
                    known.push((states.clone(), poles.clone()));
                    poles
                }
            };
            let (input, output) = (states.iter().map(|&s| b[s + j * n]).collect(), states.iter().map(|&s| c[i + s * ny]).collect());
            let direct: Vec<T> = [d[i + j * ny]].into_iter().chain(more.iter().map(|d| d[i + j * ny])).collect();
            let (zeros, gain) = zeros_and_gain(own, input, output, &direct, || Cow::Owned(one_channel(whole, i, j)))?;
            // A channel that is zero has no dynamics.
            out.p.push(if is_zero(&gain) { Vec::new() } else { poles });
            out.z.push(zeros);
            out.k.push(gain);
        }
    }
    Ok(out)
}

/// The model from the input `j` to the output `i`, with the states that it uses.
fn one_channel(m: &Ss, i: usize, j: usize) -> Ss {
    let only = |k: usize, count: usize| (0..count).map(|l| l == k).collect::<Vec<_>>();
    let used = used_states(m, &only(i, m.d.rows()), &only(j, m.d.cols()));
    let n = used.len();
    let own = |x: &Matrix| built(n, n, |p, q| at(x, used[p], used[q]));
    Ss { a: own(&m.a), b: built(n, 1, |p, _| at(&m.b, used[p], j)), c: built(1, n, |_, q| at(&m.c, i, used[q])), d: built(1, 1, |_, _| at(&m.d, i, j)), e: m.e.as_ref().map(own), ts: m.ts }
}

/// The states that some of these inputs reach and that reach some of these outputs.
pub(super) fn used_states(m: &Ss, outputs: &[bool], inputs: &[bool]) -> Vec<usize> {
    let n = m.order();
    let linked = |from: usize, to: usize| match &m.e {
        None => !is_zero(&at(&m.a, to, from)),
        // An equation does not belong to one state, so states in the same equation stay together.
        Some(e) => [&m.a, e].iter().any(|x| !is_zero(&at(x, to, from)) || !is_zero(&at(x, from, to))),
    };
    let first = |s: usize| (0..m.d.cols()).any(|j| inputs[j] && !is_zero(&at(&m.b, s, j)));
    let last = |s: usize| (0..m.d.rows()).any(|i| outputs[i] && !is_zero(&at(&m.c, i, s)));
    let driven = reached((0..n).map(first).collect(), linked);
    let seen = reached((0..n).map(last).collect(), |from, to| linked(to, from));
    (0..n).filter(|&s| driven[s] && seen[s]).collect()
}

/// The states that can be reached from the marked ones.
fn reached(mut marked: Vec<bool>, linked: impl Fn(usize, usize) -> bool) -> Vec<bool> {
    let mut open: Vec<usize> = (0..marked.len()).filter(|&s| marked[s]).collect();
    while let Some(from) = open.pop() {
        for to in 0..marked.len() {
            if !marked[to] && linked(from, to) {
                marked[to] = true;
                open.push(to);
            }
        }
    }
    marked
}

/// `[z,k]` of a model with one input and one output.
pub(crate) fn zeros(m: &Ss) -> R<(Vec<C>, C)> {
    fn of<T: Num>(m: &Ss) -> R<(Vec<C>, C)> {
        let x = explicit(m)?;
        let own = &*x.model;
        let direct: Vec<T> = [&own.d].into_iter().chain(&x.derivatives).map(|d| T::entries(d)[0]).collect();
        zeros_and_gain(T::entries(&own.a), T::entries(&own.b), T::entries(&own.c), &direct, || Cow::Borrowed(m))
    }
    if m.is_real() { of::<f64>(m) } else { of::<C>(m) }
}

/// The same model in states of similar sizes.
#[allow(clippy::type_complexity)]
pub(super) fn scaled<T: Num>(a: Vec<T>, b: Vec<T>, c: Vec<T>) -> R<(Vec<T>, Vec<T>, Vec<T>)> {
    let n = b.len();
    if n == 0 {
        return Ok((a, b, c));
    }
    // Scaling the last row and column too changes b and c, but not the product of their sizes.
    let mut whole = Vec::with_capacity((n + 1) * (n + 1));
    for (col, last) in a.chunks_exact(n).zip(c).chain([(b.as_slice(), T::ZERO)]) {
        whole.extend_from_slice(col);
        whole.push(last);
    }
    if whole.iter().any(|v| !v.abs().is_finite()) {
        return rt("The matrices of the model must not contain NaN or Inf.");
    }
    balance(&mut whole, n + 1);
    let cols = || whole.chunks_exact(n + 1);
    let a = cols().take(n).flat_map(|col| col[..n].iter().copied()).collect();
    Ok((a, whole[n * (n + 1)..][..n].to_vec(), cols().take(n).map(|col| col[n]).collect()))
}

/// Replaces a matrix by T\A*T, where T is a diagonal matrix of powers of two that gives each row
/// about the size of the column of the same number (Parlett and Reinsch, "Balancing a matrix for
/// calculation of eigenvalues and eigenvectors", Numerische Mathematik 13, 1969). Gives the
/// diagonal of T.
pub(super) fn balance<T: Num>(a: &mut [T], n: usize) -> Vec<f64> {
    let largest = a.iter().fold(0.0, |s: f64, v| s.max(v.abs()));
    let mut scale = vec![1.0; n];
    if largest == 0.0 {
        return scale;
    }
    // Only the squares of the relative sizes matter until the end.
    let mut sizes: Vec<f64> = a.iter().map(|v| (v.abs() / largest).powi(2)).collect();
    let mut changed = true;
    while changed {
        changed = false;
        for i in 0..n {
            let col: f64 = sizes[i * n..(i + 1) * n].iter().sum();
            let row: f64 = sizes[i..].iter().step_by(n).sum();
            // A state apart from the others has no size to follow.
            let alone = |first: usize, step: usize| (0..n).all(|k| k == i || sizes[first + k * step] == 0.0);
            if alone(i * n, 1) || alone(i, n) {
                continue;
            }
            let (mut c, mut r, mut f) = (col, row, 1.0);
            while c < r / 4.0 {
                (c, r, f) = (c * 4.0, r / 4.0, f * 2.0);
            }
            while c / 4.0 >= r {
                (c, r, f) = (c / 4.0, r * 4.0, f / 2.0);
            }
            if f == 1.0 || c.sqrt() + r.sqrt() >= 0.95 * (col.sqrt() + row.sqrt()) {
                continue;
            }
            changed = true;
            scale[i] *= f;
            sizes[i..].iter_mut().step_by(n).for_each(|v| *v /= f * f);
            sizes[i * n..(i + 1) * n].iter_mut().for_each(|v| *v *= f * f);
        }
    }
    for (col, t) in a.chunks_exact_mut(n).zip(&scale) {
        col.iter_mut().zip(&scale).for_each(|(v, s)| *v = v.times(t / s));
    }
    scale
}

pub(super) fn norm<T: Num>(v: &[T]) -> f64 {
    let largest = v.iter().fold(0.0, |s: f64, x| s.max(x.abs()));
    if largest == 0.0 { 0.0 } else { largest * v.iter().map(|x| (x.abs() / largest).powi(2)).sum::<f64>().sqrt() }
}

/// The reflection H = I - f v v' for which `row` H is zero except for its last entry, which is
/// also given. No reflection when that is already so.
pub(super) fn reflector<T: Num>(row: &[T]) -> (Option<(Vec<T>, f64)>, T) {
    let (last, others) = row.split_last().expect("a row is not empty");
    if others.iter().all(|v| *v == T::ZERO) {
        return (None, *last);
    }
    let size = norm(row);
    // Scaled to a unit row, with the sign that does not cancel digits.
    let mut v: Vec<T> = row.iter().map(|x| x.conj().times(1.0 / size)).collect();
    let end = v[row.len() - 1];
    let shift = if end == T::ZERO { T::ONE } else { end.times(1.0 / end.abs()) };
    v[row.len() - 1] = end.add(shift);
    let f = 1.0 / (1.0 + end.abs());
    (Some((v, f)), shift.conj().times(-size))
}

/// H x for a column x.
pub(super) fn reflect<T: Num>(x: &mut [T], v: &[T], f: f64) {
    let s = x.iter().zip(v).fold(T::ZERO, |s, (x, v)| s.add(v.conj().mul(*x))).times(f);
    for (x, v) in x.iter_mut().zip(v) {
        *x = x.sub(v.mul(s));
    }
}

/// M H for the first rows and columns of a matrix with `ld` rows. The columns are as many as the
/// entries of `v`.
pub(super) fn reflect_rows<T: Num>(m: &mut [T], ld: usize, rows: usize, v: &[T], f: f64) {
    let mut s = vec![T::ZERO; rows];
    for (col, v) in m.chunks_exact(ld).zip(v) {
        s.iter_mut().zip(col).for_each(|(s, x)| *s = s.add(x.mul(*v)));
    }
    for (col, v) in m.chunks_exact_mut(ld).zip(v) {
        let w = v.conj().times(f);
        col.iter_mut().zip(&s).for_each(|(x, s)| *x = x.sub(s.mul(w)));
    }
}

// ---- from transfer functions and factors ---------------------------------------------------

/// States that one input drives and several outputs see, by columns: E x' = A x + b u, y = C x.
struct Block {
    a: Vec<C>,
    b: Vec<C>,
    /// One row for each output.
    c: Vec<Vec<C>>,
    /// The E of outputs that have derivatives of the input. They have no gain of their own.
    e: Option<Vec<C>>,
}

pub(crate) fn from_tf(m: &Tf) -> R<Ss> {
    let improper = |k: usize| is_zero(&m.den[k][0]);
    let d: Vec<C> = m.num.iter().zip(&m.den).map(|(n, d)| if is_zero(&d[0]) { ZERO } else { n[0].div(d[0]) }).collect();
    let order = |k: usize| if m.num[k].iter().all(is_zero) { 0 } else { m.den[k].len() - usize::from(!improper(k)) };
    // Improper channels have zeros before the coefficients of the denominator.
    let same = |k: usize, l: usize| without_leading_zeros(&m.den[k]) == without_leading_zeros(&m.den[l]);
    realized((m.ny, m.nu), m.ts, &d, order, same, |ks| {
        let nums: Vec<&[C]> = ks.iter().map(|&k| &m.num[k][..]).collect();
        let den = without_leading_zeros(&m.den[ks[0]]);
        if ks.iter().any(|&k| improper(k)) { derivatives(den, &nums) } else { companion(den, &nums) }
    })
}

pub(crate) fn from_zpk(m: &Zpk) -> R<Ss> {
    let improper = |k: usize| m.z[k].len() > m.p[k].len();
    let d: Vec<C> = m.k.iter().enumerate().map(|(k, gain)| if m.z[k].len() == m.p[k].len() { *gain } else { ZERO }).collect();
    let order = |k: usize| match (is_zero(&m.k[k]), improper(k)) {
        (true, _) => 0,
        (_, true) => m.z[k].len() + 1,
        _ => m.p[k].len(),
    };
    // Channels share their states when these are as many too.
    let same = |k: usize, l: usize| m.p[k] == m.p[l] && order(k) == order(l);
    realized((m.ny, m.nu), m.ts, &d, order, same, |ks| match ks {
        [k] => chain(&m.z[*k], &m.p[*k], m.k[*k]),
        // Outputs with the same poles share the states, which takes the coefficients.
        ks => {
            let p = &m.p[ks[0]];
            let len = m.z[ks[0]].len().max(p.len()) + 1;
            let nums: Vec<Poly> = ks.iter().map(|&k| expand(&m.z[k], m.k[k], len)).collect();
            let den = expand(p, ONE, p.len() + 1);
            let nums: Vec<&[C]> = nums.iter().map(|n| &n[..]).collect();
            if improper(ks[0]) {
                derivatives(&den, &nums)
            } else if p.iter().all(|p| p.im == 0.0) {
                shared_chain(p, &nums)
            } else {
                companion(&den, &nums)
            }
        }
    })
}

/// The model with the gains `d` and the states of each channel (`order`), which channels with the
/// same poles share (see `shared_states`).
fn realized(
    (ny, nu): (usize, usize),
    ts: f64,
    d: &[C],
    order: impl Fn(usize) -> usize,
    same: impl Fn(usize, usize) -> bool,
    block: impl Fn(&[usize]) -> Block,
) -> R<Ss> {
    let Sharing { by_rows, states: n, groups } = shared_states((ny, nu), order, same);
    let (mut a, mut b, mut c, mut d) = (vec![ZERO; n * n], vec![ZERO; n * nu], vec![ZERO; ny * n], d.to_vec());
    let mut e: Vec<C> = (0..n * n).map(|k| if k % n == k / n { ONE } else { ZERO }).collect();
    let mut singular = false;
    let mut at = 0;
    for ks in &groups {
        let own = shared_gain(block(ks));
        let size = own.b.len();
        // Along a row, the transpose of the block that would serve a column, from its last state to
        // the first one, which keeps a triangular A as it is.
        let place = |k: usize| at + if by_rows { size - 1 - k } else { k };
        for q in 0..size {
            for p in 0..size {
                let (row, col) = if by_rows { (q, p) } else { (p, q) };
                let to = place(row) + place(col) * n;
                a[to] = own.a[p + q * size];
                if let Some(own) = &own.e {
                    e[to] = own[p + q * size];
                }
            }
            let (i, j, s) = (ks[0] % ny, ks[0] / ny, place(q));
            if by_rows {
                c[i + s * ny] = own.b[q];
                ks.iter().zip(&own.c).for_each(|(k, row)| b[s + k / ny * n] = row[q]);
            } else {
                b[s + j * n] = own.b[q];
                ks.iter().zip(&own.c).for_each(|(k, row)| c[k % ny + s * ny] = row[q]);
            }
        }
        if own.e.is_some() {
            singular = true;
            ks.iter().for_each(|&k| d[k] = ZERO);
        }
        at += size;
    }
    Ok(Ss { a: full(n, n, &a), b: full(n, nu, &b), c: full(ny, n, &c), d: full(ny, nu, &d), e: singular.then(|| full(n, n, &e)), ts })
}

/// Splits the gain of a block between b and C with a power of two that gives them similar sizes.
fn shared_gain(mut m: Block) -> Block {
    let sum = |v: &mut dyn Iterator<Item = &C>| v.map(|x| x.abs()).sum::<f64>();
    let rows = m.c.iter().map(|row| sum(&mut row.iter()));
    let cols = (0..m.b.len()).map(|q| m.c.iter().map(|row| row[q].abs()).sum());
    let ratio = rows.chain(cols).fold(0.0, f64::max) / sum(&mut m.b.iter());
    if ratio > 0.0 && ratio.is_finite() {
        // Halves go away from zero, also with a rounding error in the ratio.
        let half = ratio.log2() * 0.5;
        let g = 2f64.powi((half + 1e-12f64.copysign(half)).round() as i32);
        m.b.iter_mut().for_each(|v| *v = v.times(g));
        m.c.iter_mut().flatten().for_each(|v| *v = v.times(1.0 / g));
    }
    m
}

/// The controllable companion form of numerators over one denominator, with scaled states.
fn companion(den: &[C], nums: &[&[C]]) -> Block {
    let n = den.len() - 1;
    let lead = den[0];
    let den: Vec<C> = den.iter().map(|v| v.div(lead)).collect();
    let mut a = vec![ZERO; n * n];
    for k in 0..n {
        a[k * n] = ZERO.sub(den[k + 1]);
        if k + 1 < n {
            a[k * n + k + 1] = ONE;
        }
    }
    let scale = balance(&mut a, n);
    let c = nums.iter().map(|num| (0..n).map(|k| num[k + 1].sub(den[k + 1].mul(num[0])).div(lead).times(scale[k] / scale[0])).collect()).collect();
    let mut b = vec![ZERO; n];
    b[0] = ONE;
    Block { a, b, c, e: None }
}

/// The same for numerators of which some have a higher degree n than the denominator. The states
/// are the derivatives of w from the n-th to w itself, where den(s) w = u: each one is the
/// derivative of the next one, and the last equation is den(s) w = u.
fn derivatives(den: &[C], nums: &[&[C]]) -> Block {
    let (lead, m) = (den[0], den.len() - 1);
    let n = nums.iter().map(|num| num.len()).max().unwrap_or(1);
    let (mut a, mut e, mut b) = (vec![ZERO; n * n], vec![ZERO; n * n], vec![ZERO; n]);
    for k in 0..n - 1 {
        a[k * (n + 1)] = ONE;
        e[k + (k + 1) * n] = ONE;
    }
    if m == 0 {
        // 0 = w - u.
        a[n * n - 1] = ONE;
        b[n - 1] = ZERO.sub(ONE);
    } else {
        e[n - 1 + (n - m) * n] = ONE;
        (1..=m).for_each(|k| a[n - 1 + (n - 1 - m + k) * n] = ZERO.sub(den[k].div(lead)));
        b[n - 1] = ONE;
    }
    let c = nums.iter().map(|num| [vec![ZERO; n - num.len()], num.iter().map(|v| v.div(lead)).collect()].concat()).collect();
    Block { a, b, c, e: Some(e) }
}

/// Numerators over the same real poles: a chain with one state for each pole, whose outputs are 1
/// over the last factors of the denominator.
fn shared_chain(p: &[C], nums: &[&[C]]) -> Block {
    let p = by_size(p);
    let n = p.len();
    // The numerators as sums of the products of the first factors, by repeated division.
    let mut c: Vec<Vec<C>> = nums.iter().map(|num| {
        let mut left = num.to_vec();
        p.iter().map(|p| {
            for k in 1..left.len() {
                left[k] = left[k].add(left[k - 1].mul(*p));
            }
            left.pop().unwrap_or(ZERO)
        }).collect()
    }).collect();
    // States for which the entries of C are near one.
    let mut scale = vec![1.0; n];
    for k in (0..n - 1).rev() {
        let size: f64 = c.iter().map(|row| row[k].abs()).sum();
        scale[k] = if size > 0.0 { 2f64.powi(size.log2().round() as i32) } else { scale[k + 1] };
    }
    c.iter_mut().for_each(|row| row.iter_mut().zip(&scale).for_each(|(v, s)| *v = v.times(1.0 / s)));
    let mut a = vec![ZERO; n * n];
    for k in 0..n {
        a[k * (n + 1)] = p[k];
        if k + 1 < n {
            a[k + (k + 1) * n] = C::new(scale[k] / scale[k + 1], 0.0);
        }
    }
    let mut b = vec![ZERO; n];
    b[n - 1] = ONE;
    Block { a, b, c, e: None }
}

/// The roots from the smallest to the largest one.
fn by_size(roots: &[C]) -> Vec<C> {
    let mut v = roots.to_vec();
    v.sort_by(|x, y| x.abs().total_cmp(&y.abs()));
    v
}

/// The poles and the zeros of a section of a chain.
pub(super) type Section = (Vec<C>, Vec<C>);

/// Sections of one or two poles, from the smallest poles to the largest ones, each with the
/// smallest zeros that are left. A real model has real sections. More zeros than poles give
/// derivatives, which come last.
pub(super) fn sections(z: &[C], p: &[C]) -> Vec<Section> {
    let (z, p) = (by_size(z), by_size(p));
    match (real_factors(&z), real_factors(&p)) {
        (Some(z), Some(p)) => real_sections(z.real, z.pairs, p.real, p.pairs),
        _ => (0..z.len().max(p.len())).map(|k| (p.get(k).copied().into_iter().collect(), z.get(k).copied().into_iter().collect())).collect(),
    }
}

/// The sections in series, the first one at the output. A is triangular but for the blocks of the
/// complex pairs.
fn chain(z: &[C], p: &[C], gain: C) -> Block {
    let sections = sections(z, p);
    let improper = z.len() > p.len();
    let n = z.len().max(p.len()) + usize::from(improper);
    let (mut a, mut b, mut c, mut e) = (vec![ZERO; n * n], vec![ZERO; n], vec![ZERO; n], vec![ZERO; n * n]);
    // How the output of the next section drives the states so far (`b`) and the output (`through`).
    let (mut through, mut first) = (gain, 0);
    for (p, z) in &sections {
        if z.len() > p.len() {
            // The output of the section is its first state, and its input the state after it.
            for i in 0..first {
                let at = i + first * n;
                a[at] = a[at].add(std::mem::replace(&mut b[i], ZERO));
            }
            c[first] = std::mem::replace(&mut through, ZERO);
            derivative_section(p, z, |i, j, v| a[first + i + (first + j) * n] = v, |i, j, v| e[first + i + (first + j) * n] = v);
            first += z.len();
            continue;
        }
        let end = first + p.len();
        let direct = if z.len() == p.len() { ONE } else { ZERO };
        let own = section(p, z, |i, j, v| a[first + i + (first + j) * n] = v);
        // Its input and its output share the size of the section.
        let size = norm(&own);
        let input = if size > 0.0 { size.sqrt() } else { 1.0 };
        for (k, v) in (first..end).zip(own) {
            let v = v.times(1.0 / input);
            (0..first).for_each(|i| a[i + k * n] = b[i].mul(v));
            c[k] = through.mul(v);
            e[k * (n + 1)] = ONE;
        }
        b[..first].iter_mut().for_each(|v| *v = v.mul(direct));
        b[end - 1] = C::new(input, 0.0);
        through = through.mul(direct);
        first = end;
    }
    if improper {
        // The last state is the input: 0 = x - u.
        a[n * n - 1] = ONE;
        b[n - 1] = ZERO.sub(ONE);
    }
    Block { a, b, c: vec![c], e: improper.then_some(e) }
}

/// The row c of a section with these poles and zeros, whose input only drives the last state. The
/// entries of its A that are not zero go to `set(i, j, value)`. The output is c times the states,
/// plus the input when there are as many zeros as poles.
fn section(p: &[C], z: &[C], mut set: impl FnMut(usize, usize, C)) -> Vec<C> {
    let numerator = |x: C| z.iter().fold(ONE, |v, z| v.mul(x.sub(*z)));
    let [p, q] = p else {
        set(0, 0, p[0]);
        return vec![if z.is_empty() { ONE } else { p[0].sub(z[0]) }];
    };
    let slope = match z {
        [] => ZERO,
        [_] => ONE,
        z => p.sub(z[0]).add(q.sub(z[1])),
    };
    if p.im == 0.0 {
        (set(0, 0, *p), set(0, 1, ONE), set(1, 1, *q));
        return vec![numerator(*p), slope];
    }
    // [re up; low re], where up*low = -im^2.
    let (re, im) = (C::new(p.re, 0.0), p.im.abs());
    let up = im.max(1.0);
    (set(0, 0, re), set(0, 1, C::new(up, 0.0)), set(1, 0, C::new(-im * (im / up), 0.0)), set(1, 1, re));
    let rest = if z.len() == 2 { numerator(re).sub(C::new(im * im, 0.0)) } else { numerator(re) };
    vec![rest.times(1.0 / up), slope]
}

/// The equations of a section with a zero more than poles, or with two and no poles. Its output is
/// its first state, and its input the state after its own ones.
fn derivative_section(p: &[C], z: &[C], mut a: impl FnMut(usize, usize, C), mut e: impl FnMut(usize, usize, C)) {
    if let [z] = z {
        // The derivative of the input x is y + z x.
        (a(0, 0, ONE), a(0, 1, *z), e(0, 1, ONE));
        return;
    }
    // With v the derivative of x: v' - (z1 + z2) v + z1 z2 x is y, or y' - p y with a pole p.
    let (sum, product) = (z[0].add(z[1]), z[0].mul(z[1]));
    a(0, 0, p.first().map_or(ONE, |p| ZERO.sub(*p)));
    if !p.is_empty() {
        e(0, 0, ZERO.sub(ONE));
    }
    (a(0, 1, sum), a(0, 2, ZERO.sub(product)), e(0, 1, ONE));
    (a(1, 1, ONE), e(1, 2, ONE));
}

/// The sections of a real model. Complex zeros go to a complex pair of poles, else to two real
/// ones, and what is left has more zeros than poles.
fn real_sections(z: Vec<f64>, z_pairs: Vec<C>, p: Vec<f64>, p_pairs: Vec<C>) -> Vec<Section> {
    let both = |r: C| vec![r, r.conj()];
    let mut p: std::collections::VecDeque<C> = p.into_iter().map(|v| C::new(v, 0.0)).collect();
    let mut sections: Vec<Section> = p_pairs.into_iter().map(|r| (both(r), Vec::new())).collect();
    let pairs = sections.len();
    let mut derivatives: Vec<Section> = Vec::new();
    for (k, r) in z_pairs.into_iter().enumerate() {
        if k < pairs {
            sections[k].1 = both(r);
            continue;
        }
        let poles: Vec<C> = (0..2).filter_map(|_| p.pop_front()).collect();
        if poles.len() == 2 { sections.push((poles, both(r))) } else { derivatives.push((poles, both(r))) }
    }
    sections.extend(p.into_iter().map(|p| (vec![p], Vec::new())));
    sections.sort_by(|x, y| x.0[0].abs().total_cmp(&y.0[0].abs()));
    // One real zero for each section, and then a second one for the complex poles.
    let mut z = z.into_iter().map(|v| C::new(v, 0.0));
    for more in 0..2 {
        sections.iter_mut().filter(|(p, own)| own.len() == more && p.len() > more).for_each(|(_, own)| own.extend(z.next()));
    }
    derivatives.extend(z.map(|z| (Vec::new(), vec![z])));
    sections.extend(derivatives);
    sections
}
