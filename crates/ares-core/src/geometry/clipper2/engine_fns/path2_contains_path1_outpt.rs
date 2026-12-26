// Copyright (c) Angus Johnson 2010-2025.
// BSL-1.0. Rust seed by MatterHackers.
// Derived from clipper2-rust 2f5e9d4249bc4d624773094ff6164335d9ff6ae7.
// See ../LICENSE-Boost-1.0 and ../SOURCE.md for pinned source authority.

use super::*;

/// Check if path1 (as OutPt list) is contained within path2 (as OutPt list)
/// Direct port from clipper.engine.cpp Path2ContainsPath1 (line 576)
pub fn path2_contains_path1_outpt(
    op1_start: usize,
    op2_start: usize,
    outpt_arena: &[OutPt],
) -> bool {
    let mut pip = PointInPolygonResult::On;
    let mut op = op1_start;
    loop {
        match point_in_op_polygon(outpt_arena[op].pt, op2_start, outpt_arena) {
            PointInPolygonResult::Outside => {
                if pip == PointInPolygonResult::Outside {
                    return false;
                }
                pip = PointInPolygonResult::Outside;
            }
            PointInPolygonResult::Inside => {
                if pip == PointInPolygonResult::Inside {
                    return true;
                }
                pip = PointInPolygonResult::Inside;
            }
            _ => {}
        }
        op = outpt_arena[op].next as usize;
        if op == op1_start {
            break;
        }
    }
    let clean1 = get_clean_path(op1_start, outpt_arena);
    let clean2 = get_clean_path(op2_start, outpt_arena);
    path2_contains_path1(&clean1, &clean2)
}

/// Check if path1 is contained within path2 using Path64 vectors
/// Direct port from clipper.h line 717 - template Path2ContainsPath1<T>
/// precondition: paths must not intersect, except for transient micro intersections
pub fn path2_contains_path1(path1: &Path64, path2: &Path64) -> bool {
    let mut pip = PointInPolygonResult::On;
    for pt in path1 {
        match point_in_polygon(*pt, path2) {
            PointInPolygonResult::Outside => {
                if pip == PointInPolygonResult::Outside {
                    return false;
                }
                pip = PointInPolygonResult::Outside;
            }
            PointInPolygonResult::Inside => {
                if pip == PointInPolygonResult::Inside {
                    return true;
                }
                pip = PointInPolygonResult::Inside;
            }
            _ => {}
        }
    }
    if pip != PointInPolygonResult::Inside {
        return false;
    }
    let mp1 = get_bounds_path(path1).mid_point();
    point_in_polygon(mp1, path2) == PointInPolygonResult::Inside
}

/// `clipper.engine.cpp:2917–2954`: preserve the original walk and output admission.
pub fn build_path64_from_outpt(
    op_start: usize,
    reverse: bool,
    is_open: bool,
    outpt_arena: &[OutPt],
) -> Option<Path64> {
    let next = outpt_arena[op_start].next as usize;
    if next == op_start || (!is_open && next == outpt_arena[op_start].prev as usize) {
        return None;
    }
    let start = if reverse { op_start } else { next };
    let mut last = outpt_arena[start].pt;
    let mut current = if reverse {
        outpt_arena[start].prev as usize
    } else {
        outpt_arena[start].next as usize
    };
    let mut path = vec![last];
    while current != start {
        if outpt_arena[current].pt != last {
            last = outpt_arena[current].pt;
            path.push(last);
        }
        current = if reverse {
            outpt_arena[current].prev as usize
        } else {
            outpt_arena[current].next as usize
        };
    }
    if !is_open && path.len() == 3 && is_very_small_triangle(current, outpt_arena) {
        None
    } else {
        Some(path)
    }
}

