use super::super::{
    chained_loops::ExtrusionLoop,
    materialize::{ExtrusionPath, Point3},
    traversal::PreparedPostClassicTraversal,
};
use crate::geometry::Point;

pub(in crate::project_slice) struct PreparedPostClassicEntityCollections {
    pub(in crate::project_slice) predecessor: Box<PreparedPostClassicTraversal>,
    pub(in crate::project_slice) objects: Vec<PreparedEntityCollectionObject>,
}

#[derive(Debug, PartialEq)]
pub(in crate::project_slice) struct PreparedEntityCollectionObject {
    pub(in crate::project_slice) records: Vec<Option<PreparedEntityCollectionRecord>>,
}

#[derive(Debug, PartialEq)]
pub(in crate::project_slice) struct PreparedEntityCollectionRecord {
    pub(in crate::project_slice) surfaces: Vec<PreparedEntityCollectionSurface>,
}

#[derive(Debug, PartialEq)]
pub(in crate::project_slice) struct PreparedEntityCollectionSurface {
    pub(in crate::project_slice) source_index: usize,
    pub(in crate::project_slice) collection: ExtrusionEntityCollection,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::project_slice) struct ExtrusionEntityCollection {
    pub(in crate::project_slice) entities: Vec<ExtrusionEntity>,
    pub(in crate::project_slice) source_order: usize,
}

/// Collection element vocabulary shared by classic and arachne wall
/// generators (OrcaSlicer `ExtrusionEntity.hpp`): classic orders loops
/// (`PerimeterGenerator.cpp:270`) while arachne `traverse_extrusions`
/// appends loops and open variable-width multi-paths into the same
/// collection (`PerimeterGenerator.cpp:518-566`).
#[derive(Clone, Debug, PartialEq)]
pub(in crate::project_slice) enum ExtrusionEntity {
    Loop(OrderedExtrusionLoop),
    MultiPath(ExtrusionMultiPath),
    /// `ExtrusionPath` — a bare variable-width path (the `thin_walls`
    /// `variable_width` materialization appends `ExtrusionPath`s directly to
    /// `coll.entities`, PerimeterGenerator.cpp:232).
    Path(ExtrusionPath),
}

impl ExtrusionEntity {
    /// `ExtrusionEntity::inset_idx` base default is -1 (`ExtrusionEntity.hpp`);
    /// only classic loops set it from loop depth (`PerimeterGenerator.cpp:270`).
    pub(in crate::project_slice) const fn inset_idx(&self) -> i32 {
        match self {
            Self::Loop(loop_) => loop_.inset_idx,
            Self::MultiPath(multi) => multi.inset_idx,
            Self::Path(path) => path.inset_idx,
        }
    }

    /// `ExtrusionEntity::is_loop` (`ExtrusionEntity.hpp`).
    pub(in crate::project_slice) const fn is_loop(&self) -> bool {
        matches!(self, Self::Loop(_))
    }

    /// `ExtrusionEntityCollection::reverse` applies `ptr->reverse()` to
    /// non-loop entities only (`ExtrusionEntityCollection.cpp:65-72`):
    /// `ExtrusionPath::reverse` / `ExtrusionMultiPath::reverse` flip the path
    /// direction; loops keep winding (their element order is unchanged by a
    /// collection reversal).
    pub(in crate::project_slice) fn reverse(&mut self) {
        match self {
            Self::Loop(_) => {}
            Self::MultiPath(multi) => {
                multi.paths.reverse();
                for path in &mut multi.paths {
                    path.reverse();
                }
            }
            Self::Path(path) => path.reverse(),
        }
    }

    /// `ExtrusionEntity::first_point` (`ExtrusionEntity.hpp`): the first
    /// point of the first sub-path, identical for loops and multi-paths.
    pub(in crate::project_slice) fn first_point3(&self) -> &Point3 {
        match self {
            Self::Loop(loop_) => &loop_.extrusion_loop.paths[0].polyline.points[0],
            Self::MultiPath(multi_path) => &multi_path.paths[0].polyline.points[0],
            Self::Path(path) => &path.polyline.points[0],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::project_slice) struct OrderedExtrusionLoop {
    pub(in crate::project_slice) unsupported_distance: Option<f32>,
    pub(in crate::project_slice) extrusion_loop: ExtrusionLoop,
    pub(in crate::project_slice) inset_idx: i32,
    /// Loop polygon captured before seam placement for inward wipe targets and
    /// island lookups.
    pub(in crate::project_slice) pre_seam_polyline: Option<Vec<Point>>,
}

/// Single continuous extrusion path, possibly with varying extrusion
/// thickness, extrusion height or bridging / non bridging (OrcaSlicer
/// `ExtrusionEntity.hpp` `ExtrusionMultiPath`). Arachne's `traverse_extrusions`
/// builds these from open wall lines whose per-junction widths clip into
/// constant-width sub-paths (`PerimeterGenerator.cpp:553-566`).
#[derive(Clone, Debug, PartialEq)]
pub(in crate::project_slice) struct ExtrusionMultiPath {
    pub(in crate::project_slice) paths: Vec<ExtrusionPath>,
    /// `ExtrusionEntity::inset_idx` (`PerimeterGenerator.cpp:595`): open
    /// Arachne wall lines keep their source inset index; slicedata has none.
    pub(in crate::project_slice) inset_idx: i32,
}
