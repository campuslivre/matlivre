//! Frequency responses: `bode`, `nyquist` and `bandwidth`.
//!
//! A response is the ratio of the two polynomials, or of the factors of a zpk, on the imaginary
//! axis or the unit circle; `ss_responses` gives that of an ss from its matrices. For a tf and an
//! ss the zeros and poles only choose the frequencies and which turn of 360 degrees the phase is
//! in.

use super::analysis::{all_finite, continuous, factored_at, factored_value, finite_ratio};
use super::errors;
use super::model::{is_zero, leading, period, Model, ONE, ZERO};
use super::plots;
use super::ss_responses::Sampler;
use super::statespace;
use super::timeresp::{is_line_style, systems, Entry};
use crate::builtins_funfun::warn;
use crate::cplx::C;
use crate::error::{rt, rt_id, LangError};
use crate::interp::Interpreter;
use crate::signal::poly::{polyval_c, real_col, roots_matlab};
use crate::value::*;
use std::f64::consts::PI;
use std::rc::Rc;

/// The methods implemented here.
pub(crate) const METHODS: &[&str] = &["bode", "nyquist", "bandwidth"];

type R<T> = Result<T, LangError>;

/// Samples in a factor of ten of the frequency.
const PER_DECADE: f64 = 60.0;

/// The frequency in rad/s that stands for an infinite one, as in MATLAB.
pub(crate) const FAR: f64 = 1e20;

/// The frequencies asked for.
pub(crate) enum Sweep {
    Auto,
    Range(f64, f64),
    Points(Vec<f64>),
}

/// The response of every channel (`i + j * ny`) at the frequencies `w`.
pub(crate) struct Locus<'a> {
    pub channels: Vec<Channel<'a>>,
    /// In the unit of the model.
    pub w: Vec<f64>,
    pub h: Vec<Vec<C>>,
    /// In degrees, without jumps of 360; empty when it was not asked for.
    pub phase: Vec<Vec<f64>>,
}

pub(crate) fn method(it: &mut Interpreter, which: &str, a: &[Value], nargout: usize) -> R<Vec<Value>> {
    let (mut entries, rest) = systems(a, true)?;
    // Text that is no line style is taken for the name of an option.
    for style in entries.iter_mut().filter_map(|e| e.style.take_if(|s| which == "bode" && !is_line_style(s))) {
        let text = format!("The name-value pair \"{}\" will be removed in a future release. Type \"help DynamicSystem/bode\" for available syntaxes.", style.text()?);
        warn(it, &text);
    }
    if which == "bandwidth" {
        return match (entries.as_slice(), rest) {
            ([e], []) => Ok(vec![Value::num(bandwidth(it, e, -3.0)?)]),
            ([e], [drop]) => Ok(vec![Value::num(bandwidth(it, e, drop.scalar()?)?)]),
            _ => rt("bandwidth needs one model and, optionally, the gain drop."),
        };
    }
    if nargout > 0 && entries.len() > 1 {
        return errors::one_model(which);
    }
    let sweep = match rest {
        [] => Sweep::Auto,
        [w] => sweep(w)?,
        _ => return rt("Only one frequency argument can follow the models."),
    };
    let purpose = match which {
        _ if nargout == 0 => Purpose::Plot,
        "bode" => Purpose::Bode,
        _ => Purpose::Nyquist,
    };
    if !matches!(sweep, Sweep::Auto) && entries.iter().any(|e| e.unit != entries[0].unit) {
        return rt_id("Control:analysis:AmbiguousFreqSpec", "All systems must have the same time units when specifying a frequency range or frequency vector.");
    }
    let loci = loci(&entries, &sweep, which == "bode" && nargout != 1, purpose)?;
    if nargout == 0 {
        match which {
            "bode" => plots::bode(it, &entries, &loci, None)?,
            _ => plots::nyquist(it, &entries, &loci, matches!(sweep, Sweep::Auto))?,
        }
        return Ok(Vec::new());
    }
    let ((ny, nu), l) = (entries[0].model.size(), &loci[0]);
    let pages = |f: &dyn Fn(usize, usize) -> f64| {
        let data = (0..l.w.len()).flat_map(|p| (0..l.h.len()).map(move |k| (k, p))).map(|(k, p)| f(k, p)).collect();
        Value::Num(Matrix::from_dims(vec![ny, nu, l.w.len()], data))
    };
    let (first, second) = match which {
        "bode" if nargout == 1 => return Ok(vec![pages(&|k, p| l.h[k][p].abs())]),
        "bode" => (pages(&|k, p| l.h[k][p].abs()), pages(&|k, p| l.phase[k][p])),
        _ => (pages(&|k, p| l.h[k][p].re), pages(&|k, p| l.h[k][p].im)),
    };
    // Standard deviations only exist for identified models.
    Ok(vec![first, second, real_col(l.w.clone()), Value::empty(), Value::empty()])
}

