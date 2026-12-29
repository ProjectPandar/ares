//! Neighbor, rejection and compaction helpers of `QuadricEdgeCollapse.cpp`.

use super::math::{Vec3f, cross_f, dot_f, normalize_f, sub_f};
use super::types::{CopyEdgeInfo, EdgeInfo, TriangleInfo, VertexInfo};

pub(super) fn find_triangle_index1(
    vi: u32,
    v_info: &VertexInfo,
    ti0: u32,
    e_infos: &[EdgeInfo],
    indices: &[[u32; 3]],
) -> Option<u32> {
    let vi_coord = vi as i64;
    let end = v_info.start + v_info.count;
    for ei in v_info.start..end {
        let e_info = e_infos[ei as usize];
        if e_info.t_index == ti0 {
            continue;
        }
        let t = &indices[e_info.t_index as usize];
        let edge = e_info.edge as usize;
        if t[(edge + 1) % 3] as i64 == vi_coord || t[(edge + 2) % 3] as i64 == vi_coord {
            return Some(e_info.t_index);
        }
    }
    None
}

pub(super) fn reorder_edges(e_infos: &mut [EdgeInfo], v_info: &VertexInfo, ti0: u32, ti1: u32) {
    let v_info_end = (v_info.start + v_info.count - 2) as usize;
    let mut is_swaped = false;
    for ei in v_info.start as usize..v_info_end {
        if e_infos[ei].t_index == ti0 {
            e_infos.swap(ei, v_info_end);
            if is_swaped {
                return;
            }
            if e_infos[ei].t_index == ti1 {
                e_infos.swap(ei, v_info_end + 1);
                return;
            }
            is_swaped = true;
        } else if e_infos[ei].t_index == ti1 {
            e_infos.swap(ei, v_info_end + 1);
            if is_swaped {
                return;
            }
            if e_infos[ei].t_index == ti0 {
                e_infos.swap(ei, v_info_end);
                return;
            }
            is_swaped = true;
        }
    }
}

pub(super) struct Topology<'a> {
    pub t_infos: &'a [TriangleInfo],
    pub e_infos: &'a [EdgeInfo],
    pub vertices: &'a [Vec3f],
    pub indices: &'a [[u32; 3]],
}

pub(super) fn is_flipped(new_vertex: Vec3f, v_info: &VertexInfo, topology: &Topology) -> bool {
    let Topology {
        t_infos,
        e_infos,
        vertices,
        indices,
    } = topology;
    let thr_pos = 1.0_f32 - f32::EPSILON;
    let thr_neg = -thr_pos;
    let dot_thr = 0.2_f32;
    let v_info_end = v_info.start + v_info.count - 2;
    for ei in v_info.start..v_info_end {
        let e_info = e_infos[ei as usize];
        let t = indices[e_info.t_index as usize];
        let normal = t_infos[e_info.t_index as usize].n;
        let vf = vertices[t[(e_info.edge as usize + 1) % 3] as usize];
        let vs = vertices[t[(e_info.edge as usize + 2) % 3] as usize];
        let mut d1 = sub_f(vf, new_vertex);
        normalize_f(&mut d1);
        let mut d2 = sub_f(vs, new_vertex);
        normalize_f(&mut d2);
        let dot = dot_f(d1, d2);
        if dot > thr_pos || dot < thr_neg {
            return true;
        }
        let mut n = cross_f(d1, d2);
        normalize_f(&mut n);
        if dot_f(n, normal) < dot_thr {
            return true;
        }
    }
    false
}

pub(super) fn degenerate(vi: u32, v_info: &VertexInfo, topology: &Topology) -> bool {
    let v_info_end = v_info.start + v_info.count - 2;
    for ei in v_info.start..v_info_end {
        let e_info = topology.e_infos[ei as usize];
        let t = topology.indices[e_info.t_index as usize];
        if t.contains(&vi) {
            return true;
        }
    }
    false
}

pub(super) fn create_no_volume(
    vi0: u32,
    vi1: u32,
    v_info0: &VertexInfo,
    v_info1: &VertexInfo,
    topology: &Topology,
) -> bool {
    let e_infos = topology.e_infos;
    let indices = topology.indices;
    let v_info0_end = v_info0.start + v_info0.count - 2;
    let v_info1_end = v_info1.start + v_info1.count - 2;
    for ei0 in v_info0.start..v_info0_end {
        let e_info0 = e_infos[ei0 as usize];
        let t0_index = e_info0.t_index as usize;
        let t0 = indices[t0_index];
        // `QuadricEdgeCollapse.cpp` indexes `t0[3]` when a triangle repeats `vi0`; in memory
        // that is the next triangle's first index. Use it when present; at the last triangle
        // there is no stable next element, so keep the edge (no collapse).
        let next_t0_first = indices.get(t0_index + 1).map(|triangle| triangle[0]);
        let mut t0i = 0usize;
        let mut t0vi0 = t0[0];
        if t0vi0 == vi0 {
            t0i += 1;
            t0vi0 = t0[1];
        }
        t0i += 1;
        let mut t0vi1 = if t0i < 3 {
            t0[t0i]
        } else {
            let Some(next) = next_t0_first else {
                return true;
            };
            next
        };
        if t0vi1 == vi0 {
            t0i += 1;
            t0vi1 = if t0i < 3 {
                t0[t0i]
            } else {
                let Some(next) = next_t0_first else {
                    return true;
                };
                next
            };
        }
        for ei1 in v_info1.start..v_info1_end {
            let e_info1 = e_infos[ei1 as usize];
            let t1 = indices[e_info1.t_index as usize];
            let mut t1i = 0usize;
            while t1i < 3 && t1[t1i] != t0vi1 {
                t1i += 1;
            }
            if t1i >= 3 {
                continue;
            }
            t1i = (t1i + 1) % 3;
            if t1[t1i] == vi1 {
                t1i = (t1i + 1) % 3;
            }
            if t1[t1i] == t0vi0 {
                return true;
            }
        }
    }
    false
}

