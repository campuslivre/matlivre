//! Transmission zeros: the points where the output of a model with several inputs or outputs can
//! stay at zero although the state or the input does not, so that [A - x I, B; C, D] loses rank.
//!
//! The model is made smaller without changing those points until D can be inverted (Emami-Naeini
//! and Van Dooren, "Computation of zeros of linear multivariable systems", Automatica 18, 1982).

use super::descriptor::explicit;
use super::model::{Ss, Variable, Zpk, ONE};
use super::ss_interconnect::{exchanged, product};
use super::statespace::{balance, eigenvalues, from_zpk, norm, poles, reflector, Num};
use crate::cplx::C;
use crate::error::{rt, LangError};
use crate::ops::{matmul_any, solve_any, take_warnings};

type R<T> = Result<T, LangError>;

pub(crate) fn transmission_zeros(m: &Ss) -> R<Vec<C>> {
    if !m.is_finite() {
        return rt("The matrices of the model must not contain NaN or Inf.");
    }
    let x = explicit(m)?;
    if x.derivatives.is_empty() {
        return if m.is_real() { zeros::<f64>(&x.model) } else { zeros::<C>(&x.model) };
    }
    // With as many inputs as outputs they are the poles of the inverse, if there is one.
    if m.d.rows() == m.d.cols() {
        if let Ok(zeros) = poles(&exchanged(m)) {
            return Ok(zeros);
        }
    }
    // Every channel over (s - p)^k makes the model proper and adds no zeros. The poles p are away
    // from those of the model.
    let p = -1.0 - 1.3 * poles(m)?.iter().fold(0.0, |s: f64, p| s.max(p.abs()));
    let lag = Zpk { ny: 1, nu: 1, z: vec![Vec::new()], p: vec![vec![C::new(p, 0.0); x.derivatives.len()]], k: vec![ONE], variable: Variable::default_for(m.ts), ts: m.ts };
    transmission_zeros(&product(m, &from_zpk(&lag)?)?)
}

/// The equations x' = A x + B u and y = C x + D u, one row of [A B] or of [C D] for each state and
/// each output.
struct System<T> {
    states: Vec<Vec<T>>,
    outputs: Vec<Vec<T>>,
}

fn zeros<T: Num>(m: &Ss) -> R<Vec<C>> {
    let mut s = System::<T>::new(m);
    let size = s.states.iter().chain(&s.outputs).map(|r| norm(r)).fold(0.0, f64::hypot);
    let least = 10.0 * (m.order() + m.d.rows().max(m.d.cols())) as f64 * f64::EPSILON * size;
    // Fewer outputs, and then fewer inputs, which are the outputs of the transposed model.
    s.reduce(least);
    if s.outputs.len() < s.inputs() {
        s = s.transposed();
        s.reduce(least);
    }
    let (n, k) = (s.states.len(), s.outputs.len());
    let part = |rows: &[Vec<T>], from: usize, cols: usize| T::matrix(rows.len(), cols, (from..from + cols).flat_map(|j| rows.iter().map(move |r| r[j])).collect());
    let (a, b, c, d) = (part(&s.states, 0, n), part(&s.states, n, k), part(&s.outputs, 0, n), part(&s.outputs, n, k));
    if n == 0 || k == 0 {
        return eigenvalues(&a);
    }
    // The input u = -D^-1 C x keeps the output at zero.
    let bu = matmul_any(&b, &solve_any(&d, &c)?)?;
    take_warnings();
    let closed = T::entries(&a).into_iter().zip(T::entries(&bu)).map(|(a, b)| a.sub(b)).collect();
    eigenvalues(&T::matrix(n, n, closed))
}

/// The row r H for the reflection H = I - f v v' of its first entries.
fn reflect_row<T: Num>(row: &mut [T], v: &[T], f: f64) {
    let s = row.iter().zip(v).fold(T::ZERO, |s, (x, v)| s.add(x.mul(*v))).times(f);
    row.iter_mut().zip(v).for_each(|(x, v)| *x = x.sub(s.mul(v.conj())));
}

/// H M for the matrix with these rows.
fn reflect_all<T: Num>(rows: &mut [Vec<T>], v: &[T], f: f64) {
    for j in 0..rows.first().map_or(0, |r| r.len()) {
        let s = rows.iter().zip(v).fold(T::ZERO, |s, (r, v)| s.add(v.conj().mul(r[j]))).times(f);
        rows.iter_mut().zip(v).for_each(|(r, v)| r[j] = r[j].sub(v.mul(s)));
    }
}