/// A vector of frequencies, or the range `{wmin,wmax}`.
pub(crate) fn sweep(v: &Value) -> R<Sweep> {
    match v {
        Value::Cell(c) => {
            let end = |v: &Value| match v {
                Value::Num(m) if m.kind != Kind::Char && !m.is_complex() && m.is_scalar() => m.data[0],
                _ => f64::NAN,
            };
            match c.data.iter().map(end).collect::<Vec<_>>()[..] {
                [low, high] if low >= 0.0 && high > low => Ok(Sweep::Range(low, high)),
                _ => {
                    let text = "The frequency interval must be specified as {WMIN,WMAX} where WMIN and WMAX are real frequencies satisfying 0<=WMIN<WMAX<=Inf.";
                    rt_id("Control:analysis:rfinputs11", text)
                }
            }
        }
        Value::Num(m) if m.kind != Kind::Char && !m.is_complex() && m.is_vector() && m.data.iter().all(|x| !x.is_nan()) => Ok(Sweep::Points(m.data.clone())),
        _ => rt_id("Control:analysis:rfinputs22", "The frequency grid must be specified as a vector of real numbers."),
    }
}

/// The responses of the models, over the same range of frequencies when it is automatic. `phase`
/// asks for their phase, which takes about as long as the values.
pub(crate) fn loci<'a>(entries: &'a [Entry], sweep: &Sweep, phase: bool, purpose: Purpose) -> R<Vec<Locus<'a>>> {
    let mut channels = Vec::new();
    for e in entries {
        channels.push(Channel::all(e)?);
    }
    let range = match sweep {
        Sweep::Range(low, high) if *low > 0.0 && high.is_finite() => Some((*low, *high)),
        // An end at 0 or Inf is replaced by the one of the automatic range.
        sweep @ (Sweep::Auto | Sweep::Range(..)) => {
            // Gains and integrators are shown from 0.1 to 10 in any unit, which says nothing about
            // the frequencies of models in other units.
            let placed = |(c, e): &(&Vec<Channel>, &Entry)| e.model.ts() != 0.0 || c.iter().any(|c| !roots(c, 0.0).is_empty());
            let models = || channels.iter().zip(entries);
            let mixed = entries.iter().any(|e| e.scale != 1.0) && models().any(|m| placed(&m));
            let shown = models().filter(|m| !mixed || placed(m));
            let each = shown.map(|(c, e)| Ok(in_unit(usual_range(c, e.model.ts())?, 1.0 / e.scale))).collect::<R<Vec<_>>>()?;
            let all = each.into_iter().reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
            match *sweep {
                Sweep::Range(low, high) => all.map(|(a, b)| {
                    let low = if low > 0.0 { low } else { a.min(high / 10.0) };
                    (low, if high.is_finite() { high } else { b.max(low * 10.0) })
                }),
                _ => all,
            }
        }
        Sweep::Points(_) => None,
    };
    let locus = |(channels, e): (Vec<Channel<'a>>, &Entry)| {
        let ts = e.model.ts();
        let w = match (sweep, range.map(|r| in_unit(r, e.scale))) {
            (Sweep::Points(w), _) => w.clone(),
            (_, Some(range)) if purpose == Purpose::Plot => grid(&channels, ts, range),
            (_, Some(range)) => samples(&channels, ts, range, !matches!(sweep, Sweep::Auto), purpose)?,
            _ => Vec::new(),
        };
        let points: Vec<(f64, C)> = w.iter().map(|&w| (w, point(w, ts))).collect();
        let h = values(&channels, &points)?;
        let phase = channels.iter().zip(&h).filter(|_| phase).map(|(c, h)| points.iter().zip(h).map(|(&(w, x), &h)| c.phase(w, x, h)).collect()).collect();
        Ok(Locus { channels, w, h, phase })
    };
    channels.into_iter().zip(entries).map(locus).collect()
}

/// A range of frequencies in another unit.
fn in_unit((low, high): (f64, f64), scale: f64) -> (f64, f64) {
    (low * scale, high * scale)
}

/// The values of the channels of one model at the given points.
fn values(channels: &[Channel], points: &[(f64, C)]) -> R<Vec<Vec<C>>> {
    let Some(Channel { source: Source::States(s, _), .. }) = channels.first() else {
        return channels.iter().map(|c| points.iter().map(|&(_, x)| c.value(x)).collect()).collect();
    };
    // Those of an ss come together.
    let mut h = vec![Vec::with_capacity(points.len()); channels.len()];
    for &(_, x) in points {
        h.iter_mut().zip(s.at(x)?).for_each(|(h, v)| h.push(v));
    }
    Ok(h)
}

// ---- one channel ---------------------------------------------------------------------------

/// One channel with its zeros and poles.
pub(crate) struct Channel<'a> {
    source: Source<'a>,
    ts: f64,
    /// The gain of the zero-pole-gain form, and its angle.
    k: C,
    gain: f64,
    zeros: Vec<C>,
    poles: Vec<C>,
    /// Whether the coefficients or the gain are finite. Without that there is no value anywhere.
    is_finite: bool,
}

/// What the values of a channel are computed from.
enum Source<'a> {
    /// The numerator and the denominator.
    Ratio(&'a [C], &'a [C]),
    /// The zeros, the poles and the gain, which are the model itself.
    Factors,
    /// All the channels of an ss, and which one this is.
    States(Rc<Sampler<'a>>, usize),
}

