//! Planar regions and individual holes (MeshRepair.cpp:664-837).

use std::collections::{BTreeMap, HashSet};

use super::{Face, OPEN_SHELL, Vertex, cdt, cdt2, cross, dot, find, multi, union, unsupported};

type Point = [f64; 3];

struct Border {
    ring: Vec<usize>,
    lo: Point,
    hi: Point,
    plane: Option<(Point, f64)>,
}

pub(super) fn fill_planar_holes(
    vertices: &mut Vec<Vertex>,
    faces: &mut Vec<Face>,
    soup: super::weld_border::Soup,
    order: &mut super::points::Remainder<'_>,
) -> Result<Vec<Vec<usize>>, crate::SliceError> {
    let mut filled = soup.faces;
    let mut provenance = soup.provenance;
    let rings = super::merge_vertices::prepare_open(vertices, &mut filled, &mut provenance)
        .ok_or_else(|| unsupported(OPEN_SHELL))?;
    fill_rings(vertices, faces, (filled, &mut provenance), rings, order)
}

/// Both open inputs and validated fan cuts reach this point. Cleaning
/// again would weld the copies whose indices distinguish the two fans.
pub(super) fn fill_rings(
    vertices: &mut Vec<Vertex>,
    faces: &mut Vec<Face>,
    (mut filled, provenance): (Vec<Face>, &mut Vec<Vec<usize>>),
    rings: Vec<Vec<usize>>,
    order: &mut super::points::Remainder<'_>,
) -> Result<Vec<Vec<usize>>, crate::SliceError> {
    fill_holes(vertices, &mut filled, rings).ok_or_else(|| unsupported(OPEN_SHELL))?;
    super::degenerate::remove(vertices, &mut filled, provenance);
    // A planar patch may join walls that were separate when we entered
    // fill_holes. Split only now and carry the face indices through both
    // admission and resolution. Newly added faces have no source paint.
    let mut components = multi::partition(vertices.len(), &filled);
    compact_largest(&mut components);
    let admitted = super::front::admitted_shells(vertices, &filled, &components)?;
    let (resolved, kept) =
        super::resolve::resolve_admitted(vertices, &filled, &components, &admitted)?;
    order.split(vertices.len(), &filled, &components, &[components.len()]);
    // A failed fan-cut fill leaves the welded groups for the open attempt.
    provenance.resize_with(filled.len(), Vec::new);
    *faces = resolved;
    Ok(kept
        .into_iter()
        .flat_map(|i| &components[i])
        .map(|&i| std::mem::take(&mut provenance[i]))
        .collect())
}

/// Each closed unit has its own face slots. Translate interleaved source
/// indices to local slots for compaction, then restore the source indices.
pub(super) fn compact_units(
    units: Vec<Vec<usize>>,
    mut shells: Vec<Vec<usize>>,
) -> (Vec<Vec<usize>>, Vec<usize>) {
    if units.len() == 1 {
        compact_largest(&mut shells);
        let size = shells.len();
        return (shells, vec![size]);
    }
    let mut slots = vec![(0, 0); units.iter().map(Vec::len).sum()];
    for (unit, faces) in units.iter().enumerate() {
        for (slot, &face) in faces.iter().enumerate() {
            slots[face] = (unit, slot);
        }
    }
    let mut groups = vec![Vec::new(); units.len()];
    for mut shell in shells.drain(..) {
        let unit = slots[shell[0]].0;
        for face in &mut shell {
            *face = slots[*face].1;
        }
        groups[unit].push(shell);
    }
    let sizes = groups.iter().map(Vec::len).collect();
    for (mut group, faces) in groups.into_iter().zip(units) {
        compact_largest(&mut group);
        for face in group.iter_mut().flatten() {
            *face = faces[*face];
        }
        shells.extend(group);
    }
    (shells, sizes)
}

/// split_shells copies the smaller shells in face order and compacts
/// the largest in place by swapping the last live face into each gap
/// (MeshRepair.cpp:302-336, Surface_mesh::collect_garbage).
fn compact_largest(components: &mut [Vec<usize>]) {
    if components.len() <= 1 {
        return;
    }
    let largest = (0..components.len())
        .rev()
        .max_by_key(|&i| components[i].len())
        .unwrap();
    components[..=largest].rotate_right(1);
    let retained = &mut components[0];
    let count = retained.len();
    let mut live = std::mem::take(retained).into_iter().peekable();
    for slot in 0..count {
        let index = live
            .next_if_eq(&slot)
            .unwrap_or_else(|| live.next_back().unwrap());
        retained.push(index);
    }
}

fn fill_holes(
    vertices: &mut Vec<Vertex>,
    faces: &mut Vec<Face>,
    rings: Vec<Vec<usize>>,
) -> Option<()> {
    if rings.is_empty() {
        // The second stitch can close the last gap before filling.
        return Some(());
    }
    let (lo, hi) = bounds(vertices, faces.iter().flatten().copied());
    let tolerance = 1e-4 * length(super::minus(hi, lo));
    let borders: Vec<_> = rings
        .into_iter()
        .map(|r| Border::new(vertices, r, tolerance))
        .collect();
    let mut done = vec![false; borders.len()];
    for members in groups(vertices, &borders, tolerance) {
        if let Some(patch) = region(vertices, faces, &borders, &members) {
            faces.extend(patch);
            for index in members {
                done[index] = true;
            }
        }
    }
    for (border, filled) in borders.iter().zip(done) {
        if !filled {
            match cdt2::hole_patch(vertices, faces, &border.ring) {
                Some(patch) => faces.extend(patch),
                // Above 100 edges MeshRepair.cpp:824-830 searches a 3D
                // Delaunay triangulation whose choice varies between runs;
                // keep refusing those holes instead of forcing a fan.
                None if border.ring.len() > 100 => return None,
                None => faces.extend(centroid_fan(vertices, &border.ring)),
            }
        }
    }
    Some(())
}

