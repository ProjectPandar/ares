// Copyright (c) Angus Johnson 2010-2025.
// BSL-1.0. Rust seed by MatterHackers.
// Derived from clipper2-rust 2f5e9d4249bc4d624773094ff6164335d9ff6ae7.
// See ../LICENSE-Boost-1.0 and ../SOURCE.md for pinned source authority.

use super::*;

pub const NONE: u32 = u32::MAX;

/// Guarded conversion from `usize` arena length to `u32` index (`< u32::MAX`).
#[inline(always)]
pub(crate) fn idx_u32(idx: usize) -> u32 {
    assert!(
        idx < u32::MAX as usize,
        "clipper2 arena exceeded u32::MAX entries"
    );
    idx as u32
}

/// Compact 4-byte optional arena index (`u32::MAX` sentinel = `None`),
/// replacing 16-byte `Option<usize>` across `clipper2` engine nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(transparent)]
pub struct OptIdx(u32);

impl OptIdx {
    pub const NONE: Self = Self(u32::MAX);

    #[inline(always)]
    pub fn some(idx: usize) -> Self {
        Self(idx_u32(idx))
    }

    #[inline(always)]
    pub fn from_opt(idx: Option<usize>) -> Self {
        match idx {
            Some(i) => Self::some(i),
            None => Self::NONE,
        }
    }

    #[inline(always)]
    pub const fn get(self) -> Option<usize> {
        if self.0 == u32::MAX {
            None
        } else {
            Some(self.0 as usize)
        }
    }

    #[inline(always)]
    pub const fn is_some(self) -> bool {
        self.0 != u32::MAX
    }

    #[inline(always)]
    pub const fn is_none(self) -> bool {
        self.0 == u32::MAX
    }

    #[inline(always)]
    pub const fn unwrap(self) -> usize {
        assert!(self.0 != u32::MAX, "unwrap on OptIdx::NONE");
        self.0 as usize
    }

    #[inline(always)]
    pub const fn eq_idx(self, idx: usize) -> bool {
        self.0 != u32::MAX && self.0 as usize == idx
    }
}

/// Type of clipping operation
/// Direct port from clipper.engine.h line 29
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ClipType {
    #[default]
    NoClip,
    Intersection,
    Union,
    Difference,
    Xor,
}

/// Whether a path is Subject or Clip
/// Direct port from clipper.engine.h line 31
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PathType {
    Subject,
    Clip,
}

/// How an edge joins with another (for horizontal processing)
/// Direct port from clipper.engine.h line 32
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum JoinWith {
    #[default]
    NoJoin,
    Left,
    Right,
}

/// Vertex flags (bitflags)
/// Direct port from clipper.engine.h line 34
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct VertexFlags(pub(crate) u32);

impl VertexFlags {
    pub const EMPTY: VertexFlags = VertexFlags(0);
    pub const OPEN_START: VertexFlags = VertexFlags(1);
    pub const OPEN_END: VertexFlags = VertexFlags(2);
    pub const LOCAL_MAX: VertexFlags = VertexFlags(4);
    pub const LOCAL_MIN: VertexFlags = VertexFlags(8);
}

impl std::ops::BitAnd for VertexFlags {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self {
        VertexFlags(self.0 & rhs.0)
    }
}

impl std::ops::BitOr for VertexFlags {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        VertexFlags(self.0 | rhs.0)
    }
}