impl<'a> Channel<'a> {
    /// The channels (`i + j * ny`) of a model.
    pub fn all(e: &'a Entry) -> R<Vec<Channel<'a>>> {
        let ts = e.model.ts();
        let channel = |source, zeros, poles, k: C| {
            let is_finite = match &source {
                Source::Ratio(num, den) => all_finite(num) && all_finite(den),
                _ => all_finite(&[k]),
            };
            Channel { source, ts, k, gain: k.arg(), zeros, poles, is_finite }
        };
        match &e.model {
            Model::Tf(m) => {
                let each = m.num.iter().zip(&m.den);
                each.map(|(n, d)| Ok(channel(Source::Ratio(n, d), roots_matlab(n)?, roots_matlab(d)?, leading(n).div(leading(d))))).collect()
            }
            Model::Zpk(m) => Ok((0..m.k.len()).map(|k| channel(Source::Factors, m.z[k].clone(), m.p[k].clone(), m.k[k])).collect()),
            Model::Ss(m) => {
                let (s, f) = (Rc::new(Sampler::new(m)?), statespace::to_zpk(m)?);
                let each = f.z.into_iter().zip(f.p).zip(f.k).enumerate();
                Ok(each.map(|(k, ((z, p), gain))| channel(Source::States(s.clone(), k), z, p, gain)).collect())
            }
        }
    }

    /// The value at a point of the complex plane, which may be infinite.
    pub fn value(&self, x: C) -> R<C> {
        if !self.is_finite {
            return Ok(C::new(f64::NAN, f64::NAN));
        }
        let at = |x: C| {
            Ok(match &self.source {
                Source::Ratio(num, den) => finite_ratio(num, den, x),
                Source::Factors => factored_value(&self.zeros, &self.poles, self.k, x),
                Source::States(s, k) => s.at(x)?[*k],
            })
        };
        let v: C = at(x)?;
        if !v.abs().is_nan() || x.abs() <= 1.0 {
            return Ok(v);
        }
        if x.abs() >= FAR { at(C::new(f64::INFINITY, 0.0)) } else { Ok(v) }
    }

    pub fn at(&self, w: f64) -> R<C> {
        self.value(point(w, self.ts))
    }

    /// Whether the denominator of a discrete-time tf would be zero at z = 1 but for the last digit
    /// of its coefficients, as that of (z-1)(z-0.3). The response at w = 0 then says nothing.
    pub fn is_rounded_integrator(&self) -> bool {
        let Source::Ratio(_, den) = self.source else { return false };
        let largest = den.iter().map(|c| c.abs()).fold(0.0, f64::max);
        self.ts != 0.0 && polyval_c(den, ONE).abs() <= f64::EPSILON * largest
    }

    /// About how large the rounding error of `h`, the response at `w`, is. It grows where the
    /// numerator or the denominator is much smaller than its terms, as near a multiple pole. That
    /// of an ss depends on its matrices, and shows in how far the value is from that of the factors.
    pub fn rounding(&self, w: f64, h: C) -> f64 {
        let x = point(w, self.ts);
        let terms = |p: &[C]| p.iter().fold(0.0, |sum, c| sum * x.abs() + c.abs()) / polyval_c(p, x).abs();
        let factors = |r: &[C]| r.iter().map(|r| x.abs().max(r.abs()) / x.sub(*r).abs()).sum::<f64>();
        let unit = 2.0 * f64::EPSILON * h.abs();
        let separate = || unit * (1.0 + factors(&self.zeros) + factors(&self.poles));
        match &self.source {
            Source::Ratio(num, den) => unit * (terms(num) + terms(den)),
            Source::Factors => separate(),
            Source::States(..) => separate().max(4.0 * factored_at(&self.zeros, &self.poles, self.k, x).sub(h).abs()),
        }
    }

    /// The phase of `h`, the response at `w` and so at the point `x`, in the turn that the zeros
    /// and poles add up to.
    fn phase(&self, w: f64, x: C, h: C) -> f64 {
        let own = h.arg().to_degrees();
        let turn = |r: &C| if self.ts == 0.0 { angle_from_axis(w, *r) } else { angle_from_circle(x, w * period(self.ts), *r) };
        let total = self.gain + self.zeros.iter().map(turn).sum::<f64>() - self.poles.iter().map(turn).sum::<f64>();
        own + 360.0 * ((total.to_degrees() - own) / 360.0).round()
    }

    /// Each pole with the logarithm of the size of its part of the impulse response or, with `step`,
    /// of the step response, which is a term of the partial fractions. A multiple pole, whose terms
    /// have no size of their own, counts as poles that are a tenth of their size apart. A zero takes
    /// one pole that is equal to it away. Integrators and poles at z = 0 are left out.
    pub fn parts(&self, step: bool) -> Vec<(C, f64)> {
        let (ts, unit) = (self.ts, period(self.ts));
        let still = |p: &C| self.is_integrator(p) || (ts != 0.0 && is_zero(p));
        let (zeros_gone, poles_gone) = equal_pairs(&self.zeros, &self.poles);
        let part = |(i, p): (usize, &C)| {
            if poles_gone[i] {
                return (*p, f64::NEG_INFINITY);
            }
            let zeros: f64 = self.zeros.iter().zip(&zeros_gone).filter(|(_, gone)| !**gone).map(|(z, _)| p.sub(*z).abs().ln()).sum();
            let others = self.poles.iter().enumerate().filter(|(j, _)| *j != i && !poles_gone[*j]);
            let poles: f64 = others.map(|(_, q)| p.sub(*q).abs().max(0.1 * p.abs()).ln()).sum();
            // The step adds a pole at s = 0 or z = 1; a discrete impulse has the height 1/ts.
            let input = match (step, ts == 0.0) {
                (true, true) => -p.abs().ln(),
                (true, false) => p.abs().ln() - p.sub(ONE).abs().ln(),
                (false, true) => 0.0,
                (false, false) => -unit.ln(),
            };
            // The parts of a pair add up.
            let pair = if p.im != 0.0 { std::f64::consts::LN_2 } else { 0.0 };
            (*p, self.k.abs().ln() + zeros - poles + input + pair)
        };
        self.poles.iter().enumerate().filter(|(_, p)| !still(p)).map(part).collect()
    }

    /// Whether a zero or pole is at s = 0 or z = 1, apart from rounding errors. MATLAB R2026b takes
    /// a pole 1e12 times slower than the fastest one for an integrator, but not one 1e11 times slower.
    fn is_integrator(&self, r: &C) -> bool {
        if self.ts != 0.0 {
            return r.sub(ONE).abs() < 1e-10;
        }
        r.abs() <= 3e-12 * self.zeros.iter().chain(&self.poles).map(|r| r.abs()).fold(0.0, f64::max)
    }

    /// Whether the channel has poles.
    pub fn is_dynamic(&self) -> bool {
        !self.poles.is_empty()
    }

    /// The number of poles at z = 0, which delay a discrete-time response or end it.
    pub fn delays(&self) -> usize {
        if self.ts == 0.0 { 0 } else { self.poles.iter().filter(|p| is_zero(p)).count() }
    }

    /// Whether the response is zero.
    pub fn is_nothing(&self) -> bool {
        is_zero(&self.k)
    }

    /// The number of integrators that no zero cancels, and the gain that is left without them: what
    /// a step settles at when there is none, and an impulse of unit area when there is one.
    pub fn integrators(&self) -> (usize, f64) {
        let place = if self.ts == 0.0 { ZERO } else { ONE };
        let still = |r: &&C| self.is_integrator(r);
        let (up, down) = (self.poles.iter().filter(still).count(), self.zeros.iter().filter(still).count());
        let product = |all: &[C]| all.iter().filter(|r| !still(r)).fold(ONE, |v, r| v.mul(place.sub(*r)));
        // More zeros than poles there take the constant part away.
        let left = if down > up { ZERO } else { self.k.mul(product(&self.zeros)).div(product(&self.poles)) };
        (up.saturating_sub(down), left.re)
    }

    /// For a response that grows without bound, its size between the slowest and the fastest zero
    /// or pole, to choose what part of the plane to show.
    pub fn size_when_unbounded(&self) -> R<Option<f64>> {
        let on_contour = |p: &C| if self.ts == 0.0 { p.re.abs() <= 1e-8 * p.abs() } else { (p.abs() - 1.0).abs() <= 1e-8 };
        if !self.poles.iter().any(on_contour) {
            return Ok(None);
        }
        let (low, high) = usual_range(std::slice::from_ref(self), self.ts)?;
        let size = self.at((low * high).sqrt())?.abs();
        Ok(Some(if size.is_finite() { size } else { 0.0 }))
    }

    /// A grid that also reaches where the magnitude goes through `level` far from the zeros and
    /// poles, for looking for crossings.
    pub fn wide_grid(&self, level: f64) -> R<Vec<f64>> {
        let one = std::slice::from_ref(self);
        let (mut low, mut high) = usual_range(one, self.ts)?;
        // Also where the response is too small to be shown.
        high = roots(self, self.ts).iter().map(Root::frequency).fold(high, f64::max);
        let discrete = self.ts != 0.0;
        // In discrete time all of it, up to the Nyquist frequency.
        (low, high) = if discrete { (low * 1e-6, nyquist_frequency(self.ts)) } else { (low / 100.0, high * 100.0) };
        let (integrators, slow) = if discrete { self.integrators() } else { (0, 0.0) };
        // Below this the rounding of the coefficients counts as much as the frequency; that of
        // z - 1 hides sooner on which side of the real axis two integrators are.
        let least = match integrators {
            _ if !discrete => 0.0,
            0 | 1 => 1e-12 / period(self.ts),
            _ => 3e-8 / period(self.ts),
        };
        // Towards both ends the response is a power of w.
        let mut reach = |ratio: f64, poles: i32| {
            let w = (ratio / level).powf(1.0 / poles as f64);
            if poles != 0 && w > 1e-100 && w < 1e100 {
                (low, high) = (low.min(least.max(w / 10.0)), high.max(w * 10.0));
            }
        };
        if discrete {
            // Near z = 1 only the integrators change the response.
            if integrators > 0 {
                reach(slow.abs() / period(self.ts).powi(integrators as i32), integrators as i32);
            }
            return Ok(grid(one, self.ts, (low, high)));
        }
        let last = |p: &[C]| p.iter().rev().find(|c| !is_zero(c)).map_or(0.0, |c| c.abs());
        // The logarithms do not overflow.
        let size = |r: &[C]| r.iter().filter(|r| !is_zero(r)).map(|r| r.abs().ln()).sum::<f64>();
        let origin = |r: &[C]| r.iter().filter(|r| is_zero(r)).count() as i32;
        reach(self.k.abs(), self.poles.len() as i32 - self.zeros.len() as i32);
        let slow = match self.source {
            Source::Ratio(num, den) => last(num) / last(den),
            _ => self.k.abs() * (size(&self.zeros) - size(&self.poles)).exp(),
        };
        reach(slow, origin(&self.poles) - origin(&self.zeros));
        Ok(grid(one, self.ts, (low, high)))
    }
}

/// The point of the imaginary axis or of the unit circle at the frequency `w`.
fn point(w: f64, ts: f64) -> C {
    if ts == 0.0 {
        return C::new(0.0, w);
    }
    let angle = w * period(ts);
    // Exactly -1 at the Nyquist frequency, where a real model has a real response.
    if (angle - PI).abs() < 1e-14 * PI { C::new(-1.0, 0.0) } else { C::new(angle.cos(), angle.sin()) }
}

/// The angle of jw - r, continuous in w. A pair of conjugate roots adds nothing at w = 0.
fn angle_from_axis(w: f64, r: C) -> f64 {
    let y = w - r.im;
    if r.re.abs() <= 1e-8 * r.abs() {
        return if y < 0.0 { -PI / 2.0 } else { PI / 2.0 };
    }
    let angle = (y / -r.re).atan();
    match (r.re < 0.0, r.im > 0.0) {
        (true, _) => angle,
        (false, true) => angle - PI,
        (false, false) => angle + PI,
    }
}

/// The angle of z - r for z = e^(j angle), continuous in the angle.
fn angle_from_circle(z: C, angle: f64, r: C) -> f64 {
    if r.abs() <= 1.0 + 1e-8 {
        // z - r = z (1 - r/z), and the second factor stays in the right half-plane.
        angle + ONE.sub(r.div(z)).arg()
    } else {
        // z - r = -r (1 - z/r)
        let constant = if r.im == 0.0 { if r.re > 0.0 { PI } else { 0.0 } } else { C::new(-r.re, -r.im).arg() };
        constant + ONE.sub(z.div(r)).arg()
    }
}

// ---- frequencies ---------------------------------------------------------------------------

/// The highest frequency that says something new.
pub(crate) fn nyquist_frequency(ts: f64) -> f64 {
    if ts == 0.0 { f64::INFINITY } else { PI / period(ts) }
}

/// A zero or pole in continuous time.
struct Root {
    at: C,
    /// Whether a root of the other kind beside it hides most of what it does.
    cancelled: bool,
    zero: bool,
    /// Whether it is at z = 0, which has no counterpart in continuous time.
    vanishes: bool,
}

impl Root {
    /// The frequency where the response bends.
    fn frequency(&self) -> f64 {
        self.at.abs()
    }

