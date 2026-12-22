//! Multi-component decision procedure for `MeshRepair.cpp::repair_its`:
//! a mesh partitions into vertex-connected shells, each shell takes
//! the single-shell decisions, shells must not intersect each other,
//! and the `resolve_shells` classification must keep every shell with
//! its input sign. Only then is the mesh admitted unchanged.
use std::collections::{HashMap, HashSet};

use super::{
    Face, OPEN_SHELL, SliceError, Vertex, cleaned_faces, closed_edges, closed_shell, cross, dot,
    merged_indices, minus, self_intersection, unsupported,
};

struct Component {
    faces: Vec<Face>,
    volume: f64,
    bbox: ([f32; 3], [f32; 3]),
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

pub(super) fn admit_unchanged(
    vertices: &[Vertex],
    faces: &[Face],
    components: &[Vec<usize>],
) -> Result<(), SliceError> {
    let merged = merged_indices(vertices);
    let mut shells = Vec::with_capacity(components.len());
    for component in components {
        let original: Vec<Face> = component.iter().map(|&index| faces[index]).collect();
        let (cleaned, _) = cleaned_faces(&original, &merged)?;
        let shell = build_shell(vertices, &cleaned, false)?;
        if cleaned != original {
            if closed_shell(&original).is_some() {
                return Err(unsupported(
                    "STL repair cannot weld an already closed indexed shell",
                ));
            }
            return Err(unsupported(
                "STL repair requires unchanged shells in a multi-shell mesh",
            ));
        }
        shells.push(shell);
    }
    cross_check(vertices, &shells)?;
    let classification = classify(vertices, &shells, &vec![false; shells.len()])?;
    for index in 0..shells.len() {
        if classification.remove[index] {
            return Err(unsupported(
                "STL repair cannot remove a shell in a multi-shell mesh",
            ));
        }
        if classification.reverse[index] {
            return Err(unsupported(
                "STL repair cannot reverse a shell in a multi-shell mesh",
            ));
        }
    }
    Ok(())
}

/// One shell's checks as a `Component`: closed proof (unpinched or edge-paired), flat test.
fn build_shell(vertices: &[Vertex], faces: &[Face], filled: bool) -> Result<Component, SliceError> {
    let used = if filled {
        closed_edges(faces)
    } else {
        closed_shell(faces)
    };
    let Some(used) = used else {
        return Err(unsupported(OPEN_SHELL));
    };
    let (convex, flat, volume) = shell_measure(vertices, faces, &used);
    if flat {
        return Err(unsupported(
            "STL repair requires an outward convex shell enclosing volume",
        ));
    }
    if !convex {
        let distinct = self_intersection::proper_intersecting_faces(vertices, faces);
        if distinct > 0 && 20 * distinct <= faces.len() {
            return Err(unsupported(
                "STL repair requires a self-intersection-free shell",
            ));
        }
    }
    Ok(Component {
        bbox: bbox_of(vertices, &used),
        faces: faces.to_vec(),
        volume,
    })
}

/// Shells the `resolve_shells` classification removes or reverses.
pub(super) struct Classification {
    pub(super) remove: Vec<bool>,
    pub(super) reverse: Vec<bool>,
}

/// Per-shell checks plus classification (`classify_filled` for filled shells).
pub(super) fn classify_shells(
    vertices: &[Vertex],
    shells_faces: &[Vec<Face>],
) -> Result<Classification, SliceError> {
    classify_with(vertices, shells_faces, false)
}

pub(super) fn classify_filled(
    vertices: &[Vertex],
    shells_faces: &[Vec<Face>],
) -> Result<Classification, SliceError> {
    classify_with(vertices, shells_faces, true)
}

fn classify_with(
    vertices: &[Vertex],
    shells_faces: &[Vec<Face>],
    filled: bool,
) -> Result<Classification, SliceError> {
    let mut shells = Vec::with_capacity(shells_faces.len());
    for faces in shells_faces {
        shells.push(build_shell(vertices, faces, filled)?);
    }
    classify(vertices, &shells, &crossing_of(vertices, &shells))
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
fn classify(
    vertices: &[Vertex],
    shells: &[Component],
    crossing: &[bool],
) -> Result<Classification, SliceError> {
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
                enclosing_winding(vertices, shells, (&signs, crossing), index, &shells[index])?;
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
    Ok(Classification { remove, reverse })
}

/// Convex half-plane test, absolute-volume flat test, and signed
/// volume over one component's used vertices (`MeshRepair.cpp:1120`).
fn shell_measure(vertices: &[Vertex], faces: &[Face], used: &HashSet<usize>) -> (bool, bool, f64) {
    let used: Vec<_> = used
        .iter()
        .map(|&i| (i, vertices[i].map(f64::from)))
        .collect();
    let origin = vertices[faces[0][0]].map(f64::from);
    let mut area = 0.0;
    let mut volume = 0.0;
    let mut convex = true;
    for face in faces {
        let [a, b, c] = face.map(|i| vertices[i].map(f64::from));
        let normal = cross(minus(b, a), minus(c, a));
        if normal == [0.0; 3] {
            // A zero-area face is preserved; it only makes the convexity
            // fast path inapplicable, leaving the proper-intersection check.
            convex = false;
            continue;
        }
        if used
            .iter()
            .any(|&(i, p)| !face.contains(&i) && dot(normal, minus(p, a)) > 0.0)
        {
            convex = false;
        }
        area += dot(normal, normal).sqrt() * 0.5;
        volume += dot(normal, minus(a, origin)) / 6.0;
    }
    // The tolerance comes from the whole input, as upstream
    // computes it once for the soup (`MeshRepair.cpp:1079`): a shell
    // beside a much larger one is flat by this cutoff even when its
    // own diagonal would pass it.
    let diagonal = std::array::from_fn(|k| {
        let (min, max) = vertices
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), p| {
                (min.min(p[k]), max.max(p[k]))
            });
        f64::from(max) - f64::from(min)
    });
    let cutoff = 0.1 * (1e-4 * dot(diagonal, diagonal).sqrt()) * area;
    let flat = volume.abs().partial_cmp(&cutoff) != Some(std::cmp::Ordering::Greater);
    (convex, flat, volume)
}

