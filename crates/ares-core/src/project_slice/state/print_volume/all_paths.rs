//! `BuildVolume::all_paths_inside` (`BuildVolume.cpp:532-580`): the G-code
//! preview's bed-containment test over non-custom extrusion moves.

use super::{BedShape, PrintVolume};
use crate::ExtrusionRole;
use crate::gcode_processor::{ChunkedMoves, EMoveType, MoveVertex};
use crate::geometry::CoordinateScale;

/// `BuildVolume::BedEpsilon = 3 * EPSILON` (`BuildVolume.hpp:121`, `EPSILON = 1e-4`).
const BED_EPSILON: f64 = 3e-4;

impl PrintVolume {
    pub(crate) fn all_paths_inside(&self, moves: &ChunkedMoves) -> bool {
        let valid = |m: &MoveVertex| {
            m.move_type == EMoveType::Extrude
                && m.extrusion_role != ExtrusionRole::Custom
                && m.width != 0.0
                && m.height != 0.0
        };
        let z_limit = if self.max_z == f64::MAX {
            f32::MAX
        } else {
            (self.max_z + BED_EPSILON) as f32
        };
        match &self.shape {
            BedShape::Rectangle { min, max } => {
                let min_x = (min[0] - BED_EPSILON) as f32;
                let min_y = (min[1] - BED_EPSILON) as f32;
                let max_x = (max[0] + BED_EPSILON) as f32;
                let max_y = (max[1] + BED_EPSILON) as f32;
                moves.iter().filter(|m| valid(m)).all(|m| {
                    let [x, y, z] = m.position;
                    x >= min_x && x <= max_x && y >= min_y && y <= max_y && z <= z_limit
                })
            }
            BedShape::Circle(circle) => {
                let factor = CoordinateScale::Normal.factor() as f32;
                let center = circle.center.map(|c| c as f32 * factor);
                let radius =
                    (circle.radius * CoordinateScale::Normal.factor() + BED_EPSILON) as f32;
                let r2 = radius * radius;
                moves.iter().filter(|m| valid(m)).all(|m| {
                    let dx = m.position[0] - center[0];
                    let dy = m.position[1] - center[1];
                    dx * dx + dy * dy <= r2 && m.position[2] <= z_limit
                })
            }
            BedShape::Convex { hull } | BedShape::Custom { hull } => {
                moves.iter().filter(|m| valid(m)).all(|m| {
                    point_in_hull(hull, [m.position[0], m.position[1]]) && m.position[2] <= z_limit
                })
            }
            BedShape::Invalid => true,
        }
    }
}

fn point_in_hull(hull: &[[f64; 2]], p: [f32; 2]) -> bool {
    if hull.len() < 3 {
        return true;
    }
    let p = [f64::from(p[0]), f64::from(p[1])];
    (0..hull.len()).all(|i| {
        let a = hull[i];
        let b = hull[(i + 1) % hull.len()];
        let edge = [b[0] - a[0], b[1] - a[1]];
        let rel = [p[0] - a[0], p[1] - a[1]];
        edge[0] * rel[1] - edge[1] * rel[0] >= 0.0
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ExtrusionRole;
    use crate::gcode_processor::{ChunkedMoves, MoveVertex};
    use crate::project_slice::state::print_volume::{BedShape, Circle, PrintVolume};

    fn extrusion(x: f32, y: f32) -> MoveVertex {
        MoveVertex {
            move_type: EMoveType::Extrude,
            extrusion_role: ExtrusionRole::Perimeter,
            position: [x, y, 0.2],
            width: 0.4,
            height: 0.2,
            ..Default::default()
        }
    }

    #[test]
    fn circle_bed_adds_bed_epsilon_in_millimetres() {
        let radius = 55.0_f64;
        let factor = CoordinateScale::Normal.factor();
        // `BuildVolume.cpp:553-556`: `unscaled<double>(m_circle.radius) + epsilon`.
        let volume = PrintVolume {
            shape: BedShape::Circle(Circle {
                center: [0.0, 0.0],
                radius: radius / factor,
            }),
            max_z: 250.0,
            bed_min: [0.0, 0.0],
            bed_max: [0.0, 0.0],
            open_edge: None,
            extruders: Vec::new(),
        };
        let mut inside_margin = ChunkedMoves::default();
        inside_margin.push(extrusion(55.0002, 0.0));
        assert!(volume.all_paths_inside(&inside_margin));
        let mut outside_margin = ChunkedMoves::default();
        outside_margin.push(extrusion(55.0004, 0.0));
        assert!(!volume.all_paths_inside(&outside_margin));
    }
}
