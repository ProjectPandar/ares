//! Filtered exact predicates for CGAL's symbolic Delaunay triangulation.
use super::super::self_intersection::exact::{exact_orient2d_f64, exact_orient3d_f64};
use super::big::{Big, common_exponent, det4, difference};

type Point = [f64; 3];

fn sign_of(x: f64) -> i32 {
    if x > 0.0 {
        1
    } else if x < 0.0 {
        -1
    } else {
        0
    }
}

fn det3_f64(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> (f64, f64) {
    let m0 = b[1] * c[2] - b[2] * c[1];
    let m1 = b[0] * c[2] - b[2] * c[0];
    let m2 = b[0] * c[1] - b[1] * c[0];
    let det = a[0] * m0 - a[1] * m1 + a[2] * m2;
    let abs = a[0].abs() * (b[1].abs() * c[2].abs() + b[2].abs() * c[1].abs())
        + a[1].abs() * (b[0].abs() * c[2].abs() + b[2].abs() * c[0].abs())
        + a[2].abs() * (b[0].abs() * c[1].abs() + b[1].abs() * c[0].abs());
    (det, abs)
}

pub(super) fn orientation(a: Point, b: Point, c: Point, d: Point) -> i32 {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let w = [d[0] - a[0], d[1] - a[1], d[2] - a[2]];
    let (det, abs) = det3_f64(u, v, w);
    if det.abs() > 1e-12 * abs {
        sign_of(det)
    } else {
        exact_orient3d_f64(a, b, c, d)
    }
}

pub(super) fn orient2d(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> i32 {
    let ux = b[0] - a[0];
    let uy = b[1] - a[1];
    let vx = c[0] - a[0];
    let vy = c[1] - a[1];
    let det = ux * vy - uy * vx;
    let abs = ux.abs() * vy.abs() + uy.abs() * vx.abs();
    if det.abs() > 1e-12 * abs {
        sign_of(det)
    } else {
        exact_orient2d_f64(a, b, c)
    }
}

pub(super) fn collinear(a: Point, b: Point, c: Point) -> bool {
    let common = common_exponent(&[a[0], a[1], a[2], b[0], b[1], b[2], c[0], c[1], c[2]]);
    let u = [
        difference(b[0], a[0], common),
        difference(b[1], a[1], common),
        difference(b[2], a[2], common),
    ];
    let v = [
        difference(c[0], a[0], common),
        difference(c[1], a[1], common),
        difference(c[2], a[2], common),
    ];
    let cx = u[1].mul(&v[2]).sub(&u[2].mul(&v[1]));
    let cy = u[2].mul(&v[0]).sub(&u[0].mul(&v[2]));
    let cz = u[0].mul(&v[1]).sub(&u[1].mul(&v[0]));
    cx.signum() == 0 && cy.signum() == 0 && cz.signum() == 0
}

fn det4_f64(rows: [[f64; 4]; 4]) -> (f64, f64) {
    let mut det = 0.0;
    let mut abs = 0.0;
    let perms: [[usize; 4]; 24] = [
        [0, 1, 2, 3],
        [0, 1, 3, 2],
        [0, 2, 1, 3],
        [0, 2, 3, 1],
        [0, 3, 1, 2],
        [0, 3, 2, 1],
        [1, 0, 2, 3],
        [1, 0, 3, 2],
        [1, 2, 0, 3],
        [1, 2, 3, 0],
        [1, 3, 0, 2],
        [1, 3, 2, 0],
        [2, 0, 1, 3],
        [2, 0, 3, 1],
        [2, 1, 0, 3],
        [2, 1, 3, 0],
        [2, 3, 0, 1],
        [2, 3, 1, 0],
        [3, 0, 1, 2],
        [3, 0, 2, 1],
        [3, 1, 0, 2],
        [3, 1, 2, 0],
        [3, 2, 0, 1],
        [3, 2, 1, 0],
    ];
    for p in perms {
        let sign = if inv_parity(&p) { -1.0 } else { 1.0 };
        let term = rows[0][p[0]] * rows[1][p[1]] * rows[2][p[2]] * rows[3][p[3]];
        det += sign * term;
        abs += term.abs();
    }
    (det, abs)
}

fn inv_parity(p: &[usize; 4]) -> bool {
    let mut inv = 0;
    for i in 0..4 {
        for j in i + 1..4 {
            if p[i] > p[j] {
                inv += 1;
            }
        }
    }
    inv % 2 == 1
}

fn sorted_indices(points: &[Point; 5], count: usize) -> [usize; 5] {
    let mut order = [0usize, 1, 2, 3, 4];
    order[..count].sort_by(|&i, &j| {
        points[i][0]
            .total_cmp(&points[j][0])
            .then_with(|| points[i][1].total_cmp(&points[j][1]))
            .then_with(|| points[i][2].total_cmp(&points[j][2]))
    });
    order
}

/// CGAL `side_of_oriented_sphere_3` with symbolic perturbation.
/// Returns -1 outside, 0 boundary, 1 inside for a positively oriented
/// finite cell `p0,p1,p2,p3`.
#[allow(clippy::too_many_arguments)]
pub(super) fn side_of_oriented_sphere(
    p0: Point,
    p1: Point,
    p2: Point,
    p3: Point,
    t: Point,
    perturb: bool,
) -> i32 {
    let rel = |p: Point| [p[0] - t[0], p[1] - t[1], p[2] - t[2]];
    let lift = |r: [f64; 3]| r[0] * r[0] + r[1] * r[1] + r[2] * r[2];
    let rp = rel(p0);
    let rq = rel(p1);
    let rr = rel(p2);
    let rs = rel(p3);
    // CGAL determinant rows: P, R, Q, S (Q and R swapped).
    let rows = [
        [rp[0], rp[1], rp[2], lift(rp)],
        [rr[0], rr[1], rr[2], lift(rr)],
        [rq[0], rq[1], rq[2], lift(rq)],
        [rs[0], rs[1], rs[2], lift(rs)],
    ];
    let (det, abs) = det4_f64(rows);
    let mut s = if det.abs() > 1e-12 * abs {
        sign_of(det)
    } else {
        exact_insphere(p0, p1, p2, p3, t)
    };
    if s == 0 && perturb {
        let pts = [p0, p1, p2, p3, t];
        let order = sorted_indices(&pts, 5);
        for &which in order.iter().take(5).skip(2).rev() {
            if which == 4 {
                s = -1;
                break;
            }
            let o = match which {
                3 => orientation(p0, p1, p2, t),
                2 => orientation(p0, p1, t, p3),
                1 => orientation(p0, t, p2, p3),
                0 => orientation(t, p1, p2, p3),
                _ => 0,
            };
            if o != 0 {
                s = o;
                break;
            }
        }
    }
    s
}

fn exact_insphere(p0: Point, p1: Point, p2: Point, p3: Point, t: Point) -> i32 {
    let values = [
        p0[0], p0[1], p0[2], p1[0], p1[1], p1[2], p2[0], p2[1], p2[2], p3[0], p3[1], p3[2], t[0],
        t[1], t[2],
    ];
    let e = common_exponent(&values);
    let min_exp = if e >= 0 { e } else { 2 * e };
    let row = |p: Point| -> [Big; 4] {
        let u = [
            difference(p[0], t[0], e),
            difference(p[1], t[1], e),
            difference(p[2], t[2], e),
        ];
        let sq = u[0].mul(&u[0]).add(&u[1].mul(&u[1])).add(&u[2].mul(&u[2]));
        let linear_shift = (e - min_exp) as u32;
        let lift_shift = (2 * e - min_exp) as u32;
        [
            u[0].shl_bits(linear_shift),
            u[1].shl_bits(linear_shift),
            u[2].shl_bits(linear_shift),
            sq.shl_bits(lift_shift),
        ]
    };
    let p_row: [Big; 4] = row(p0);
    let q_row: [Big; 4] = row(p1);
    let r_row: [Big; 4] = row(p2);
    let s_row: [Big; 4] = row(p3);
    let rows = [
        [&p_row[0], &p_row[1], &p_row[2], &p_row[3]],
        [&r_row[0], &r_row[1], &r_row[2], &r_row[3]],
        [&q_row[0], &q_row[1], &q_row[2], &q_row[3]],
        [&s_row[0], &s_row[1], &s_row[2], &s_row[3]],
    ];
    det4(rows)
}

/// CGAL `coplanar_orientationC3(p,q,r)`.
pub(super) fn coplanar_orientation(p: Point, q: Point, r: Point) -> i32 {
    let projections = [
        ([p[0], p[1]], [q[0], q[1]], [r[0], r[1]]),
        ([p[1], p[2]], [q[1], q[2]], [r[1], r[2]]),
        ([p[0], p[2]], [q[0], q[2]], [r[0], r[2]]),
    ];
    for (a, b, c) in projections {
        let o = orient2d(a, b, c);
        if o != 0 {
            return o;
        }
    }
    0
}

/// CGAL `coplanar_side_of_bounded_circle_3` with symbolic perturbation.
pub(super) fn coplanar_side_of_bounded_circle(
    p0: Point,
    p1: Point,
    p2: Point,
    t: Point,
    perturb: bool,
) -> i32 {
    let rel = |p: Point| [p[0] - t[0], p[1] - t[1], p[2] - t[2]];
    let lift = |r: [f64; 3]| r[0] * r[0] + r[1] * r[1] + r[2] * r[2];
    let p = rel(p0);
    let q = rel(p1);
    let r = rel(p2);
    let pq = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
    let pr = [r[0] - p[0], r[1] - p[1], r[2] - p[2]];
    let n = [
        pq[1] * pr[2] - pq[2] * pr[1],
        pq[2] * pr[0] - pq[0] * pr[2],
        pq[0] * pr[1] - pq[1] * pr[0],
    ];
    let n2 = n[0] * n[0] + n[1] * n[1] + n[2] * n[2];
    // CGAL rows are P, R, Q, normal.
    let rows = [
        [p[0], p[1], p[2], lift(p)],
        [r[0], r[1], r[2], lift(r)],
        [q[0], q[1], q[2], lift(q)],
        [n[0], n[1], n[2], n2],
    ];
    let (det, abs) = det4_f64(rows);
    let mut s = if det.abs() > 1e-12 * abs {
        sign_of(det)
    } else {
        exact_circle3(p0, p1, p2, t)
    };
    if s == 0 && perturb {
        let pts = [p0, p1, p2, t];
        let mut order = [0usize, 1, 2, 3];
        order.sort_by(|&i, &j| {
            pts[i][0]
                .total_cmp(&pts[j][0])
                .then_with(|| pts[i][1].total_cmp(&pts[j][1]))
                .then_with(|| pts[i][2].total_cmp(&pts[j][2]))
        });
        let local = coplanar_orientation(p0, p1, p2);
        for &which in order.iter().skip(1).rev() {
            if which == 3 {
                s = -1;
                break;
            }
            let o = match which {
                2 => coplanar_orientation(p0, p1, t),
                1 => coplanar_orientation(p0, t, p2),
                0 => coplanar_orientation(t, p1, p2),
                _ => 0,
            };
            if o != 0 {
                s = o * local;
                break;
            }
        }
        if s == 0 {
            s = -local;
        }
    }
    s
}

fn exact_circle3(p0: Point, p1: Point, p2: Point, t: Point) -> i32 {
    let values = [
        p0[0], p0[1], p0[2], p1[0], p1[1], p1[2], p2[0], p2[1], p2[2], t[0], t[1], t[2],
    ];
    let e = common_exponent(&values);
    let diff = |p: Point| -> [Big; 3] {
        [
            difference(p[0], t[0], e),
            difference(p[1], t[1], e),
            difference(p[2], t[2], e),
        ]
    };
    let p = diff(p0);
    let q = diff(p1);
    let r = diff(p2);
    let norm = |u: &[Big; 3]| u[0].mul(&u[0]).add(&u[1].mul(&u[1])).add(&u[2].mul(&u[2]));
    let pq = [q[0].sub(&p[0]), q[1].sub(&p[1]), q[2].sub(&p[2])];
    let pr = [r[0].sub(&p[0]), r[1].sub(&p[1]), r[2].sub(&p[2])];
    let n = [
        pq[1].mul(&pr[2]).sub(&pq[2].mul(&pr[1])),
        pq[2].mul(&pr[0]).sub(&pq[0].mul(&pr[2])),
        pq[0].mul(&pr[1]).sub(&pq[1].mul(&pr[0])),
    ];
    let n1 = norm(&n);
    let p1n = norm(&p);
    let r1n = norm(&r);
    let q1n = norm(&q);
    let min_exp = if e >= 0 { e } else { 4 * e };
    let lin = |x: &Big| x.shl_bits((e - min_exp) as u32);
    let lift = |x: &Big| x.shl_bits((2 * e - min_exp) as u32);
    let nlin = |x: &Big| x.shl_bits((2 * e - min_exp) as u32);
    let nl = n1.shl_bits((4 * e - min_exp) as u32);
    let rows = [
        [lin(&p[0]), lin(&p[1]), lin(&p[2]), lift(&p1n)],
        [lin(&r[0]), lin(&r[1]), lin(&r[2]), lift(&r1n)],
        [lin(&q[0]), lin(&q[1]), lin(&q[2]), lift(&q1n)],
        [nlin(&n[0]), nlin(&n[1]), nlin(&n[2]), nl],
    ];
    det4([
        [&rows[0][0], &rows[0][1], &rows[0][2], &rows[0][3]],
        [&rows[1][0], &rows[1][1], &rows[1][2], &rows[1][3]],
        [&rows[2][0], &rows[2][1], &rows[2][2], &rows[2][3]],
        [&rows[3][0], &rows[3][1], &rows[3][2], &rows[3][3]],
    ])
}