fn bbox_of(vertices: &[Vertex], used: &HashSet<usize>) -> ([f32; 3], [f32; 3]) {
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for &index in used {
        for k in 0..3 {
            lo[k] = lo[k].min(vertices[index][k]);
            hi[k] = hi[k].max(vertices[index][k]);
        }
    }
    (lo, hi)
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

/// Crossing shells refuse (`MeshRepair.cpp:938-948` keeps them; this
/// port does not). Closed contact counts as crossing, as upstream's
/// closed triangle intersection does.
fn cross_check(vertices: &[Vertex], shells: &[Component]) -> Result<(), SliceError> {
    for (index, a) in shells.iter().enumerate() {
        for b in &shells[index + 1..] {
            if !boxes_overlap(a.bbox, b.bbox) {
                continue;
            }
            if shells_cross(vertices, a, b) {
                return Err(unsupported(
                    "STL repair requires intersection-free shells in a multi-shell mesh",
                ));
            }
        }
    }
    Ok(())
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
/// Only ever adds refusals on top of the exact proper test.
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
) -> Result<i32, SliceError> {
    let (signs, crossing) = signs_crossing;
    let enclosing: Vec<usize> = shells
        .iter()
        .enumerate()
        .filter(|&(other, component)| other != index && contains(component.bbox, shell.bbox))
        .map(|(other, _)| other)
        .collect();
    if enclosing.is_empty() {
        return Ok(0);
    }
    let sample = sample_point(vertices, &shell.faces);
    let mut winding = 0;
    for other in enclosing {
        winding += if winding_number(sample, vertices, &shells[other].faces)? != 0 {
            if crossing[other] { 1 } else { signs[other] }
        } else {
            0
        };
    }
    Ok(winding)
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

/// Generalized winding number by solid angles; near a half-integer
/// the sample lies on the surface and classification refuses.
fn winding_number(point: [f64; 3], vertices: &[Vertex], faces: &[Face]) -> Result<i32, SliceError> {
    let norm = |v: [f64; 3]| dot(v, v).sqrt();
    let mut sum = 0.0;
    for face in faces {
        let [a, b, c] = face.map(|i| minus(vertices[i].map(f64::from), point));
        let denominator = norm(a) * norm(b) * norm(c)
            + dot(a, b) * norm(c)
            + dot(b, c) * norm(a)
            + dot(c, a) * norm(b);
        sum += 2.0 * dot(a, cross(b, c)).atan2(denominator);
    }
    let value = sum / (4.0 * std::f64::consts::PI);
    let rounded = value.round();
    if (value - rounded).abs() > 0.25 {
        return Err(unsupported(
            "STL repair cannot classify a nested shell in a multi-shell mesh",
        ));
    }
    Ok(rounded as i32)
}
