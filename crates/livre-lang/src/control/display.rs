//! The text of a model: the fraction of each channel, in coefficients (`tf`) or in factors
//! (`zpk`), or the matrices (`ss`), then the sample time and the kind of model.

use super::class::{is_model, model_from};
use super::metadata;
use super::model::{is_zero, leading, period, Factors, Model, Ss, Variable, Zpk, ONE};
use crate::class::Object;
use crate::cplx::C;
use crate::display::fmt_g;
use crate::value::{Matrix, Value};

/// The columns of the Command Window that the matrices of an `ss` may take.
const LINE_WIDTH: usize = 80;

/// The characters of a name that the matrices of an `ss` show.
const NAME_WIDTH: usize = 12;

/// Whole coefficients from here on are written with an exponent: MATLAB R2026b writes 100000 but
/// 1e06.
const LONGEST_WHOLE: f64 = 1e6;

/// The columns from the left margin to the end of a polynomial that is broken over several lines.
const BROKEN_WIDTH: usize = 74;

/// `name = ...` for a model, in the Live Editor style or, with `command_window`, as `matlab -batch`
/// prints it. `None` for other objects.
pub fn object_text(name: &str, o: &Object, command_window: bool) -> Option<String> {
    if !is_model(o) {
        return None;
    }
    let text = format!("{name} =\n \n{}", body(o, &model_from(o).ok()?));
    Some(if command_window { format!("\n{text}\n") } else { text })
}

/// What `disp` shows of the model `m` in the object `o`: everything below the name.
pub(crate) fn body(o: &Object, m: &Model) -> String {
    let ((ny, nu), ts) = (m.size(), m.ts());
    let kind = match m {
        Model::Tf(_) => "transfer function",
        Model::Zpk(_) => "zero/pole/gain model",
        Model::Ss(_) => "state-space model",
    };
    if ny * nu == 0 {
        return format!("  Empty {}.", if matches!(m, Model::Zpk(_)) { "zero-pole-gain model" } else { kind });
    }
    let mut out: Vec<String> = Vec::new();
    if let Model::Ss(m) = m {
        matrices(m, o, &mut out);
    }
    let (inputs, outputs) = (metadata::names(o, "InputName"), metadata::names(o, "OutputName"));
    let is_named = |names: &[String]| names.iter().any(|n| !n.is_empty());
    let format = metadata::value(o, "DisplayFormat").text().unwrap_or_default();
    let has_heads = ny * nu > 1 || is_named(&inputs) || is_named(&outputs);
    for j in 0..if matches!(m, Model::Ss(_)) { 0 } else { nu } {
        if has_heads {
            let from = match inputs[j].as_str() {
                "" if nu > 1 => format!("input {}", j + 1),
                "" => "input".into(),
                name => format!("input \"{name}\""),
            };
            let to = match outputs[0].as_str() {
                _ if ny > 1 => "output...".into(),
                "" => "output:".into(),
                name => format!("output \"{name}\":"),
            };
            out.push(format!("  From {from} to {to}"));
        }
        for i in 0..ny {
            let k = i + j * ny;
            let (n, d) = match m {
                Model::Tf(m) => polynomials(&m.num[k], &m.den[k], m.variable),
                Model::Zpk(m) => factored(m, k, &format),
                Model::Ss(_) => unreachable!("written above"),
            };
            // The name or the number of the output goes next to the fraction bar.
            let label = match outputs[i].as_str() {
                _ if ny == 1 => "  ".into(),
                "" => format!("   {}:  ", i + 1),
                name => format!("   {name}:  "),
            };
            let margin = label.chars().count();
            let (lines, bar) = fraction(&n, &d, BROKEN_WIDTH.saturating_sub(margin));
            for (n, line) in lines.iter().enumerate() {
                let start = if n == bar { label.clone() } else { " ".repeat(margin) };
                out.push(start + line);
            }
            out.push(" ".into());
        }
    }
    for which in ["Input", "Output"] {
        group_table(which, &metadata::value(o, &format!("{which}Group")), &mut out);
    }
    let has_roots = |m: &Zpk| (0..ny * nu).any(|k| !is_zero(&m.k[k]) && !(m.z[k].is_empty() && m.p[k].is_empty()));
    let own_name = metadata::value(o, "Name").text().unwrap_or_default();
    if !own_name.is_empty() {
        out.push(format!("Name: {own_name}"));
    }
    if format != "roots" && ts != 0.0 && matches!(m, Model::Zpk(m) if has_roots(m)) {
        out.extend(["with w = (z-1)/Ts".into(), " ".into()]);
    }
    if ts < 0.0 {
        out.push("Sample time: unspecified".into());
    } else if ts > 0.0 {
        out.push(format!("Sample time: {} {}", fmt_g(ts, 5), metadata::time_unit(o)));
    }
    // The roots next to a gain of 0 are not shown and do not count.
    let is_static = match m {
        Model::Zpk(m) => !has_roots(m),
        m => m.is_static(),
    };
    out.push(match (is_static, ts == 0.0) {
        (true, _) => "Static gain.".into(),
        (false, true) => format!("Continuous-time {kind}."),
        (false, false) => format!("Discrete-time {kind}."),
    });
    out.join("\n")
}

