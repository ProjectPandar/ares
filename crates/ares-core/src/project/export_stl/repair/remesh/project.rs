//! `Construct_projected_point_3` for triangles (`Kernel/function_objects.h:3024-3280`).
use super::geom::Point;

pub(super) fn closest_point_on_triangle(origin: Point, a: Point, b: Point, c: Point) -> Point {
    let (pa, pb, pc, pd) = supporting_plane(a, b, c);
    if pa == 0.0 && pb == 0.0 && pc == 0.0 {
        return degenerate_triangle(origin, a, b, c);
    }
    let num = pa * origin[0] + pb * origin[1] + pc * origin[2] + pd;
    let den = pa * pa + pb * pb + pc * pc;
    let lambda = num / den;
    let proj = [
        origin[0] - lambda * pa,
        origin[1] - lambda * pb,
        origin[2] - lambda * pc,
    ];
    let w = [pa, pb, pc];
    let mut outside = false;
    for (p1, p2) in [(a, b), (b, c), (c, a)] {
        let v = cross(sub(p2, p1), sub(proj, p1));
        if dot(v, w) < 0.0 {
            if dot(sub(proj, p1), sub(p2, p1)) >= 0.0 && dot(sub(proj, p2), sub(p1, p2)) >= 0.0 {
                return line_projection(p1, p2, proj);
            }
            outside = true;
        }
    }
    if !outside {
        return proj;
    }
    let d1 = squared_distance(proj, a);
    let d2 = squared_distance(proj, b);
    let d3 = squared_distance(proj, c);
    if d2 >= d1 && d3 >= d1 {
        a
    } else if d3 >= d2 {
        b
    } else {
        c
    }
}

fn supporting_plane(a: Point, b: Point, c: Point) -> (f64, f64, f64, f64) {
    let rpx = a[0] - c[0];
    let rpy = a[1] - c[1];
    let rpz = a[2] - c[2];
    let rqx = b[0] - c[0];
    let rqy = b[1] - c[1];
    let rqz = b[2] - c[2];
    let pa = rpy * rqz - rqy * rpz;
    let pb = rpz * rqx - rqz * rpx;
    let pc = rpx * rqy - rqx * rpy;
    let pd = -pa * c[0] - pb * c[1] - pc * c[2];
    (pa, pb, pc, pd)
}

fn degenerate_triangle(origin: Point, a: Point, b: Point, c: Point) -> Point {
    let ab = sub(b, a);
    let ac = sub(c, a);
    let bc = sub(c, b);
    let linf_ab = ab[0].max(ab[1]).max(ab[2]);
    let linf_ac = ac[0].max(ac[1]).max(ac[2]);
    let linf_bc = bc[0].max(bc[1]).max(bc[2]);
    if linf_ab > linf_ac {
        if linf_ab > linf_bc {
            segment_closest(a, b, origin)
        } else {
            segment_closest(b, c, origin)
        }
    } else if linf_ac > linf_bc {
        segment_closest(a, c, origin)
    } else {
        segment_closest(b, c, origin)
    }
}

fn segment_closest(a: Point, b: Point, query: Point) -> Point {
    if a[0] == b[0] && a[1] == b[1] && a[2] == b[2] {
        return a;
    }
    let d = sub(b, a);
    if dot(d, sub(query, a)) <= 0.0 {
        return a;
    }
    if dot(d, sub(query, b)) >= 0.0 {
        return b;
    }
    line_projection(a, b, query)
}

fn line_projection(a: Point, b: Point, p: Point) -> Point {
    let ldx = b[0] - a[0];
    let ldy = b[1] - a[1];
    let ldz = b[2] - a[2];
    let dpx = p[0] - a[0];
    let dpy = p[1] - a[1];
    let dpz = p[2] - a[2];
    let lambda = (ldx * dpx + ldy * dpy + ldz * dpz) / (ldx * ldx + ldy * ldy + ldz * ldz);
    [
        a[0] + lambda * ldx,
        a[1] + lambda * ldy,
        a[2] + lambda * ldz,
    ]
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn squared_distance(a: Point, b: Point) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}
