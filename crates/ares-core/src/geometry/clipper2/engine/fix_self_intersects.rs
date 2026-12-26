// Copyright (c) Angus Johnson 2010-2025.
// BSL-1.0. Rust seed by MatterHackers.
// Derived from clipper2-rust 2f5e9d4249bc4d624773094ff6164335d9ff6ae7.
// See ../LICENSE-Boost-1.0 and ../SOURCE.md for pinned source authority.

use super::*;

// The three control-flow exits of clipper.engine.cpp:1672–1706.
enum SelfIntersectionStep {
    Next(usize),
    Restart(usize),
    Finish,
}

impl ClipperBase {
    pub(crate) fn fix_self_intersects(&mut self, record: usize) {
        let mut current = self.outrec_list[record].pts.unwrap();
        let next = self.outpt_arena[current].next as usize;
        if self.outpt_arena[current].prev == self.outpt_arena[next].next {
            return;
        }
        loop {
            match self.self_intersection_step(record, current) {
                SelfIntersectionStep::Next(next) => current = next,
                SelfIntersectionStep::Restart(next) => {
                    current = next;
                    continue;
                }
                SelfIntersectionStep::Finish => break,
            }
            if self.outrec_list[record].pts.eq_idx(current) {
                break;
            }
        }
    }

    fn self_intersection_step(&mut self, record: usize, current: usize) -> SelfIntersectionStep {
        let previous = self.outpt_arena[current].prev as usize;
        let next = self.outpt_arena[current].next as usize;
        let next_next = self.outpt_arena[next].next as usize;
        if !segments_intersect(
            self.outpt_arena[previous].pt,
            self.outpt_arena[current].pt,
            self.outpt_arena[next].pt,
            self.outpt_arena[next_next].pt,
            false,
        ) {
            return SelfIntersectionStep::Next(next);
        }
        let third = self.outpt_arena[next_next].next as usize;
        if segments_intersect(
            self.outpt_arena[previous].pt,
            self.outpt_arena[current].pt,
            self.outpt_arena[next_next].pt,
            self.outpt_arena[third].pt,
            false,
        ) {
            let duplicate = self.duplicate_op(current, false);
            let dup_next = self.outpt_arena[duplicate].next as usize;
            let next_next = self.outpt_arena[dup_next].next as usize;
            let third = self.outpt_arena[next_next].next as usize;
            self.outpt_arena[duplicate].pt = self.outpt_arena[third].pt;
            return SelfIntersectionStep::Next(dup_next);
        }
        if self.outrec_list[record].pts.eq_idx(current) || self.outrec_list[record].pts.eq_idx(next)
        {
            let start = self.outrec_list[record].pts.unwrap();
            let prev = self.outpt_arena[start].prev as usize;
            self.outrec_list[record].pts = OptIdx::some(prev);
        }
        self.do_split_op(record, current);
        let Some(restart) = self.outrec_list[record].pts.get() else {
            return SelfIntersectionStep::Finish;
        };
        let restart_next = self.outpt_arena[restart].next as usize;
        if self.outpt_arena[restart].prev == self.outpt_arena[restart_next].next {
            return SelfIntersectionStep::Finish;
        }
        SelfIntersectionStep::Restart(restart)
    }

