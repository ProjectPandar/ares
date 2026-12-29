//! State structures of `QuadricEdgeCollapse.cpp`.

use super::math::{Error, SymMat, Vec3f};

pub(super) type TriangleInfos = Vec<TriangleInfo>;
pub(super) type VertexInfos = Vec<VertexInfo>;
pub(super) type EdgeInfos = Vec<EdgeInfo>;
pub(super) type Errors = Vec<Error>;

#[derive(Clone, Copy, Default)]
pub(super) struct TriangleInfo {
    pub(super) n: Vec3f,
    pub(super) min_index: u8,
}

impl TriangleInfo {
    pub(super) fn is_deleted(&self) -> bool {
        self.n[0] > 2.0
    }

    pub(super) fn set_deleted(&mut self) {
        self.n[0] = 3.0;
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct VertexInfo {
    pub(super) q: SymMat,
    pub(super) start: u32,
    pub(super) count: u32,
}

impl VertexInfo {
    pub(super) fn is_deleted(&self) -> bool {
        self.count == 0
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct EdgeInfo {
    pub(super) t_index: u32,
    pub(super) edge: u8,
}

#[derive(Clone, Copy)]
pub(super) struct CopyEdgeInfo {
    pub(super) start: u32,
    pub(super) count: u32,
    pub(super) move_: u32,
}

impl CopyEdgeInfo {
    pub(super) fn new(start: u32, count: u32, move_: u32) -> Self {
        Self {
            start,
            count,
            move_,
        }
    }
}
