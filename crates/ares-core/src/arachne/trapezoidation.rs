mod builder;
mod discretize;
mod filtering;
mod index;
mod transitions;
mod voronoi;

use crate::geometry::{CoordinateScale, Polygon};

use super::{
    beading::base::BeadingStrategy,
    skeletal::{EdgeId, NodeId, SkeletalGraph},
};

#[derive(Clone, Copy, Debug)]
pub(crate) struct TrapezoidationConfig {
    pub(crate) transitioning_angle: f64,
    pub(crate) discretization_step_size: i64,
    pub(crate) transition_filter_dist: i64,
    pub(crate) allowed_filter_deviation: i64,
    pub(crate) beading_propagation_transition_dist: i64,
    pub(crate) coordinate_scale: CoordinateScale,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TrapezoidationError {
    EmptyPolygon,
    VoronoiConstruction,
    InvalidTopology,
}

pub(crate) struct SkeletalTrapezoidation<'a> {
    pub(crate) graph: SkeletalGraph,
    beading_strategy: &'a dyn BeadingStrategy,
    config: TrapezoidationConfig,
    vd_edge_to_he_edge: Vec<Option<EdgeId>>,
    vd_node_to_he_node: Vec<Option<NodeId>>,
    transition_storage: Vec<super::skeletal::Shared<super::skeletal::TransitionMiddle>>,
    transition_end_storage: Vec<super::skeletal::Shared<super::skeletal::TransitionEnd>>,
    beading_storage: Vec<std::rc::Rc<std::cell::RefCell<super::skeletal::BeadingPropagation>>>,
    extrusion_junction_storage:
        Vec<super::skeletal::Shared<super::extrusion_line::ExtrusionJunction>>,
    generated_toolpaths: Vec<Vec<super::extrusion_line::ExtrusionLine>>,
}

impl<'a> SkeletalTrapezoidation<'a> {
    pub(crate) fn new(
        polygons: &[Polygon],
        beading_strategy: &'a dyn BeadingStrategy,
        config: TrapezoidationConfig,
    ) -> Result<Self, TrapezoidationError> {
        let mut result = Self {
            graph: SkeletalGraph::default(),
            beading_strategy,
            config,
            vd_edge_to_he_edge: Vec::new(),
            vd_node_to_he_node: Vec::new(),
            transition_storage: Vec::new(),
            transition_end_storage: Vec::new(),
            beading_storage: Vec::new(),
            extrusion_junction_storage: Vec::new(),
            generated_toolpaths: Vec::new(),
        };
        result.construct_from_polygons(polygons)?;
        Ok(result)
    }

    pub(crate) fn generate_toolpaths(
        mut self,
        filter_outermost_central_edges: bool,
    ) -> Vec<Vec<super::extrusion_line::ExtrusionLine>> {
        self.update_is_central();
        self.filter_central();
        if filter_outermost_central_edges {
            self.filter_outer_central();
        }
        self.update_bead_count();
        self.filter_noncentral_regions();
        self.generate_transitioning_ribs();
        self.generate_extra_ribs();
        self.generate_segments();
        self.generated_toolpaths
    }
}