    fn damping(&self) -> f64 {
        self.at.re.abs() / self.at.abs()
    }

    /// How far from its frequency the root still changes the response by 5 %, as a factor.
    fn reach(&self) -> f64 {
        if self.vanishes {
            return MARGIN;
        }
        if self.cancelled {
            return 2.0;
        }
        // The size of (s/w0)^2 + 2 d s/w0 for a pair and of s/w0 for a real root.
        let small = 0.052f64;
        if self.at.im == 0.0 {
            return 1.0 / small;
        }
        let d = 2.0 * self.damping() * self.damping();
        1.0 / ((d * d + small * small).sqrt() - d).sqrt()
    }

    /// Where a pair of poles has its peak, or a pair of zeros its dip.
    fn peak(&self, ts: f64) -> f64 {
        if ts == 0.0 {
            return self.frequency() * (1.0 - 2.0 * self.damping().powi(2)).max(0.0).sqrt();
        }
        // The point of the unit circle where |z - r| |z - conj(r)| is least.
        let (size, angle) = ((self.at.re * period(ts)).exp(), self.at.im * period(ts));
        (angle.cos() * (1.0 + size * size) / (2.0 * size)).clamp(-1.0, 1.0).acos() / period(ts)
    }
}

/// Which zeros and which poles cancel each other because they are equal, one zero for each pole.
fn equal_pairs(zeros: &[C], poles: &[C]) -> (Vec<bool>, Vec<bool>) {
    let mut gone = vec![false; zeros.len()];
    let poles = poles.iter().map(|p| (0..zeros.len()).find(|&i| !gone[i] && zeros[i] == *p).map(|i| gone[i] = true).is_some()).collect();
    (gone, poles)
}

/// The zeros and poles of a channel, without those at s = 0 or z = 1.
fn roots(c: &Channel, ts: f64) -> Vec<Root> {
    let end = nyquist_frequency(ts);
    let root = |r: &C, zero: bool, cancelled: bool| {
        let vanishes = ts != 0.0 && is_zero(r);
        // Roots at z = 0 go with the highest frequency.
        let at = if vanishes { C::new(-end, 0.0) } else { continuous(*r, ts) };
        Root { at, cancelled, zero, vanishes }
    };
    let (zeros_gone, poles_gone) = equal_pairs(&c.zeros, &c.poles);
    let zeros = c.zeros.iter().zip(zeros_gone).map(|(z, gone)| root(z, true, gone));
    let mut all: Vec<Root> = zeros.chain(c.poles.iter().zip(poles_gone).map(|(p, gone)| root(p, false, gone))).collect();
    all.retain(|r| r.frequency() > 1e-10 && r.frequency().is_finite());
    let near = |a: &Root, b: &Root| a.zero != b.zero && !b.cancelled && a.at.sub(b.at).abs() < 0.1 * a.frequency();
    let hidden: Vec<bool> = all.iter().map(|a| all.iter().any(|b| near(a, b))).collect();
    all.iter_mut().zip(hidden).for_each(|(r, h)| r.cancelled |= h);
    all
}

/// Whole decades around the zeros and poles, up to where each one changes the response by less
/// than 5 %.
fn usual_range(channels: &[Channel], ts: f64) -> R<(f64, f64)> {
    let (mut low, mut high) = (f64::INFINITY, 0.0f64);
    let end = nyquist_frequency(ts);
    for c in channels {
        let mut all = roots(c, ts);
        if ts == 0.0 {
            let shown = visible(c, &mut all)?;
            all.truncate(shown);
        }
        for r in all {
            (low, high) = (low.min(r.frequency() / r.reach()), high.max(r.frequency() * r.reach()));
        }
    }
    if high == 0.0 {
        (low, high) = if end.is_finite() { (end / 10.0, end) } else { (0.1, 10.0) };
    }
    // A rounding error must not add a decade.
    let low = 10f64.powf((low.min(end / 10.0).log10() + 1e-9).floor());
    Ok((low, 10f64.powf((high.log10() - 1e-9).ceil()).min(end)))
}

/// Sorts the roots by frequency and counts those worth showing: after a gap of three decades or
/// more, those where the response is already below a ten-thousandth of its size are not.
fn visible(c: &Channel, all: &mut [Root]) -> R<usize> {
    all.sort_by(|a, b| a.frequency().total_cmp(&b.frequency()));
    let mut largest = 0.0f64;
    for k in 1..all.len() {
        let (before, after) = (all[k - 1].frequency(), all[k].frequency());
        largest = largest.max(c.at(before)?.abs());
        if after / before > GAP * (1.0 - 1e-9) && c.at(after / GAP.sqrt())?.abs() < 1e-4 * largest {
            return Ok(k);
        }
    }
    Ok(all.len())
}

/// How far the samples go beyond the first and the last root, as a factor.
const MARGIN: f64 = 50.0;

/// Roots that are farther apart than this factor have few samples between them.
const GAP: f64 = 1e3;

/// What the frequencies are for.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Purpose {
    /// A smooth curve.
    Plot,
    /// The outputs of `bode`, evenly spread over the logarithm of the frequency.
    Bode,
    /// The outputs of `nyquist`, evenly spread along the curve.
    Nyquist,
}

