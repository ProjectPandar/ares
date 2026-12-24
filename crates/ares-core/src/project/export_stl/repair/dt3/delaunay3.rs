//! 3D symbolic Delaunay triangulation matching CGAL's
//! `Delaunay_triangulation_3`, using an explicit infinite vertex for hull
//! facets instead of finite super points.
use std::collections::{HashMap, HashSet};

use super::{predicates, spatial};

const INF: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct Tetra {
    v: [u32; 4],
    alive: bool,
}

fn tri_key(a: u32, b: u32, c: u32) -> [u32; 3] {
    let mut k = [a, b, c];
    k.sort_unstable();
    k
}

fn faces_of(v: [u32; 4]) -> [[u32; 3]; 4] {
    [
        tri_key(v[1], v[2], v[3]),
        tri_key(v[0], v[2], v[3]),
        tri_key(v[0], v[1], v[3]),
        tri_key(v[0], v[1], v[2]),
    ]
}

fn face_without(v: [u32; 4], skip: usize) -> [u32; 3] {
    match skip {
        0 => [v[1], v[2], v[3]],
        1 => [v[0], v[2], v[3]],
        2 => [v[0], v[1], v[3]],
        _ => [v[0], v[1], v[2]],
    }
}

struct Builder<'a> {
    pts: &'a [[f64; 3]],
    cells: Vec<Tetra>,
    faces: HashMap<[u32; 3], Vec<usize>>,
    hint: usize,
    alive: usize,
    peak: usize,
}

impl<'a> Builder<'a> {
    fn orientation(&self, a: u32, b: u32, c: u32, d: u32) -> i32 {
        predicates::orientation(
            self.pts[a as usize],
            self.pts[b as usize],
            self.pts[c as usize],
            self.pts[d as usize],
        )
    }

    fn add_face(&mut self, face: [u32; 3], cell: usize) {
        self.faces.entry(face).or_default().push(cell);
    }

    fn remove_face(&mut self, face: [u32; 3], cell: usize) {
        let empty = if let Some(list) = self.faces.get_mut(&face) {
            list.retain(|&x| x != cell);
            list.is_empty()
        } else {
            false
        };
        if empty {
            self.faces.remove(&face);
        }
    }

    fn neighbor(&self, face: [u32; 3], cell: usize) -> Option<usize> {
        self.faces.get(&face)?.iter().copied().find(|&x| x != cell)
    }

    fn add_cell(&mut self, v: [u32; 4]) -> usize {
        let id = self.cells.len();
        self.cells.push(Tetra { v, alive: true });
        self.alive += 1;
        self.peak = self.peak.max(self.alive);
        for f in faces_of(v) {
            self.add_face(f, id);
        }
        if !v.contains(&INF) {
            self.hint = id;
        }
        id
    }

    fn finite_vertices(&self, v: [u32; 4]) -> [u32; 3] {
        let mut out = [0u32; 3];
        let mut k = 0;
        for &x in &v {
            if x != INF {
                out[k] = x;
                k += 1;
            }
        }
        out
    }

    // Across a hull facet, CGAL's infinite cell conflicts exactly when p is
    // outside the facet plane; on the plane it uses the facet circumcircle
    // (`Delaunay_triangulation_3.h:1477-1517`).
    fn conflicts(&self, ci: usize, p: u32) -> bool {
        let c = self.cells[ci];
        if !c.v.contains(&INF) {
            return predicates::side_of_oriented_sphere(
                [
                    self.pts[c.v[0] as usize],
                    self.pts[c.v[1] as usize],
                    self.pts[c.v[2] as usize],
                    self.pts[c.v[3] as usize],
                ],
                self.pts[p as usize],
                true,
            ) > 0;
        }
        let tri = self.finite_vertices(c.v);
        let key = tri_key(tri[0], tri[1], tri[2]);
        let Some(finite_ci) = self.faces.get(&key).and_then(|list| {
            list.iter()
                .copied()
                .find(|&x| x != ci && !self.cells[x].v.contains(&INF))
        }) else {
            return false;
        };
        let finite = self.cells[finite_ci].v;
        let d = finite
            .iter()
            .copied()
            .find(|&x| x != tri[0] && x != tri[1] && x != tri[2])
            .expect("finite neighbour has a fourth vertex");
        let (a, b, c3) = (
            self.pts[tri[0] as usize],
            self.pts[tri[1] as usize],
            self.pts[tri[2] as usize],
        );
        let o_p = predicates::orientation(a, b, c3, self.pts[p as usize]);
        if o_p != 0 {
            let o_d = predicates::orientation(a, b, c3, self.pts[d as usize]);
            return o_p * o_d < 0;
        }
        predicates::coplanar_side_of_bounded_circle(a, b, c3, self.pts[p as usize], true) > 0
    }

    fn escape(&self, ci: usize, p: u32) -> Option<usize> {
        let v = self.cells[ci].v;
        for skip in 0..4 {
            let mut r = v;
            r[skip] = p;
            if self.orientation(r[0], r[1], r[2], r[3]) >= 0 {
                continue;
            }
            let f = face_without(v, skip);
            return self.neighbor(tri_key(f[0], f[1], f[2]), ci);
        }
        None
    }

