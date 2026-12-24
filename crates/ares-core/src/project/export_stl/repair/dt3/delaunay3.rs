#![allow(clippy::excessive_nesting)]
//! 3D symbolic Delaunay triangulation matching CGAL's
//! `Delaunay_triangulation_3` facet set.
use std::collections::{HashMap, HashSet};

use super::predicates;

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

fn add_face(map: &mut HashMap<[u32; 3], Vec<usize>>, face: [u32; 3], cell: usize) {
    map.entry(face).or_default().push(cell);
}

fn remove_face(map: &mut HashMap<[u32; 3], Vec<usize>>, face: [u32; 3], cell: usize) {
    let empty = if let Some(v) = map.get_mut(&face) {
        v.retain(|&x| x != cell);
        v.is_empty()
    } else {
        false
    };
    if empty {
        map.remove(&face);
    }
}

fn neighbor(map: &HashMap<[u32; 3], Vec<usize>>, face: [u32; 3], cell: usize) -> Option<usize> {
    map.get(&face)?.iter().copied().find(|&x| x != cell)
}

fn faces_of(v: [u32; 4]) -> [[u32; 3]; 4] {
    [
        tri_key(v[1], v[2], v[3]),
        tri_key(v[0], v[2], v[3]),
        tri_key(v[0], v[1], v[3]),
        tri_key(v[0], v[1], v[2]),
    ]
}

pub(super) fn triangulate(orig: &[[f64; 3]]) -> Vec<[u32; 3]> {
    let n = orig.len();
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for p in orig {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let center = std::array::from_fn::<f64, 3, _>(|k| (lo[k] + hi[k]) * 0.5);
    let span = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(hi[2] - lo[2]);
    let s = span * 1e24 + 1.0;
    let mut pts = orig.to_vec();
    pts.push([center[0] + s, center[1] + s, center[2] + s]);
    pts.push([center[0] + s, center[1] - s, center[2] - s]);
    pts.push([center[0] - s, center[1] + s, center[2] - s]);
    pts.push([center[0] - s, center[1] - s, center[2] + s]);
    let mut v = [n as u32, n as u32 + 1, n as u32 + 2, n as u32 + 3];
    if predicates::orientation(
        pts[v[0] as usize],
        pts[v[1] as usize],
        pts[v[2] as usize],
        pts[v[3] as usize],
    ) < 0
    {
        v.swap(2, 3);
    }
    let mut cells = vec![Tetra { v, alive: true }];
    let mut faces: HashMap<[u32; 3], Vec<usize>> = HashMap::new();
    for f in faces_of(v) {
        add_face(&mut faces, f, 0);
    }
    let mut hint = Some(0usize);
    let ori = |a: u32, b: u32, c: u32, d: u32| -> i32 {
        predicates::orientation(
            pts[a as usize],
            pts[b as usize],
            pts[c as usize],
            pts[d as usize],
        )
    };
    let replaced_ori = |c: &Tetra, skip: usize, p: u32| -> i32 {
        let mut q = [0u32; 4];
        let mut k = 0;
        for (i, &x) in c.v.iter().enumerate() {
            if i != skip {
                q[k] = x;
                k += 1;
            }
        }
        // Keep the cyclic position of the replaced vertex so orientation
        // has the same sign as the cell's interior.
        let mut arr = c.v;
        arr[skip] = p;
        let _ = q;
        predicates::orientation(
            pts[arr[0] as usize],
            pts[arr[1] as usize],
            pts[arr[2] as usize],
            pts[arr[3] as usize],
        )
    };

    for p in 0..n as u32 {
        let start = hint
            .filter(|&c| cells[c].alive)
            .unwrap_or_else(|| cells.iter().position(|c| c.alive).expect("a live cell"));
        let mut current = start;
        loop {
            let c = cells[current];
            let mut next = None;
            for i in 0..4 {
                if replaced_ori(&c, i, p) < 0 {
                    if let Some(nb) = neighbor(
                        &faces,
                        tri_key(c.v[(i + 1) % 4], c.v[(i + 2) % 4], c.v[(i + 3) % 4]),
                        current,
                    ) {
                        next = Some(nb);
                    }
                    break;
                }
            }
            if let Some(nb) = next {
                current = nb;
            } else {
                break;
            }
        }
        let conflict_of = |ci: usize, cells: &[Tetra]| -> bool {
            let c = &cells[ci];
            if !c.alive {
                return false;
            }
            predicates::side_of_oriented_sphere(
                pts[c.v[0] as usize],
                pts[c.v[1] as usize],
                pts[c.v[2] as usize],
                pts[c.v[3] as usize],
                pts[p as usize],
                true,
            ) > 0
        };
        let mut conflict = HashSet::new();
        let mut queue = Vec::new();
        if conflict_of(current, &cells) {
            conflict.insert(current);
            queue.push(current);
        } else {
            for ci in 0..cells.len() {
                if cells[ci].alive && conflict_of(ci, &cells) {
                    conflict.insert(ci);
                    queue.push(ci);
                    break;
                }
            }
        }
        if queue.is_empty() {
            continue;
        }
        while let Some(ci) = queue.pop() {
            let cf = faces_of(cells[ci].v);
            for f in cf {
                if let Some(nb) = neighbor(&faces, f, ci)
                    && !conflict.contains(&nb)
                    && conflict_of(nb, &cells)
                {
                    conflict.insert(nb);
                    queue.push(nb);
                }
            }
        }
        let mut boundary: Vec<[u32; 3]> = Vec::new();
        for &ci in &conflict {
            let cf = faces_of(cells[ci].v);
            for (i, f) in cf.into_iter().enumerate() {
                let across = faces
                    .get(&f)
                    .is_some_and(|list| list.iter().any(|&x| x != ci && conflict.contains(&x)));
                if !across {
                    let vv = cells[ci].v;
                    let mut tri = [0u32; 3];
                    let mut k = 0;
                    for (j, &x) in vv.iter().enumerate() {
                        if j != i {
                            tri[k] = x;
                            k += 1;
                        }
                    }
                    boundary.push(tri);
                }
            }
        }
        for &ci in &conflict {
            cells[ci].alive = false;
            for f in faces_of(cells[ci].v) {
                remove_face(&mut faces, f, ci);
            }
        }
        let mut last = None;
        for mut tri in boundary {
            let mut o = ori(tri[0], tri[1], tri[2], p);
            if o == 0 {
                continue;
            }
            if o < 0 {
                tri.swap(1, 2);
                o = -o;
            }
            let _ = o;
            let ci = cells.len();
            let vv = [tri[0], tri[1], tri[2], p];
            cells.push(Tetra { v: vv, alive: true });
            for f in faces_of(vv) {
                add_face(&mut faces, f, ci);
            }
            last = Some(ci);
        }
        hint = last;
    }
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for c in &cells {
        if !c.alive || c.v.iter().any(|&x| x >= n as u32) {
            continue;
        }
        for f in faces_of(c.v) {
            if seen.insert(f) {
                out.push(f);
            }
        }
    }
    out
}
