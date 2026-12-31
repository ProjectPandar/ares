//! `TextureBakeRepair.cpp`: T-junction resolution and edge-defect accounting
//! (`3c88cf76` v2.5.5).

use std::collections::{HashMap, HashSet};

use super::index::{QuantizedPointMap, TriSoup, WELD_GRID_EXPORT, grid_round};
use super::math::{
    cast_d, cast_f, cross_d, cross_f, dot_d, norm_f, scale_d, squared_norm_d, sub_d, sub_f,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EdgeDefects {
    pub open: usize,
    pub non_manifold: usize,
    pub triangles: usize,
}

#[derive(Clone, Debug)]
pub struct RepairOptions {
    pub weld_quant: f64,
    pub on_seg_tol: f64,
    pub max_iters: i32,
}

impl Default for RepairOptions {
    fn default() -> Self {
        Self {
            weld_quant: WELD_GRID_EXPORT,
            on_seg_tol: 0.02,
            max_iters: 16,
        }
    }
}

#[inline]
fn edge_key(a: i32, b: i32) -> u64 {
    let lo = a.min(b) as u32;
    let hi = a.max(b) as u32;
    (u64::from(lo) << 32) | u64::from(hi)
}

const DEGENERATE_AREA_SQ: f64 = 1e-18;

pub fn count_edge_defects(geometry: &TriSoup, quant: f64) -> EdgeDefects {
    let mut out = EdgeDefects::default();
    let n = geometry.pos.len();
    out.triangles = n / 3;
    let mut vmap = QuantizedPointMap::new(quant, n.min(1 << 22));
    let mut id = vec![0i32; n];
    let mut next = 0i32;
    for (i, &p) in geometry.pos.iter().enumerate() {
        let (id_i, inserted) = vmap.get_or_insert(p, next);
        id[i] = id_i;
        if inserted {
            next += 1;
        }
    }
    let mut counts: HashMap<u64, i32> = HashMap::new();
    let mut t = 0usize;
    while t + 2 < n {
        let a = id[t];
        let b = id[t + 1];
        let c = id[t + 2];
        if a != b && b != c && a != c {
            let tri = [a, b, c];
            for e in 0..3 {
                *counts
                    .entry(edge_key(tri[e], tri[(e + 1) % 3]))
                    .or_insert(0) += 1;
            }
        }
        t += 3;
    }
    for c in counts.values() {
        if *c == 1 {
            out.open += 1;
        } else if *c > 2 {
            out.non_manifold += 1;
        }
    }
    out
}

pub fn count_area_slivers(geometry: &TriSoup) -> usize {
    let mut n = 0usize;
    let mut t = 0usize;
    while t + 2 < geometry.pos.len() {
        let u = cast_d(sub_f(geometry.pos[t + 1], geometry.pos[t]));
        let v = cast_d(sub_f(geometry.pos[t + 2], geometry.pos[t]));
        if squared_norm_d(cross_d(u, v)) < 1e-24 {
            n += 1;
        }
        t += 3;
    }
    n
}

struct Split {
    a: i32,
    b: i32,
    mids: Vec<i32>,
}

fn edge_counts(faces: &[[i32; 3]]) -> HashMap<u64, i32> {
    let mut e_count: HashMap<u64, i32> = HashMap::new();
    for f in faces {
        for (e, &a) in f.iter().enumerate() {
            *e_count.entry(edge_key(a, f[(e + 1) % 3])).or_insert(0) += 1;
        }
    }
    e_count
}

fn boundary_vertices(e_count: &HashMap<u64, i32>) -> Vec<i32> {
    let mut bverts: HashSet<i32> = HashSet::new();
    for (&key, &c) in e_count {
        if c != 1 {
            continue;
        }
        bverts.insert((key >> 32) as u32 as i32);
        bverts.insert((key & 0xFFFF_FFFF) as u32 as i32);
    }
    bverts.into_iter().collect()
}

fn edge_mids(a: i32, b: i32, vert: &[[f64; 3]], bv: &[i32], on_tol2: f64) -> Option<Split> {
    let a_pos = vert[a as usize];
    let ev = sub_d(vert[b as usize], a_pos);
    let elen2 = squared_norm_d(ev);
    if elen2 < 1e-20 {
        return None;
    }
    let mut found: Vec<(f64, i32)> = Vec::new();
    for &c in bv {
        if c == a || c == b {
            continue;
        }
        let cv = sub_d(vert[c as usize], a_pos);
        let tp = dot_d(cv, ev) / elen2;
        if tp <= 1e-4 || tp >= 1.0 - 1e-4 {
            continue;
        }
        if squared_norm_d(sub_d(cv, scale_d(ev, tp))) < on_tol2 {
            found.push((tp, c));
        }
    }
    if found.is_empty() {
        return None;
    }
    found.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
    Some(Split {
        a,
        b,
        mids: found.into_iter().map(|(_, c)| c).collect(),
    })
}

struct SplitSearch<'a> {
    vert: &'a [[f64; 3]],
    bv: &'a [i32],
    e_count: &'a HashMap<u64, i32>,
    on_tol2: f64,
}

impl SplitSearch<'_> {
    fn for_face(&self, f: [i32; 3]) -> Option<Split> {
        for (e, &a) in f.iter().enumerate() {
            let b = f[(e + 1) % 3];
            if self.e_count.get(&edge_key(a, b)).copied().unwrap_or(0) != 1 {
                continue;
            }
            if let Some(split) = edge_mids(a, b, self.vert, self.bv, self.on_tol2) {
                return Some(split);
            }
        }
        None
    }
}