    fn locate(&self, p: u32) -> Option<usize> {
        let mut current = self.hint;
        for _ in 0..=self.cells.len() * 4 {
            if self.cells[current].v.contains(&INF) {
                return Some(current);
            }
            let Some(next) = self.escape(current, p) else {
                return Some(current);
            };
            if self.cells[next].v.contains(&INF) {
                return Some(next);
            }
            current = next;
        }
        None
    }

    fn new_conflicts(&self, ci: usize, p: u32, conflict: &HashSet<usize>) -> Vec<usize> {
        faces_of(self.cells[ci].v)
            .into_iter()
            .filter_map(|f| self.neighbor(f, ci))
            .filter(|&nb| !conflict.contains(&nb) && self.conflicts(nb, p))
            .collect()
    }

    fn conflict_set(&self, p: u32) -> HashSet<usize> {
        let mut seed = self.locate(p);
        if seed.is_none_or(|ci| !self.conflicts(ci, p)) {
            seed = (0..self.cells.len()).find(|&ci| self.cells[ci].alive && self.conflicts(ci, p));
        }
        let Some(seed) = seed else {
            return HashSet::new();
        };
        let mut conflict = HashSet::new();
        conflict.insert(seed);
        let mut queue = vec![seed];
        while let Some(ci) = queue.pop() {
            for nb in self.new_conflicts(ci, p, &conflict) {
                conflict.insert(nb);
                queue.push(nb);
            }
        }
        conflict
    }

    fn boundary_faces(&self, conflict: &HashSet<usize>) -> Vec<[u32; 3]> {
        conflict
            .iter()
            .flat_map(|&ci| {
                let v = self.cells[ci].v;
                (0..4).filter_map(move |skip| {
                    let triple = face_without(v, skip);
                    let key = tri_key(triple[0], triple[1], triple[2]);
                    let outside = self
                        .faces
                        .get(&key)
                        .is_none_or(|list| list.iter().all(|&x| x == ci || !conflict.contains(&x)));
                    outside.then_some(triple)
                })
            })
            .collect()
    }

    fn connect_boundary(&mut self, boundary: Vec<[u32; 3]>, p: u32) {
        for triple in boundary {
            if triple.contains(&INF) {
                let a = triple.iter().copied().find(|&x| x != INF).unwrap();
                let b = triple
                    .iter()
                    .copied()
                    .rev()
                    .find(|&x| x != INF && x != a)
                    .unwrap();
                self.add_cell([INF, a, b, p]);
                continue;
            }
            let mut v = [triple[0], triple[1], triple[2], p];
            let o = self.orientation(v[0], v[1], v[2], v[3]);
            if o == 0 {
                continue;
            }
            if o < 0 {
                v.swap(1, 2);
            }
            self.add_cell(v);
        }
    }

    fn insert(&mut self, p: u32) {
        let conflict = self.conflict_set(p);
        if conflict.is_empty() {
            return;
        }
        let boundary = self.boundary_faces(&conflict);
        let new_cells = boundary
            .iter()
            .filter(|triple| {
                triple.contains(&INF) || {
                    let v = [triple[0], triple[1], triple[2], p];
                    self.orientation(v[0], v[1], v[2], v[3]) != 0
                }
            })
            .count();
        self.peak = self.peak.max(self.alive + new_cells);
        for &ci in &conflict {
            self.cells[ci].alive = false;
            for f in faces_of(self.cells[ci].v) {
                self.remove_face(f, ci);
            }
        }
        self.alive -= conflict.len();
        self.connect_boundary(boundary, p);
    }
}

pub(super) fn triangulate(orig: &[[f64; 3]]) -> (Vec<[u32; 3]>, usize) {
    let unique = spatial::unique_order(orig);
    let mut seed = [0u32; 4];
    seed[0] = unique[0];
    let p0 = orig[seed[0] as usize];
    seed[1] = *unique
        .iter()
        .find(|&&i| orig[i as usize] != p0)
        .expect("dimension 3 has a second point");
    let p1 = orig[seed[1] as usize];
    seed[2] = *unique
        .iter()
        .find(|&&i| !predicates::collinear(p0, p1, orig[i as usize]))
        .expect("dimension 3 has a non-collinear point");
    let p2 = orig[seed[2] as usize];
    seed[3] = *unique
        .iter()
        .find(|&&i| predicates::orientation(p0, p1, p2, orig[i as usize]) != 0)
        .expect("dimension 3 has a non-coplanar point");
    if predicates::orientation(p0, p1, p2, orig[seed[3] as usize]) < 0 {
        seed.swap(2, 3);
    }
    let mut builder = Builder {
        pts: orig,
        cells: Vec::new(),
        faces: HashMap::new(),
        hint: 0,
        alive: 0,
        peak: 0,
    };
    builder.add_cell(seed);
    for skip in 0..4 {
        let triple = face_without(seed, skip);
        builder.add_cell([INF, triple[0], triple[1], triple[2]]);
    }
    for &p in &unique {
        if p != seed[0] && p != seed[1] && p != seed[2] && p != seed[3] {
            builder.insert(p);
        }
    }
    let mut out = Vec::new();
    let mut seen_faces = HashSet::new();
    for c in &builder.cells {
        if !c.alive || c.v.contains(&INF) {
            continue;
        }
        for f in faces_of(c.v) {
            if seen_faces.insert(f) {
                out.push(f);
            }
        }
    }
    (out, builder.peak)
}