impl<T: Num> System<T> {
    /// The model in states of similar sizes.
    fn new(m: &Ss) -> System<T> {
        let (n, ny, nu) = (m.order(), m.d.rows(), m.d.cols());
        let (a, b, c, d) = (T::entries(&m.a), T::entries(&m.b), T::entries(&m.c), T::entries(&m.d));
        let sum = |v: &mut dyn Iterator<Item = &T>| v.map(|v| v.abs()).sum::<f64>();
        // All the inputs count as one, and so do the outputs.
        let mut whole = vec![0.0; (n + 1) * (n + 1)];
        for j in 0..n {
            (0..n).for_each(|i| whole[i + j * (n + 1)] = a[i + j * n].abs());
            whole[n + j * (n + 1)] = sum(&mut c[j * ny..(j + 1) * ny].iter());
            whole[j + n * (n + 1)] = sum(&mut b[j..].iter().step_by(n));
        }
        let t = balance(&mut whole, n + 1);
        let row = |i: usize, own: f64, x: &[T], u: &[T], rows: usize| -> Vec<T> {
            let states = (0..n).map(|j| x[i + j * rows].times(t[j] / own));
            states.chain((0..nu).map(|j| u[i + j * rows].times(t[n] / own))).collect()
        };
        System { states: (0..n).map(|i| row(i, t[i], &a, &b, n)).collect(), outputs: (0..ny).map(|i| row(i, t[n], &c, &d, ny)).collect() }
    }

    fn transposed(&self) -> System<T> {
        let n = self.states.len();
        let column = |j: usize| self.states.iter().chain(&self.outputs).map(|r| r[j]).collect();
        System { states: (0..n).map(column).collect(), outputs: (n..n + self.inputs()).map(column).collect() }
    }

    fn inputs(&self) -> usize {
        self.states.iter().chain(&self.outputs).next().map_or(0, |r| r.len() - self.states.len())
    }

    /// Leaves as many outputs as D has rank. An output without a direct input that must stay at
    /// zero fixes one state, whose derivative is then an output that must be zero too.
    fn reduce(&mut self, least: f64) {
        loop {
            let direct = self.separate(least);
            let mut open: Vec<Vec<T>> = self.outputs.drain(..self.outputs.len() - direct).collect();
            if open.is_empty() {
                return;
            }
            while let Some(row) = open.pop() {
                let n = self.states.len();
                if norm(&row[..n]) <= least {
                    continue;
                }
                if let (Some((v, f)), _) = reflector(&row[..n]) {
                    self.states.iter_mut().chain(&mut self.outputs).chain(&mut open).for_each(|r| reflect_row(&mut r[..n], &v, f));
                    reflect_all(&mut self.states, &v, f);
                }
                let fixed = self.states.pop().expect("there is a state");
                self.outputs.push(fixed);
                self.states.iter_mut().chain(&mut self.outputs).chain(&mut open).for_each(|r| {
                    r.remove(n - 1);
                });
            }
        }
    }

    /// Combines the outputs so that those with a direct input are the last ones, as many as the
    /// rank of D, which is the result.
    fn separate(&mut self, least: f64) -> usize {
        let n = self.states.len();
        let width = self.outputs.first().map_or(n, |r| r.len());
        for left in (1..=self.outputs.len()).rev() {
            let rows = &mut self.outputs[..left];
            let column = |rows: &[Vec<T>], j: usize| rows.iter().map(|r| r[j].conj()).collect::<Vec<T>>();
            let sizes = (n..width).map(|j| (norm(&column(rows, j)), j));
            let (size, j) = sizes.fold((0.0, n), |best, one| if one.0 > best.0 { one } else { best });
            if size <= least {
                rows.iter_mut().for_each(|r| r[n..].fill(T::ZERO));
                return self.outputs.len() - left;
            }
            if let (Some((v, f)), _) = reflector(&column(rows, j)) {
                reflect_all(rows, &v, f);
                rows[..left - 1].iter_mut().for_each(|r| r[j] = T::ZERO);
            }
        }
        self.outputs.len()
    }
}
