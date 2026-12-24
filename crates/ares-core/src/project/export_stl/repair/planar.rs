//! Planar regions and individual holes (MeshRepair.cpp:664-837).

use std::collections::{BTreeMap, HashSet};

use super::{Face, Failure, Vertex, cdt, cdt2, cross, dot, find, remesh::mesh::Mesh, union};

type Point = [f64; 3];

struct Border {
    ring: Vec<usize>,
    lo: Point,
    hi: Point,
    plane: Option<(Point, f64)>,
}

/// `tolerance` comes from the whole input soup, not from this unit.
pub(super) fn fill_holes(mesh: &mut Mesh, tolerance: f64) -> Result<(), Failure> {
    let cycles = mesh.boundary_cycles();
    let borders: Vec<_> = cycles
        .iter()
        .map(|cycle| {
            let ring = cycle.iter().map(|&h| mesh.target(h)).collect();
            Border::new(&mesh.points, ring, tolerance)
        })
        .collect();
    let live = mesh.live_faces().into_iter();
    let mut faces: Vec<Face> = live.map(|f| mesh.face_vertices(f)).collect();
    let mut done = vec![false; borders.len()];
    for members in groups(&mesh.points, &borders, tolerance) {
        match region(&mesh.points, &faces, &borders, &members) {
            Region::Patch(patch) => {
                for face in &patch {
                    mesh.add_face(face);
                }
                faces.extend(patch);
                for index in members {
                    done[index] = true;
                }
            }
            Region::Rejected => {}
            Region::KeepInput => return Err(Failure::NoVolume),
        }
    }
    let holes = borders.iter().zip(cycles).zip(done);
    let mut left = holes.filter_map(|(hole, done)| (!done).then_some(hole));
    // CGAL fills no loop that visits a vertex twice, and the fan cannot use
    // the edge from that vertex to its centroid twice: the unit stays open.
    if left.clone().any(|(border, _)| border.repeats_vertex()) {
        return Err(Failure::NoVolume);
    }
    left.try_for_each(|(border, cycle)| {
        if let Some(patch) = cdt2::hole_patch(&mesh.points, &faces, &border.ring)? {
            mesh.fill_hole(&cycle, &patch);
            faces.extend(patch);
        } else {
            faces.extend(centroid_fan(mesh, &border.ring));
        }
        Ok(())
    })
}

/// Last-resort fan around the loop centroid (`MeshRepair.cpp:751-759`).
fn centroid_fan(mesh: &mut Mesh, ring: &[usize]) -> Vec<Face> {
    let count = ring.len();
    let mut sum = [0.0; 3];
    for &index in ring[count - 1..].iter().chain(&ring[..count - 1]) {
        let point = mesh.point(index);
        for axis in 0..3 {
            sum[axis] += point[axis];
        }
    }
    let center = mesh.add_vertex();
    mesh.set_point(center, sum.map(|value| value / count as f64));
    (0..count)
        .map(|k| {
            let face = [ring[(k + count - 1) % count], ring[k], center];
            mesh.add_face(&face);
            face
        })
        .collect()
}

fn bounds(vertices: &[Vertex], indices: impl Iterator<Item = usize>) -> (Point, Point) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for index in indices {
        for (i, x) in vertices[index].into_iter().enumerate() {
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
            let n = cross(vertices[i], vertices[j]);
            for k in 0..3 {
                newell[k] += n[k];
            }
        }
        let len = length(newell);
        if len > 0.0 {
            let normal = newell.map(|x| x / len);
            let offset = dot(vertices[this.ring[this.ring.len() - 1]], normal);
            if this.on_plane(vertices, normal, offset, tolerance) {
                this.plane = Some((normal, offset));
            }
        }
        this
    }

    fn repeats_vertex(&self) -> bool {
        let mut seen = HashSet::new();
        !self.ring.iter().all(|vertex| seen.insert(vertex))
    }

    // The rings record border targets. The region CDT inserts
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
            .all(|&i| (dot(vertices[i], n) - offset).abs() <= tol)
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

enum Region {
    Patch(Vec<Face>),
    Rejected,
    KeepInput,
}

/// Build and validate the complete region before mutating the soup.
/// A failed group leaves all its borders available for single-hole fill.
fn region(vertices: &[Vertex], faces: &[Face], borders: &[Border], members: &[usize]) -> Region {
    let Some((normal, _)) = borders[members[0]].plane else {
        return Region::Rejected;
    };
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
            let p = vertices[i];
            [dot(p, e1), dot(p, e2)]
        })
        .collect();
    let Some(patch) = cdt::triangulate(projected.as_slice(), &ranges) else {
        return Region::Rejected;
    };
    let patch: Vec<_> = patch.into_iter().map(|f| f.map(|i| index[i])).collect();
    let edges = |&[a, b, c]: &Face| [(a, b), (b, c), (c, a)];
    let added: HashSet<_> = patch.iter().flat_map(edges).collect();
    if !members
        .iter()
        .flat_map(|&i| borders[i].edges())
        .all(|e| added.contains(&e))
    {
        return Region::Rejected;
    }
    let existing: HashSet<_> = faces.iter().flat_map(edges).collect();
    if let Some(index) = patch
        .iter()
        .position(|face| edges(face).into_iter().any(|edge| existing.contains(&edge)))
    {
        // Observed with NDEBUG: add_face creates new edges whose opposite
        // halfedges stay null_face; remove_face only marks the added faces
        // removed. The single-loop/fan fills do not pair those internal
        // halfedges, so is_closed(mesh) is false after collect_garbage and
        // repair_soup fails, leaving the caller to keep the input
        // (MeshRepair.cpp:748-751,823-841,1083,1120,1215-1218).
        return if index > 0 {
            Region::KeepInput
        } else {
            Region::Rejected
        };
    }
    Region::Patch(patch)
}