    /// Do split operation on self-intersecting polygon
    /// Direct port from clipper.engine.cpp DoSplitOp (line 1562)
    pub(crate) fn do_split_op(&mut self, outrec_idx: usize, split_op: usize) {
        let prev_op = self.outpt_arena[split_op].prev as usize;
        let next_op = self.outpt_arena[split_op].next as usize;
        let next_next_op = self.outpt_arena[next_op].next as usize;
        self.outrec_list[outrec_idx].pts = OptIdx::some(prev_op);

        let mut ip = self.outpt_arena[prev_op].pt;
        get_line_intersect_pt(
            self.outpt_arena[prev_op].pt,
            self.outpt_arena[split_op].pt,
            self.outpt_arena[next_op].pt,
            self.outpt_arena[next_next_op].pt,
            &mut ip,
        );

        if let Some(z_cb) = &mut self.z_callback {
            let oa = &self.outpt_arena;
            let split_next = oa[split_op].next as usize;
            z_cb(
                &oa[prev_op].pt,
                &oa[split_op].pt,
                &oa[split_next].pt,
                &oa[next_next_op].pt,
                &mut ip,
            );
        }

        let area1 = area_outpt(self.outrec_list[outrec_idx].pts.unwrap(), &self.outpt_arena);
        let abs_area1 = area1.abs();
        if abs_area1 < 2.0 {
            self.dispose_out_pts(outrec_idx);
            return;
        }

        let area2 = area_triangle(
            ip,
            self.outpt_arena[split_op].pt,
            self.outpt_arena[next_op].pt,
        );
        let abs_area2 = area2.abs();

        // De-link split_op and next_op, inserting intersection point
        if ip == self.outpt_arena[prev_op].pt || ip == self.outpt_arena[next_next_op].pt {
            self.outpt_arena[next_next_op].prev = idx_u32(prev_op);
            self.outpt_arena[prev_op].next = idx_u32(next_next_op);
        } else {
            let new_op2 = self.new_out_pt(ip, self.outpt_arena[prev_op].outrec as usize);
            let new_op2_u32 = idx_u32(new_op2);
            self.outpt_arena[new_op2].prev = idx_u32(prev_op);
            self.outpt_arena[new_op2].next = idx_u32(next_next_op);
            self.outpt_arena[next_next_op].prev = new_op2_u32;
            self.outpt_arena[prev_op].next = new_op2_u32;
        }

        if abs_area2 >= 1.0 && (abs_area2 > abs_area1 || (area2 > 0.0) == (area1 > 0.0)) {
            let new_or = self.new_out_rec();
            let new_or_u32 = idx_u32(new_or);
            self.outrec_list[new_or].owner = self.outrec_list[outrec_idx].owner;

            self.outpt_arena[split_op].outrec = new_or_u32;
            self.outpt_arena[next_op].outrec = new_or_u32;

            let new_op = self.new_out_pt(ip, new_or);
            let new_op_u32 = idx_u32(new_op);
            self.outpt_arena[new_op].prev = idx_u32(next_op);
            self.outpt_arena[new_op].next = idx_u32(split_op);
            self.outrec_list[new_or].pts = OptIdx::some(new_op);
            self.outpt_arena[split_op].prev = new_op_u32;
            self.outpt_arena[next_op].next = new_op_u32;

            if self.using_polytree {
                self.register_split_owner(outrec_idx, new_or, prev_op, new_op);
            }
        }
    }

    /// Check bounds of an outrec
    /// Direct port from clipper.engine.cpp CheckBounds (line 2929)
    pub fn check_bounds(&mut self, outrec_idx: usize) -> bool {
        if self.outrec_list[outrec_idx].pts.is_none() {
            return false;
        }
        if !self.outrec_list[outrec_idx].bounds.is_empty() {
            return true;
        }
        self.clean_collinear(outrec_idx);
        if self.outrec_list[outrec_idx].pts.is_none() {
            return false;
        }

        let op_start = self.outrec_list[outrec_idx].pts.unwrap();
        let path =
            build_path64_from_outpt(op_start, self.reverse_solution, false, &self.outpt_arena);
        match path {
            None => {
                self.outrec_list[outrec_idx].path = Path64::new();
                false
            }
            Some(p) => {
                self.outrec_list[outrec_idx].bounds = get_bounds(&p);
                self.outrec_list[outrec_idx].path = p;
                true
            }
        }
    }

