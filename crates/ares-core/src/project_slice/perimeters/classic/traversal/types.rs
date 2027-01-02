use crate::project::effective_config::types::BoundedResolvedProjectConfig;
use crate::project_slice::perimeters::types::Flow;
use crate::{Project, geometry::CoordinateScale};

use super::super::hierarchy::{PerimeterGeneratorLoop, PostClassicHierarchyPrintObject};

pub(in crate::project_slice) struct PreparedPostClassicTraversal {
    pub(in crate::project_slice) project: Project,
    pub(in crate::project_slice) resolved: Box<BoundedResolvedProjectConfig>,
    pub(in crate::project_slice) config_block: Option<Vec<u8>>,
    pub(in crate::project_slice) scale: CoordinateScale,
    pub(in crate::project_slice) objects: Vec<PostClassicTraversalPrintObject>,
    /// Per-slice adaptive octree cache — replaces global thread-local
    /// state so repeated slice calls with multiple projects are isolated.
    pub(in crate::project_slice) adaptive_octrees: crate::fill::adaptive::AdaptiveOctreeCache,
    /// Per-slice placeholder base map cache for G-code template rendering.
    pub(in crate::project_slice) placeholder_cache:
        crate::project_slice::gcode_emit::placeholders::PlaceholderCache,
    /// `Print::m_calib_params`: active calibration mode for this slice only.
    pub(in crate::project_slice) calibration: Option<crate::CalibParams>,
}

impl PreparedPostClassicTraversal {
    /// The upright model-instance bounding box merged over this plate's print objects
    /// (the belt `GCodeViewer.cpp:1454-1457` anchor box).
    pub(in crate::project_slice) fn model_instances_bbox(&self) -> Option<([f64; 3], [f64; 3])> {
        let mut sources = self
            .objects
            .iter()
            .map(|object| {
                object
                    .predecessor
                    .predecessor
                    .predecessor
                    .predecessor
                    .object
                    .identity()
                    .0
            })
            .collect::<Vec<_>>();
        sources.sort_unstable();
        sources.dedup();
        self.project.objects_world_bbox(&sources)
    }

    pub(in crate::project_slice) fn print_object_config(
        &self,
        index: usize,
    ) -> (
        &crate::project::effective_config::types::ResolvedProjectObject,
        &crate::project::effective_config::types::ResolvedPrintObjectConfig,
    ) {
        let (source, transform) = self.objects[index]
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object
            .identity();
        let resolved = self
            .resolved
            .objects
            .iter()
            .find(|object| object.source_object_index == source)
            .expect("print object retains its source configuration");
        (resolved, &resolved.print_objects[transform])
    }
}

#[derive(Clone)]
pub(in crate::project_slice) struct PostClassicTraversalPrintObject {
    pub(in crate::project_slice) predecessor: PostClassicHierarchyPrintObject,
    pub(in crate::project_slice) records: Vec<Option<ClassicTraversalRecord>>,
}

#[derive(Clone, Debug)]
pub(in crate::project_slice) struct ClassicTraversalRecord {
    pub(in crate::project_slice) surfaces: Vec<PreparedTraversalSurface>,
    pub(in crate::project_slice) layer_index: usize,
    pub(in crate::project_slice) layer_id: usize,
    pub(in crate::project_slice) layer_height: f64,
    pub(in crate::project_slice) slice_z: f64,
    pub(in crate::project_slice) fuzzy_skin:
        crate::project_slice::perimeters::arachne::fuzzy::Regions,
    pub(in crate::project_slice) overhang_flow: Flow,
    /// `ext_perimeter_flow` — the external-perimeter flow used by the
    /// `thin_walls` `variable_width` materialization (`detect_thin_wall`).
    pub(in crate::project_slice) ext_perimeter_flow: Flow,
    /// `scale` — coordinate scale for the `variable_width` materialization.
    pub(in crate::project_slice) scale: CoordinateScale,
    pub(in crate::project_slice) branch: PendingPathBranch,
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::project_slice) struct PreparedTraversalSurface {
    pub(in crate::project_slice) source_index: usize,
    pub(in crate::project_slice) roots: Vec<TraversalSeed>,
    /// `thin_walls` — `detect_thin_wall` `i == 0` extractions carried from the
    /// onion surface for the `traverse_loops` `variable_width` materialization.
    pub(in crate::project_slice) thin_walls: Vec<crate::geometry::ThickPolyline>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::project_slice) enum PendingExtrusionRole {
    ExternalPerimeter,
    Perimeter,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::project_slice) enum PendingLoopRole {
    Internal,
    Default,
    Hole,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::project_slice) enum LowerFlowRoute {
    SmallerExternal,
    External,
    Internal,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::project_slice) enum PendingPathBranch {
    OverhangClipping {
        detect_overhang_wall: bool,
        layer_id: usize,
        raft_layers: i32,
    },
    OrdinaryUnsplit {
        detect_overhang_wall: bool,
        layer_id: usize,
        raft_layers: i32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::project_slice) struct TraversalSeed {
    pub(in crate::project_slice) polygon: crate::geometry::Polygon,
    pub(in crate::project_slice) depth: u16,
    pub(in crate::project_slice) is_contour: bool,
    pub(in crate::project_slice) is_thin_wall_hole: bool,
    pub(in crate::project_slice) is_narrow_wall_hole: bool,
    pub(in crate::project_slice) is_smaller_width_perimeter: bool,
    pub(in crate::project_slice) extrusion_role: PendingExtrusionRole,
    pub(in crate::project_slice) loop_role: PendingLoopRole,
    pub(in crate::project_slice) route: LowerFlowRoute,
    pub(in crate::project_slice) width: f32,
    pub(in crate::project_slice) mm3_per_mm: f64,
    pub(in crate::project_slice) children: Vec<TraversalSeed>,
}

impl PendingPathBranch {
    pub(in crate::project_slice) fn from_operands(
        detect_overhang_wall: bool,
        layer_id: usize,
        raft_layers: i32,
    ) -> Self {
        let above_raft = i32::try_from(layer_id).map_or(true, |id| id > raft_layers);
        if detect_overhang_wall && above_raft {
            Self::OverhangClipping {
                detect_overhang_wall,
                layer_id,
                raft_layers,
            }
        } else {
            Self::OrdinaryUnsplit {
                detect_overhang_wall,
                layer_id,
                raft_layers,
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct RouteFlows {
    pub(super) perimeter: Flow,
    pub(super) external: Flow,
    pub(super) smaller_external: Flow,
}

pub(super) struct SeedFrame<'a> {
    pub(super) source: &'a PerimeterGeneratorLoop,
    pub(super) next_child: usize,
    pub(super) children: Vec<TraversalSeed>,
}
