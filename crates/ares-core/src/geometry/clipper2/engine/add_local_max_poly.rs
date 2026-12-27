// Copyright (c) Angus Johnson 2010-2025.
// BSL-1.0. Rust seed by MatterHackers.
// Derived from clipper2-rust 2f5e9d4249bc4d624773094ff6164335d9ff6ae7.
// See ../LICENSE-Boost-1.0 and ../SOURCE.md for pinned source authority.

use super::*;

impl ClipperBase {
    /// Add a local maximum polygon (close a polygon)
    /// Direct port from clipper.engine.cpp AddLocalMaxPoly (line 1380)
    pub(crate) fn add_local_max_poly(
        &mut self,
        e1_idx: usize,
        e2_idx: usize,
        pt: Point64,
    ) -> Option<usize> {
        if is_joined(&self.active_arena[e1_idx]) {
            self.split(e1_idx, pt);
        }
        if is_joined(&self.active_arena[e2_idx]) {
            self.split(e2_idx, pt);
        }

        if self.is_front(e1_idx) == self.is_front(e2_idx) {
            if self.is_open_end_idx(e1_idx) {
                let or_idx = self.active_arena[e1_idx].outrec.unwrap();
                swap_front_back_sides(or_idx, &mut self.outrec_list, &self.outpt_arena);
            } else if self.is_open_end_idx(e2_idx) {
                let or_idx = self.active_arena[e2_idx].outrec.unwrap();
                swap_front_back_sides(or_idx, &mut self.outrec_list, &self.outpt_arena);
            } else {
                self.succeeded = false;
                return None;
            }
        }

        let result = self.add_out_pt(e1_idx, pt);
        let or1 = self.active_arena[e1_idx].outrec;
        let or2 = self.active_arena[e2_idx].outrec;

        if or1 == or2 {
            let or_idx = or1.unwrap();
            return self.close_local_max_outrec(e1_idx, or_idx, result);
        } else if self.is_open_idx(e1_idx) {
            if self.active_arena[e1_idx].wind_dx < 0 {
                self.join_outrec_paths(e1_idx, e2_idx);
            } else {
                self.join_outrec_paths(e2_idx, e1_idx);
            }
        } else {
            let or1_idx = or1.unwrap();
            let or2_idx = or2.unwrap();
            if self.outrec_list[or1_idx].idx < self.outrec_list[or2_idx].idx {
                self.join_outrec_paths(e1_idx, e2_idx);
            } else {
                self.join_outrec_paths(e2_idx, e1_idx);
            }
        }
        Some(result)
    }

    // clipper.engine.cpp:1433–1445, same-record AddLocalMaxPoly branch.
    fn close_local_max_outrec(
        &mut self,
        edge: usize,
        record: usize,
        point: usize,
    ) -> Option<usize> {
        self.outrec_list[record].pts = OptIdx::some(point);
        if self.using_polytree {
            match self.get_prev_hot_edge(edge) {
                None => self.outrec_list[record].owner = OptIdx::NONE,
                Some(previous) => {
                    let owner = self.active_arena[previous].outrec.unwrap();
                    set_owner(&mut self.outrec_list, record, owner);
                }
            }
        }
        uncouple_outrec(edge, &mut self.active_arena, &mut self.outrec_list);
        let result = self.outrec_list[record].pts.get();
        if let Some(owner) = self.outrec_list[record].owner.get()
            && self.outrec_list[owner].front_edge.is_none()
        {
            self.outrec_list[record].owner =
                OptIdx::from_opt(get_real_outrec(&self.outrec_list, owner));
        }
        result
    }

