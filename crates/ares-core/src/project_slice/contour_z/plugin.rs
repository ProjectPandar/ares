use crate::{ExtrusionRole, project_slice::perimeters::classic::materialize::Point3};

/// One print object's paths changed by Z contouring, before support generation.
pub struct ContouredPaths<'a> {
    /// Print object index in this slice, shared by its placed instances.
    pub object: usize,
    /// Millimeters per integer coordinate unit in the object's local frame.
    pub coordinate_scale: f64,
    pub paths: &'a [ContouredPath<'a>],
}

pub struct ContouredPath<'a> {
    pub layer: usize,
    pub region: usize,
    pub print_z: f64,
    pub layer_height: f64,
    pub role: ExtrusionRole,
    pub width: f32,
    pub height: f32,
    pub mm3_per_mm: f64,
    points: &'a [Point3],
}

impl ContouredPath<'_> {
    /// Object-local integer XY and signed Z offset from the nominal print plane.
    pub fn points(&self) -> impl ExactSizeIterator<Item = [i64; 3]> + '_ {
        self.points.iter().map(|point| [point.x, point.y, point.z])
    }
}
