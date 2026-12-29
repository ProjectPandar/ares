//! Function-for-function port of `Slic3r::its_quadric_edge_collapse`
//! (`QuadricEdgeCollapse.cpp`, v2.5.5 `3c88cf76`).

mod init;
mod math;
mod neighbors;
mod queue;
mod types;

use init::{MAX_TRIANGLE_COUNT_FOR_ONE_VERTEX, STATUS_INIT_SIZE, init};
use math::{calculate_3errors, calculate_error_triangle, calculate_vertex, create_normal};
use neighbors::{
    change_neighbors, compact, create_no_volume, degenerate, find_triangle_index1, is_flipped,
    reorder_edges,
};
use queue::SkipHeap;
use types::{CopyEdgeInfo, EdgeInfo};

const CHECK_CANCEL_PERIOD: u32 = 16;

/// A mutable indexed triangle mesh: f32 vertices and u32 triangle indices.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IndexedTriangleSet {
    pub vertices: Vec<[f32; 3]>,
    pub indices: Vec<[u32; 3]>,
}

/// Simplify by quadric edge collapse. Output mesh, last collapsed error,
/// progress values and cancellation follow the original function.
pub fn its_quadric_edge_collapse<E>(
    its: &mut IndexedTriangleSet,
    triangle_count: u32,
    max_error: Option<&mut f32>,
    mut throw_on_cancel: impl FnMut() -> Result<(), E>,
    mut status_fn: impl FnMut(i32),
) -> Result<(), E> {
    let index_count = its.indices.len();
    if (triangle_count as usize) >= index_count {
        return Ok(());
    }
    let maximal_error = max_error.as_deref().copied().unwrap_or(f32::MAX);
    if maximal_error <= 0.0 {
        return Ok(());
    }
    let init_result = {
        let mut init_status_fn = |percent: i32| {
            let n_percent = (percent * STATUS_INIT_SIZE) as f32 / 100.0_f32;
            status_fn(n_percent.round() as i32);
        };
        init(
            &its.vertices,
            &its.indices,
            &mut throw_on_cancel,
            &mut init_status_fn,
        )
    };
    let (mut t_infos, mut v_infos, mut e_infos, errors) = init_result?;
    throw_on_cancel()?;
    status_fn(STATUS_INIT_SIZE);

    let mut ti_2_mpqi = vec![0usize; index_count];
    let mut mpq = SkipHeap::new(index_count);
    for error in errors {
        mpq.push(error, &mut ti_2_mpqi);
    }

    let mut ceis: Vec<CopyEdgeInfo> = Vec::with_capacity(MAX_TRIANGLE_COUNT_FOR_ONE_VERTEX);
    let mut e_infos_swap: Vec<EdgeInfo> = Vec::with_capacity(MAX_TRIANGLE_COUNT_FOR_ONE_VERTEX);
    let mut changed_triangle_indices: Vec<u32> =
        Vec::with_capacity(2 * MAX_TRIANGLE_COUNT_FOR_ONE_VERTEX);

    let mut actual_triangle_count = index_count as u32;
    let count_triangle_to_reduce = actual_triangle_count - triangle_count;
    let status_mod = std::cmp::max(
        16,
        count_triangle_to_reduce / (100 - STATUS_INIT_SIZE) as u32,
    );

    let mut iteration_number = 0u32;
    let mut last_collapsed_error = 0.0f32;
    while actual_triangle_count > triangle_count && !mpq.empty() {
        iteration_number += 1;
        if iteration_number % status_mod == 0 {
            let reduced = f64::from(actual_triangle_count - triangle_count)
                / f64::from(count_triangle_to_reduce);
            let status =
                f64::from(STATUS_INIT_SIZE) + f64::from(100 - STATUS_INIT_SIZE) * (1.0 - reduced);
            status_fn(status.round() as i32);
        }
        if iteration_number % CHECK_CANCEL_PERIOD == 0 {
            throw_on_cancel()?;
        }

        let mut e = mpq.top();
        if e.value >= maximal_error {
            break;
        }
        mpq.pop(&mut ti_2_mpqi);
        let ti0 = e.triangle_index;
        if t_infos[ti0 as usize].is_deleted() {
            continue;
        }
        let min_index = t_infos[ti0 as usize].min_index as usize;
        let t0 = its.indices[ti0 as usize];
        let mut vi0 = t0[min_index];
        let mut vi1 = t0[(min_index + 1) % 3];
        if vi0 > vi1 {
            std::mem::swap(&mut vi0, &mut vi1);
        }
        let mut q = v_infos[vi0 as usize].q;
        q.add_assign(&v_infos[vi1 as usize].q);
        let new_vertex0 = calculate_vertex(vi0, vi1, &q, &its.vertices);
        let mut ti1 = u32::MAX;
        let ti1_opt = if v_infos[vi0 as usize].count < v_infos[vi1 as usize].count {
            find_triangle_index1(vi1, &v_infos[vi0 as usize], ti0, &e_infos, &its.indices)
        } else {
            find_triangle_index1(vi0, &v_infos[vi1 as usize], ti0, &e_infos, &its.indices)
        };
        let valid = if let Some(ti1_value) = ti1_opt {
            ti1 = ti1_value;
            reorder_edges(&mut e_infos, &v_infos[vi0 as usize], ti0, ti1);
            reorder_edges(&mut e_infos, &v_infos[vi1 as usize], ti0, ti1);
            !(degenerate(vi0, &v_infos[vi1 as usize], &e_infos, &its.indices)
                || degenerate(vi1, &v_infos[vi0 as usize], &e_infos, &its.indices)
                || create_no_volume(
                    vi0,
                    vi1,
                    &v_infos[vi0 as usize],
                    &v_infos[vi1 as usize],
                    &e_infos,
                    &its.indices,
                )
                || is_flipped(
                    new_vertex0,
                    &v_infos[vi0 as usize],
                    &t_infos,
                    &e_infos,
                    &its.vertices,
                    &its.indices,
                )
                || is_flipped(
                    new_vertex0,
                    &v_infos[vi1 as usize],
                    &t_infos,
                    &e_infos,
                    &its.vertices,
                    &its.indices,
                ))
        } else {
            false
        };
        if !valid {
            let errors = calculate_3errors(t0, &its.vertices, &v_infos);
            let ord = if errors[0] < errors[1] {
                if errors[0] < errors[2] {
                    if errors[1] < errors[2] {
                        [0, 1, 2]
                    } else {
                        [0, 2, 1]
                    }
                } else {
                    [2, 0, 1]
                }
            } else if errors[1] < errors[2] {
                if errors[0] < errors[2] {
                    [1, 0, 2]
                } else {
                    [1, 2, 0]
                }
            } else {
                [2, 1, 0]
            };
            let min_index = t_infos[ti0 as usize].min_index as usize;
            if min_index == ord[0] {
                t_infos[ti0 as usize].min_index = ord[1] as u8;
                e.value = errors[ord[1]] as f32;
            } else if min_index == ord[1] {
                t_infos[ti0 as usize].min_index = ord[2] as u8;
                e.value = errors[ord[2]] as f32;
            } else {
                t_infos[ti0 as usize].min_index = 3;
                e.value = maximal_error;
            }
            mpq.push(e, &mut ti_2_mpqi);
            continue;
        }

        last_collapsed_error = e.value;
        changed_triangle_indices.clear();
        changed_triangle_indices.reserve(
            (v_infos[vi0 as usize].count + v_infos[vi1 as usize].count).saturating_sub(4) as usize,
        );

        let v_info0_end = v_infos[vi0 as usize].start + v_infos[vi0 as usize].count - 2;
        for di in v_infos[vi0 as usize].start..v_info0_end {
            let ti = e_infos[di as usize].t_index;
            changed_triangle_indices.push(ti);
        }

        let v_info1_end = v_infos[vi1 as usize].start + v_infos[vi1 as usize].count - 2;
        for di in v_infos[vi1 as usize].start..v_info1_end {
            let e_info = e_infos[di as usize];
            let ti = e_info.t_index;
            its.indices[ti as usize][e_info.edge as usize] = vi0;
            changed_triangle_indices.push(ti);
        }
        v_infos[vi0 as usize].q = q;

        let vi_top0 = t0[(min_index + 2) % 3];
        let t1 = its.indices[ti1 as usize];
        change_neighbors(
            &mut e_infos,
            &mut v_infos,
            ti0,
            ti1,
            vi0,
            vi1,
            vi_top0,
            t1,
            &mut ceis,
            &mut e_infos_swap,
        );

        its.vertices[vi0 as usize] = new_vertex0;

        mpq.remove(ti_2_mpqi[ti1 as usize], &mut ti_2_mpqi);
        for &ti in &changed_triangle_indices {
            let priority_queue_index = ti_2_mpqi[ti as usize];
            let normal = create_normal(its.indices[ti as usize], &its.vertices);
            t_infos[ti as usize].n = [normal[0] as f32, normal[1] as f32, normal[2] as f32];
            let mut min_index = t_infos[ti as usize].min_index;
            let error = calculate_error_triangle(
                ti,
                its.indices[ti as usize],
                &its.vertices,
                &v_infos,
                &mut min_index,
            );
            t_infos[ti as usize].min_index = min_index;
            mpq.set(priority_queue_index, error);
            mpq.update(priority_queue_index, &mut ti_2_mpqi);
        }

        t_infos[ti0 as usize].set_deleted();
        t_infos[ti1 as usize].set_deleted();
        actual_triangle_count -= 2;
    }

    compact(
        &v_infos,
        &t_infos,
        &e_infos,
        &mut its.vertices,
        &mut its.indices,
    );
    if let Some(max_error) = max_error {
        *max_error = last_collapsed_error;
    }
    Ok(())
}
