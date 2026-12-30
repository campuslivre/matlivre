//! The data of transfer function (`tf`), zero-pole-gain (`zpk`) and state-space (`ss`) models,
//! without the interpreter.
//!
//! Channels are stored by column, like MATLAB arrays: entry (i, j), from input j to output i, is
//! at `i + j * ny`.

use super::descriptor::explicit;
use crate::cplx::C;
use crate::error::{rt_id, LangError};
use crate::value::Matrix;

type R<T> = Result<T, LangError>;

/// Polynomial coefficients in descending powers of s or z.
pub(crate) type Poly = Vec<C>;

pub(crate) const ZERO: C = C::new(0.0, 0.0);
pub(crate) const ONE: C = C::new(1.0, 0.0);

pub(super) fn without_leading_zeros(p: &[C]) -> &[C] {
    &p[p.iter().position(|v| !is_zero(v)).unwrap_or(p.len())..]
}

pub(crate) fn is_zero(c: &C) -> bool {
    c.re == 0.0 && c.im == 0.0
}

/// The first coefficient that is not zero.
pub(crate) fn leading(p: &[C]) -> C {
    p.iter().copied().find(|c| !is_zero(c)).unwrap_or(ZERO)
}

/// The sampling period of a discrete-time model; an unspecified one counts samples.
pub(crate) fn period(ts: f64) -> f64 {
    if ts < 0.0 { 1.0 } else { ts }
}

/// The variable a transfer function is written in.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Variable {
    S,
    P,
    Z,
    Q,
    ZInv,
    QInv,
}

impl Variable {
    pub fn parse(s: &str) -> Option<Variable> {
        Some(match s {
            "s" => Variable::S,
            "p" => Variable::P,
            "z" => Variable::Z,
            "q" => Variable::Q,
            "z^-1" => Variable::ZInv,
            "q^-1" => Variable::QInv,
            _ => return None,
        })
    }

    pub fn text(self) -> &'static str {
        match self {
            Variable::S => "s",
            Variable::P => "p",
            Variable::Z => "z",
            Variable::Q => "q",
            Variable::ZInv => "z^-1",
            Variable::QInv => "q^-1",
        }
    }

    /// The letter powers are written with.
    pub fn letter(self) -> &'static str {
        &self.text()[..1]
    }

    /// Whether coefficients are written in ascending powers of the inverse variable.
    pub fn is_inverse(self) -> bool {
        matches!(self, Variable::ZInv | Variable::QInv)
    }

    pub fn is_continuous(self) -> bool {
        matches!(self, Variable::S | Variable::P)
    }

    pub fn default_for(ts: f64) -> Variable {
        if ts == 0.0 { Variable::S } else { Variable::Z }
    }
}

/// A transfer function matrix with `ny` outputs and `nu` inputs. The numerator and denominator of
/// a channel always have the same length, and at least one of the leading coefficients is not zero.
#[derive(Clone)]
pub(crate) struct Tf {
    pub ny: usize,
    pub nu: usize,
    pub num: Vec<Poly>,
    pub den: Vec<Poly>,
    pub variable: Variable,
    /// Sample time: 0 in continuous time, -1 in discrete time when it is not specified.
    pub ts: f64,
}

impl Tf {
    /// Checks and aligns the coefficients, given as the user writes them for `variable`.
    pub fn new(ny: usize, nu: usize, num: Vec<Poly>, den: Vec<Poly>, variable: Variable, ts: f64) -> R<Tf> {
        let mut tf = Tf { ny, nu, num, den, variable, ts };
        for (n, d) in tf.num.iter_mut().zip(tf.den.iter_mut()) {
            if d.iter().all(is_zero) {
                return rt_id("Control:ltiobject:tfProperties3", "The denominators specified in the \"Denominator\" property must be nonzero vectors.");
            }
            align(n, d, variable.is_inverse());
        }
        Ok(tf)
    }

    /// One input and one output.
    pub fn is_siso(&self) -> bool {
        (self.ny, self.nu) == (1, 1)
    }

    /// Only gains: no poles and no zeros.
    pub fn is_static(&self) -> bool {
        self.den.iter().all(|d| d.len() == 1)
    }

    /// No channel has more zeros than poles.
    pub fn is_proper(&self) -> bool {
        self.den.iter().all(|d| !is_zero(&d[0]))
    }

