//! `QuadricEdgeCollapse::init` (`QuadricEdgeCollapse.cpp:420-525`).

use super::math::Error;
use super::math::{SymMat, Vec3f, calculate_error_triangle, create_normal, create_quadric};
use super::types::{
    EdgeInfo, EdgeInfos, Errors, TriangleInfo, TriangleInfos, VertexInfo, VertexInfos,
};

pub(super) const MAX_TRIANGLE_COUNT_FOR_ONE_VERTEX: usize = 50;
pub(super) const STATUS_INIT_SIZE: i32 = 10;
const STATUS_NORMAL_SIZE: usize = 25;
const STATUS_SUM_QUADRIC: usize = 25;
const STATUS_SET_OFFSETS: usize = 10;
const STATUS_CALC_ERRORS: usize = 30;
const STATUS_CREATE_REFS: usize = 10;

pub(super) fn init<E>(
    vertices: &[Vec3f],
    indices: &[[u32; 3]],
    throw_on_cancel: &mut impl FnMut() -> Result<(), E>,
    status_fn: &mut impl FnMut(i32),
) -> Result<(TriangleInfos, VertexInfos, EdgeInfos, Errors), E> {
    let mut status_offset = 0i32;
    let triangle_count = indices.len();
    let vertex_count = vertices.len();
    let mut t_infos = vec![TriangleInfo::default(); triangle_count];
    let mut v_infos = vec![VertexInfo::default(); vertex_count];
    {
        let mut triangle_quadrics = vec![SymMat::default(); triangle_count];
        for i in 0..triangle_count {
            let t = indices[i];
            let normal = create_normal(t, vertices);
            t_infos[i].n = [normal[0] as f32, normal[1] as f32, normal[2] as f32];
            triangle_quadrics[i] = create_quadric(t, normal, vertices);
            if i % 1_000_000 == 0 {
                throw_on_cancel()?;
                status_fn(status_offset + (i * STATUS_NORMAL_SIZE / triangle_count) as i32);
            }
        }
        status_offset += STATUS_NORMAL_SIZE as i32;

        for i in 0..triangle_count {
            let t = indices[i];
            let q = &triangle_quadrics[i];
            for e in 0..3 {
                let v_info = &mut v_infos[t[e] as usize];
                v_info.q.add_assign(q);
                v_info.count += 1;
            }
            if i % 1_000_000 == 0 {
                throw_on_cancel()?;
                status_fn(status_offset + (i * STATUS_SUM_QUADRIC / triangle_count) as i32);
            }
        }
        status_offset += STATUS_SUM_QUADRIC as i32;
    }

    let mut triangle_start = 0u32;
    for v_info in &mut v_infos {
        v_info.start = triangle_start;
        triangle_start += v_info.count;
        v_info.count = 0;
    }

    status_offset += STATUS_SET_OFFSETS as i32;
    throw_on_cancel()?;
    status_fn(status_offset);

    let mut errors = vec![Error::default(); triangle_count];
    for i in 0..triangle_count {
        let t = indices[i];
        let min_index = &mut t_infos[i].min_index;
        errors[i] = calculate_error_triangle(i as u32, t, vertices, &v_infos, min_index);
        if i % 1_000_000 == 0 {
            throw_on_cancel()?;
            status_fn(status_offset + (i * STATUS_CALC_ERRORS / triangle_count) as i32);
        }
        if i % 1_000_000 == 0 {
            throw_on_cancel()?;
        }
    }
    status_offset += STATUS_CALC_ERRORS as i32;

    let mut e_infos = vec![EdgeInfo::default(); triangle_count * 3];
    for i in 0..triangle_count {
        let t = indices[i];
        for j in 0..3 {
            let v_info = &mut v_infos[t[j] as usize];
            let ei = (v_info.start + v_info.count) as usize;
            let e_info = &mut e_infos[ei];
            e_info.t_index = i as u32;
            e_info.edge = j as u8;
            v_info.count += 1;
        }
        if i % 1_000_000 == 0 {
            throw_on_cancel()?;
            status_fn(status_offset + (i * STATUS_CREATE_REFS / triangle_count) as i32);
        }
    }

    throw_on_cancel()?;
    status_fn(100);
    Ok((t_infos, v_infos, e_infos, errors))
}
