//! `TextureBakeRegularize.cpp`: sliver removal by short-edge collapse
//! (`3c88cf76` v2.5.5).

use super::index::{QuantizedPointMap, TriSoup, WELD_GRID_GEOMETRY};
use super::math::{Vec3d, add_assign_d, cast_d, cast_f, cross_d, norm_d, sub_d};

#[derive(Clone, Debug)]
pub struct RegularizeOptions {
    pub aspect_threshold: f64,
    pub slack: f64,
    pub aggressive_slack: f64,
    pub extreme_sliver_aspect: f64,
    pub max_normal_delta_cos: f64,
    pub aggressive_normal_delta_cos: f64,
    pub sharp_edge_cos: f64,
    pub maxrounds: i32,
    pub preserve_excluded: bool,
}

impl Default for RegularizeOptions {
    fn default() -> Self {
        Self {
            aspect_threshold: 5.0,
            slack: 3.0,
            aggressive_slack: 8.0,
            extreme_sliver_aspect: 8.0,
            max_normal_delta_cos: 0.965925826289,
            aggressive_normal_delta_cos: 0.906307787037,
            sharp_edge_cos: 0.866025403784,
            maxrounds: 8,
            preserve_excluded: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct RegularizeRejectStats {
    pub frozen: usize,
    pub wing_count: usize,
    pub link_condition: usize,
    pub edge_cap: usize,
    pub normal_change: usize,
    pub degenerate: usize,
    pub folded_apex: usize,
}

#[derive(Clone, Debug, Default)]
pub struct RegularizeResult {
    pub geometry: TriSoup,
    pub face_parent_id: Vec<i32>,
    pub collapse_count: usize,
    pub reject_stats: RegularizeRejectStats,
}

mod slots;
mod state;

use slots::SlotLists;
use state::{State, freeze_excluded};

fn add_assign_tmp(a: Vec3d, b: Vec3d) -> Vec3d {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn regularize_mesh(
    geometry: &TriSoup,
    face_parent_id: &[i32],
    max_edge_length: f64,
    opts: &RegularizeOptions,
) -> RegularizeResult {
    let mut result = RegularizeResult::default();
    let tri_count = geometry.pos.len() / 3;
    if tri_count == 0 || max_edge_length <= 0.0 {
        result.geometry = geometry.clone();
        result.face_parent_id = face_parent_id.to_vec();
        return result;
    }
    let base_max_len_sq = (max_edge_length * opts.slack) * (max_edge_length * opts.slack);
    let aggr_max_len_sq =
        (max_edge_length * opts.aggressive_slack) * (max_edge_length * opts.aggressive_slack);
    let extreme_aspect2 = opts.extreme_sliver_aspect * opts.extreme_sliver_aspect;
    let aspect_thr2 = opts.aspect_threshold * opts.aspect_threshold;

    let mut pos_map = QuantizedPointMap::new(WELD_GRID_GEOMETRY, (tri_count * 3).min(1 << 22));
    let mut vert: Vec<Vec3d> = Vec::with_capacity(tri_count);
    let mut corners = vec![0i32; tri_count * 3];
    for (i, &p) in geometry.pos.iter().enumerate() {
        let (id, inserted) = pos_map.get_or_insert(p, vert.len() as i32);
        if inserted {
            vert.push(cast_d(p));
        }
        corners[i] = id;
    }
    let vert_count = vert.len();
    let tri_nrm = vec![[0.0; 3]; tri_count];
    let tri_deleted = vec![0u8; tri_count];
    result.face_parent_id = if face_parent_id.len() != tri_count {
        vec![0i32; tri_count]
    } else {
        face_parent_id.to_vec()
    };

    let mut state = State {
        opts,
        vert,
        corners,
        tri_nrm,
        orig_nrm: Vec::new(),
        tri_deleted,
        slots: SlotLists::default(),
        vert_stamp: vec![0u32; vert_count],
        tri_stamp: vec![0u32; tri_count],
        stamp_gen: 0,
        frozen_vert: vec![0u8; vert_count],
        stats: RegularizeRejectStats::default(),
        wing_scratch: Vec::new(),
        affected_scratch: Vec::new(),
        extreme_aspect2,
        base_max_len_sq,
        aggr_max_len_sq,
    };
    for t in 0..tri_count {
        state.recompute_face_normal(t);
    }
    state.orig_nrm = state.tri_nrm.clone();
    state.slots.init(vert_count, tri_count * 3);
    for s in 0..tri_count * 3 {
        state.slots.link(s as i32, &state.corners);
    }

    let mut frozen_vert = state.sharp_frozen_vertices(extreme_aspect2, opts.sharp_edge_cos);
    if opts.preserve_excluded && !geometry.exclude_weight.is_empty() {
        freeze_excluded(&state, geometry, &mut frozen_vert);
    }
    state.frozen_vert = frozen_vert;

    for _round in 0..opts.maxrounds {
        let mut round_aspect = vec![-1.0f64; tri_count];
        for (t, value) in round_aspect.iter_mut().enumerate() {
            if state.tri_deleted[t] != 0 {
                continue;
            }
            let a = state.corners[t * 3];
            let b = state.corners[t * 3 + 1];
            let c = state.corners[t * 3 + 2];
            if state
                .sq_dist(a, b)
                .min(state.sq_dist(b, c))
                .min(state.sq_dist(c, a))
                <= 0.0
            {
                continue;
            }
            let aspect2 = state.tri_aspect_sq(t);
            if aspect2 >= aspect_thr2 {
                *value = aspect2;
            }
        }
        let mut cand: Vec<(f64, i32)> = Vec::new();
        for (t, &aspect) in round_aspect.iter().enumerate() {
            if aspect >= 0.0 {
                cand.push((aspect, t as i32));
            }
        }
        cand.sort_by(|x, y| {
            if x.0 != y.0 {
                y.0.partial_cmp(&x.0).unwrap()
            } else {
                x.1.cmp(&y.1)
            }
        });
        let mut round_collapses = 0usize;
        for &(_, ti) in &cand {
            let t = ti as usize;
            if state.tri_deleted[t] != 0 {
                continue;
            }
            let a = state.corners[t * 3];
            let b = state.corners[t * 3 + 1];
            let c = state.corners[t * 3 + 2];
            let mut edges = [
                (state.sq_dist(a, b), a, b),
                (state.sq_dist(b, c), b, c),
                (state.sq_dist(c, a), c, a),
            ];
            edges.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
            if state.try_collapse(edges[0].1, edges[0].2)
                || state.try_collapse(edges[1].1, edges[1].2)
                || state.try_collapse(edges[2].1, edges[2].2)
            {
                round_collapses += 1;
            }
        }
        result.collapse_count += round_collapses;
        if round_collapses == 0 {
            break;
        }
    }

    let have_weights = !geometry.exclude_weight.is_empty();
    let survivors = tri_count - state.tri_deleted.iter().filter(|&&d| d == 1).count();
    let mut out_parent = Vec::with_capacity(survivors);
    let mut out = TriSoup {
        pos: Vec::with_capacity(survivors * 3),
        nrm: Vec::new(),
        exclude_weight: if have_weights {
            Vec::with_capacity(survivors * 3)
        } else {
            Vec::new()
        },
    };
    for t in 0..tri_count {
        if state.tri_deleted[t] != 0 {
            continue;
        }
        for k in 0..3 {
            out.pos
                .push(cast_f(state.vert[state.corners[t * 3 + k] as usize]));
        }
        if have_weights {
            let w = geometry.exclude_weight[t * 3];
            out.exclude_weight.extend_from_slice(&[w, w, w]);
        }
        out_parent.push(result.face_parent_id[t]);
    }
    result.face_parent_id = out_parent;

    out.nrm = vec![[0.0; 3]; out.pos.len()];
    {
        let mut weld = QuantizedPointMap::new(WELD_GRID_GEOMETRY, out.pos.len());
        let mut vid = vec![0i32; out.pos.len()];
        let mut next = 0i32;
        for (i, &p) in out.pos.iter().enumerate() {
            let (id, inserted) = weld.get_or_insert(p, next);
            vid[i] = id;
            if inserted {
                next += 1;
            }
        }
        let mut vn = vec![[0.0; 3]; next as usize];
        for t in 0..out.pos.len() / 3 {
            let a = cast_d(out.pos[t * 3]);
            let n = cross_d(
                sub_d(cast_d(out.pos[t * 3 + 1]), a),
                sub_d(cast_d(out.pos[t * 3 + 2]), a),
            );
            for k in 0..3 {
                add_assign_d(&mut vn[vid[t * 3 + k] as usize], n);
            }
        }
        for i in 0..out.pos.len() {
            let n = vn[vid[i] as usize];
            let l = norm_d(n);
            out.nrm[i] = if l > 0.0 {
                cast_f([n[0] / l, n[1] / l, n[2] / l])
            } else {
                [0.0, 0.0, 1.0]
            };
        }
    }
    result.geometry = out;
    result.reject_stats = state.stats;
    result
}