struct FaceCollector<'a> {
    next: &'a mut Vec<[i32; 3]>,
    next_colors: &'a mut Vec<i32>,
    track_color: bool,
}

impl FaceCollector<'_> {
    fn append(&mut self, f: [i32; 3], sp: Option<&Split>, apex_color: i32) {
        let Some(sp) = sp else {
            self.next.push(f);
            if self.track_color {
                self.next_colors.push(apex_color);
            }
            return;
        };
        let apex = if f[0] != sp.a && f[0] != sp.b {
            f[0]
        } else if f[1] != sp.a && f[1] != sp.b {
            f[1]
        } else {
            f[2]
        };
        let dir_ab = f
            .iter()
            .enumerate()
            .any(|(e, &a)| a == sp.a && f[(e + 1) % 3] == sp.b);
        let mut seq = Vec::new();
        if dir_ab {
            seq.push(sp.a);
            seq.extend_from_slice(&sp.mids);
            seq.push(sp.b);
        } else {
            seq.push(sp.b);
            seq.extend(sp.mids.iter().rev().copied());
            seq.push(sp.a);
        }
        for pair in seq.windows(2) {
            self.next.push([pair[0], pair[1], apex]);
            if self.track_color {
                self.next_colors.push(apex_color);
            }
        }
    }
}

pub fn resolve_t_junctions(
    geometry: &TriSoup,
    opts: &RepairOptions,
    mut face_color: Option<&mut Vec<i32>>,
) -> TriSoup {
    let n_tri = geometry.pos.len() / 3;
    let on_tol2 = opts.on_seg_tol * opts.on_seg_tol;
    let q = opts.weld_quant;

    let mut vmap = QuantizedPointMap::new(q, (n_tri * 3).min(1 << 22));
    let mut vert: Vec<[f64; 3]> = Vec::new();
    let mut vid = vec![0i32; n_tri * 3];
    for (i, &p) in geometry.pos.iter().enumerate() {
        let (id, inserted) = vmap.get_or_insert(p, vert.len() as i32);
        if inserted {
            vert.push([
                grid_round(f64::from(p[0]) * q) as f64 / q,
                grid_round(f64::from(p[1]) * q) as f64 / q,
                grid_round(f64::from(p[2]) * q) as f64 / q,
            ]);
        }
        vid[i] = id;
    }

    let track_color = face_color.as_ref().is_some_and(|colors| !colors.is_empty());
    let mut faces: Vec<[i32; 3]> = Vec::with_capacity(n_tri);
    let mut colors: Vec<i32> = Vec::new();
    for t in 0..n_tri {
        let a = vid[t * 3];
        let b = vid[t * 3 + 1];
        let c = vid[t * 3 + 2];
        if a == b || b == c || a == c {
            continue;
        }
        let u = sub_d(vert[b as usize], vert[a as usize]);
        let w = sub_d(vert[c as usize], vert[a as usize]);
        if squared_norm_d(cross_d(u, w)) < DEGENERATE_AREA_SQ {
            continue;
        }
        faces.push([a, b, c]);
        if track_color {
            let source_color = face_color
                .as_ref()
                .and_then(|colors| colors.get(t).copied())
                .unwrap_or(-1);
            colors.push(source_color);
        }
    }

    for _iter in 0..opts.max_iters {
        let e_count = edge_counts(&faces);
        let bv = boundary_vertices(&e_count);
        if bv.is_empty() {
            break;
        }
        let search = SplitSearch {
            vert: &vert,
            bv: &bv,
            e_count: &e_count,
            on_tol2,
        };
        let splits: Vec<Option<Split>> = faces.iter().map(|&f| search.for_face(f)).collect();
        if splits.iter().all(Option::is_none) {
            break;
        }
        let mut next: Vec<[i32; 3]> = Vec::with_capacity(faces.len() + faces.len() * 2);
        let mut next_colors: Vec<i32> = Vec::new();
        let mut collector = FaceCollector {
            next: &mut next,
            next_colors: &mut next_colors,
            track_color,
        };
        for (fi, &f) in faces.iter().enumerate() {
            let color = colors.get(fi).copied().unwrap_or(-1);
            collector.append(f, splits[fi].as_ref(), color);
        }
        faces = next;
        if track_color {
            colors = next_colors;
        }
    }
    if track_color && let Some(colors_out) = face_color.as_mut() {
        **colors_out = colors;
    }

    let mut out = TriSoup {
        pos: Vec::with_capacity(faces.len() * 3),
        nrm: Vec::with_capacity(faces.len() * 3),
        exclude_weight: Vec::new(),
    };
    for f in &faces {
        let a = cast_f(vert[f[0] as usize]);
        let b = cast_f(vert[f[1] as usize]);
        let c = cast_f(vert[f[2] as usize]);
        let mut n = cross_f(sub_f(b, a), sub_f(c, a));
        let len = norm_f(n);
        n = if len > 0.0 {
            [n[0] / len, n[1] / len, n[2] / len]
        } else {
            [0.0, 0.0, 1.0]
        };
        out.pos.extend_from_slice(&[a, b, c]);
        out.nrm.extend_from_slice(&[n, n, n]);
    }
    out
}