/// `n` frequencies from `a` to `b`, evenly spaced on a logarithmic scale.
fn logarithmic(a: f64, b: f64, n: usize) -> impl Iterator<Item = f64> {
    let (first, last) = (a.log10(), b.log10());
    let steps = (n - 1).max(1);
    (0..n).map(move |k| match k {
        0 => a,
        k if k == steps => b,
        k => 10f64.powf(first + (last - first) * k as f64 / steps as f64),
    })
}

/// The factors of ten from `low` to `high`, whose quotient may be too large for a number.
fn decades(low: f64, high: f64) -> f64 {
    let quotient = high / low;
    if quotient.is_finite() { quotient.log10() } else { high.log10() - low.log10() }
}

/// Rounds up, except for a rounding error.
fn count(x: f64) -> usize {
    ((x - 1e-9).ceil() as usize).max(2)
}

/// The frequencies at which MATLAB R2026b gives the outputs of `bode` and `nyquist`, as far as the
/// recorded ones tell: from 50 times below the first root to 50 times above the last one, 15 to a
/// decade or more, closer together around the resonances, with the powers of ten and the extremes
/// of the phase. `shown` is the range of the plot; `given` one that was asked for.
fn samples(channels: &[Channel], ts: f64, shown: (f64, f64), given: bool, purpose: Purpose) -> R<Vec<f64>> {
    let bode = purpose == Purpose::Bode;
    let end = nyquist_frequency(ts);
    let mut each: Vec<Root> = channels.iter().flat_map(|c| roots(c, ts)).collect();
    each.sort_by(|a, b| a.frequency().total_cmp(&b.frequency()));
    let (low, high) = match (each.first(), each.last()) {
        (Some(a), Some(b)) if !given => (a.frequency().min(end) / MARGIN, b.frequency() * MARGIN),
        _ => shown,
    };
    let top = high.min(end);
    if low >= top {
        return Ok(vec![top]);
    }
    let decades = decades(low, top);
    let (least, most) = if bode { (40.0, 45.0) } else { (60.0, 60.0) };
    let density = (least / decades - 1e-9).ceil().clamp(15.0, most);
    let spacing = 10f64.ln() / density;
    // The upper half of the frequencies of a discrete-time model has its own samples.
    let half = end / 2.0;
    let (middle, upper) = if top > half { (half.max(low), top) } else { (top, top) };
    let mut w = Vec::new();
    let mut from = low;
    if !given && ts == 0.0 {
        for r in each.windows(2) {
            let (a, b) = (r[0].frequency(), r[1].frequency());
            if b / a > GAP * (1.0 - 1e-9) {
                let (stop, start) = (a * GAP.sqrt(), b / GAP.sqrt());
                w.extend(logarithmic(from, stop, count(density * (stop / from).log10())));
                w.extend(logarithmic(stop, start, count((start / stop).log10()) + 1));
                from = start;
            }
        }
    }
    if middle > from {
        w.extend(logarithmic(from, middle, count(density * self::decades(from, middle))));
    }
    let linear = (upper - middle) / 19.0;
    if upper > middle {
        if bode { w.extend(logarithmic(middle, upper, 6)) } else { w.extend((0..=19).map(|k| if k == 19 { upper } else { middle + linear * k as f64 })) }
    }
    // Around a resonance there are samples of its own, up to halfway to the next one.
    let most_damped = if bode { 0.4 } else { std::f64::consts::FRAC_1_SQRT_2 };
    let mut peaks: Vec<&Root> = each.iter().filter(|r| r.at.im > 0.0 && r.damping() < most_damped).collect();
    peaks.dedup_by(|a, b| a.at.sub(b.at).abs() <= 1e-9 * b.frequency());
    let near = |r: &&Root| if bode { around_peak(r, ts, spacing) } else { along_circle(r, ts, spacing, (half, linear)) };
    let mut own: Vec<(f64, f64, Vec<f64>)> = peaks.iter().map(near).collect();
    let mut between = Vec::new();
    for k in 1..own.len() {
        let limit = (peaks[k - 1].frequency() * peaks[k].frequency()).sqrt();
        if own[k - 1].1 > limit || own[k].0 < limit {
            own[k - 1].2.retain(|w| *w < limit);
            own[k].2.retain(|w| *w > limit);
            between.push(limit);
        }
    }
    let ends = if given { vec![low, top] } else { Vec::new() };
    w.retain(|w| own.iter().all(|(a, b, _)| w < a || w > b));
    w.extend(own.into_iter().flat_map(|o| o.2));
    if bode {
        w.extend(between);
    }
    if given {
        w.extend(ends);
        w.retain(|w| (low..=top).contains(w));
        return Ok(in_order(w));
    }
    if ts == 0.0 {
        for c in channels {
            w.extend(phase_extremes(c, low, high)?);
        }
    }
    let (first, last) = (1.0 - 1e-12, 1.0 + 1e-12);
    if bode {
        w.retain(|w| (shown.0 * first..=shown.1 * last).contains(w));
        w.extend(powers_of_ten(shown.0, shown.1));
        return Ok(in_order(w));
    }
    if ts != 0.0 {
        w.retain(|w| *w <= shown.1 * last);
    }
    if each.is_empty() {
        w.extend(powers_of_ten(shown.0, shown.1));
        return Ok(in_order(w));
    }
    // Towards zero, unless the response is infinite there, and towards infinite frequency.
    let start = channels.iter().map(|c| c.at(0.0)).collect::<R<Vec<C>>>()?;
    let bounded = start.iter().all(|h| h.abs().is_finite());
    let far = if ts == 0.0 { FAR } else { shown.1 };
    for k in [1, 3, 6, 10, 15] {
        let (below, above) = (low / 10f64.powi(k), high * 10f64.powi(k));
        if bounded && below >= 10.0 / FAR {
            w.push(below);
        }
        if ts == 0.0 && above <= FAR / 10.0 {
            w.push(above);
        }
    }
    if bounded {
        w.push(0.0);
    } else {
        w.retain(|w| *w >= shown.0 * first);
    }
    w.extend(powers_of_ten(if bounded { 1.0 / FAR } else { shown.0 }, far));
    Ok(in_order(w))
}