    /// Join two outrec paths
    /// Direct port from clipper.engine.cpp JoinOutrecPaths (line 1435)
    pub(crate) fn join_outrec_paths(&mut self, e1_idx: usize, e2_idx: usize) {
        let or1 = self.active_arena[e1_idx].outrec.unwrap();
        let or2 = self.active_arena[e2_idx].outrec.unwrap();

        let p1_st = self.outrec_list[or1].pts.unwrap();
        let p2_st = self.outrec_list[or2].pts.unwrap();
        let p1_end = self.outpt_arena[p1_st].next as usize;
        let p2_end = self.outpt_arena[p2_st].next as usize;

        if self.is_front(e1_idx) {
            self.outpt_arena[p2_end].prev = idx_u32(p1_st);
            self.outpt_arena[p1_st].next = idx_u32(p2_end);
            self.outpt_arena[p2_st].next = idx_u32(p1_end);
            self.outpt_arena[p1_end].prev = idx_u32(p2_st);
            self.outrec_list[or1].pts = OptIdx::some(p2_st);
            self.outrec_list[or1].front_edge = self.outrec_list[or2].front_edge;
            if let Some(fe) = self.outrec_list[or1].front_edge.get() {
                self.active_arena[fe].outrec = OptIdx::some(or1);
            }
        } else {
            self.outpt_arena[p1_end].prev = idx_u32(p2_st);
            self.outpt_arena[p2_st].next = idx_u32(p1_end);
            self.outpt_arena[p1_st].next = idx_u32(p2_end);
            self.outpt_arena[p2_end].prev = idx_u32(p1_st);
            self.outrec_list[or1].back_edge = self.outrec_list[or2].back_edge;
            if let Some(be) = self.outrec_list[or1].back_edge.get() {
                self.active_arena[be].outrec = OptIdx::some(or1);
            }
        }

        self.outrec_list[or2].front_edge = OptIdx::NONE;
        self.outrec_list[or2].back_edge = OptIdx::NONE;
        self.outrec_list[or2].pts = OptIdx::NONE;

        if self.is_open_end_idx(e1_idx) {
            self.outrec_list[or2].pts = self.outrec_list[or1].pts;
            self.outrec_list[or1].pts = OptIdx::NONE;
        } else {
            set_owner(&mut self.outrec_list, or2, or1);
        }

        self.active_arena[e1_idx].outrec = OptIdx::NONE;
        self.active_arena[e2_idx].outrec = OptIdx::NONE;
    }

    /// Split joined edges
    /// Direct port from clipper.engine.cpp Split (line 2796)
    pub(crate) fn split(&mut self, e_idx: usize, pt: Point64) {
        if self.active_arena[e_idx].join_with == JoinWith::Right {
            self.active_arena[e_idx].join_with = JoinWith::NoJoin;
            let next = self.active_arena[e_idx].next_in_ael.unwrap();
            self.active_arena[next].join_with = JoinWith::NoJoin;
            self.add_local_min_poly(e_idx, next, pt, true);
        } else {
            self.active_arena[e_idx].join_with = JoinWith::NoJoin;
            let prev = self.active_arena[e_idx].prev_in_ael.unwrap();
            self.active_arena[prev].join_with = JoinWith::NoJoin;
            self.add_local_min_poly(prev, e_idx, pt, true);
        }
    }

    /// Delete an active from the AEL
    /// Direct port from clipper.engine.cpp DeleteFromAEL (line 2099)
    pub(crate) fn delete_from_ael(&mut self, e_idx: usize) {
        let prev = self.active_arena[e_idx].prev_in_ael;
        let next = self.active_arena[e_idx].next_in_ael;
        if prev.is_none() && next.is_none() && !self.actives.eq_idx(e_idx) {
            return; // already deleted
        }
        if let Some(prev_idx) = prev.get() {
            self.active_arena[prev_idx].next_in_ael = next;
        } else {
            self.actives = next;
        }
        if let Some(next_idx) = next.get() {
            self.active_arena[next_idx].prev_in_ael = prev;
        }
        self.active_arena[e_idx].prev_in_ael = OptIdx::NONE;
        self.active_arena[e_idx].next_in_ael = OptIdx::NONE;
    }

    /// Swap positions of two adjacent active edges in the AEL
    /// Direct port from clipper.engine.cpp SwapPositionsInAEL (line 2482)
    pub(crate) fn swap_positions_in_ael(&mut self, e1_idx: usize, e2_idx: usize) {
        let e1_opt = OptIdx::some(e1_idx);
        let e2_opt = OptIdx::some(e2_idx);
        let next = self.active_arena[e2_idx].next_in_ael;
        if let Some(next_idx) = next.get() {
            self.active_arena[next_idx].prev_in_ael = e1_opt;
        }
        let prev = self.active_arena[e1_idx].prev_in_ael;
        if let Some(prev_idx) = prev.get() {
            self.active_arena[prev_idx].next_in_ael = e2_opt;
        }
        self.active_arena[e2_idx].prev_in_ael = prev;
        self.active_arena[e2_idx].next_in_ael = e1_opt;
        self.active_arena[e1_idx].prev_in_ael = e2_opt;
        self.active_arena[e1_idx].next_in_ael = next;
        if prev.is_none() {
            self.actives = e2_opt;
        }
    }

