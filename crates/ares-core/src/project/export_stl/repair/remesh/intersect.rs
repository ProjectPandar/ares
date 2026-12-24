use super::super::Face;
use super::geom::{
    Point, coplanar_orientation, is_degenerate_face, orient2d, orient3d, point_in_triangle_2d,
    segments_2d,
};
use super::mesh::Mesh;

fn shared_edge(f: Face, g: Face) -> Option<[usize; 4]> {
    for (i, &a) in f.iter().enumerate() {
        let b = f[(i + 1) % 3];
        let c = f[(i + 2) % 3];
        for (j, &v) in g.iter().enumerate() {
            if v == b && g[(j + 1) % 3] == a {
                return Some([a, b, c, g[(j + 2) % 3]]);
            }
        }
    }
    None
}

fn strictly_same_side(s: [i32; 3]) -> bool {
    s.iter().all(|&x| x > 0) || s.iter().all(|&x| x < 0)
}

fn same_side_or_zero(s: [i32; 3]) -> bool {
    s.iter().all(|&x| x >= 0) || s.iter().all(|&x| x <= 0)
}

fn coplanar_intersect(t1: [Point; 3], t2: [Point; 3]) -> bool {
    let (u, v) = [(0, 1), (1, 2), (0, 2)]
        .into_iter()
        .find(|&(u, v)| {
            orient2d(
                [t1[0][u], t1[0][v]],
                [t1[1][u], t1[1][v]],
                [t1[2][u], t1[2][v]],
            ) != 0
        })
        .unwrap_or((0, 1));
    let a: [[f64; 2]; 3] = t1.map(|p| [p[u], p[v]]);
    let b: [[f64; 2]; 3] = t2.map(|p| [p[u], p[v]]);
    if b.iter().any(|&p| point_in_triangle_2d(p, a))
        || a.iter().any(|&p| point_in_triangle_2d(p, b))
    {
        return true;
    }
    (0..3).any(|i| (0..3).any(|j| segments_2d(a[i], a[(i + 1) % 3], b[j], b[(j + 1) % 3])))
}

fn seg_tri(p: Point, q: Point, tri: [Point; 3]) -> bool {
    let [a, b, c] = tri;
    let sp = orient3d(a, b, c, p);
    let sq = orient3d(a, b, c, q);
    let (u, v) = [(0, 1), (1, 2), (0, 2)]
        .into_iter()
        .find(|&(u, v)| orient2d([a[u], a[v]], [b[u], b[v]], [c[u], c[v]]) != 0)
        .unwrap_or((0, 1));
    if sp == 0 && sq == 0 {
        let pp = [p[u], p[v]];
        let qq = [q[u], q[v]];
        let t = [[a[u], a[v]], [b[u], b[v]], [c[u], c[v]]];
        return point_in_triangle_2d(pp, t)
            || point_in_triangle_2d(qq, t)
            || (0..3).any(|i| segments_2d(pp, qq, t[i], t[(i + 1) % 3]));
    }
    if sp == 0 {
        let t = [[a[u], a[v]], [b[u], b[v]], [c[u], c[v]]];
        return point_in_triangle_2d([p[u], p[v]], t);
    }
    if sq == 0 {
        let t = [[a[u], a[v]], [b[u], b[v]], [c[u], c[v]]];
        return point_in_triangle_2d([q[u], q[v]], t);
    }
    if sp == sq {
        return false;
    }
    same_side_or_zero([
        orient3d(p, q, a, b),
        orient3d(p, q, b, c),
        orient3d(p, q, c, a),
    ])
}

fn triangles_intersect(t1: [Point; 3], t2: [Point; 3]) -> bool {
    let s = t2.map(|p| orient3d(t1[0], t1[1], t1[2], p));
    if s.iter().all(|&o| o == 0) {
        return coplanar_intersect(t1, t2);
    }
    if strictly_same_side(s) {
        return false;
    }
    let r = t1.map(|p| orient3d(t2[0], t2[1], t2[2], p));
    if strictly_same_side(r) {
        return false;
    }
    (0..3).any(|i| seg_tri(t1[i], t1[(i + 1) % 3], t2))
        || (0..3).any(|i| seg_tri(t2[i], t2[(i + 1) % 3], t1))
}

