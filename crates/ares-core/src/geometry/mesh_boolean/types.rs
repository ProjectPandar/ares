use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BooleanOp {
    Union,
    Difference,
    Intersection,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BooleanStackOp {
    Push,
    Continue,
    Pop,
}

#[derive(Clone, Debug)]
pub(crate) struct BooleanPart<'a> {
    pub mesh: &'a crate::IndexedTriangleSet,
    pub transform: crate::Transform3d,
    pub op: BooleanOp,
    pub stack: BooleanStackOp,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BooleanResult {
    pub mesh: crate::IndexedTriangleSet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BooleanError {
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
