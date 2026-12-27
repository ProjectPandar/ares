// Copyright (c) Angus Johnson 2010-2025.
// BSL-1.0. Rust seed by MatterHackers.
// Derived from clipper2-rust 2f5e9d4249bc4d624773094ff6164335d9ff6ae7.
// See ../LICENSE-Boost-1.0 and ../SOURCE.md for pinned source authority.

use super::*;

/// Exact check for `perpendic_dist_from_line_sqrd(pt, line1, line2) > thresh`
/// that avoids IEEE `f64` division outside a tight `[0.999, 1.001]` band around
/// `thresh` (`clipper.core.h:834-846`).
#[inline]
fn perpendic_dist_sqrd_gt(pt: Point64, line1: Point64, line2: Point64, thresh: f64) -> bool {
    let a = (pt.x - line1.x) as f64;
    let b = (pt.y - line1.y) as f64;
    let c = (line2.x - line1.x) as f64;
    let d = (line2.y - line1.y) as f64;
    if c == 0.0 && d == 0.0 {
        return false;
    }
    let cross = a * d - c * b;
    let num = cross * cross;
    let denom = c * c + d * d;
    if num.is_finite() && denom.is_finite() {
        if num > denom * (thresh * 1.001) {
            return true;
        }
        if num < denom * (thresh * 0.999) {
            return false;
        }
    }
    num / denom > thresh
}

impl ClipperBase {
    /// Check join left
    /// Direct port from clipper.engine.cpp CheckJoinLeft (line 2812)
    pub(crate) fn check_join_left(&mut self, e_idx: usize, pt: Point64, check_curr_x: bool) {
        let e = &self.active_arena[e_idx];
        let Some(prev_idx) = e.prev_in_ael.get() else {
            return;
        };
        if !is_hot_edge(e) || e.top.y == e.bot.y || e.is_open {
            return;
        }
        let e_top = e.top;
        let e_bot_y = e.bot.y;
        let e_curr_x = e.curr_x;
        let e_or = e.outrec;

        let prev = &self.active_arena[prev_idx];
        if !is_hot_edge(prev) || prev.top.y == prev.bot.y || prev.is_open {
            return;
        }
        let p_top = prev.top;
        let p_bot = prev.bot;
        if (pt.y < e_top.y + 2 || pt.y < p_top.y + 2) && (e_bot_y > pt.y || p_bot.y > pt.y) {
            return;
        }

        if check_curr_x {
            if perpendic_dist_sqrd_gt(pt, p_bot, p_top, 0.25) {
                return;
            }
        } else if e_curr_x != prev.curr_x {
            return;
        }

        if !is_collinear(e_top, pt, p_top) {
            return;
        }

        let e_or = e_or.unwrap();
        let p_or = prev.outrec.unwrap();

        if self.outrec_list[e_or].idx == self.outrec_list[p_or].idx {
            self.add_local_max_poly(prev_idx, e_idx, pt);
        } else if self.outrec_list[e_or].idx < self.outrec_list[p_or].idx {
            self.join_outrec_paths(e_idx, prev_idx);
        } else {
            self.join_outrec_paths(prev_idx, e_idx);
        }
        self.active_arena[prev_idx].join_with = JoinWith::Right;
        self.active_arena[e_idx].join_with = JoinWith::Left;
    }

    /// Check join right
    /// Direct port from clipper.engine.cpp CheckJoinRight (line 2840)
    pub(crate) fn check_join_right(&mut self, e_idx: usize, pt: Point64, check_curr_x: bool) {
        let e = &self.active_arena[e_idx];
        let Some(next_idx) = e.next_in_ael.get() else {
            return;
        };
        if !is_hot_edge(e) || e.top.y == e.bot.y || e.is_open {
            return;
        }
        let e_top = e.top;
        let e_bot_y = e.bot.y;
        let e_curr_x = e.curr_x;
        let e_or = e.outrec;

        let next = &self.active_arena[next_idx];
        if !is_hot_edge(next) || next.top.y == next.bot.y || next.is_open {
            return;
        }
        let n_top = next.top;
        let n_bot = next.bot;
        if (pt.y < e_top.y + 2 || pt.y < n_top.y + 2) && (e_bot_y > pt.y || n_bot.y > pt.y) {
            return;
        }

        if check_curr_x {
            if perpendic_dist_sqrd_gt(pt, n_bot, n_top, 0.35) {
                return;
            }
        } else if e_curr_x != next.curr_x {
            return;
        }

        if !is_collinear(e_top, pt, n_top) {
            return;
        }

        let e_or = e_or.unwrap();
        let n_or = next.outrec.unwrap();

        if self.outrec_list[e_or].idx == self.outrec_list[n_or].idx {
            self.add_local_max_poly(e_idx, next_idx, pt);
        } else if self.outrec_list[e_or].idx < self.outrec_list[n_or].idx {
            self.join_outrec_paths(e_idx, next_idx);
        } else {
            self.join_outrec_paths(next_idx, e_idx);
        }

        self.active_arena[e_idx].join_with = JoinWith::Right;
        self.active_arena[next_idx].join_with = JoinWith::Left;
    }
}
