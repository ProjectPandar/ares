// Copyright (c) Angus Johnson 2010-2025.
// BSL-1.0. Rust seed by MatterHackers.
// Derived from clipper2-rust 2f5e9d4249bc4d624773094ff6164335d9ff6ae7.
// See ../LICENSE-Boost-1.0 and ../SOURCE.md for pinned source authority.

use super::*;

impl ClipperBase {
    /// Add a trial horizontal join
    /// Direct port from clipper.engine.cpp AddTrialHorzJoin
    #[inline]
    pub fn add_trial_horz_join(&mut self, op_idx: usize) {
        let or_idx = self.outpt_arena[op_idx].outrec as usize;
        if self.outrec_list[or_idx].is_open {
            return;
        }
        let _ = idx_u32(self.horz_seg_list.len());
        self.horz_seg_list.push(HorzSegment::with_op(op_idx));
    }

    /// Push a horizontal edge onto the horz stack
    /// Direct port from clipper.engine.cpp PushHorz
    #[inline]
    pub fn push_horz(&mut self, e_idx: usize) {
        self.active_arena[e_idx].next_in_sel = self.sel;
        self.sel = OptIdx::some(e_idx);
    }

    /// Pop a horizontal edge from the horz stack
    /// Direct port from clipper.engine.cpp PopHorz
    #[inline]
    pub fn pop_horz(&mut self) -> Option<usize> {
        let e_idx = self.sel.get()?;
        self.sel = self.active_arena[e_idx].next_in_sel;
        Some(e_idx)
    }
}

impl Default for ClipperBase {
    fn default() -> Self {
        Self::new()
    }
}

impl ClipperBase {
    /// Check if an active edge is part of an open path
    #[inline]
    pub(crate) fn is_open_idx(&self, e_idx: usize) -> bool {
        self.active_arena[e_idx].is_open
    }

    /// Check if an active edge is at a local maximum
    #[inline]
    pub(crate) fn is_maxima_idx(&self, e_idx: usize) -> bool {
        is_maxima_vertex(&self.vertex_arena[self.active_arena[e_idx].vertex_top as usize])
    }

    /// Check if an active edge is horizontal
    #[inline]
    pub(crate) fn is_horizontal_idx(&self, e_idx: usize) -> bool {
        self.active_arena[e_idx].top.y == self.active_arena[e_idx].bot.y
    }

    /// Check if an active edge is the open end
    #[inline]
    pub(crate) fn is_open_end_idx(&self, e_idx: usize) -> bool {
        is_open_end_vertex(&self.vertex_arena[self.active_arena[e_idx].vertex_top as usize])
    }

    /// Get polytype for an active edge
    #[inline]
    pub(crate) fn get_poly_type_idx(&self, e_idx: usize) -> PathType {
        self.active_arena[e_idx].polytype
    }

    /// Check if two edges have same polytype
    #[inline]
    pub(crate) fn is_same_poly_type_idx(&self, e1: usize, e2: usize) -> bool {
        self.active_arena[e1].polytype == self.active_arena[e2].polytype
    }

    /// Get next vertex index for an active
    #[inline]
    pub(crate) fn next_vertex_idx(&self, e_idx: usize) -> usize {
        let v = &self.vertex_arena[self.active_arena[e_idx].vertex_top as usize];
        if self.active_arena[e_idx].wind_dx > 0 {
            v.next as usize
        } else {
            v.prev as usize
        }
    }

    /// Reset for a new execution
    /// Direct port from clipper.engine.cpp Reset (line 786)
    pub fn reset(&mut self) {
        self.sort_minima_list();
        // `minima_list` is already sorted descending by y; pushing in forward
        // order skips consecutive duplicates and populates the max-heap in O(N).
        let mut last_y = None;
        for lm in &self.minima_list {
            let y = self.vertex_arena[lm.vertex as usize].pt.y;
            if last_y != Some(y) {
                self.scanline_list.push(y);
                last_y = Some(y);
            }
        }
        self.current_locmin_idx = 0;
        self.actives = OptIdx::NONE;
        self.sel = OptIdx::NONE;
        self.succeeded = true;
    }

