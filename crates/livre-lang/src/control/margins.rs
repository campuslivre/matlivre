//! Stability margins: `margin`.

use super::analysis::is_stable;
use super::class::is_model;
use super::errors;
use super::freqresp::{crossing, loci, nyquist_frequency, sweep, Channel, Purpose, Sweep};
use super::convert::to_tf;
use super::model::{Model, Ss, Tf};
use super::plots;
use super::ss_interconnect::feedback;
use super::statespace;
use super::timeresp::Entry;
use crate::builtins::Ret;
use crate::cplx::C;
use crate::error::{rt, rt_id, LangError};
use crate::interp::Interpreter;
use crate::signal::poly::roots_matlab;
use crate::value::*;

pub const NAMES: &[&str] = &["margin"];

type R<T> = Result<T, LangError>;

/// The gain margin (not in dB) at `wcg` and the phase margin in degrees at `wcp`.
pub(crate) struct Margins {
    pub gm: f64,
    pub pm: f64,
    pub wcg: f64,
    pub wcp: f64,
}

/// `[Gm,Pm,Wcg,Wcp] = margin(G)` or `margin(mag,phase,w)`, where w can be left out; without
/// outputs, the Bode plot of G with its margins.
pub fn call(it: &mut Interpreter, _name: &str, a: &[Value], nargout: usize) -> Ret {
    if nargout > 4 {
        return rt("Too many output arguments.");
    }
    let found = match a {
        [Value::Object(o), rest @ ..] if is_model(o) => {
            let entry = Entry::new(o)?;
            if entry.model.size() != (1, 1) {
                return rt_id("Control:analysis:margin1", "MARGIN requires a SISO model.");
            }
            let sweep = match rest {
                [] => Sweep::Auto,
                [w] if nargout == 0 => sweep(w)?,
                _ => return rt_id("Control:analysis:margin5", "Invalid syntax. Use [...]=MARGIN(SYS) or [...]=MARGIN(SYS,Focus=[FMIN,FMAX])."),
            };
            let found = of_model(&entry)?;
            if !closed_loop_is_stable(&entry.model)? {
                it.emit_warning("The closed-loop system is unstable.".to_string(), "Control:analysis:MarginUnstable".to_string());
            }
            if nargout == 0 {
                let entries = [entry];
                let loci = loci(&entries, &sweep, true, Purpose::Plot)?;
                plots::bode(it, &entries, &loci, Some(&found))?;
                return Ok(Some(Vec::new()));
            }
            found
        }
        [Value::Num(mag), Value::Num(phase), rest @ ..] if matches!(rest, [] | [Value::Num(_)]) => {
            // Without frequencies, the samples are numbered.
            let w = match rest {
                [Value::Num(w)] => w,
                _ => &Matrix::col((1..=mag.numel()).map(|k| k as f64).collect()),
            };
            if mag.numel() != w.numel() || phase.numel() != w.numel() || mag.is_complex() || phase.is_complex() || w.is_complex() {
                let text = "In the \"margin(MAG,PHASE,W)\" command, MAG, PHASE, and W must be vectors of real numbers with the same number of entries.";
                return rt_id("Control:analysis:margin2", text);
            }
            of_data(&mag.data, &phase.data, &w.data)
        }
        [_] => return errors::too_few_inputs(),
        _ => return rt("margin needs a tf, zpk or ss model, or the magnitude, the phase and the frequencies of a response."),
    };
    Ok(Some([found.gm, found.pm, found.wcg, found.wcp].map(Value::num).to_vec()))
}

