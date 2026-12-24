//! 2D Delaunay triangulation of coplanar input points matching CGAL's
//! symbolic perturbed dim-2 `Delaunay_triangulation_3`.
use std::collections::{HashMap, HashSet};

use super::super::self_intersection::exact::exact_incircle_f64;
use super::{predicates, spatial};

struct Tri {
    v: [u32; 3],
    alive: bool,
}

fn key(a: u32, b: u32) -> [u32; 2] {
    if a < b { [a, b] } else { [b, a] }
}

fn tri_key(a: u32, b: u32, c: u32) -> [u32; 3] {
    let mut k = [a, b, c];
    k.sort_unstable();
    k
}

struct Builder<'a> {
    orig: &'a [[f64; 3]],
    proj: Vec<[f64; 2]>,
    n: u32,
    cells: Vec<Tri>,
    faces: HashMap<[u32; 2], Vec<usize>>,
    hint: usize,
    alive: usize,
    peak: usize,
}

impl<'a> Builder<'a> {
    fn ori(&self, a: u32, b: u32, c: u32) -> i32 {
        predicates::orient2d(
            self.proj[a as usize],
            self.proj[b as usize],
            self.proj[c as usize],
        )
    }

    fn add_face(&mut self, face: [u32; 2], cell: usize) {
        self.faces.entry(face).or_default().push(cell);
    }

