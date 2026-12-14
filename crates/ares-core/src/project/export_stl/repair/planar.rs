//! Exact-planar hole fill for the sliced repair route
//! (`MeshRepair.cpp:761-837` `fill_holes`, planar-loop case), plus
//! the single-diagonal quadrilateral rule (`quad.rs`) and per-shell
//! admission when a volume holds several shells.
//!
//! A loop whose points lie in one plane is filled by upstream through
//! the 2D constrained Delaunay phase of `triangulate_hole`
//! (`MeshRepair.cpp:827-831`); every triangulation of the loop spans
//! the same planar region, so the deterministic ear clipping here
//! produces the same sliced surface without replicating CGAL's
//! connectivity. Exported meshes would expose the connectivity
//! itself, so this path is wired only into the sliced routes; every
//! check failure returns the closed-shell refusal unchanged.

use std::collections::{HashMap, HashSet};

use super::{Face, OPEN_SHELL, Vertex, cleaned_faces, merged_indices, unsupported};

type Point = [f64; 3];

struct Cycle {
    verts: Vec<usize>,
    anchor: Point,
    normal: Point,
    offset: f64,
    basis: (Point, Point),
    flat: Vec<(f64, f64)>,
}

pub(super) fn fill_planar_holes(
    vertices: &[Vertex],
    faces: &mut Vec<Face>,
) -> Result<Vec<Vec<usize>>, crate::SliceError> {
    let merged = merged_indices(vertices);
    let (cleaned, provenance) = cleaned_faces(faces, &merged)?;
    let Some((filled, patch_counts)) = plan_fill(vertices, &cleaned) else {
        return Err(unsupported(OPEN_SHELL));
    };
    // Upstream order after the per-unit fill: flat shells drop
    // first (`MeshRepair.cpp:1119-1122`, via `front::admitted_shells`),
    // then `resolve_shells` classification (:952-971) drops or
    // reverses the survivors by winding. When every shell is
    // dropped the result is empty; the whole-soup caller treats
    // that as a refusal, while a remainder-only caller accepts it.
    let filled_components = super::multi::partition(vertices.len(), &filled);
    let admitted = super::front::admitted_shells(vertices, &filled, &filled_components)?;
    let (kept_filled, kept) =
        super::resolve::resolve_admitted(vertices, &filled, &filled_components, &admitted)?;
    let cleaned_components = super::multi::partition(vertices.len(), &cleaned);
    // `plan_fill` groups faces per shell (cleaned faces of the shell,
    // then its patch faces) to match upstream's per-shell export
    // order, and `filled` assembles shells in cleaned-component
    // order, so kept positions align. Patch faces have no source
    // face; they carry an empty provenance group, so the paint
    // remap leaves them at the default state (see
    // `domain/repair.rs`). Dropped shells contribute neither faces
    // nor provenance.
    let mut grouped = Vec::with_capacity(kept_filled.len());
    for &position in &kept {
        grouped.extend(
            cleaned_components[position]
                .iter()
                .map(|&index| provenance[index].clone()),
        );
        grouped.resize(grouped.len() + patch_counts[position], Vec::new());
    }
    *faces = kept_filled;
    Ok(grouped)
}