fn closed_loop_is_stable(m: &Model) -> R<bool> {
    let m: &Tf = match m {
        Model::Tf(m) => m,
        Model::Zpk(m) => &to_tf(m)?,
        Model::Ss(m) => {
            let unit = Ss { a: Matrix::zeros(0, 0), b: Matrix::zeros(0, 1), c: Matrix::zeros(1, 0), d: Matrix::scalar(1.0), e: None, ts: m.ts };
            match feedback(m, &unit, -1.0)? {
                Some(closed) => return Ok(is_stable(&statespace::poles(&closed)?, m.ts)),
                None => &to_tf(&statespace::to_zpk(m)?)?,
            }
        }
    };
    let characteristic: Vec<C> = m.num[0].iter().zip(&m.den[0]).map(|(n, d)| n.add(*d)).collect();
    // The loop has no solution when 1 + G is zero.
    if characteristic.iter().all(|c| c.abs() == 0.0) {
        return Ok(false);
    }
    Ok(is_stable(&roots_matlab(&characteristic)?, m.ts))
}

/// The gain margin closest to 1 (0 dB) and the phase margin closest to 0. Without a crossing the
/// margin is infinite and its frequency NaN.
fn closest(gains: Vec<(f64, f64)>, phases: Vec<(f64, f64)>) -> Margins {
    let nearest = |all: Vec<(f64, f64)>, distance: fn(f64) -> f64| {
        all.into_iter().min_by(|a, b| distance(a.0).total_cmp(&distance(b.0))).unwrap_or((f64::INFINITY, f64::NAN))
    };
    let (gm, wcg) = nearest(gains, |g| g.ln().abs());
    let (pm, wcp) = nearest(phases, f64::abs);
    Margins { gm, pm, wcg, wcp }
}

/// How far a phase in degrees is from -180, above -180 up to 180.
fn phase_margin(phase: f64) -> f64 {
    180.0 - (-phase).rem_euclid(360.0)
}

/// Whether the response `v` at `w` is on the negative real axis up to a rounding error, and stays
/// there on both sides. Through a pole or a zero on the contour it changes its sign and its size.
fn passes(c: &Channel, w: f64, v: C) -> R<bool> {
    let on_axis = |h: C| h.re < 0.0 && h.im.abs() <= 0.1 * h.re.abs();
    let beside = |h: C| on_axis(h) && h.abs() < 2.0 * v.abs() && v.abs() < 2.0 * h.abs();
    Ok(on_axis(v) && beside(c.at(w * (1.0 - 1e-4))?) && beside(c.at(w * (1.0 + 1e-4))?))
}

fn of_model(e: &Entry) -> R<Margins> {
    let c = Channel::all(e)?.swap_remove(0);
    let w = c.wide_grid(1.0)?;
    let h = w.iter().map(|&w| c.at(w)).collect::<R<Vec<C>>>()?;
    let (mut gains, mut phases) = (Vec::new(), Vec::new());
    // The ends of the range: w = 0, and the Nyquist frequency or infinity.
    let end = nyquist_frequency(e.model.ts());
    let last = if end.is_finite() { c.at(end)? } else { c.value(C::new(f64::INFINITY, 0.0))? };
    for (h, w) in [(c.at(0.0)?, 0.0), (last, end)] {
        if w == 0.0 && c.is_rounded_integrator() {
            continue;
        }
        if h.im == 0.0 && h.re < 0.0 && h.re.is_finite() {
            gains.push((-1.0 / h.re, w));
        }
        if h.abs() == 1.0 {
            phases.push((phase_margin(h.arg().to_degrees()), w));
        }
    }
    // Points that are exactly real do not tell on which side the response is.
    let sided: Vec<usize> = (0..w.len()).filter(|&k| h[k].im != 0.0 && w[k] < end).collect();
    for p in sided.windows(2) {
        if (h[p[0]].im > 0.0) != (h[p[1]].im > 0.0) {
            let at = crossing(|w| Ok(c.at(w)?.im), w[p[0]], w[p[1]])?;
            let v = c.at(at)?;
            // The sign also changes through a pole or a zero on the axis; those are no crossings.
            let around = h[p[0]].abs().max(h[p[1]].abs());
            if v.re < 0.0 && v.im.abs() <= 1e-6 * v.re.abs() && v.abs() <= 1e3 * around {
                gains.push((1.0 / v.abs(), at));
            }
        }
    }
    // Where the response has few exact digits, as near several poles at z = 1, the imaginary part
    // does not get that small. Between points that are clearly on either side there is a crossing.
    let clear = |k: usize| h[k].im.abs() > c.rounding(w[k], h[k]);
    let sided: Vec<usize> = sided.into_iter().filter(|&k| clear(k)).collect();
    for p in sided.windows(2) {
        let (a, b) = (w[p[0]], w[p[1]]);
        if (h[p[0]].im > 0.0) != (h[p[1]].im > 0.0) && !gains.iter().any(|g| (a..=b).contains(&g.1)) {
            let at = crossing(|w| Ok(c.at(w)?.im), a, b)?;
            let v = c.at(at)?;
            if passes(&c, at, v)? {
                gains.push((1.0 / v.abs(), at));
            }
        }
    }
    let above = |h: C| h.abs() > 1.0;
    for k in 1..w.len() {
        if above(h[k - 1]) != above(h[k]) {
            let at = crossing(|w| Ok(c.at(w)?.abs() - 1.0), w[k - 1], w[k])?;
            phases.push((phase_margin(c.at(at)?.arg().to_degrees()), at));
        }
    }
    Ok(closest(gains, phases))
}

