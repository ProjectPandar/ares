//! Exact integer-determinant orientation signs for f32 inputs.

type Point = [f32; 3];

/// Exact (mantissa, exponent) of an f32: value = mantissa * 2^exponent.
fn decompose(x: f32) -> (i128, i32) {
    if x == 0.0 {
        return (0, 0);
    }
    let bits = x.to_bits();
    let sign = if bits >> 31 == 1 { -1i128 } else { 1i128 };
    let exp = ((bits >> 23) & 0xff) as i32;
    let frac = (bits & 0x7f_ffff) as i128;
    if exp == 0 {
        (sign * frac, -149)
    } else {
        (sign * (frac | 0x80_0000), exp - 127 - 23)
    }
}

pub(super) fn exact_orient3d(a: Point, b: Point, c: Point, d: Point) -> Option<i32> {
    let diff = |p: Point, q: Point| -> Option<[(i128, i32); 3]> {
        let mut out = [(0i128, 0i32); 3];
        for k in 0..3 {
            let (mp, ep) = decompose(p[k]);
            let (mq, eq) = decompose(q[k]);
            let e = ep.min(eq);
            out[k] = (
                mp.checked_shl((ep - e) as u32)?
                    .checked_sub(mq.checked_shl((eq - e) as u32)?)?,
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
            out[k] = rows[k].0.checked_shl((rows[k].1 - common) as u32)?;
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

pub(super) fn exact_orient2d(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> Option<i32> {
    let diff = |q: [f32; 2], r: [f32; 2]| -> Option<[(i128, i32); 2]> {
        let mut out = [(0i128, 0i32); 2];
        for k in 0..2 {
            let (mq, eq) = decompose(q[k]);
            let (mr, er) = decompose(r[k]);
            let e = eq.min(er);
            out[k] = (
                mq.checked_shl((eq - e) as u32)?
                    .checked_sub(mr.checked_shl((er - e) as u32)?)?,
                e,
            );
        }
        Some(out)
    };
    let (u, v) = (diff(b, a)?, diff(p, a)?);
    let common = u.iter().chain(v.iter()).map(|&(_, e)| e).min()?;
    let aligned = |rows: [(i128, i32); 2]| -> Option<[i128; 2]> {
        Some([
            rows[0].0.checked_shl((rows[0].1 - common) as u32)?,
            rows[1].0.checked_shl((rows[1].1 - common) as u32)?,
        ])
    };
    let (u, v) = (aligned(u)?, aligned(v)?);
    let det = u[0]
        .checked_mul(v[1])?
        .checked_sub(u[1].checked_mul(v[0])?)?;
    Some(det.signum() as i32)
}
