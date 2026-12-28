//! The per-append emission context (`layers::Context`).

use crate::geometry::ExPolygon;
use crate::project_slice::extrusion_islands::PreparedPostExtrusionIslands;
use crate::project_slice::gcode_emit::layers::GenerationMetadata;
use crate::project_slice::gcode_emit::{brim, footprint, motion::CurledLine, skirt};
use crate::project_slice::island_print_order::{NearestSeamLayer, OrderedExtrusionLayer};
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;
use crate::project_slice::support_material::InstalledSupportLayer;

pub(in crate::project_slice::gcode_emit) struct PreparedBuffers<'a> {
    pub(in crate::project_slice::gcode_emit) objects: &'a mut [Vec<OrderedExtrusionLayer>],
    pub(in crate::project_slice::gcode_emit) support_layers: &'a mut [Vec<InstalledSupportLayer>],
    pub(in crate::project_slice::gcode_emit) top_surfaces: &'a [Vec<Vec<ExPolygon>>],
    pub(in crate::project_slice::gcode_emit) curled_lines: &'a [Vec<Vec<CurledLine>>],
    pub(in crate::project_slice::gcode_emit) nearest_seam_plans: &'a [Vec<NearestSeamLayer>],
    pub(in crate::project_slice::gcode_emit) island_predecessor: &'a PreparedPostExtrusionIslands,
    pub(in crate::project_slice::gcode_emit) traversal: &'a PreparedPostClassicTraversal,
}

pub(crate) struct Context<'a> {
    pub(crate) metadata: GenerationMetadata,
    pub(crate) first_layer_bounds: Option<footprint::FirstLayerBounds>,
    pub(crate) bed_cache: i32,
    pub(crate) brim: &'a [Option<brim::BrimPlan>],
    pub(crate) skirt: &'a Option<skirt::SkirtPlan>,
    pub(in crate::project_slice::gcode_emit) schedule: super::schedule::Schedule,
    pub(in crate::project_slice::gcode_emit) farthest_object_targets:
        Option<&'a super::farthest::ObjectTargets>,
}