/// Get the last output point for a hot edge
/// Direct port from clipper.engine.cpp GetLastOp (line 2496)
#[inline]
pub fn get_last_op(
    hot_edge_idx: usize,
    active_arena: &[Active],
    outrec_list: &[OutRec],
    outpt_arena: &[OutPt],
) -> Option<usize> {
    if let Some(or_idx) = active_arena[hot_edge_idx].outrec.get() {
        let result = outrec_list[or_idx].pts.get()?;
        if !outrec_list[or_idx].front_edge.eq_idx(hot_edge_idx) {
            Some(outpt_arena[result].next as usize)
        } else {
            Some(result)
        }
    } else {
        None
    }
}

/// Fix all OutPt outrec references in an OutRec
/// Direct port from clipper.engine.cpp FixOutRecPts (line 2158)
pub fn fix_outrec_pts(outrec_idx: usize, outrec_list: &[OutRec], outpt_arena: &mut [OutPt]) {
    if let Some(pts) = outrec_list[outrec_idx].pts.get() {
        let outrec_u32 = idx_u32(outrec_idx);
        let mut op = pts;
        loop {
            outpt_arena[op].outrec = outrec_u32;
            op = outpt_arena[op].next as usize;
            if op == pts {
                break;
            }
        }
    }
}

/// `clipper.engine.cpp:2294–2303`: exclude self and retain the cleared source list.
pub fn move_splits(outrec_list: &mut [OutRec], from_or: usize, to_or: usize) {
    let to_or_u32 = idx_u32(to_or);
    let mut from_splits = outrec_list[from_or].splits.take().unwrap();
    let to_splits = outrec_list[to_or].splits.get_or_insert_with(Vec::new);
    to_splits.extend(
        from_splits
            .iter()
            .copied()
            .filter(|&split| split != to_or_u32),
    );
    from_splits.clear();
    outrec_list[from_or].splits = Some(from_splits);
}

/// Uncouple an OutRec from its edges
/// Direct port from clipper.engine.cpp UncoupleOutRec (line 425)
pub fn uncouple_outrec(e_idx: usize, active_arena: &mut [Active], outrec_list: &mut [OutRec]) {
    if let Some(or_idx) = active_arena[e_idx].outrec.get() {
        if let Some(fe) = outrec_list[or_idx].front_edge.get() {
            active_arena[fe].outrec = OptIdx::NONE;
        }
        if let Some(be) = outrec_list[or_idx].back_edge.get() {
            active_arena[be].outrec = OptIdx::NONE;
        }
        outrec_list[or_idx].front_edge = OptIdx::NONE;
        outrec_list[or_idx].back_edge = OptIdx::NONE;
    }
}

/// Extract an active from the SEL (sorted edge list)
/// Direct port from clipper.engine.cpp ExtractFromSEL
pub fn extract_from_sel(e_idx: usize, active_arena: &mut [Active]) -> OptIdx {
    let next = active_arena[e_idx].next_in_sel;
    let prev = active_arena[e_idx].prev_in_sel;
    if let Some(next_idx) = next.get() {
        active_arena[next_idx].prev_in_sel = prev;
    }
    if let Some(prev_idx) = prev.get() {
        active_arena[prev_idx].next_in_sel = next;
    }
    active_arena[e_idx].prev_in_sel = OptIdx::NONE;
    active_arena[e_idx].next_in_sel = OptIdx::NONE;
    next
}

/// Insert tmp before left in SEL
/// Direct port from clipper.engine.cpp Insert1Before2InSEL
pub fn insert1_before2_in_sel(tmp_idx: usize, left_idx: usize, active_arena: &mut [Active]) {
    let tmp_opt = OptIdx::some(tmp_idx);
    let prev = active_arena[left_idx].prev_in_sel;
    active_arena[tmp_idx].prev_in_sel = prev;
    if let Some(prev_idx) = prev.get() {
        active_arena[prev_idx].next_in_sel = tmp_opt;
    }
    active_arena[tmp_idx].next_in_sel = OptIdx::some(left_idx);
    active_arena[left_idx].prev_in_sel = tmp_opt;
}
