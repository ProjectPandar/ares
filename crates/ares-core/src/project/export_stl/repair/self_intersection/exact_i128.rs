//! Orientation signs in i128, or `None` when a term does not fit.

/// Exact (mantissa, exponent) of an f64 with trailing mantissa zeroes
/// stripped: value = mantissa * 2^exponent.
fn decompose_fast(x: f64) -> (i128, i32) {
    if x == 0.0 {
        return (0, 0);
    }
    let bits = x.to_bits();
    let sign = if bits >> 63 == 1 { -1i128 } else { 1i128 };
    let exp = ((bits >> 52) & 0x7ff) as i32;
    let frac = bits & ((1u64 << 52) - 1);
    let (mut mantissa, mut exponent) = if exp == 0 {
        (frac, -1074)
    } else {
        (frac | (1u64 << 52), exp - 1023 - 52)
    };
    let trailing = mantissa.trailing_zeros();
    mantissa >>= trailing;
    exponent += trailing as i32;
    (sign * i128::from(mantissa), exponent)
}

fn shl_fit(x: i128, bits: u32) -> Option<i128> {
    if x == 0 {
        return Some(0);
    }
    if bits >= 128 {
        return None;
    }
    let width = 128 - x.unsigned_abs().leading_zeros();
    if width + bits > 126 {
        return None;
    }
    Some(x << bits)
}

pub(super) fn orient3d_i128(a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]) -> Option<i32> {
    let diff = |p: [f64; 3], q: [f64; 3]| -> Option<[(i128, i32); 3]> {
        let mut out = [(0i128, 0i32); 3];
        for k in 0..3 {
            let (mp, ep) = decompose_fast(p[k]);
            let (mq, eq) = decompose_fast(q[k]);
            let e = ep.min(eq);
            out[k] = (
                shl_fit(mp, (ep - e) as u32)?.checked_sub(shl_fit(mq, (eq - e) as u32)?)?,
                e,
            );
        }
        Some(out)
    };
    let (u, v, w) = (diff(b, a)?, diff(c, a)?, diff(d, a)?);
    let common = u
        .iter()
        .chain(v.iter())
        .chain(w.iter())
        .map(|&(_, e)| e)
        .min()?;
    let aligned = |rows: [(i128, i32); 3]| -> Option<[i128; 3]> {
        let mut out = [0i128; 3];
        for k in 0..3 {
            out[k] = shl_fit(rows[k].0, (rows[k].1 - common) as u32)?;
        }
        Some(out)
    };
    let (u, v, w) = (aligned(u)?, aligned(v)?, aligned(w)?);
    let term = |x: i128, y: i128, z: i128| x.checked_mul(y).and_then(|t| t.checked_mul(z));
    let det = term(u[0], v[1], w[2])?
        .checked_sub(term(u[0], v[2], w[1])?)?
        .checked_sub(term(u[1], v[0], w[2])?)?
        .checked_add(term(u[1], v[2], w[0])?)?
        .checked_add(term(u[2], v[0], w[1])?)?
        .checked_sub(term(u[2], v[1], w[0])?)?;
    Some(det.signum() as i32)
}

pub(super) fn orient2d_i128(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> Option<i32> {
    let diff = |q: [f64; 2], r: [f64; 2]| -> Option<[(i128, i32); 2]> {
        let mut out = [(0i128, 0i32); 2];
        for k in 0..2 {
            let (mq, eq) = decompose_fast(q[k]);
            let (mr, er) = decompose_fast(r[k]);
            let e = eq.min(er);
            out[k] = (
                shl_fit(mq, (eq - e) as u32)?.checked_sub(shl_fit(mr, (er - e) as u32)?)?,
                e,
            );
        }
        Some(out)
    };
    let (u, v) = (diff(b, a)?, diff(p, a)?);
    let common = u.iter().chain(v.iter()).map(|&(_, e)| e).min()?;
    let aligned = |rows: [(i128, i32); 2]| -> Option<[i128; 2]> {
        Some([
            shl_fit(rows[0].0, (rows[0].1 - common) as u32)?,
            shl_fit(rows[1].0, (rows[1].1 - common) as u32)?,
        ])
    };
    let (u, v) = (aligned(u)?, aligned(v)?);
    let det = u[0]
        .checked_mul(v[1])?
        .checked_sub(u[1].checked_mul(v[0])?)?;
    Some(det.signum() as i32)
}