/// Last-resort fan around the loop centroid (`MeshRepair.cpp:751-759`).
fn centroid_fan(vertices: &mut Vec<Vertex>, ring: &[usize]) -> Vec<Face> {
    let count = ring.len();
    let mut sum = [0.0; 3];
    for &index in ring[count - 1..].iter().chain(&ring[..count - 1]) {
        let point = vertices[index].map(f64::from);
        for axis in 0..3 {
            sum[axis] += point[axis];
        }
    }
    let center = vertices.len();
    vertices.push(sum.map(|value| (value / count as f64) as f32));
    (0..count)
        .map(|k| {
            let previous = ring[(k + count - 1) % count];
            [previous, ring[k], center]
        })
        .collect()
}

fn bounds(vertices: &[Vertex], indices: impl Iterator<Item = usize>) -> (Point, Point) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for index in indices {
        for (i, x) in vertices[index].map(f64::from).into_iter().enumerate() {
            lo[i] = lo[i].min(x);
            hi[i] = hi[i].max(x);
        }
    }
    (lo, hi)
}

fn length(v: Point) -> f64 {
    dot(v, v).sqrt()
}

impl Border {
    fn new(vertices: &[Vertex], ring: Vec<usize>, tolerance: f64) -> Self {
        let (lo, hi) = bounds(vertices, ring.iter().copied());
        let mut this = Self {
            ring,
            lo,
            hi,
            plane: None,
        };
        let mut newell = [0.0; 3];
        for (i, j) in this.edges() {
            let n = cross(vertices[i].map(f64::from), vertices[j].map(f64::from));
            for k in 0..3 {
                newell[k] += n[k];
            }
        }
        let len = length(newell);
        if len > 0.0 {
            let normal = newell.map(|x| x / len);
            let offset = dot(
                vertices[this.ring[this.ring.len() - 1]].map(f64::from),
                normal,
            );
            if this.on_plane(vertices, normal, offset, tolerance) {
                this.plane = Some((normal, offset));
            }
        }
        this
    }

    // prepare_open records border targets. The region CDT inserts
    // sources, starting with the closing edge's source.
    fn edges(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        let ring = &self.ring;
        ring[ring.len() - 1..]
            .iter()
            .chain(ring)
            .copied()
            .zip(ring.iter().copied())
    }

    fn on_plane(&self, vertices: &[Vertex], n: Point, offset: f64, tol: f64) -> bool {
        self.ring
            .iter()
            .all(|&i| (dot(vertices[i].map(f64::from), n) - offset).abs() <= tol)
    }

    fn contains(&self, other: &Self, vertices: &[Vertex], tol: f64) -> bool {
        let (Some((n, offset)), Some((m, _))) = (self.plane, other.plane) else {
            return false;
        };
        dot(n, m) <= -0.99
            && (0..3).all(|i| self.lo[i] - tol <= other.lo[i] && other.hi[i] <= self.hi[i] + tol)
            && other.on_plane(vertices, n, offset, tol)
    }

    fn extent(&self) -> f64 {
        super::minus(self.hi, self.lo).iter().sum()
    }
}

fn groups(vertices: &[Vertex], borders: &[Border], tolerance: f64) -> Vec<Vec<usize>> {
    let mut parents: Vec<_> = (0..borders.len()).collect();
    for (i, a) in borders.iter().enumerate() {
        for (j, b) in borders.iter().enumerate() {
            if i != j && a.contains(b, vertices, tolerance) {
                union(&mut parents, i, j);
            }
        }
    }
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for i in 0..borders.len() {
        groups.entry(find(&mut parents, i)).or_default().push(i);
    }
    groups
        .into_values()
        .filter(|g| g.len() > 1)
        .map(|mut members| {
            members.sort_by(|&i, &j| borders[j].extent().total_cmp(&borders[i].extent()));
            members
        })
        .collect()
}

/// Build and validate the complete region before mutating the soup.
/// A failed group leaves all its borders available for single-hole fill.
fn region(
    vertices: &[Vertex],
    faces: &[Face],
    borders: &[Border],
    members: &[usize],
) -> Option<Vec<Face>> {
    let (normal, _) = borders[members[0]].plane?;
    let helper = if normal[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let u = cross(normal, helper);
    let len = length(u);
    let e1 = u.map(|x| x / len);
    let e2 = cross(normal, e1);
    let mut index = Vec::new();
    let mut ranges = Vec::new();
    for &member in members {
        let start = index.len();
        index.extend(borders[member].edges().map(|(a, _)| a));
        ranges.push(start..index.len());
    }
    let projected: Vec<_> = index
        .iter()
        .map(|&i| {
            let p = vertices[i].map(f64::from);
            [dot(p, e1), dot(p, e2)]
        })
        .collect();
    let patch: Vec<_> = cdt::triangulate(&projected, &ranges)?
        .into_iter()
        .map(|f| f.map(|i| index[i]))
        .collect();
    let edges = |&[a, b, c]: &Face| [(a, b), (b, c), (c, a)];
    let added: HashSet<_> = patch.iter().flat_map(edges).collect();
    if faces.iter().flat_map(edges).any(|e| added.contains(&e)) {
        return None;
    }
    members
        .iter()
        .flat_map(|&i| borders[i].edges())
        .all(|e| added.contains(&e))
        .then_some(patch)
}
