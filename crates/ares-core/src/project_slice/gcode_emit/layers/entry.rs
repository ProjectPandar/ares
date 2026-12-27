//! Owned buffers backing one entry's `LayerGeometry` borrows.
use super::super::motion;
use super::super::motion::CurledLine;
use super::group::default_perimeter_spacing_scaled;
use crate::geometry::ExPolygon;

pub(super) struct EntryGeometry<'a> {
    pub(super) top_surfaces: Vec<&'a ExPolygon>,
    pub(super) lower_boundary: Option<std::sync::Arc<motion::LowerBoundaryIndex>>,
    pub(super) nearest_penalties:
        Option<&'a crate::project_slice::island_print_order::NearestSeamLayer>,
    /// The previous prepared object layer's `Layer::curled_lines`
    /// (`estimate_curled_extrusions`) for the artificial curl distance.
    pub(super) previous_curled: &'a [CurledLine],
    pub(super) layer_slices: std::rc::Rc<[ExPolygon]>,
    pub(super) internal_surfaces: Vec<&'a crate::project_slice::region_slices::RegionSurface>,
    /// The chunk-wide slice list and cross-object average spacing for the
    /// external motion planner (`get_boundary_external`).
    pub(super) chunk_slices: std::rc::Rc<[ExPolygon]>,
    pub(super) chunk_perimeter_spacing: f64,
}

impl EntryGeometry<'_> {
    /// Geometry without a paired object layer. Support emission attaches its
    /// active-layer boundary input separately.
    pub(super) fn view_raft<'a>(
        &'a self,
        timelapse_context: super::super::timelapse::Context<'a>,
    ) -> motion::LayerGeometry<'a> {
        let scale = timelapse_context.traversal.scale;
        motion::LayerGeometry {
            timelapse_context,
            nearest_seam_penalties: None,
            staggered_inner: false,
            internal_surfaces: &[],
            support_islands: None,
            scale,
            previous_curled: &[],
            previous_layer_boundary: None,
            avoid_crossing: motion::AvoidCrossingGeometry {
                layer_slices: &self.layer_slices,
                perimeter_spacing: 0.0,
                external_perimeter_width: 0.0,
                top_surfaces: &self.top_surfaces,
                chunk_slices: &self.chunk_slices,
                chunk_perimeter_spacing: self.chunk_perimeter_spacing,
            },
        }
    }

    /// Builds the emit-time geometry view; the distance tree borrows the
    /// owned lines for the duration of one emission.
    pub(super) fn view<'a>(
        &'a self,
        timelapse_context: super::super::timelapse::Context<'a>,
        object_index: usize,
        layer_index: usize,
        include_empty_boundary: bool,
    ) -> motion::LayerGeometry<'a> {
        let traversal = timelapse_context.traversal;
        let previous_layer_boundary = if include_empty_boundary {
            self.lower_boundary.as_deref()
        } else {
            self.lower_boundary.as_deref().filter(|b| !b.is_empty())
        };
        motion::LayerGeometry {
            timelapse_context,
            nearest_seam_penalties: self.nearest_penalties,
            staggered_inner: self.nearest_penalties.is_some()
                && traversal
                    .print_object_config(object_index)
                    .0
                    .object
                    .staggered_inner_seams
                    .0,
            internal_surfaces: &self.internal_surfaces,
            support_islands: None,
            scale: traversal.scale,
            previous_curled: self.previous_curled,
            previous_layer_boundary,
            avoid_crossing: motion::AvoidCrossingGeometry {
                layer_slices: &self.layer_slices,
                perimeter_spacing: traversal.objects[object_index]
                    .perimeter_spacing(layer_index, traversal.scale)
                    .unwrap_or_else(|| default_perimeter_spacing_scaled(traversal, object_index)),
                external_perimeter_width: traversal.objects[object_index]
                    .external_perimeter_width(layer_index, traversal.scale)
                    .unwrap_or_else(|| default_perimeter_spacing_scaled(traversal, object_index)),
                top_surfaces: &self.top_surfaces,
                chunk_slices: &self.chunk_slices,
                chunk_perimeter_spacing: self.chunk_perimeter_spacing,
            },
        }
    }
}