    fn remove_face(&mut self, face: [u32; 2], cell: usize) {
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

    fn neighbor(&self, face: [u32; 2], cell: usize) -> Option<usize> {
        self.faces.get(&face)?.iter().copied().find(|&x| x != cell)
    }

    fn add_triangle(&mut self, v: [u32; 3]) -> usize {
        let id = self.cells.len();
        self.cells.push(Tri { v, alive: true });
        self.alive += 1;
        self.peak = self.peak.max(self.alive);
        for e in 0..3 {
            let (x, y) = (v[e], v[(e + 1) % 3]);
            self.add_face(key(x, y), id);
        }
        id
    }

    fn escape(&self, ci: usize, p: u32) -> Option<usize> {
        let vs = self.cells[ci].v;
        for e in 0..3 {
            let a = vs[(e + 1) % 3];
            let b = vs[(e + 2) % 3];
            if self.ori(a, b, p) >= 0 {
                continue;
            }
            return self.neighbor(key(a, b), ci);
        }
        None
    }

    fn locate(&self, p: u32) -> usize {
        let mut current = if self.cells[self.hint].alive {
            self.hint
        } else {
            self.cells
                .iter()
                .position(|c| c.alive)
                .expect("a live cell")
        };
        while let Some(nb) = self.escape(current, p) {
            current = nb;
        }
        current
    }

    fn conflicts(&self, ci: usize, p: u32) -> bool {
        let c = &self.cells[ci];
        if !c.alive {
            return false;
        }
        let [a, b, d] = c.v;
        if a < self.n && b < self.n && d < self.n {
            return predicates::coplanar_side_of_bounded_circle(
                self.orig[a as usize],
                self.orig[b as usize],
                self.orig[d as usize],
                self.orig[p as usize],
                true,
            ) > 0;
        }
        exact_incircle_f64(
            self.proj[a as usize],
            self.proj[b as usize],
            self.proj[d as usize],
            self.proj[p as usize],
        ) > 0
    }

    fn new_conflicts(&self, ci: usize, p: u32, conflict: &HashSet<usize>) -> Vec<usize> {
        let vs = self.cells[ci].v;
        (0..3)
            .filter_map(|e| self.neighbor(key(vs[e], vs[(e + 1) % 3]), ci))
            .filter(|&nb| !conflict.contains(&nb) && self.conflicts(nb, p))
            .collect()
    }

    fn conflict_set(&self, start: usize, p: u32) -> HashSet<usize> {
        let seed = if self.conflicts(start, p) {
            Some(start)
        } else {
            (0..self.cells.len()).find(|&ci| self.conflicts(ci, p))
        };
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

    fn boundary(&self, conflict: &HashSet<usize>) -> Vec<[u32; 2]> {
        conflict
            .iter()
            .flat_map(|&ci| {
                let vs = self.cells[ci].v;
                (0..3).filter_map(move |e| {
                    let (a, b) = (vs[e], vs[(e + 1) % 3]);
                    let across = self
                        .faces
                        .get(&key(a, b))
                        .is_some_and(|list| list.iter().any(|&x| x != ci && conflict.contains(&x)));
                    (!across).then_some([a, b])
                })
            })
            .collect()
    }

    fn retriangulate(&mut self, conflict: &HashSet<usize>, edges: Vec<[u32; 2]>, p: u32) {
        let new_cells = edges
            .iter()
            .filter(|&&[a, b]| self.ori(a, b, p) != 0)
            .count();
        self.peak = self.peak.max(self.alive + new_cells);
        for &ci in conflict {
            self.cells[ci].alive = false;
            let vs = self.cells[ci].v;
            for e in 0..3 {
                self.remove_face(key(vs[e], vs[(e + 1) % 3]), ci);
            }
        }
        self.alive -= conflict.len();
        let mut last = None;
        for [a0, b0] in edges {
            let mut a = a0;
            let mut b = b0;
            let o = self.ori(a, b, p);
            if o == 0 {
                continue;
            }
            if o < 0 {
                std::mem::swap(&mut a, &mut b);
            }
            last = Some(self.add_triangle([a, b, p]));
        }
        if let Some(ci) = last {
            self.hint = ci;
        }
    }

    fn insert(&mut self, p: u32) {
        let start = self.locate(p);
        let conflict = self.conflict_set(start, p);
        if conflict.is_empty() {
            return;
        }
        let edges = self.boundary(&conflict);
        self.retriangulate(&conflict, edges, p);
    }
}

pub(super) fn triangulate(orig: &[[f64; 3]], axes: (usize, usize)) -> (Vec<[u32; 3]>, usize) {
    let n = orig.len();
    let mut proj: Vec<[f64; 2]> = orig.iter().map(|p| [p[axes.0], p[axes.1]]).collect();
    let mut minx = f64::INFINITY;
    let mut miny = f64::INFINITY;
    let mut maxx = f64::NEG_INFINITY;
    let mut maxy = f64::NEG_INFINITY;
    for p in &proj {
        minx = minx.min(p[0]);
        maxx = maxx.max(p[0]);
        miny = miny.min(p[1]);
        maxy = maxy.max(p[1]);
    }
    let cx = (minx + maxx) * 0.5;
    let cy = (miny + maxy) * 0.5;
    let span = (maxx - minx).max(maxy - miny);
    let s = span * 1e24 + 1.0;
    proj.push([cx - s, cy - s]);
    proj.push([cx + 3.0 * s, cy - s]);
    proj.push([cx - s, cy + 3.0 * s]);

    let ori_super = predicates::orient2d(proj[n], proj[n + 1], proj[n + 2]);
    let super_v = if ori_super < 0 {
        [n as u32, n as u32 + 2, n as u32 + 1]
    } else {
        [n as u32, n as u32 + 1, n as u32 + 2]
    };
    let mut builder = Builder {
        orig,
        proj,
        n: n as u32,
        cells: Vec::new(),
        faces: HashMap::new(),
        hint: 0,
        alive: 0,
        peak: 0,
    };
    builder.add_triangle(super_v);
    for p in spatial::unique_order(orig) {
        builder.insert(p);
    }
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for c in &builder.cells {
        if !c.alive || c.v.iter().any(|&x| x >= n as u32) {
            continue;
        }
        if seen.insert(tri_key(c.v[0], c.v[1], c.v[2])) {
            out.push(c.v);
        }
    }
    let mut edge_count: HashMap<[u32; 2], usize> = HashMap::new();
    for tri in &out {
        for e in 0..3 {
            *edge_count.entry(key(tri[e], tri[(e + 1) % 3])).or_default() += 1;
        }
    }
    let hull_edges = edge_count.values().filter(|&&count| count == 1).count();
    let cells = out.len() + hull_edges;
    (out, builder.peak.saturating_sub(3).max(cells))
}
