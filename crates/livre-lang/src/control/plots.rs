//! The plots that the response functions draw when they are called without outputs.

use super::analysis::is_stable;
use super::freqresp::{nyquist_frequency, Locus, FAR};
use super::margins::Margins;
use super::metadata::{frequency_unit, seconds_in, TIME_UNITS};
use super::timeresp::{Entry, Input, Response};
use crate::builtins_funfun::fmt;
use crate::cplx::C;
use crate::error::LangError;
use crate::interp::Interpreter;
use crate::signal::poly::{real_col, real_row};
use crate::value::*;

type R<T> = Result<T, LangError>;

/// What a plot is added to.
struct Canvas {
    /// The axes keep their contents (`hold on`), and so do all the others of the same plot.
    held: bool,
    /// The unit of time of the axes, which is the one of the first plot in them.
    unit: String,
    /// What times in the unit of the first model are multiplied by to be in `unit`.
    factor: f64,
}

/// The current axes, for models in the unit `own`. Axes that keep a plot of a model have the label
/// that `label` gives for its unit. Of the axes of a `grid`, only the lowest ones have it.
fn canvas(it: &Interpreter, own: &str, label: fn(&str) -> String, grid: bool) -> Canvas {
    let held = crate::gfx::current_axes_hold(it);
    let figure = it.current_figure.filter(|_| held).map(|f| &it.figures[f]);
    let unit_of = |text: &str| TIME_UNITS.iter().copied().find(|u| text == label(u));
    let unit = figure.and_then(|f| {
        let others = f.axes.iter().filter(|_| grid);
        std::iter::once(&f.axes[f.current_axes]).chain(others).find_map(|a| unit_of(&a.xlabel))
    });
    let unit = unit.unwrap_or(own);
    Canvas { held, unit: unit.to_string(), factor: seconds_in(own) / seconds_in(unit) }
}

fn time_label(unit: &str) -> String {
    format!("Time ({unit})")
}

fn frequency_label(unit: &str) -> String {
    format!("Frequency ({})", frequency_unit(unit))
}

/// Chooses the axes `at` (from 1) of a grid.
fn subplot(it: &mut Interpreter, rows: usize, cols: usize, at: usize, held: bool) -> R<()> {
    it.call_function("subplot", [rows, cols, at].map(|v| Value::num(v as f64)).to_vec(), 0)?;
    if held {
        it.call_function("hold", vec![Value::chars("on")], 0)?;
    }
    Ok(())
}

/// `step`, `impulse` and `initial`: one axes for each pair of output and input.
pub(crate) fn responses(it: &mut Interpreter, input: Input, entries: &[Entry], poles: &[Vec<C>], all: &[Response]) -> R<()> {
    let (ny, nu) = entries[0].model.size();
    let (title, nu) = match input {
        Input::Step => ("Step Response", nu),
        Input::Impulse => ("Impulse Response", nu),
        Input::Initial(_) => ("Response to Initial Conditions", 1),
    };
    // The values each response settles at, if it does.
    let mut levels = Vec::with_capacity(entries.len());
    for (e, p) in entries.iter().zip(poles) {
        levels.push(match (is_stable(p, e.model.ts()), input) {
            (false, _) => None,
            (true, Input::Step) => Some(e.dc_gains()?.iter().map(|v| v.re).collect()),
            (true, _) => Some(vec![0.0; ny * nu]),
        });
    }
    let on = canvas(it, &entries[0].unit, time_label, ny * nu > 1);
    let times: Vec<Vec<f64>> = all.iter().map(|r| r.t.iter().map(|t| t * on.factor).collect()).collect();
    for i in 0..ny {
        for j in 0..nu {
            let k = i + j * ny;
            let mut args = Vec::new();
            for ((e, r), t) in entries.iter().zip(all).zip(&times) {
                line(it, &mut args, e, t, &r.y[k])?;
            }
            // A dotted line at the value each response settles at.
            let mut settled = 0;
            for (t, levels) in times.iter().zip(&levels) {
                let Some(levels) = levels.as_ref().filter(|_| !t.is_empty()) else { continue };
                let v = levels[k];
                args.extend([real_row(vec![t[0], t[t.len() - 1]]), real_row(vec![v, v]), Value::chars("k:")]);
                settled += 1;
            }
            panel(it, (ny, nu), (i, j), args, settled, &on)?;
        }
    }
    heading(it, title, ny * nu > 1)
}

