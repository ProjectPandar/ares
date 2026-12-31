//! Indexed mesh conversion (`TextureBakeSubdivide.cpp:292-425`).

use std::collections::HashMap;

use super::super::index::{QuantizedPointMap, TriSoup, WELD_GRID_GEOMETRY};
use super::super::math::{Vec3d, add_assign_d, cast_d, cast_f, cross_d, dot_d, norm_d, sub_d};
use super::{IndexedMesh, SUBDIVIDE_SHARP_ANGLE_DEG, VertStore, normalize_store_normals};

pub fn to_indexed_fast(geometry: &TriSoup) -> IndexedMesh {
    let mut out = IndexedMesh::default();
    let n = geometry.pos.len();
    let mut vert_map = QuantizedPointMap::new(WELD_GRID_GEOMETRY, n.min(1 << 22));
    out.indices.resize(n, 0);
    let has_w = !geometry.exclude_weight.is_empty();
    for (i, &p) in geometry.pos.iter().enumerate() {
        let nf = if geometry.nrm.is_empty() {
            [0.0, 0.0, 1.0]
        } else {
            geometry.nrm[i]
        };
        let (idx, inserted) = vert_map.get_or_insert(p, out.verts.count() as i32);
        if inserted {
            out.verts.push(cast_d(p), cast_d(nf));
            if has_w {
                out.verts.wgt.push(f64::from(geometry.exclude_weight[i]));
            }
        } else {
            add_assign_d(&mut out.verts.nrm[idx as usize], cast_d(nf));
            if has_w && f64::from(geometry.exclude_weight[i]) > out.verts.wgt[idx as usize] {
                out.verts.wgt[idx as usize] = f64::from(geometry.exclude_weight[i]);
            }
        }
        out.indices[i] = idx;
    }
    normalize_store_normals(&mut out.verts);
    out
}

pub fn to_indexed(geometry: &TriSoup) -> IndexedMesh {
    let mut out = IndexedMesh {
        has_canon: true,
        ..IndexedMesh::default()
    };
    let n = geometry.pos.len();
    let has_w = !geometry.exclude_weight.is_empty();
    let sharp_cos = (SUBDIVIDE_SHARP_ANGLE_DEG * std::f64::consts::PI / 180.0).cos();
    let mut face_unit = vec![[0.0; 3]; n];
    let mut face_raw = vec![[0.0; 3]; n];
    for f in 0..n / 3 {
        let t = f * 3;
        let a = cast_d(geometry.pos[t]);
        let r = cross_d(
            sub_d(cast_d(geometry.pos[t + 1]), a),
            sub_d(cast_d(geometry.pos[t + 2]), a),
        );
        let len = norm_d(r);
        let u = if len > 0.0 {
            [r[0] / len, r[1] / len, r[2] / len]
        } else {
            [0.0, 0.0, 1.0]
        };
        for v in 0..3 {
            face_unit[t + v] = u;
            face_raw[t + v] = r;
        }
    }
    out.indices.resize(n, 0);
    struct Cluster {
        idx: i32,
        fn_unit: Vec3d,
    }
    let mut clusters_by_canon: HashMap<i32, Vec<Cluster>> = HashMap::new();
    let mut pos_canon_map = QuantizedPointMap::new(WELD_GRID_GEOMETRY, n.min(1 << 22));
    for i in 0..n {
        let p = geometry.pos[i];
        let (canon_id, fresh_position) = pos_canon_map.get_or_insert(p, out.verts.count() as i32);
        let add_vertex = |verts: &mut VertStore, canon: i32| -> i32 {
            let idx = verts.push(cast_d(p), face_raw[i]);
            if has_w {
                verts.wgt.push(f64::from(geometry.exclude_weight[i]));
            }
            verts.canon.push(canon);
            idx
        };
        if fresh_position {
            let idx = add_vertex(&mut out.verts, canon_id);
            clusters_by_canon
                .entry(canon_id)
                .or_default()
                .push(Cluster {
                    idx,
                    fn_unit: face_unit[i],
                });
            out.indices[i] = idx;
            continue;
        }
        let clusters = clusters_by_canon.get_mut(&canon_id).unwrap();
        let mut matched = false;
        for cl in clusters.iter_mut() {
            if dot_d(cl.fn_unit, face_unit[i]) < sharp_cos {
                continue;
            }
            add_assign_d(&mut out.verts.nrm[cl.idx as usize], face_raw[i]);
            if has_w && f64::from(geometry.exclude_weight[i]) > out.verts.wgt[cl.idx as usize] {
                out.verts.wgt[cl.idx as usize] = f64::from(geometry.exclude_weight[i]);
            }
            add_assign_d(&mut cl.fn_unit, face_unit[i]);
            let rl = norm_d(cl.fn_unit);
            if rl > 0.0 {
                cl.fn_unit = [cl.fn_unit[0] / rl, cl.fn_unit[1] / rl, cl.fn_unit[2] / rl];
            }
            out.indices[i] = cl.idx;
            matched = true;
            break;
        }
        if !matched {
            let idx = add_vertex(&mut out.verts, canon_id);
            clusters.push(Cluster {
                idx,
                fn_unit: face_unit[i],
            });
            out.indices[i] = idx;
        }
    }
    out.pos_canon_map = pos_canon_map;
    normalize_store_normals(&mut out.verts);
    out
}

fn corner_weight(have_face_flag: bool, face_w: f32, weights: &[f64], vidx: usize) -> f32 {
    if have_face_flag {
        face_w
    } else {
        weights[vidx] as f32
    }
}

pub fn to_non_indexed(verts: &VertStore, indices: &[i32], face_excluded: &[u8]) -> TriSoup {
    let tri_count = indices.len() / 3;
    let mut out = TriSoup {
        pos: vec![[0.0; 3]; tri_count * 3],
        nrm: vec![[0.0; 3]; tri_count * 3],
        exclude_weight: Vec::new(),
    };
    let want_weights = !face_excluded.is_empty() || !verts.wgt.is_empty();
    if want_weights {
        out.exclude_weight.resize(tri_count * 3, 0.0);
    }
    let have_face_flag = !face_excluded.is_empty();
    for (t, tri) in indices.as_chunks::<3>().0.iter().enumerate() {
        let face_w = if have_face_flag && face_excluded[t] != 0 {
            1.0f32
        } else {
            0.0f32
        };
        for (v, &index) in tri.iter().enumerate() {
            let vidx = index as usize;
            out.pos[t * 3 + v] = cast_f(verts.pos[vidx]);
            out.nrm[t * 3 + v] = cast_f(verts.nrm[vidx]);
            if want_weights {
                out.exclude_weight[t * 3 + v] =
                    corner_weight(have_face_flag, face_w, &verts.wgt, vidx);
            }
        }
    }
    out
}