/// The groups of the inputs or of the outputs, with the channels of each one.
fn group_table(which: &str, groups: &Value, out: &mut Vec<String>) {
    let Value::Struct(groups) = groups else { return };
    if groups.fields.is_empty() {
        return;
    }
    let channels = groups.elems[0].iter().map(|v| match v {
        Value::Num(m) => m.data.iter().map(|k| k.to_string()).collect::<Vec<_>>().join(","),
        _ => String::new(),
    });
    let rows: Vec<(String, String)> = [("Name".to_string(), "Channels".to_string())].into_iter().chain(groups.fields.iter().cloned().zip(channels)).collect();
    let widest = |of: fn(&(String, String)) -> &String| rows.iter().map(|r| of(r).chars().count()).max().unwrap_or(0);
    let (first, second) = (widest(|r| &r.0), widest(|r| &r.1));
    out.push(format!("{:1$}", format!("{which} groups:"), first + second + 6));
    out.extend(rows.iter().map(|(name, at)| format!("   {name:^first$}   {at:^second$}")));
}

/// The matrices, with a name for each state, input and output; only D when there are no states.
fn matrices(m: &Ss, o: &Object, out: &mut Vec<String>) {
    // Without names they have a letter and their number.
    let named = |property: &str, letter: char, count: usize| {
        let names = metadata::names(o, property);
        if names.iter().all(|n| n.is_empty()) {
            return (1..=count).map(|i| format!("{letter}{i}")).collect::<Vec<_>>();
        }
        names.iter().map(|n| if n.is_empty() { "?".into() } else { n.chars().take(NAME_WIDTH).collect() }).collect()
    };
    let (states, inputs, outputs) = (named("StateName", 'x', m.order()), named("InputName", 'u', m.d.cols()), named("OutputName", 'y', m.d.rows()));
    let all = [("A", &m.a, &states, &states), ("B", &m.b, &states, &inputs), ("C", &m.c, &outputs, &states), ("D", &m.d, &outputs, &inputs)];
    let e = m.e.as_ref().map(|e| ("E", e, &states, &states));
    for (name, m, rows, cols) in all[if m.order() == 0 { 3 } else { 0 }..].iter().chain(&e) {
        out.push(format!("  {name} = "));
        named_matrix(m, rows, cols, out);
    }
}

/// The rows of a matrix with the names of its rows and columns. All columns have the width of the
/// widest, and those that do not fit in a line follow below.
fn named_matrix(m: &Matrix, names: &[String], heads: &[String], out: &mut Vec<String>) {
    let (rows, cols) = (m.rows(), m.cols());
    let cells: Vec<String> = (0..rows * cols).map(|k| match C::new(m.data[k], m.im_at(k)) {
        c if c.im == 0.0 => fmt_g(c.re, 4),
        c => complex_text(c, |v| fmt_g(v, 4)),
    }).collect();
    let width = cells.iter().chain(heads).map(|t| t.chars().count()).max().unwrap_or(0);
    let margin = names.iter().map(|t| t.chars().count()).max().unwrap_or(0);
    let fit = (LINE_WIDTH.saturating_sub(3 + margin) / (width + 2)).max(1);
    let line = |name: &str, cells: &mut dyn Iterator<Item = &String>| {
        cells.fold(format!("   {name:margin$}"), |line, t| line + &format!("  {t:>width$}"))
    };
    for first in (0..cols).step_by(fit) {
        let last = (first + fit).min(cols);
        out.push(line("", &mut heads[first..last].iter()));
        for (i, name) in names.iter().enumerate() {
            out.push(line(name, &mut (first..last).map(|j| &cells[i + j * rows])));
        }
        out.push(" ".into());
    }
}

