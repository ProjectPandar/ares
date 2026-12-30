use std::fmt;

/// A closed triangle mesh in object coordinates.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IndexedTriangleSet {
    pub vertices: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

impl IndexedTriangleSet {
    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BooleanOp {
    Union,
    Difference,
    Intersection,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BooleanStackOp {
    Push,
    Continue,
    Pop,
}

#[derive(Clone, Debug)]
pub struct BooleanPart {
    pub mesh: IndexedTriangleSet,
    pub transform: crate::Transform3d,
    pub op: BooleanOp,
    pub stack: BooleanStackOp,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BooleanResult {
    pub mesh: IndexedTriangleSet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BooleanError {
    NotClosed,
    NotManifold,
    Empty,
    Engine,
}

impl fmt::Display for BooleanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotClosed => "mesh is not closed",
            Self::NotManifold => "mesh is not manifold",
            Self::Empty => "mesh boolean has no input mesh",
            Self::Engine => "mesh boolean engine failed",
        })
    }
}

impl std::error::Error for BooleanError {}