    /// Assign z to the out-point at ip_idx (inheriting from any matching edge
    /// vertex, else default_z), then invoke the user callback
    /// Direct port from clipper.engine.cpp line 805 (ClipperBase::SetZ)
    pub(crate) fn set_z(&mut self, e1_idx: usize, e2_idx: usize, ip_idx: usize) {
        if self.z_callback.is_none() {
            return;
        }
        let e1 = &self.active_arena[e1_idx];
        let e2 = &self.active_arena[e2_idx];
        if e1.polytype == PathType::Subject {
            let ip = &mut self.outpt_arena[ip_idx].pt;
            if *ip == e1.bot {
                ip.z = e1.bot.z;
            } else if *ip == e1.top {
                ip.z = e1.top.z;
            } else if *ip == e2.bot {
                ip.z = e2.bot.z;
            } else if *ip == e2.top {
                ip.z = e2.top.z;
            } else {
                ip.z = self.default_z;
            }
            self.z_callback.as_mut().unwrap()(&e1.bot, &e1.top, &e2.bot, &e2.top, ip);
        } else {
            let ip = &mut self.outpt_arena[ip_idx].pt;
            if *ip == e2.bot {
                ip.z = e2.bot.z;
            } else if *ip == e2.top {
                ip.z = e2.top.z;
            } else if *ip == e1.bot {
                ip.z = e1.bot.z;
            } else if *ip == e1.top {
                ip.z = e1.top.z;
            } else {
                ip.z = self.default_z;
            }
            self.z_callback.as_mut().unwrap()(&e2.bot, &e2.top, &e1.bot, &e1.top, ip);
        }
    }

    /// Clean up after execution
    pub fn clean_up(&mut self) {
        self.active_arena.clear();
        self.scanline_list.clear();
        self.intersect_nodes.clear();
        self.outpt_arena.clear();
        self.outrec_list.clear();
        self.horz_seg_list.clear();
        self.horz_join_list.clear();
        self.actives = OptIdx::NONE;
        self.sel = OptIdx::NONE;
    }

    /// Clear all input paths, arenas, callbacks, and configuration back to
    /// initial state while retaining allocated arena capacities.
    pub fn clear(&mut self) {
        self.clean_up();
        self.vertex_arena.clear();
        self.minima_list.clear();
        self.current_locmin_idx = 0;
        self.minima_list_sorted = false;
        self.has_open_paths = false;
        self.cliptype = ClipType::NoClip;
        self.fillrule = FillRule::EvenOdd;
        self.preserve_collinear = true;
        self.reverse_solution = false;
        self.succeeded = true;
        self.using_polytree = false;
        self.bot_y = 0;
        self.z_callback = None;
        self.default_z = 0;
    }

    /// Check if a closed path edge is contributing to the solution
    /// Direct port from clipper.engine.cpp IsContributingClosed (line 908)
    pub(crate) fn is_contributing_closed(&self, e_idx: usize) -> bool {
        let e = &self.active_arena[e_idx];
        match self.fillrule {
            FillRule::EvenOdd => {}
            FillRule::NonZero => {
                if e.wind_cnt.abs() != 1 {
                    return false;
                }
            }
            FillRule::Positive => {
                if e.wind_cnt != 1 {
                    return false;
                }
            }
            FillRule::Negative => {
                if e.wind_cnt != -1 {
                    return false;
                }
            }
        }

        match self.cliptype {
            ClipType::NoClip => false,
            ClipType::Intersection => match self.fillrule {
                FillRule::Positive => e.wind_cnt2 > 0,
                FillRule::Negative => e.wind_cnt2 < 0,
                _ => e.wind_cnt2 != 0,
            },
            ClipType::Union => match self.fillrule {
                FillRule::Positive => e.wind_cnt2 <= 0,
                FillRule::Negative => e.wind_cnt2 >= 0,
                _ => e.wind_cnt2 == 0,
            },
            ClipType::Difference => {
                let result = match self.fillrule {
                    FillRule::Positive => e.wind_cnt2 <= 0,
                    FillRule::Negative => e.wind_cnt2 >= 0,
                    _ => e.wind_cnt2 == 0,
                };
                if e.polytype == PathType::Subject {
                    result
                } else {
                    !result
                }
            }
            ClipType::Xor => true,
        }
    }
}