/// The longest line of a broken polynomial, and the longest one after the first, which has its own
/// margin.
const FIRST_LINE: usize = 68;
const NEXT_LINE: usize = 59;
const NEXT_MARGIN: usize = 8;

/// Numerator, bar and denominator, centered, and the position of the bar; only the numerator when
/// the denominator is 1. Both are given in parts, terms or factors, which stay whole when a side
/// has to be broken over lines of `width` columns.
fn fraction(n: &[String], d: &[String], width: usize) -> (Vec<String>, usize) {
    let (n, d) = (broken(n, width), broken(d, width));
    let longest = n.iter().chain(&d).map(|l| l.len()).max().unwrap_or(0);
    let is_broken = n.len() > 1 || d.len() > 1;
    let width = if is_broken { longest.max(width) } else { longest };
    let mut lines = side(&n, width, is_broken);
    if d == ["1"] {
        let middle = lines.len() / 2;
        return (lines, middle);
    }
    let bar = lines.len();
    lines.push("-".repeat(width));
    lines.extend(side(&d, width, is_broken));
    (lines, bar)
}

/// The parts in one line, or in several when they do not fit in one.
fn broken(parts: &[String], width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut from = 0;
    while from < parts.len() {
        let rest = parts[from..].join(" ");
        let (whole, longest) = if from == 0 { (width, FIRST_LINE.min(width.saturating_sub(2))) } else { (width.saturating_sub(NEXT_MARGIN), NEXT_LINE.min(width.saturating_sub(NEXT_MARGIN))) };
        if rest.len() <= whole {
            lines.push(rest);
            break;
        }
        // At least one part goes in each line.
        let mut line = parts[from].clone();
        from += 1;
        while from < parts.len() && line.len() + 1 + parts[from].len() <= longest {
            line += &format!(" {}", parts[from]);
            from += 1;
        }
        lines.push(line);
    }
    lines
}

/// One line in the middle, or several with blank lines around them: the first one on the left, the
/// last one on the right and the others after a margin. One line next to several on the other side
/// has blank lines around it too.
fn side(lines: &[String], width: usize, is_broken: bool) -> Vec<String> {
    let shown: Vec<String> = match lines {
        [line] => vec![format!("{}{line}", " ".repeat((width - line.len()) / 2))],
        [first, middle @ .., last] => {
            let middle = middle.iter().map(|line| format!("{:width$}", " ".repeat(NEXT_MARGIN) + line));
            std::iter::once(format!("{first:width$}")).chain(middle).chain([format!("{last:>width$}")]).collect()
        }
        [] => Vec::new(),
    };
    if !is_broken {
        return shown;
    }
    let blank = " ".repeat(shown.first().map_or(0, |line| line.len()));
    let mut out = vec![blank.clone()];
    out.extend(shown.into_iter().flat_map(|line| [line, blank.clone()]));
    out
}

/// The terms of the numerator and of the denominator of a channel. A gain is one number, and so is
/// a channel that is zero.
fn polynomials(n: &[C], d: &[C], variable: Variable) -> (Vec<String>, Vec<String>) {
    if let ([n], [d]) = (n, d) {
        let ratio = if *d == ONE { *n } else { n.div(*d) };
        return (terms(&[ratio], false, variable), vec!["1".into()]);
    }
    if n.iter().all(is_zero) {
        return (vec!["0".into()], vec!["1".into()]);
    }
    // The denominator is written without a leading minus sign.
    let lead = leading(d);
    let minus = lead.im == 0.0 && lead.re < 0.0;
    (terms(n, minus, variable), terms(d, minus, variable))
}

/// The terms of a polynomial, of its opposite with `minus`: `2 s^2`, `+ 3 s`, `- 4`. Whole
/// coefficients have all their digits and the others the four significant ones.
fn terms(p: &[C], minus: bool, variable: Variable) -> Vec<String> {
    let mut out = Vec::with_capacity(p.len());
    for (k, c) in p.iter().enumerate().filter(|(_, c)| !is_zero(c)) {
        let power = if variable.is_inverse() { -(k as i64) } else { (p.len() - 1 - k) as i64 };
        let base = power_text(variable, power);
        let c = if minus { C::new(-c.re, -c.im) } else { *c };
        let (negative, size) = match c {
            C { re, im } if im == 0.0 && re.fract() == 0.0 && re.abs() < LONGEST_WHOLE => (re < 0.0, format!("{}", re.abs())),
            c => coefficient(c, 4),
        };
        let sign = match (out.is_empty(), negative) {
            (true, true) => "-",
            (true, false) => "",
            (false, true) => "- ",
            (false, false) => "+ ",
        };
        out.push(if base.is_empty() {
            format!("{sign}{size}")
        } else if size == "1" {
            format!("{sign}{base}")
        } else {
            format!("{sign}{size} {base}")
        });
    }
    if out.is_empty() { vec!["0".into()] } else { out }
}