fn in_order(mut w: Vec<f64>) -> Vec<f64> {
    w.sort_by(f64::total_cmp);
    w.dedup_by(|a, b| *a - *b <= 4.0 * f64::EPSILON * *b);
    w
}

fn powers_of_ten(low: f64, high: f64) -> impl Iterator<Item = f64> {
    let (first, last) = ((low.log10() - 1e-9).ceil() as i32, (high.log10() + 1e-9).floor() as i32);
    (first..=last).map(|k| 10f64.powi(k))
}

/// Samples around a peak: the distance between them, on a logarithmic scale, grows from a small one
/// that depends on the damping up to the usual spacing an octave away. With the ends of the range.
fn around_peak(r: &Root, ts: f64, spacing: f64) -> (f64, f64, Vec<f64>) {
    let peak = r.peak(ts);
    // An undamped peak has no width.
    let first = 0.7 * spacing * r.damping().max(0.005).sqrt();
    let growth = 1.0 + (spacing - first) / std::f64::consts::LN_2;
    let (mut away, mut step) = (0.0, first);
    let mut w = vec![peak];
    while step < 0.75 * spacing {
        away += step;
        w.extend([peak * f64::exp(-away), peak * away.exp()]);
        step *= growth;
    }
    let (a, b) = (peak * f64::exp(-away), peak * away.exp());
    w.retain(|w| *w <= nyquist_frequency(ts));
    (a, b, w)
}