impl std::ops::BitAndAssign for VertexFlags {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl std::ops::BitOrAssign for VertexFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// Input polygon vertex (circular doubly-linked list via arena indices)
/// Direct port from clipper.engine.h line 48
#[derive(Debug, Clone)]
pub struct Vertex {
    pub pt: Point64,
    pub next: u32,
    pub prev: u32,
    pub flags: VertexFlags,
}

impl Vertex {
    pub fn new(pt: Point64) -> Self {
        Self {
            pt,
            next: NONE,
            prev: NONE,
            flags: VertexFlags::EMPTY,
        }
    }
}

/// Output point in the clipping result (circular doubly-linked list)
/// Direct port from clipper.engine.h line 55
#[derive(Debug, Clone)]
pub struct OutPt {
    pub pt: Point64,
    pub next: u32,
    pub prev: u32,
    pub outrec: u32,
    pub horz: OptIdx,
}

impl OutPt {
    pub fn new(pt: Point64, outrec_idx: usize) -> Self {
        Self {
            pt,
            next: NONE,
            prev: NONE,
            outrec: idx_u32(outrec_idx),
            horz: OptIdx::NONE,
        }
    }
}

/// Output polygon record
/// Direct port from clipper.engine.h line 79
#[derive(Debug, Clone)]
pub struct OutRec {
    pub idx: u32,
    pub owner: OptIdx,
    pub front_edge: OptIdx,
    pub back_edge: OptIdx,
    pub pts: OptIdx,
    pub polypath: OptIdx,
    pub recursive_split: OptIdx,
    pub is_open: bool,
    pub bounds: Rect64,
    pub path: Path64,
    pub splits: Option<Vec<u32>>,
}

impl OutRec {
    pub fn new(idx: usize) -> Self {
        Self {
            idx: idx_u32(idx),
            owner: OptIdx::NONE,
            front_edge: OptIdx::NONE,
            back_edge: OptIdx::NONE,
            pts: OptIdx::NONE,
            polypath: OptIdx::NONE,
            recursive_split: OptIdx::NONE,
            is_open: false,
            bounds: Rect64::new(0, 0, 0, 0),
            path: Path64::new(),
            splits: None,
        }
    }
}

/// Active edge in the sweep line (scanbeam-hot fields `next_in_ael..top.{x,y}`
/// packed into the first 64 bytes; cold SEL links and flags in bytes 64..112).
/// Direct port from clipper.engine.h line 104
#[repr(C)]
#[derive(Debug, Clone)]
pub struct Active {
    pub next_in_ael: OptIdx,
    pub prev_in_ael: OptIdx,
    pub curr_x: i64,
    pub dx: f64,
    pub bot: Point64,
    pub top: Point64,
    pub outrec: OptIdx,
    pub vertex_top: u32,
    pub prev_in_sel: OptIdx,
    pub next_in_sel: OptIdx,
    pub jump: OptIdx,
    pub local_min: u32,
    pub wind_dx: i32,
    pub wind_cnt: i32,
    pub wind_cnt2: i32,
    pub is_left_bound: bool,
    pub join_with: JoinWith,
    pub polytype: PathType,
    pub is_open: bool,
}

impl Active {
    pub fn new() -> Self {
        Self {
            next_in_ael: OptIdx::NONE,
            prev_in_ael: OptIdx::NONE,
            curr_x: 0,
            dx: 0.0,
            bot: Point64::new(0, 0),
            top: Point64::new(0, 0),
            outrec: OptIdx::NONE,
            vertex_top: NONE,
            prev_in_sel: OptIdx::NONE,
            next_in_sel: OptIdx::NONE,
            jump: OptIdx::NONE,
            local_min: NONE,
            wind_dx: 1,
            wind_cnt: 0,
            wind_cnt2: 0,
            is_left_bound: false,
            join_with: JoinWith::NoJoin,
            polytype: PathType::Subject,
            is_open: false,
        }
    }
}

impl Default for Active {
    fn default() -> Self {
        Self::new()
    }
}

/// Local minimum vertex where ascending and descending bounds meet
/// Direct port from clipper.engine.h line 131
#[derive(Debug, Clone)]
pub struct LocalMinima {
    pub vertex: u32,
    pub polytype: PathType,
    pub is_open: bool,
}

impl LocalMinima {
    pub fn new(vertex: usize, polytype: PathType, is_open: bool) -> Self {
        Self {
            vertex: idx_u32(vertex),
            polytype,
            is_open,
        }
    }
}

/// Intersection between two active edges
/// Direct port from clipper.engine.h line 139
#[derive(Debug, Clone)]
pub struct IntersectNode {
    pub pt: Point64,
    pub edge1: u32,
    pub edge2: u32,
}

impl IntersectNode {
    pub fn new() -> Self {
        Self {
            pt: Point64::new(0, 0),
            edge1: NONE,
            edge2: NONE,
        }
    }

    pub fn with_edges(edge1: usize, edge2: usize, pt: Point64) -> Self {
        Self {
            pt,
            edge1: idx_u32(edge1),
            edge2: idx_u32(edge2),
        }
    }
}

impl Default for IntersectNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Horizontal segment for horizontal edge processing
/// Direct port from clipper.engine.h line 148
#[derive(Debug, Clone)]
pub struct HorzSegment {
    pub left_op: OptIdx,
    pub right_op: OptIdx,
    pub left_to_right: bool,
}

impl HorzSegment {
    pub fn new() -> Self {
        Self {
            left_op: OptIdx::NONE,
            right_op: OptIdx::NONE,
            left_to_right: true,
        }
    }

    pub fn with_op(op_idx: usize) -> Self {
        Self {
            left_op: OptIdx::some(op_idx),
            right_op: OptIdx::NONE,
            left_to_right: true,
        }
    }
}

impl Default for HorzSegment {
    fn default() -> Self {
        Self::new()
    }
}
