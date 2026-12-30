//! Conversions between the classes. Those of state-space models are in `statespace`.

use super::model::{leading, real_factors, Model, Poly, Ss, Tf, Zpk, ONE, ZERO};
use super::statespace;
use crate::cplx::C;
use crate::error::LangError;
use crate::signal::poly::{poly_of, roots_matlab};

type R<T> = Result<T, LangError>;

/// Any model as a transfer function.
pub(crate) fn tf_of(m: Model) -> R<Tf> {
    match m {
        Model::Tf(m) => Ok(m),
        Model::Zpk(m) => to_tf(&m),
        Model::Ss(m) => to_tf(&statespace::to_zpk(&m)?),
    }
}

/// Any model as zeros, poles and gains.
pub(crate) fn zpk_of(m: Model) -> R<Zpk> {
    match m {
        Model::Tf(m) => to_zpk(&m),
        Model::Zpk(m) => Ok(m),
        Model::Ss(m) => statespace::to_zpk(&m),
    }
}

/// Any model in state space.
pub(crate) fn ss_of(m: Model) -> R<Ss> {
    match m {
        Model::Tf(m) => statespace::from_tf(&m),
        Model::Zpk(m) => statespace::from_zpk(&m),
        Model::Ss(m) => Ok(m),
    }
}

/// The coefficients of a zero-pole-gain model.
pub(crate) fn to_tf(m: &Zpk) -> R<Tf> {
    let (num, den) = (m.z.iter().zip(&m.p).zip(&m.k))
        .map(|((z, p), k)| {
            // In powers of z^-1 too, the coefficients of both polynomials must correspond.
            let len = z.len().max(p.len()) + 1;
            (expand(z, *k, len), expand(p, ONE, len))
        })
        .unzip();
    Tf::new(m.ny, m.nu, num, den, m.variable, m.ts)
}

/// The coefficients of gain (x - r1)(x - r2)..., after as many zeros as `len` needs.
pub(crate) fn expand(roots: &[C], gain: C, len: usize) -> Poly {
    let mut out = vec![ZERO; len - roots.len() - 1];
    let Some(f) = real_factors(roots) else {
        out.extend(poly_of(roots).into_iter().map(|c| c.mul(gain)));
        return out;
    };
    let mut p = Vec::with_capacity(roots.len() + 1);
    p.push(1.0);
    // Each product is done in place, from the last coefficient to the first.
    for r in f.real {
        p.push(0.0);
        for i in (1..p.len()).rev() {
            p[i] -= r * p[i - 1];
        }
    }
    for r in f.pairs {
        let (b, c) = (-2.0 * r.re, r.re * r.re + r.im * r.im);
        p.extend([0.0, 0.0]);
        for i in (2..p.len()).rev() {
            p[i] += b * p[i - 1] + c * p[i - 2];
        }
        p[1] += b;
    }
    out.extend(p.into_iter().map(|c| C::new(gain.re * c, gain.im * c)));
    out
}

/// The zeros, poles and gains of a transfer function. Without the roots of one of its polynomials,
/// because a coefficient is not finite, all of its gains are NaN.
pub(crate) fn to_zpk(m: &Tf) -> R<Zpk> {
    if m.num.iter().chain(&m.den).any(|p| p.len() > 1 && p.iter().any(|c| !(c.re.is_finite() && c.im.is_finite()))) {
        let none = vec![Vec::new(); m.num.len()];
        return Ok(Zpk { ny: m.ny, nu: m.nu, z: none.clone(), p: none, k: vec![C::new(f64::NAN, 0.0); m.num.len()], variable: m.variable, ts: m.ts });
    }
    let p = distinct_roots(&m.den)?;
    let z = distinct_roots(&m.num)?;
    let k = m.num.iter().zip(&m.den).map(|(n, d)| leading(n).div(leading(d))).collect();
    Ok(Zpk { ny: m.ny, nu: m.nu, z, p, k, variable: m.variable, ts: m.ts })
}

/// The computed roots of `p`, where those around a multiple root are replaced by it. Rounding moves
/// a root of multiplicity m by about eps^(1/m), but not the mean of its m copies.
fn merged(mut roots: Vec<C>, p: &Poly) -> Vec<C> {
    // Rounding does not explain a larger change of a coefficient, relative to its largest term.
    const TOLERANCE: f64 = 16.0 * f64::EPSILON;
    // How far a multiple root may move, in units of eps^(1/m).
    const SPREAD: f64 = 10.0;
    let n = roots.len();
    let lead = leading(p);
    let sizes: Vec<C> = roots.iter().map(|r| C::new(-r.abs(), 0.0)).collect();
    let largest = product_of(&sizes);
    let skipped = p.len() - n - 1;
    let fits = |roots: &[C]| {
        let q = product_of(roots);
        (0..=n).all(|k| q[k].mul(lead).sub(p[skipped + k]).abs() <= TOLERANCE * (n as f64) * largest[k].abs() * lead.abs())
    };
    let is_real = p.iter().all(|c| c.im == 0.0);
    let mut done = vec![false; n];
    for i in 0..n {
        if done[i] || roots[i].abs() == 0.0 {
            continue;
        }
        // The others, the nearest first.
        let distance = |k: usize| roots[k].sub(roots[i]).abs();
        let mut near: Vec<usize> = (0..n).filter(|&k| !done[k]).collect();
        near.sort_by(|&a, &b| distance(a).total_cmp(&distance(b)));
        for m in (2..=near.len()).rev() {
            let group = &near[..m];
            let limit = SPREAD * f64::EPSILON.powf(1.0 / m as f64) * roots[i].abs();
            if distance(group[m - 1]) > limit {
                continue;
            }
            let sum = group.iter().fold(ZERO, |sum, &k| C::new(sum.re + roots[k].re, sum.im + roots[k].im));
            let mut mean = C::new(sum.re / m as f64, sum.im / m as f64);
            // Around a real root come conjugate pairs.
            if is_real && mean.im.abs() <= limit {
                mean.im = 0.0;
            }
            let mut trial = roots.clone();
            let mut taken = group.to_vec();
            taken.iter().for_each(|&k| trial[k] = mean);
            if is_real && mean.im != 0.0 {
                // The conjugates of the group are around the conjugate of its mean.
                let other = near[m..].iter().copied().filter(|&k| roots[k].sub(mean.conj()).abs() <= limit).take(m).collect::<Vec<_>>();
                if other.len() < m {
                    continue;
                }
                other.iter().for_each(|&k| trial[k] = mean.conj());
                taken.extend(other);
            }
            if fits(&trial) {
                taken.iter().for_each(|&k| done[k] = true);
                roots = trial;
                break;
            }
        }
        done[i] = true;
    }
    roots
}

/// The coefficients of the polynomial with these roots and leading coefficient 1.
fn product_of(roots: &[C]) -> Poly {
    let mut p = vec![ONE];
    for r in roots {
        p.push(ZERO);
        for k in (1..p.len()).rev() {
            p[k] = p[k].sub(p[k - 1].mul(*r));
        }
    }
    p
}

/// The roots of every polynomial. Finding them is the costly part, so channels with the same
/// polynomial share the work.
fn distinct_roots(polys: &[Poly]) -> R<Vec<Vec<C>>> {
    let mut all: Vec<Vec<C>> = Vec::with_capacity(polys.len());
    for (i, p) in polys.iter().enumerate() {
        let roots = match polys[..i].iter().position(|q| q == p) {
            Some(same) => all[same].clone(),
            None => merged(roots_matlab(p)?, p),
        };
        all.push(roots);
    }
    Ok(all)
}