    /// `clipper.engine.cpp:2967–2994`: inspect the live split vector by index.
    pub(crate) fn check_split_owner(&mut self, outrec_idx: usize, splits_owner: usize) -> bool {
        let mut index = 0;
        while index
            < self.outrec_list[splits_owner]
                .splits
                .as_ref()
                .unwrap()
                .len()
        {
            let split_idx = self.outrec_list[splits_owner].splits.as_ref().unwrap()[index] as usize;
            index += 1;
            if self.outrec_list[split_idx].pts.is_none()
                && self.outrec_list[split_idx].splits.is_some()
                && self.check_split_owner(outrec_idx, split_idx)
            {
                return true;
            }
            let real_split = get_real_outrec(&self.outrec_list, split_idx);
            let split = match real_split {
                Some(s) if s != outrec_idx => s,
                _ => continue,
            };

            if self.outrec_list[split].recursive_split.eq_idx(outrec_idx) {
                continue;
            }
            self.outrec_list[split].recursive_split = OptIdx::some(outrec_idx);

            if self.outrec_list[split].splits.is_some() && self.check_split_owner(outrec_idx, split)
            {
                return true;
            }

            if !self.check_bounds(split) {
                continue;
            }
            let or_bounds = self.outrec_list[outrec_idx].bounds;
            if !self.outrec_list[split].bounds.contains_rect(&or_bounds) {
                continue;
            }

            let or_pts = self.outrec_list[outrec_idx].pts.unwrap();
            let split_pts = self.outrec_list[split].pts.unwrap();
            if !path2_contains_path1_outpt(or_pts, split_pts, &self.outpt_arena) {
                continue;
            }

            if !is_valid_owner(&self.outrec_list, outrec_idx, split) {
                self.outrec_list[split].owner = self.outrec_list[outrec_idx].owner;
            }

            self.outrec_list[outrec_idx].owner = OptIdx::some(split);
            return true;
        }
        false
    }

    /// Recursively check and set owners for polytree building
    /// Direct port from clipper.engine.cpp RecursiveCheckOwners (line 2967)
    pub fn recursive_check_owners(&mut self, outrec_idx: usize, polytree: &mut PolyTree64) {
        if self.outrec_list[outrec_idx].polypath.is_some()
            || self.outrec_list[outrec_idx].bounds.is_empty()
        {
            return;
        }

        while let Some(owner) = self.outrec_list[outrec_idx].owner.get() {
            if self.outrec_list[owner].splits.is_some() && self.check_split_owner(outrec_idx, owner)
            {
                break;
            }
            if self.outrec_list[owner].pts.is_some()
                && self.check_bounds(owner)
                && self.outrec_list[owner]
                    .bounds
                    .contains_rect(&self.outrec_list[outrec_idx].bounds)
                && path2_contains_path1_outpt(
                    self.outrec_list[outrec_idx].pts.unwrap(),
                    self.outrec_list[owner].pts.unwrap(),
                    &self.outpt_arena,
                )
            {
                break;
            }
            self.outrec_list[outrec_idx].owner = self.outrec_list[owner].owner;
        }

        let parent = if let Some(owner) = self.outrec_list[outrec_idx].owner.get() {
            if self.outrec_list[owner].polypath.is_none() {
                self.recursive_check_owners(owner, polytree);
            }
            let owner = self.outrec_list[outrec_idx].owner.unwrap();
            self.outrec_list[owner].polypath.unwrap()
        } else {
            0
        };
        let path = std::mem::take(&mut self.outrec_list[outrec_idx].path);
        let child = polytree.add_child(parent, path);
        self.outrec_list[outrec_idx].polypath = OptIdx::some(child);
    }

    // clipper.engine.cpp:DoSplitOp, polytree split registration. Preserve an
    // allocated-but-cleared list; do not clone its live membership.
    fn register_split_owner(
        &mut self,
        record: usize,
        split: usize,
        previous_point: usize,
        split_point: usize,
    ) {
        if path2_contains_path1_outpt(previous_point, split_point, &self.outpt_arena) {
            self.outrec_list[split].splits = Some(vec![idx_u32(record)]);
        } else {
            self.outrec_list[record]
                .splits
                .get_or_insert_with(Vec::new)
                .push(idx_u32(split));
        }
    }
}
