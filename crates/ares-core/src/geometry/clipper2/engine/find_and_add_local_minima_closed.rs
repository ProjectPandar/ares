// Copyright (c) Angus Johnson 2010-2025.
// BSL-1.0. Rust seed by MatterHackers.
// Derived from clipper2-rust 2f5e9d4249bc4d624773094ff6164335d9ff6ae7.
// See ../LICENSE-Boost-1.0 and ../SOURCE.md for pinned source authority.

use super::*;

impl ClipperBase {
    /// Duplicate an OutPt, inserting after or before
    /// Direct port from clipper.engine.cpp DuplicateOp
    pub fn duplicate_op(&mut self, op_idx: usize, insert_after: bool) -> usize {
        let pt = self.outpt_arena[op_idx].pt;
        let outrec = self.outpt_arena[op_idx].outrec as usize;
        let new_idx = self.outpt_arena.len();
        let new_idx32 = idx_u32(new_idx);
        let mut result = OutPt::new(pt, outrec);

        if insert_after {
            let next = self.outpt_arena[op_idx].next;
            result.next = next;
            result.prev = idx_u32(op_idx);
            self.outpt_arena.push(result);
            self.outpt_arena[next as usize].prev = new_idx32;
            self.outpt_arena[op_idx].next = new_idx32;
        } else {
            let prev = self.outpt_arena[op_idx].prev;
            result.prev = prev;
            result.next = idx_u32(op_idx);
            self.outpt_arena.push(result);
            self.outpt_arena[prev as usize].next = new_idx32;
            self.outpt_arena[op_idx].prev = new_idx32;
        }

        new_idx
    }

    /// Dispose (unlink) an OutPt, return the next
    /// Direct port from clipper.engine.cpp DisposeOutPt
    pub fn dispose_out_pt(&mut self, op_idx: usize) -> usize {
        let result = self.outpt_arena[op_idx].next;
        let prev = self.outpt_arena[op_idx].prev;
        self.outpt_arena[prev as usize].next = result;
        self.outpt_arena[result as usize].prev = prev;
        result as usize
    }

    /// Dispose all OutPts in a circular list, setting outrec.pts to None
    /// Direct port from clipper.engine.cpp DisposeOutPts
    pub fn dispose_out_pts(&mut self, outrec_idx: usize) {
        let point = self.outrec_list[outrec_idx].pts.unwrap();
        let previous = self.outpt_arena[point].prev as usize;
        self.outpt_arena[previous].next = NONE;
        self.outrec_list[outrec_idx].pts = OptIdx::NONE;
    }

    /// Set the front and back edges of an OutRec
    /// Direct port from clipper.engine.cpp SetSides
    #[inline]
    pub fn set_sides(&mut self, outrec_idx: usize, start_edge: usize, end_edge: usize) {
        self.outrec_list[outrec_idx].front_edge = OptIdx::some(start_edge);
        self.outrec_list[outrec_idx].back_edge = OptIdx::some(end_edge);
    }

    /// Swap OutRecs between two active edges
    /// Direct port from clipper.engine.cpp SwapOutrecs
    pub fn swap_outrecs(&mut self, e1_idx: usize, e2_idx: usize) {
        let or1 = self.active_arena[e1_idx].outrec;
        let or2 = self.active_arena[e2_idx].outrec;

        if or1 == or2 {
            if let Some(or_idx) = or1.get() {
                let fe = self.outrec_list[or_idx].front_edge;
                let be = self.outrec_list[or_idx].back_edge;
                self.outrec_list[or_idx].front_edge = be;
                self.outrec_list[or_idx].back_edge = fe;
            }
            return;
        }

        if let Some(or1_idx) = or1.get() {
            if self.outrec_list[or1_idx].front_edge.eq_idx(e1_idx) {
                self.outrec_list[or1_idx].front_edge = OptIdx::some(e2_idx);
            } else {
                self.outrec_list[or1_idx].back_edge = OptIdx::some(e2_idx);
            }
        }

        if let Some(or2_idx) = or2.get() {
            if self.outrec_list[or2_idx].front_edge.eq_idx(e2_idx) {
                self.outrec_list[or2_idx].front_edge = OptIdx::some(e1_idx);
            } else {
                self.outrec_list[or2_idx].back_edge = OptIdx::some(e1_idx);
            }
        }

        self.active_arena[e1_idx].outrec = or2;
        self.active_arena[e2_idx].outrec = or1;
    }

    /// Check if an active edge is the front edge of its outrec
    /// Direct port from clipper.engine.cpp IsFront
    #[inline]
    pub fn is_front(&self, e_idx: usize) -> bool {
        if let Some(or_idx) = self.active_arena[e_idx].outrec.get() {
            self.outrec_list[or_idx].front_edge.eq_idx(e_idx)
        } else {
            false
        }
    }

    /// Get the previous hot edge in AEL
    /// Direct port from clipper.engine.cpp GetPrevHotEdge
    pub fn get_prev_hot_edge(&self, e_idx: usize) -> Option<usize> {
        let mut prev = self.active_arena[e_idx].prev_in_ael;
        while let Some(p_idx) = prev.get() {
            let edge = &self.active_arena[p_idx];
            if edge.is_open || !is_hot_edge(edge) {
                prev = edge.prev_in_ael;
            } else {
                return Some(p_idx);
            }
        }
        None
    }
}
