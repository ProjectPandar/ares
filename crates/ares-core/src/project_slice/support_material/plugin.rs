use crate::{
    ExtrusionRole, geometry::ExPolygon, project_slice::perimeters::classic::materialize::Point3,
};

/// One print object's installed support layers before extrusion ordering and simplification.
pub struct InstalledSupport<'a> {
    /// Print object index in this slice, shared by its placed instances.
    pub object: usize,
    /// Millimeters per integer coordinate unit in the object's local frame.
    pub coordinate_scale: f64,
    pub layers: &'a [SupportLayerView<'a>],
}

pub struct SupportLayerView<'a> {
    pub id: usize,
    pub print_z: f64,
    pub height: f64,
    pub slices: &'a [ExPolygon],
    pub support_islands: &'a [ExPolygon],
    /// Path leaves in stored collection traversal order.
    pub paths: &'a [SupportPath<'a>],
}

pub struct SupportPath<'a> {
    pub role: ExtrusionRole,
    pub width: f32,
    pub height: f32,
    pub mm3_per_mm: f64,
    points: &'a [Point3],
}

impl SupportPath<'_> {
    /// Object-local integer XY and Z offset from the nominal print plane.
    pub fn points(&self) -> impl ExactSizeIterator<Item = [i64; 3]> + '_ {
        self.points.iter().map(|point| [point.x, point.y, point.z])
    }
}