fn faces_intersect(points: &[Point], f: Face, g: Face) -> bool {
    let t1 = f.map(|i| points[i]);
    let t2 = g.map(|i| points[i]);
    if let Some([v0, v1, v2, v3]) = shared_edge(f, g) {
        let p = [v0, v1, v2, v3].map(|i| points[i]);
        return orient3d(p[0], p[1], p[2], p[3]) == 0
            && coplanar_orientation(p[0], p[1], p[2], p[3]) > 0;
    }
    let shared = f
        .iter()
        .enumerate()
        .find_map(|(i, &a)| g.iter().position(|&b| b == a).map(|j| (i, j)));
    if let Some((i, j)) = shared {
        let s1 = [f[(i + 1) % 3], f[(i + 2) % 3]];
        let s2 = [g[(j + 1) % 3], g[(j + 2) % 3]];
        let tri1 = f.map(|i| points[i]);
        let tri2 = g.map(|i| points[i]);
        return seg_tri(points[s2[0]], points[s2[1]], tri1)
            || seg_tri(points[s1[0]], points[s1[1]], tri2);
    }
    triangles_intersect(t1, t2)
}

/// `PMP::self_intersections` restricted to a face range. Degenerate
/// faces yield `(f, f)` before any pair.
pub(super) fn self_intersection_pairs(mesh: &Mesh, range: &[usize]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut active = Vec::new();
    for &f in range {
        if mesh.is_removed_face(f) {
            continue;
        }
        if is_degenerate_face(mesh, f) {
            out.push((f, f));
        } else {
            active.push(f);
        }
    }
    for i in 0..active.len() {
        let f = active[i];
        let tf = mesh.face_vertices(f);
        let box_f = face_box(&mesh.points, tf);
        for &g in &active[i + 1..] {
            let tg = mesh.face_vertices(g);
            if !overlaps(box_f, face_box(&mesh.points, tg)) {
                continue;
            }
            if faces_intersect(&mesh.points, tf, tg) {
                out.push((f, g));
            }
        }
    }
    out
}

pub(super) fn does_self_intersect(mesh: &Mesh, range: &[usize]) -> bool {
    let active: Vec<usize> = range
        .iter()
        .copied()
        .filter(|&f| !mesh.is_removed_face(f))
        .collect();
    for &f in &active {
        if is_degenerate_face(mesh, f) {
            return true;
        }
    }
    for i in 0..active.len() {
        let f = active[i];
        let tf = mesh.face_vertices(f);
        let box_f = face_box(&mesh.points, tf);
        for &g in active.iter().skip(i + 1) {
            let tg = mesh.face_vertices(g);
            if overlaps(box_f, face_box(&mesh.points, tg)) && faces_intersect(&mesh.points, tf, tg)
            {
                return true;
            }
        }
    }
    false
}

type Box3 = ([f64; 3], [f64; 3]);

fn face_box(points: &[Point], face: Face) -> Box3 {
    let [a, b, c] = face.map(|i| points[i]);
    (
        [
            a[0].min(b[0]).min(c[0]),
            a[1].min(b[1]).min(c[1]),
            a[2].min(b[2]).min(c[2]),
        ],
        [
            a[0].max(b[0]).max(c[0]),
            a[1].max(b[1]).max(c[1]),
            a[2].max(b[2]).max(c[2]),
        ],
    )
}

fn overlaps(a: Box3, b: Box3) -> bool {
    a.0[0] <= b.1[0]
        && b.0[0] <= a.1[0]
        && a.0[1] <= b.1[1]
        && b.0[1] <= a.1[1]
        && a.0[2] <= b.1[2]
        && b.0[2] <= a.1[2]
}
