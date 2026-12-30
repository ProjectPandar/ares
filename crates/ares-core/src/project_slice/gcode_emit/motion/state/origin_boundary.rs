#[derive(Clone)]
pub(in crate::project_slice::gcode_emit) struct OriginBoundary {
    pub(in crate::project_slice::gcode_emit) slices: std::rc::Rc<[crate::geometry::ExPolygon]>,
    pub(in crate::project_slice::gcode_emit) chunk_spacing: f32,
    pub(in crate::project_slice::gcode_emit) router_spacing: f32,
    pub(in crate::project_slice::gcode_emit) scale: crate::geometry::CoordinateScale,
}

impl Default for OriginBoundary {
    fn default() -> Self {
        Self {
            slices: std::rc::Rc::from([]),
            chunk_spacing: 0.0,
            router_spacing: 0.0,
            scale: crate::geometry::CoordinateScale::Normal,
        }
    }
}