/// Where samples go through the levels `level(n)`, in order: between k-1 and k, and which part of
/// the way. `below(x)` is the n of the highest level that is not above x. A sample exactly on a level
/// counts as above it, but the first and the last one before a gap are a crossing if the next to
/// them is not on it.
fn crossings(x: &[f64], below: impl Fn(f64) -> f64, level: impl Fn(f64) -> f64) -> Vec<(usize, f64)> {
    let on_level = |v: f64| v == level(below(v));
    let is_gap = |v: Option<&f64>| v.is_none_or(|v| v.is_nan());
    let mut found = Vec::new();
    for k in 1..x.len() {
        let (from, to) = (x[k - 1], x[k]);
        let (first, last) = (below(from), below(to));
        if from == to || !(last - first).is_finite() {
            continue;
        }
        if on_level(from) && from < to && is_gap(k.checked_sub(2).map(|i| &x[i])) {
            found.push((k, 0.0));
        }
        let up = last > first;
        found.extend((0..(last - first).abs() as usize).map(|i| if up { first + 1.0 + i as f64 } else { first - i as f64 }).map(|n| (k, (from - level(n)) / (from - to))));
        if on_level(to) && from > to && is_gap(x.get(k + 1)) {
            found.push((k, 1.0));
        }
    }
    found
}

/// The margins of sampled data, interpolated in dB and degrees over the logarithm of the
/// frequency.
fn of_data(mag: &[f64], phase: &[f64], w: &[f64]) -> Margins {
    let db: Vec<f64> = mag.iter().map(|m| 20.0 * m.log10()).collect();
    // The next sample may not be finite, which does not matter for a crossing at a sample.
    let blend = |v: &[f64], (k, f): (usize, f64)| match f {
        0.0 => v[k - 1],
        1.0 => v[k],
        _ => v[k - 1] + (v[k] - v[k - 1]) * f,
    };
    let frequency = |(k, f): (usize, f64)| if w[k - 1] > 0.0 { w[k - 1] * (w[k] / w[k - 1]).powf(f) } else { blend(w, (k, f)) };
    // Each -180 + 360 n that the phase goes through.
    let turns = crossings(phase, |p| ((p + 180.0) / 360.0).floor(), |n| 360.0 * n - 180.0);
    let gains = turns.into_iter().map(|at| (10f64.powf(-blend(&db, at) / 20.0), frequency(at))).collect();
    let phases = crossings(&db, |x| if x >= 0.0 { 0.0 } else { -1.0 }, |_| 0.0).into_iter().map(|at| (phase_margin(blend(phase, at)), frequency(at))).collect();
    closest(gains, phases)
}