/// `lsim`: one axes for each output, with the inputs in gray.
pub(crate) fn simulation(it: &mut Interpreter, entries: &[Entry], all: &[Response], inputs: &[&[f64]]) -> R<()> {
    let ny = entries[0].model.size().0;
    let on = canvas(it, &entries[0].unit, time_label, ny > 1);
    // All the models have the same times.
    let t: Vec<f64> = all[0].t.iter().map(|t| t * on.factor).collect();
    for i in 0..ny {
        let mut args = Vec::new();
        for (e, r) in entries.iter().zip(all) {
            line(it, &mut args, e, &t, &r.y[i])?;
        }
        for u in inputs {
            args.extend([real_col(t.clone()), real_col(u.to_vec()), Value::chars("k-")]);
        }
        panel(it, (ny, 1), (i, 0), args, inputs.len(), &on)?;
    }
    heading(it, "Linear Simulation Results", ny > 1)
}

/// The arguments of `plot` for one response; a discrete-time one is a staircase.
fn line(it: &mut Interpreter, args: &mut Vec<Value>, e: &Entry, t: &[f64], y: &[f64]) -> R<()> {
    let xy = vec![real_col(t.to_vec()), real_col(y.to_vec())];
    args.extend(if e.model.ts() == 0.0 { xy } else { it.call_function("stairs", xy, 2)? });
    args.extend(e.style.clone());
    Ok(())
}

/// Draws lines with `plot` or `semilogx`. The last `aids` lines are gray and out of the legend.
fn draw(it: &mut Interpreter, function: &str, args: Vec<Value>, aids: usize) -> R<()> {
    let lines = it.call_function(function, args, 1)?.into_iter().next().unwrap_or_else(Value::empty);
    let ids = crate::gfx::ids_of(&lines).unwrap_or_default();
    if aids > 0 {
        let h = crate::gfx::handles(it, &ids[ids.len().saturating_sub(aids)..]);
        it.call_function("set", vec![h, Value::chars("Color"), real_row(vec![0.5, 0.5, 0.5]), Value::chars("HandleVisibility"), Value::chars("off")], 0)?;
    }
    Ok(())
}

fn label(it: &mut Interpreter, function: &str, text: &str) -> R<()> {
    it.call_function(function, vec![Value::chars(text)], 0)?;
    Ok(())
}

/// The axes (i, j) of a grid of time responses.
fn panel(it: &mut Interpreter, (rows, cols): (usize, usize), (i, j): (usize, usize), args: Vec<Value>, aids: usize, on: &Canvas) -> R<()> {
    let several = rows * cols > 1;
    if several {
        subplot(it, rows, cols, i * cols + j + 1, on.held)?;
    }
    draw(it, "plot", args, aids)?;
    if several && cols > 1 && i == 0 {
        label(it, "title", &format!("From: In({})", j + 1))?;
    }
    if !several || i + 1 == rows {
        label(it, "xlabel", &time_label(&on.unit))?;
    }
    if !several {
        label(it, "ylabel", "Amplitude")?;
    } else if j == 0 {
        label(it, "ylabel", &format!("To: Out({})", i + 1))?;
    }
    Ok(())
}

fn heading(it: &mut Interpreter, title: &str, several: bool) -> R<()> {
    label(it, if several { "sgtitle" } else { "title" }, title)
}

// ---- frequency responses -------------------------------------------------------------------