/// `s^2`, `s` or nothing.
fn power_text(variable: Variable, power: i64) -> String {
    match power {
        0 => String::new(),
        1 => variable.letter().to_string(),
        _ => format!("{}^{power}", variable.letter()),
    }
}

/// A number in a polynomial: `12`, `0.001235`, `1.235e04`.
fn number(v: f64, digits: usize) -> String {
    if v == 0.0 && v.is_sign_negative() {
        return "-0".into();
    }
    fmt_g(v, digits).replace("e+", "e")
}

/// Whether a coefficient is written after a minus sign, and its text without that sign.
fn coefficient(c: C, digits: usize) -> (bool, String) {
    if c.im == 0.0 {
        return (c.re < 0.0, number(c.re.abs(), digits));
    }
    (false, format!("({})", complex_text(c, |v| number(v, digits))))
}

fn complex_text(c: C, number: impl Fn(f64) -> String) -> String {
    format!("{}{}{}i", number(c.re), if c.im < 0.0 { '-' } else { '+' }, number(c.im.abs()))
}

/// The factors of the numerator and of the denominator of channel `k`, in a `DisplayFormat`.
fn factored(m: &Zpk, k: usize, format: &str) -> (Vec<String>, Vec<String>) {
    // Roots that are 0 but for the rounding of the largest one count as 0, but not a root like -1
    // next to -1e17: MATLAB shows 1e-10 next to 1e10 as 0, and 1e-5 as it is.
    let largest = m.z[k].iter().chain(&m.p[k]).fold(0.0, |most: f64, r| most.max(r.abs()));
    let small = (largest * f64::EPSILON).min(f64::EPSILON.sqrt());
    let (z, p, mut gain, variable) = (&m.z[k], &m.p[k], m.k[k], m.variable);
    if is_zero(&gain) {
        return (vec!["0".into()], vec!["1".into()]);
    }
    let (mut n, mut d) = if format == "roots" {
        (factors(z, small, variable), factors(p, small, variable))
    } else {
        let ((n, above), (d, below)) = (scaled_factors(z, m, format), scaled_factors(p, m, format));
        gain = gain.mul(above).div(below);
        (n, d)
    };
    if variable.is_inverse() {
        // (z - a) / ((z - b) (z - c)) = z^-1 (1 - a z^-1) / ((1 - b z^-1) (1 - c z^-1))
        let extra = p.len() as i64 - z.len() as i64;
        if extra != 0 {
            let side = if extra > 0 { &mut n } else { &mut d };
            side.insert(0, power_text(variable, -extra.abs()));
        }
    }
    let (negative, size) = coefficient(gain, 5);
    let sign = if negative { "-" } else { "" };
    let one = gain.im == 0.0 && gain.re.abs() == 1.0;
    if n.is_empty() || !one {
        n.insert(0, format!("{sign}{size}"));
    } else if negative {
        n[0].insert_str(0, "- ");
    }
    if d.is_empty() {
        d.push("1".into());
    }
    (n, d)
}

/// The factors of a polynomial with these roots: the powers of the variable, the real roots, the
/// conjugate pairs and then the other complex roots, `s (s+1)^2 (s^2 + 2s + 5) (s-i)`.
fn factors(roots: &[C], small: f64, variable: Variable) -> Vec<String> {
    let others: Vec<C> = roots.iter().copied().filter(|r| r.abs() > small).collect();
    let at_origin = (roots.len() - others.len()) as i64;
    let mut out = Vec::new();
    if at_origin > 0 && !variable.is_inverse() {
        out.push(power_text(variable, at_origin));
    }
    let Factors { real, pairs, single } = Factors::of(&others);
    repeated(&mut out, &real, |r| short_text(&[1.0, -r], "", variable));
    repeated(&mut out, &pairs, |r| short_text(&[1.0, -2.0 * r.re, r.re * r.re + r.im * r.im], " ", variable));
    repeated(&mut out, &single, |r| {
        let (negative, size) = root_text(*r);
        let sign = if negative { '+' } else { '-' };
        if variable.is_inverse() { format!("(1 {sign} {size}{})", variable.text()) } else { format!("({}{sign}{size})", variable.letter()) }
    });
    out
}