fn plan_fill(vertices: &[Vertex], cleaned: &[Face]) -> Option<(Vec<Face>, Vec<usize>)> {
    let mut directed: HashMap<(usize, usize), Vec<(usize, usize)>> = HashMap::new();
    for &[a, b, c] in cleaned {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            directed
                .entry((from.min(to), from.max(to)))
                .or_default()
                .push((from, to));
        }
    }
    let mut boundary: Vec<(usize, usize)> = Vec::new();
    for uses in directed.values() {
        match uses.as_slice() {
            [(from, to)] => boundary.push((*from, *to)),
            [x, y] if x.0 == y.1 && x.1 == y.0 => {}
            _ => return None,
        }
    }
    if boundary.is_empty() {
        return None;
    }
    let tol = tolerance(vertices, cleaned);
    let components = super::multi::partition(vertices.len(), cleaned);
    let mut component_of: HashMap<usize, usize> = HashMap::new();
    for (index, component) in components.iter().enumerate() {
        for &face_index in component {
            for vertex in cleaned[face_index] {
                component_of.insert(vertex, index);
            }
        }
    }
    let mut patches: Vec<Vec<Face>> = vec![Vec::new(); components.len()];
    let mut cycles = Vec::new();
    for ring in cycles_of(&boundary)? {
        let ring = super::quad::upstream_start(cleaned, &ring)?;
        if let Some(cycle) = prepare(vertices, &ring, tol) {
            cycles.push(cycle);
        } else if ring.len() == 4 {
            let index = component_of[&ring[0]];
            // Shipped one-diagonal rule first; the CDT2 phase
            // (`cdt2.rs`) decides loops both diagonals pass. A CDT2
            // failure is where upstream's dynamic program follows.
            let patch = super::quad::quad_patch(vertices, cleaned, &ring)
                .or_else(|| super::cdt2::quad_patch_cdt2(vertices, cleaned, &ring));
            patches[index].extend(patch?);
        } else {
            return None;
        }
    }
    for (i, a) in cycles.iter().enumerate() {
        for b in &cycles[i + 1..] {
            if nested(a, b, tol) || nested(b, a, tol) {
                return None;
            }
        }
    }
    for cycle in &cycles {
        let index = component_of[&cycle.verts[0]];
        let mut patch = ear_clip(cycle)?;
        // CGAL's tracer emits the triangle away from the loop
        // start first; ear clipping clips the start ear first.
        // Only observable on routes that write the mesh.
        if cycle.verts.len() == 4 {
            patch.reverse();
        }
        patches[index].extend(patch);
    }
    let mut filled = Vec::new();
    let mut patch_counts = Vec::new();
    super::quad::assemble(
        &components,
        cleaned,
        &mut patches,
        &mut filled,
        &mut patch_counts,
    );
    Some((filled, patch_counts))
}

fn tolerance(vertices: &[Vertex], faces: &[Face]) -> f64 {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for face in faces {
        for &i in face {
            for axis in 0..3 {
                let value = f64::from(vertices[i][axis]);
                lo[axis] = lo[axis].min(value);
                hi[axis] = hi[axis].max(value);
            }
        }
    }
    let diag = (0..3)
        .map(|axis| (hi[axis] - lo[axis]).powi(2))
        .sum::<f64>()
        .sqrt();
    1e-4 * diag
}

/// Directed boundary cycles: a fill traverses each boundary edge
/// opposite its sole face direction (the border halfedges CGAL walks
/// at `MeshRepair.cpp:827`), so following reversed edges walks each
/// hole exactly once.
fn cycles_of(boundary: &[(usize, usize)]) -> Option<Vec<Vec<usize>>> {
    let mut next: HashMap<usize, usize> = HashMap::new();
    let mut degree: HashMap<usize, usize> = HashMap::new();
    for &(from, to) in boundary {
        *degree.entry(from).or_default() += 1;
        *degree.entry(to).or_default() += 1;
        if next.insert(to, from).is_some() {
            return None;
        }
    }
    if degree.values().any(|&d| d != 2) {
        return None;
    }
    let mut visited: HashSet<usize> = HashSet::new();
    let mut cycles = Vec::new();
    for &start in next.keys() {
        if visited.contains(&start) {
            continue;
        }
        let mut cycle = Vec::new();
        let mut cur = start;
        while visited.insert(cur) {
            cycle.push(cur);
            cur = *next.get(&cur)?;
        }
        if cur != start || cycle.len() < 3 {
            return None;
        }
        cycles.push(cycle);
    }
    Some(cycles)
}

fn point(vertices: &[Vertex], index: usize) -> Point {
    vertices[index].map(f64::from)
}