pub(super) fn remove_triangle(e_infos: &mut [EdgeInfo], v_info: &mut VertexInfo, ti: u32) {
    let mut ei = v_info.start as usize;
    let ei_end = ei + v_info.count as usize - 1;
    while ei != ei_end {
        if e_infos[ei].t_index == ti {
            e_infos[ei] = e_infos[ei_end];
            v_info.count -= 1;
            return;
        }
        ei += 1;
    }
    v_info.count -= 1;
}

pub(super) struct NeighborBuffers<'a> {
    pub e_infos: &'a mut [EdgeInfo],
    pub v_infos: &'a mut [VertexInfo],
    pub infos: &'a mut Vec<CopyEdgeInfo>,
    pub e_infos1: &'a mut Vec<EdgeInfo>,
}

pub(super) struct CollapseEdge {
    pub ti0: u32,
    pub ti1: u32,
    pub vi0: u32,
    pub vi1: u32,
    pub vi_top0: u32,
}

pub(super) fn change_neighbors(buffers: &mut NeighborBuffers, edge: CollapseEdge, t1: [u32; 3]) {
    let e_infos = &mut *buffers.e_infos;
    let v_infos = &mut *buffers.v_infos;
    let infos = &mut *buffers.infos;
    let e_infos1 = &mut *buffers.e_infos1;
    let CollapseEdge {
        ti0,
        ti1,
        vi0,
        vi1,
        vi_top0,
    } = edge;
    let mut vi_top1 = t1[0];
    if vi_top1 == vi0 || vi_top1 == vi1 {
        vi_top1 = t1[1];
        if vi_top1 == vi0 || vi_top1 == vi1 {
            vi_top1 = t1[2];
        }
    }

    remove_triangle(e_infos, &mut v_infos[vi_top0 as usize], ti0);
    remove_triangle(e_infos, &mut v_infos[vi_top1 as usize], ti1);

    let new_triangle_count = v_infos[vi0 as usize].count + v_infos[vi1 as usize].count - 4;
    remove_triangle(e_infos, &mut v_infos[vi0 as usize], ti0);
    remove_triangle(e_infos, &mut v_infos[vi0 as usize], ti1);

    e_infos1.clear();
    if v_infos[vi1 as usize].count > 2 {
        e_infos1.reserve((v_infos[vi1 as usize].count - 2) as usize);
    }
    let v_info_s_end = v_infos[vi1 as usize].start + v_infos[vi1 as usize].count;
    for ei in v_infos[vi1 as usize].start..v_info_s_end {
        let e_info = e_infos[ei as usize];
        if e_info.t_index == ti0 || e_info.t_index == ti1 {
            continue;
        }
        e_infos1.push(e_info);
    }
    v_infos[vi1 as usize].count = 0;

    let need = new_triangle_count.saturating_sub(v_infos[vi0 as usize].count);

    let mut act_vi = vi0 + 1;
    let mut act_start = v_infos[act_vi as usize].start;
    let mut last_end = v_infos[vi0 as usize].start + v_infos[vi0 as usize].count;
    infos.clear();
    infos.reserve(need as usize);
    let mut need_remaining = need;

    loop {
        let save = act_start.wrapping_sub(last_end);
        if save > 0 {
            if save >= need_remaining {
                break;
            }
            need_remaining -= save;
            infos.push(CopyEdgeInfo::new(
                v_infos[act_vi as usize].start,
                v_infos[act_vi as usize].count,
                need_remaining,
            ));
        } else if let Some(last) = infos.last_mut() {
            last.count += v_infos[act_vi as usize].count;
        }
        last_end = v_infos[act_vi as usize].start + v_infos[act_vi as usize].count;
        v_infos[act_vi as usize].start += need_remaining;
        act_vi += 1;
        if act_vi < v_infos.len() as u32 {
            act_start = v_infos[act_vi as usize].start;
        } else {
            act_start = e_infos.len() as u32;
        }
    }

    for i in (0..infos.len()).rev() {
        let c_info = infos[i];
        for offset in (0..c_info.count).rev() {
            let from = (c_info.start + offset) as usize;
            e_infos[(from as u32 + c_info.move_) as usize] = e_infos[from];
        }
    }

    for &e_info in e_infos1.iter() {
        let ei_f = v_infos[vi0 as usize].start + v_infos[vi0 as usize].count;
        e_infos[ei_f as usize] = e_info;
        v_infos[vi0 as usize].count += 1;
    }
}

pub(super) fn compact(
    v_infos: &[VertexInfo],
    t_infos: &[TriangleInfo],
    e_infos: &[EdgeInfo],
    vertices: &mut Vec<Vec3f>,
    indices: &mut Vec<[u32; 3]>,
) {
    let mut vi_new = 0u32;
    for (vi, v_info) in v_infos.iter().enumerate() {
        if v_info.is_deleted() {
            continue;
        }
        let e_info_end = v_info.start + v_info.count;
        for ei in v_info.start..e_info_end {
            let e_info = e_infos[ei as usize];
            indices[e_info.t_index as usize][e_info.edge as usize] = vi_new;
        }
        vertices[vi_new as usize] = vertices[vi];
        vi_new += 1;
    }
    vertices.truncate(vi_new as usize);

    let mut ti_new = 0u32;
    for (ti, t_info) in t_infos.iter().enumerate() {
        if t_info.is_deleted() {
            continue;
        }
        indices[ti_new as usize] = indices[ti];
        ti_new += 1;
    }
    indices.truncate(ti_new as usize);
}