/// `bode`: for each pair of output and input, the magnitude in dB above the phase in degrees.
/// `margins` marks the stability margins of a model of one channel.
pub(crate) fn bode(it: &mut Interpreter, entries: &[Entry], loci: &[Locus], margins: Option<&Margins>) -> R<()> {
    let (ny, nu) = entries[0].model.size();
    let db = |h: f64| 20.0 * h.log10();
    // The frequencies in the unit of the axes.
    let on = canvas(it, &entries[0].unit, frequency_label, true);
    let unit = frequency_unit(&on.unit);
    let shown: Vec<Vec<f64>> = loci.iter().zip(entries).map(|(l, e)| l.w.iter().map(|w| w / e.scale / on.factor).collect()).collect();
    let highest = shown.iter().flat_map(|w| w.last()).copied().fold(0.0, f64::max);
    let lowest = shown.iter().flatten().copied().filter(|w| *w > 0.0).fold(f64::INFINITY, f64::min);
    for i in 0..ny {
        for j in 0..nu {
            let k = i + j * ny;
            for phase in [false, true] {
                let mut args = Vec::new();
                let (mut bottom, mut top) = (f64::INFINITY, f64::NEG_INFINITY);
                for ((e, l), w) in entries.iter().zip(loci).zip(&shown) {
                    let y: Vec<f64> = if phase { l.phase[k].clone() } else { l.h[k].iter().map(|h| db(h.abs())).collect() };
                    for v in y.iter().filter(|v| v.is_finite()) {
                        (bottom, top) = (bottom.min(*v), top.max(*v));
                    }
                    args.extend([real_col(w.clone()), real_col(y)]);
                    args.extend(e.style.clone());
                }
                // A line at the Nyquist frequency, where a discrete-time response ends.
                let mut aids = 0;
                let mut aid = |x: [f64; 2], y: [f64; 2], style: &str| {
                    args.extend([real_row(x.to_vec()), real_row(y.to_vec()), Value::chars(style)]);
                    aids += 1;
                };
                for e in entries.iter().filter(|e| e.model.ts() != 0.0) {
                    let end = nyquist_frequency(e.model.ts()) / e.scale / on.factor;
                    aid([end, end], [bottom, top], "k-");
                }
                if let Some(m) = margins {
                    // The level that the margin is measured from, and the margin itself.
                    let at_gain = -db(m.gm);
                    let level = if phase { phase_at(&loci[0], m.wcp) - m.pm } else { 0.0 };
                    (bottom, top) = (bottom.min(level), top.max(level));
                    aid([lowest, highest], [level, level], "k:");
                    let (wcg, wcp) = (m.wcg / on.factor, m.wcp / on.factor);
                    for w in [wcg, wcp].into_iter().filter(|w| *w > 0.0 && w.is_finite()) {
                        aid([w, w], [bottom, top], "k--");
                    }
                    if !phase && wcg > 0.0 && wcg.is_finite() {
                        aid([wcg, wcg], [at_gain, 0.0], "k-");
                    } else if phase && wcp > 0.0 {
                        aid([wcp, wcp], [level, level + m.pm], "k-");
                    }
                }
                let row = 2 * i + usize::from(phase);
                subplot(it, 2 * ny, nu, row * nu + j + 1, on.held)?;
                draw(it, "semilogx", args, aids)?;
                if phase {
                    if on.held {
                        // The ticks also cover the plots that were there.
                        if let Some(Value::Num(l)) = it.call_function("ylim", Vec::new(), 1)?.first() {
                            (bottom, top) = (bottom.min(l.data[0]), top.max(l.data[1]));
                        }
                    }
                    phase_ticks(it, bottom, top)?;
                }
                if row == 0 && nu > 1 {
                    label(it, "title", &format!("From: In({})", j + 1))?;
                }
                if j == 0 {
                    let of = if ny > 1 { format!("To: Out({}) ", i + 1) } else { String::new() };
                    label(it, "ylabel", &(of + if phase { "Phase (deg)" } else { "Magnitude (dB)" }))?;
                }
                if row + 1 == 2 * ny {
                    label(it, "xlabel", &frequency_label(&on.unit))?;
                }
                if row == 0 && ny * nu == 1 {
                    label(it, "title", "Bode Diagram")?;
                    if let Some(m) = margins {
                        label(it, "subtitle", &fmt(&format!("Gm = %.3g dB (at %.3g {unit}) ,  Pm = %.3g deg (at %.3g {unit})"), &[db(m.gm), m.wcg / on.factor, m.pm, m.wcp / on.factor]))?;
                    }
                }
            }
        }
    }
    if ny * nu > 1 { label(it, "sgtitle", "Bode Diagram") } else { Ok(()) }
}

