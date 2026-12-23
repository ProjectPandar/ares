//! `repair_soup` (`MeshRepair.cpp:1077-1146`): valid closed parts are taken
//! before the soup is cleaned, the rest is repaired unit by unit, and all
//! shells are resolved together.

use super::{
    Face, Failure, SliceError, Vertex, multi, oriented_manifold, shells, union, unit, weld_border,
};

/// One closed mesh with its own vertices. Every face lists the input faces
/// it stands for; faces added by the repair have none.
pub(super) struct Shell {
    pub(super) vertices: Vec<Vertex>,
    pub(super) faces: Vec<Face>,
    pub(super) sources: Vec<Vec<usize>>,
}

/// Returns `None` when the input needs no change (`stats.modified`).
pub(super) fn repair_soup(vertices: &[Vertex], faces: &[Face]) -> Result<Option<Shell>, Failure> {
    let tolerance = tolerance(vertices);
    let (mut parts, rest) = take_closed_shells(vertices, faces);
    let modified = !rest.is_empty();
    if modified {
        let soup = weld_border::clean(vertices, faces, rest, tolerance);
        for unit in soup_units(&soup, tolerance) {
            parts.extend(unit::repair_unit(&soup, &unit, tolerance)?);
        }
    }
    shells::resolve(parts, modified, tolerance)
}

fn tolerance(vertices: &[Vertex]) -> f64 {
    1e-4 * Bounds::of(vertices.iter().copied()).diagonal()
}

/// Closed, consistently wound parts without a pinched vertex keep their
/// indices, even where they coincide with another part (`:340-366`).
fn take_closed_shells(vertices: &[Vertex], faces: &[Face]) -> (Vec<Shell>, Vec<usize>) {
    let mut taken = Vec::new();
    let mut rest = Vec::new();
    for part in multi::partition(vertices.len(), faces) {
        let part_faces: Vec<Face> = part.iter().map(|&f| faces[f]).collect();
        if oriented_manifold(&part_faces) == Some(true) {
            let sources = part.into_iter().map(|f| vec![f]).collect();
            taken.push(extract_group(vertices, &part_faces, sources));
        } else {
            rest.extend(part);
        }
    }
    rest.sort_unstable();
    (taken, rest)
}

/// Renumber a group over the vertices it uses, in ascending order (`:266-284`).
pub(super) fn extract_group(
    vertices: &[Vertex],
    faces: &[Face],
    sources: Vec<Vec<usize>>,
) -> Shell {
    let mut used: Vec<usize> = faces.iter().flatten().copied().collect();
    used.sort_unstable();
    used.dedup();
    let local = |v: usize| used.binary_search(&v).expect("vertex of the group");
    Shell {
        faces: faces.iter().map(|face| face.map(local)).collect(),
        vertices: used.iter().map(|&v| vertices[v]).collect(),
        sources,
    }
}

/// Connected parts in face order. Open parts whose boxes touch within the
/// tolerance share a unit, so cracks between them close (`:975-1018`).
fn soup_units(soup: &Shell, tolerance: f64) -> Vec<Vec<usize>> {
    let parts = multi::partition(soup.vertices.len(), &soup.faces);
    let open = weld_border::open_faces(&soup.faces);
    let mut boxes: Vec<(usize, Bounds)> = parts
        .iter()
        .enumerate()
        .filter(|(_, part)| part.iter().any(|&f| open[f]))
        .map(|(index, part)| {
            let corners = part.iter().flat_map(|&f| soup.faces[f]);
            let bounds = Bounds::of(corners.map(|v| soup.vertices[v]));
            (index, bounds.grown(tolerance))
        })
        .collect();
    boxes.sort_by(|(_, a), (_, b)| a.lo[0].total_cmp(&b.lo[0]));
    let mut units: Vec<usize> = (0..parts.len()).collect();
    for (i, (a, bounds)) in boxes.iter().enumerate() {
        for (b, other) in &boxes[i + 1..] {
            if other.lo[0] > bounds.hi[0] {
                break;
            }
            if bounds.touches(other) {
                union(&mut units, *a, *b);
            }
        }
    }
    let mut members = vec![Vec::new(); parts.len()];
    for (index, part) in parts.into_iter().enumerate() {
        members[super::find(&mut units, index)].extend(part);
    }
    members.retain(|unit| !unit.is_empty());
    for unit in &mut members {
        unit.sort_unstable();
    }
    members
}

struct Bounds {
    lo: [f64; 3],
    hi: [f64; 3],
}

impl Bounds {
    fn of(points: impl Iterator<Item = Vertex>) -> Self {
        let mut bounds = Self {
            lo: [f64::INFINITY; 3],
            hi: [f64::NEG_INFINITY; 3],
        };
        for point in points {
            for (axis, x) in point.map(f64::from).into_iter().enumerate() {
                bounds.lo[axis] = bounds.lo[axis].min(x);
                bounds.hi[axis] = bounds.hi[axis].max(x);
            }
        }
        bounds
    }

    fn diagonal(&self) -> f64 {
        let span = super::minus(self.hi, self.lo);
        super::dot(span, span).sqrt()
    }

    fn grown(self, tolerance: f64) -> Self {
        Self {
            lo: self.lo.map(|x| x - tolerance),
            hi: self.hi.map(|x| x + tolerance),
        }
    }

    fn touches(&self, other: &Self) -> bool {
        (0..3).all(|k| self.lo[k] <= other.hi[k] && other.lo[k] <= self.hi[k])
    }
}

impl From<SliceError> for Failure {
    fn from(error: SliceError) -> Self {
        Self::Unsupported(error)
    }
}