    /// The number of states, which channels with the same denominator share. An improper channel
    /// with a numerator of degree n counts the n + 1 states of its descriptor realization.
    pub fn order(&self) -> usize {
        let states = |k: usize| if is_zero(&self.den[k][0]) { self.den[k].len() } else { self.den[k].len() - 1 };
        shared_states((self.ny, self.nu), states, |k, l| without_leading_zeros(&self.den[k]) == without_leading_zeros(&self.den[l])).states
    }

    pub fn is_real(&self) -> bool {
        self.num.iter().chain(&self.den).flatten().all(|c| c.im == 0.0)
    }

    pub fn is_finite(&self) -> bool {
        self.num.iter().chain(&self.den).flatten().all(|c| c.re.is_finite() && c.im.is_finite())
    }
}

/// A zero-pole-gain matrix with `ny` outputs and `nu` inputs. A channel is the gain times
/// (x - z1)(x - z2)... / ((x - p1)(x - p2)...), where x is s or z also when the model is written
/// in z^-1.
#[derive(Clone)]
pub(crate) struct Zpk {
    pub ny: usize,
    pub nu: usize,
    pub z: Vec<Vec<C>>,
    pub p: Vec<Vec<C>>,
    pub k: Vec<C>,
    pub variable: Variable,
    /// Sample time, as in `Tf`.
    pub ts: f64,
}

impl Zpk {
    pub fn is_static(&self) -> bool {
        self.z.iter().chain(&self.p).all(|r| r.is_empty())
    }

    pub fn is_proper(&self) -> bool {
        self.z.iter().zip(&self.p).all(|(z, p)| z.len() <= p.len())
    }

    /// Counted like the order of a `Tf`.
    pub fn order(&self) -> usize {
        let states = |k: usize| if self.z[k].len() > self.p[k].len() { self.z[k].len() + 1 } else { self.p[k].len() };
        shared_states((self.ny, self.nu), states, |k, l| self.p[k] == self.p[l] && states(k) == states(l)).states
    }

    pub fn is_real(&self) -> bool {
        self.k.iter().all(|k| k.im == 0.0) && self.z.iter().chain(&self.p).all(|r| real_factors(r).is_some())
    }

    pub fn is_finite(&self) -> bool {
        self.z.iter().chain(&self.p).flatten().chain(&self.k).all(|c| c.re.is_finite() && c.im.is_finite())
    }
}

/// A state-space model, x' = A x + B u and y = C x + D u, or x[k+1] = A x[k] + B u[k] in discrete
/// time. The sizes of the matrices agree also when there are no states. A descriptor model has
/// E x' or E x[k+1] on the left side (see `descriptor`).
#[derive(Clone)]
pub(crate) struct Ss {
    pub a: Matrix,
    pub b: Matrix,
    pub c: Matrix,
    pub d: Matrix,
    /// `None` stands for the identity matrix.
    pub e: Option<Matrix>,
    /// Sample time, as in `Tf`.
    pub ts: f64,
}

impl Ss {
    /// The number of states.
    pub fn order(&self) -> usize {
        self.a.rows()
    }

    pub fn is_real(&self) -> bool {
        self.matrices().all(|m| !m.is_complex())
    }

    pub fn is_finite(&self) -> bool {
        self.matrices().all(super::statespace::is_finite)
    }

    /// Whether no derivative of the input adds to the output.
    pub fn is_proper(&self) -> bool {
        self.e.is_none() || explicit(self).is_ok_and(|x| x.derivatives.is_empty())
    }

    fn matrices(&self) -> impl Iterator<Item = &Matrix> {
        [&self.a, &self.b, &self.c, &self.d].into_iter().chain(&self.e)
    }
}

/// The channels that share states in a state-space realization.
pub(crate) struct Sharing {
    /// The channels of a group are in one row (the same output), and otherwise in one column.
    pub by_rows: bool,
    pub states: usize,
    pub groups: Vec<Vec<usize>>,
}