/// The factors in terms of natural frequencies, `(1 + 0.2(s/3) + (s/3)^2)`, or of time constants,
/// `(1+0.5s)`, and the number that multiplies them. In discrete time they are in w = (z-1)/Ts.
fn scaled_factors(roots: &[C], m: &Zpk, format: &str) -> (Vec<String>, C) {
    let (mut factor, mut others) = (ONE, Vec::with_capacity(roots.len()));
    let (x, ts) = if m.ts == 0.0 { (m.variable.letter(), 1.0) } else { ("w", period(m.ts)) };
    for r in roots {
        let r = if m.ts == 0.0 { *r } else { C::new((r.re - 1.0) / ts, r.im / ts) };
        // x - r = -r (1 - x/r)
        factor = factor.mul(if is_zero(&r) { C::new(ts, 0.0) } else { C::new(-r.re * ts, -r.im * ts) });
        others.push(r);
    }
    let mut out = Vec::new();
    // The powers of s come first, but those of w stay in the order of the roots.
    if m.ts == 0.0 {
        others.sort_by_key(|r| !is_zero(r));
    }
    // The variable next to a frequency or to its inverse.
    let scaled = |frequency: f64| {
        let is_frequency = format == "frequency";
        match number(if is_frequency { frequency } else { 1.0 / frequency }, 4).as_str() {
            "1" => x.to_string(),
            size if is_frequency => format!("{x}/{size}"),
            size => format!("{size}{x}"),
        }
    };
    let Factors { real, pairs, single } = Factors::of(&others);
    if single.is_empty() {
        factor.im = 0.0;
    }
    repeated(&mut out, &real, |r| if *r == 0.0 { x.to_string() } else { format!("(1{}{})", if *r > 0.0 { '-' } else { '+' }, scaled(r.abs())) });
    repeated(&mut out, &pairs, |r| {
        let frequency = r.abs();
        let x = match scaled(frequency) {
            x if x.len() == 1 => x,
            x => format!("({x})"),
        };
        // Twice the damping ratio.
        let middle = -2.0 * r.re / frequency;
        let sign = if middle < 0.0 { '-' } else { '+' };
        match number(middle.abs(), 4).as_str() {
            "0" => format!("(1 + {x}^2)"),
            "1" => format!("(1 {sign} {x} + {x}^2)"),
            size => format!("(1 {sign} {size}{x} + {x}^2)"),
        }
    });
    repeated(&mut out, &single, |r| {
        let is_frequency = format == "frequency";
        let (negative, size) = root_text(if is_frequency { *r } else { ONE.div(*r) });
        let sign = if negative { '+' } else { '-' };
        if is_frequency { format!("(1{sign}{x}/{size})") } else { format!("(1{sign}{size}{x})") }
    });
    (out, factor)
}

/// Like `coefficient`, but an imaginary number also has its sign outside: `i`, `2i`.
fn root_text(r: C) -> (bool, String) {
    if r.re != 0.0 || r.im == 0.0 {
        return coefficient(r, 4);
    }
    let size = if r.im.abs() == 1.0 { String::new() } else { number(r.im.abs(), 4) };
    (r.im < 0.0, size + "i")
}

/// The text of each different root, with the number of times it appears as an exponent.
fn repeated<T: PartialEq>(out: &mut Vec<String>, roots: &[T], text: impl Fn(&T) -> String) {
    let mut counts: Vec<(&T, usize)> = Vec::with_capacity(roots.len());
    for r in roots {
        match counts.iter_mut().find(|(seen, _)| *seen == r) {
            Some((_, n)) => *n += 1,
            None => counts.push((r, 1)),
        }
    }
    out.extend(counts.into_iter().map(|(r, n)| if n == 1 { text(r) } else { format!("{}^{n}", text(r)) }));
}

/// One factor in parentheses, `(s-1)` or `(s^2 + 2s + 5)`, with `space` around its signs.
fn short_text(p: &[f64], space: &str, variable: Variable) -> String {
    let mut out = String::from("(");
    for (i, &c) in p.iter().enumerate().filter(|(_, c)| **c != 0.0) {
        let power = if variable.is_inverse() { -(i as i64) } else { (p.len() - 1 - i) as i64 };
        let base = power_text(variable, power);
        if i > 0 {
            out += &format!("{space}{}{space}", if c < 0.0 { '-' } else { '+' });
        }
        if base.is_empty() || c.abs() != 1.0 {
            out += &number(c.abs(), 4);
        }
        out += &base;
    }
    out + ")"
}
