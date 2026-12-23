//! The `resolve_shells` classification (`MeshRepair.cpp:900-971`): crossing
//! shells are solids, any other shell is kept, dropped, or reversed by the
//! winding around it.
use std::collections::HashMap;

use super::{Face, Vertex, cross, dot, minus, self_intersection};

mod side;

/// A shell over the common vertex list, without the flat ones.
pub(super) struct Component {
    faces: Vec<Face>,
    volume: f64,
    bbox: ([f32; 3], [f32; 3]),
}

impl Component {
    pub(super) fn new(vertices: &[Vertex], faces: &[Face], offset: usize, volume: f64) -> Self {
        let mut bbox = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for point in vertices {
            for (k, &x) in point.iter().enumerate() {
                bbox.0[k] = bbox.0[k].min(x);
                bbox.1[k] = bbox.1[k].max(x);
            }
        }
        Self {
            faces: faces.iter().map(|face| face.map(|v| v + offset)).collect(),
            volume,
            bbox,
        }
    }
}

/// Vertex-connected parts over original indices, in first-face order
/// (`MeshRepair.cpp:136-145` part definition, taken at `:340-366`).
pub(super) fn partition(vertex_count: usize, faces: &[Face]) -> Vec<Vec<usize>> {
    let mut parents: Vec<_> = (0..vertex_count).collect();
    for &[a, b, c] in faces {
        super::union(&mut parents, a, b);
        super::union(&mut parents, a, c);
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut group_of: HashMap<usize, usize> = HashMap::new();
    for (index, face) in faces.iter().enumerate() {
        let root = super::find(&mut parents, face[0]);
        let group = *group_of.entry(root).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[group].push(index);
    }
    groups
}

/// The shells `resolve_shells` removes or reverses.
pub(super) struct Classification {
    pub(super) remove: Vec<bool>,
    pub(super) reverse: Vec<bool>,
}

pub(super) fn classify_shells(vertices: &[Vertex], shells: &[Component]) -> Classification {
    classify(vertices, shells, &crossing_of(vertices, shells))
}

/// Crossing pairs are solids (`MeshRepair.cpp:938-948`).
fn crossing_of(vertices: &[Vertex], shells: &[Component]) -> Vec<bool> {
    let mut crossing = vec![false; shells.len()];
    for (index, a) in shells.iter().enumerate() {
        for (other_index, b) in shells.iter().enumerate().skip(index + 1) {
            if boxes_overlap(a.bbox, b.bbox) && shells_cross(vertices, a, b) {
                crossing[index] = true;
                crossing[other_index] = true;
            }
        }
    }
    crossing
}

/// Remove/reverse vectors of the `resolve_shells` classification (:952-971).
fn classify(vertices: &[Vertex], shells: &[Component], crossing: &[bool]) -> Classification {
    let signs: Vec<i32> = shells
        .iter()
        .map(|s| if s.volume < 0.0 { -1 } else { 1 })
        .collect();
    let mut remove = vec![false; shells.len()];
    let mut reverse = vec![false; shells.len()];
    for index in 0..shells.len() {
        let target = if crossing[index] {
            1
        } else {
            let winding =
                enclosing_winding(vertices, shells, (&signs, crossing), index, &shells[index]);
            let solid_outside = winding != 0;
            let solid_inside = winding + signs[index] != 0;
            if solid_outside == solid_inside {
                remove[index] = true;
                continue;
            }
            if solid_inside { 1 } else { -1 }
        };
        reverse[index] = target != signs[index];
    }
    Classification { remove, reverse }
}

fn face_box(vertices: &[Vertex], face: Face) -> ([f32; 3], [f32; 3]) {
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for index in face {
        for k in 0..3 {
            lo[k] = lo[k].min(vertices[index][k]);
            hi[k] = hi[k].max(vertices[index][k]);
        }
    }
    (lo, hi)
}

fn boxes_overlap(a: ([f32; 3], [f32; 3]), b: ([f32; 3], [f32; 3])) -> bool {
    (0..3).all(|k| a.0[k] <= b.1[k] && b.0[k] <= a.1[k])
}

fn contains(outer: ([f32; 3], [f32; 3]), inner: ([f32; 3], [f32; 3])) -> bool {
    (0..3).all(|k| outer.0[k] <= inner.0[k] && inner.1[k] <= outer.1[k])
}

fn shells_cross(vertices: &[Vertex], a: &Component, b: &Component) -> bool {
    a.faces.iter().any(|&fa| {
        b.faces.iter().any(|&fb| {
            boxes_overlap(face_box(vertices, fa), face_box(vertices, fb))
                && (self_intersection::properly_intersect(vertices, fa, fb)
                    || closed_touch(vertices, fa, fb))
        })
    })
}

/// Closed triangle-triangle contact by separating axes over both
/// face normals and all edge crosses, in f64 over exact f32 inputs.
/// Contacts mark both shells as crossing solids instead of dropped or
/// reversed shells.
fn closed_touch(vertices: &[Vertex], a: Face, b: Face) -> bool {
    let points = |face: Face| face.map(|i| vertices[i].map(f64::from));
    let (ta, tb) = (points(a), points(b));
    let normal = |t: [[f64; 3]; 3]| cross(minus(t[1], t[0]), minus(t[2], t[0]));
    let mut axes = vec![normal(ta), normal(tb)];
    for i in 0..3 {
        for j in 0..3 {
            axes.push(cross(
                minus(ta[(i + 1) % 3], ta[i]),
                minus(tb[(j + 1) % 3], tb[j]),
            ));
        }
    }
    axes.iter().all(|&axis| {
        if axis == [0.0; 3] {
            return true;
        }
        let span = |t: [[f64; 3]; 3]| {
            let values = t.map(|p| dot(axis, p));
            (
                values.iter().copied().fold(f64::INFINITY, f64::min),
                values.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            )
        };
        let (loa, hia) = span(ta);
        let (lob, hib) = span(tb);
        loa <= hib && lob <= hia
    })
}

fn enclosing_winding(
    vertices: &[Vertex],
    shells: &[Component],
    signs_crossing: (&[i32], &[bool]),
    index: usize,
    shell: &Component,
) -> i32 {
    let (signs, crossing) = signs_crossing;
    let enclosing: Vec<usize> = shells
        .iter()
        .enumerate()
        .filter(|&(other, component)| other != index && contains(component.bbox, shell.bbox))
        .map(|(other, _)| other)
        .collect();
    if enclosing.is_empty() {
        return 0;
    }
    let sample = sample_point(vertices, &shell.faces);
    let mut winding = 0;
    for other in enclosing {
        if side::bounded_side(sample, vertices, &shells[other].faces) {
            winding += if crossing[other] { 1 } else { signs[other] };
        }
    }
    winding
}
/// Centroid of the largest-area face (`MeshRepair.cpp:886-897`).
fn sample_point(vertices: &[Vertex], faces: &[Face]) -> [f64; 3] {
    let mut best = (f64::NEG_INFINITY, [0.0; 3]);
    for face in faces {
        let [a, b, c] = face.map(|i| vertices[i].map(f64::from));
        let normal = cross(minus(b, a), minus(c, a));
        let area = dot(normal, normal).sqrt();
        if area > best.0 {
            best = (
                area,
                [
                    (a[0] + b[0] + c[0]) / 3.0,
                    (a[1] + b[1] + c[1]) / 3.0,
                    (a[2] + b[2] + c[2]) / 3.0,
                ],
            );
        }
    }
    best.1
}