/// Channels with the same poles share their states (`states` of each channel) along a column or,
/// when that takes fewer states, along a row.
pub(crate) fn shared_states((ny, nu): (usize, usize), states: impl Fn(usize) -> usize, same: impl Fn(usize, usize) -> bool) -> Sharing {
    let grouped = |lines: usize, length: usize, channel: &dyn Fn(usize, usize) -> usize| {
        let mut groups: Vec<Vec<usize>> = Vec::new();
        for line in 0..lines {
            let first = groups.len();
            for k in (0..length).map(|e| channel(line, e)).filter(|&k| states(k) > 0) {
                match groups[first..].iter().position(|g| same(g[0], k)) {
                    Some(at) => groups[first + at].push(k),
                    None => groups.push(vec![k]),
                }
            }
        }
        (groups.iter().map(|g| g.iter().map(|&k| states(k)).max().unwrap_or(0)).sum::<usize>(), groups)
    };
    let (columns, rows) = (grouped(nu, ny, &|j, i| i + j * ny), grouped(ny, nu, &|i, j| i + j * ny));
    let by_rows = rows.0 < columns.0;
    let (states, groups) = if by_rows { rows } else { columns };
    Sharing { by_rows, states, groups }
}

/// The factors with real coefficients of a polynomial.
pub(crate) struct Factors {
    pub real: Vec<f64>,
    /// One root of each conjugate pair, the one with a positive imaginary part.
    pub pairs: Vec<C>,
    /// The complex roots that come without their conjugate.
    pub single: Vec<C>,
}

impl Factors {
    /// The factors of the polynomial with these roots, which keep their order.
    pub fn of(roots: &[C]) -> Factors {
        let mut f = Factors { real: Vec::with_capacity(roots.len()), pairs: Vec::new(), single: Vec::new() };
        for r in roots {
            if r.im == 0.0 {
                f.real.push(r.re);
            // Conjugates usually come together, so the list of single roots stays short.
            } else if let Some(at) = f.single.iter().position(|s| s.re == r.re && s.im == -r.im) {
                f.single.remove(at);
                f.pairs.push(C::new(r.re, r.im.abs()));
            } else {
                f.single.push(*r);
            }
        }
        f
    }
}

/// The real factors of the polynomial with these roots, or `None` when a complex root comes
/// without its conjugate.
pub(crate) fn real_factors(roots: &[C]) -> Option<Factors> {
    Some(Factors::of(roots)).filter(|f| f.single.is_empty())
}

/// A model of any of the classes.
pub(crate) enum Model {
    Tf(Tf),
    Zpk(Zpk),
    Ss(Ss),
}

/// The same expression for the model of any class.
macro_rules! either {
    ($model:expr, $m:ident => $e:expr) => {
        match $model {
            Model::Tf($m) => $e,
            Model::Zpk($m) => $e,
            Model::Ss($m) => $e,
        }
    };
}

impl Model {
    /// The numbers of outputs and inputs.
    pub fn size(&self) -> (usize, usize) {
        match self {
            Model::Tf(m) => (m.ny, m.nu),
            Model::Zpk(m) => (m.ny, m.nu),
            Model::Ss(m) => (m.d.rows(), m.d.cols()),
        }
    }

    pub fn ts(&self) -> f64 {
        either!(self, m => m.ts)
    }

    pub fn is_static(&self) -> bool {
        match self {
            Model::Tf(m) => m.is_static(),
            Model::Zpk(m) => m.is_static(),
            Model::Ss(m) => m.order() == 0,
        }
    }

    pub fn is_proper(&self) -> bool {
        match self {
            Model::Tf(m) => m.is_proper(),
            Model::Zpk(m) => m.is_proper(),
            Model::Ss(m) => m.is_proper(),
        }
    }

    pub fn order(&self) -> usize {
        either!(self, m => m.order())
    }

    pub fn is_real(&self) -> bool {
        either!(self, m => m.is_real())
    }

    pub fn is_finite(&self) -> bool {
        either!(self, m => m.is_finite())
    }
}

/// Pads the shorter polynomial with zeros and drops the leading zeros both share. In powers of
/// z^-1 the first coefficients correspond (`1 + 2 z^-1`), otherwise the last ones do.
fn align(n: &mut Poly, d: &mut Poly, inverse: bool) {
    let len = n.len().max(d.len());
    for p in [&mut *n, &mut *d] {
        let zeros = vec![ZERO; len - p.len()];
        let at = if inverse { p.len() } else { 0 };
        p.splice(at..at, zeros);
    }
    let shared = n.iter().zip(d.iter()).take_while(|(a, b)| is_zero(a) && is_zero(b)).count();
    n.drain(..shared);
    d.drain(..shared);
}