/// The phase at the frequency `w`, between the two nearest samples.
fn phase_at(l: &Locus, w: f64) -> f64 {
    let p = &l.phase[0];
    match l.w.iter().position(|v| *v >= w) {
        Some(0) => p[0],
        Some(k) => p[k - 1] + (p[k] - p[k - 1]) * (w - l.w[k - 1]) / (l.w[k] - l.w[k - 1]),
        None => p.last().copied().unwrap_or(0.0),
    }
}

/// Marks the phase axis at multiples of 45 degrees, or of more when there would be too many.
fn phase_ticks(it: &mut Interpreter, bottom: f64, top: f64) -> R<()> {
    let Some(step) = [45.0, 90.0, 180.0, 360.0].into_iter().find(|s| (top - bottom) / s <= 5.0) else { return Ok(()) };
    let slack = 1e-6 * step;
    let (first, last) = (((bottom + slack) / step).floor(), ((top - slack) / step).ceil());
    if !(last > first) {
        return Ok(());
    }
    let ticks: Vec<f64> = (0..=(last - first) as usize).map(|k| (first + k as f64) * step).collect();
    it.call_function("ylim", vec![real_row(vec![first * step, last * step])], 0)?;
    it.call_function("yticks", vec![real_row(ticks)], 0)?;
    Ok(())
}

/// `nyquist`: the response at positive and at negative frequencies, and the point -1. `whole`
/// adds both ends, zero and infinite frequency.
pub(crate) fn nyquist(it: &mut Interpreter, entries: &[Entry], loci: &[Locus], whole: bool) -> R<()> {
    let (ny, nu) = entries[0].model.size();
    let held = crate::gfx::current_axes_hold(it);
    for i in 0..ny {
        for j in 0..nu {
            let k = i + j * ny;
            let mut args = Vec::new();
            let mut limit: Option<f64> = None;
            for (e, l) in entries.iter().zip(loci) {
                let c = &l.channels[k];
                let inside = |w: f64| w > 0.0 && !(whole && w >= FAR);
                let mut half: Vec<(f64, C)> = l.w.iter().copied().zip(l.h[k].iter().copied()).filter(|p| inside(p.0)).collect();
                if whole {
                    half.insert(0, (0.0, c.at(0.0)?));
                    if e.model.ts() == 0.0 {
                        half.push((f64::INFINITY, c.at(f64::INFINITY)?));
                    }
                }
                // With real coefficients, the response at -w is the conjugate of the one at w.
                let real = e.model.is_real();
                let mirrored = half.iter().rev().map(|&(w, h)| if real { Ok(h.conj()) } else { c.at(-w) });
                let h = mirrored.chain(half.iter().map(|p| Ok(p.1))).collect::<R<Vec<C>>>()?;
                // The contour is broken at a pole on it.
                let part = |f: fn(&C) -> f64| h.iter().map(|h| if h.abs().is_finite() { f(h) } else { f64::NAN }).collect::<Vec<_>>();
                args.extend([real_col(part(|h| h.re)), real_col(part(|h| h.im))]);
                args.extend(e.style.clone());
                if let Some(size) = c.size_when_unbounded()? {
                    limit = Some(limit.unwrap_or(2.0).max(2.0 * size));
                }
            }
            args.extend([Value::num(-1.0), Value::num(0.0), Value::chars("r+")]);
            if ny * nu > 1 {
                subplot(it, ny, nu, i * nu + j + 1, held)?;
            }
            let lines = it.call_function("plot", args, 1)?.into_iter().next().unwrap_or_else(Value::empty);
            let ids = crate::gfx::ids_of(&lines).unwrap_or_default();
            let point = crate::gfx::handles(it, &ids[ids.len().saturating_sub(1)..]);
            it.call_function("set", vec![point, Value::chars("HandleVisibility"), Value::chars("off")], 0)?;
            if let Some(v) = limit {
                it.call_function("axis", vec![real_row(vec![-v, v, -v, v])], 0)?;
            }
            if nu > 1 && i == 0 {
                label(it, "title", &format!("From: In({})", j + 1))?;
            }
            if i + 1 == ny {
                label(it, "xlabel", "Real Axis")?;
            }
            if j == 0 {
                label(it, "ylabel", &if ny > 1 { format!("To: Out({})", i + 1) } else { "Imaginary Axis".to_string() })?;
            }
        }
    }
    heading(it, "Nyquist Diagram", ny * nu > 1)
}