    /// `clipper.engine.cpp:2139–2153`: copy AEL links and update current X.
    /// Advance `curr_x` to `top_y` along the AEL and report whether any
    /// adjacent pair inverted (`curr_x < prev_x`). When monotonically
    /// non-decreasing, `merge_sel_pass` finds zero intersections.
    /// Direct port from clipper.engine.cpp AdjustCurrXAndCopyToSEL (line 2416)
    pub(crate) fn adjust_curr_x(&mut self, top_y: i64) -> (bool, OptIdx) {
        let mut e_opt = self.actives;
        let mut prev_x = i64::MIN;
        let mut has_inversion = false;
        let mut first_at_top = OptIdx::NONE;
        while let Some(e_idx) = e_opt.get() {
            let e = &mut self.active_arena[e_idx];
            let x = top_x(e, top_y);
            e.curr_x = x;
            if first_at_top.is_none() && e.top.y == top_y {
                first_at_top = OptIdx::some(e_idx);
            }
            if x < prev_x {
                has_inversion = true;
            }
            prev_x = x;
            e_opt = e.next_in_ael;
        }
        (has_inversion, first_at_top)
    }

    /// Populate SEL links from the AEL before running `merge_sel_pass`.
    pub(crate) fn copy_ael_to_sel(&mut self) {
        let mut e_opt = self.actives;
        self.sel = e_opt;
        while let Some(e_idx) = e_opt.get() {
            let e = &mut self.active_arena[e_idx];
            e.prev_in_sel = e.prev_in_ael;
            e.next_in_sel = e.next_in_ael;
            e.jump = e.next_in_sel;
            e_opt = e.next_in_ael;
        }
    }

    /// Trim horizontal edge
    /// Direct port from clipper.engine.cpp TrimHorz (line 1719)
    pub(crate) fn trim_horz(&mut self, e_idx: usize) {
        let mut was_trimmed = false;
        let nv = self.next_vertex_idx(e_idx);
        let mut pt = self.vertex_arena[nv].pt;

        while pt.y == self.active_arena[e_idx].top.y {
            if self.preserve_collinear
                && (pt.x < self.active_arena[e_idx].top.x)
                    != (self.active_arena[e_idx].bot.x < self.active_arena[e_idx].top.x)
            {
                break;
            }

            let next_v = self.next_vertex_idx(e_idx);
            self.active_arena[e_idx].vertex_top = idx_u32(next_v);
            self.active_arena[e_idx].top = pt;
            was_trimmed = true;
            if self.is_maxima_idx(e_idx) {
                break;
            }
            let nv2 = self.next_vertex_idx(e_idx);
            pt = self.vertex_arena[nv2].pt;
        }

        if was_trimmed {
            set_dx(&mut self.active_arena[e_idx]);
        }
    }

    /// Update edge into AEL (advance to next segment)
    /// Direct port from clipper.engine.cpp UpdateEdgeIntoAEL (line 1742)
    pub(crate) fn update_edge_into_ael(&mut self, e_idx: usize) {
        let next_v = self.next_vertex_idx(e_idx);
        let next_pt = self.vertex_arena[next_v].pt;
        let e = &mut self.active_arena[e_idx];
        e.bot = e.top;
        e.vertex_top = idx_u32(next_v);
        e.top = next_pt;
        e.curr_x = e.bot.x;
        set_dx(e);

        if is_joined(&self.active_arena[e_idx]) {
            let bot = self.active_arena[e_idx].bot;
            self.split(e_idx, bot);
        }

        if self.is_horizontal_idx(e_idx) {
            if !self.is_open_idx(e_idx) {
                self.trim_horz(e_idx);
            }
            return;
        }

        let top_y = self.active_arena[e_idx].top.y;
        self.insert_scanline(top_y);
        let bot = self.active_arena[e_idx].bot;
        self.check_join_left(e_idx, bot, false);
        self.check_join_right(e_idx, bot, true);
    }

    /// Find edge with matching local min
    /// Direct port from clipper.engine.cpp FindEdgeWithMatchingLocMin (line 1763)
    pub(crate) fn find_edge_with_matching_loc_min(&self, e_idx: usize) -> Option<usize> {
        let local_min = self.active_arena[e_idx].local_min;

        let mut result = self.active_arena[e_idx].next_in_ael;
        while let Some(r_idx) = result.get() {
            if self.active_arena[r_idx].local_min == local_min {
                return Some(r_idx);
            }
            if !self.is_horizontal_idx(r_idx)
                && self.active_arena[e_idx].bot != self.active_arena[r_idx].bot
            {
                break;
            }
            result = self.active_arena[r_idx].next_in_ael;
        }

        result = self.active_arena[e_idx].prev_in_ael;
        while let Some(r_idx) = result.get() {
            if self.active_arena[r_idx].local_min == local_min {
                return Some(r_idx);
            }
            if !self.is_horizontal_idx(r_idx)
                && self.active_arena[e_idx].bot != self.active_arena[r_idx].bot
            {
                return None;
            }
            result = self.active_arena[r_idx].prev_in_ael;
        }
        result.get()
    }
}
