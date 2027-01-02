//! `CGAL::Kernel::Construct_projected_point_3(Triangle_3, Point_3)` on EPICK
//! doubles (`Kernel/function_objects.h:3024-3265`).

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn squared_distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = sub(a, b);
    (d[0] * d[0] + d[1] * d[1]) + d[2] * d[2]
}

fn plane_from_points(p: [f64; 3], q: [f64; 3], r: [f64; 3]) -> [f64; 4] {
    let rp = sub(p, r);
    let rq = sub(q, r);
    let pa = rp[1] * rq[2] - rq[1] * rp[2];
    let pb = rp[2] * rq[0] - rq[2] * rp[0];
    let pc = rp[0] * rq[1] - rq[0] * rp[1];
    let pd = -pa * r[0] - pb * r[1] - pc * r[2];
    [pa, pb, pc, pd]
}

fn project_plane(plane: [f64; 4], p: [f64; 3]) -> [f64; 3] {
    let num = plane[0] * p[0] + plane[1] * p[1] + plane[2] * p[2] + plane[3];
    let den = plane[0] * plane[0] + plane[1] * plane[1] + plane[2] * plane[2];
    let lambda = num / den;
    [
        p[0] - lambda * plane[0],
        p[1] - lambda * plane[1],
        p[2] - lambda * plane[2],
    ]
}

fn project_line(p: [f64; 3], q: [f64; 3], point: [f64; 3]) -> [f64; 3] {
    let d = sub(q, p);
    let dp = sub(point, p);
    let lambda =
        (d[0] * dp[0] + d[1] * dp[1] + d[2] * dp[2]) / (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
    [
        p[0] + lambda * d[0],
        p[1] + lambda * d[1],
        p[2] + lambda * d[2],
    ]
}

fn inside_aux(
    w: [f64; 3],
    triangle: &[[f64; 3]; 3],
    q: [f64; 3],
    result: &mut [f64; 3],
    outside: &mut bool,
) -> bool {
    let [p1, p2, _p3] = *triangle;
    let v = cross(sub(p2, p1), sub(q, p1));
    if dot(v, w) < 0.0 {
        if dot(sub(q, p1), sub(p2, p1)) >= 0.0 && dot(sub(q, p2), sub(p1, p2)) >= 0.0 {
            *result = project_line(p1, p2, q);
            return true;
        }
        *outside = true;
    }
    false
}

fn nearest_point(origin: [f64; 3], p1: [f64; 3], p2: [f64; 3], p3: [f64; 3]) -> [f64; 3] {
    let d1 = squared_distance(origin, p1);
    let d2 = squared_distance(origin, p2);
    let d3 = squared_distance(origin, p3);
    if d2 >= d1 && d3 >= d1 {
        return p1;
    }
    if d3 >= d2 {
        return p2;
    }
    p3
}

pub(super) fn closest_point_on_triangle(
    query: [f64; 3],
    a: [f64; 3],
    b: [f64; 3],
    c: [f64; 3],
) -> [f64; 3] {
    let plane = plane_from_points(a, b, c);
    if plane[0] == 0.0 && plane[1] == 0.0 && plane[2] == 0.0 {
        let d_ab = squared_distance(a, b);
        let d_ac = squared_distance(a, c);
        let d_bc = squared_distance(b, c);
        return if d_ab > d_ac && d_ab > d_bc {
            project_line(a, b, query)
        } else if d_ac > d_bc {
            project_line(a, c, query)
        } else {
            project_line(b, c, query)
        };
    }
    let projection = project_plane(plane, query);
    let w = [plane[0], plane[1], plane[2]];
    let mut moved = [0.0; 3];
    let mut outside = false;
    let ab = [a, b, c];
    let bc = [b, c, a];
    let ca = [c, a, b];
    if inside_aux(w, &ab, projection, &mut moved, &mut outside)
        || inside_aux(w, &bc, projection, &mut moved, &mut outside)
        || inside_aux(w, &ca, projection, &mut moved, &mut outside)
    {
        return moved;
    }
    if outside {
        return nearest_point(projection, a, b, c);
    }
    projection
}