/// Samples around a resonance where the phase of its factor changes by 4 degrees from one to the
/// next, which are evenly spread along the circle that the response follows, as long as they are
/// closer together than the usual ones. Those are linear above the frequency `linear.0`.
fn along_circle(r: &Root, ts: f64, spacing: f64, linear: (f64, f64)) -> (f64, f64, Vec<f64>) {
    let (w0, damping) = (r.frequency(), r.damping());
    let mut w = vec![w0, r.peak(ts)];
    if damping < 1e-8 {
        // The response is infinite at w0; it is seen from both sides.
        w.extend([w0 * (1.0 - 1e-8), w0 * (1.0 + 1e-8)]);
        return (w0, w0, w);
    }
    let mut away = 0.0f64;
    for k in 1..=22 {
        let next = (damping * (4.0 * k as f64).to_radians().tan()).asinh();
        let below = w0 * f64::exp(-next);
        let usual = if below > linear.0 { linear.1 / below } else { spacing };
        if next - away > 0.72 * usual {
            break;
        }
        w.extend([below, w0 * next.exp()]);
        away = next;
    }
    w.retain(|w| *w <= nyquist_frequency(ts));
    (w0 * f64::exp(-away), w0 * away.exp(), w)
}

/// The frequencies where the phase of a continuous-time channel turns back.
fn phase_extremes(c: &Channel, low: f64, high: f64) -> R<Vec<f64>> {
    let slope = |w: f64| {
        let part = |r: &C| if is_zero(r) { 0.0 } else { -r.re / (r.re * r.re + (w - r.im).powi(2)) };
        let (zeros, poles) = (c.zeros.iter().map(part), c.poles.iter().map(part));
        let (up, down): (f64, f64) = (zeros.sum(), poles.sum());
        // What is left when all of it cancels is a rounding error.
        if (up - down).abs() <= 1e-9 * (up.abs() + down.abs()) { 0.0 } else { up - down }
    };
    if c.zeros.is_empty() || c.poles.is_empty() {
        return Ok(Vec::new());
    }
    let w: Vec<f64> = logarithmic(low, high, count(PER_DECADE * (high / low).log10())).collect();
    let mut found = Vec::new();
    let mut before: Option<(f64, f64)> = None;
    for w in w {
        let now = slope(w);
        if now == 0.0 {
            continue;
        }
        if let Some((v, _)) = before.filter(|b| (b.1 > 0.0) != (now > 0.0)) {
            found.push(crossing(|w| Ok(slope(w)), v, w)?);
        }
        before = Some((w, now));
    }
    Ok(found)
}