fn prepare(vertices: &[Vertex], ring: &[usize], tol: f64) -> Option<Cycle> {
    let pts: Vec<Point> = ring.iter().map(|&i| point(vertices, i)).collect();
    let mut normal = [0.0; 3];
    for i in 0..pts.len() {
        let cross = cross(pts[i], pts[(i + 1) % pts.len()]);
        for axis in 0..3 {
            normal[axis] += cross[axis];
        }
    }
    let len = norm(normal);
    if len == 0.0 {
        return None;
    }
    let normal = normal.map(|v| v / len);
    let offset = dot(pts[0], normal);
    if pts.iter().any(|p| (dot(*p, normal) - offset).abs() > tol) {
        return None;
    }
    // Plane basis as in `fill_planar_region` (`MeshRepair.cpp:695`).
    let helper = if normal[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let e1 = normalized(cross(normal, helper))?;
    let e2 = cross(normal, e1);
    let flat: Vec<(f64, f64)> = pts.iter().map(|p| (dot(*p, e1), dot(*p, e2))).collect();
    if !simple_polygon(&flat) {
        return None;
    }
    Some(Cycle {
        verts: ring.to_vec(),
        anchor: pts[0],
        normal,
        offset,
        basis: (e1, e2),
        flat,
    })
}

fn simple_polygon(flat: &[(f64, f64)]) -> bool {
    let unique: HashSet<(u64, u64)> = flat
        .iter()
        .map(|&(x, y)| (x.to_bits(), y.to_bits()))
        .collect();
    if unique.len() != flat.len() {
        return false;
    }
    let n = flat.len();
    for i in 0..n {
        for j in i + 1..n {
            if i == 0 && j == n - 1 || j == i + 1 {
                continue;
            }
            if segments_cross(flat[i], flat[(i + 1) % n], flat[j], flat[(j + 1) % n]) {
                return false;
            }
        }
    }
    true
}

fn orient(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> f64 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

fn segments_cross(p1: (f64, f64), p2: (f64, f64), p3: (f64, f64), p4: (f64, f64)) -> bool {
    let d1 = orient(p3, p4, p1);
    let d2 = orient(p3, p4, p2);
    let d3 = orient(p1, p2, p3);
    let d4 = orient(p1, p2, p4);
    ((d1 > 0.0) != (d2 > 0.0))
        && ((d3 > 0.0) != (d4 > 0.0))
        && d1 != 0.0
        && d2 != 0.0
        && d3 != 0.0
        && d4 != 0.0
}

/// Is `inner`'s anchor inside (or on) `outer`'s polygon, coplanar
/// within tolerance? Nested planar groups belong to
/// `fill_planar_region` upstream and stay refused here.
fn nested(outer: &Cycle, inner: &Cycle, tol: f64) -> bool {
    if (dot(inner.anchor, outer.normal) - outer.offset).abs() > tol {
        return false;
    }
    let p = (
        dot(inner.anchor, outer.basis.0),
        dot(inner.anchor, outer.basis.1),
    );
    let poly = &outer.flat;
    let n = poly.len();
    let mut inside = false;
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        if orient(a, b, p) == 0.0
            && p.0 >= a.0.min(b.0)
            && p.0 <= a.0.max(b.0)
            && p.1 >= a.1.min(b.1)
            && p.1 <= a.1.max(b.1)
        {
            return true;
        }
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < a.0 + (p.1 - a.1) * (b.0 - a.0) / (b.1 - a.1) {
            inside = !inside;
        }
    }
    inside
}

fn ear_clip(cycle: &Cycle) -> Option<Vec<Face>> {
    let flat = &cycle.flat;
    let mut ring: Vec<usize> = (0..flat.len()).collect();
    let area2: f64 = (0..flat.len())
        .map(|i| {
            let a = flat[i];
            let b = flat[(i + 1) % flat.len()];
            a.0 * b.1 - b.0 * a.1
        })
        .sum();
    if area2 == 0.0 {
        return None;
    }
    let flipped = area2 < 0.0;
    if flipped {
        ring.reverse();
    }
    let tri = |a: usize, b: usize, c: usize| {
        let face = [cycle.verts[a], cycle.verts[b], cycle.verts[c]];
        if flipped {
            [face[0], face[2], face[1]]
        } else {
            face
        }
    };
    let mut patch = Vec::new();
    while ring.len() > 3 {
        let m = ring.len();
        let mut clipped = false;
        for i in 0..m {
            let (ia, ib, ic) = (ring[(i + m - 1) % m], ring[i], ring[(i + 1) % m]);
            let (a, b, c) = (flat[ia], flat[ib], flat[ic]);
            if orient(a, b, c) <= 0.0 {
                continue;
            }
            let contains = ring.iter().any(|&p| {
                p != ia
                    && p != ib
                    && p != ic
                    && orient(a, b, flat[p]) > 0.0
                    && orient(b, c, flat[p]) > 0.0
                    && orient(c, a, flat[p]) > 0.0
            });
            if !contains {
                patch.push(tri(ia, ib, ic));
                ring.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            return None;
        }
    }
    patch.push(tri(ring[0], ring[1], ring[2]));
    Some(patch)
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: Point, b: Point) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn norm(v: Point) -> f64 {
    dot(v, v).sqrt()
}

fn normalized(v: Point) -> Option<Point> {
    let len = norm(v);
    (len > 0.0).then(|| v.map(|x| x / len))
}
