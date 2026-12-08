pub(crate) type Vec3 = [f64; 3];

pub(crate) fn sub3(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn dot3(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross3(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `AABBTreeIndirect::detail::intersect_triangle` (`AABBTreeIndirect.hpp:319-367`), Möller's
/// `intersect_triangle1`: the ray's distance to the triangle when it hits.
pub(crate) fn intersect_triangle(
    orig: Vec3,
    dir: Vec3,
    [vert0, vert1, vert2]: [Vec3; 3],
    eps: f64,
) -> Option<f64> {
    let edge1 = sub3(vert1, vert0);
    let edge2 = sub3(vert2, vert0);
    let pvec = cross3(dir, edge2);
    let det = dot3(edge1, pvec);
    let tvec = sub3(orig, vert0);
    let u = dot3(tvec, pvec);
    let qvec = cross3(tvec, edge1);
    let v = dot3(dir, qvec);
    if det > eps {
        if u < 0.0 || u > det || v < 0.0 || u + v > det {
            return None;
        }
    } else if det < -eps {
        if u > 0.0 || u < det || v > 0.0 || u + v < det {
            return None;
        }
    } else {
        return None;
    }
    Some(dot3(edge2, qvec) * (1.0 / det))
}