/// Whether a zero or pole makes a narrow peak or dip.
fn is_resonant(r: &C) -> bool {
    r.re.abs() < 0.3 * r.im.abs()
}

/// Logarithmically spaced frequencies with both ends, closer together around the resonances: for
/// drawing, and for looking for crossings.
fn grid(channels: &[Channel], ts: f64, (low, high): (f64, f64)) -> Vec<f64> {
    let high = high.min(nyquist_frequency(ts));
    if low >= high {
        return vec![high];
    }
    let decades = decades(low, high);
    let count = (decades * PER_DECADE).ceil().max(PER_DECADE);
    let mut w: Vec<f64> = (0..=count as usize).map(|k| {
        let part = decades * k as f64 / count;
        // In two steps where the whole factor is too large for a number.
        if part < 300.0 { low * 10f64.powf(part) } else { low * 10f64.powf(part / 2.0) * 10f64.powf(part / 2.0) }
    }).collect();
    w[count as usize] = high;
    let spacing = 10f64.powf(1.0 / PER_DECADE) - 1.0;
    for r in channels.iter().flat_map(|c| roots(c, ts)).map(|r| r.at).filter(|r| r.im > 0.0 && is_resonant(r)) {
        // From a small part of the width of the resonance to the usual spacing.
        let mut away = (r.re.abs() / 10.0).max(1e-6 * r.im);
        while away < 3.0 * spacing * r.im {
            w.extend([r.im - away, r.im + away]);
            away *= 1.3;
        }
        if r.re.abs() > 1e-8 * r.im {
            w.push(r.im);
        }
    }
    w.retain(|w| (low..=high).contains(w));
    w.sort_by(f64::total_cmp);
    w.dedup();
    w
}

/// Where `f` changes sign between `a` and `b`, to the last digit.
pub(crate) fn crossing(f: impl Fn(f64) -> R<f64>, mut a: f64, mut b: f64) -> R<f64> {
    let rising = f(b)? > 0.0;
    loop {
        let middle = a + (b - a) / 2.0;
        if middle <= a || middle >= b {
            return Ok(b);
        }
        if (f(middle)? > 0.0) == rising { b = middle } else { a = middle }
    }
}

/// The first frequency where the gain is `drop` dB from its value at 0; infinite when it never
/// falls so far.
fn bandwidth(it: &mut Interpreter, e: &Entry, drop: f64) -> R<f64> {
    if e.model.size() != (1, 1) {
        return rt_id("Control:general:FirstArgSISOModel", "The first input argument of the \"bandwidth\" command must be a SISO model.");
    }
    if !(drop < 0.0 && drop.is_finite()) {
        return rt_id("Control:analysis:bandwidth1", "The second input argument of the \"bandwidth\" command must be a real negative value expressed in dB.");
    }
    let level = e.dc_gains()?[0].abs() * 10f64.powf(drop / 20.0);
    if !level.is_finite() {
        it.emit_warning("The \"bandwidth\" command returns NaN for models with infinite DC gain.".to_string(), "Control:analysis:BandwidthNaN".to_string());
        return Ok(f64::NAN);
    }
    let c = Channel::all(e)?.swap_remove(0);
    if c.is_rounded_integrator() {
        return Ok(f64::INFINITY);
    }
    let excess = |w: f64| Ok(c.at(w)?.abs() - level);
    let mut before = 0.0;
    for w in c.wide_grid(level)? {
        if excess(w)? < 0.0 {
            return crossing(excess, before, w);
        }
        before = w;
    }
    Ok(f64::INFINITY)
}
