#![allow(clippy::excessive_nesting)]
//! 2D Delaunay triangulation of coplanar input points matching CGAL's
//! symbolic perturbed dim-2 `Delaunay_triangulation_3`.
use std::collections::{HashMap, HashSet};

use super::super::self_intersection::exact::exact_incircle_f64;
use super::predicates;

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

fn add_face(map: &mut HashMap<[u32; 2], Vec<usize>>, face: [u32; 2], cell: usize) {
    map.entry(face).or_default().push(cell);
}

fn remove_face(map: &mut HashMap<[u32; 2], Vec<usize>>, face: [u32; 2], cell: usize) {
    let Some(v) = map.get_mut(&face) else { return };
    v.retain(|&x| x != cell);
    if v.is_empty() {
        map.remove(&face);
    }
}

fn neighbor(map: &HashMap<[u32; 2], Vec<usize>>, face: [u32; 2], cell: usize) -> Option<usize> {
    map.get(&face)?.iter().copied().find(|&x| x != cell)
}

pub(super) fn triangulate(orig: &[[f64; 3]], axes: (usize, usize)) -> Vec<[u32; 3]> {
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

    let ori = |a: u32, b: u32, c: u32| -> i32 {
        predicates::orient2d(proj[a as usize], proj[b as usize], proj[c as usize])
    };
    let mut v = [n as u32, n as u32 + 1, n as u32 + 2];
    if ori(v[0], v[1], v[2]) < 0 {
        v.swap(1, 2);
    }
    let mut cells = vec![Tri { v, alive: true }];
    let mut faces: HashMap<[u32; 2], Vec<usize>> = HashMap::new();
    for e in 0..3 {
        add_face(&mut faces, key(v[e], v[(e + 1) % 3]), 0);
    }
    let mut hint = Some(0usize);

    for p in 0..n as u32 {
        let start = hint
            .filter(|&c| cells[c].alive)
            .unwrap_or_else(|| cells.iter().position(|c| c.alive).expect("a live cell"));
        let mut current = start;
        loop {
            let c = &cells[current];
            let mut next = None;
            for i in 0..3 {
                let a = c.v[(i + 1) % 3];
                let b = c.v[(i + 2) % 3];
                if ori(a, b, p) < 0 {
                    if let Some(nb) = neighbor(&faces, key(a, b), current) {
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
        let conflict_of = |ci: usize, cells: &[Tri]| -> bool {
            let c = &cells[ci];
            if !c.alive {
                return false;
            }
            let (a, b, d) = (c.v[0], c.v[1], c.v[2]);
            if (a < n as u32) && (b < n as u32) && (d < n as u32) {
                predicates::coplanar_side_of_bounded_circle(
                    orig[a as usize],
                    orig[b as usize],
                    orig[d as usize],
                    orig[p as usize],
                    true,
                ) > 0
            } else {
                exact_incircle_f64(
                    proj[a as usize],
                    proj[b as usize],
                    proj[d as usize],
                    proj[p as usize],
                ) > 0
            }
        };
        let mut conflict = HashSet::new();
        let mut queue = Vec::new();
        if conflict_of(current, &cells) {
            conflict.insert(current);
            queue.push(current);
        } else {
            // A symbolic sign can put p just outside the containing cell;
            // seed from any conflicting cell.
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
            let c = &cells[ci];
            let vs = c.v;
            for e in 0..3 {
                let a = vs[e];
                let b = vs[(e + 1) % 3];
                if let Some(nb) = neighbor(&faces, key(a, b), ci)
                    && !conflict.contains(&nb)
                    && conflict_of(nb, &cells)
                {
                    conflict.insert(nb);
                    queue.push(nb);
                }
            }
        }
        let mut boundary: Vec<[u32; 2]> = Vec::new();
        for &ci in &conflict {
            let c = &cells[ci];
            for e in 0..3 {
                let a = c.v[e];
                let b = c.v[(e + 1) % 3];
                let fk = key(a, b);
                let across = faces
                    .get(&fk)
                    .is_some_and(|list| list.iter().any(|&x| x != ci && conflict.contains(&x)));
                if !across {
                    boundary.push([a, b]);
                }
            }
        }
        for &ci in &conflict {
            cells[ci].alive = false;
            let vs = cells[ci].v;
            for e in 0..3 {
                remove_face(&mut faces, key(vs[e], vs[(e + 1) % 3]), ci);
            }
        }
        let mut last = None;
        for [a0, b0] in boundary {
            let mut a = a0;
            let mut b = b0;
            let o = ori(a, b, p);
            if o < 0 {
                std::mem::swap(&mut a, &mut b);
            }
            if o == 0 {
                continue;
            }
            let ci = cells.len();
            cells.push(Tri {
                v: [a, b, p],
                alive: true,
            });
            for e in 0..3 {
                let (x, y) = if e == 0 {
                    (a, b)
                } else if e == 1 {
                    (b, p)
                } else {
                    (p, a)
                };
                add_face(&mut faces, key(x, y), ci);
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
        if seen.insert(tri_key(c.v[0], c.v[1], c.v[2])) {
            out.push(c.v);
        }
    }
    out
}
